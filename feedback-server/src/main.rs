//! 多 APP 综合反馈服务端：axum + SQLite。
//! 统一入口：/（应用门户）、/app/{app_id}（通用反馈页）、/api/v1/feedback（按 app_id 提交）。
mod db;
mod notify;
mod validate;

use axum::{
    body::Body,
    extract::{ConnectInfo, Path as AxPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Router,
};
use db::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use validate::*;

const MAX_BODY: usize = 10 * 1024 * 1024;
const DEFAULT_BIND: &str = "0.0.0.0:28633";
const STATUSES: &[&str] = &["new", "triaged", "in_progress", "resolved", "closed", "wontfix"];
/// 优质反馈公开展示窗口：设为优质反馈后 30 天内可见。
const FEATURED_WINDOW_SECS: i64 = 30 * 24 * 3600;

#[derive(Clone)]
struct AppState {
    db: Arc<Mutex<rusqlite::Connection>>,
    data_dir: Arc<PathBuf>,
    attachments_dir: Arc<PathBuf>,
    hash_salt: Arc<String>,
    admin_token_hash: Arc<String>,
    admin_token_file: Arc<String>,
    trust_proxy: bool,
    notify: Option<notify::NotifyConfig>,
}

fn json_resp(status: StatusCode, body: Value) -> Response {
    let mut resp = (status, body.to_string()).into_response();
    resp.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    resp
}

fn err_resp(status: StatusCode, code: &str, field: &str, message: &str) -> Response {
    let mut v = json!({"code": code, "message": message});
    if !field.is_empty() { v["field"] = json!(field); }
    json_resp(status, v)
}

fn html_resp(html: &'static str) -> Response {
    let mut resp = (StatusCode::OK, html).into_response();
    resp.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    resp.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp
}

fn random_hex(nbytes: usize) -> String {
    let mut b = vec![0u8; nbytes];
    if getrandom::getrandom(&mut b).is_err() {
        // 极端情况下回退到时间戳 + 地址混合，保证不 panic
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        for (i, x) in b.iter_mut().enumerate() { *x = ((t >> ((i % 16) * 4)) & 0xFF) as u8; }
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

fn with_db<T>(state: &AppState, f: impl FnOnce(&rusqlite::Connection) -> T) -> T {
    let conn = state.db.lock().unwrap_or_else(|e| e.into_inner());
    f(&conn)
}

fn hash_ip(state: &AppState, ip: &str) -> String {
    sha256_hex(format!("{}|ip|{}", state.hash_salt, ip).as_bytes())
}

fn hash_device(state: &AppState, app_id: &str, device: &str) -> String {
    sha256_hex(format!("{}|dev|{}|{}", state.hash_salt, app_id, device).as_bytes())
}

fn valid_device_id(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 8 || b.len() > 128 { return false; }
    b.iter().all(|c| (0x21..=0x7E).contains(c))
}

fn client_ip(state: &AppState, headers: &HeaderMap, addr: SocketAddr) -> String {
    if state.trust_proxy {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                let t = first.trim();
                if !t.is_empty() { return t.to_string(); }
            }
        }
    }
    addr.ip().to_string()
}

// ---------- 页面 ----------

async fn query_page() -> Response { html_resp(include_str!("../assets/query.html")) }
/// 服务端首页：Web 查询/管理台（公共进度查询 + 管理员登录后的反馈/应用管理）。
async fn admin_page() -> Response { html_resp(include_str!("../assets/admin.html")) }

async fn healthz(State(state): State<AppState>) -> Response {
    let n = with_db(&state, |c| list_apps(c, true).map(|v| v.len()).unwrap_or(0));
    json_resp(StatusCode::OK, json!({"ok": true, "apps": n, "time": now_ts()}))
}

// ---------- 公共应用接口 ----------

async fn api_apps(State(state): State<AppState>) -> Response {
    let apps: Vec<Value> = with_db(&state, |c| list_apps(c, true).unwrap_or_default())
        .iter()
        .map(|a| a.to_public_json())
        .collect();
    json_resp(StatusCode::OK, json!({"apps": apps}))
}

async fn api_app_detail(State(state): State<AppState>, AxPath(app_id): AxPath<String>) -> Response {
    let app = with_db(&state, |c| get_app(c, &app_id).ok().flatten());
    match app {
        Some(a) if a.enabled => json_resp(StatusCode::OK, a.to_public_json()),
        _ => err_resp(StatusCode::NOT_FOUND, "UNKNOWN_APP", "app_id", "应用不存在或未启用"),
    }
}

async fn api_meta(State(state): State<AppState>, Query(q): Query<HashMap<String, String>>) -> Response {
    let app_id = q.get("app_id").map(|s| s.as_str()).unwrap_or(DEFAULT_APP_ID);
    if !valid_app_id(app_id) {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP_ID", "app_id", "应用标识格式不合法");
    }
    let app = with_db(&state, |c| get_app(c, app_id).ok().flatten());
    let Some(app) = app else {
        return err_resp(StatusCode::NOT_FOUND, "UNKNOWN_APP", "app_id", "应用不存在");
    };
    if !app.enabled {
        return err_resp(StatusCode::FORBIDDEN, "APP_DISABLED", "app_id", "应用已停用");
    }
    json_resp(StatusCode::OK, json!({
        "schema_version": 1,
        "server_time": now_ts(),
        "app": app.to_public_json(),
        "categories": CATEGORIES,
        "allowed_categories": if app.categories.is_empty() { CATEGORIES.iter().map(|s| s.to_string()).collect::<Vec<String>>() } else { app.categories.clone() },
        "platforms": PLATFORMS,
        "limits": {
            "description_min": 10,
            "description_max": 1000,
            "steps_max": 1000,
            "contact_max": 120,
            "log_max_bytes": MAX_LOG_BYTES,
            "images_max": MAX_IMAGES,
            "image_max_bytes": MAX_IMAGE_BYTES,
            "images_total_max_bytes": MAX_TOTAL_IMAGE_BYTES,
            "image_max_dim": MAX_IMAGE_DIM,
            "image_max_pixels": MAX_IMAGE_PIXELS,
            "request_max_bytes": MAX_BODY,
            "meta_max_bytes": MAX_META_BYTES,
            "ip_hour": app.ip_hour,
            "ip_day": app.ip_day,
            "device_hour": app.device_hour,
        }
    }))
}

// ---------- 提交 ----------

async fn submit_feedback(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    req: Request,
) -> Response {
    let ctype = header_str(&headers, "content-type").to_ascii_lowercase();
    if !ctype.starts_with("application/json") {
        return err_resp(StatusCode::UNSUPPORTED_MEDIA_TYPE, "UNSUPPORTED_MEDIA_TYPE", "", "Content-Type 必须为 application/json");
    }
    let body = match axum::body::to_bytes(req.into_body(), MAX_BODY).await {
        Ok(b) => b,
        Err(_) => return err_resp(StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", "", "请求体超过 10 MB"),
    };
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_JSON", "", "请求体不是合法 JSON"),
    };
    // 解析 app_id（缺省 legado-kindle，兼容一期）
    let app_id_raw = match v.get("app_id") {
        None | Some(Value::Null) => DEFAULT_APP_ID.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_TYPE", "app_id", "app_id 必须是字符串"),
    };
    if !valid_app_id(&app_id_raw) {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP_ID", "app_id", "应用标识格式不合法");
    }
    let app = with_db(&state, |c| get_app(c, &app_id_raw).ok().flatten());
    let Some(app) = app else {
        return err_resp(StatusCode::BAD_REQUEST, "UNKNOWN_APP", "app_id", "应用未注册");
    };
    if !app.enabled {
        return err_resp(StatusCode::FORBIDDEN, "APP_DISABLED", "app_id", "应用已停用");
    }
    if !app.submit_token_hash.is_empty() {
        let tok = header_str(&headers, "x-feedback-app-token");
        if tok.is_empty() || sha256_hex(tok.as_bytes()) != app.submit_token_hash {
            return err_resp(StatusCode::UNAUTHORIZED, "INVALID_APP_TOKEN", "", "应用提交令牌无效");
        }
    }
    let val = match validate_submission(&v, &app) {
        Ok(x) => x,
        Err(e) => return err_resp(StatusCode::BAD_REQUEST, e.code, e.field, &e.message),
    };

    let ip = client_ip(&state, &headers, addr);
    let ip_hash = hash_ip(&state, &ip);
    let dev_header = header_str(&headers, "x-feedback-device").trim().to_string();
    let device_key = if dev_header.is_empty() {
        format!("ipua:{}", header_str(&headers, "user-agent"))
    } else {
        if !valid_device_id(&dev_header) {
            return err_resp(StatusCode::BAD_REQUEST, "INVALID_DEVICE_ID", "", "设备标识需为 8–128 位可见字符");
        }
        dev_header
    };
    let device_hash = hash_device(&state, &app.id, &device_key);
    let ua: String = header_str(&headers, "user-agent").chars().take(256).collect();
    let now = now_ts();

    // 幂等：命中返回原记录
    let dup = with_db(&state, |c| find_by_idempotency(c, &app.id, &val.idempotency_key).ok().flatten());
    if let Some(f) = dup {
        return json_resp(StatusCode::OK, json!({
            "id": f.id,
            "app_id": f.app_id,
            "status": f.status,
            "created_at": f.created_at,
            "tracking_token": "",
            "duplicate": true,
        }));
    }

    // 按应用限流
    let (ip_h, ip_d, dev_h) = with_db(&state, |c| count_rate(c, &app.id, &ip_hash, &device_hash, now).unwrap_or((0, 0, 0)));
    let mut retry_after: Option<i64> = None;
    if ip_h >= app.ip_hour {
        let oldest = with_db(&state, |c| oldest_in_window(c, &app.id, "ip", &ip_hash, now - 3600).ok().flatten()).unwrap_or(now);
        retry_after = Some((oldest + 3600 - now).max(1));
    }
    if ip_d >= app.ip_day {
        let oldest = with_db(&state, |c| oldest_in_window(c, &app.id, "ip", &ip_hash, now - 86400).ok().flatten()).unwrap_or(now);
        let ra = (oldest + 86400 - now).max(1);
        retry_after = Some(retry_after.map(|x| x.min(ra)).unwrap_or(ra));
    }
    if dev_h >= app.device_hour {
        let oldest = with_db(&state, |c| oldest_in_window(c, &app.id, "device", &device_hash, now - 3600).ok().flatten()).unwrap_or(now);
        let ra = (oldest + 3600 - now).max(1);
        retry_after = Some(retry_after.map(|x| x.min(ra)).unwrap_or(ra));
    }
    if let Some(ra) = retry_after {
        let mut resp = err_resp(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", "", "提交过于频繁，请稍后再试");
        if let Ok(hv) = HeaderValue::from_str(&ra.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, hv);
        }
        resp.headers_mut().insert("x-retry-after", HeaderValue::from_str(&ra.to_string()).unwrap());
        return resp;
    }

    // 写附件 + 落库
    let token = format!("ft_{}", random_hex(16));
    let token_hash = sha256_hex(token.as_bytes());
    let id = with_db(&state, |c| next_feedback_id(c, now));
    let fb_dir = state.attachments_dir.join(&id);
    if !val.images.is_empty() {
        if let Err(e) = std::fs::create_dir_all(&fb_dir) {
            eprintln!("create attachment dir failed: {}", e);
            return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "附件存储失败");
        }
    }
    let mut img_rows: Vec<ImageRow> = Vec::new();
    for (i, img) in val.images.iter().enumerate() {
        let rel = format!("attachments/{}/{}.{}", id, i, img.ext);
        let full = state.data_dir.join(&rel);
        if let Err(e) = std::fs::write(&full, &img.bytes) {
            eprintln!("write attachment failed: {}", e);
            let _ = std::fs::remove_dir_all(&fb_dir);
            return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "附件存储失败");
        }
        img_rows.push(ImageRow {
            id: format!("{}-img-{}", id, i),
            feedback_id: id.clone(),
            idx: i as i64,
            source: img.source.clone(),
            name: img.name.clone(),
            mime: img.mime.clone(),
            size: img.bytes.len() as i64,
            width: img.width as i64,
            height: img.height as i64,
            sha256: sha256_hex(&img.bytes),
            path: rel,
            created_at: now,
        });
    }
    let insert_result = with_db(&state, |c| -> rusqlite::Result<()> {
        let tx = c.unchecked_transaction()?;
        insert_feedback(&tx, &NewFeedback {
            id: &id,
            app_id: &app.id,
            idempotency_key: &val.idempotency_key,
            device_hash: &device_hash,
            category: &val.category,
            description: &val.description,
            steps: &val.steps,
            contact: &val.contact,
            app_version: &val.app_version,
            platform: &val.platform,
            device_model: &val.device_model,
            firmware: &val.firmware,
            screen: &val.screen,
            refresh_mode: &val.refresh_mode,
            log_text: &val.log_text,
            include_book_info: val.include_book_info,
            book_title: &val.book_title,
            chapter_title: &val.chapter_title,
            source_name: &val.source_name,
            meta_json: &val.meta_json,
            tracking_token_hash: &token_hash,
            ip_hash: &ip_hash,
            user_agent: &ua,
            created_at: now,
        })?;
        for img in &img_rows {
            insert_image(&tx, img)?;
        }
        tx.commit()
    });
    if let Err(e) = insert_result {
        eprintln!("insert feedback failed: {}", e);
        let _ = std::fs::remove_dir_all(&fb_dir);
        // 并发幂等冲突：返回已有记录
        if let Some(f) = with_db(&state, |c| find_by_idempotency(c, &app.id, &val.idempotency_key).ok().flatten()) {
            return json_resp(StatusCode::OK, json!({
                "id": f.id, "app_id": f.app_id, "status": f.status, "created_at": f.created_at,
                "tracking_token": "", "duplicate": true,
            }));
        }
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "保存反馈失败");
    }
    if let Some(cfg) = state.notify.clone() {
        notify::spawn_feedback_notification(cfg, notify::NotifyFeedback {
            id: id.clone(),
            app_id: app.id.clone(),
            category: val.category.clone(),
            description: val.description.clone(),
            steps: val.steps.clone(),
            contact: val.contact.clone(),
            app_version: val.app_version.clone(),
            platform: val.platform.clone(),
            device_model: val.device_model.clone(),
            firmware: val.firmware.clone(),
            screen: val.screen.clone(),
            refresh_mode: val.refresh_mode.clone(),
            log_text: val.log_text.clone(),
            include_book_info: val.include_book_info,
            book_title: val.book_title.clone(),
            chapter_title: val.chapter_title.clone(),
            source_name: val.source_name.clone(),
            image_count: img_rows.len(),
            created_at: now,
        });
    }
    json_resp(StatusCode::CREATED, json!({
        "id": id,
        "app_id": app.id,
        "status": "new",
        "created_at": now,
        "tracking_token": token,
        "duplicate": false,
    }))
}

