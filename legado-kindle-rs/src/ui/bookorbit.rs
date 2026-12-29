//! BookOrbit 书库：配置、书架同步、按需下载、封面抓取与阅读进度双向同步（M1+M2）。
//!
//! - 配置落盘 `{data}/bookorbit.json`：`{ enabled, base_url, api_key, koreader_user, koreader_key, last_sync, report_progress, device_id }`
//! - 进度冲突元数据落盘 `{data}/bookorbit-progress.json`：`{ book_id: { last_pushed_ts, last_remote_ts, last_pct, digest } }`
//! - 书目来源标记 `source_url = "bookorbit:{base}"`；`book_url` 存 API 书目地址（末段为 remoteId）；
//! - Worker：`WorkerRequest::BookOrbit { action, base, api_key, koreader_user, koreader_key, params, timeout }`；
//! - 下载后复用 `prepare_import` 解析并把章节/封面缓存迁移到 BookOrbit 书目 id，再进入正文；
//! - 进度：KOReader kosync（document = 本地文件 partialMD5；percentage 0..1）；打开书时拉取、进度落盘时节流推送。

use super::*;
use super::fnreader::fmt_sync_age;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// BookOrbit 书库配置（`bookorbit.json`）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct BookOrbitConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub koreader_user: String,
    #[serde(default)]
    pub koreader_key: String,
    #[serde(default)]
    pub last_sync: i64,
    #[serde(default = "default_true")]
    pub report_progress: bool,
    #[serde(default)]
    pub device_id: String,
}

fn default_true() -> bool { true }

impl Default for BookOrbitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            api_key: String::new(),
            koreader_user: String::new(),
            koreader_key: String::new(),
            last_sync: 0,
            report_progress: true,
            device_id: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct BookOrbitProgressMeta {
    #[serde(default)]
    pub last_pushed_ts: i64,
    #[serde(default)]
    pub last_remote_ts: i64,
    #[serde(default)]
    pub last_pct: f64,
    #[serde(default)]
    pub digest: String,
}

/// 单本 BookOrbit 书目的服务端分类归属（来自 shelf 同步）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct BookOrbitBookMeta {
    #[serde(default)]
    pub library_id: i64,
    #[serde(default)]
    pub library_name: String,
    #[serde(default)]
    pub series: Vec<String>,
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub genres: Vec<String>,
}

/// BookOrbit 远端分类缓存（`bookorbit-taxonomy.json`）：key 为本机书目 id。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct BookOrbitTaxonomy {
    #[serde(default)]
    pub books: HashMap<String, BookOrbitBookMeta>,
}

/// BookOrbit 运行状态（不落盘）。
#[derive(Clone)]
pub(super) struct BookOrbitState {
    pub config: BookOrbitConfig,
    /// 0 未配置 / 1 已配置 / 2 最近一次连接或同步失败
    pub status: u8,
    pub error: String,
    pub loading: bool,
    pub version: String,
    pub test_result: String,
    pub test_ok: bool,
    /// 用户点开关尝试开启：测试连接成功后才真正启用
    pub enable_on_test_ok: bool,
    pub koreader_ok: bool,
    pub download_ok: bool,
    /// 设置子页正在编辑：0 无 / 1 地址 / 2 API Key / 3 KOReader 用户名 / 4 KOReader 密码
    pub input_field: u8,
    pub back: Screen,
    pub last_report_book: String,
    pub last_report_chapter: usize,
    pub last_report_offset: usize,
    pub last_report_at: i64,
    pub last_pull_book: String,
    pub last_pull_at: i64,
    pub meta: HashMap<String, BookOrbitProgressMeta>,
    pub taxonomy: BookOrbitTaxonomy,
    pub cover_tried: HashSet<String>,
}

