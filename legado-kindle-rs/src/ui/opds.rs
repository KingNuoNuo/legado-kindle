//! OPDS 书库（Atom 目录）：配置、状态、书架合并与界面（结构对齐飞牛书库）。
//!
//! - 配置落盘 `{data}/opds.json`：`{ enabled, base_url, username, password, last_sync }`；
//! - 同步 `shelf` 抓取目录（BFS 导航）并合并进 `library.json`，来源标记 `source_url = "opds:{base}"`；
//! - 点「阅读」按需下载书目文件到 `{root}/import/opds/`，导入解析后把章节/封面缓存迁移到该 OPDS 书目 id 并直接进入正文；
//! - 封面与飞牛书一致：`cover_url` 存 OPDS 封面链接，无本地封面时走同一占位封面策略。

use super::*;
use super::fnreader::fmt_sync_age;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// OPDS 书库配置（`opds.json`）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct OpdsConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub last_sync: i64,
}

impl Default for OpdsConfig {
    fn default() -> Self {
        Self { enabled: false, base_url: String::new(), username: String::new(), password: String::new(), last_sync: 0 }
    }
}

/// OPDS 书库运行状态（不落盘）。
#[derive(Clone)]
pub(super) struct OpdsState {
    pub config: OpdsConfig,
    /// 0 = 未配置（未启用 / 缺地址）；1 = 已配置；2 = 最近一次连接/同步失败
    pub status: u8,
    pub error: String,
    pub loading: bool,
    /// 目录标题（测试连接返回）
    pub title: String,
    pub test_result: String,
    pub test_ok: bool,
    /// 用户点开关尝试开启：测试连接成功后才真正启用
    pub enable_on_test_ok: bool,
    /// 设置子页当前编辑的输入框：0 无 / 1 地址 / 2 用户名 / 3 密码
    pub input_field: u8,
    pub back: Screen,
}

impl Default for OpdsState {
    fn default() -> Self {
        Self {
            config: OpdsConfig::default(),
            status: 0,
            error: String::new(),
            loading: false,
            title: String::new(),
            test_result: String::new(),
            test_ok: false,
            enable_on_test_ok: false,
            input_field: 0,
            back: Screen::Shelf,
        }
    }
}

/// FNV-1a 64 位 → 16 hex：OPDS 书目稳定 id（只依赖下载链接）。
fn opds_id(book_url: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in book_url.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("opds_{h:016x}")
}

/// 把 worker 返回的 OPDS 书目合并进 `library.json`：
/// - 新书：`id=opds_*`、`source_url="opds:{base}"`、`book_url` = 下载链接、`cover_url` = 封面链接、`format` = epub/txt/html/mobi；
/// - 已有书：刷新元数据/下载链接/封面，保留本地进度与已下载的章节缓存信息；
/// - 返回应用的条目数。
pub(super) fn merge_opds_shelf(lib: &mut Vec<Book>, payload: &Value, base: &str, now: i64) -> usize {
    let btrim = base.trim().trim_end_matches('/');
    if btrim.is_empty() { return 0; }
    let src = format!("opds:{}", btrim);
    let Some(items) = payload.get("books").and_then(Value::as_array) else { return 0; };
    let mut applied = 0usize;
    for (idx, item) in items.iter().enumerate() {
        let book_url = item.get("bookUrl").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if book_url.is_empty() { continue; }
        let title = item.get("title").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if title.is_empty() { continue; }
        let author = item.get("author").and_then(Value::as_str).unwrap_or("").trim();
        let intro = item.get("intro").and_then(Value::as_str).unwrap_or("").trim();
        let cover = item.get("coverUrl").and_then(Value::as_str).unwrap_or("").trim();
        let fmt = item.get("format").and_then(Value::as_str).unwrap_or("epub").trim().to_lowercase();
        let fmt = if fmt.is_empty() { "epub".to_string() } else { fmt };
        let id = opds_id(book_url);
        if let Some(existing) = lib.iter_mut().find(|b| b.id == id) {
            existing.title = title.to_string();
            if !author.is_empty() { existing.author = author.to_string(); }
            if !intro.is_empty() { existing.intro = intro.to_string(); }
            existing.book_url = book_url.to_string();
            existing.source_url = src.clone();
            if !cover.is_empty() { existing.cover_url = cover.to_string(); }
            if existing.source_path.trim().is_empty() && existing.chapter_count == 0 {
                existing.format = fmt;
            }
            if existing.added_at == 0 { existing.added_at = now; }
        } else {
            lib.push(Book {
                id,
                title: title.to_string(),
                author: author.to_string(),
                format: fmt,
                source_path: String::new(),
                chapter_count: 0,
                added_at: now,
                last_read: now - idx as i64,
                progress: ReadingProgress::default(),
                bookmarks: Vec::new(),
                is_online: false,
                book_url: book_url.to_string(),
                toc_url: String::new(),
                source_url: src.clone(),
                intro: intro.to_string(),
                cover_url: cover.to_string(),
                latest_chapter: String::new(),
                favorite: false,
                collection: String::new(),
                category: String::new(),
                category_manual: true,
                re_segment: false,
                read_simulating: false,
                sim_start_date: String::new(),
                sim_start_chapter: None,
                sim_daily_chapters: 2, charset: String::new(),
            });
        }
        applied += 1;
    }
    applied
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for ent in std::fs::read_dir(src)? {
        let ent = ent?;
        let ty = ent.file_type()?;
        let to = dst.join(ent.file_name());
        if ty.is_dir() { copy_dir_all(&ent.path(), &to)?; } else { std::fs::copy(ent.path(), to)?; }
    }
    Ok(())
}