// ---------- 状态查询 / 设备历史 ----------

async fn get_feedback_status(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    headers: HeaderMap,
) -> Response {
    let token = header_str(&headers, "x-feedback-token").trim().to_string();
    if token.is_empty() {
        return err_resp(StatusCode::UNAUTHORIZED, "MISSING_TOKEN", "x-feedback-token", "缺少查询凭证");
    }
    let th = sha256_hex(token.as_bytes());
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    };
    if f.tracking_token_hash != th {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    }
    let images: Vec<Value> = with_db(&state, |c| list_images(c, &f.id).unwrap_or_default())
        .iter()
        .map(|i| json!({"idx": i.idx, "source": i.source, "name": i.name, "mime": i.mime, "size": i.size, "width": i.width, "height": i.height}))
        .collect();
    json_resp(StatusCode::OK, json!({
        "id": f.id,
        "app_id": f.app_id,
        "category": f.category,
        "description": f.description,
        "steps": f.steps,
        "status": f.status,
        "admin_note": f.admin_note,
        "created_at": f.created_at,
        "updated_at": f.updated_at,
        "deleted": f.deleted_at.is_some(),
        "deleted_at": f.deleted_at,
        "images": images,
    }))
}

/// 设备端删除反馈（软删除）：需要 X-Feedback-Device + X-Feedback-Token（或 ?token=），
/// 仅本人设备且凭证匹配时可删。记录保留，deleted_at 写入时间；重复删除幂等。
async fn delete_feedback(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let dev = header_str(&headers, "x-feedback-device").trim().to_string();
    if dev.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "MISSING_DEVICE", "x-feedback-device", "缺少设备标识");
    }
    if !valid_device_id(&dev) {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_DEVICE_ID", "", "设备标识需为 8–128 位可见字符");
    }
    let mut token = header_str(&headers, "x-feedback-token").trim().to_string();
    if token.is_empty() {
        token = q.get("token").map(|s| s.trim().to_string()).unwrap_or_default();
    }
    if token.is_empty() {
        return err_resp(StatusCode::UNAUTHORIZED, "MISSING_TOKEN", "x-feedback-token", "缺少查询凭证");
    }
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    };
    let th = sha256_hex(token.as_bytes());
    if f.tracking_token_hash != th {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    }
    // 设备哈希按该反馈的 app_id 计算，兼容不同 app 的历史记录
    let device_hash = hash_device(&state, &f.app_id, &dev);
    let res = with_db(&state, |c| mark_deleted_by_device(c, &id, &device_hash, &th)).unwrap_or(0);
    if res == 0 {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    }
    let f2 = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f2) = f2 else { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); };
    let images: Vec<Value> = with_db(&state, |c| list_images(c, &f2.id).unwrap_or_default())
        .iter()
        .map(|i| json!({"idx": i.idx, "source": i.source, "name": i.name, "mime": i.mime, "size": i.size, "width": i.width, "height": i.height}))
        .collect();
    json_resp(StatusCode::OK, json!({
        "id": f2.id,
        "app_id": f2.app_id,
        "category": f2.category,
        "description": f2.description,
        "steps": f2.steps,
        "status": f2.status,
        "admin_note": f2.admin_note,
        "created_at": f2.created_at,
        "updated_at": f2.updated_at,
        "deleted": f2.deleted_at.is_some(),
        "deleted_at": f2.deleted_at,
        "images": images,
    }))
}