impl Default for BookOrbitState {
    fn default() -> Self {
        Self {
            config: BookOrbitConfig::default(),
            status: 0,
            error: String::new(),
            loading: false,
            version: String::new(),
            test_result: String::new(),
            test_ok: false,
            enable_on_test_ok: false,
            koreader_ok: false,
            download_ok: true,
            input_field: 0,
            back: Screen::Shelf,
            last_report_book: String::new(),
            last_report_chapter: 0,
            last_report_offset: 0,
            last_report_at: 0,
            last_pull_book: String::new(),
            last_pull_at: 0,
            meta: HashMap::new(),
            taxonomy: BookOrbitTaxonomy::default(),
            cover_tried: HashSet::new(),
        }
    }
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn bookorbit_id(base: &str, remote_id: &str) -> String {
    format!("bookorbit_{:016x}", fnv1a(&format!("{}|{}", base, remote_id)))
}

/// 规范化 BookOrbit 地址（与 core 侧一致：剥离 /api/v1 等后缀与末尾 /）。
pub(super) fn normalize_bookorbit_url(input: &str) -> String {
    let mut b = input.trim().to_string();
    loop {
        while b.ends_with('/') { b.pop(); }
        let mut stripped = false;
        for suffix in ["/api/v1/koreader", "/api/v1/opds", "/api/v1"] {
            if b.ends_with(suffix) && b.len() > suffix.len() {
                b.truncate(b.len() - suffix.len());
                stripped = true;
                break;
            }
        }
        if !stripped { break; }
    }
    while b.ends_with('/') { b.pop(); }
    b
}

fn bookorbit_readable_format(fmt: &str) -> bool {
    matches!(fmt.trim().to_ascii_lowercase().as_str(), "epub" | "azw3" | "mobi" | "azw" | "txt" | "html" | "htm")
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

/// 把 worker 返回的 BookOrbit 书目合并进 `library.json`。
pub(super) fn merge_bookorbit_shelf(lib: &mut Vec<Book>, payload: &Value, base: &str, now: i64) -> usize {
    let btrim = normalize_bookorbit_url(base);
    if btrim.is_empty() { return 0; }
    let src = format!("bookorbit:{}", btrim);
    let Some(items) = payload.get("books").and_then(Value::as_array) else { return 0; };
    let mut applied = 0usize;
    for (idx, item) in items.iter().enumerate() {
        let remote_id = item.get("remoteId").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if remote_id.is_empty() { continue; }
        let title = item.get("title").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if title.is_empty() { continue; }
        let author = item.get("author").and_then(Value::as_str).unwrap_or("").trim();
        let intro = item.get("intro").and_then(Value::as_str).unwrap_or("").trim();
        let raw_fmt = item.get("format").and_then(Value::as_str).unwrap_or("epub").trim().to_ascii_lowercase();
        let fmt = if raw_fmt.is_empty() { "epub".to_string() } else { raw_fmt };
        let id = bookorbit_id(&btrim, remote_id);
        let book_url = format!("{}/api/v1/books/{}", btrim, remote_id);
        if let Some(existing) = lib.iter_mut().find(|b| b.id == id) {
            existing.title = title.to_string();
            if !author.is_empty() { existing.author = author.to_string(); }
            if !intro.is_empty() { existing.intro = intro.to_string(); }
            existing.book_url = book_url;
            existing.source_url = src.clone();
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
                book_url,
                toc_url: String::new(),
                source_url: src.clone(),
                intro: intro.to_string(),
                cover_url: String::new(),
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

impl App {
    fn bookorbit_path(&self) -> PathBuf { self.store.dir.join("bookorbit.json") }
    fn bookorbit_meta_path(&self) -> PathBuf { self.store.dir.join("bookorbit-progress.json") }
    fn bookorbit_taxonomy_path(&self) -> PathBuf { self.store.dir.join("bookorbit-taxonomy.json") }

    pub(super) fn load_bookorbit_config(&mut self) {
        let mut cfg = fs::read_to_string(self.bookorbit_path())
            .ok()
            .and_then(|s| serde_json::from_str::<BookOrbitConfig>(s.trim_start_matches('﻿')).ok())
            .unwrap_or_default();
        cfg.base_url = normalize_bookorbit_url(&cfg.base_url);
        if cfg.device_id.trim().is_empty() {
            cfg.device_id = format!("legado-{:016x}", fnv1a(&format!("{}|{}", now_ts(), std::process::id())));
        }
        self.bookorbit.config = cfg;
        self.bookorbit.status = if self.bookorbit_configured() { 1 } else { 0 };
        self.bookorbit.error.clear();
        self.bookorbit.loading = false;
        if let Ok(s) = fs::read_to_string(self.bookorbit_meta_path()) {
            self.bookorbit.meta = serde_json::from_str::<HashMap<String, BookOrbitProgressMeta>>(s.trim_start_matches('﻿')).unwrap_or_default();
        }
        self.bookorbit.taxonomy = fs::read_to_string(self.bookorbit_taxonomy_path()).ok()
            .and_then(|s| serde_json::from_str::<BookOrbitTaxonomy>(s.trim_start_matches('﻿')).ok())
            .unwrap_or_default();
        self.save_bookorbit_config();
    }

    pub(super) fn save_bookorbit_config(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.bookorbit.config) {
            let _ = crate::fsutil::write_atomic_str(&self.bookorbit_path(), &s);
        }
    }

    fn save_bookorbit_meta(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.bookorbit.meta) {
            let _ = crate::fsutil::write_atomic_str(&self.bookorbit_meta_path(), &s);
        }
    }

    fn save_bookorbit_taxonomy(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.bookorbit.taxonomy) {
            let _ = crate::fsutil::write_atomic_str(&self.bookorbit_taxonomy_path(), &s);
        }
    }

    pub(super) fn bookorbit_configured(&self) -> bool {
        self.bookorbit.config.enabled
            && !self.bookorbit.config.base_url.trim().is_empty()
            && !self.bookorbit.config.api_key.trim().is_empty()
    }

    fn bookorbit_progress_ready(&self) -> bool {
        self.bookorbit_configured()
            && self.bookorbit.config.report_progress
            && !self.bookorbit.config.koreader_user.trim().is_empty()
            && !self.bookorbit.config.koreader_key.trim().is_empty()
    }

    fn bookorbit_base(&self) -> String {
        normalize_bookorbit_url(&self.bookorbit.config.base_url)
    }

    pub(super) fn bookorbit_source_url(&self) -> String {
        let b = self.bookorbit_base();
        if b.is_empty() { String::new() } else { format!("bookorbit:{}", b) }
    }

    pub(super) fn is_bookorbit_book(&self, b: &Book) -> bool {
        let src = self.bookorbit_source_url();
        !src.is_empty() && b.source_url == src
    }

    pub(super) fn bookorbit_book_count(&self) -> usize {
        let src = self.bookorbit_source_url();
        if src.is_empty() { return 0; }
        self.books.iter().filter(|b| b.source_url == src).count()
    }

    pub(super) fn bookorbit_lib_books(&self) -> Vec<Book> {
        let src = self.bookorbit_source_url();
        if src.is_empty() { return Vec::new(); }
        let q = self.shelf_search.trim().to_lowercase();
        let mut v: Vec<Book> = self.books.iter().filter(|b| {
            b.source_url == src
                && self.bookorbit_remote_category_match(b)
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

    pub(super) fn toggle_bookorbit_enabled(&mut self) {
        if self.bookorbit.config.enabled {
            self.bookorbit.config.enabled = false;
            self.bookorbit.enable_on_test_ok = false;
            self.bookorbit.error.clear();
            self.bookorbit.status = 0;
            self.save_bookorbit_config();
            self.message = "BookOrbit 书库：已关闭".to_string();
            self.flash = true;
            return;
        }
        // 开启前必须地址与 API Key 齐全，并实际连接成功后才允许打开
        if self.bookorbit.config.base_url.trim().is_empty() || self.bookorbit.config.api_key.trim().is_empty() {
            self.bookorbit.config.enabled = false;
            self.bookorbit.enable_on_test_ok = false;
            self.save_bookorbit_config();
            self.open_bookorbit_settings();
            self.message = "请先填写 BookOrbit 地址与 API Key".to_string();
            self.flash = true;
            return;
        }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        self.bookorbit.enable_on_test_ok = true;
        self.start_bookorbit_test();
        if self.pending.is_none() {
            self.bookorbit.enable_on_test_ok = false;
            self.message = "BookOrbit 书库连接失败，未开启".to_string();
        } else {
            self.message = "BookOrbit 书库：正在连接…".to_string();
        }
        self.flash = true;
    }

    fn bookorbit_back_to(&mut self) {
        self.screen = self.bookorbit.back;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn open_bookorbit_settings(&mut self) {
        self.bookorbit.back = self.screen;
        self.bookorbit.input_field = 0;
        self.message.clear();
        self.screen = Screen::BookOrbitSettings;
        self.flash = true;
    }

    fn bookorbit_req(&self, action: &str, params: Value, timeout: u32) -> WorkerRequest {
        WorkerRequest::BookOrbit {
            action: action.to_string(),
            base: self.bookorbit.config.base_url.trim().to_string(),
            api_key: self.bookorbit.config.api_key.trim().to_string(),
            koreader_user: self.bookorbit.config.koreader_user.trim().to_string(),
            koreader_key: self.bookorbit.config.koreader_key.clone(),
            params,
            timeout,
        }
    }

    /// 发起书架同步（REST /books/query 分页）。
    pub(super) fn start_bookorbit_sync(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        if !self.bookorbit_configured() {
            self.message = "请先启用 BookOrbit 书库并填写地址与 API Key".to_string();
            self.flash = true;
            return;
        }
        let started = Instant::now();
        let req = self.bookorbit_req("shelf", serde_json::json!({}), 30);
        self.bookorbit.loading = true;
        self.bookorbit.error.clear();
        self.message = "正在同步 BookOrbit 书库…".to_string();
        self.flash = true;
        let ok = self.send_job(PendingJob::BookOrbitShelf { started }, req, Duration::from_secs(70));
        if !ok {
            self.bookorbit.loading = false;
            self.bookorbit.status = 2;
            self.bookorbit.error = "后台任务启动失败".to_string();
            self.message = "BookOrbit 同步失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    pub(super) fn finish_bookorbit_shelf(&mut self, started: Instant, res: Result<Value, String>) {
        self.bookorbit.loading = false;
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::BOOKORBIT_NET.on_success();
                let now = now_ts();
                let mut lib = self.store.load_library();
                let base = self.bookorbit_base();
                let applied = merge_bookorbit_shelf(&mut lib, &v, &base, now);
                self.store.save_library(&lib);
                self.books = lib;
                let mut tax = BookOrbitTaxonomy::default();
                if let Some(items) = v.get("books").and_then(Value::as_array) {
                    for item in items {
                        let Some(rid) = item.get("remoteId").and_then(Value::as_str) else { continue; };
                        if rid.is_empty() { continue; }
                        let id = bookorbit_id(&base, rid);
                        let series: Vec<String> = item.get("series").and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                        let collections: Vec<String> = item.get("collections").and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                        let genres: Vec<String> = item.get("genres").and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                        tax.books.insert(id, BookOrbitBookMeta {
                            library_id: item.get("libraryId").and_then(Value::as_i64).unwrap_or(0),
                            library_name: item.get("libraryName").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                            series,
                            collections,
                            genres,
                        });
                    }
                }
                self.bookorbit.taxonomy = tax;
                self.save_bookorbit_taxonomy();
                self.bookorbit.config.last_sync = now;
                self.save_bookorbit_config();
                self.bookorbit.status = 1;
                self.bookorbit.error.clear();
                self.bookorbit.cover_tried.clear();
                self.message = format!("BookOrbit 书库已同步 · {} 本（{} ms）", applied, ms);
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) { remote_backoff::BOOKORBIT_NET.on_failure(now_ts()); }
                self.bookorbit.status = 2;
                self.bookorbit.error = e.clone();
                self.message = format!("BookOrbit 书库同步失败：{}", truncate(&e, 30));
            }
        }
        self.flash = true;
    }

    /// 测试连接：health → auth/me → app-info（+ KOReader 进度凭据校验）。
    pub(super) fn start_bookorbit_test(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        if self.bookorbit.config.base_url.trim().is_empty() {
            self.bookorbit.test_result = "请先填写 BookOrbit 地址".to_string();
            self.bookorbit.test_ok = false;
            self.flash = true;
            return;
        }
        let started = Instant::now();
        let req = self.bookorbit_req("info", serde_json::json!({}), 20);
        self.bookorbit.test_result = "正在测试…".to_string();
        self.bookorbit.test_ok = false;
        self.message.clear();
        self.flash = true;
        let ok = self.send_job(PendingJob::BookOrbitTest { started }, req, Duration::from_secs(35));
        if !ok {
            self.bookorbit.test_result = "测试失败：后台任务启动失败".to_string();
            self.bookorbit.enable_on_test_ok = false;
            self.flash = true;
        }
    }

    pub(super) fn finish_bookorbit_test(&mut self, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::BOOKORBIT_NET.on_success();
                let version = v.get("version").and_then(Value::as_str).unwrap_or("").trim().to_string();
                let libs = v.get("libraries_count").and_then(Value::as_i64).unwrap_or(0);
                let download_ok = v.get("download_ok").and_then(Value::as_bool).unwrap_or(true);
                let kr_ok = v.get("koreader_ok").and_then(Value::as_bool).unwrap_or(false);
                let kr_cfg = !self.bookorbit.config.koreader_user.trim().is_empty() && !self.bookorbit.config.koreader_key.is_empty();
                let mut parts: Vec<String> = Vec::new();
                if !version.is_empty() { parts.push(format!("v{}", version.trim_start_matches('v'))); }
                parts.push(format!("{} 书库", libs));
                if !download_ok { parts.push("缺少下载权限".to_string()); }
                if kr_cfg { parts.push(if kr_ok { "进度凭据 OK".to_string() } else { "进度凭据失败".to_string() }); }
                self.bookorbit.version = version;
                self.bookorbit.download_ok = download_ok;
                self.bookorbit.koreader_ok = kr_ok;
                self.bookorbit.test_result = format!("成功 · {} · {} ms", parts.join(" · "), ms);
                self.bookorbit.test_ok = true;
                self.bookorbit.status = 1;
                self.bookorbit.error.clear();
                if self.bookorbit.enable_on_test_ok {
                    self.bookorbit.enable_on_test_ok = false;
                    self.bookorbit.config.enabled = true;
                    self.save_bookorbit_config();
                    self.message = "BookOrbit 书库：已开启".to_string();
                }
                if self.bookorbit_configured() {
                    self.start_bookorbit_sync();
                }
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) { remote_backoff::BOOKORBIT_NET.on_failure(now_ts()); }
                let enabling = self.bookorbit.enable_on_test_ok;
                self.bookorbit.enable_on_test_ok = false;
                self.bookorbit.test_result = format!("失败：{}", truncate(&e, 40));
                self.bookorbit.test_ok = false;
                self.bookorbit.status = 2;
                self.bookorbit.error = e.clone();
                if enabling {
                    self.bookorbit.config.enabled = false;
                    self.save_bookorbit_config();
                    self.message = format!("BookOrbit 书库连接失败，未开启：{}", truncate(&e, 30));
                }
            }
        }
        self.flash = true;
    }

    /// 设置子页输入提交：地址 / API Key / KOReader 用户名 / KOReader 密码。
    pub(super) fn submit_bookorbit_input(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let val = self.ime.keyword();
        match self.bookorbit.input_field {
            1 => {
                let raw = val.trim().to_string();
                if raw.is_empty() {
                    self.message = "BookOrbit 地址不能为空".to_string();
                    self.flash = true;
                    return;
                }
                if !(raw.starts_with("http://") || raw.starts_with("https://")) {
                    self.message = "地址需以 http:// 或 https:// 开头".to_string();
                    self.flash = true;
                    return;
                }
                let p = normalize_bookorbit_url(&raw);
                self.bookorbit.config.base_url = p;
                self.bookorbit.test_result.clear();
                self.bookorbit.test_ok = false;
                self.bookorbit.error.clear();
                self.bookorbit.status = if self.bookorbit_configured() { 1 } else { 0 };
                self.save_bookorbit_config();
                self.message = "BookOrbit 地址已保存".to_string();
            }
            2 => {
                let key = val.trim().to_string();
                if key.is_empty() {
                    self.message = "API Key 未修改".to_string();
                } else if !key.starts_with("bok_") {
                    self.message = "API Key 应以 bok_ 开头".to_string();
                    self.flash = true;
                    return;
                } else {
                    self.bookorbit.config.api_key = key;
                    self.bookorbit.test_result.clear();
                    self.bookorbit.test_ok = false;
                    self.bookorbit.error.clear();
                    self.bookorbit.status = if self.bookorbit_configured() { 1 } else { 0 };
                    self.save_bookorbit_config();
                    self.message = "API Key 已保存".to_string();
                }
            }
            3 => {
                self.bookorbit.config.koreader_user = val.trim().to_string();
                self.bookorbit.test_result.clear();
                self.bookorbit.test_ok = false;
                self.save_bookorbit_config();
                self.message = "KOReader 用户名已保存".to_string();
            }
            _ => {
                if val.trim().is_empty() {
                    self.message = "KOReader 密码未修改".to_string();
                } else {
                    self.bookorbit.config.koreader_key = val.trim().to_string();
                    self.bookorbit.test_result.clear();
                    self.bookorbit.test_ok = false;
                    self.save_bookorbit_config();
                    self.message = "KOReader 密码已保存".to_string();
                }
            }
        }
        self.ime.clear();
        self.close_keyboard();
        self.flash = true;
    }

    // ===== 下载 / 打开 =====

    fn bookorbit_remote_id(b: &Book) -> String {
        b.book_url.trim().trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string()
    }

    fn start_bookorbit_download(&mut self, b: &Book) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let remote_id = Self::bookorbit_remote_id(b);
        if remote_id.is_empty() {
            self.message = "无法识别 BookOrbit 书目".to_string();
            self.flash = true;
            return;
        }
        let fmt = b.format.trim().to_ascii_lowercase();
        let ext = match fmt.as_str() {
            "txt" => "txt", "html" | "htm" => "html", "mobi" => "mobi", "azw3" => "azw3", "azw" => "azw", _ => "epub",
        };
        let name = format!("{}.{}", b.id, ext);
        let started = Instant::now();
        let req = self.bookorbit_req("download", serde_json::json!({
            "remote_id": remote_id,
            "name": name,
            "format": fmt,
        }), 100);
        self.message = format!("正在下载《{}》…", truncate(&clean_book_title(&b.title), 14));
        self.flash = true;
        let ok = self.send_job(
            PendingJob::BookOrbitDownload { book_id: b.id.clone(), started },
            req,
            Duration::from_secs(150),
        );
        if ok {
            self.load_modal = Some(LoadModal {
                title: clean_book_title(&b.title),
                stage: "正在下载远程文件".to_string(),
                kind: 2,
                started,
                percent: None,
                frame: 0,
            });
            self.flash = true;
        } else {
            self.message = "BookOrbit 下载失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    pub(super) fn open_bookorbit_book(&mut self, b: &Book) {
        if !self.bookorbit_configured() {
            self.message = "请先启用 BookOrbit 书库".to_string();
            self.flash = true;
            return;
        }
        if !bookorbit_readable_format(&b.format) {
            self.message = format!("BookOrbit 该书没有可阅读的格式（{}）", truncate(&b.format, 12));
            self.flash = true;
            return;
        }
        if !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file() {
            self.open_book(&b.id);
            return;
        }
        self.start_bookorbit_download(b);
    }

    /// open_book 入口钩子：BookOrbit 书已下载且开启进度同步时，先拉取远端进度再进入正文。
    pub(super) fn pull_bookorbit_progress_before_open(&mut self, id: &str) -> bool {
        if !self.bookorbit_progress_ready() || self.pending.is_some() { return false; }
        if remote_backoff::BOOKORBIT_NET.blocked(now_ts()) { return false; }
        let Some(b) = self.books.iter().find(|b| b.id == id && self.is_bookorbit_book(b)).cloned() else { return false; };
        if b.source_path.trim().is_empty() || !Path::new(&b.source_path).is_file() { return false; }
        let now = now_ts();
        if self.bookorbit.last_pull_book == b.id && now - self.bookorbit.last_pull_at < 120 { return false; }
        self.start_bookorbit_progress_pull(&b, true);
        true
    }

    pub(super) fn finish_bookorbit_download(&mut self, book_id: &str, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::BOOKORBIT_NET.on_success();
                let path = v.get("path").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if path.is_empty() {
                    self.message = "BookOrbit 下载失败：未返回文件路径".to_string();
                    self.flash = true;
                    return;
                }
                let imported = match self.store.prepare_import(Path::new(&path)) {
                    Ok(b) => b,
                    Err(e) => {
                        self.message = format!("BookOrbit 导入失败：{}", truncate(&e, 30));
                        self.flash = true;
                        return;
                    }
                };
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
                    let title = self.books.iter().find(|b| b.id == book_id).map(|b| clean_book_title(&b.title)).unwrap_or_default();
                    self.message = format!("《{}》已下载（{} ms）", truncate(&title, 14), ms);
                    self.flash = true;
                    self.open_book(book_id);
                } else {
                    self.message = "BookOrbit 书目已不在书架".to_string();
                    self.flash = true;
                }
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) { remote_backoff::BOOKORBIT_NET.on_failure(now_ts()); }
                self.message = format!("BookOrbit 下载失败：{}", truncate(&e, 30));
                self.flash = true;
            }
        }
    }

    // ===== 封面按需抓取 =====

    pub fn maybe_request_bookorbit_cover(&mut self) {
        if !self.bookorbit_configured() || self.pending.is_some() { return; }
        if remote_backoff::BOOKORBIT_NET.blocked(now_ts()) { return; }
        let Some(b) = self.books.iter().find(|b| {
            self.is_bookorbit_book(b)
                && !self.bookorbit.cover_tried.contains(&b.id)
                && !self.store.cover_path(&b.id).is_file()
        }).cloned() else { return; };
        let remote_id = Self::bookorbit_remote_id(&b);
        if remote_id.is_empty() { return; }
        let req = self.bookorbit_req("cover", serde_json::json!({
            "remote_id": remote_id,
            "cache_id": b.id.clone(),
        }), 15);
        self.bookorbit.cover_tried.insert(b.id.clone());
        if self.send_job(PendingJob::BookOrbitCover { book_id: b.id.clone() }, req, Duration::from_secs(25)) {
            self.flash = true;
        } else {
            self.bookorbit.cover_tried.remove(&b.id);
        }
    }

    pub(super) fn finish_bookorbit_cover(&mut self, book_id: &str, res: Result<Value, String>) {
        match res {
            Ok(v) => {
                remote_backoff::BOOKORBIT_NET.on_success();
                if v.get("saved").and_then(Value::as_bool).unwrap_or(false) {
                    self.cover_cache_remove(book_id);
                    self.flash = true;
                } else {
                    eprintln!("bookorbit cover: no image for {}", book_id);
                }
            }
            Err(e) => {
                if remote_backoff::is_network_failure(&e) {
                    let d = remote_backoff::BOOKORBIT_NET.on_failure(now_ts());
                    self.bookorbit.cover_tried.remove(book_id);
                    eprintln!("bookorbit cover failed {}: {}（{}s 后重试）", book_id, e, d);
                } else {
                    eprintln!("bookorbit cover failed {}: {}", book_id, e);
                }
            }
        }
    }

    // ===== 阅读进度双向同步 =====

    fn bookorbit_percent(&self, book: &Book, chapter: usize, offset: usize) -> f64 {
        let count = book.chapter_count.max(1) as f64;
        let mut frac = 0.0f64;
        if let Some(r) = &self.reader {
            if r.book_id == book.id && r.chapter == chapter {
                if let Some(ch) = r.chapters.get(chapter) {
                    let len = ch.text.chars().count().max(1);
                    frac = (offset as f64 / len as f64).clamp(0.0, 1.0);
                }
            }
        }
        ((chapter as f64 + frac) / count).clamp(0.0, 1.0)
    }

    fn start_bookorbit_progress_pull(&mut self, b: &Book, open_after: bool) {
        let path = b.source_path.trim().to_string();
        if path.is_empty() || !Path::new(&path).is_file() {
            if open_after { self.open_book(&b.id); }
            return;
        }
        if self.pending.is_some() {
            if open_after { self.open_book(&b.id); }
            return;
        }
        let started = Instant::now();
        let req = self.bookorbit_req("progress_get", serde_json::json!({ "path": path }), 6);
        self.bookorbit.last_pull_book = b.id.clone();
        self.bookorbit.last_pull_at = now_ts();
        self.message = "正在同步阅读进度…".to_string();
        self.flash = true;
        let ok = self.send_job(
            PendingJob::BookOrbitProgressGet { book_id: b.id.clone(), started, open_after },
            req,
            Duration::from_secs(12),
        );
        if !ok && open_after {
            self.open_book(&b.id);
        }
    }

    pub(super) fn finish_bookorbit_progress_get(&mut self, book_id: &str, started: Instant, open_after: bool, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                remote_backoff::BOOKORBIT_NET.on_success();
                let matched = v.get("matched").and_then(Value::as_bool).unwrap_or(false);
                if matched {
                    let ts = v.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
                    let pct = v.get("percentage").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0);
                    let dev_id = v.get("device_id").and_then(Value::as_str).unwrap_or("").to_string();
                    let digest = v.get("digest").and_then(Value::as_str).unwrap_or("").to_string();
                    let our_dev = self.bookorbit.config.device_id.clone();
                    let mine = !dev_id.is_empty() && dev_id == our_dev;
                    let meta = self.bookorbit.meta.get(book_id).cloned().unwrap_or_default();
                    let Some(book) = self.books.iter().find(|b| b.id == book_id).cloned() else {
                        if open_after { self.open_book(book_id); }
                        return;
                    };
                    let newer = ts > meta.last_pushed_ts.max(meta.last_remote_ts).max(book.last_read);
                    if !mine && newer {
                        let count = book.chapter_count.max(1);
                        let chapter = if pct >= 0.999 { count - 1 } else { ((pct * count as f64).floor() as usize).min(count - 1) };
                        let prog = ReadingProgress { chapter, char_offset: 0 };
                        if let Some(updated) = self.store.update_progress(book_id, prog) {
                            if let Some(x) = self.books.iter_mut().find(|x| x.id == updated.id) { *x = updated; }
                        }
                        self.bookorbit.meta.insert(book_id.to_string(), BookOrbitProgressMeta {
                            last_pushed_ts: meta.last_pushed_ts,
                            last_remote_ts: ts,
                            last_pct: pct,
                            digest,
                        });
                        self.save_bookorbit_meta();
                        self.message = format!("已同步 BookOrbit 进度 · {}%（{} ms）", (pct * 100.0).round() as i64, ms);
                        self.flash = true;
                    } else if !mine && ts > meta.last_remote_ts {
                        let mut m = meta.clone();
                        m.last_remote_ts = ts;
                        self.bookorbit.meta.insert(book_id.to_string(), m);
                        self.save_bookorbit_meta();
                    }
                }
            }
            Err(e) => {
                let d = remote_backoff::BOOKORBIT_NET.on_failure(now_ts());
                eprintln!("bookorbit progress pull failed {}: {}（{}s 后重试）", book_id, e, d);
            }
        }
        if open_after {
            self.open_book(book_id);
        }
    }

    /// 回传当前阅读位置（force=true 跳过 5 秒节流，仍做位置去重）。
    pub(super) fn report_bookorbit_progress(&mut self, force: bool) {
        let Some((book_id, chapter, offset, _title)) = self.current_reading_progress() else { return; };
        self.report_bookorbit_progress_for(&book_id, chapter, offset, force);
    }

    /// 回传指定书的位置：后台线程 + worker 池，不占用 self.pending；失败只记日志。
    pub(super) fn report_bookorbit_progress_for(&mut self, book_id: &str, chapter: usize, offset: usize, force: bool) {
        if !self.bookorbit_progress_ready() { return; }
        let Some(book) = self.books.iter().find(|b| b.id == book_id).cloned() else { return; };
        if !self.is_bookorbit_book(&book) { return; }
        let path = book.source_path.trim().to_string();
        if path.is_empty() || !Path::new(&path).is_file() { return; }
        let now = now_ts();
        if remote_backoff::BOOKORBIT_NET.blocked(now) { return; }
        let same_book = self.bookorbit.last_report_book == book_id;
        if same_book && self.bookorbit.last_report_chapter == chapter && self.bookorbit.last_report_offset == offset {
            return;
        }
        if !force && same_book && now - self.bookorbit.last_report_at < 5 { return; }
        self.bookorbit.last_report_book = book_id.to_string();
        self.bookorbit.last_report_chapter = chapter;
        self.bookorbit.last_report_offset = offset;
        self.bookorbit.last_report_at = now;
        let pct = self.bookorbit_percent(&book, chapter, offset);
        let req = self.bookorbit_req("progress_put", serde_json::json!({
            "path": path,
            "percentage": pct,
            "device": "legado-kindle",
            "device_id": self.bookorbit.config.device_id.clone(),
            "timestamp": now,
        }), 6);
        let root = self.store.root.clone();
        let bid = book_id.to_string();
        std::thread::spawn(move || {
            match crate::worker::pooled_request(&root, req, Duration::from_secs(10)) {
                Ok(_) => {
                    remote_backoff::BOOKORBIT_NET.on_success();
                    eprintln!("bookorbit progress pushed book={} pct={:.4}", bid, pct);
                }
                Err(e) => {
                    let d = remote_backoff::BOOKORBIT_NET.on_failure(now_ts());
                    eprintln!("bookorbit progress push failed book={}: {}（{}s 后重试）", bid, truncate(&e, 60), d);
                }
            }
        });
        let entry = self.bookorbit.meta.entry(book_id.to_string()).or_default();
        entry.last_pushed_ts = now;
        entry.last_pct = pct;
        self.save_bookorbit_meta();
    }

    fn bookorbit_remote_category_match(&self, b: &Book) -> bool {
        match self.shelf_remote_kind {
            0 => true,
            1 => self.bookorbit.taxonomy.books.get(&b.id).map(|m| {
                m.library_id == self.shelf_remote_id
                    || (!m.library_name.is_empty() && m.library_name == self.shelf_remote_name)
            }).unwrap_or(false),
            2 => self.bookorbit.taxonomy.books.get(&b.id).map(|m| m.collections.iter().any(|x| x == &self.shelf_remote_name)).unwrap_or(false),
            3 => self.bookorbit.taxonomy.books.get(&b.id).map(|m| m.series.iter().any(|x| x == &self.shelf_remote_name)).unwrap_or(false),
            4 => b.author.trim() == self.shelf_remote_name.as_str(),
            _ => true,
        }
    }

    /// 侧栏「BookOrbit 分类」条目：(kind, key, label, count)；kind 21 书库 / 22 收藏夹 / 23 系列 / 24 作者。
    pub(super) fn bookorbit_category_items(&self) -> Vec<(u8, String, String, usize)> {
        let src = self.bookorbit_source_url();
        if src.is_empty() { return Vec::new(); }
        let books: Vec<&Book> = self.books.iter().filter(|b| b.source_url == src).collect();
        let mut libs: HashMap<(i64, String), usize> = HashMap::new();
        let mut colls: HashMap<String, usize> = HashMap::new();
        let mut series: HashMap<String, usize> = HashMap::new();
        let mut authors: HashMap<String, usize> = HashMap::new();
        for b in &books {
            if let Some(m) = self.bookorbit.taxonomy.books.get(&b.id) {
                if m.library_id > 0 || !m.library_name.is_empty() {
                    *libs.entry((m.library_id, m.library_name.clone())).or_insert(0) += 1;
                }
                for c in &m.collections { *colls.entry(c.clone()).or_insert(0) += 1; }
                for s in &m.series { *series.entry(s.clone()).or_insert(0) += 1; }
            }
            let a = b.author.trim();
            if !a.is_empty() { *authors.entry(a.to_string()).or_insert(0) += 1; }
        }
        let mut out: Vec<(u8, String, String, usize)> = Vec::new();
        let mut lib_list: Vec<((i64, String), usize)> = libs.into_iter().collect();
        lib_list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.1.cmp(&b.0.1)));
        for ((id, name), n) in lib_list.into_iter().take(6) {
            let display = if name.is_empty() { id.to_string() } else { name.clone() };
            out.push((21, format!("{}|{}", id, name), format!("书库·{}", display), n));
        }
        let mut push_map = |kind: u8, prefix: &str, m: HashMap<String, usize>| {
            let mut list: Vec<(String, usize)> = m.into_iter().collect();
            list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for (name, n) in list.into_iter().take(6) {
                out.push((kind, name.clone(), format!("{}·{}", prefix, name), n));
            }
        };
        push_map(22, "收藏夹", colls);
        push_map(23, "系列", series);
        push_map(24, "作者", authors);
        out
    }

    /// 远端列表头部状态（connected, 文本）：图标 + 本数/需下载，替代「已连接」文案。
    pub(super) fn bookorbit_inline_status(&self) -> (bool, String) {
        if self.bookorbit.loading { return (true, "同步中…".to_string()); }
        if self.bookorbit.status == 2 && !self.bookorbit.error.is_empty() {
            return (false, truncate(&self.bookorbit.error, 16));
        }
        let connected = self.bookorbit_configured() && self.bookorbit.status != 2;
        let n = self.bookorbit_book_count();
        let need = self.books.iter().filter(|b| {
            self.is_bookorbit_book(b) && (b.source_path.trim().is_empty() || !Path::new(&b.source_path).is_file())
        }).count();
        let txt = if need > 0 { format!("{} 本 · 需下载 {}", n, need) } else { format!("{} 本", n) };
        (connected, txt)
    }

    // ===== 未连接引导页 & 设置子页 =====

    pub(super) fn render_bookorbit_guide(&mut self, canvas: &mut Canvas) {
        const GX: i32 = SHELF_MAIN_X;
        const GW: i32 = SHELF_MAIN_R - SHELF_MAIN_X;
        draw_ui_card(canvas, GX, 288, GW, 560, G_BORDER, 2.0);
        let cx = GX + GW / 2;
        canvas.fill_round_rect(cx - 60, 340, 120, 120, 26, 0);
        let gw = self.ui_text_width("B", 72) as i32;
        self.ui_draw_text_ink(canvas, cx - gw / 2, 400, "B", FS_DISPLAY, 255);
        let title = "连接 BookOrbit 书库";
        let tw = self.ui_font.text_width(title, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, cx - tw / 2, 486, title, FS_TITLE, G_INK);
        self.ui_draw_text_centered(canvas, GX, 540, GW, 40, "填入 BookOrbit 地址与 API Key，把远端书目、封面和下载带到书库。", FS_SECONDARY, G_MUTED);
        self.draw_button(canvas, 566, 630, 408, 84, "测试并连接", FS_CONTROL, true);
        self.ui_draw_text_centered(canvas, GX, 760, GW, 40, "也可从「我的 → BookOrbit 书库」进入设置子页", FS_SECONDARY, G_MUTED);
    }

    fn bookorbit_status_title(&self) -> &'static str {
        match self.bookorbit.status {
            1 => "已连接",
            2 => "连接失败",
            _ => "未连接",
        }
    }

    fn bookorbit_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, value: &str, sub: &str, toggle: Option<bool>) {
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

    pub(super) fn render_bookorbit_settings(&mut self, canvas: &mut Canvas) {
        draw_icon(canvas, Icon::Back, 44, 14, 68, 0);
        self.ui_font.draw_text(canvas, 126, 22, "BookOrbit 书库", FS_TITLE, G_INK);
        let meta = "REST API · kosync";
        let mw = self.ui_font.text_width(meta, FS_SECONDARY) as i32;
        self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, meta, FS_SECONDARY, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);

        draw_ui_card(canvas, 56, 118, 1160, 140, G_BORDER, 2.0);
        let status = self.bookorbit.status;
        let status_title = self.bookorbit_status_title();
        let name = "BookOrbit 书库";
        self.ui_font.draw_text(canvas, 84, 142, name, FS_TITLE, G_INK);
        let nw = self.ui_font.text_width(name, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, 84 + nw + 18, 150, status_title, FS_SECONDARY, if status == 2 { G_INK } else { G_MUTED });
        let err = self.bookorbit.error.clone();
        let base: String = self.bookorbit.config.base_url.trim().to_string();
        let enabled = self.bookorbit.config.enabled;
        let detail = if status == 2 && !err.is_empty() {
            truncate(&err, 40)
        } else if !base.is_empty() {
            base.clone()
        } else {
            "填写 BookOrbit 地址与 API Key 后点「测试连接」".to_string()
        };
        let d = self.ui_fit_text(&detail, FS_SECONDARY, 900);
        self.ui_draw_text(canvas, 84, 196, &d, FS_SECONDARY, G_MUTED);
        self.draw_toggle_switch(canvas, 56 + 1160 - 28 - 92, 118 + (140 - 48) / 2, enabled);

        let base_val = if base.is_empty() { "未设置".to_string() } else { base };
        let key_val = if self.bookorbit.config.api_key.trim().is_empty() { "未填写".to_string() } else { "已保存 · 点击修改".to_string() };
        let ku = self.bookorbit.config.koreader_user.trim();
        let ku_val = if ku.is_empty() { "未填写（可选）".to_string() } else { ku.to_string() };
        let kk_val = if self.bookorbit.config.koreader_key.is_empty() { "未填写（可选）".to_string() } else { "已保存 · 点击修改".to_string() };
        let test_val = if self.bookorbit.test_result.is_empty() { "点击测试（health / auth / version）".to_string() } else { self.bookorbit.test_result.clone() };
        let sync_val = if self.bookorbit.loading {
            "同步中…".to_string()
        } else if self.bookorbit.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.bookorbit.config.last_sync, now_ts()))
        } else {
            "未同步".to_string()
        };
        let rows: [(String, String, &str, Option<bool>); 8] = [
            ("BookOrbit 地址".to_string(), base_val, "点击编辑 · 服务地址；也可在网页端「在线资源」填写", None),
            ("API Key".to_string(), key_val, "点击编辑 · 设置 → You → API keys 创建；也可在网页填写", None),
            ("KOReader 用户名".to_string(), ku_val, "点击编辑 · 用于进度同步（设置 → KOReader 创建凭据，无需安装 KOReader）", None),
            ("KOReader 密码".to_string(), kk_val, "点击编辑 · 进度同步凭据密码（本机保存，不写入日志）", None),
            ("测试连接".to_string(), test_val, "校验地址 / API Key / 版本与 KOReader 进度凭据", None),
            ("启用 BookOrbit 书库".to_string(), String::new(), "关闭后书架隐藏「BookOrbit 书库」来源并停用同步", Some(self.bookorbit.config.enabled)),
            ("回传阅读进度".to_string(), String::new(), "开启后按 KOReader kosync 协议双向同步阅读进度", Some(self.bookorbit.config.report_progress)),
            ("同步书架".to_string(), sync_val, "拉取 BookOrbit 可见书库的书目并合并到本机书架", None),
        ];
        for (i, (label, value, sub, tg)) in rows.iter().enumerate() {
            let y = 286 + i as i32 * 116;
            let value = if i == 4 && value.starts_with("失败") { truncate(value, 34) } else { value.clone() };
            self.bookorbit_row(canvas, y, label, &value, sub, *tg);
        }
        // 底部说明：按内容宽度自动换行，避免长路径/长文案溢出右边界
        let foot_paras = [
            "API Key 与 KOReader 凭据只保存在本机 bookorbit.json；书目点「阅读」时下载到 import/bookorbit。",
            "进度按 KOReader kosync 协议读写（percentage 0..1，document = 文件 partialMD5）。",
            "也可在网页端「在线资源」填写 BookOrbit 地址、API Key 与 KOReader 凭据。",
        ];
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let foot_gap = 6i32;
        let para_gap = 12i32;
        let max_w = (sw() - 112).max(120) as usize;
        let foot_max_y = SUB_BOTTOM_Y80 - 28;
        let mut fy = 1240i32;
        'outer_foot: for para in foot_paras {
            for line in self.ui_wrap_text(para, FS_SECONDARY, max_w) {
                if fy + lb_sec.height > foot_max_y { break 'outer_foot; }
                self.ui_draw_text_baseline(canvas, 56, fy + lb_sec.ascent, &line, FS_SECONDARY, G_MUTED);
                fy += lb_sec.height + foot_gap;
            }
            fy += para_gap - foot_gap;
        }

        if !self.message.is_empty() {
            let m = truncate(&self.message, 52);
            self.ui_draw_text_centered(canvas, 56, 1530, SCREEN_W as i32 - 112, 38, &m, FS_SECONDARY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 332, SUB_BOTTOM_Y80, 300, BOTTOM_ROW_H, "立即同步", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 260, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "完成", FS_CONTROL, true);
    }

    pub(super) fn tap_bookorbit_settings(&mut self, x: i32, y: i32) {
        if (x >= 40 && x <= 124 && y >= 8 && y <= 92) || self.bottom_back_hit(x, y) {
            self.save_bookorbit_config();
            self.bookorbit_back_to();
            return;
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 332 && x < 632 {
                self.start_bookorbit_sync();
                return;
            }
            if x >= sw() - 56 - 260 && x <= sw() - 56 {
                self.save_bookorbit_config();
                self.bookorbit_back_to();
                return;
            }
        }
        // 顶部状态卡胶囊开关
        if x >= 56 + 1160 - 28 - 92 && x <= 56 + 1160 - 28 && y >= 118 + (140 - 48) / 2 && y <= 118 + (140 + 48) / 2 {
            self.bookorbit.config.enabled = !self.bookorbit.config.enabled;
            self.bookorbit.error.clear();
            self.bookorbit.status = if self.bookorbit_configured() { 1 } else { 0 };
            self.save_bookorbit_config();
            self.message = if self.bookorbit.config.enabled { "BookOrbit 书库：已启用".to_string() } else { "BookOrbit 书库：已停用".to_string() };
            self.flash = true;
            return;
        }
        if x < 56 || x >= 56 + 1160 { return; }
        let mut hit: Option<usize> = None;
        for i in 0..8usize {
            let ry = 286 + i as i32 * 116;
            if y >= ry && y < ry + 104 { hit = Some(i); break; }
        }
        let Some(idx) = hit else { return; };
        match idx {
            0 => {
                self.bookorbit.input_field = 1;
                self.ime.clear();
                self.ime.set_text(self.bookorbit.config.base_url.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::BookOrbitUrl);
            }
            1 => {
                self.bookorbit.input_field = 2;
                self.ime.clear();
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::BookOrbitApiKey);
            }
            2 => {
                self.bookorbit.input_field = 3;
                self.ime.clear();
                self.ime.set_text(self.bookorbit.config.koreader_user.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::BookOrbitUser);
            }
            3 => {
                self.bookorbit.input_field = 4;
                self.ime.clear();
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::BookOrbitPass);
            }
            4 => self.start_bookorbit_test(),
            5 => {
                self.bookorbit.config.enabled = !self.bookorbit.config.enabled;
                self.bookorbit.error.clear();
                self.bookorbit.status = if self.bookorbit_configured() { 1 } else { 0 };
                self.save_bookorbit_config();
                self.message = if self.bookorbit.config.enabled { "BookOrbit 书库：已启用".to_string() } else { "BookOrbit 书库：已停用".to_string() };
                self.flash = true;
            }
            6 => {
                self.bookorbit.config.report_progress = !self.bookorbit.config.report_progress;
                self.save_bookorbit_config();
                self.message = if self.bookorbit.config.report_progress {
                    if self.bookorbit.config.koreader_user.trim().is_empty() || self.bookorbit.config.koreader_key.is_empty() {
                        "已开启进度回传，但尚未填写 KOReader 凭据".to_string()
                    } else { "阅读进度同步：已开启".to_string() }
                } else { "阅读进度同步：已关闭".to_string() };
                self.flash = true;
            }
            _ => self.start_bookorbit_sync(),
        }
    }

    // ===== BookOrbit 书库列表 =====

    fn bookorbit_status_line(&self) -> String {
        if self.bookorbit.loading {
            return "正在同步 BookOrbit 书库…".to_string();
        }
        if self.bookorbit.status == 2 && !self.bookorbit.error.is_empty() {
            return truncate(&self.bookorbit.error, 22);
        }
        let n = self.bookorbit_book_count();
        let age = if self.bookorbit.config.last_sync > 0 {
            format!("上次同步 {}", fmt_sync_age(self.bookorbit.config.last_sync, now_ts()))
        } else {
            "尚未同步".to_string()
        };
        format!("已连接 · {} 本 · {}", n, age)
    }

    fn bookorbit_lib_page_count(&self) -> usize {
        let n = self.bookorbit_lib_books().len();
        ((n + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1)
    }

    pub(super) fn render_bookorbit_lib(&mut self, canvas: &mut Canvas) {
        let books = self.bookorbit_lib_books();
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
            self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, "搜索 BookOrbit 书库 / 书名 / 作者", FS_BODY, G_MUTED);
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

        let (connected, status_txt) = self.bookorbit_inline_status();
        let sync_label = if self.bookorbit.loading { "同步中" } else { "同步" };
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
            let msg = if !self.shelf_search.trim().is_empty() { "没有找到匹配的书籍" } else { "BookOrbit 书库还没有书" };
            let area_h = (BOTTOM_ROW_Y - 16 - 280).max(80);
            self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280, SHELF_MAIN_R - SHELF_MAIN_X, area_h, msg, FS_TITLE, 85);
            if self.shelf_search.trim().is_empty() && !self.bookorbit.loading {
                self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280 + area_h / 2 + 40, SHELF_MAIN_R - SHELF_MAIN_X, 40, "确认 BookOrbit 可访问后点「同步」", FS_SECONDARY, G_MUTED);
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
                let tail = if !downloaded {
                    "需下载".to_string()
                } else if b.chapter_count > 0 {
                    format!("{} 章", b.chapter_count)
                } else {
                    "未解析".to_string()
                };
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
            let sync_label = if self.bookorbit.loading { "同步中…" } else { "同步书架" };
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, 216, BOTTOM_ROW_H, sync_label, FS_CONTROL, false);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页", self.shelf_page + 1, pages);
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + 216, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        }
    }

    pub(super) fn tap_bookorbit_lib(&mut self, x: i32, y: i32) {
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
                self.start_bookorbit_sync();
                return;
            }
            if x >= SHELF_MAIN_X + 166 && x < SHELF_MAIN_X + 316 {
                self.open_bookorbit_settings();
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
                            detail: "仅从本机书架移除，不会删除 BookOrbit 服务器上的书".to_string(),
                            action: DialogAction::RemoveBooks(ids),
                        });
                        self.flash = false;
                    }
                    return;
                }
                if x >= SHELF_MAIN_X + bw + bgap && x < SHELF_MAIN_X + bw + bgap + bw {
                    let books = self.bookorbit_lib_books();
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
                self.start_bookorbit_sync();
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
                let pages = self.bookorbit_lib_page_count();
                if self.shelf_page + 1 < pages {
                    self.shelf_page += 1;
                    self.flash = true;
                }
                return;
            }
            if self.shelf_manage { return; }
        }
        if let Some(row) = self.shelf_lib_row_at(x, y) {
            let books = self.bookorbit_lib_books();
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
                self.open_bookorbit_book(&b);
            }
        }
    }
}
