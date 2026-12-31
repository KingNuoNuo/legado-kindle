//! 飞牛书库（FnReader）集成：配置、状态与 Worker 交互（方案 1 · 第 ② 步）。
//!
//! - 配置落盘 `{data}/fnreader.json`：`{ enabled, base_url, token, last_sync, report_progress, search }`；
//! - 飞牛书以普通在线书形态并入 `library.json`（`source_url` = 书源桥地址），阅读/详情/目录/进度
//!   链路复用现有在线书实现；
//! - Worker 协议：`WorkerRequest::FnReader { action, base, token, params, timeout }`，
//!   `action` = `info`（测试连接）/ `shelf`（拉书架）/ `progress`（阅读进度回传）。
//!
//! 对应清单：`design/FNREADER_SCHEME1_CHANGES.md` §2 / §5 第 2 步。

use super::*;
use base64::Engine as _;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::Value;
use std::time::Instant;

/// 飞牛书库配置（`fnreader.json`）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct FnReaderConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub last_sync: i64,
    #[serde(default = "default_true")]
    pub report_progress: bool,
    #[serde(default)]
    pub search: bool,
}

fn default_true() -> bool { true }

impl Default for FnReaderConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            token: String::new(),
            last_sync: 0,
            report_progress: true,
            search: false,
        }
    }
}

/// 飞牛书库运行状态（不落盘）。
#[derive(Clone)]
pub(super) struct FnReaderState {
    pub config: FnReaderConfig,
    /// 0 = 未配置（未启用 / 缺地址或 token）；1 = 已配置（可同步）；2 = 最近一次连接失败
    pub status: u8,
    pub error: String,
    pub loading: bool,
    /// `/api/m/info` 返回的 FnReader 版本
    pub version: String,
    pub test_result: String,
    pub test_ok: bool,
    /// 用户点开关尝试开启：测试连接成功后才真正启用
    pub enable_on_test_ok: bool,
    /// 设置子页当前编辑的输入框：0 无 / 1 服务器地址 / 2 访问令牌
    pub input_field: u8,
    /// 设置子页返回目标
    pub back: Screen,
    /// M2 进度回传节流 / 去重：最近一次回传的 book_id、章号、偏移、时间戳
    pub last_report_book: String,
    pub last_report_chapter: usize,
    pub last_report_offset: usize,
    pub last_report_at: i64,
}

impl Default for FnReaderState {
    fn default() -> Self {
        Self {
            config: FnReaderConfig::default(),
            status: 0,
            error: String::new(),
            loading: false,
            version: String::new(),
            test_result: String::new(),
            test_ok: false,
            enable_on_test_ok: false,
            input_field: 0,
            back: Screen::Shelf,
            last_report_book: String::new(),
            last_report_chapter: 0,
            last_report_offset: 0,
            last_report_at: 0,
        }
    }
}

/// FNV-1a 64 位 → 16 位十六进制：给飞牛书生成稳定 id（只依赖 FnReader 的 bookUrl，token/base 变化不变）。
fn fnreader_id(book_url: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in book_url.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("fnr_{h:016x}")
}

fn fnreader_b64url(s: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s.as_bytes())
}

fn fnreader_enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

/// 书源桥地址：`{base}/api/m/legado`（去末尾 `/`；未配置返回空串）。
pub(super) fn fnreader_source_url_of(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    if b.is_empty() { String::new() } else { format!("{b}/api/m/legado") }
}

/// 书源桥详情地址：`/api/m/legado/book?token=…&u=<b64url(bookUrl)>&s=<b64url(origin)>&n=<name>`。
pub(super) fn fnreader_book_url(base: &str, token: &str, book_url: &str, origin: &str, name: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    format!(
        "{b}/api/m/legado/book?token={}&u={}&s={}&n={}",
        fnreader_enc(token.trim()),
        fnreader_b64url(book_url),
        fnreader_b64url(origin),
        fnreader_enc(name)
    )
}

/// 封面代理地址：`/api/m/cover?token=…&url=<encoded bookUrl>`。
pub(super) fn fnreader_cover_url(base: &str, token: &str, book_url: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    format!("{b}/api/m/cover?token={}&url={}", fnreader_enc(token.trim()), fnreader_enc(book_url))
}

/// 从书源桥地址 `/api/m/legado/book?token=…&u=<b64url>&s=<b64url>&n=<name>` 里还原 FnReader 的原始 bookUrl。
/// 进度回传（`POST /api/m/progress`）要的是 FnReader 书架上的原始 bookUrl，不是书源桥地址。
pub(super) fn fnreader_original_book_url(bridge_url: &str) -> Option<String> {
    let query = bridge_url.split_once('?')?.1;
    let u = query.split('&').find_map(|kv| kv.strip_prefix("u="))?;
    let u = u.split('#').next().unwrap_or(u).trim();
    // 兼容 url-safe / 标准 base64 以及有无 padding（旧桥地址可能带 + / 和 =）
    let norm: String = u
        .chars()
        .filter(|c| *c != '=')
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            other => other,
        })
        .collect();
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(norm.as_bytes()).ok()?;
    let s = String::from_utf8(raw).ok()?;
    if s.is_empty() { None } else { Some(s) }
}

