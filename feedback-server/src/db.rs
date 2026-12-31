//! SQLite 存储层：多 APP 注册表、反馈记录、附件元数据与查询。
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub const DEFAULT_APP_ID: &str = "legado-kindle";

pub fn now_ts() -> i64 { chrono::Utc::now().timestamp() }

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

#[derive(Clone, Debug)]
pub struct AppRow {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub description: String,
    pub contact_url: String,
    pub enabled: bool,
    pub categories: Vec<String>,
    pub ip_hour: i64,
    pub ip_day: i64,
    pub device_hour: i64,
    pub submit_token_hash: String,
    pub admin_token_hash: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// 置顶公告：非空时在 APP 问题反馈页顶部展示。
    pub notice: String,
}

impl AppRow {
    pub fn allows_category(&self, c: &str) -> bool {
        self.categories.is_empty() || self.categories.iter().any(|x| x == c)
    }
    pub fn to_public_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "platform": self.platform,
            "description": self.description,
            "contact_url": self.contact_url,
            "categories": self.categories,
            "limits": {
                "ip_hour": self.ip_hour,
                "ip_day": self.ip_day,
                "device_hour": self.device_hour,
                "max_images": 4,
                "max_image_bytes": 2 * 1024 * 1024,
                "max_total_image_bytes": 6 * 1024 * 1024,
            },
            "requires_app_token": !self.submit_token_hash.is_empty(),
        })
    }
    pub fn to_admin_json(&self) -> Value {
        let mut v = self.to_public_json();
        if let Some(o) = v.as_object_mut() {
            o.insert("enabled".into(), json!(self.enabled));
            o.insert("has_submit_token".into(), json!(!self.submit_token_hash.is_empty()));
            o.insert("has_admin_token".into(), json!(!self.admin_token_hash.is_empty()));
            o.insert("created_at".into(), json!(self.created_at));
            o.insert("updated_at".into(), json!(self.updated_at));
            o.insert("notice".into(), json!(self.notice));
        }
        v
    }
}

pub struct AppInput {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub description: String,
    pub contact_url: String,
    pub enabled: bool,
    pub categories: Vec<String>,
    pub ip_hour: i64,
    pub ip_day: i64,
    pub device_hour: i64,
    pub submit_token_hash: String,
    pub admin_token_hash: String,
    pub notice: String,
}