impl App {
    fn opds_path(&self) -> PathBuf {
        self.store.dir.join("opds.json")
    }

    /// 启动时读取 `opds.json`。
    pub(super) fn load_opds_config(&mut self) {
        let cfg = fs::read_to_string(self.opds_path())
            .ok()
            .and_then(|s| serde_json::from_str::<OpdsConfig>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        self.opds.config = cfg;
        self.opds.status = if self.opds_configured() { 1 } else { 0 };
        self.opds.error.clear();
        self.opds.loading = false;
    }

    pub(super) fn save_opds_config(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.opds.config) {
            let _ = crate::fsutil::write_atomic_str(&self.opds_path(), &s);
        }
    }

    pub(super) fn opds_configured(&self) -> bool {
        self.opds.config.enabled && !self.opds.config.base_url.trim().is_empty()
    }

    /// OPDS 书目来源标记：`opds:{base}`（未配置为空串）。
    pub(super) fn opds_source_url(&self) -> String {
        let b = self.opds.config.base_url.trim().trim_end_matches('/');
        if b.is_empty() { String::new() } else { format!("opds:{}", b) }
    }

    pub(super) fn is_opds_book(&self, b: &Book) -> bool {
        let src = self.opds_source_url();
        !src.is_empty() && b.source_url == src
    }

    pub(super) fn opds_book_count(&self) -> usize {
        let src = self.opds_source_url();
        if src.is_empty() { return 0; }
        self.books.iter().filter(|b| b.source_url == src).count()
    }

    pub(super) fn opds_lib_books(&self) -> Vec<Book> {
        let src = self.opds_source_url();
        if src.is_empty() { return Vec::new(); }
        let q = self.shelf_search.trim().to_lowercase();
        let mut v: Vec<Book> = self.books.iter().filter(|b| {
            b.source_url == src
                && (q.is_empty()
                    || b.title.to_lowercase().contains(&q)
                    || b.author.to_lowercase().contains(&q))
        }).cloned().collect();
        let sort = self.shelf_sort;
        v.sort_by(|a, b| match sort {
            1 => b.added_at.cmp(&a.added_at),
            2 => a.title.cmp(&b.title),
            3 => a.author.cmp(&b.author),
            4 => a.format.cmp(&b.format),
            6 => self.book_percent(b).cmp(&self.book_percent(a)),
            7 => b.favorite.cmp(&a.favorite).then(a.title.cmp(&b.title)),
            _ => b.last_read.cmp(&a.last_read),
        });
        v
    }