/// 把 `/api/m/shelf` 的 `books` 合并进本地书库：
/// - 新书：映射成在线书（`is_online=true`、`format="fnnas"`、`source_url` = 书源桥、
///   `progress.chapter` = durChapterIndex、`last_read` 按 shelf 顺序递减）；
/// - 已有书（按 `id` 匹配，token/base 变化也能命中）：刷新元数据 / 章节数 / 书源桥地址，
///   **保留本地进度**（进度回传是后续步骤，避免远端 durChapterIndex 把本地进度回退）；
/// - 返回应用到的条目数。
pub(super) fn merge_fnreader_shelf(lib: &mut Vec<Book>, shelf: &Value, base: &str, token: &str, now: i64) -> usize {
    let source_url = fnreader_source_url_of(base);
    if source_url.is_empty() { return 0; }
    let Some(items) = shelf.get("books").and_then(Value::as_array) else { return 0; };
    let mut applied = 0usize;
    for (idx, item) in items.iter().enumerate() {
        let Some(book_url) = item.get("bookUrl").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else { continue; };
        let name = item.get("name").and_then(Value::as_str).unwrap_or("").trim();
        if name.is_empty() { continue; }
        let author = item.get("author").and_then(Value::as_str).unwrap_or("").trim();
        let origin = item.get("origin").and_then(Value::as_str).unwrap_or("");
        let intro = item.get("intro").and_then(Value::as_str).unwrap_or("").trim();
        let last_chapter = item.get("lastChapter").and_then(Value::as_str).unwrap_or("").trim();
        let total = item.get("totalChapterNum").and_then(Value::as_i64).unwrap_or(0).max(0) as usize;
        let dur = item.get("durChapterIndex").and_then(Value::as_i64).unwrap_or(0).max(0) as usize;
        let dur_pos = item.get("durChapterPos").and_then(Value::as_i64).unwrap_or(0).max(0) as usize;
        let id = fnreader_id(book_url);
        let bridge_url = fnreader_book_url(base, token, book_url, origin, name);
        let cover_url = fnreader_cover_url(base, token, book_url);
        if let Some(existing) = lib.iter_mut().find(|b| b.id == id) {
            if !name.is_empty() { existing.title = name.to_string(); }
            if !author.is_empty() { existing.author = author.to_string(); }
            if !intro.is_empty() { existing.intro = intro.to_string(); }
            if !last_chapter.is_empty() { existing.latest_chapter = last_chapter.to_string(); }
            if total > 0 { existing.chapter_count = total; }
            existing.is_online = true;
            existing.format = "fnnas".to_string();
            existing.book_url = bridge_url;
            existing.source_url = source_url.clone();
            existing.cover_url = cover_url;
        } else {
            lib.push(Book {
                id,
                title: name.to_string(),
                author: author.to_string(),
                format: "fnnas".to_string(),
                source_path: String::new(),
                chapter_count: total,
                added_at: now,
                last_read: now - idx as i64,
                progress: ReadingProgress {
                    chapter: dur.min(total.saturating_sub(1)),
                    // 新书沿用 FnReader 书架上的章内位置（durChapterPos），首次打开即接着手机上的进度
                    char_offset: dur_pos,
                    percent: if total > 0 { ((dur.min(total) as f32 / total as f32) * 100.0).floor().clamp(0.0, 99.0) as u8 } else { 0 },
                },
                bookmarks: Vec::new(),
                is_online: true,
                book_url: bridge_url,
                toc_url: String::new(),
                source_url: source_url.clone(),
                intro: intro.to_string(),
                cover_url,
                latest_chapter: last_chapter.to_string(),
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

impl App {
    fn fnreader_path(&self) -> std::path::PathBuf {
        self.store.dir.join("fnreader.json")
    }

    /// 启动时读取 `fnreader.json`；损坏/缺失按默认值处理。
    pub(super) fn load_fnreader_config(&mut self) {
        let cfg = fs::read_to_string(self.fnreader_path())
            .ok()
            .and_then(|s| serde_json::from_str::<FnReaderConfig>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        self.fnreader.config = cfg;
        self.fnreader.status = if self.fnreader_configured() { 1 } else { 0 };
        self.fnreader.error.clear();
        self.fnreader.loading = false;
        // 旧版落盘的飞牛书 format 还是 "online"：启动时一次性迁移为 "fnnas"（徽标/列表显示一致）
        let src = self.fnreader_source_url();
        if !src.is_empty() {
            let mut changed = false;
            for b in self.books.iter_mut() {
                if b.source_url == src && b.format != "fnnas" {
                    b.format = "fnnas".to_string();
                    changed = true;
                }
            }
            if changed { self.store.save_library(&self.books); }
        }
    }

    /// 左栏「飞牛书库」开关：切换启用状态并落盘。
    pub(super) fn toggle_fnreader_enabled(&mut self) {
        if self.fnreader.config.enabled {
            self.fnreader.config.enabled = false;
            self.fnreader.enable_on_test_ok = false;
            self.fnreader.error.clear();
            self.fnreader.status = 0;
            self.save_fnreader_config();
            self.message = "飞牛书库：已关闭".to_string();
            self.flash = true;
            return;
        }
        // 开启前必须地址与令牌齐全，并实际连接成功后才允许打开
        if self.fnreader.config.base_url.trim().is_empty() || self.fnreader.config.token.trim().is_empty() {
            self.fnreader.config.enabled = false;
            self.fnreader.enable_on_test_ok = false;
            self.save_fnreader_config();
            self.open_fnreader_settings();
            self.message = "请先填写服务器地址与访问令牌".to_string();
            self.flash = true;
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        self.fnreader.enable_on_test_ok = true;
        self.start_fnreader_test();
        if self.pending.is_none() {
            self.fnreader.enable_on_test_ok = false;
            self.message = "飞牛书库连接失败，未开启".to_string();
        } else {
            self.message = "飞牛书库：正在连接…".to_string();
        }
        self.flash = true;
    }

    pub(super) fn save_fnreader_config(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.fnreader.config) {
            let _ = crate::fsutil::write_atomic_str(&self.fnreader_path(), &s);
        }
    }

    /// 已启用且地址与令牌都非空。
    pub(super) fn fnreader_configured(&self) -> bool {
        self.fnreader.config.enabled
            && !self.fnreader.config.base_url.trim().is_empty()
            && !self.fnreader.config.token.trim().is_empty()
    }

    pub(super) fn fnreader_source_url(&self) -> String {
        fnreader_source_url_of(&self.fnreader.config.base_url)
    }

    pub(super) fn is_fnreader_book(&self, b: &Book) -> bool {
        let src = self.fnreader_source_url();
        !src.is_empty() && b.source_url == src
    }

    /// 书库侧栏「飞牛书库」计数：`self.books` 里 `source_url` 为书源桥的书。
    pub(super) fn fnreader_book_count(&self) -> usize {
        let src = self.fnreader_source_url();
        if src.is_empty() { return 0; }
        self.books.iter().filter(|b| b.source_url == src).count()
    }

    /// 书库「飞牛书库」视图列表：只取飞牛书，应用搜索词与排序（跳过喜爱 / 收藏夹 / 分类过滤）。
    pub(super) fn fnreader_lib_books(&self) -> Vec<Book> {
        let src = self.fnreader_source_url();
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

    /// 发起书架同步（`/api/m/shelf`，异步 job）。
    pub(super) fn start_fnreader_sync(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        if !self.fnreader_configured() {
            self.message = "请先启用飞牛书库并填写地址与令牌".to_string();
            self.flash = true;
            return;
        }
        // 书源桥缺失（换过服务端地址或清过书源）：同步前先补拉一次书源，保证列表里的书能打开
        let bridge = self.fnreader_source_url();
        if !bridge.is_empty()
            && !self.sources.iter().any(|s| {
                s.get("bookSourceUrl").and_then(Value::as_str).map(str::trim) == Some(bridge.as_str())
            })
        {
            self.ensure_fnreader_source();
        }
        let started = Instant::now();
        let req = WorkerRequest::FnReader {
            action: "shelf".to_string(),
            base: self.fnreader.config.base_url.trim().to_string(),
            token: self.fnreader.config.token.trim().to_string(),
            params: serde_json::json!({}),
            timeout: 20,
        };
        self.fnreader.loading = true;
        self.fnreader.error.clear();
        self.message = "正在同步飞牛书库…".to_string();
        self.flash = true;
        let ok = self.send_job(PendingJob::FnReaderShelf { started }, req, Duration::from_secs(25));
        if !ok {
            self.fnreader.loading = false;
            self.fnreader.status = 2;
            self.fnreader.error = "后台任务启动失败".to_string();
            self.message = "飞牛书库同步失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    pub(super) fn finish_fnreader_shelf(&mut self, started: Instant, res: Result<Value, String>) {
        self.fnreader.loading = false;
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::FNREADER_NET.on_success();
                let now = now_ts();
                let mut lib = self.store.load_library();
                let applied = merge_fnreader_shelf(
                    &mut lib,
                    &v,
                    &self.fnreader.config.base_url,
                    &self.fnreader.config.token,
                    now,
                );
                self.store.save_library(&lib);
                self.books = lib;
                self.fnreader.config.last_sync = now;
                self.save_fnreader_config();
                self.fnreader.status = 1;
                self.fnreader.error.clear();
                self.message = format!("飞牛书库已同步 · {} 本（{} ms）", applied, ms);
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) { remote_backoff::FNREADER_NET.on_failure(now_ts()); }
                self.fnreader.status = 2;
                self.fnreader.error = e.clone();
                self.message = format!("飞牛书库同步失败：{}", truncate(&e, 30));
            }
        }
        self.flash = true;
    }

    /// 测试连接（`/api/m/info`）：成功后再导入书源桥并按需触发一次同步。
    pub(super) fn start_fnreader_test(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let base = self.fnreader.config.base_url.trim().to_string();
        let token = self.fnreader.config.token.trim().to_string();
        if base.is_empty() || token.is_empty() {
            self.fnreader.test_result = "请先填写服务器地址与访问令牌".to_string();
            self.fnreader.test_ok = false;
            self.flash = true;
            return;
        }
        let started = Instant::now();
        let req = WorkerRequest::FnReader {
            action: "info".to_string(),
            base,
            token,
            params: serde_json::json!({}),
            timeout: 15,
        };
        self.fnreader.test_result = "正在测试…".to_string();
        self.fnreader.test_ok = false;
        self.message.clear();
        self.flash = true;
        let ok = self.send_job(PendingJob::FnReaderTest { started }, req, Duration::from_secs(20));
        if !ok {
            self.fnreader.test_result = "测试失败：后台任务启动失败".to_string();
            self.fnreader.enable_on_test_ok = false;
            self.flash = true;
        }
    }

    pub(super) fn finish_fnreader_test(&mut self, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::FNREADER_NET.on_success();
                let version = v.get("version").and_then(Value::as_str).unwrap_or("").trim().to_string();
                self.fnreader.test_result = if version.is_empty() {
                    format!("连接成功 · {} ms", ms)
                } else {
                    format!("成功 · FnReader {} · {} ms", version, ms)
                };
                self.fnreader.version = version;
                self.fnreader.test_ok = true;
                self.fnreader.status = 1;
                self.fnreader.error.clear();
                if self.fnreader.enable_on_test_ok {
                    self.fnreader.enable_on_test_ok = false;
                    self.fnreader.config.enabled = true;
                    self.save_fnreader_config();
                    self.message = "飞牛书库：已开启".to_string();
                }
                // 连接成功后顺手把书源桥导入 sources.json，并按需同步一次书架。
                self.ensure_fnreader_source();
                if self.fnreader_configured() {
                    self.start_fnreader_sync();
                }
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) { remote_backoff::FNREADER_NET.on_failure(now_ts()); }
                let enabling = self.fnreader.enable_on_test_ok;
                self.fnreader.enable_on_test_ok = false;
                self.fnreader.test_result = format!("失败：{}", truncate(&e, 40));
                self.fnreader.test_ok = false;
                self.fnreader.status = 2;
                self.fnreader.error = e.clone();
                if enabling {
                    self.fnreader.config.enabled = false;
                    self.save_fnreader_config();
                    self.message = format!("飞牛书库连接失败，未开启：{}", truncate(&e, 30));
                }
            }
        }
        self.flash = true;
    }

    /// 拉取 `/api/m/booksource?token=…` 并合并进 `sources.json`（按 `bookSourceUrl` 覆盖，`enabled=true`）。
    ///
    /// 走 `pooled_request` 同步请求：只在「测试连接成功」时触发，局域网毫秒级；失败只记日志，
    /// 不阻断书架同步（阅读时再报「未找到对应书源」）。
    pub(super) fn ensure_fnreader_source(&mut self) -> bool {
        let base = self.fnreader.config.base_url.trim().trim_end_matches('/').to_string();
        let token = self.fnreader.config.token.trim().to_string();
        if base.is_empty() || token.is_empty() { return false; }
        let url = format!("{base}/api/m/booksource?token={}", fnreader_enc(&token));
        let text = match crate::worker::pooled_request(
            &self.store.root,
            WorkerRequest::HttpGet { url, timeout: 20 },
            Duration::from_secs(25),
        ) {
            Ok(v) => v.as_str().unwrap_or("").to_string(),
            Err(e) => {
                eprintln!("fnreader booksource fetch failed: {e}");
                return false;
            }
        };
        let items = match Self::parse_source_payload(&text) {
            Ok(items) => items,
            Err(e) => {
                eprintln!("fnreader booksource parse failed: {e}");
                return false;
            }
        };
        let mut merged = 0usize;
        for mut src in items {
            let url = src.get("bookSourceUrl").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let name = src.get("bookSourceName").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if url.is_empty() || name.is_empty() { continue; }
            if let Some(obj) = src.as_object_mut() {
                obj.insert("enabled".to_string(), Value::Bool(true));
            }
            if let Some(pos) = self.sources.iter().position(|s| {
                s.get("bookSourceUrl").and_then(Value::as_str).map(str::trim) == Some(url.as_str())
            }) {
                self.sources[pos] = src;
            } else {
                self.sources.push(src);
            }
            merged += 1;
        }
        if merged > 0 {
            self.store.save_sources(&self.sources);
        } else {
            eprintln!("fnreader booksource: no source merged");
        }
        merged > 0
    }

    // ===== 阅读进度回传（M2：POST /api/m/progress）=====

    /// 当前阅读位置（book_id, chapter, offset, 章标题）；不在正文页返回 None。
    pub(super) fn current_reading_progress(&self) -> Option<(String, usize, usize, String)> {
        let r = self.reader.as_ref()?;
        let offset = r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0);
        let title = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
        Some((r.book_id.clone(), r.chapter, offset, title))
    }

    /// 进度回传闸门：只在「已启用 + 开启回传 + 当前书是飞牛书」时放行，并完成去重与节流。
    ///
    /// - 书 + 章 + 偏移与上次回传一致 → 跳过；
    /// - 同一本书 5 秒内重复触发 → 非强制（翻页/定时落盘）跳过，强制（切书/返回/休眠/退出）放行；
    /// - 换书不受节流限制（立即回传上一本的位置）；
    /// - 放行时更新 last_report_*，返回 (FnReader 原始 bookUrl, base, token)。
    pub(super) fn fnreader_progress_gate(
        &mut self,
        book_id: &str,
        chapter: usize,
        offset: usize,
        force: bool,
    ) -> Option<(String, String, String)> {
        if !self.fnreader_configured() || !self.fnreader.config.report_progress {
            return None;
        }
        let book = self.books.iter().find(|b| b.id == book_id)?;
        if !self.is_fnreader_book(book) {
            return None;
        }
        let book_url = fnreader_original_book_url(&book.book_url)?;
        let now = now_ts();
        // 服务连不上/鉴权失败后的退避期内不再发起后台回传（省电，等退避结束按新位置重试）
        if remote_backoff::FNREADER_NET.blocked(now) { return None; }
        let same_book = self.fnreader.last_report_book == book_id;
        let same_pos = same_book
            && self.fnreader.last_report_chapter == chapter
            && self.fnreader.last_report_offset == offset;
        if same_pos {
            return None;
        }
        if !force && same_book && now - self.fnreader.last_report_at < 5 {
            return None;
        }
        self.fnreader.last_report_book = book_id.to_string();
        self.fnreader.last_report_chapter = chapter;
        self.fnreader.last_report_offset = offset;
        self.fnreader.last_report_at = now;
        Some((
            book_url,
            self.fnreader.config.base_url.trim().to_string(),
            self.fnreader.config.token.trim().to_string(),
        ))
    }

    /// 回传当前阅读位置（force=true 跳过 5 秒节流，仍做位置去重）。
    pub(super) fn report_fnreader_progress(&mut self, force: bool) {
        let Some((book_id, chapter, offset, title)) = self.current_reading_progress() else { return; };
        self.report_fnreader_progress_for(&book_id, chapter, offset, &title, force);
    }

    /// 回传指定书的位置：独立线程 + worker 池，不占用 self.pending（正文加载要留着它）。
    /// 失败只记日志，不打断阅读、不改连接状态。
    pub(super) fn report_fnreader_progress_for(
        &mut self,
        book_id: &str,
        chapter: usize,
        offset: usize,
        title: &str,
        force: bool,
    ) {
        let Some((book_url, base, token)) = self.fnreader_progress_gate(book_id, chapter, offset, force) else {
            return;
        };
        let root = self.store.root.clone();
        let params = serde_json::json!({
            "bookUrl": book_url,
            "index": chapter,
            "pos": offset,
            "title": title,
        });
        let req = WorkerRequest::FnReader {
            action: "progress".to_string(),
            base,
            token,
            params,
            timeout: 6,
        };
        let spawned = std::thread::Builder::new()
            .name("legado-fnreader-progress".to_string())
            .spawn(move || {
                match crate::worker::pooled_request(&root, req, Duration::from_secs(10)) {
                    Ok(_) => { remote_backoff::FNREADER_NET.on_success(); eprintln!("fnreader progress reported"); }
                    Err(e) => {
                        let d = remote_backoff::FNREADER_NET.on_failure(now_ts());
                        eprintln!("fnreader progress failed: {e}（{}s 后重试）", d);
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("fnreader progress spawn failed: {e}");
        }
    }

    /// 退出前同步回传（短超时阻塞，进程即将结束，不能依赖后台线程）。
    pub(super) fn flush_fnreader_progress_blocking(&mut self) {
        let Some((book_id, chapter, offset, title)) = self.current_reading_progress() else { return; };
        let Some((book_url, base, token)) = self.fnreader_progress_gate(&book_id, chapter, offset, true) else {
            return;
        };
        let params = serde_json::json!({
            "bookUrl": book_url,
            "index": chapter,
            "pos": offset,
            "title": title,
        });
        let req = WorkerRequest::FnReader {
            action: "progress".to_string(),
            base,
            token,
            params,
            timeout: 4,
        };
        match crate::worker::pooled_request(&self.store.root, req, Duration::from_secs(6)) {
            Ok(_) => remote_backoff::FNREADER_NET.on_success(),
            Err(e) => {
                let d = remote_backoff::FNREADER_NET.on_failure(now_ts());
                eprintln!("fnreader progress flush failed: {e}（{}s 后重试）", d);
            }
        }
    }

    // ===== 飞牛书库列表（第 ⑤ 步）=====

    fn fnreader_status_line(&self) -> String {
        if self.fnreader.loading {
            return "正在同步飞牛书库…".to_string();
        }
        if self.fnreader.status == 2 && !self.fnreader.error.is_empty() {
            return truncate(&self.fnreader.error, 22);
        }
        let n = self.fnreader_book_count();
        let age = if self.fnreader.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.fnreader.config.last_sync, now_ts()))
        } else {
            "尚未同步".to_string()
        };
        format!("已连接 · {} 本 · {}", n, age)
    }

    fn fnreader_lib_page_count(&self) -> usize {
        let n = self.fnreader_lib_books().len();
        ((n + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1)
    }

    /// 飞牛书库列表（书库主区，已配置时）：搜索框 + 状态行（同步 / 设置 / 管理）+ 5 行列表 + 底部「同步书架」栏 / 管理模式。
    pub(super) fn render_fnreader_lib(&mut self, canvas: &mut Canvas) {
        let books = self.fnreader_lib_books();
        let pages = ((books.len() + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1);
        if self.shelf_page >= pages { self.shelf_page = pages - 1; }

        // 搜索框（与书库一致）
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
            self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, "搜索飞牛书库 / 书名 / 作者", FS_BODY, G_MUTED);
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

        // 操作行：同步 / 设置 / 状态图标 + 本数 / 管理
        let connected = self.fnreader_configured() && self.fnreader.status != 2;
        let status_txt = if self.fnreader.loading {
            "同步中…".to_string()
        } else if self.fnreader.status == 2 && !self.fnreader.error.is_empty() {
            truncate(&self.fnreader.error, 16)
        } else {
            let n = self.fnreader_book_count();
            if self.fnreader.config.last_sync > 0 {
                format!("{} 本 · {}", n, fmt_sync_age(self.fnreader.config.last_sync, now_ts()))
            } else { format!("{} 本", n) }
        };
        let sync_label = if self.fnreader.loading { "同步中" } else { "同步" };
        self.draw_button(canvas, SHELF_MAIN_X, 208, 150, 64, sync_label, FS_CONTROL, false);
        self.draw_button(canvas, SHELF_MAIN_X + 166, 208, 150, 64, "设置", FS_CONTROL, false);
        let icon_size = 30i32;
        let icon_x = SHELF_MAIN_X + 338;
        self.draw_conn_icon(canvas, icon_x, 208 + (64 - icon_size) / 2, icon_size, connected, G_INK, 255);
        let txt = self.ui_fit_text(&status_txt, FS_META, 330);
        self.ui_draw_text(canvas, icon_x + icon_size + 10, 226, &txt, FS_META, G_MUTED);
        let manage_label = if self.shelf_manage { "完成" } else { "管理" };
        self.draw_button(canvas, SHELF_MAIN_R - 160, 208, 160, 64, manage_label, FS_CONTROL, self.shelf_manage);

        // 列表
        if books.is_empty() {
            let msg = if !self.shelf_search.trim().is_empty() { "没有找到匹配的书籍" } else { "飞牛书库还没有书" };
            let area_h = (BOTTOM_ROW_Y - 16 - 280).max(80);
            self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280, SHELF_MAIN_R - SHELF_MAIN_X, area_h, msg, FS_TITLE, 85);
            if self.shelf_search.trim().is_empty() && !self.fnreader.loading {
                self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280 + area_h / 2 + 40, SHELF_MAIN_R - SHELF_MAIN_X, 40, "在 FnReader 上添加书籍后点「同步」", FS_META, G_MUTED);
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
                let tail = if b.chapter_count > 0 { format!("{} 章", b.chapter_count) } else { "章节未获取".to_string() };
                let meta_raw = format!("{}{}", author, tail);
                let meta = self.ui_fit_text(&meta_raw, FS_META, text_max);
                let row1_bottom = top_cy + title_h / 2;
                let bottom_top = bottom_cy - 25;
                let meta_cy = (row1_bottom + bottom_top) / 2;
                self.ui_draw_text_ink(canvas, tx, meta_cy, &meta, FS_META, G_MUTED);
                let bar_w = 210i32;
                let bar_y = bottom_cy - 4;
                canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
                canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
                let plabel = if pct >= 100 { "已读完".to_string() } else if pct > 0 { format!("已读 {}%", pct) } else { "未读".to_string() };
                let label_x = tx + bar_w + 14;
                let label_max = if manage { (tx + text_max - label_x).max(60) } else { (1064 - 16 - label_x).max(60) };
                let plabel_fit = self.ui_fit_text(&plabel, FS_META, label_max);
                self.ui_draw_text_ink(canvas, label_x, bottom_cy, &plabel_fit, FS_META, G_MUTED);
                if !manage {
                    self.draw_star_icon(canvas, 1172, top_cy, 22, b.favorite);
                    self.draw_button(canvas, 1064, y + 148, 132, 50, "阅读", FS_CONTROL, true);
                }
            }
        }

        // 底部操作栏：普通模式「同步书架 / 上一页 / 下一页」；管理模式「移出 / 全选本页 / 上一页 / 下一页」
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
            let sync_label = if self.fnreader.loading { "同步中…" } else { "同步书架" };
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, 216, BOTTOM_ROW_H, sync_label, FS_CONTROL, false);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页", self.shelf_page + 1, pages);
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + 216, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        }
    }

    /// 飞牛书库列表的点击：搜索框、状态行（同步 / 设置 / 管理）、列表行、底部栏（同步书架 / 移出 / 全选 / 翻页）。
    pub(super) fn tap_fnreader_lib(&mut self, x: i32, y: i32) {
        // 搜索框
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
        // 状态行按钮：同步 / 设置 / 管理
        if y >= 208 && y <= 272 {
            if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 150 {
                self.start_fnreader_sync();
                return;
            }
            if x >= SHELF_MAIN_X + 166 && x < SHELF_MAIN_X + 316 {
                self.open_fnreader_settings();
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
        // 底部操作栏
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
                            detail: "仅从本机书架移除，不会删除 FnReader 上的书".to_string(),
                            action: DialogAction::RemoveBooks(ids),
                        });
                        self.flash = false;
                    }
                    return;
                }
                if x >= SHELF_MAIN_X + bw + bgap && x < SHELF_MAIN_X + bw + bgap + bw {
                    let books = self.fnreader_lib_books();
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
                self.start_fnreader_sync();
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
                let pages = self.fnreader_lib_page_count();
                if self.shelf_page + 1 < pages {
                    self.shelf_page += 1;
                    self.flash = true;
                }
                return;
            }
            if self.shelf_manage { return; }
        }
        // 列表行
        if let Some(row) = self.shelf_lib_row_at(x, y) {
            let books = self.fnreader_lib_books();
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
                self.open_fnreader_book(&b);
            }
        }
    }

    /// 打开飞牛书：本地已有目录缓存直接进正文；否则先拉一次书源目录落盘，再由 OpenBook 分支进入正文。
    fn open_fnreader_book(&mut self, b: &Book) {
        let has_toc = self.store.load_chapters(&b.id).map(|c| !c.is_empty()).unwrap_or(false);
        if has_toc {
            self.open_book(&b.id);
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let source = match self.source_from_json(&b.source_url) {
            Some(s) => s,
            None => {
                self.message = "找不到飞牛书库书源，请先到设置页测试连接".to_string();
                self.flash = true;
                return;
            }
        };
        let book_url = absolute_url(&source.book_source_url, &b.book_url);
        let req = WorkerRequest::BookBundle { source: self.source_value(&source), book_url: book_url.clone() };
        self.message = format!("正在获取《{}》目录…", truncate(&clean_book_title(&b.title), 14));
        self.flash = true;
        let started = self.send_job(
            PendingJob::BookBundle {
                purpose: BundlePurpose::OpenBook { book_id: b.id.clone() },
                book_url,
                origin: self.screen,
            },
            req,
            Duration::from_secs(45),
        );
        if started {
            self.load_modal = Some(LoadModal {
                title: clean_book_title(&b.title),
                stage: "正在获取书籍目录".to_string(),
                kind: 0,
                started: std::time::Instant::now(),
                percent: None,
                frame: 0,
            });
            self.flash = true;
        } else {
            self.message = "无法启动后台任务".to_string();
            self.flash = true;
        }
    }

    // ===== 未连接引导页 & 设置子页（第 ④ 步）=====

    fn fnreader_back_to(&mut self) {
        self.screen = self.fnreader.back;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn open_fnreader_settings(&mut self) {
        self.fnreader.back = self.screen;
        self.fnreader.input_field = 0;
        self.message.clear();
        self.screen = Screen::FnReaderSettings;
        self.flash = true;
    }

    /// 未连接引导页（书库主区）：一张卡片 + 「测试并连接」按钮；点击逻辑在 `tap_shelf_lib`。
    pub(super) fn render_fnreader_guide(&mut self, canvas: &mut Canvas) {
        const GX: i32 = SHELF_MAIN_X;
        const GW: i32 = SHELF_MAIN_R - SHELF_MAIN_X;
        draw_ui_card(canvas, GX, 288, GW, 560, G_BORDER, 2.0);
        let cx = GX + GW / 2;
        // 图标：黑底圆角「飞」
        canvas.fill_round_rect(cx - 60, 340, 120, 120, 26, 0);
        let gw = self.ui_text_width("飞", 72) as i32;
        self.ui_draw_text_ink(canvas, cx - gw / 2, 400, "飞", FS_DISPLAY, 255);
        let title = "连接飞牛书库";
        let tw = self.ui_font.text_width(title, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, cx - tw / 2, 486, title, FS_TITLE, G_INK);
        self.ui_draw_text_centered(canvas, GX, 540, GW, 40, "在 NAS 上运行 FnReader，把书架、缓存和进度带到书库。", FS_META, G_MUTED);
        self.draw_button(canvas, 566, 630, 408, 84, "测试并连接", FS_CONTROL, true);
        self.ui_draw_text_centered(canvas, GX, 760, GW, 40, "也可从「我的 → 飞牛书库」进入设置子页", FS_META, G_MUTED);
    }

    fn fnreader_status_title(&self) -> &'static str {
        match self.fnreader.status {
            1 => "已连接",
            2 => "连接失败",
            _ => "未连接",
        }
    }

    /// 设置子页的一行：标题 + 右侧值 / 开关 + 说明。
    fn fnreader_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, value: &str, sub: &str, toggle: Option<bool>) {
        draw_ui_card(canvas, 56, y, 1160, 104, G_BORDER, 2.0);
        let max_w = if toggle.is_some() { 760 } else { 620 };
        let val = if value.is_empty() { String::new() } else { self.ui_fit_text(value, FS_BODY, max_w) };
        let label_max = if val.is_empty() { 1100 } else { 1160 - 56 - max_w - 24 };
        let label_fit = self.ui_fit_text(label, FS_BODY, label_max.max(120));
        let s = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_META, 1100) };
        let mut h1 = self.ui_ink_height(&label_fit, FS_BODY);
        if !val.is_empty() { h1 = h1.max(self.ui_ink_height(&val, FS_BODY)); }
        let (cy1, cy2) = self.ui_pair_centers_first_h(y, 104, h1, &s, FS_META);
        self.ui_draw_text_ink(canvas, 84, cy1, &label_fit, FS_BODY, G_INK);
        if !val.is_empty() {
            self.ui_draw_text_ink_right(canvas, 56 + 1160 - 28, cy1, &val, FS_BODY, G_INK2);
        }
        if !s.is_empty() {
            self.ui_draw_text_ink(canvas, 84, cy2, &s, FS_META, G_MUTED_SOFT);
        }
        if let Some(on) = toggle {
            self.draw_toggle_switch(canvas, 56 + 1160 - 28 - 92, y + (104 - 48) / 2, on);
        }
    }

    pub(super) fn render_fnreader_settings(&mut self, canvas: &mut Canvas) {
        draw_icon(canvas, Icon::Back, 44, 14, 68, 0);
        self.ui_font.draw_text(canvas, 126, 22, "飞牛书库", FS_TITLE, G_INK);
        let meta = "FnReader";
        let mw = self.ui_font.text_width(meta, FS_META) as i32;
        self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);

        // 状态卡：服务名 + 连接状态（右侧）+ 详情（错误 / 版本 + 地址）+ 启用开关
        draw_ui_card(canvas, 56, 118, 1160, 140, G_BORDER, 2.0);
        let status = self.fnreader.status;
        let status_title = self.fnreader_status_title();
        let name = "飞牛书库";
        self.ui_font.draw_text(canvas, 84, 142, name, FS_TITLE, G_INK);
        let nw = self.ui_font.text_width(name, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, 84 + nw + 18, 150, status_title, FS_META, if status == 2 { G_INK } else { G_MUTED });
        // 先把要用的字段拷成 owned，避免与后面的 &mut self 绘制调用冲突
        let err = self.fnreader.error.clone();
        let version = self.fnreader.version.clone();
        let base: String = self.fnreader.config.base_url.trim().to_string();
        let enabled = self.fnreader.config.enabled;
        let detail = if status == 2 && !err.is_empty() {
            truncate(&err, 40)
        } else if !version.is_empty() && !base.is_empty() {
            format!("FnReader {} · {}", version, base)
        } else if !base.is_empty() {
            base.clone()
        } else {
            "填写服务器地址与访问令牌后点「测试连接」".to_string()
        };
        let d = self.ui_fit_text(&detail, FS_META, 900);
        self.ui_draw_text(canvas, 84, 196, &d, FS_META, G_MUTED);
        // 顶部状态卡：胶囊开关（与列表里的开关一致）
        self.draw_toggle_switch(canvas, 56 + 1160 - 28 - 92, 118 + (140 - 48) / 2, enabled);

        let base_val = if base.is_empty() { "未设置".to_string() } else { base };
        let tok = self.fnreader.config.token.trim();
        let tok_val = if tok.is_empty() { "未设置".to_string() } else { format!("已保存（{} 位）", tok.chars().count()) };
        let test_val = if self.fnreader.test_result.is_empty() { "点击测试（/api/m/info）".to_string() } else { self.fnreader.test_result.clone() };
        let sync_val = if self.fnreader.loading {
            "同步中…".to_string()
        } else if self.fnreader.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.fnreader.config.last_sync, now_ts()))
        } else {
            "未同步".to_string()
        };
        let rows: [(String, String, &str, Option<bool>); 7] = [
            ("服务器地址".to_string(), base_val, "点击编辑 · 局域网地址；也可在网页端「在线资源」填写", None),
            ("访问令牌".to_string(), tok_val, "点击编辑 · FnReader「设置 → 手机接入」查看；也可在网页填写", None),
            ("测试连接".to_string(), test_val, "校验地址与令牌（/api/m/info）；成功后导入书源桥并同步书架", None),
            ("启用飞牛书库".to_string(), String::new(), "关闭后书架隐藏「飞牛书库」来源并停用同步", Some(self.fnreader.config.enabled)),
            ("同步书架".to_string(), sync_val, "立即拉取 /api/m/shelf 合并到本机书架", None),
            ("回传阅读进度".to_string(), String::new(), "翻章 / 退出时写回 durChapterIndex（后续步骤启用）", Some(self.fnreader.config.report_progress)),
            ("跨书源搜索".to_string(), String::new(), "在发现页搜索 FnReader 书源（可选）", Some(self.fnreader.config.search)),
        ];
        for (i, (label, value, sub, tg)) in rows.iter().enumerate() {
            let y = 286 + i as i32 * 116;
            let value = if i == 2 && self.fnreader.test_result.starts_with("失败") { truncate(value, 34) } else { value.clone() };
            self.fnreader_row(canvas, y, label, &value, sub, *tg);
        }
        self.ui_draw_text(canvas, 56, 1112, "令牌只保存在本机配置（fnreader.json）；FnReader 需与 Kindle 同一局域网可访问。", FS_META, G_MUTED);
        self.ui_draw_text(canvas, 56, 1150, "需要 WebView / 验证码的书源不支持。", FS_META, G_MUTED);
        self.ui_draw_text(canvas, 56, 1188, "也可在网页端「在线资源」填写服务器地址与访问令牌。", FS_META, G_MUTED);

        if !self.message.is_empty() {
            let m = truncate(&self.message, 52);
            self.ui_draw_text_centered(canvas, 56, 1530, SCREEN_W as i32 - 112, 38, &m, FS_META, G_MUTED);
        }
        // 底部：返回 / 立即同步 / 完成
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 332, SUB_BOTTOM_Y80, 300, BOTTOM_ROW_H, "立即同步", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 260, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "完成", FS_CONTROL, true);
    }

    pub(super) fn tap_fnreader_settings(&mut self, x: i32, y: i32) {
        // 顶部返回箭头（44,14,68）与底部「返回」按钮
        if (x >= 40 && x <= 124 && y >= 8 && y <= 92) || self.bottom_back_hit(x, y) {
            self.save_fnreader_config();
            self.fnreader_back_to();
            return;
        }
        // 底部：立即同步 / 完成
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 332 && x < 632 {
                self.start_fnreader_sync();
                return;
            }
            if x >= sw() - 56 - 260 && x <= sw() - 56 {
                self.save_fnreader_config();
                self.fnreader_back_to();
                return;
            }
        }
        // 顶部状态卡胶囊开关
        if x >= 56 + 1160 - 28 - 92 && x <= 56 + 1160 - 28 && y >= 118 + (140 - 48) / 2 && y <= 118 + (140 + 48) / 2 {
            self.fnreader.config.enabled = !self.fnreader.config.enabled;
            self.fnreader.error.clear();
            self.fnreader.status = if self.fnreader_configured() { 1 } else { 0 };
            self.save_fnreader_config();
            self.message = if self.fnreader.config.enabled { "飞牛书库：已启用".to_string() } else { "飞牛书库：已停用".to_string() };
            self.flash = true;
            return;
        }
        // 行
        if x < 56 || x >= 56 + 1160 { return; }
        let mut hit: Option<usize> = None;
        for i in 0..7usize {
            let ry = 286 + i as i32 * 116;
            if y >= ry && y < ry + 104 { hit = Some(i); break; }
        }
        let Some(idx) = hit else { return; };
        match idx {
            0 => {
                self.fnreader.input_field = 1;
                self.ime.clear();
                self.ime.set_text(self.fnreader.config.base_url.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::FnReaderBase);
            }
            1 => {
                self.fnreader.input_field = 2;
                self.ime.clear();
                self.ime.set_text(self.fnreader.config.token.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::FnReaderToken);
            }
            2 => self.start_fnreader_test(),
            3 => {
                self.fnreader.config.enabled = !self.fnreader.config.enabled;
                self.fnreader.error.clear();
                self.fnreader.status = if self.fnreader_configured() { 1 } else { 0 };
                self.save_fnreader_config();
                self.message = if self.fnreader.config.enabled { "飞牛书库：已启用".to_string() } else { "飞牛书库：已停用".to_string() };
                self.flash = true;
            }
            4 => self.start_fnreader_sync(),
            5 => {
                self.fnreader.config.report_progress = !self.fnreader.config.report_progress;
                self.save_fnreader_config();
                self.message = format!("回传阅读进度：{}", if self.fnreader.config.report_progress { "开" } else { "关" });
                self.flash = true;
            }
            6 => {
                self.fnreader.config.search = !self.fnreader.config.search;
                self.save_fnreader_config();
                self.message = format!("跨书源搜索：{}", if self.fnreader.config.search { "开" } else { "关" });
                self.flash = true;
            }
            _ => {}
        }
    }

    /// 设置子页输入提交：服务器地址（校验 http/https、去末尾 /）与访问令牌。
    pub(super) fn submit_fnreader_input(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let val = self.ime.keyword();
        match self.fnreader.input_field {
            1 => {
                let mut p = val.trim().to_string();
                if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://")) {
                    self.message = "地址需以 http:// 或 https:// 开头".to_string();
                    self.flash = true;
                    return;
                }
                while p.ends_with('/') { p.pop(); }
                self.fnreader.config.base_url = p;
                self.fnreader.test_result.clear();
                self.fnreader.test_ok = false;
                self.fnreader.error.clear();
                self.fnreader.status = if self.fnreader_configured() { 1 } else { 0 };
                self.save_fnreader_config();
                self.message = "服务器地址已保存".to_string();
            }
            _ => {
                self.fnreader.config.token = val.trim().to_string();
                self.fnreader.test_result.clear();
                self.fnreader.test_ok = false;
                self.fnreader.error.clear();
                self.fnreader.status = if self.fnreader_configured() { 1 } else { 0 };
                self.save_fnreader_config();
                self.message = "访问令牌已保存".to_string();
            }
        }
        self.ime.clear();
        self.close_keyboard();
        self.flash = true;
    }
}