async fn list_device_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let dev = header_str(&headers, "x-feedback-device").trim().to_string();
    if dev.is_empty() {
        return err_resp(StatusCode::BAD_REQUEST, "MISSING_DEVICE", "x-feedback-device", "缺少设备标识");
    }
    if !valid_device_id(&dev) {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_DEVICE_ID", "", "设备标识需为 8–128 位可见字符");
    }
    let app_filter = q.get("app_id").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(a) = app_filter.as_deref() {
        if !valid_app_id(a) {
            return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP_ID", "app_id", "应用标识格式不合法");
        }
    }
    let limit = q.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(20).clamp(1, 50);
    let device_hash = hash_device(&state, app_filter.as_deref().unwrap_or(""), &dev);
    // 说明：按设备查询时使用 app_id 参与哈希，若未指定 app_id 则用空串作用域，仅能查到该设备在同一作用域下提交的记录；
    // 为兼容设备端查询单应用历史，设备端应传 app_id。未传时回退为逐应用尝试（legado-kindle 默认）。
    let effective_hash = if app_filter.is_some() {
        device_hash
    } else {
        hash_device(&state, DEFAULT_APP_ID, &dev)
    };
    let rows = with_db(&state, |c| list_by_device(c, app_filter.as_deref(), &effective_hash, limit).unwrap_or_default());
    let items: Vec<Value> = rows
        .iter()
        .map(|f| {
            let count = with_db(&state, |c| list_images(c, &f.id).map(|v| v.len() as i64).unwrap_or(0));
            device_item_json(f, count)
        })
        .collect();
    json_resp(StatusCode::OK, json!({"items": items}))
}