    /// 左栏「OPDS 书库」开关：切换启用状态；首次开启但未配置地址时自动进入配置子页。
    pub(super) fn toggle_opds_enabled(&mut self) {
        if self.opds.config.enabled {
            self.opds.config.enabled = false;
            self.opds.enable_on_test_ok = false;
            self.opds.error.clear();
            self.opds.status = 0;
            self.save_opds_config();
            self.message = "OPDS 书库：已关闭".to_string();
            self.flash = true;
            return;
        }
        // 开启前必须填写地址，并实际连接成功后才允许打开
        if self.opds.config.base_url.trim().is_empty() {
            self.opds.config.enabled = false;
            self.opds.enable_on_test_ok = false;
            self.save_opds_config();
            self.open_opds_settings();
            self.message = "请先填写 OPDS 地址".to_string();
            self.flash = true;
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        self.opds.enable_on_test_ok = true;
        self.start_opds_test();
        if self.pending.is_none() {
            self.opds.enable_on_test_ok = false;
            self.message = "OPDS 书库连接失败，未开启".to_string();
        } else {
            self.message = "OPDS 书库：正在连接…".to_string();
        }
        self.flash = true;
    }

    fn opds_back_to(&mut self) {
        self.screen = self.opds.back;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn open_opds_settings(&mut self) {
        self.opds.back = self.screen;
        self.opds.input_field = 0;
        self.message.clear();
        self.screen = Screen::OpdsSettings;
        self.flash = true;
    }

    /// 发起 OPDS 目录同步（worker `opds` shelf：BFS 抓取导航与书目）。
    pub(super) fn start_opds_sync(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        if !self.opds_configured() {
            self.message = "请先启用 OPDS 书库并填写目录地址".to_string();
            self.flash = true;
            return;
        }
        let started = Instant::now();
        let req = WorkerRequest::Opds {
            action: "shelf".to_string(),
            base: self.opds.config.base_url.trim().to_string(),
            username: self.opds.config.username.trim().to_string(),
            password: self.opds.config.password.clone(),
            params: serde_json::json!({}),
            timeout: 40,
        };
        self.opds.loading = true;
        self.opds.error.clear();
        self.message = "正在同步 OPDS 书库…".to_string();
        self.flash = true;
        let ok = self.send_job(PendingJob::OpdsShelf { started }, req, Duration::from_secs(60));
        if !ok {
            self.opds.loading = false;
            self.opds.status = 2;
            self.opds.error = "后台任务启动失败".to_string();
            self.message = "OPDS 书库同步失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    pub(super) fn finish_opds_shelf(&mut self, started: Instant, res: Result<Value, String>) {
        self.opds.loading = false;
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                let now = now_ts();
                let mut lib = self.store.load_library();
                let applied = merge_opds_shelf(&mut lib, &v, &self.opds.config.base_url, now);
                self.store.save_library(&lib);
                self.books = lib;
                self.opds.config.last_sync = now;
                self.save_opds_config();
                self.opds.status = 1;
                self.opds.error.clear();
                let title = v.get("title").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if !title.is_empty() { self.opds.title = title; }
                self.message = format!("OPDS 书库已同步 · {} 本（{} ms）", applied, ms);
            }
            Err(e) => {
                self.opds.status = 2;
                self.opds.error = e.clone();
                self.message = format!("OPDS 书库同步失败：{}", truncate(&e, 30));
            }
        }
        self.flash = true;
    }

    /// 测试连接：抓取 OPDS 目录首页确认是 Atom Feed；成功后按需触发同步。
    pub(super) fn start_opds_test(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let base = self.opds.config.base_url.trim().to_string();
        if base.is_empty() {
            self.opds.test_result = "请先填写 OPDS 地址".to_string();
            self.opds.test_ok = false;
            self.flash = true;
            return;
        }
        let started = Instant::now();
        let req = WorkerRequest::Opds {
            action: "info".to_string(),
            base,
            username: self.opds.config.username.trim().to_string(),
            password: self.opds.config.password.clone(),
            params: serde_json::json!({}),
            timeout: 15,
        };
        self.opds.test_result = "正在测试…".to_string();
        self.opds.test_ok = false;
        self.message.clear();
        self.flash = true;
        let ok = self.send_job(PendingJob::OpdsTest { started }, req, Duration::from_secs(25));
        if !ok {
            self.opds.test_result = "测试失败：后台任务启动失败".to_string();
            self.opds.enable_on_test_ok = false;
            self.flash = true;
        }
    }

    pub(super) fn finish_opds_test(&mut self, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                let title = v.get("title").and_then(Value::as_str).unwrap_or("").trim().to_string();
                let entries = v.get("entries").and_then(Value::as_i64).unwrap_or(0);
                self.opds.title = title.clone();
                self.opds.test_result = if title.is_empty() {
                    format!("连接成功 · {} 项 · {} ms", entries, ms)
                } else {
                    format!("成功 · {} · {} 项 · {} ms", truncate(&title, 12), entries, ms)
                };
                self.opds.test_ok = true;
                self.opds.status = 1;
                self.opds.error.clear();
                if self.opds.enable_on_test_ok {
                    self.opds.enable_on_test_ok = false;
                    self.opds.config.enabled = true;
                    self.save_opds_config();
                    self.message = "OPDS 书库：已开启".to_string();
                }
                if self.opds_configured() {
                    self.start_opds_sync();
                }
            }
            Err(e) => {
                let enabling = self.opds.enable_on_test_ok;
                self.opds.enable_on_test_ok = false;
                self.opds.test_result = format!("失败：{}", truncate(&e, 40));
                self.opds.test_ok = false;
                self.opds.status = 2;
                self.opds.error = e.clone();
                if enabling {
                    self.opds.config.enabled = false;
                    self.save_opds_config();
                    self.message = format!("OPDS 书库连接失败，未开启：{}", truncate(&e, 30));
                }
            }
        }
        self.flash = true;
    }

    /// 设置子页输入提交：OPDS 地址（校验 http/https、去末尾 \）/ 用户名 / 密码。
    pub(super) fn submit_opds_input(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let val = self.ime.keyword();
        match self.opds.input_field {
            1 => {
                let mut p = val.trim().to_string();
                if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://")) {
                    self.message = "地址需以 http:// 或 https:// 开头".to_string();
                    self.flash = true;
                    return;
                }
                while p.ends_with('/') { p.pop(); }
                self.opds.config.base_url = p;
                self.opds.test_result.clear();
                self.opds.test_ok = false;
                self.opds.error.clear();
                self.opds.status = if self.opds_configured() { 1 } else { 0 };
                self.save_opds_config();
                self.message = "OPDS 地址已保存".to_string();
            }
            2 => {
                self.opds.config.username = val.trim().to_string();
                self.opds.test_result.clear();
                self.opds.test_ok = false;
                self.opds.error.clear();
                self.save_opds_config();
                self.message = "用户名已保存".to_string();
            }
            _ => {
                self.opds.config.password = val.trim().to_string();
                self.opds.test_result.clear();
                self.opds.test_ok = false;
                self.opds.error.clear();
                self.save_opds_config();
                self.message = "密码已保存".to_string();
            }
        }
        self.ime.clear();
        self.close_keyboard();
        self.flash = true;
    }

    /// 打开 OPDS 书目：已下载直接阅读；未下载则异步下载 → 本地导入 → 章节/封面缓存迁移到该 OPDS 书目 id → 进入正文。
    pub(super) fn open_opds_book(&mut self, b: &Book) {
        if !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file() {
            self.open_book(&b.id);
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let fmt = b.format.trim().to_ascii_lowercase();
        let ext = match fmt.as_str() {
            "txt" => "txt", "html" | "htm" => "html", "mobi" => "mobi", "azw3" => "azw3", _ => "epub",
        };
        let name = format!("{}.{}", b.id, ext);
        let req = WorkerRequest::Opds {
            action: "download".to_string(),
            base: self.opds.config.base_url.trim().to_string(),
            username: self.opds.config.username.trim().to_string(),
            password: self.opds.config.password.clone(),
            params: serde_json::json!({ "url": b.book_url, "name": name }),
            timeout: 90,
        };
        self.message = format!("正在下载《{}》…", truncate(&clean_book_title(&b.title), 14));
        self.flash = true;
        let started = Instant::now();
        let ok = self.send_job(
            PendingJob::OpdsDownload { book_id: b.id.clone(), started },
            req,
            Duration::from_secs(120),
        );
        if ok {
            self.load_modal = Some(LoadModal {
                title: clean_book_title(&b.title),
                stage: "正在下载远程文件".to_string(),
                kind: 1,
                started,
                percent: None,
                frame: 0,
            });
            self.flash = true;
        } else {
            self.message = "OPDS 下载失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    pub(super) fn finish_opds_download(&mut self, book_id: &str, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                let path = v.get("path").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if path.is_empty() {
                    self.message = "OPDS 下载失败：未返回文件路径".to_string();
                    self.flash = true;
                    return;
                }
                let imported = match self.store.prepare_import(Path::new(&path)) {
                    Ok(b) => b,
                    Err(e) => {
                        self.message = format!("OPDS 导入失败：{}", truncate(&e, 30));
                        self.flash = true;
                        return;
                    }
                };
                // worker 按本地导入 book_id 写了章节/封面/图片缓存：迁移到 OPDS 书目 id 后直接阅读
                let src_dir = self.store.cache_dir.join("books").join(&imported.id);
                let dst_dir = self.store.cache_dir.join("books").join(book_id);
                if src_dir != dst_dir && src_dir.exists() {
                    if dst_dir.exists() { let _ = fs::remove_dir_all(&dst_dir); }
                    if fs::rename(&src_dir, &dst_dir).is_err() { let _ = copy_dir_all(&src_dir, &dst_dir); }
                }
                let mut lib = self.store.load_library();
                let mut found = false;
                if let Some(b) = lib.iter_mut().find(|b| b.id == book_id) {
                    found = true;
                    b.source_path = path;
                    b.chapter_count = imported.chapter_count;
                    b.format = imported.format.clone();
                    b.is_online = false;
                    if b.title.trim().is_empty() { b.title = imported.title.clone(); }
                    if b.author.trim().is_empty() { b.author = imported.author.clone(); }
                    if !imported.cover_url.is_empty() && b.cover_url.trim().is_empty() { b.cover_url = imported.cover_url.clone(); }
                }
                if found {
                    self.store.save_library(&lib);
                    self.books = lib;
                    self.cover_cache_remove(book_id);
                    self.message = format!("《{}》已下载（{} ms）", truncate(&clean_book_title(&self.books.iter().find(|b| b.id == book_id).map(|b| b.title.clone()).unwrap_or_default()), 14), ms);
                    self.flash = true;
                    self.open_book(book_id);
                } else {
                    self.message = "OPDS 书目已不在书架".to_string();
                    self.flash = true;
                }
            }
            Err(e) => {
                self.message = format!("OPDS 下载失败：{}", truncate(&e, 30));
                self.flash = true;
            }
        }
    }

    // ===== 未连接引导页 & 设置子页 =====

    pub(super) fn render_opds_guide(&mut self, canvas: &mut Canvas) {
        const GX: i32 = SHELF_MAIN_X;
        const GW: i32 = SHELF_MAIN_R - SHELF_MAIN_X;
        draw_ui_card(canvas, GX, 288, GW, 560, G_BORDER, 2.0);
        let cx = GX + GW / 2;
        canvas.fill_round_rect(cx - 60, 340, 120, 120, 26, 0);
        let gw = self.ui_text_width("O", 72) as i32;
        self.ui_draw_text_ink(canvas, cx - gw / 2, 400, "O", FS_DISPLAY, 255);
        let title = "连接 OPDS 书库";
        let tw = self.ui_font.text_width(title, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, cx - tw / 2, 486, title, FS_TITLE, G_INK);
        self.ui_draw_text_centered(canvas, GX, 540, GW, 40, "填入 OPDS 目录地址，把远端书目、封面和下载带到书库。", FS_SECONDARY, G_MUTED);
        self.draw_button(canvas, 566, 630, 408, 84, "测试并连接", FS_CONTROL, true);
        self.ui_draw_text_centered(canvas, GX, 760, GW, 40, "也可从「我的 → OPDS 书库」进入设置子页", FS_SECONDARY, G_MUTED);
    }

    fn opds_status_title(&self) -> &'static str {
        match self.opds.status {
            1 => "已连接",
            2 => "连接失败",
            _ => "未连接",
        }
    }

    fn opds_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, value: &str, sub: &str, toggle: Option<bool>) {
        draw_ui_card(canvas, 56, y, 1160, 104, G_BORDER, 2.0);
        let max_w = if toggle.is_some() { 760 } else { 620 };
        let val = if value.is_empty() { String::new() } else { self.ui_fit_text(value, FS_BODY, max_w) };
        let label_max = if val.is_empty() { 1100 } else { 1160 - 56 - max_w - 24 };
        let label_fit = self.ui_fit_text(label, FS_BODY, label_max.max(120));
        let s = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_SECONDARY, 1100) };
        let mut h1 = self.ui_ink_height(&label_fit, FS_BODY);
        if !val.is_empty() { h1 = h1.max(self.ui_ink_height(&val, FS_BODY)); }
        let (cy1, cy2) = self.ui_pair_centers_first_h(y, 104, h1, &s, FS_SECONDARY);
        self.ui_draw_text_ink(canvas, 84, cy1, &label_fit, FS_BODY, G_INK);
        if !val.is_empty() {
            self.ui_draw_text_ink_right(canvas, 56 + 1160 - 28, cy1, &val, FS_BODY, G_INK2);
        }
        if !s.is_empty() {
            self.ui_draw_text_ink(canvas, 84, cy2, &s, FS_SECONDARY, G_MUTED_SOFT);
        }
        if let Some(on) = toggle {
            self.draw_toggle_switch(canvas, 56 + 1160 - 28 - 92, y + (104 - 48) / 2, on);
        }
    }

    pub(super) fn render_opds_settings(&mut self, canvas: &mut Canvas) {
        draw_icon(canvas, Icon::Back, 44, 14, 68, 0);
        self.ui_font.draw_text(canvas, 126, 22, "OPDS 书库", FS_TITLE, G_INK);
        let meta = "OPDS 1.2";
        let mw = self.ui_font.text_width(meta, FS_SECONDARY) as i32;
        self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, meta, FS_SECONDARY, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);

        draw_ui_card(canvas, 56, 118, 1160, 140, G_BORDER, 2.0);
        let status = self.opds.status;
        let status_title = self.opds_status_title();
        let name = "OPDS 书库";
        self.ui_font.draw_text(canvas, 84, 142, name, FS_TITLE, G_INK);
        let nw = self.ui_font.text_width(name, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, 84 + nw + 18, 150, status_title, FS_SECONDARY, if status == 2 { G_INK } else { G_MUTED });
        let err = self.opds.error.clone();
        let dir_title = self.opds.title.clone();
        let base: String = self.opds.config.base_url.trim().to_string();
        let enabled = self.opds.config.enabled;
        let detail = if status == 2 && !err.is_empty() {
            truncate(&err, 40)
        } else if !dir_title.is_empty() && !base.is_empty() {
            format!("{} · {}", truncate(&dir_title, 16), base)
        } else if !base.is_empty() {
            base.clone()
        } else {
            "填写 OPDS 地址后点「测试连接」".to_string()
        };
        let d = self.ui_fit_text(&detail, FS_SECONDARY, 900);
        self.ui_draw_text(canvas, 84, 196, &d, FS_SECONDARY, G_MUTED);
        // 顶部状态卡：胶囊开关
        self.draw_toggle_switch(canvas, 56 + 1160 - 28 - 92, 118 + (140 - 48) / 2, enabled);

        let base_val = if base.is_empty() { "未设置".to_string() } else { base };
        let user = self.opds.config.username.trim();
        let user_val = if user.is_empty() { "未填写（可选）".to_string() } else { user.to_string() };
        let pass_val = if self.opds.config.password.is_empty() { "未填写（可选）".to_string() } else { format!("已保存（{} 位）", self.opds.config.password.chars().count()) };
        let test_val = if self.opds.test_result.is_empty() { "点击测试（抓取目录首页）".to_string() } else { self.opds.test_result.clone() };
        let sync_val = if self.opds.loading {
            "同步中…".to_string()
        } else if self.opds.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.opds.config.last_sync, now_ts()))
        } else {
            "未同步".to_string()
        };
        let rows: [(String, String, &str, Option<bool>); 6] = [
            ("OPDS 地址".to_string(), base_val, "点击编辑 · 目录地址；也可在网页端「在线资源」填写", None),
            ("用户名（可选）".to_string(), user_val, "点击编辑 · Basic 认证用户名，公开目录可留空", None),
            ("密码（可选）".to_string(), pass_val, "点击编辑 · Basic 认证密码，公开目录可留空", None),
            ("测试连接".to_string(), test_val, "校验地址与认证，读取 OPDS 目录首页（Atom XML）", None),
            ("启用 OPDS 书库".to_string(), String::new(), "关闭后书架隐藏「OPDS 书库」来源并停用同步", Some(self.opds.config.enabled)),
            ("同步书架".to_string(), sync_val, "遍历 OPDS 目录并将可下载书目合并到本机书架", None),
        ];
        for (i, (label, value, sub, tg)) in rows.iter().enumerate() {
            let y = 286 + i as i32 * 116;
            let value = if i == 3 && value.starts_with("失败") { truncate(value, 34) } else { value.clone() };
            self.opds_row(canvas, y, label, &value, sub, *tg);
        }
        self.ui_draw_text(canvas, 56, 1130, "账号密码只保存在本机配置（opds.json）；书目点「阅读」时下载到 import/opds。", FS_SECONDARY, G_MUTED);
        self.ui_draw_text(canvas, 56, 1168, "封面沿用飞牛书库策略：记录远端封面链接，无图使用同款占位封面。", FS_SECONDARY, G_MUTED);
        self.ui_draw_text(canvas, 56, 1206, "也可在网页端「在线资源」填写 OPDS 地址与账号。", FS_SECONDARY, G_MUTED);

        if !self.message.is_empty() {
            let m = truncate(&self.message, 52);
            self.ui_draw_text_centered(canvas, 56, 1530, SCREEN_W as i32 - 112, 38, &m, FS_SECONDARY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 332, SUB_BOTTOM_Y80, 300, BOTTOM_ROW_H, "立即同步", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 260, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "完成", FS_CONTROL, true);
    }

    pub(super) fn tap_opds_settings(&mut self, x: i32, y: i32) {
        if (x >= 40 && x <= 124 && y >= 8 && y <= 92) || self.bottom_back_hit(x, y) {
            self.save_opds_config();
            self.opds_back_to();
            return;
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 332 && x < 632 {
                self.start_opds_sync();
                return;
            }
            if x >= sw() - 56 - 260 && x <= sw() - 56 {
                self.save_opds_config();
                self.opds_back_to();
                return;
            }
        }
        // 顶部状态卡胶囊开关
        if x >= 56 + 1160 - 28 - 92 && x <= 56 + 1160 - 28 && y >= 118 + (140 - 48) / 2 && y <= 118 + (140 + 48) / 2 {
            self.opds.config.enabled = !self.opds.config.enabled;
            self.opds.error.clear();
            self.opds.status = if self.opds_configured() { 1 } else { 0 };
            self.save_opds_config();
            self.message = if self.opds.config.enabled { "OPDS 书库：已启用".to_string() } else { "OPDS 书库：已停用".to_string() };
            self.flash = true;
            return;
        }
        if x < 56 || x >= 56 + 1160 { return; }
        let mut hit: Option<usize> = None;
        for i in 0..6usize {
            let ry = 286 + i as i32 * 116;
            if y >= ry && y < ry + 104 { hit = Some(i); break; }
        }
        let Some(idx) = hit else { return; };
        match idx {
            0 => {
                self.opds.input_field = 1;
                self.ime.clear();
                self.ime.set_text(self.opds.config.base_url.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::OpdsUrl);
            }
            1 => {
                self.opds.input_field = 2;
                self.ime.clear();
                self.ime.set_text(self.opds.config.username.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::OpdsUser);
            }
            2 => {
                self.opds.input_field = 3;
                self.ime.clear();
                self.ime.set_text(self.opds.config.password.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::OpdsPass);
            }
            3 => self.start_opds_test(),
            4 => {
                self.opds.config.enabled = !self.opds.config.enabled;
                self.opds.error.clear();
                self.opds.status = if self.opds_configured() { 1 } else { 0 };
                self.save_opds_config();
                self.message = if self.opds.config.enabled { "OPDS 书库：已启用".to_string() } else { "OPDS 书库：已停用".to_string() };
                self.flash = true;
            }
            _ => self.start_opds_sync(),
        }
    }

    // ===== OPDS 书库列表 =====

    fn opds_status_line(&self) -> String {
        if self.opds.loading {
            return "正在同步 OPDS 书库…".to_string();
        }
        if self.opds.status == 2 && !self.opds.error.is_empty() {
            return truncate(&self.opds.error, 22);
        }
        let n = self.opds_book_count();
        let age = if self.opds.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.opds.config.last_sync, now_ts()))
        } else {
            "尚未同步".to_string()
        };
        format!("已连接 · {} 本 · {}", n, age)
    }

    fn opds_lib_page_count(&self) -> usize {
        let n = self.opds_lib_books().len();
        ((n + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1)
    }

    /// OPDS 书库列表：搜索框 + 状态行（同步 / 设置 / 管理）+ 5 行列表 + 底部「同步书架」/ 管理模式。
    pub(super) fn render_opds_lib(&mut self, canvas: &mut Canvas) {
        let books = self.opds_lib_books();
        let pages = ((books.len() + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1);
        if self.shelf_page >= pages { self.shelf_page = pages - 1; }

        canvas.fill_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 246);
        canvas.stroke_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, Icon::Search, SHELF_MAIN_X + 18, 140, 36, G_MUTED);
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::ShelfSearch;
        let q0 = if editing { self.ime.display() } else { self.shelf_search.clone() };
        if editing {
            canvas.stroke_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 2.0, G_INK);
        }
        let max_w = (SHELF_MAIN_R - SHELF_MAIN_X) - 64 - 100;
        if q0.trim().is_empty() {
            self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, "搜索 OPDS 书库 / 书名 / 作者", FS_BODY, G_MUTED);
            if editing { self.ui_draw_input_text(canvas, SHELF_MAIN_X + 64, 158, "", 0, FS_CONTROL, max_w.max(80), G_INK); }
        } else {
            if editing {
                let cur = self.ime.display_cursor();
                self.ui_draw_input_text(canvas, SHELF_MAIN_X + 64, 158, &q0, cur, FS_CONTROL, max_w.max(80), G_INK);
            } else {
                let shown = self.ui_fit_text(&q0, FS_BODY, max_w.max(80));
                self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, &shown, FS_BODY, G_INK);
            }
            let cw = self.ui_text_width("清空", FS_CONTROL) as i32;
            self.ui_draw_text_ink(canvas, SHELF_MAIN_R - 20 - cw, 158, "清空", FS_CONTROL, G_MUTED);
        }

        let connected = self.opds_configured() && self.opds.status != 2;
        let status_txt = if self.opds.loading {
            "同步中…".to_string()
        } else if self.opds.status == 2 && !self.opds.error.is_empty() {
            truncate(&self.opds.error, 16)
        } else {
            let n = self.opds_book_count();
            if self.opds.config.last_sync > 0 {
                format!("{} 本 · {}", n, fmt_sync_age(self.opds.config.last_sync, now_ts()))
            } else { format!("{} 本", n) }
        };
        let sync_label = if self.opds.loading { "同步中" } else { "同步" };
        self.draw_button(canvas, SHELF_MAIN_X, 208, 150, 64, sync_label, FS_CONTROL, false);
        self.draw_button(canvas, SHELF_MAIN_X + 166, 208, 150, 64, "设置", FS_CONTROL, false);
        let icon_size = 30i32;
        let icon_x = SHELF_MAIN_X + 338;
        self.draw_conn_icon(canvas, icon_x, 208 + (64 - icon_size) / 2, icon_size, connected, G_INK, 255);
        let txt = self.ui_fit_text(&status_txt, FS_SECONDARY, 330);
        self.ui_draw_text(canvas, icon_x + icon_size + 10, 226, &txt, FS_SECONDARY, G_MUTED);
        let manage_label = if self.shelf_manage { "完成" } else { "管理" };
        self.draw_button(canvas, SHELF_MAIN_R - 160, 208, 160, 64, manage_label, FS_CONTROL, self.shelf_manage);

        if books.is_empty() {
            let msg = if !self.shelf_search.trim().is_empty() { "没有找到匹配的书籍" } else { "OPDS 书库还没有书" };
            let area_h = (BOTTOM_ROW_Y - 16 - 280).max(80);
            self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280, SHELF_MAIN_R - SHELF_MAIN_X, area_h, msg, FS_TITLE, 85);
            if self.shelf_search.trim().is_empty() && !self.opds.loading {
                self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280 + area_h / 2 + 40, SHELF_MAIN_R - SHELF_MAIN_X, 40, "确认 OPDS 目录可访问后点「同步」", FS_SECONDARY, G_MUTED);
            }
        } else {
            for i in 0..SHELF_LIB_ROWS {
                let idx = self.shelf_page * SHELF_LIB_ROWS + i;
                if idx >= books.len() { break; }
                let b = books[idx].clone();
                let manage = self.shelf_manage;
                let selected = manage && self.shelf_selected.contains(&b.id);
                let y = SHELF_LIB_Y0 + i as i32 * SHELF_LIB_STEP;
                draw_ui_card(canvas, SHELF_MAIN_X, y, SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H, G_BORDER, 2.0);
                if selected {
                    canvas.stroke_round_rect(SHELF_MAIN_X, y, SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H, Canvas::ui_radius(SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H), 3.0, G_INK);
                }
                let pct = self.book_percent(&b);
                let shift = if manage { 54 } else { 0 };
                if manage {
                    let bx = SHELF_MAIN_X + 20;
                    let by = y + (SHELF_LIB_ROW_H - 40) / 2;
                    if selected {
                        canvas.fill_round_rect(bx, by, 40, 40, 8, 0);
                        draw_icon(canvas, Icon::Check, bx + 6, by + 6, 28, 255);
                    } else {
                        canvas.stroke_round_rect(bx, by, 40, 40, 8, 2.5, G_BORDER);
                    }
                }
                self.draw_cover_box(canvas, SHELF_MAIN_X + SHELF_LIB_COVER_X + shift, y + SHELF_LIB_COVER_Y, SHELF_LIB_COVER_W, SHELF_LIB_COVER_H, &b);
                let tx = SHELF_MAIN_X + SHELF_LIB_TEXT_DX + shift;
                let text_max = if manage { SHELF_LIB_TEXT_MAX_MANAGE } else { SHELF_LIB_TEXT_MAX };
                let bt = clean_book_title(&b.title);
                let title = self.ui_fit_text(&bt, FS_ITEM_TITLE, text_max);
                let title_col = if manage && !selected { G_MUTED } else { G_INK };
                let title_h = self.ui_ink_height(&title, FS_ITEM_TITLE).max(1);
                let top_cy = y + 18 + title_h / 2;
                let bottom_cy = y + 173;
                self.ui_draw_text_ink(canvas, tx, top_cy, &title, FS_ITEM_TITLE, title_col);
                let author = format!("{} · ", truncate(&clean_book_author(&b.author), 14));
                let downloaded = !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file();
                let tail = if !downloaded { "需下载".to_string() } else if b.chapter_count > 0 { format!("{} 章", b.chapter_count) } else { "未解析".to_string() };
                let meta_raw = format!("{}{}", author, tail);
                let meta = self.ui_fit_text(&meta_raw, FS_SECONDARY, text_max);
                let row1_bottom = top_cy + title_h / 2;
                let bottom_top = bottom_cy - 25;
                let meta_cy = (row1_bottom + bottom_top) / 2;
                self.ui_draw_text_ink(canvas, tx, meta_cy, &meta, FS_SECONDARY, G_MUTED);
                let bar_w = 210i32;
                let bar_y = bottom_cy - 4;
                canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
                canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
                let plabel = if pct >= 100 { "已读完".to_string() } else if pct > 0 { format!("已读 {}%", pct) } else { "未读".to_string() };
                let label_x = tx + bar_w + 14;
                let label_max = if manage { (tx + text_max - label_x).max(60) } else { (1064 - 16 - label_x).max(60) };
                let plabel_fit = self.ui_fit_text(&plabel, FS_SECONDARY, label_max);
                self.ui_draw_text_ink(canvas, label_x, bottom_cy, &plabel_fit, FS_SECONDARY, G_MUTED);
                if !manage {
                    self.draw_star_icon(canvas, 1172, top_cy, 22, b.favorite);
                    self.draw_button(canvas, 1064, y + 148, 132, 50, "阅读", FS_CONTROL, true);
                }
            }
        }

        let next_x = SHELF_MAIN_R - 184;
        let prev_x = next_x - 16 - 184;
        if self.shelf_manage {
            let sel_n = self.shelf_selected.len();
            let bw = 132i32;
            let bgap = 8i32;
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, bw, BOTTOM_ROW_H, &format!("移出 {}", sel_n), FS_CONTROL, sel_n > 0);
            let page_books: Vec<&Book> = books.iter().skip(self.shelf_page * SHELF_LIB_ROWS).take(SHELF_LIB_ROWS).collect();
            let all_sel = !page_books.is_empty() && page_books.iter().all(|b| self.shelf_selected.contains(&b.id));
            let all_label = if all_sel { "取消全选" } else { "全选" };
            self.draw_button(canvas, SHELF_MAIN_X + bw + bgap, BOTTOM_ROW_Y, bw, BOTTOM_ROW_H, all_label, FS_CONTROL, false);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("{}/{}", self.shelf_page + 1, pages);
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + (bw + bgap) * 2 - bgap, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        } else {
            let sync_label = if self.opds.loading { "同步中…" } else { "同步书架" };
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, 216, BOTTOM_ROW_H, sync_label, FS_CONTROL, false);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页", self.shelf_page + 1, pages);
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + 216, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        }
    }

    pub(super) fn tap_opds_lib(&mut self, x: i32, y: i32) {
        if y >= 122 && y <= 194 && x >= SHELF_MAIN_X && x <= SHELF_MAIN_R {
            if !self.shelf_search.trim().is_empty() && x >= SHELF_MAIN_R - 110 {
                self.shelf_search.clear();
                self.shelf_page = 0;
                self.flash = true;
                return;
            }
            self.ime.clear();
            self.open_keyboard(KeyboardTarget::ShelfSearch);
            return;
        }
        if y >= 208 && y <= 272 {
            if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 150 {
                self.start_opds_sync();
                return;
            }
            if x >= SHELF_MAIN_X + 166 && x < SHELF_MAIN_X + 316 {
                self.open_opds_settings();
                return;
            }
            if x >= SHELF_MAIN_R - 160 && x <= SHELF_MAIN_R {
                self.shelf_manage = !self.shelf_manage;
                if !self.shelf_manage { self.shelf_selected.clear(); }
                self.message.clear();
                self.flash = true;
                return;
            }
        }
        let next_x = SHELF_MAIN_R - 184;
        let prev_x = next_x - 16 - 184;
        if y >= BOTTOM_ROW_Y && y < BOTTOM_ROW_Y + BOTTOM_ROW_H {
            if self.shelf_manage {
                let bw = 132i32;
                let bgap = 8i32;
                if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + bw {
                    let ids: Vec<String> = self.books.iter().filter(|b| self.shelf_selected.contains(&b.id)).map(|b| b.id.clone()).collect();
                    if ids.is_empty() {
                        self.message = "请先勾选要移出的书籍".to_string();
                        self.flash = true;
                    } else {
                        self.dialog = Some(Dialog {
                            text: format!("移出书架所选 {} 本？", ids.len()),
                            detail: "仅从本机书架移除，不会删除 OPDS 服务器上的书".to_string(),
                            action: DialogAction::RemoveBooks(ids),
                        });
                        self.flash = false;
                    }
                    return;
                }
                if x >= SHELF_MAIN_X + bw + bgap && x < SHELF_MAIN_X + bw + bgap + bw {
                    let books = self.opds_lib_books();
                    let ids: Vec<String> = books.iter().skip(self.shelf_page * SHELF_LIB_ROWS).take(SHELF_LIB_ROWS).map(|b| b.id.clone()).collect();
                    let all_sel = !ids.is_empty() && ids.iter().all(|id| self.shelf_selected.contains(id));
                    if all_sel {
                        for id in &ids { self.shelf_selected.remove(id); }
                    } else {
                        for id in ids { self.shelf_selected.insert(id); }
                    }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
            } else if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 216 {
                self.start_opds_sync();
                return;
            }
            if x >= prev_x && x < prev_x + 184 {
                if self.shelf_page > 0 {
                    self.shelf_page -= 1;
                    self.flash = true;
                }
                return;
            }
            if x >= next_x && x < next_x + 184 {
                let pages = self.opds_lib_page_count();
                if self.shelf_page + 1 < pages {
                    self.shelf_page += 1;
                    self.flash = true;
                }
                return;
            }
            if self.shelf_manage { return; }
        }
        if let Some(row) = self.shelf_lib_row_at(x, y) {
            let books = self.opds_lib_books();
            let idx = self.shelf_page * SHELF_LIB_ROWS + row;
            if let Some(b) = books.get(idx).cloned() {
                if self.shelf_manage {
                    if self.shelf_selected.contains(&b.id) { self.shelf_selected.remove(&b.id); } else { self.shelf_selected.insert(b.id); }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                let top = SHELF_LIB_Y0 + row as i32 * SHELF_LIB_STEP;
                if x >= 1136 && x < 1208 && y >= top + 20 && y < top + 84 {
                    self.toggle_favorite(&b.id);
                    return;
                }
                self.open_opds_book(&b);
            }
        }
    }
}