#[derive(Clone, Debug)]
pub struct FeedbackRow {
    pub id: String,
    pub app_id: String,
    pub idempotency_key: String,
    pub device_hash: String,
    pub category: String,
    pub description: String,
    pub steps: String,
    pub contact: String,
    pub app_version: String,
    pub platform: String,
    pub device_model: String,
    pub firmware: String,
    pub screen: String,
    pub refresh_mode: String,
    pub log_text: String,
    pub include_book_info: bool,
    pub book_title: String,
    pub chapter_title: String,
    pub source_name: String,
    pub meta_json: String,
    pub status: String,
    pub admin_note: String,
    pub tracking_token_hash: String,
    pub ip_hash: String,
    pub user_agent: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// 用户删除（软删除）时间戳；为 None 表示未删除。记录保留，仅标记。
    pub deleted_at: Option<i64>,
    /// 管理端优质反馈标记时间戳；为 None 表示未设为优质反馈。
    pub featured_at: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ImageRow {
    pub id: String,
    pub feedback_id: String,
    pub idx: i64,
    pub source: String,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub width: i64,
    pub height: i64,
    pub sha256: String,
    pub path: String,
    pub created_at: i64,
}

const FB_COLS: &str = "id, app_id, idempotency_key, device_hash, category, description, steps, contact, \
    app_version, platform, device_model, firmware, screen, refresh_mode, log_text, include_book_info, \
    book_title, chapter_title, source_name, meta_json, status, admin_note, tracking_token_hash, ip_hash, \
    user_agent, created_at, updated_at, deleted_at, featured_at";

fn row_to_feedback(row: &rusqlite::Row<'_>) -> rusqlite::Result<FeedbackRow> {
    Ok(FeedbackRow {
        id: row.get(0)?,
        app_id: row.get(1)?,
        idempotency_key: row.get(2)?,
        device_hash: row.get(3)?,
        category: row.get(4)?,
        description: row.get(5)?,
        steps: row.get(6)?,
        contact: row.get(7)?,
        app_version: row.get(8)?,
        platform: row.get(9)?,
        device_model: row.get(10)?,
        firmware: row.get(11)?,
        screen: row.get(12)?,
        refresh_mode: row.get(13)?,
        log_text: row.get(14)?,
        include_book_info: row.get::<_, i64>(15)? != 0,
        book_title: row.get(16)?,
        chapter_title: row.get(17)?,
        source_name: row.get(18)?,
        meta_json: row.get(19)?,
        status: row.get(20)?,
        admin_note: row.get(21)?,
        tracking_token_hash: row.get(22)?,
        ip_hash: row.get(23)?,
        user_agent: row.get(24)?,
        created_at: row.get(25)?,
        updated_at: row.get(26)?,
        deleted_at: row.get(27)?,
        featured_at: row.get(28)?,
    })
}

fn row_to_app(row: &rusqlite::Row<'_>) -> rusqlite::Result<AppRow> {
    let cats: String = row.get(6)?;
    Ok(AppRow {
        id: row.get(0)?,
        name: row.get(1)?,
        platform: row.get(2)?,
        description: row.get(3)?,
        contact_url: row.get(4)?,
        enabled: row.get::<_, i64>(5)? != 0,
        categories: cats.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        ip_hour: row.get(7)?,
        ip_day: row.get(8)?,
        device_hour: row.get(9)?,
        submit_token_hash: row.get(10)?,
        admin_token_hash: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        notice: row.get(14)?,
    })
}

const APP_COLS: &str = "id, name, platform, description, contact_url, enabled, categories, \
    ip_hour, ip_day, device_hour, submit_token_hash, admin_token_hash, created_at, updated_at, notice";

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA foreign_keys=ON;
         PRAGMA busy_timeout=5000;
         CREATE TABLE IF NOT EXISTS app (
           id TEXT PRIMARY KEY,
           name TEXT NOT NULL,
           platform TEXT NOT NULL DEFAULT 'other',
           description TEXT NOT NULL DEFAULT '',
           contact_url TEXT NOT NULL DEFAULT '',
           enabled INTEGER NOT NULL DEFAULT 1,
           categories TEXT NOT NULL DEFAULT '',
           ip_hour INTEGER NOT NULL DEFAULT 10,
           ip_day INTEGER NOT NULL DEFAULT 30,
           device_hour INTEGER NOT NULL DEFAULT 5,
           submit_token_hash TEXT NOT NULL DEFAULT '',
           admin_token_hash TEXT NOT NULL DEFAULT '',
           created_at INTEGER NOT NULL,
           updated_at INTEGER NOT NULL,
           notice TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS feedback (
           id TEXT PRIMARY KEY,
           app_id TEXT NOT NULL DEFAULT 'legado-kindle',
           idempotency_key TEXT NOT NULL,
           device_hash TEXT NOT NULL,
           category TEXT NOT NULL,
           description TEXT NOT NULL,
           steps TEXT NOT NULL DEFAULT '',
           contact TEXT NOT NULL DEFAULT '',
           app_version TEXT NOT NULL,
           platform TEXT NOT NULL,
           device_model TEXT NOT NULL DEFAULT '',
           firmware TEXT NOT NULL DEFAULT '',
           screen TEXT NOT NULL DEFAULT '',
           refresh_mode TEXT NOT NULL DEFAULT '',
           log_text TEXT NOT NULL DEFAULT '',
           include_book_info INTEGER NOT NULL DEFAULT 0,
           book_title TEXT NOT NULL DEFAULT '',
           chapter_title TEXT NOT NULL DEFAULT '',
           source_name TEXT NOT NULL DEFAULT '',
           meta_json TEXT NOT NULL DEFAULT '{}',
           status TEXT NOT NULL DEFAULT 'new'
             CHECK (status IN ('new','triaged','in_progress','resolved','closed','wontfix')),
           admin_note TEXT NOT NULL DEFAULT '',
           tracking_token_hash TEXT NOT NULL,
           ip_hash TEXT NOT NULL,
           user_agent TEXT NOT NULL DEFAULT '',
           created_at INTEGER NOT NULL,
           updated_at INTEGER NOT NULL,
           deleted_at INTEGER,
           featured_at INTEGER,
           UNIQUE(app_id, idempotency_key)
         );
         CREATE TABLE IF NOT EXISTS feedback_image (
           id TEXT PRIMARY KEY,
           feedback_id TEXT NOT NULL REFERENCES feedback(id) ON DELETE CASCADE,
           idx INTEGER NOT NULL,
           source TEXT NOT NULL CHECK (source IN ('capture','upload')),
           name TEXT NOT NULL DEFAULT '',
           mime TEXT NOT NULL,
           size INTEGER NOT NULL,
           width INTEGER NOT NULL,
           height INTEGER NOT NULL,
           sha256 TEXT NOT NULL,
           path TEXT NOT NULL,
           created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_feedback_device_created ON feedback(device_hash, created_at DESC);
         CREATE INDEX IF NOT EXISTS idx_feedback_app_created ON feedback(app_id, created_at DESC);
         CREATE INDEX IF NOT EXISTS idx_feedback_app_device_created ON feedback(app_id, device_hash, created_at DESC);
         CREATE INDEX IF NOT EXISTS idx_feedback_status_created ON feedback(status, created_at DESC);
         CREATE INDEX IF NOT EXISTS idx_feedback_image_feedback ON feedback_image(feedback_id, idx);",
    )?;
    // 兼容早期单应用库：补列（已存在则忽略）
    let cols: Vec<String> = conn
        .prepare("PRAGMA table_info(feedback)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(|r| r.ok())
        .collect();
    if !cols.iter().any(|c| c == "app_id") {
        let _ = conn.execute("ALTER TABLE feedback ADD COLUMN app_id TEXT NOT NULL DEFAULT 'legado-kindle'", []);
    }
    if !cols.iter().any(|c| c == "meta_json") {
        let _ = conn.execute("ALTER TABLE feedback ADD COLUMN meta_json TEXT NOT NULL DEFAULT '{}'", []);
    }
    if !cols.iter().any(|c| c == "deleted_at") {
        let _ = conn.execute("ALTER TABLE feedback ADD COLUMN deleted_at INTEGER", []);
    }
    if !cols.iter().any(|c| c == "featured_at") {
        let _ = conn.execute("ALTER TABLE feedback ADD COLUMN featured_at INTEGER", []);
    }
    // 兼容旧库：app 表补置顶公告列
    let app_cols: Vec<String> = conn
        .prepare("PRAGMA table_info(app)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(|r| r.ok())
        .collect();
    if !app_cols.iter().any(|c| c == "notice") {
        let _ = conn.execute("ALTER TABLE app ADD COLUMN notice TEXT NOT NULL DEFAULT ''", []);
    }
    Ok(())
}

pub fn seed_default_app(conn: &Connection) -> rusqlite::Result<()> {
    let now = now_ts();
    conn.execute(
        "INSERT OR IGNORE INTO app (id, name, platform, description, contact_url, enabled, categories, \
         ip_hour, ip_day, device_hour, submit_token_hash, admin_token_hash, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, '', 1, '', 10, 30, 5, '', '', ?5, ?5)",
        params![DEFAULT_APP_ID, "Legado Kindle", "kindle", "Kindle 原生阅读器（legado-kindle-rs）", now],
    )?;
    Ok(())
}

pub fn get_app(conn: &Connection, id: &str) -> rusqlite::Result<Option<AppRow>> {
    conn.query_row(&format!("SELECT {} FROM app WHERE id = ?1", APP_COLS), params![id], row_to_app).optional()
}

pub fn list_apps(conn: &Connection, only_enabled: bool) -> rusqlite::Result<Vec<AppRow>> {
    let sql = if only_enabled {
        format!("SELECT {} FROM app WHERE enabled = 1 ORDER BY created_at ASC, id ASC", APP_COLS)
    } else {
        format!("SELECT {} FROM app ORDER BY created_at ASC, id ASC", APP_COLS)
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], row_to_app)?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn insert_app(conn: &Connection, a: &AppInput) -> rusqlite::Result<()> {
    let now = now_ts();
    conn.execute(
        "INSERT INTO app (id, name, platform, description, contact_url, enabled, categories, \
         ip_hour, ip_day, device_hour, submit_token_hash, admin_token_hash, created_at, updated_at, notice) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13, ?14)",
        params![
            a.id, a.name, a.platform, a.description, a.contact_url, if a.enabled { 1 } else { 0 },
            a.categories.join(","), a.ip_hour, a.ip_day, a.device_hour,
            a.submit_token_hash, a.admin_token_hash, now, a.notice
        ],
    )?;
    Ok(())
}

pub fn update_app(conn: &Connection, a: &AppRow) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE app SET name=?2, platform=?3, description=?4, contact_url=?5, enabled=?6, categories=?7, \
         ip_hour=?8, ip_day=?9, device_hour=?10, submit_token_hash=?11, admin_token_hash=?12, updated_at=?13, notice=?14 WHERE id=?1",
        params![
            a.id, a.name, a.platform, a.description, a.contact_url, if a.enabled { 1 } else { 0 },
            a.categories.join(","), a.ip_hour, a.ip_day, a.device_hour,
            a.submit_token_hash, a.admin_token_hash, now_ts(), a.notice
        ],
    )?;
    Ok(())
}

pub fn find_by_idempotency(conn: &Connection, app_id: &str, key: &str) -> rusqlite::Result<Option<FeedbackRow>> {
    conn.query_row(
        &format!("SELECT {} FROM feedback WHERE app_id = ?1 AND idempotency_key = ?2", FB_COLS),
        params![app_id, key],
        row_to_feedback,
    )
    .optional()
}

pub fn get_feedback(conn: &Connection, id: &str) -> rusqlite::Result<Option<FeedbackRow>> {
    conn.query_row(&format!("SELECT {} FROM feedback WHERE id = ?1", FB_COLS), params![id], row_to_feedback).optional()
}

/// 设备端删除：只允许删除自己设备提交、且查询凭证匹配的记录；首次删除写入 deleted_at，已删除则保持原时间不变。
pub fn mark_deleted_by_device(conn: &Connection, id: &str, device_hash: &str, tracking_token_hash: &str) -> rusqlite::Result<u8> {
    let row = get_feedback(conn, id)?;
    let Some(f) = row else { return Ok(0); };
    if f.device_hash != device_hash || f.tracking_token_hash != tracking_token_hash { return Ok(0); }
    if f.deleted_at.is_some() { return Ok(2); }
    let now = now_ts();
    conn.execute(
        "UPDATE feedback SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(1)
}

pub struct NewFeedback<'a> {
    pub id: &'a str,
    pub app_id: &'a str,
    pub idempotency_key: &'a str,
    pub device_hash: &'a str,
    pub category: &'a str,
    pub description: &'a str,
    pub steps: &'a str,
    pub contact: &'a str,
    pub app_version: &'a str,
    pub platform: &'a str,
    pub device_model: &'a str,
    pub firmware: &'a str,
    pub screen: &'a str,
    pub refresh_mode: &'a str,
    pub log_text: &'a str,
    pub include_book_info: bool,
    pub book_title: &'a str,
    pub chapter_title: &'a str,
    pub source_name: &'a str,
    pub meta_json: &'a str,
    pub tracking_token_hash: &'a str,
    pub ip_hash: &'a str,
    pub user_agent: &'a str,
    pub created_at: i64,
}

pub fn insert_feedback(conn: &Connection, f: &NewFeedback<'_>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO feedback (id, app_id, idempotency_key, device_hash, category, description, steps, contact, \
         app_version, platform, device_model, firmware, screen, refresh_mode, log_text, include_book_info, \
         book_title, chapter_title, source_name, meta_json, status, admin_note, tracking_token_hash, ip_hash, \
         user_agent, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, \
         'new', '', ?21, ?22, ?23, ?24, ?25)",
        params![
            f.id, f.app_id, f.idempotency_key, f.device_hash, f.category, f.description, f.steps, f.contact,
            f.app_version, f.platform, f.device_model, f.firmware, f.screen, f.refresh_mode, f.log_text,
            if f.include_book_info { 1 } else { 0 }, f.book_title, f.chapter_title, f.source_name, f.meta_json,
            f.tracking_token_hash, f.ip_hash, f.user_agent, f.created_at, f.created_at
        ],
    )?;
    Ok(())
}