/// 公开未解决反馈列表：供设备端与安装器反馈页展示「所有人未解决的问题」摘要与客服回复。
/// 仅返回 id / 分类 / 描述 / 状态 / 客服回复 / 时间，不提供详情、联系方式、步骤、日志与附件。
async fn list_open_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let app_id = q.get("app_id").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(a) = app_id.as_deref() {
        if !valid_app_id(a) {
            return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP_ID", "app_id", "应用标识格式不合法");
        }
    }
    let limit = q.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(50).clamp(1, 100);
    // 可选设备标识：用于给每项打 mine 标记（只比较 device_hash，不返回设备标识或哈希）
    let dev = header_str(&headers, "x-feedback-device").trim().to_string();
    let dev_valid = !dev.is_empty() && valid_device_id(&dev);
    let since = now_ts() - FEATURED_WINDOW_SECS;
    // 优质反馈置顶：最近 30 天内设为优质反馈的记录（不限状态），随后补未解决记录并去重
    let featured_rows = with_db(&state, |c| list_featured_recent(c, app_id.as_deref(), since, limit).unwrap_or_default());
    let featured_ids: HashSet<String> = featured_rows.iter().map(|f| f.id.clone()).collect();
    let mut rows = featured_rows;
    for f in with_db(&state, |c| list_open(c, app_id.as_deref(), limit).unwrap_or_default()) {
        if rows.len() >= limit as usize { break; }
        if !featured_ids.contains(&f.id) { rows.push(f); }
    }
    let items: Vec<Value> = rows
        .iter()
        .map(|f| {
            let mut item = open_item_json(f);
            let mine = dev_valid && hash_device(&state, &f.app_id, &dev) == f.device_hash;
            let featured = f.featured_at.map(|t| t >= since).unwrap_or(false);
            if let Some(o) = item.as_object_mut() {
                o.insert("mine".to_string(), json!(mine));
                o.insert("featured".to_string(), json!(featured));
            }
            item
        })
        .collect();
    let featured_total = items.iter().filter(|v| v.get("featured").and_then(|x| x.as_bool()).unwrap_or(false)).count();
    let total = with_db(&state, |c| count_open(c, app_id.as_deref()).unwrap_or(0));
    let mine_total = if dev_valid {
        match app_id.as_deref() {
            Some(a) => with_db(&state, |c| count_open_mine(c, Some(a), &hash_device(&state, a, &dev)).unwrap_or(0)),
            None => items.iter().filter(|v| v.get("mine").and_then(|x| x.as_bool()).unwrap_or(false)).count() as i64,
        }
    } else { 0 };
    // 置顶公告：仅当指定应用时返回该应用的公告文本（未配置或为空则返回空串）
    let notice = match app_id.as_deref() {
        Some(a) => with_db(&state, |c| get_app(c, a).ok().flatten()).map(|x| x.notice.trim().to_string()).unwrap_or_default(),
        None => String::new(),
    };
    json_resp(StatusCode::OK, json!({ "items": items, "limit": limit, "total": total, "mine_total": mine_total, "featured_total": featured_total, "notice": notice }))
}