/// 上次同步距今的简短描述（设置子页「同步书架」行）。
pub(super) fn fmt_sync_age(last: i64, now: i64) -> String {
    let d = (now - last).max(0);
    if d < 60 {
        "刚刚".to_string()
    } else if d < 3600 {
        format!("{} 分钟前", d / 60)
    } else if d < 86400 {
        format!("{} 小时前", d / 3600)
    } else {
        format!("{} 天前", d / 86400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_shelf() -> Value {
        serde_json::json!({
            "books": [
                {
                    "bookUrl": "https://x.com/b/1",
                    "name": "诡秘之主",
                    "author": "爱潜水的乌贼",
                    "origin": "https://x.com",
                    "intro": "简介",
                    "lastChapter": "第 1400 章",
                    "durChapterIndex": 128,
                    "durChapterPos": 81,
                    "totalChapterNum": 2400
                },
                {
                    "bookUrl": "https://y.com/b/2",
                    "name": "剑来",
                    "author": "烽火戏诸侯",
                    "durChapterIndex": 3,
                    "totalChapterNum": 1200
                }
            ]
        })
    }

    #[test]
    fn source_url_trims_trailing_slashes() {
        assert_eq!(fnreader_source_url_of("http://192.168.1.10:1122/"), "http://192.168.1.10:1122/api/m/legado");
        assert_eq!(fnreader_source_url_of(" http://h:1122// "), "http://h:1122/api/m/legado");
        assert_eq!(fnreader_source_url_of("   "), "");
    }

    #[test]
    fn book_url_and_cover_url_embed_b64url_and_encoded_params() {
        let u = fnreader_book_url("http://h:1122/", "tok", "https://x.com/b/1", "https://x.com", "诡秘之主");
        assert!(u.starts_with("http://h:1122/api/m/legado/book?token=tok&u="), "u = {u}");
        assert!(u.contains("&s="), "u = {u}");
        assert!(u.contains("&n=%E8%AF%A1%E7%A7%98%E4%B9%8B%E4%B8%BB"), "u = {u}");
        let u_part = u.split("&u=").nth(1).unwrap().split('&').next().unwrap();
        assert!(!u_part.contains('+') && !u_part.contains('/') && !u_part.contains('='), "u_part = {u_part}");
        assert_eq!(fnreader_b64url("https://x.com/b/1"), u_part);

        let c = fnreader_cover_url("http://h:1122", "tok", "https://x.com/b/1");
        assert!(c.starts_with("http://h:1122/api/m/cover?token=tok&url="), "c = {c}");
        let enc = c.split("url=").nth(1).unwrap();
        assert!(!enc.contains("https://"), "url 必须被编码：{enc}");
        let decoded = percent_encoding::percent_decode_str(enc).decode_utf8().unwrap();
        assert_eq!(decoded, "https://x.com/b/1");
    }

    #[test]
    fn merge_adds_online_books_with_bridge_urls() {
        let mut lib: Vec<Book> = Vec::new();
        let n = merge_fnreader_shelf(&mut lib, &sample_shelf(), "http://192.168.1.10:1122", "tok", 1000);
        assert_eq!(n, 2);
        assert_eq!(lib.len(), 2);
        let b = &lib[0];
        assert!(b.is_online);
        assert_eq!(b.format, "fnnas");
        assert_eq!(b.title, "诡秘之主");
        assert_eq!(b.author, "爱潜水的乌贼");
        assert_eq!(b.source_url, "http://192.168.1.10:1122/api/m/legado");
        assert!(b.book_url.starts_with("http://192.168.1.10:1122/api/m/legado/book?token=tok&u="), "book_url = {}", b.book_url);
        assert!(b.cover_url.starts_with("http://192.168.1.10:1122/api/m/cover?token=tok&url="), "cover_url = {}", b.cover_url);
        assert_eq!(b.progress.chapter, 128);
        assert_eq!(b.progress.char_offset, 81, "新书沿用 durChapterPos");
        assert_eq!(lib[1].progress.char_offset, 0);
        assert_eq!(b.chapter_count, 2400);
        assert_eq!(b.latest_chapter, "第 1400 章");
        assert_eq!(b.intro, "简介");
        assert!(b.id.starts_with("fnr_"));
        assert_eq!(lib[1].last_read, 999, "同批新书按 shelf 顺序递减 last_read");
    }

    #[test]
    fn merge_is_idempotent_and_keeps_local_progress() {
        let mut lib: Vec<Book> = Vec::new();
        merge_fnreader_shelf(&mut lib, &sample_shelf(), "http://h:1122", "tok", 1000);
        lib[0].progress.chapter = 200;
        let n = merge_fnreader_shelf(&mut lib, &sample_shelf(), "http://h:1122", "tok", 2000);
        assert_eq!(n, 2);
        assert_eq!(lib.len(), 2);
        assert_eq!(lib[0].progress.chapter, 200, "本地进度不能被远端 durChapterIndex 回退");
        assert_eq!(lib[0].id, fnreader_id("https://x.com/b/1"));
    }

    #[test]
    fn merge_refreshes_bridge_urls_when_token_or_base_changes() {
        let mut lib: Vec<Book> = Vec::new();
        merge_fnreader_shelf(&mut lib, &sample_shelf(), "http://h:1122", "old", 1000);
        let id = lib[0].id.clone();
        let n = merge_fnreader_shelf(&mut lib, &sample_shelf(), "http://h:2222", "new", 2000);
        assert_eq!(n, 2);
        assert_eq!(lib.len(), 2, "token/base 变化不应产生重复书");
        assert_eq!(lib[0].id, id);
        assert_eq!(lib[0].source_url, "http://h:2222/api/m/legado");
        assert!(lib[0].book_url.contains("http://h:2222/api/m/legado/book?token=new"), "book_url = {}", lib[0].book_url);
        assert!(lib[0].cover_url.contains("http://h:2222/api/m/cover?token=new"), "cover_url = {}", lib[0].cover_url);
    }

    #[test]
    fn merge_ignores_bad_items_and_bad_payloads() {
        let mut lib: Vec<Book> = Vec::new();
        let shelf = serde_json::json!({"books": [{"name": "无地址"}, {"bookUrl": "https://x.com/b/9"}, {"bookUrl": "  ", "name": "x"}]});
        assert_eq!(merge_fnreader_shelf(&mut lib, &shelf, "http://h:1122", "tok", 1), 0);
        assert!(lib.is_empty());
        assert_eq!(merge_fnreader_shelf(&mut lib, &serde_json::json!({"books": "oops"}), "http://h:1122", "tok", 1), 0);
        assert_eq!(merge_fnreader_shelf(&mut lib, &serde_json::json!({}), "http://h:1122", "tok", 1), 0);
        assert_eq!(merge_fnreader_shelf(&mut lib, &sample_shelf(), "  ", "tok", 1), 0);
    }

    #[test]
    fn config_roundtrip_has_expected_defaults() {
        let cfg = FnReaderConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.report_progress);
        assert!(!cfg.search);
        assert_eq!(cfg.last_sync, 0);
        let parsed: FnReaderConfig = serde_json::from_str(r#"{"enabled":true,"base_url":"http://h:1122","token":"t"}"#).unwrap();
        assert!(parsed.enabled);
        assert!(parsed.report_progress, "缺省 report_progress 默认 true");
        assert!(!parsed.search);
        assert_eq!(parsed.last_sync, 0);
    }

    #[test]
    fn sync_age_formats_short_durations() {
        assert_eq!(fmt_sync_age(1000, 1000), "刚刚");
        assert_eq!(fmt_sync_age(1000, 1030), "刚刚");
        assert_eq!(fmt_sync_age(1000, 1000 + 120), "2 分钟前");
        assert_eq!(fmt_sync_age(1000, 1000 + 7200), "2 小时前");
        assert_eq!(fmt_sync_age(1000, 1000 + 3 * 86400), "3 天前");
        assert_eq!(fmt_sync_age(2000, 1000), "刚刚", "未来时间按刚刚处理");
    }

    #[test]
    fn original_book_url_roundtrips_bridge_url() {
        let original = "https://x.com/b/1?q=1&z=2";
        let url = fnreader_book_url("http://h:1122", "tok", original, "https://x.com", "诡秘之主");
        assert_eq!(fnreader_original_book_url(&url).as_deref(), Some(original));
        // 旧桥地址（标准 b64 带 padding）也能解
        let padded = format!("http://h:1122/api/m/legado/book?token=t&u={}", base64::engine::general_purpose::STANDARD.encode(original.as_bytes()));
        assert_eq!(fnreader_original_book_url(&padded).as_deref(), Some(original));
    }

    #[test]
    fn original_book_url_rejects_missing_or_bad_u() {
        assert_eq!(fnreader_original_book_url("http://h:1122/api/m/legado/book?token=t&s=abc&n=x"), None);
        assert_eq!(fnreader_original_book_url("http://h:1122/api/m/legado/book"), None);
        assert_eq!(fnreader_original_book_url(""), None);
        assert_eq!(fnreader_original_book_url("http://h/api/m/legado/book?u=!!!notbase64"), None);
    }
}