pub fn insert_image(conn: &Connection, img: &ImageRow) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO feedback_image (id, feedback_id, idx, source, name, mime, size, width, height, sha256, path, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![img.id, img.feedback_id, img.idx, img.source, img.name, img.mime, img.size, img.width, img.height, img.sha256, img.path, img.created_at],
    )?;
    Ok(())
}

pub fn list_images(conn: &Connection, feedback_id: &str) -> rusqlite::Result<Vec<ImageRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, feedback_id, idx, source, name, mime, size, width, height, sha256, path, created_at \
         FROM feedback_image WHERE feedback_id = ?1 ORDER BY idx ASC",
    )?;
    let rows = stmt.query_map(params![feedback_id], |row| {
        Ok(ImageRow {
            id: row.get(0)?,
            feedback_id: row.get(1)?,
            idx: row.get(2)?,
            source: row.get(3)?,
            name: row.get(4)?,
            mime: row.get(5)?,
            size: row.get(6)?,
            width: row.get(7)?,
            height: row.get(8)?,
            sha256: row.get(9)?,
            path: row.get(10)?,
            created_at: row.get(11)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn next_feedback_id(conn: &Connection, now: i64) -> String {
    let day = chrono::DateTime::from_timestamp(now, 0)
        .map(|d| d.format("%Y%m%d").to_string())
        .unwrap_or_else(|| "00000000".to_string());
    let prefix = format!("FB-{}-", day);
    let last: Option<String> = conn
        .query_row(
            "SELECT id FROM feedback WHERE id LIKE ?1 ORDER BY id DESC LIMIT 1",
            params![format!("{}%", prefix)],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None);
    let seq = last
        .and_then(|s| s.strip_prefix(&prefix).and_then(|x| x.parse::<u32>().ok()))
        .unwrap_or(0)
        + 1;
    format!("{}{:04}", prefix, seq)
}

pub fn list_by_device(conn: &Connection, app_id: Option<&str>, device_hash: &str, limit: i64) -> rusqlite::Result<Vec<FeedbackRow>> {
    let mut out = Vec::new();
    match app_id {
        Some(a) => {
            let mut stmt = conn.prepare(&format!(
                "SELECT {} FROM feedback WHERE app_id = ?1 AND device_hash = ?2 ORDER BY created_at DESC LIMIT ?3",
                FB_COLS
            ))?;
            let rows = stmt.query_map(params![a, device_hash, limit], row_to_feedback)?;
            for r in rows { if let Ok(x) = r { out.push(x); } }
        }
        None => {
            let mut stmt = conn.prepare(&format!(
                "SELECT {} FROM feedback WHERE device_hash = ?1 ORDER BY created_at DESC LIMIT ?2",
                FB_COLS
            ))?;
            let rows = stmt.query_map(params![device_hash, limit], row_to_feedback)?;
            for r in rows { if let Ok(x) = r { out.push(x); } }
        }
    }
    Ok(out)
}

pub fn list_admin(
    conn: &Connection,
    app_id: Option<&str>,
    status: Option<&str>,
    category: Option<&str>,
    deleted: Option<bool>,
    featured: Option<bool>,
    limit: i64,
    offset: i64,
) -> rusqlite::Result<Vec<FeedbackRow>> {
    let mut sql = format!("SELECT {} FROM feedback WHERE 1=1", FB_COLS);
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(a) = app_id {
        args.push(Box::new(a.to_string()));
        sql.push_str(&format!(" AND app_id = ?{}", args.len()));
    }
    if let Some(s) = status {
        args.push(Box::new(s.to_string()));
        sql.push_str(&format!(" AND status = ?{}", args.len()));
    }
    if let Some(c) = category {
        args.push(Box::new(c.to_string()));
        sql.push_str(&format!(" AND category = ?{}", args.len()));
    }
    match deleted {
        Some(true) => sql.push_str(" AND deleted_at IS NOT NULL"),
        Some(false) => sql.push_str(" AND deleted_at IS NULL"),
        None => {}
    }
    match featured {
        Some(true) => sql.push_str(" AND featured_at IS NOT NULL"),
        Some(false) => sql.push_str(" AND featured_at IS NULL"),
        None => {}
    }
    args.push(Box::new(limit));
    sql.push_str(&format!(" ORDER BY created_at DESC LIMIT ?{}", args.len()));
    args.push(Box::new(offset));
    sql.push_str(&format!(" OFFSET ?{}", args.len()));
    let mut stmt = conn.prepare(&sql)?;
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let rows = stmt.query_map(refs.as_slice(), row_to_feedback)?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// 公开未解决列表：仅未删除且状态为 new / triaged / in_progress 的记录，按最近更新倒序。
pub fn list_open(conn: &Connection, app_id: Option<&str>, limit: i64) -> rusqlite::Result<Vec<FeedbackRow>> {
    let mut sql = format!(
        "SELECT {} FROM feedback WHERE deleted_at IS NULL AND status IN ('new','triaged','in_progress')",
        FB_COLS
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(a) = app_id {
        args.push(Box::new(a.to_string()));
        sql.push_str(&format!(" AND app_id = ?{}", args.len()));
    }
    args.push(Box::new(limit));
    sql.push_str(&format!(" ORDER BY updated_at DESC, created_at DESC LIMIT ?{}", args.len()));
    let mut stmt = conn.prepare(&sql)?;
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let rows = stmt.query_map(refs.as_slice(), row_to_feedback)?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// 公开优质反馈列表：未删除、最近窗口内设为优质反馈的记录，按设优先后倒序。
pub fn list_featured_recent(conn: &Connection, app_id: Option<&str>, since: i64, limit: i64) -> rusqlite::Result<Vec<FeedbackRow>> {
    let mut sql = format!(
        "SELECT {} FROM feedback WHERE deleted_at IS NULL AND featured_at IS NOT NULL AND featured_at >= ?1",
        FB_COLS
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(since)];
    if let Some(a) = app_id {
        args.push(Box::new(a.to_string()));
        sql.push_str(&format!(" AND app_id = ?{}", args.len()));
    }
    args.push(Box::new(limit));
    sql.push_str(&format!(" ORDER BY featured_at DESC, created_at DESC LIMIT ?{}", args.len()));
    let mut stmt = conn.prepare(&sql)?;
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let rows = stmt.query_map(refs.as_slice(), row_to_feedback)?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// 统计公开未解决列表总数（可按应用过滤）。
pub fn count_open(conn: &Connection, app_id: Option<&str>) -> rusqlite::Result<i64> {
    let mut sql = String::from("SELECT COUNT(*) FROM feedback WHERE deleted_at IS NULL AND status IN ('new','triaged','in_progress')");
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(a) = app_id {
        args.push(Box::new(a.to_string()));
        sql.push_str(&format!(" AND app_id = ?{}", args.len()));
    }
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    conn.query_row(&sql, refs.as_slice(), |r| r.get(0))
}

/// 统计某设备在指定应用下的未解决反馈数（按 device_hash 匹配，不暴露设备标识）。
pub fn count_open_mine(conn: &Connection, app_id: Option<&str>, device_hash: &str) -> rusqlite::Result<i64> {
    let mut sql = String::from("SELECT COUNT(*) FROM feedback WHERE deleted_at IS NULL AND status IN ('new','triaged','in_progress') AND device_hash = ?1");
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(device_hash.to_string())];
    if let Some(a) = app_id {
        args.push(Box::new(a.to_string()));
        sql.push_str(&format!(" AND app_id = ?{}", args.len()));
    }
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    conn.query_row(&sql, refs.as_slice(), |r| r.get(0))
}

pub fn update_feedback_admin(conn: &Connection, id: &str, status: Option<&str>, admin_note: Option<&str>) -> rusqlite::Result<bool> {
    update_feedback_admin_ext(conn, id, status, admin_note, None, None)
}

/// 管理端更新：可同时设置软删除标记与优质反馈标记。
/// `deleted` 为 Some(true) 表示标记为已删除（保留原时间），Some(false) 表示恢复（未删除）。
/// `featured` 为 Some(true) 表示设为优质反馈（保留原时间），Some(false) 表示取消优质反馈。
pub fn update_feedback_admin_ext(
    conn: &Connection,
    id: &str,
    status: Option<&str>,
    admin_note: Option<&str>,
    deleted: Option<bool>,
    featured: Option<bool>,
) -> rusqlite::Result<bool> {
    let mut sets: Vec<String> = Vec::new();
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(s) = status {
        args.push(Box::new(s.to_string()));
        sets.push(format!("status = ?{}", args.len()));
    }
    if let Some(n) = admin_note {
        args.push(Box::new(n.to_string()));
        sets.push(format!("admin_note = ?{}", args.len()));
    }
    if let Some(d) = deleted {
        args.push(Box::new(if d { 1i64 } else { 0i64 }));
        let flag = args.len();
        args.push(Box::new(now_ts()));
        let now = args.len();
        sets.push(format!("deleted_at = CASE WHEN ?{flag} = 1 THEN COALESCE(deleted_at, ?{now}) ELSE NULL END"));
    }
    if let Some(f) = featured {
        args.push(Box::new(if f { 1i64 } else { 0i64 }));
        let flag = args.len();
        args.push(Box::new(now_ts()));
        let now = args.len();
        sets.push(format!("featured_at = CASE WHEN ?{flag} = 1 THEN COALESCE(featured_at, ?{now}) ELSE NULL END"));
    }
    if sets.is_empty() { return Ok(false); }
    args.push(Box::new(now_ts()));
    sets.push(format!("updated_at = ?{}", args.len()));
    args.push(Box::new(id.to_string()));
    let sql = format!("UPDATE feedback SET {} WHERE id = ?{}", sets.join(", "), args.len());
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let n = conn.execute(&sql, refs.as_slice())?;
    Ok(n > 0)
}

pub fn count_rate(conn: &Connection, app_id: &str, ip_hash: &str, device_hash: &str, now: i64) -> rusqlite::Result<(i64, i64, i64)> {
    let ip_hour: i64 = conn.query_row(
        "SELECT COUNT(*) FROM feedback WHERE app_id=?1 AND ip_hash=?2 AND created_at >= ?3",
        params![app_id, ip_hash, now - 3600], |r| r.get(0),
    )?;
    let ip_day: i64 = conn.query_row(
        "SELECT COUNT(*) FROM feedback WHERE app_id=?1 AND ip_hash=?2 AND created_at >= ?3",
        params![app_id, ip_hash, now - 86400], |r| r.get(0),
    )?;
    let device_hour: i64 = conn.query_row(
        "SELECT COUNT(*) FROM feedback WHERE app_id=?1 AND device_hash=?2 AND created_at >= ?3",
        params![app_id, device_hash, now - 3600], |r| r.get(0),
    )?;
    Ok((ip_hour, ip_day, device_hour))
}

pub fn oldest_in_window(conn: &Connection, app_id: &str, column: &str, hash: &str, since: i64) -> rusqlite::Result<Option<i64>> {
    let col = if column == "device" { "device_hash" } else { "ip_hash" };
    let sql = format!(
        "SELECT MIN(created_at) FROM feedback WHERE app_id=?1 AND {} = ?2 AND created_at >= ?3",
        col
    );
    conn.query_row(&sql, params![app_id, hash, since], |r| r.get::<_, Option<i64>>(0))
}

pub fn device_item_json(f: &FeedbackRow, image_count: i64) -> Value {
    json!({
        "id": f.id,
        "app_id": f.app_id,
        "category": f.category,
        "status": f.status,
        "created_at": f.created_at,
        "updated_at": f.updated_at,
        "image_count": image_count,
        "deleted": f.deleted_at.is_some(),
        "deleted_at": f.deleted_at,
    })
}

/// 公开未解决列表项：只暴露摘要与客服回复，不含联系方式、复现步骤、日志、附件、设备哈希等详情。
pub fn open_item_json(f: &FeedbackRow) -> Value {
    json!({
        "id": f.id,
        "app_id": f.app_id,
        "category": f.category,
        "description": f.description,
        "status": f.status,
        "admin_note": f.admin_note,
        "created_at": f.created_at,
        "updated_at": f.updated_at,
        "featured": f.featured_at.is_some(),
    })
}

pub fn admin_detail_json(conn: &Connection, f: &FeedbackRow) -> Value {
    let images = list_images(conn, &f.id).unwrap_or_default();
    let imgs: Vec<Value> = images
        .iter()
        .map(|i| json!({
            "idx": i.idx, "source": i.source, "name": i.name, "mime": i.mime, "size": i.size,
            "width": i.width, "height": i.height, "sha256": i.sha256,
            "url": format!("/api/v1/admin/feedback/{}/images/{}", f.id, i.idx),
        }))
        .collect();
    json!({
        "id": f.id,
        "app_id": f.app_id,
        "idempotency_key": f.idempotency_key,
        "device_hash": f.device_hash,
        "category": f.category,
        "description": f.description,
        "steps": f.steps,
        "contact": f.contact,
        "app_version": f.app_version,
        "platform": f.platform,
        "device_model": f.device_model,
        "firmware": f.firmware,
        "screen": f.screen,
        "refresh_mode": f.refresh_mode,
        "log_text": f.log_text,
        "include_book_info": f.include_book_info,
        "book_title": f.book_title,
        "chapter_title": f.chapter_title,
        "source_name": f.source_name,
        "meta": serde_json::from_str::<Value>(&f.meta_json).unwrap_or_else(|_| json!({})),
        "status": f.status,
        "admin_note": f.admin_note,
        "ip_hash": f.ip_hash,
        "user_agent": f.user_agent,
        "created_at": f.created_at,
        "updated_at": f.updated_at,
        "deleted": f.deleted_at.is_some(),
        "deleted_at": f.deleted_at,
        "featured": f.featured_at.is_some(),
        "featured_at": f.featured_at,
        "images": imgs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert_sample(conn: &Connection, id: &str, key: &str) {
        let f = NewFeedback {
            id,
            app_id: DEFAULT_APP_ID,
            idempotency_key: key,
            device_hash: "devhash",
            category: "other",
            description: "测试反馈描述内容",
            steps: "",
            contact: "",
            app_version: "1.0.0",
            platform: "kindle",
            device_model: "",
            firmware: "",
            screen: "",
            refresh_mode: "",
            log_text: "",
            include_book_info: false,
            book_title: "",
            chapter_title: "",
            source_name: "",
            meta_json: "{}",
            tracking_token_hash: "tok",
            ip_hash: "ip",
            user_agent: "ua",
            created_at: 100,
        };
        insert_feedback(conn, &f).unwrap();
    }

    #[test]
    fn admin_soft_delete_and_featured_flags() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        seed_default_app(&conn).unwrap();
        insert_sample(&conn, "FB-TEST-1", "k1");
        insert_sample(&conn, "FB-TEST-2", "k2");

        let row = get_feedback(&conn, "FB-TEST-1").unwrap().unwrap();
        assert!(row.deleted_at.is_none());
        assert!(row.featured_at.is_none());
        assert_eq!(list_admin(&conn, Some(DEFAULT_APP_ID), None, None, None, None, 10, 0).unwrap().len(), 2);

        // 设为优质反馈写入时间，重复设置保持原时间
        assert!(update_feedback_admin_ext(&conn, "FB-TEST-1", None, None, None, Some(true)).unwrap());
        let first = get_feedback(&conn, "FB-TEST-1").unwrap().unwrap().featured_at.expect("featured_at");
        assert!(first > 0);
        assert!(update_feedback_admin_ext(&conn, "FB-TEST-1", None, None, None, Some(true)).unwrap());
        assert_eq!(get_feedback(&conn, "FB-TEST-1").unwrap().unwrap().featured_at, Some(first));

        let featured = list_admin(&conn, Some(DEFAULT_APP_ID), None, None, None, Some(true), 10, 0).unwrap();
        assert_eq!(featured.len(), 1);
        assert_eq!(featured[0].id, "FB-TEST-1");
        let plain = list_admin(&conn, Some(DEFAULT_APP_ID), None, None, None, Some(false), 10, 0).unwrap();
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].id, "FB-TEST-2");

        // 软删除 / 恢复
        assert!(update_feedback_admin_ext(&conn, "FB-TEST-2", None, None, Some(true), None).unwrap());
        let deleted = list_admin(&conn, Some(DEFAULT_APP_ID), None, None, Some(true), None, 10, 0).unwrap();
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].id, "FB-TEST-2");
        assert!(deleted[0].deleted_at.is_some());
        assert!(update_feedback_admin_ext(&conn, "FB-TEST-2", None, None, Some(false), None).unwrap());
        assert!(get_feedback(&conn, "FB-TEST-2").unwrap().unwrap().deleted_at.is_none());

        // 详情 JSON 返回标记
        let detail = admin_detail_json(&conn, &get_feedback(&conn, "FB-TEST-1").unwrap().unwrap());
        assert_eq!(detail["featured"], true);
        assert_eq!(detail["deleted"], false);

        // 取消优质反馈清空时间
        assert!(update_feedback_admin_ext(&conn, "FB-TEST-1", None, None, None, Some(false)).unwrap());
        assert!(get_feedback(&conn, "FB-TEST-1").unwrap().unwrap().featured_at.is_none());

        // 无任何变更时返回 false
        assert!(!update_feedback_admin_ext(&conn, "FB-TEST-1", None, None, None, None).unwrap());
    }

    #[test]
    fn app_notice_roundtrip_and_migration() {
        // 模拟旧库：app 表没有 notice 列
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE app (
               id TEXT PRIMARY KEY, name TEXT NOT NULL, platform TEXT NOT NULL DEFAULT 'other',
               description TEXT NOT NULL DEFAULT '', contact_url TEXT NOT NULL DEFAULT '',
               enabled INTEGER NOT NULL DEFAULT 1, categories TEXT NOT NULL DEFAULT '',
               ip_hour INTEGER NOT NULL DEFAULT 10, ip_day INTEGER NOT NULL DEFAULT 30,
               device_hour INTEGER NOT NULL DEFAULT 5, submit_token_hash TEXT NOT NULL DEFAULT '',
               admin_token_hash TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
             );",
        ).unwrap();
        init_schema(&conn).unwrap();
        seed_default_app(&conn).unwrap();
        let mut app = get_app(&conn, DEFAULT_APP_ID).unwrap().unwrap();
        assert_eq!(app.notice, "");
        app.notice = "本周六凌晨服务维护".into();
        update_app(&conn, &app).unwrap();
        let got = get_app(&conn, DEFAULT_APP_ID).unwrap().unwrap();
        assert_eq!(got.notice, "本周六凌晨服务维护");
        assert_eq!(got.to_admin_json()["notice"], "本周六凌晨服务维护");
        assert!(got.to_public_json().get("notice").is_none());
    }

    #[test]
    fn open_list_excludes_resolved_and_deleted_and_hides_details() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        seed_default_app(&conn).unwrap();
        insert_sample(&conn, "FB-OPEN-1", "ok1");
        insert_sample(&conn, "FB-OPEN-2", "ok2");
        insert_sample(&conn, "FB-OPEN-3", "ok3");

        assert!(update_feedback_admin_ext(&conn, "FB-OPEN-2", Some("resolved"), None, None, None).unwrap());
        assert!(update_feedback_admin_ext(&conn, "FB-OPEN-3", Some("in_progress"), Some("已定位，正在修复"), None, None).unwrap());
        assert!(update_feedback_admin_ext(&conn, "FB-OPEN-1", None, None, Some(true), None).unwrap());

        let rows = list_open(&conn, Some(DEFAULT_APP_ID), 50).unwrap();
        let ids: Vec<&str> = rows.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["FB-OPEN-3"], "仅未解决且未删除的记录");
        assert_eq!(rows[0].admin_note, "已定位，正在修复");

        let item = open_item_json(&rows[0]);
        let obj = item.as_object().unwrap();
        let allowed = ["id", "app_id", "category", "description", "status", "admin_note", "created_at", "updated_at", "featured"];
        for k in obj.keys() {
            assert!(allowed.contains(&k.as_str()), "unexpected field: {k}");
        }
        for hidden in ["contact", "steps", "log_text", "images", "device_hash", "ip_hash", "user_agent"] {
            assert!(item.get(hidden).is_none(), "公开列表不应包含 {hidden}");
        }
    }

    #[test]
    fn featured_recent_list_respects_window_and_deleted() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        seed_default_app(&conn).unwrap();
        insert_sample(&conn, "FB-F-1", "f1");
        insert_sample(&conn, "FB-F-2", "f2");
        insert_sample(&conn, "FB-F-3", "f3");
        let now = now_ts();
        // 1：窗口内设为优质反馈
        assert!(update_feedback_admin_ext(&conn, "FB-F-1", None, None, None, Some(true)).unwrap());
        // 2：窗口内设为优质反馈但已删除
        assert!(update_feedback_admin_ext(&conn, "FB-F-2", None, None, None, Some(true)).unwrap());
        assert!(update_feedback_admin_ext(&conn, "FB-F-2", None, None, Some(true), None).unwrap());
        // 3：设为优质反馈超过 30 天
        assert!(update_feedback_admin_ext(&conn, "FB-F-3", None, None, None, Some(true)).unwrap());
        conn.execute("UPDATE feedback SET featured_at = ?1 WHERE id = 'FB-F-3'", params![now - 31 * 24 * 3600]).unwrap();

        let rows = list_featured_recent(&conn, Some(DEFAULT_APP_ID), now - 30 * 24 * 3600, 50).unwrap();
        let ids: Vec<&str> = rows.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["FB-F-1"], "仅窗口内且未删除的优质反馈");
        let wider = list_featured_recent(&conn, Some(DEFAULT_APP_ID), now - 60 * 24 * 3600, 50).unwrap();
        assert!(wider.iter().all(|f| f.id != "FB-F-2"), "已删除记录不出现");
    }
}