// ---------- 管理接口 ----------

enum AdminScope { Global, App(String) }

fn admin_auth(state: &AppState, headers: &HeaderMap) -> Result<AdminScope, Response> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if !bearer.is_empty() && !state.admin_token_hash.is_empty()
        && sha256_hex(bearer.as_bytes()) == *state.admin_token_hash
    {
        return Ok(AdminScope::Global);
    }
    let app_tok = header_str(headers, "x-feedback-app-token").trim().to_string();
    if !app_tok.is_empty() {
        let th = sha256_hex(app_tok.as_bytes());
        let found = with_db(state, |c| {
            list_apps(c, false).unwrap_or_default().into_iter().find(|a| !a.admin_token_hash.is_empty() && a.admin_token_hash == th).map(|a| a.id)
        });
        if let Some(id) = found { return Ok(AdminScope::App(id)); }
    }
    Err(err_resp(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", "", "需要管理令牌"))
}

fn scope_allows(scope: &AdminScope, app_id: &str) -> bool {
    match scope {
        AdminScope::Global => true,
        AdminScope::App(a) => a == app_id,
    }
}

/// 附件图片的临时签名：浏览器可直接在 <img>/新标签页打开，无需携带 Authorization 头。
fn image_sig(state: &AppState, feedback_id: &str, idx: i64, exp: i64) -> String {
    sha256_hex(format!("{}|img|{}|{}|{}", state.hash_salt, feedback_id, idx, exp).as_bytes())
}

fn sign_images(state: &AppState, feedback_id: &str, detail: &mut Value) {
    let exp = now_ts() + 3600;
    if let Some(imgs) = detail.get_mut("images").and_then(|v| v.as_array_mut()) {
        for img in imgs.iter_mut() {
            let idx = img.get("idx").and_then(|x| x.as_i64()).unwrap_or(-1);
            let sig = image_sig(state, feedback_id, idx, exp);
            img["url"] = json!(format!(
                "/api/v1/admin/feedback/{}/images/{}?exp={}&sig={}",
                feedback_id, idx, exp, sig
            ));
        }
    }
}

fn serve_image(state: &AppState, feedback_id: &str, idx: i64) -> Response {
    let images = with_db(state, |c| list_images(c, feedback_id).unwrap_or_default());
    let Some(img) = images.into_iter().find(|i| i.idx == idx) else {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "附件不存在");
    };
    let rel = Path::new(&img.path);
    if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_PATH", "", "附件路径非法");
    }
    let full = state.data_dir.join(rel);
    match std::fs::read(&full) {
        Ok(bytes) => {
            let mut resp = Response::new(Body::from(bytes));
            resp.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_str(&img.mime).unwrap_or(HeaderValue::from_static("application/octet-stream")));
            resp.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=300"));
            let ext = img.path.rsplit('.').next().unwrap_or("img");
            let disp = format!("inline; filename=\"{}.{}\"", feedback_id, ext);
            resp.headers_mut().insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disp).unwrap_or(HeaderValue::from_static("inline")));
            resp
        }
        Err(_) => err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "附件文件缺失"),
    }
}

/// 公共附件读取：凭反馈查询凭证（X-Feedback-Token 或 ?token=）查看图片。
async fn get_feedback_image(
    State(state): State<AppState>,
    AxPath((id, idx)): AxPath<(String, i64)>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let mut token = header_str(&headers, "x-feedback-token").trim().to_string();
    if token.is_empty() {
        token = q.get("token").map(|s| s.trim().to_string()).unwrap_or_default();
    }
    if token.is_empty() {
        return err_resp(StatusCode::UNAUTHORIZED, "MISSING_TOKEN", "x-feedback-token", "缺少查询凭证");
    }
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); };
    if sha256_hex(token.as_bytes()) != f.tracking_token_hash {
        return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在");
    }
    serve_image(&state, &id, idx)
}

async fn admin_list_apps(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    let apps = with_db(&state, |c| list_apps(c, false).unwrap_or_default());
    let items: Vec<Value> = apps.iter().filter(|a| scope_allows(&scope, &a.id)).map(|a| a.to_admin_json()).collect();
    json_resp(StatusCode::OK, json!({"apps": items}))
}

struct AppPatch {
    name: Option<String>,
    platform: Option<String>,
    description: Option<String>,
    contact_url: Option<String>,
    enabled: Option<bool>,
    categories: Option<Vec<String>>,
    ip_hour: Option<i64>,
    ip_day: Option<i64>,
    device_hour: Option<i64>,
    submit_token: Option<String>, // Some("-") = 清除；Some(x) = 设置
    admin_token: Option<String>,
    notice: Option<String>,
}

fn parse_app_patch(v: &Value, require_id: bool) -> Result<(String, AppPatch), String> {
    let Some(o) = v.as_object() else { return Err("请求体必须是 JSON 对象".into()); };
    let id = o.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if require_id && !valid_app_id(&id) { return Err("应用标识需匹配 ^[a-z][a-z0-9_-]{1,31}$".into()); }
    let get_s = |k: &str| -> Result<Option<String>, String> {
        match o.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("字段 {} 必须是字符串", k)),
        }
    };
    let name = get_s("name")?;
    if require_id && name.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
        return Err("应用名称不能为空".into());
    }
    if let Some(n) = &name {
        if n.trim().is_empty() || n.chars().count() > 64 { return Err("应用名称需为 1–64 字".into()); }
    }
    let platform = get_s("platform")?;
    if let Some(p) = &platform {
        if !PLATFORMS.contains(&p.as_str()) { return Err("platform 不在允许范围内".into()); }
    }
    let description = get_s("description")?;
    if let Some(d) = &description {
        if d.chars().count() > 500 { return Err("description 最多 500 字".into()); }
    }
    let contact_url = get_s("contact_url")?;
    if let Some(u) = &contact_url {
        if !u.is_empty() && !(u.starts_with("http://") || u.starts_with("https://")) { return Err("contact_url 需以 http(s):// 开头".into()); }
        if u.len() > 300 { return Err("contact_url 过长".into()); }
    }
    let enabled = match o.get("enabled") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return Err("enabled 必须是布尔值".into()),
    };
    let categories = match o.get("categories") {
        None | Some(Value::Null) => None,
        Some(Value::Array(arr)) => {
            let mut out = Vec::new();
            for x in arr {
                let s = x.as_str().ok_or_else(|| "categories 必须是字符串数组".to_string())?;
                if !CATEGORIES.contains(&s) { return Err(format!("不支持的问题类型: {}", s)); }
                if !out.iter().any(|y: &String| y == s) { out.push(s.to_string()); }
            }
            Some(out)
        }
        Some(_) => return Err("categories 必须是字符串数组".into()),
    };
    let get_i = |k: &str| -> Result<Option<i64>, String> {
        match o.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(x) => match x.as_i64() {
                Some(n) if (1..=1000).contains(&n) => Ok(Some(n)),
                _ => Err(format!("字段 {} 需为 1–1000 的整数", k)),
            },
        }
    };
    let ip_hour = get_i("ip_hour")?;
    let ip_day = get_i("ip_day")?;
    let device_hour = get_i("device_hour")?;
    let submit_token = get_s("submit_token")?;
    let admin_token = get_s("admin_token")?;
    let notice = get_s("notice")?;
    if let Some(n) = &notice {
        if n.chars().count() > 200 { return Err("notice 最多 200 字".into()); }
    }
    Ok((id, AppPatch { name, platform, description, contact_url, enabled, categories, ip_hour, ip_day, device_hour, submit_token, admin_token, notice }))
}

async fn admin_create_app(State(state): State<AppState>, headers: HeaderMap, req: Request) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    if !matches!(scope, AdminScope::Global) {
        return err_resp(StatusCode::FORBIDDEN, "FORBIDDEN", "", "仅全局管理令牌可新增应用");
    }
    let body = match axum::body::to_bytes(req.into_body(), 64 * 1024).await {
        Ok(b) => b,
        Err(_) => return err_resp(StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", "", "请求体过大"),
    };
    let v: Value = match serde_json::from_slice(&body) { Ok(v) => v, Err(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_JSON", "", "请求体不是合法 JSON") };
    let (id, p) = match parse_app_patch(&v, true) { Ok(x) => x, Err(e) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP", "app_id", &e) };
    if with_db(&state, |c| get_app(c, &id).ok().flatten()).is_some() {
        return err_resp(StatusCode::CONFLICT, "APP_EXISTS", "app_id", "应用已存在");
    }
    let submit_plain = p.submit_token.as_deref().filter(|s| !s.is_empty() && *s != "-").map(|s| s.to_string());
    let admin_plain = p.admin_token.as_deref().filter(|s| !s.is_empty() && *s != "-").map(|s| s.to_string());
    let input = AppInput {
        id: id.clone(),
        name: p.name.unwrap_or_else(|| id.clone()).trim().to_string(),
        platform: p.platform.unwrap_or_else(|| "other".into()),
        description: p.description.unwrap_or_default(),
        contact_url: p.contact_url.unwrap_or_default(),
        enabled: p.enabled.unwrap_or(true),
        categories: p.categories.unwrap_or_default(),
        ip_hour: p.ip_hour.unwrap_or(10),
        ip_day: p.ip_day.unwrap_or(30),
        device_hour: p.device_hour.unwrap_or(5),
        submit_token_hash: submit_plain.as_deref().map(|s| sha256_hex(s.as_bytes())).unwrap_or_default(),
        admin_token_hash: admin_plain.as_deref().map(|s| sha256_hex(s.as_bytes())).unwrap_or_default(),
        notice: p.notice.unwrap_or_default().trim().to_string(),
    };
    if let Err(e) = with_db(&state, |c| insert_app(c, &input)) {
        eprintln!("insert app failed: {}", e);
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "保存应用失败");
    }
    let app = with_db(&state, |c| get_app(c, &id).ok().flatten()).unwrap();
    let mut out = json!({"app": app.to_admin_json()});
    if let Some(t) = submit_plain { out["submit_token"] = json!(t); }
    if let Some(t) = admin_plain { out["admin_token"] = json!(t); }
    json_resp(StatusCode::CREATED, out)
}

async fn admin_patch_app(State(state): State<AppState>, headers: HeaderMap, AxPath(app_id): AxPath<String>, req: Request) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    if !scope_allows(&scope, &app_id) {
        return err_resp(StatusCode::FORBIDDEN, "FORBIDDEN", "", "无权管理该应用");
    }
    let body = match axum::body::to_bytes(req.into_body(), 64 * 1024).await {
        Ok(b) => b,
        Err(_) => return err_resp(StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", "", "请求体过大"),
    };
    let v: Value = match serde_json::from_slice(&body) { Ok(v) => v, Err(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_JSON", "", "请求体不是合法 JSON") };
    let (_, p) = match parse_app_patch(&v, false) { Ok(x) => x, Err(e) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_APP", "", &e) };
    let Some(mut app) = with_db(&state, |c| get_app(c, &app_id).ok().flatten()) else {
        return err_resp(StatusCode::NOT_FOUND, "UNKNOWN_APP", "app_id", "应用不存在");
    };
    if let Some(n) = p.name { app.name = n.trim().to_string(); }
    if let Some(x) = p.platform { app.platform = x; }
    if let Some(x) = p.description { app.description = x; }
    if let Some(x) = p.contact_url { app.contact_url = x; }
    if let Some(x) = p.enabled { app.enabled = x; }
    if let Some(x) = p.categories { app.categories = x; }
    if let Some(x) = p.ip_hour { app.ip_hour = x; }
    if let Some(x) = p.ip_day { app.ip_day = x; }
    if let Some(x) = p.device_hour { app.device_hour = x; }
    if let Some(x) = p.notice { app.notice = x.trim().to_string(); }
    let mut rotated_submit = None;
    let mut rotated_admin = None;
    match p.submit_token {
        Some(t) if t == "-" => app.submit_token_hash.clear(),
        Some(t) if !t.is_empty() => { app.submit_token_hash = sha256_hex(t.as_bytes()); rotated_submit = Some(t); }
        _ => {}
    }
    match p.admin_token {
        Some(t) if t == "-" => app.admin_token_hash.clear(),
        Some(t) if !t.is_empty() => { app.admin_token_hash = sha256_hex(t.as_bytes()); rotated_admin = Some(t); }
        _ => {}
    }
    if let Err(e) = with_db(&state, |c| update_app(c, &app)) {
        eprintln!("update app failed: {}", e);
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "保存应用失败");
    }
    let mut out = json!({"app": app.to_admin_json()});
    if let Some(t) = rotated_submit { out["submit_token"] = json!(t); }
    if let Some(t) = rotated_admin { out["admin_token"] = json!(t); }
    json_resp(StatusCode::OK, out)
}

async fn admin_list_feedback(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    let app_q = q.get("app_id").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let app_filter = match &scope {
        AdminScope::App(a) => {
            if let Some(x) = &app_q { if x != a { return err_resp(StatusCode::FORBIDDEN, "FORBIDDEN", "", "无权查看其它应用反馈"); } }
            Some(a.clone())
        }
        AdminScope::Global => app_q,
    };
    let status = q.get("status").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(s) = status.as_deref() {
        if !STATUSES.contains(&s) { return err_resp(StatusCode::BAD_REQUEST, "INVALID_ENUM", "status", "状态不在允许范围内"); }
    }
    let category = q.get("category").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    // deleted："1" 仅已删除，"0" 仅未删除，缺省为全部
    let deleted_filter = match q.get("deleted").map(|s| s.trim()) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        Some("") | None => None,
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_ENUM", "deleted", "deleted 只支持 1 或 0"),
    };
    // featured："1" 仅优质反馈，"0" 仅非优质反馈，缺省为全部
    let featured_filter = match q.get("featured").map(|s| s.trim()) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        Some("") | None => None,
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_ENUM", "featured", "featured 只支持 1 或 0"),
    };
    let limit = q.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(50).clamp(1, 100);
    let offset = q.get("offset").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0).max(0);
    let rows = with_db(&state, |c| list_admin(c, app_filter.as_deref(), status.as_deref(), category.as_deref(), deleted_filter, featured_filter, limit, offset).unwrap_or_default());
    let items: Vec<Value> = rows.iter().map(|f| {
        let count = with_db(&state, |c| list_images(c, &f.id).map(|v| v.len() as i64).unwrap_or(0));
        json!({
            "id": f.id, "app_id": f.app_id, "category": f.category, "description": f.description,
            "status": f.status, "app_version": f.app_version, "platform": f.platform,
            "device_model": f.device_model, "contact": f.contact, "image_count": count,
            "created_at": f.created_at, "updated_at": f.updated_at,
            "deleted": f.deleted_at.is_some(), "deleted_at": f.deleted_at,
            "featured": f.featured_at.is_some(), "featured_at": f.featured_at,
        })
    }).collect();
    json_resp(StatusCode::OK, json!({"items": items, "limit": limit, "offset": offset}))
}

async fn admin_get_feedback(State(state): State<AppState>, headers: HeaderMap, AxPath(id): AxPath<String>) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); };
    if !scope_allows(&scope, &f.app_id) { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); }
    let mut detail = with_db(&state, |c| admin_detail_json(c, &f));
    sign_images(&state, &id, &mut detail);
    json_resp(StatusCode::OK, detail)
}

async fn admin_patch_feedback(State(state): State<AppState>, headers: HeaderMap, AxPath(id): AxPath<String>, req: Request) -> Response {
    let scope = match admin_auth(&state, &headers) { Ok(s) => s, Err(r) => return r };
    let body = match axum::body::to_bytes(req.into_body(), 32 * 1024).await {
        Ok(b) => b,
        Err(_) => return err_resp(StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", "", "请求体过大"),
    };
    let v: Value = match serde_json::from_slice(&body) { Ok(v) => v, Err(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_JSON", "", "请求体不是合法 JSON") };
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); };
    if !scope_allows(&scope, &f.app_id) { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); }
    let status = match v.get("status") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            if !STATUSES.contains(&s.as_str()) { return err_resp(StatusCode::BAD_REQUEST, "INVALID_ENUM", "status", "状态不在允许范围内"); }
            Some(s.clone())
        }
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_TYPE", "status", "status 必须是字符串"),
    };
    let admin_note = match v.get("admin_note") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            if s.chars().count() > 2000 { return err_resp(StatusCode::BAD_REQUEST, "TOO_LONG", "admin_note", "备注最多 2000 字"); }
            Some(s.clone())
        }
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_TYPE", "admin_note", "admin_note 必须是字符串"),
    };
    let deleted = match v.get("deleted") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_TYPE", "deleted", "deleted 必须是布尔值"),
    };
    let featured = match v.get("featured") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return err_resp(StatusCode::BAD_REQUEST, "INVALID_TYPE", "featured", "featured 必须是布尔值"),
    };
    if status.is_none() && admin_note.is_none() && deleted.is_none() && featured.is_none() {
        return err_resp(StatusCode::BAD_REQUEST, "NO_CHANGES", "", "未提供 status、admin_note、deleted 或 featured");
    }
    let ok = with_db(&state, |c| update_feedback_admin_ext(c, &id, status.as_deref(), admin_note.as_deref(), deleted, featured).unwrap_or(false));
    if !ok { return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "STORAGE_ERROR", "", "更新失败"); }
    let f = with_db(&state, |c| get_feedback(c, &id).ok().flatten()).unwrap();
    let mut detail = with_db(&state, |c| admin_detail_json(c, &f));
    sign_images(&state, &id, &mut detail);
    json_resp(StatusCode::OK, detail)
}

/// 管理端附件读取：支持 Authorization 头，或详情接口返回的临时签名（?exp=&sig=）。
async fn admin_get_image(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath((id, idx)): AxPath<(String, i64)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let row = with_db(&state, |c| get_feedback(c, &id).ok().flatten());
    let Some(f) = row else { return err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"); };
    let header_auth = admin_auth(&state, &headers);
    let allowed = match &header_auth {
        Ok(scope) => scope_allows(scope, &f.app_id),
        Err(_) => {
            let exp = q.get("exp").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
            let sig = q.get("sig").map(|s| s.as_str()).unwrap_or("");
            exp >= now_ts() && !sig.is_empty() && sig == image_sig(&state, &id, idx, exp)
        }
    };
    if !allowed {
        return match header_auth {
            Err(r) => r,
            Ok(_) => err_resp(StatusCode::NOT_FOUND, "NOT_FOUND", "", "反馈不存在"),
        };
    }
    serve_image(&state, &id, idx)
}

// ---------- 启动 ----------

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| default.to_string())
}

fn load_or_create_secret(path: &Path, prefix: &str, bytes: usize) -> String {
    if let Ok(s) = std::fs::read_to_string(path) {
        let t = s.trim().to_string();
        if !t.is_empty() { return t; }
    }
    let t = format!("{}{}", prefix, random_hex(bytes));
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
    let _ = std::fs::write(path, &t);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    t
}

#[tokio::main]
async fn main() {
    let bind = env_or("FEEDBACK_BIND", DEFAULT_BIND);
    let data_dir = PathBuf::from(env_or("FEEDBACK_DATA_DIR", "./data"));
    let attachments_dir = data_dir.join("attachments");
    if let Err(e) = std::fs::create_dir_all(&attachments_dir) {
        eprintln!("failed to create data dir {}: {}", data_dir.display(), e);
        std::process::exit(1);
    }
    let hash_salt = match std::env::var("FEEDBACK_HASH_SALT") {
        Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => load_or_create_secret(&data_dir.join("hash_salt"), "", 32),
    };
    let admin_token_file = data_dir.join("admin_token.txt");
    let admin_token = match std::env::var("FEEDBACK_ADMIN_TOKEN") {
        Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => load_or_create_secret(&admin_token_file, "adm_", 24),
    };
    let admin_token_hash = sha256_hex(admin_token.as_bytes());
    let trust_proxy = env_or("FEEDBACK_TRUST_PROXY", "0") == "1";

    let conn = match rusqlite::Connection::open(data_dir.join("feedback.db")) {
        Ok(c) => c,
        Err(e) => { eprintln!("open db failed: {}", e); std::process::exit(1); }
    };
    if let Err(e) = init_schema(&conn) {
        eprintln!("init schema failed: {}", e);
        std::process::exit(1);
    }
    if let Err(e) = seed_default_app(&conn) {
        eprintln!("seed default app failed: {}", e);
        std::process::exit(1);
    }

    let notify_cfg = notify::NotifyConfig::from_env();
    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        data_dir: Arc::new(data_dir.clone()),
        attachments_dir: Arc::new(attachments_dir),
        hash_salt: Arc::new(hash_salt),
        admin_token_hash: Arc::new(admin_token_hash),
        admin_token_file: Arc::new(admin_token_file.display().to_string()),
        trust_proxy,
        notify: notify_cfg,
    };

    let router = Router::new()
        .route("/", get(admin_page))
        .route("/query", get(query_page))
        .route("/admin", get(admin_page))
        .route("/healthz", get(healthz))
        .route("/api/v1/apps", get(api_apps))
        .route("/api/v1/apps/:app_id", get(api_app_detail))
        .route("/api/v1/feedback/meta", get(api_meta))
        .route("/api/v1/feedback/open", get(list_open_feedback))
        .route("/api/v1/feedback", post(submit_feedback).get(list_device_feedback))
        .route("/api/v1/feedback/:id", get(get_feedback_status).delete(delete_feedback))
        .route("/api/v1/feedback/:id/images/:idx", get(get_feedback_image))
        .route("/api/v1/admin/apps", get(admin_list_apps).post(admin_create_app))
        .route("/api/v1/admin/apps/:app_id", patch(admin_patch_app))
        .route("/api/v1/admin/feedback", get(admin_list_feedback))
        .route("/api/v1/admin/feedback/:id", get(admin_get_feedback).patch(admin_patch_feedback))
        .route("/api/v1/admin/feedback/:id/images/:idx", get(admin_get_image))
        .with_state(state.clone());

    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(l) => l,
        Err(e) => { eprintln!("bind {} failed: {}", bind, e); std::process::exit(1); }
    };
    println!("feedback-server listening on http://{}", bind);
    println!("data dir: {}", data_dir.display());
    println!("admin token file: {} (or FEEDBACK_ADMIN_TOKEN env)", state.admin_token_file);
    match &state.notify {
        Some(cfg) => println!("email notify: enabled ({}:{} -> {})", cfg.host, cfg.port, cfg.to.join(", ")),
        None => println!("email notify: disabled (set SMTP_USERNAME/SMTP_PASSWORD to enable)"),
    }

    let make = router.into_make_service_with_connect_info::<SocketAddr>();
    if let Err(e) = axum::serve(listener, make)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
    {
        eprintln!("server error: {}", e);
    }
}
