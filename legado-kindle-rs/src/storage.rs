use crate::model::{Book, Chapter, DictRule, HighlightRule, PdfBookConfig, ReadConfig, ReadSession, ReadingProgress, ReplaceRule, TxtTocRule};
use serde::{Deserialize, Serialize};
use legado_ipc::local_book::{clean_book_title, DocReflowOptions, ImportedBook, PdfOutlineItem};
use legado_ipc::WorkerRequest;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 目录索引条目：正文不再以 JSON 转义形式整本存储，而是拼接在 chapters.txt，
/// 按偏移/长度按章读取（参考 kindle-legado 按章按需加载，避免打开 20MB+ 的整本 JSON）。
#[derive(Serialize, Deserialize)]
struct TocEntry {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    off: u64,
    #[serde(default)]
    len: u64,
    /// 目录层级（0 顶层；旧缓存缺省为 0）
    #[serde(default)]
    level: u8,
}

/// PDF 页渲染文本层块（位图像素坐标，自上而下）；overlay=true 表示背景已抹白文字、由阅读器重绘。
#[derive(Clone, Debug, Default)]
pub struct PdfTextRun {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fs: f32,
    pub text: String,
    pub overlay: bool,
}

/// PDF 重排章节内的可点击链接：text 为触发的文本行标签。
#[derive(Clone, Debug, Default)]
pub struct PdfReflowLink {
    pub text: String,
    /// "p" 跳页（page 为目标页索引）/ "u" 外部链接
    pub kind: String,
    pub page: usize,
    pub url: String,
}

/// 图文混排页内的可点击链接（页坐标 x/y/w/h），由引擎随章节缓存写入。
#[derive(Clone, Debug, Default)]
pub struct DocPageLink {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// "p" 同章页 / "a" 本章锚点 / "c" 其他章节 / "u" 外部或无法解析链接
    pub kind: String,
    pub target: usize,
    pub anchor: String,
    pub uri: String,
}

/// 解析章节缓存 links 中的单条链接数组：[x,y,w,h,kind,extra...]
fn parse_doc_link(v: &serde_json::Value) -> Option<DocPageLink> {
    let a = v.as_array()?;
    if a.len() < 6 { return None; }
    let f = |i: usize| a.get(i).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(0.0);
    let kind = a.get(4)?.as_str()?.to_string();
    let mut l = DocPageLink { x: f(0), y: f(1), w: f(2), h: f(3), kind, ..Default::default() };
    match l.kind.as_str() {
        "p" => l.target = a.get(5).and_then(|x| x.as_u64()).unwrap_or(0) as usize,
        "a" => l.anchor = a.get(5).and_then(|x| x.as_str()).unwrap_or("").to_string(),
        "c" => {
            l.target = a.get(5).and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            l.anchor = a.get(6).and_then(|x| x.as_str()).unwrap_or("").to_string();
        }
        "u" => l.uri = a.get(5).and_then(|x| x.as_str()).unwrap_or("").to_string(),
        _ => return None,
    }
    Some(l)
}

/// 应用书库目录
pub const BOOKS_DIR: &str = "/mnt/us/books";
/// Kindle 自带阅读器默认书籍目录
pub const KINDLE_DOCS_DIR: &str = "/mnt/us/documents";
/// 递归扫描最大目录深度（根目录为 0）
const MAX_SCAN_DEPTH: usize = 5;

/// 是否属于应用书库或 Kindle 默认书籍目录下的本地书籍路径
pub fn is_library_book_path(path: &str) -> bool {
    path.starts_with("/mnt/us/books/") || path.starts_with("/mnt/us/documents/")
}

/// 按文件所在子目录得到自动分类名：
/// 仅应用自有书库 `/mnt/us/books/<分类>/…` 取第一级目录名作为自动分类；
/// Kindle 系统书库 `/mnt/us/documents` 的文件夹是系统自带归类，导入时不同步，统一返回空字符串由用户手动分类。
/// 根目录文件、目录外文件与名为「未分类」的文件夹返回空字符串。
pub fn category_for_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let Some(rel) = s.strip_prefix("/mnt/us/books/") else {
        return String::new();
    };
    let Some((first, _)) = rel.split_once('/') else {
        return String::new();
    };
    let name = first.trim();
    if name.is_empty() || name == "未分类" {
        return String::new();
    }
    name.to_string()
}

fn is_book_file_name(name: &str) -> bool {
    if name.starts_with('.') || name == "My Clippings.txt" || name.starts_with("JAILBROKEN") { return false; }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "txt" | "epub" | "html" | "htm" | "xhtml" | "mobi" | "azw" | "azw3" | "prc" | "pdf")
}

fn is_ignored_scan_dir(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    name.starts_with('.') || name.starts_with('#') || name.starts_with('@')
        || low.ends_with(".sdr")
        || matches!(low.as_str(), "__macosx" | "$recycle.bin" | "system volume information" | "lost+found")
}

fn collect_book_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize, skip_dictionaries: bool) {
    if depth > MAX_SCAN_DEPTH { return; }
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for ent in rd.flatten() {
        let Ok(ft) = ent.file_type() else { continue; };
        if ft.is_symlink() { continue; }
        let name = ent.file_name().to_string_lossy().to_string();
        let p = ent.path();
        if ft.is_dir() {
            if is_ignored_scan_dir(&name) { continue; }
            if skip_dictionaries && depth == 0 && name.eq_ignore_ascii_case("dictionaries") { continue; }
            collect_book_files(&p, out, depth + 1, skip_dictionaries);
        } else if ft.is_file() && is_book_file_name(&name) {
            out.push(p);
        }
    }
}

pub const DEFAULT_SOURCES: &str = include_str!("../assets/default_sources.json");
pub const DEFAULT_HIGHLIGHT_RULES: &str = include_str!("../assets/highlight_rules.json");

/// 离线缓存进度记录（按书保存最近一轮结果，对齐 legado-eink CacheStatsStore）。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CacheRecord {
    #[serde(default)]
    pub book_url: String,
    #[serde(default)]
    pub book_name: String,
    #[serde(default)]
    pub planned: usize,
    #[serde(default)]
    pub success: usize,
    #[serde(default)]
    pub fail: usize,
    #[serde(default)]
    pub fail_indexes: Vec<usize>,
    #[serde(default)]
    pub retrying: usize,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub update_time: i64,
}

/// 可重排文档文本层元数据：章节归一化文本与每章每页起始字符偏移（由导入时写入）。
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct DocReflowMeta {
    #[serde(default)]
    pub texts: Vec<String>,
    #[serde(default)]
    pub starts: Vec<Vec<usize>>,
    /// 章节页标记按需排版（首次打开该章时生成）
    #[serde(default)]
    pub lazy: bool,
    /// 生成该缓存时的输出模式（true=图文混排矢量，false=位图）
    #[serde(default)]
    pub vector: Option<bool>,
}

pub struct Store {
    /// 应用总目录（/mnt/us/legado-kindle）
    pub root: PathBuf,
    /// 配置/书架/书源/规则等数据目录（root/data）
    pub dir: PathBuf,
    /// 章节/封面/分页/发现页封面等缓存目录（root/cache）
    pub cache_dir: PathBuf,
}

pub fn now_ts() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn collect_cache_files(dir: &Path, out: &mut Vec<(SystemTime, u64, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for ent in rd.flatten() {
        let p = ent.path();
        let Ok(meta) = ent.metadata() else { continue; };
        if meta.is_dir() {
            if ent.file_name().to_string_lossy() == "raw" { continue; }
            collect_cache_files(&p, out);
        } else if meta.is_file() {
            out.push((meta.modified().unwrap_or(UNIX_EPOCH), meta.len(), p));
        }
    }
}

fn prune_cache_files(files: &mut Vec<(SystemTime, u64, PathBuf)>, max_bytes: u64, max_files: usize) -> usize {
    let mut total: u64 = files.iter().map(|x| x.1).sum();
    let mut count = files.len();
    if total <= max_bytes && count <= max_files { return 0; }
    files.sort_by_key(|x| x.0);
    let mut removed = 0usize;
    for (_, size, path) in files.iter() {
        if total <= max_bytes && count <= max_files { break; }
        if fs::remove_file(path).is_ok() {
            total = total.saturating_sub(*size);
            count = count.saturating_sub(1);
            removed += 1;
        }
    }
    removed
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        let dir = root.join("data");
        let cache_dir = root.join("cache");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::create_dir_all(cache_dir.join("books"));
        let _ = fs::create_dir_all(root.join("backup"));
        let _ = fs::create_dir_all(root.join("logs"));
        let _ = fs::create_dir_all(root.join("import").join("booksources"));
        let _ = fs::create_dir_all(root.join("import").join("replaces"));
        Store { root, dir, cache_dir }
    }

    pub fn cache_books_dir(&self) -> PathBuf { self.cache_dir.join("books") }
    pub fn explore_covers_dir(&self) -> PathBuf { self.cache_dir.join("explore-covers") }

    pub fn library_path(&self) -> PathBuf { self.dir.join("library.json") }
    pub fn config_path(&self) -> PathBuf { self.dir.join("config.json") }
    pub fn sources_path(&self) -> PathBuf { self.dir.join("sources.json") }
    pub fn reading_history_path(&self) -> PathBuf { self.dir.join("reading_history.json") }

    pub fn load_read_sessions(&self) -> Vec<ReadSession> {
        fs::read_to_string(self.reading_history_path()).ok().and_then(|s| serde_json::from_str::<Vec<ReadSession>>(&s).ok()).unwrap_or_default()
    }

    /// 保存阅读会话：裁剪到最近 8000 条且不超过 3 年，避免文件无限增长
    pub fn save_read_sessions(&self, sessions: &[ReadSession]) {
        let cutoff = now_ts() - 3 * 365 * 86400;
        let mut list: Vec<&ReadSession> = sessions.iter().filter(|s| s.end >= cutoff).collect();
        if list.len() > 8000 { list = list.split_off(list.len() - 8000); }
        if let Ok(s) = serde_json::to_string(&list) { let _ = crate::fsutil::write_atomic_str(&self.reading_history_path(), &s); }
    }

    pub fn load_library(&self) -> Vec<Book> {
        let mut books: Vec<Book> = fs::read_to_string(self.library_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        for b in books.iter_mut() {
            let clean = clean_book_title(&b.title);
            if clean != b.title { b.title = clean; }
        }
        books
    }

    pub fn save_library(&self, books: &[Book]) {
        if let Ok(s) = serde_json::to_string_pretty(books) { let _ = crate::fsutil::write_atomic_str(&self.library_path(), &s); }
    }

    pub fn load_config(&self) -> ReadConfig {
        let mut cfg: ReadConfig = fs::read_to_string(self.config_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // 旧版默认开启的 256 级抖动会把文字抗锯齿误差扩散到白底（底色发脏），迁移后默认关闭
        if !cfg.dither_v2 {
            cfg.dither_v2 = true;
            self.save_config_now(&cfg);
        }
        // 屏幕方向精简为三选（0 竖屏 1 左横 2 右横）：旧 2 横屏映射为左横，其余旧值归一为竖屏
        if !cfg.orientation_v2 {
            cfg.screen_orientation = if cfg.screen_orientation == 2 { 1 } else { 0 };
            cfg.orientation_v2 = true;
            self.save_config_now(&cfg);
        }
        // 翻页动画改为默认关闭：旧版默认开启，一次迁移关闭（之后用户手动开启仍保留）
        if !cfg.page_anim_off_v1 {
            cfg.page_anim = false;
            cfg.page_anim_off_v1 = true;
            self.save_config_now(&cfg);
        }
        // SSH 与内置 Web 服务默认关闭：旧配置一次关闭 Web（之后手动开启仍保留）
        if !cfg.web_default_off_v1 {
            cfg.web_enabled = false;
            cfg.web_default_off_v1 = true;
            self.save_config_now(&cfg);
        }
        // 方案 A 尺度迁移：旧的默认 34px/1.55/56/70 自动切到 44px/1.64/72/48
        if (cfg.font_size - 34.0).abs() < 0.01 && (cfg.line_height - 1.55).abs() < 0.01 && cfg.margin_h == 56 && cfg.margin_v == 70 {
            cfg.font_size = 44.0;
            cfg.line_height = 1.64;
            cfg.margin_h = 72;
            cfg.margin_v = 48;
            self.save_config_now(&cfg);
        }
        if cfg.sanitize_click_actions() {
            self.save_config_now(&cfg);
        }
        cfg
    }

    /// 配置异步合并落盘：连续调节亮度/暖光或快速切换设置时，只写最后一次快照，
    /// 避免 vfat 写入阻塞界面；退出/休眠等关键时刻用 save_config_now 同步写入。
    pub fn save_config(&self, cfg: &ReadConfig) {
        let Ok(s) = serde_json::to_string_pretty(cfg) else { return; };
        static TX: OnceLock<Mutex<mpsc::Sender<(PathBuf, String)>>> = OnceLock::new();
        let tx = TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(PathBuf, String)>();
            std::thread::spawn(move || {
                while let Ok((mut path, mut body)) = rx.recv() {
                    while let Ok((p, b)) = rx.recv_timeout(Duration::from_millis(150)) {
                        path = p;
                        body = b;
                    }
                    let _ = crate::fsutil::write_atomic(&path, body.as_bytes());
                }
            });
            Mutex::new(tx)
        });
        if let Ok(tx) = tx.lock() {
            let _ = tx.send((self.config_path(), s));
        }
    }

    /// 同步写入配置（启动迁移、退出、休眠时使用）。
    pub fn save_config_now(&self, cfg: &ReadConfig) {
        if let Ok(s) = serde_json::to_string_pretty(cfg) { let _ = crate::fsutil::write_atomic_str(&self.config_path(), &s); }
    }

    pub fn ensure_sources(&self) {
        if !self.sources_path().exists() {
            let _ = crate::fsutil::write_atomic_str(&self.sources_path(), DEFAULT_SOURCES);
        }
    }

    pub fn load_sources(&self) -> Vec<serde_json::Value> {
        self.ensure_sources();
        fs::read_to_string(self.sources_path()).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    pub fn save_sources(&self, sources: &[serde_json::Value]) {
        if let Ok(s) = serde_json::to_string_pretty(sources) { let _ = crate::fsutil::write_atomic_str(&self.sources_path(), &s); }
    }

    pub fn replace_rules_path(&self) -> PathBuf { self.dir.join("replace_rules.json") }

    pub fn load_replace_rules(&self) -> Vec<ReplaceRule> {
        fs::read_to_string(self.replace_rules_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save_replace_rules(&self, rules: &[ReplaceRule]) {
        if let Ok(s) = serde_json::to_string_pretty(rules) { let _ = crate::fsutil::write_atomic_str(&self.replace_rules_path(), &s); }
    }

    pub fn highlight_rules_path(&self) -> PathBuf { self.dir.join("highlight_rules.json") }

    /// 首次启动写入内置高亮规则（与原版 assets/defaultData/highlightRules.json 一致）。
    pub fn ensure_highlight_rules(&self) {
        let path = self.highlight_rules_path();
        if !path.exists() {
            let _ = crate::fsutil::write_atomic_str(&path, DEFAULT_HIGHLIGHT_RULES);
        }
    }

    pub fn load_highlight_rules(&self) -> Vec<HighlightRule> {
        self.ensure_highlight_rules();
        fs::read_to_string(self.highlight_rules_path()).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    pub fn save_highlight_rules(&self, rules: &[HighlightRule]) {
        if let Ok(s) = serde_json::to_string_pretty(rules) { let _ = crate::fsutil::write_atomic_str(&self.highlight_rules_path(), &s); }
    }

    pub fn dict_rules_path(&self) -> PathBuf { self.dir.join("dict_rules.json") }

    /// 本地词典文件存储目录
    pub fn dicts_dir(&self) -> PathBuf { self.dir.join("dicts") }

    pub fn load_dict_rules(&self) -> Vec<DictRule> {
        let path = self.dict_rules_path();
        let existed = path.exists();
        let mut rules: Vec<DictRule> = fs::read_to_string(&path).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        let before = rules.len();
        // 保留全部自定义/本地/网络词典规则；仅在首次使用或规则为空时补回默认海词网络词典
        if !existed || rules.is_empty() {
            for d in crate::model::default_dict_rules() {
                if !rules.iter().any(|r| r.name == d.name) { rules.push(d); }
            }
        }
        // 旧默认海词中文规则整页抓 body 噪音大：迁移到释义块选择器 id.cy@all
        let mut migrated = false;
        for r in rules.iter_mut() {
            if r.url_rule.trim() == "https://hanyu.dict.cn/{{key}}" && r.show_rule.trim() == "tag.body@all" {
                r.show_rule = "id.cy@all".to_string();
                migrated = true;
            }
        }
        rules.sort_by_key(|r| r.sort_number);
        if rules.len() != before || !existed || migrated {
            self.save_dict_rules(&rules);
        }
        rules
    }

    pub fn notes_path(&self) -> PathBuf { self.dir.join("notes.json") }
    pub fn load_notes(&self) -> Vec<crate::model::BookNote> {
        fs::read_to_string(self.notes_path()).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }
    pub fn save_notes(&self, notes: &[crate::model::BookNote]) {
        if let Ok(s) = serde_json::to_string_pretty(notes) { let _ = crate::fsutil::write_atomic_str(&self.notes_path(), &s); }
    }
    pub fn dict_history_path(&self) -> PathBuf { self.dir.join("dict_history.json") }
    pub fn load_dict_history(&self) -> Vec<crate::model::DictRecord> {
        fs::read_to_string(self.dict_history_path()).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }
    pub fn save_dict_history(&self, items: &[crate::model::DictRecord]) {
        if let Ok(s) = serde_json::to_string_pretty(items) { let _ = crate::fsutil::write_atomic_str(&self.dict_history_path(), &s); }
    }

    pub fn save_dict_rules(&self, rules: &[DictRule]) {
        if let Ok(s) = serde_json::to_string_pretty(rules) { let _ = crate::fsutil::write_atomic_str(&self.dict_rules_path(), &s); }
    }

    pub fn txt_toc_rules_path(&self) -> PathBuf { self.dir.join("txt_toc_rules.json") }

    /// 首次使用时写入内置 TXT 目录规则；文件已存在（哪怕为空数组）则以文件为准。
    pub fn ensure_txt_toc_rules(&self) {
        let path = self.txt_toc_rules_path();
        if !path.exists() {
            self.save_txt_toc_rules(&crate::model::default_txt_toc_rules());
        }
    }

    pub fn load_txt_toc_rules(&self) -> Vec<TxtTocRule> {
        self.ensure_txt_toc_rules();
        fs::read_to_string(self.txt_toc_rules_path()).ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_else(crate::model::default_txt_toc_rules)
    }

    pub fn save_txt_toc_rules(&self, rules: &[TxtTocRule]) {
        if let Ok(s) = serde_json::to_string_pretty(rules) { let _ = crate::fsutil::write_atomic_str(&self.txt_toc_rules_path(), &s); }
    }

    pub fn chapters_path(&self, id: &str) -> PathBuf { self.cache_dir.join("books").join(id).join("chapters.json") }
    pub fn cover_path(&self, id: &str) -> PathBuf { self.cache_dir.join("books").join(id).join("cover.bin") }
    fn cover_marker(&self, id: &str) -> PathBuf { self.cache_dir.join("books").join(id).join("cover.v2") }
    pub fn cover_is_current(&self, id: &str) -> bool { self.cover_marker(id).is_file() }
    pub fn images_dir(&self, id: &str) -> PathBuf { self.cache_dir.join("books").join(id).join("images") }

    /// 旧 PDF 图片缓存迁移（按页裁白边上线前生成的整页图）：清一次旧图并落标记，
    /// 后续懒提取按新流程检测白边并缓存裁剪框。
    pub fn migrate_pdf_image_crop(&self, id: &str) {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return; }
        let dir = self.images_dir(id);
        let marker = dir.join(".pdfcrop1");
        if marker.is_file() { return; }
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().ends_with(".bin") {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
        let _ = fs::create_dir_all(&dir);
        let _ = crate::fsutil::write_atomic(&marker, b"1");
    }


    fn pdf_config_path(&self, id: &str) -> PathBuf {
        self.cache_dir.join("books").join(id).join("pdf_config.json")
    }

    /// 读取单书 PDF 排版配置（当前设置 + 已保存主题）；缺失时返回默认配置。
    pub fn load_pdf_book_config(&self, id: &str) -> PdfBookConfig {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return PdfBookConfig::default(); }
        let path = self.pdf_config_path(id);
        fs::read_to_string(&path).ok()
            .and_then(|s| serde_json::from_str::<PdfBookConfig>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_pdf_book_config(&self, id: &str, cfg: &PdfBookConfig) {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return; }
        let d = self.cache_dir.join("books").join(id);
        let _ = fs::create_dir_all(&d);
        if let Ok(s) = serde_json::to_string_pretty(cfg) {
            let _ = crate::fsutil::write_atomic_str(&self.pdf_config_path(id), &s);
        }
    }

    /// 删除 PDF 大纲缓存（「重新提取书签目录」用，下次解析重新写入）。
    pub fn remove_pdf_outline_cache(&self, id: &str) {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return; }
        let _ = fs::remove_file(self.cache_dir.join("books").join(id).join("pdf_toc.json"));
    }

    /// 单本书正文图像缓存字节数（images/*.bin）。
    pub fn book_image_cache_bytes(&self, id: &str) -> u64 {
        let dir = self.images_dir(id);
        let mut total = 0u64;
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().ends_with(".bin") {
                    if let Ok(m) = e.metadata() { total = total.saturating_add(m.len()); }
                }
            }
        }
        total
    }

    /// 全部书籍正文图像缓存字节数。
    pub fn all_image_cache_bytes(&self) -> u64 {
        let books = self.cache_dir.join("books");
        let mut total = 0u64;
        if let Ok(rd) = fs::read_dir(&books) {
            for e in rd.flatten() {
                let dir = e.path().join("images");
                if let Ok(inner) = fs::read_dir(&dir) {
                    for f in inner.flatten() {
                        if f.file_name().to_string_lossy().ends_with(".bin") {
                            if let Ok(m) = f.metadata() { total = total.saturating_add(m.len()); }
                        }
                    }
                }
            }
        }
        total
    }

    /// 清理单本书 images/*.bin，保留 images.idx 与目录索引，返回释放字节数。
    pub fn clear_book_image_cache(&self, id: &str) -> u64 {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return 0; }
        let dir = self.images_dir(id);
        let mut freed = 0u64;
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().ends_with(".bin") {
                    let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                    if fs::remove_file(e.path()).is_ok() { freed = freed.saturating_add(len); }
                }
            }
        }
        // 位图清空后旧 PDF 文本层侧栏不再匹配，一并清理，待重渲染重写
        let tdir = self.cache_dir.join("books").join(id).join("pdf_text");
        if let Ok(rd) = fs::read_dir(&tdir) {
            for e in rd.flatten() { let _ = fs::remove_file(e.path()); }
        }
        freed
    }

    /// 清理全库正文图像缓存，返回释放字节数。
    pub fn clear_all_image_cache(&self) -> u64 {
        let books = self.cache_dir.join("books");
        let mut freed = 0u64;
        if let Ok(rd) = fs::read_dir(&books) {
            for e in rd.flatten() {
                let dir = e.path().join("images");
                if let Ok(inner) = fs::read_dir(&dir) {
                    for f in inner.flatten() {
                        if f.file_name().to_string_lossy().ends_with(".bin") {
                            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                            if fs::remove_file(f.path()).is_ok() { freed = freed.saturating_add(len); }
                        }
                    }
                }
            }
        }
        freed
    }

    /// 读取某页在 images.idx 中的规格字符串。
    pub fn pdf_page_spec(&self, id: &str, hash: &str) -> Option<String> {
        if id.is_empty() || id.contains('/') || id.contains('\\') || hash.is_empty() || hash.contains('/') { return None; }
        let idx_path = self.cache_dir.join("books").join(id).join("images.idx");
        let text = fs::read_to_string(idx_path).ok()?;
        let map: HashMap<String, String> = serde_json::from_str(&text).ok()?;
        map.get(hash).cloned()
    }

    /// 去掉全书 PDF 页规格里的裁剪框（重新检测白边用），保留基准宽高。
    pub fn reset_pdf_crop_specs(&self, id: &str) -> bool {
        self.edit_pdf_crop_specs(id, None)
    }

    /// 去掉单页裁剪框（「重新检测本页」用）。
    pub fn reset_pdf_crop_for_hash(&self, id: &str, hash: &str) -> bool {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { return false; }
        self.edit_pdf_crop_specs(id, Some(hash))
    }

    fn edit_pdf_crop_specs(&self, id: &str, only_hash: Option<&str>) -> bool {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return false; }
        let idx_path = self.cache_dir.join("books").join(id).join("images.idx");
        let Ok(text) = fs::read_to_string(&idx_path) else { return false; };
        let Ok(mut map) = serde_json::from_str::<HashMap<String, String>>(&text) else { return false; };
        let mut changed = false;
        for (h, spec) in map.iter_mut() {
            if let Some(only) = only_hash { if h != only { continue; } }
            if !spec.starts_with("page:") { continue; }
            let base: Vec<&str> = spec.split(':').take(3).collect();
            if base.len() == 3 {
                let ns = base.join(":");
                if ns != *spec { *spec = ns; changed = true; }
            }
        }
        if changed {
            if let Ok(json) = serde_json::to_string(&map) {
                let _ = crate::fsutil::write_atomic_str(&idx_path, &json);
            }
        }
        changed
    }
    /// 是否已有 PDF 大纲缓存（用于旧书懒补提取：缺失时触发一次解析并落盘，即使结果为空）。
    pub fn pdf_outline_cached(&self, id: &str) -> bool {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return false; }
        let path = self.cache_dir.join("books").join(id).join("pdf_toc.json");
        // 旧缓存缺少 level 字段，视为未缓存，打开时懒补一次层级目录；空目录 [] 视为已缓存避免每次打开都重提取
        fs::read_to_string(&path).map(|s| {
            let t = s.trim();
            t == "[]" || t.contains("\"level\"")
        }).unwrap_or(false)
    }

    /// 读取 PDF 内嵌书签大纲目录（导入时由引擎写入 pdf_toc.json）；无大纲或缺失返回空。
    pub fn load_pdf_outline(&self, id: &str) -> Vec<PdfOutlineItem> {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return Vec::new(); }
        let path = self.cache_dir.join("books").join(id).join("pdf_toc.json");
        let Ok(text) = fs::read_to_string(&path) else { return Vec::new(); };
        serde_json::from_str::<Vec<PdfOutlineItem>>(&text).unwrap_or_default()
    }
    pub fn images_are_current(&self, id: &str) -> bool { self.images_dir(id).join(".v4").is_file() }
    pub fn mark_images_current(&self, id: &str) {
        let dir = self.images_dir(id);
        if fs::create_dir_all(&dir).is_ok() { let _ = crate::fsutil::write_atomic(&dir.join(".v4"), b"4"); }
    }

    /// 文档重排页缓存是否与当前输出模式一致（images.idx 规格末尾 :v/:b）。
    /// 非重排书（无 reflowpage 规格）或索引不可读时返回 true，避免无谓重排。
    pub fn images_mode_current(&self, id: &str, vector: bool) -> bool {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return true; }
        let idx_path = self.cache_dir.join("books").join(id).join("images.idx");
        let map = fs::read_to_string(&idx_path).ok()
            .and_then(|s| serde_json::from_str::<HashMap<String, String>>(&s).ok());
        let has_reflow = map.as_ref().map(|m| m.values().any(|s| s.starts_with("reflowpage:"))).unwrap_or(false);
        let meta = self.load_doc_reflow_meta(id);
        if let Some(m) = &meta {
            if m.lazy {
                // 懒章节缓存：模式以元数据记录为准（页规格随章节打开按需写入 images.idx）
                return m.vector == Some(vector);
            }
            // 旧版全量导入的元数据（无模式字段）在图文混排模式下视为过期，触发一次懒排版重导入
            if m.vector.is_none() && vector { return false; }
        } else if vector && has_reflow {
            return false;
        }
        let Some(map) = map else { return true; };
        let want = if vector { "v" } else { "b" };
        for spec in map.values() {
            if !spec.starts_with("reflowpage:") { continue; }
            if spec.rsplit(':').next().unwrap_or("") != want { return false; }
        }
        true
    }

    /// 可重排 EPUB/MOBI 由 legado-doc 整页渲染时的排版参数：按当前视口与阅读设置生成。
    pub fn reflow_import_options(&self) -> Option<DocReflowOptions> {
        let cfg = self.load_config();
        Some(DocReflowOptions {
            width: crate::fb::sw().max(1) as u32,
            height: crate::fb::sh().max(1) as u32,
            margin_top: cfg.pad_top() as f32,
            margin_bottom: cfg.pad_bottom() as f32,
            margin_left: cfg.pad_left() as f32,
            margin_right: cfg.pad_right() as f32,
            font_size: cfg.font_size.max(8.0),
            line_height: cfg.line_height.max(1.0),
            letter_spacing: cfg.letter_spacing,
            paragraph_spacing: cfg.paragraph_spacing,
            indent_chars: if cfg.indent { cfg.indent_chars } else { 0 },
            justify: cfg.text_justify,
            vector: cfg.doc_reflow_vector,
            font_file: if cfg.font_path.trim().is_empty() { None } else { Some(cfg.font_path.clone()) },
        })
    }
    pub fn image_path(&self, id: &str, hash: &str) -> PathBuf { self.images_dir(id).join(format!("{}.bin", hash)) }

    /// 读取图文混排页绘制指令缓存（DLST + JSON）；非该格式返回 None，由调用方回退位图绘制。
    pub fn load_chapter_display_list(&self, id: &str, hash: &str) -> Option<Vec<u8>> {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { return None; }
        let data = fs::read(self.image_path(id, hash)).ok()?;
        if data.len() > 5 && data.starts_with(b"DLST") { Some(data[4..].to_vec()) } else { None }
    }

    fn reflow_chapter_cache_path(&self, id: &str, chapter: usize) -> PathBuf {
        self.cache_dir.join("books").join(id).join(format!("reflow_ch_{}.json", chapter))
    }

    /// 读取某章已物化的页标记与页起始字符缓存（懒排版章节第一次打开时由引擎生成）。
    pub fn load_reflow_chapter_cache(&self, id: &str, chapter: usize) -> Option<(String, Vec<usize>)> {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return None; }
        let text = fs::read_to_string(self.reflow_chapter_cache_path(id, chapter)).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        // 旧缓存无超链接数据，视为失效以触发一次重排版
        if !v.get("links").map(|x| x.is_array()).unwrap_or(false) { return None; }
        let lines = v.get("lines").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let starts = v.get("starts").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|n| n.as_u64().map(|x| x as usize)).collect())
            .unwrap_or_default();
        Some((lines, starts))
    }

    fn save_reflow_chapter_cache(&self, id: &str, chapter: usize, lines: &str, starts: &[usize], links: &serde_json::Value, anchors: &serde_json::Value) {
        let path = self.reflow_chapter_cache_path(id, chapter);
        if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
        let v = serde_json::json!({ "lines": lines, "starts": starts, "links": links, "anchors": anchors });
        if let Ok(s) = serde_json::to_string(&v) {
            let _ = crate::fsutil::write_atomic_str(&path, &s);
        }
    }

    /// 读取某页 PDF 渲染文本层侧栏（cache/books/<id>/pdf_text/<hash>.json）。
    pub fn load_pdf_text_runs(&self, id: &str, hash: &str) -> Option<Vec<PdfTextRun>> {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return None; }
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { return None; }
        let text = fs::read_to_string(self.cache_dir.join("books").join(id).join("pdf_text").join(format!("{}.json", hash))).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        let arr = v.get("runs")?.as_array()?;
        let runs: Vec<PdfTextRun> = arr.iter().filter_map(|it| {
            let t = it.get("t").and_then(|x| x.as_str())?;
            if t.trim().is_empty() { return None; }
            let f = |k: &str| it.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            Some(PdfTextRun {
                x: f("x"), y: f("y"), w: f("w"), h: f("h"), fs: f("fs"),
                text: t.to_string(),
                overlay: it.get("o").and_then(|x| x.as_u64()).unwrap_or(0) != 0,
            })
        }).collect();
        Some(runs)
    }

    /// 读取 PDF 整页模式全文搜索用每页纯文本（缓存文件缺失返回空）。
    pub fn load_pdf_search_texts(&self, id: &str) -> Vec<String> {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return Vec::new(); }
        let path = self.cache_dir.join("books").join(id).join("pdf_search_texts.json");
        let Ok(text) = fs::read_to_string(path) else { return Vec::new(); };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new(); };
        v.get("texts").and_then(|x| x.as_array())
            .map(|a| a.iter().map(|s| s.as_str().unwrap_or("").to_string()).collect())
            .unwrap_or_default()
    }

    pub fn has_pdf_search_texts(&self, id: &str) -> bool {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return false; }
        self.cache_dir.join("books").join(id).join("pdf_search_texts.json").is_file()
    }

    /// 读取 PDF 重排页内超链接表（章节索引 -> 链接列表）；无文件返回空。
    pub fn load_pdf_reflow_links(&self, id: &str) -> HashMap<usize, Vec<PdfReflowLink>> {
        let empty = HashMap::new();
        if id.is_empty() || id.contains('/') || id.contains('\\') { return empty; }
        let path = self.cache_dir.join("books").join(id).join("pdf_reflow_links.json");
        let Ok(text) = fs::read_to_string(path) else { return empty; };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return empty; };
        let Some(map) = v.as_object() else { return empty; };
        let mut out: HashMap<usize, Vec<PdfReflowLink>> = HashMap::new();
        for (k, arr) in map {
            let Ok(ch) = k.parse::<usize>() else { continue; };
            let Some(items) = arr.as_array() else { continue; };
            let links: Vec<PdfReflowLink> = items.iter().filter_map(|it| {
                let t = it.get("t").and_then(|x| x.as_str()).unwrap_or("");
                if t.trim().is_empty() { return None; }
                Some(PdfReflowLink {
                    text: t.to_string(),
                    kind: it.get("k").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    page: it.get("p").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                    url: it.get("u").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                })
            }).collect();
            if !links.is_empty() { out.insert(ch, links); }
        }
        out
    }

    /// 读取某章页内超链接（按页分组）与命名锚点页映射。
    pub fn load_reflow_chapter_links(&self, id: &str, chapter: usize) -> (Vec<Vec<DocPageLink>>, HashMap<String, usize>) {
        let empty = (Vec::new(), HashMap::new());
        if id.is_empty() || id.contains('/') || id.contains('\\') { return empty; }
        let Ok(text) = fs::read_to_string(self.reflow_chapter_cache_path(id, chapter)) else { return empty; };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return empty; };
        let pages = v.get("links").and_then(|x| x.as_array()).map(|arr| {
            arr.iter().map(|pg| pg.as_array().map(|items| items.iter().filter_map(parse_doc_link).collect()).unwrap_or_default()).collect()
        }).unwrap_or_default();
        let anchors = v.get("anchors").and_then(|x| x.as_object()).map(|m| {
            m.iter().filter_map(|(k, val)| val.as_u64().map(|p| (k.clone(), p as usize))).collect()
        }).unwrap_or_default();
        (pages, anchors)
    }

    /// 懒排版章节：命中分章缓存直接返回；否则同步请引擎排版该章，合并 images.idx 并落盘缓存。
    /// 返回 (图片标记文本, 每页起始字符偏移)。
    pub fn ensure_reflow_chapter(&self, book_id: &str, source_path: &str, chapter: usize) -> Result<(String, Vec<usize>), String> {
        if let Some(c) = self.load_reflow_chapter_cache(book_id, chapter) {
            if !c.0.trim().is_empty() { return Ok(c); }
        }
        let req = WorkerRequest::ReflowChapterPages {
            path: source_path.to_string(),
            book_id: book_id.to_string(),
            chapter,
            reflow: self.reflow_import_options(),
        };
        let val = crate::worker::pooled_request(&self.root, req, Duration::from_secs(30))
            .map_err(|e| format!("章节排版失败: {}", e))?;
        let lines = val.get("lines").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let starts: Vec<usize> = val.get("starts").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|n| n.as_u64().map(|x| x as usize)).collect())
            .unwrap_or_default();
        let links = val.get("links").cloned().unwrap_or(serde_json::Value::Null);
        let anchors = val.get("anchors").cloned().unwrap_or(serde_json::Value::Null);
        self.save_reflow_chapter_cache(book_id, chapter, &lines, &starts, &links, &anchors);
        Ok((lines, starts))
    }

    /// 读取可重排文档文本层元数据（章节归一化文本 + 每页起始字符偏移）；非重排书无此文件。
    pub fn load_doc_reflow_meta(&self, id: &str) -> Option<DocReflowMeta> {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return None; }
        let path = self.cache_dir.join("books").join(id).join("doc_reflow.json");
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str::<DocReflowMeta>(&text).ok()
    }

    /// 只读 YDR1 灰度 raw 头部获取宽高（不解码整图；供 PDF 整页图按裁剪后的实际尺寸适配屏幕与判断是否重渲染）。
    pub fn image_dimensions(&self, id: &str, hash: &str) -> Option<(usize, usize)> {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { return None; }
        let mut f = fs::File::open(self.image_path(id, hash)).ok()?;
        let mut head = [0u8; 12];
        f.read_exact(&mut head).ok()?;
        if &head[0..4] != b"YDR1" { return None; }
        let w = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
        let h = u32::from_le_bytes(head[8..12].try_into().ok()?) as usize;
        if w == 0 || h == 0 { return None; }
        Some((w, h))
    }

    /// 将导入时已解码的正文图片 raw 写入书籍目录（按 hash 命名）。
    pub fn save_chapter_images(&self, id: &str, images: &[(String, Vec<u8>)]) -> Result<(), String> {
        let dir = self.images_dir(id);
        let _ = fs::remove_dir_all(&dir);
        // 无论是否有正文图片都创建目录：作为“已用新版解析过”的标记，旧书懒升级据此判断
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (hash, raw) in images {
            if hash.is_empty() || hash.contains('/') || hash.contains('\\') { continue; }
            crate::fsutil::write_atomic(&dir.join(format!("{}.bin", hash)), raw).map_err(|e| e.to_string())?;
        }
        // 所有图片写完后再落版本标记，避免中途失败被当成完整缓存
        crate::fsutil::write_atomic(&dir.join(".v4"), b"4").map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_cover(&self, id: &str) -> Option<crate::image::GrayImage> {
        crate::image::read_raw_file(&self.cover_path(id))
    }

    pub fn load_chapter_image(&self, id: &str, hash: &str) -> Option<crate::image::GrayImage> {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { return None; }
        let path = self.image_path(id, hash);
        let img = crate::image::read_raw_file(&path)?;
        // 刷新 mtime 作为访问时间供按本 LRU 淘汰；1 小时内不重复写，减少闪存元数据写
        let stale = fs::metadata(&path).ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .map(|d| d.as_secs() >= 3600)
            .unwrap_or(true);
        if stale {
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&path) {
                let _ = f.set_modified(SystemTime::now());
            }
        }
        Some(img)
    }

    pub fn save_chapters(&self, id: &str, chapters: &[Chapter]) -> Result<(), String> {
        let d = self.cache_dir.join("books").join(id);
        fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let mut body: Vec<u8> = Vec::new();
        let mut toc: Vec<TocEntry> = Vec::with_capacity(chapters.len());
        for c in chapters {
            let off = body.len() as u64;
            body.extend_from_slice(c.text.as_bytes());
            toc.push(TocEntry { title: c.title.clone(), url: c.url.clone(), off, len: c.text.len() as u64, level: c.level });
        }
        let toc_json = serde_json::to_string(&toc).map_err(|e| e.to_string())?;
        // 先写临时文件再改名，避免写入中途断电留下半个文件
        crate::fsutil::write_atomic(&d.join("chapters.txt"), &body).map_err(|e| e.to_string())?;
        crate::fsutil::write_atomic(&d.join("toc.json"), toc_json.as_bytes()).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(d.join("chapters.json"));
        Ok(())
    }

    /// 读取全部章节正文（Web 接口/在线缓存等需要整本内容的场景）。
    pub fn load_chapters(&self, id: &str) -> Result<Vec<Chapter>, String> {
        let d = self.cache_dir.join("books").join(id);
        let toc_path = d.join("toc.json");
        if toc_path.is_file() {
            let toc: Vec<TocEntry> = serde_json::from_str(&fs::read_to_string(&toc_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let data = fs::read(d.join("chapters.txt")).unwrap_or_default();
            let mut out = Vec::with_capacity(toc.len());
            for t in toc {
                let start = (t.off as usize).min(data.len());
                let end = (start + t.len as usize).min(data.len());
                let text = String::from_utf8_lossy(&data[start..end]).into_owned();
                out.push(Chapter { title: t.title, text, url: t.url, level: t.level });
            }
            return Ok(out);
        }
        let s = fs::read_to_string(self.chapters_path(id)).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| e.to_string())
    }

    fn load_toc_only(&self, id: &str) -> Result<Vec<Chapter>, String> {
        let toc_path = self.cache_dir.join("books").join(id).join("toc.json");
        let toc: Vec<TocEntry> = serde_json::from_str(&fs::read_to_string(&toc_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        Ok(toc.into_iter().map(|t| Chapter { title: t.title, text: String::new(), url: t.url, level: t.level }).collect())
    }

    /// 只读目录、不读正文（本地书打开时用）：首次遇到旧版 chapters.json 时迁移为新格式。
    pub fn load_chapters_lazy(&self, id: &str) -> Result<Vec<Chapter>, String> {
        let d = self.cache_dir.join("books").join(id);
        if d.join("toc.json").is_file() {
            return self.load_toc_only(id);
        }
        let legacy = self.load_chapters(id)?;
        self.save_chapters(id, &legacy)?;
        Ok(legacy.into_iter().map(|c| Chapter { title: c.title, text: String::new(), url: c.url, level: c.level }).collect())
    }

    /// 按章读取正文（只读 toc.json + chapters.txt 对应区间）。
    pub fn load_chapter_text(&self, id: &str, idx: usize) -> Option<String> {
        let d = self.cache_dir.join("books").join(id);
        let toc_path = d.join("toc.json");
        if !toc_path.is_file() { return None; }
        let toc: Vec<TocEntry> = serde_json::from_str(&fs::read_to_string(&toc_path).ok()?).ok()?;
        let t = toc.get(idx)?;
        let mut f = fs::File::open(d.join("chapters.txt")).ok()?;
        let mut buf = vec![0u8; t.len as usize];
        f.seek(SeekFrom::Start(t.off)).ok()?;
        f.read_exact(&mut buf).ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    }

    /// 是否已是新版分章存储（toc.json + chapters.txt）。
    /// 旧版整本 chapters.json 是否需要迁移（后台线程执行，避免打开书时卡主线程）。
    pub fn needs_chapter_migration(&self, id: &str) -> bool {
        let d = self.cache_dir.join("books").join(id);
        !d.join("toc.json").is_file() && d.join("chapters.json").is_file()
    }

    pub fn cache_stats_path(&self) -> PathBuf { self.dir.join("cache_stats.json") }

    /// 读取全部缓存进度记录（最多 30 本，按 book_url 索引）。
    pub fn load_cache_records(&self) -> HashMap<String, CacheRecord> {
        fs::read_to_string(self.cache_stats_path()).ok()
            .and_then(|s| serde_json::from_str::<Vec<CacheRecord>>(&s).ok())
            .map(|v| v.into_iter().filter(|r| !r.book_url.is_empty()).map(|r| (r.book_url.clone(), r)).collect())
            .unwrap_or_default()
    }

    fn sanitize_cache_record(mut r: CacheRecord) -> CacheRecord {
        let mut seen = std::collections::HashSet::new();
        r.fail_indexes.retain(|i| seen.insert(*i));
        r.fail_indexes.truncate(60);
        r.last_error = r.last_error.replace('\n', " ").replace('\r', " ").trim().chars().take(120).collect();
        r.book_name = r.book_name.replace('\n', " ").replace('\r', " ").trim().chars().take(80).collect();
        r
    }

    fn write_cache_records(&self, map: &HashMap<String, CacheRecord>) {
        let mut v: Vec<&CacheRecord> = map.values().collect();
        v.sort_by(|a, b| b.update_time.cmp(&a.update_time));
        v.truncate(30);
        let list: Vec<CacheRecord> = v.into_iter().cloned().collect();
        if let Ok(s) = serde_json::to_string(&list) {
            let _ = crate::fsutil::write_atomic_str(&self.cache_stats_path(), &s);
        }
    }

    pub fn save_cache_record(&self, record: &CacheRecord) {
        let mut map = self.load_cache_records();
        let rec = Self::sanitize_cache_record(record.clone());
        if rec.book_url.is_empty() { return; }
        map.insert(rec.book_url.clone(), rec);
        self.write_cache_records(&map);
    }

    pub fn remove_cache_record(&self, book_url: &str) {
        let mut map = self.load_cache_records();
        if map.remove(book_url).is_some() {
            if map.is_empty() { let _ = fs::remove_file(self.cache_stats_path()); }
            else { self.write_cache_records(&map); }
        }
    }

    pub fn prefetch_path(&self, id: &str, chapter: usize) -> PathBuf {
        self.cache_dir.join("books").join(id).join("prefetch").join(format!("{}.json", chapter))
    }

    /// 读取 legado-engine 后台预取的下一章缓存；URL 不匹配（目录换源/刷新）时视为失效。
    pub fn load_prefetch(&self, id: &str, chapter: usize, expect_url: &str) -> Option<String> {
        let s = fs::read_to_string(self.prefetch_path(id, chapter)).ok()?;
        let v: serde_json::Value = serde_json::from_str(&s).ok()?;
        let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
        if !expect_url.is_empty() && url != expect_url { return None; }
        let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("");
        if text.trim().is_empty() { None } else { Some(text.to_string()) }
    }

    pub fn clear_prefetch(&self, id: &str, chapter: usize) {
        let _ = fs::remove_file(self.prefetch_path(id, chapter));
    }

    pub fn prefetch_exists(&self, id: &str, chapter: usize) -> bool {
        self.prefetch_path(id, chapter).is_file()
    }

    pub fn explore_cover_path(&self, hash: &str) -> PathBuf {
        self.cache_dir.join("explore-covers").join(format!("{}.bin", hash))
    }

    pub fn load_explore_cover(&self, hash: &str) -> Option<crate::image::GrayImage> {
        crate::image::read_raw_file(&self.explore_cover_path(hash))
    }

    /// 后台封面线程（legado-engine）抓取/解码失败时写入的标记文件。
    pub fn explore_cover_failed(&self, hash: &str) -> bool {
        self.cache_dir.join("explore-covers").join(format!("{}.bad", hash)).is_file()
    }

    pub fn pages_dir(&self, id: &str) -> PathBuf { self.cache_dir.join("books").join(id).join("pages") }

    /// 读取某章的分页缓存（文件名含排版/正文指纹，指纹变化即自动失效）。
    pub fn load_chapter_pages(&self, id: &str, chapter: usize, key: &str) -> Option<Vec<crate::ui::Page>> {
        let p = self.pages_dir(id).join(format!("{}-{}.json", chapter, key));
        let s = fs::read_to_string(p).ok()?;
        serde_json::from_str(&s).ok()
    }

    /// 保存分页缓存，并清掉同一章的其他布局旧缓存，避免反复调字号时堆积。
    pub fn save_chapter_pages(&self, id: &str, chapter: usize, key: &str, pages: &[crate::ui::Page]) {
        let dir = self.pages_dir(id);
        if fs::create_dir_all(&dir).is_err() { return; }
        let current = format!("{}-{}.json", chapter, key);
        // key 以 c0/c1 开头区分导航栏状态；只清理同一状态下的旧缓存，保留另一套供切回命中
        let chrome_tag = key.get(..2).unwrap_or("");
        let prefix = format!("{}-{}", chapter, chrome_tag);
        if let Ok(rd) = fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().into_owned();
                if name.starts_with(&prefix) && name != current {
                    let _ = fs::remove_file(ent.path());
                }
            }
        }
        if let Ok(s) = serde_json::to_string(pages) {
            let _ = crate::fsutil::write_atomic_str(&dir.join(current), &s);
        }
    }

    /// 启动后低优先级清理：分页/预取/发现页封面缓存按总量与文件数配额淘汰最旧文件。
    pub fn prune_caches(&self) -> usize {
        let mut removed = 0;
        let mut pages = Vec::new();
        let mut prefetch = Vec::new();
        let mut images = Vec::new();
        if let Ok(rd) = fs::read_dir(self.cache_dir.join("books")) {
            for ent in rd.flatten() {
                let base = ent.path();
                let p = base.join("pages");
                if p.is_dir() { collect_cache_files(&p, &mut pages); }
                let pf = base.join("prefetch");
                if pf.is_dir() { collect_cache_files(&pf, &mut prefetch); }
                // 正文图片按全库 512MB 上限做跨书 LRU（只收集 <hash>.bin，不动 .v2 标记）
                if let Ok(ir) = fs::read_dir(base.join("images")) {
                    for e in ir.flatten() {
                        let im = e.path();
                        if im.extension().map(|x| x == "bin").unwrap_or(false) {
                            if let Ok(meta) = e.metadata() {
                                if meta.is_file() {
                                    images.push((meta.modified().unwrap_or(UNIX_EPOCH), meta.len(), im));
                                }
                            }
                        }
                    }
                }
            }
        }
        removed += prune_cache_files(&mut pages, 32 * 1024 * 1024, 2500);
        removed += prune_cache_files(&mut prefetch, 16 * 1024 * 1024, 500);
        removed += prune_cache_files(&mut images, legado_ipc::image::GLOBAL_IMAGE_CACHE_CAP_BYTES, usize::MAX);
        let mut covers = Vec::new();
        collect_cache_files(&self.cache_dir.join("explore-covers"), &mut covers);
        removed += prune_cache_files(&mut covers, 24 * 1024 * 1024, 400);
        let mut raws = Vec::new();
        collect_cache_files(&self.cache_dir.join("explore-covers").join("raw"), &mut raws);
        removed += prune_cache_files(&mut raws, 8 * 1024 * 1024, 120);
        removed
    }

    /// 查找文件已登记的编码设置（本地 TXT 重读时沿用用户在「更多 → 设置编码」里的选择）。
    fn book_charset_for(&self, path: &Path) -> String {
        let ps = path.display().to_string();
        self.load_library().into_iter().find(|b| b.source_path == ps)
            .map(|b| b.charset.trim().to_string()).unwrap_or_default()
    }

    /// 按当前目录规则与指定编码重新解析本地书籍并覆盖章节缓存（不读回正文）。
    pub fn reimport_local_book(&self, book: &Book, charset: &str) -> Result<(), String> {
        let path = Path::new(&book.source_path);
        if !path.is_file() { return Err("源文件不存在".to_string()); }
        let txt_rules: Vec<String> = self.load_txt_toc_rules().into_iter()
            .filter(|r| r.enable && !r.rule.trim().is_empty())
            .map(|r| r.rule)
            .collect();
        let req = WorkerRequest::ImportBook {
            path: book.source_path.clone(), txt_rules, charset: charset.to_string(),
            target_id: book.id.clone(), reflow: self.reflow_import_options(),
        };
        crate::worker::pooled_request(&self.root, req, Duration::from_secs(240)).map_err(|e| format!("解析失败: {}", e))?;
        Ok(())
    }

    /// 按指定编码重新解析本地 TXT 并覆盖该书的章节缓存（用于「更多 → 设置编码」）。
    pub fn reimport_with_charset(&self, book: &Book, charset: &str) -> Result<Vec<Chapter>, String> {
        self.reimport_local_book(book, charset)?;
        let chapters = self.load_chapters(&book.id)?;
        Ok(chapters)
    }

    /// 旧版 toc.json 缺少 level 字段（本地书目录层级未落盘），需要重解析一次补齐。
    /// 每次书只尝试一次：无论补齐是否成功都写 `.toc_levels` 标记，避免每次打开都提示整理。
    pub fn toc_needs_levels(&self, id: &str) -> bool {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return false; }
        let d = self.cache_dir.join("books").join(id);
        if d.join(".toc_levels").is_file() { return false; }
        let p = d.join("toc.json");
        fs::read_to_string(&p).map(|s| !s.contains("\"level\"")).unwrap_or(false)
    }

    pub fn mark_toc_levels_checked(&self, id: &str) {
        if id.is_empty() || id.contains('/') || id.contains('\\') { return; }
        let d = self.cache_dir.join("books").join(id);
        let _ = fs::create_dir_all(&d);
        let _ = fs::write(d.join(".toc_levels"), b"1");
    }

    /// 解析文件并生成书籍数据（章节/图片/封面），不修改 library.json；可在后台线程调用。
    /// 本地书籍解析/缓存写入全部交给 legado-engine；这里只发起同步请求并转换元数据。
    pub fn prepare_import(&self, path: &Path) -> Result<Book, String> {
        let txt_rules: Vec<String> = self.load_txt_toc_rules().into_iter()
            .filter(|r| r.enable && !r.rule.trim().is_empty())
            .map(|r| r.rule)
            .collect();
        let charset = self.book_charset_for(path);
        let req = WorkerRequest::ImportBook { path: path.display().to_string(), txt_rules, charset, target_id: String::new(), reflow: self.reflow_import_options() };
        let val = crate::worker::pooled_request(&self.root, req, Duration::from_secs(240)).map_err(|e| format!("解析失败: {}", e))?;
        let imported: ImportedBook = serde_json::from_value(val).map_err(|e| format!("导入结果格式错误: {}", e))?;
        let mut book: Book = imported.into();
        book.category = category_for_path(path);
        book.category_manual = false;
        Ok(book)
    }

    /// 复用已有 worker 连接（批量导入时避免每本书重启一次进程）。
    pub fn prepare_import_with(&self, client: &mut crate::worker::WorkerClient, path: &Path) -> Result<Book, String> {
        let txt_rules: Vec<String> = self.load_txt_toc_rules().into_iter()
            .filter(|r| r.enable && !r.rule.trim().is_empty())
            .map(|r| r.rule)
            .collect();
        let charset = self.book_charset_for(path);
        let req = WorkerRequest::ImportBook { path: path.display().to_string(), txt_rules, charset, target_id: String::new(), reflow: self.reflow_import_options() };
        let val = client.request_sync(req, Duration::from_secs(240)).map_err(|e| format!("解析失败: {}", e))?;
        let imported: ImportedBook = serde_json::from_value(val).map_err(|e| format!("导入结果格式错误: {}", e))?;
        let mut book: Book = imported.into();
        book.category = category_for_path(path);
        book.category_manual = false;
        Ok(book)
    }

    /// 将解析好的书登记进 library.json（保留已有阅读进度/书签，刷新标题、章节数与封面）。
    /// 重复导入先按 id 匹配，再按 source_path 匹配（文件名/标题变化导致 id 改变时不重复登记）；
    /// 自动分类书籍跟随当前目录分类（根目录清空），手动分类保持不变。
    pub fn upsert_imported(&self, book: Book) -> Book {
        let mut library = self.load_library();
        let now = now_ts();
        let idx = library.iter().position(|b| b.id == book.id).or_else(|| {
            if book.source_path.is_empty() { return None; }
            library.iter().position(|b| !b.source_path.is_empty() && b.source_path == book.source_path)
        });
        let saved = if let Some(i) = idx {
            let existing = &mut library[i];
            existing.title = book.title.clone();
            existing.author = book.author.clone();
            existing.chapter_count = book.chapter_count;
            existing.source_path = book.source_path.clone();
            existing.last_read = now;
            if !book.cover_url.is_empty() { existing.cover_url = book.cover_url.clone(); }
            if !existing.category_manual {
                existing.category = book.category.clone();
            }
            existing.clone()
        } else {
            let mut b = book;
            b.last_read = now;
            library.push(b.clone());
            b
        };
        self.save_library(&library);
        saved
    }

    pub fn import_path(&self, path: &Path) -> Result<Book, String> {
        let book = self.prepare_import(path)?;
        Ok(self.upsert_imported(book))
    }

    pub fn import_path_with(&self, client: &mut crate::worker::WorkerClient, path: &Path) -> Result<Book, String> {
        let book = self.prepare_import_with(client, path)?;
        Ok(self.upsert_imported(book))
    }

    pub fn is_system_text(path: &str) -> bool {
        let p = path.replace('\\', "/");
        if !p.contains("/documents/") { return false; }
        let name = p.rsplit('/').next().unwrap_or("");
        name == "My Clippings.txt" || name.starts_with("JAILBROKEN")
    }

    /// 清理之前误导入的 Kindle 系统文本（如 My Clippings / JAILBROKEN）
    pub fn purge_system_books(&self) -> usize {
        let mut library = self.load_library();
        let before = library.len();
        let mut removed_ids = Vec::new();
        library.retain(|b| {
            if Self::is_system_text(&b.source_path) {
                removed_ids.push(b.id.clone());
                false
            } else { true }
        });
        if library.len() != before {
            for id in removed_ids {
                let _ = fs::remove_dir_all(self.cache_dir.join("books").join(id));
            }
            self.save_library(&library);
        }
        before - library.len()
    }

    pub fn delete_book(&self, id: &str) {
        let mut library = self.load_library();
        library.retain(|b| b.id != id);
        self.save_library(&library);
        let _ = fs::remove_dir_all(self.cache_dir.join("books").join(id));
    }

    /// 更新阅读进度并落盘，返回更新后的书目，调用方可直接替换内存副本而无需整本重读。
    pub fn update_progress(&self, id: &str, progress: ReadingProgress) -> Option<Book> {
        let mut library = self.load_library();
        let mut updated = None;
        if let Some(b) = library.iter_mut().find(|b| b.id == id) {
            b.progress = progress;
            b.last_read = now_ts();
            updated = Some(b.clone());
        }
        self.save_library(&library);
        updated
    }

    pub fn candidate_dirs(&self) -> Vec<PathBuf> {
        vec![PathBuf::from(BOOKS_DIR), PathBuf::from(KINDLE_DOCS_DIR)]
    }

    fn collect_files(&self, dirs: &[PathBuf]) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in dirs {
            let skip_dictionaries = dir == Path::new(KINDLE_DOCS_DIR);
            collect_book_files(dir, &mut out, 0, skip_dictionaries);
        }
        out.sort();
        out.dedup();
        out
    }

    /// 书库页专用：读取 /mnt/us/books 与 Kindle 默认文档目录 /mnt/us/documents 下的电子书文件
    pub fn scan_books_dir(&self) -> Vec<PathBuf> {
        self.collect_files(&self.candidate_dirs())
    }

    pub fn scan_files(&self) -> Vec<PathBuf> {
        self.collect_files(&self.candidate_dirs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_book(id: &str, path: &str, title: &str) -> Book {
        ImportedBook {
            id: id.to_string(),
            title: title.to_string(),
            author: "作者".to_string(),
            format: "txt".to_string(),
            source_path: path.to_string(),
            chapter_count: 1,
            cover_url: String::new(),
            added_at: 1,
            last_read: 1,
        }.into()
    }

    #[test]
    fn category_for_path_uses_first_level_subdir() {
        assert_eq!(super::category_for_path(Path::new("/mnt/us/books/科幻/三体.txt")), "科幻");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/books/科幻/硬科幻/三体.txt")), "科幻");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/books/根目录.txt")), "");
        // 系统自带书库(/mnt/us/documents)的文件夹分类不参与导入
        assert_eq!(super::category_for_path(Path::new("/mnt/us/documents/历史/明朝那些事儿.txt")), "");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/documents/历史/明史/明朝.txt")), "");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/documents/根目录.txt")), "");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/books/未分类/a.txt")), "");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/books/ 科普 /a.txt")), "科普");
        assert_eq!(super::category_for_path(Path::new("/mnt/us/legado-kindle/data/book.txt")), "");
    }

    #[test]
    fn upsert_imported_syncs_auto_category_and_preserves_manual() {
        let dir = std::env::temp_dir().join(format!("legado-cat-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone());
        let mut b = make_book("id-auto", "/mnt/us/books/科幻/三体.txt", "三体");
        b.category = super::category_for_path(Path::new(&b.source_path));
        b.category_manual = false;
        assert_eq!(b.category, "科幻");
        let saved = store.upsert_imported(b);
        assert_eq!(saved.category, "科幻");
        assert!(!saved.category_manual);
        store.update_progress(&saved.id, ReadingProgress { chapter: 3, char_offset: 4, percent: 50 });

        // 重复导入同 id：分类跟随目录变化，保留进度且不新增记录
        let mut moved = make_book("id-auto", "/mnt/us/books/科幻/三体.txt", "三体");
        moved.category = "历史".to_string();
        moved.category_manual = false;
        let merged = store.upsert_imported(moved);
        assert_eq!(merged.category, "历史");
        assert_eq!(merged.progress.chapter, 3);
        assert_eq!(merged.progress.char_offset, 4);
        assert_eq!(store.load_library().len(), 1);

        // 根目录重复导入：自动分类清空
        let mut root = make_book("id-auto", "/mnt/us/books/三体.txt", "三体");
        root.category = super::category_for_path(Path::new(&root.source_path));
        root.category_manual = false;
        let merged = store.upsert_imported(root);
        assert!(merged.category.is_empty(), "根目录书籍应归为未分类");
        assert_eq!(store.load_library().len(), 1);

        // 手动分类：重复导入不覆盖
        let mut lib = store.load_library();
        lib[0].category = "手选".to_string();
        lib[0].category_manual = true;
        store.save_library(&lib);
        let mut auto = make_book("id-auto", "/mnt/us/books/科幻/三体.txt", "三体");
        auto.category = "科幻".to_string();
        auto.category_manual = false;
        let merged = store.upsert_imported(auto);
        assert_eq!(merged.category, "手选");
        assert!(merged.category_manual);

        // id 变化时按 source_path 兜底匹配：保留原 id、进度与手动分类
        let mut renamed = make_book("id-new", "/mnt/us/books/科幻/三体.txt", "三体 新版");
        renamed.category = "科幻".to_string();
        renamed.category_manual = false;
        let merged = store.upsert_imported(renamed);
        assert_eq!(merged.id, "id-auto");
        assert_eq!(merged.progress.chapter, 3);
        assert_eq!(merged.title, "三体 新版");
        assert_eq!(merged.category, "手选");
        assert_eq!(store.load_library().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_library_without_category_manual_defaults_to_manual() {
        let dir = std::env::temp_dir().join(format!("legado-oldlib-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone());
        fs::create_dir_all(&dir).unwrap();
        let old = r#"[{"id":"old","title":"旧书","format":"txt","category":"科幻"}]"#;
        fs::write(store.library_path(), old).unwrap();
        let lib = store.load_library();
        assert_eq!(lib.len(), 1);
        assert_eq!(lib[0].category, "科幻");
        assert!(lib[0].category_manual, "旧数据默认视为手动分类");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_book_files_recursive_skips_system_entries() {
        let dir = std::env::temp_dir().join(format!("legado-scan-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("科幻/硬科幻")).unwrap();
        fs::create_dir_all(dir.join("Book.sdr")).unwrap();
        fs::create_dir_all(dir.join(".hidden")).unwrap();
        fs::create_dir_all(dir.join("dictionaries")).unwrap();
        fs::write(dir.join("root.txt"), "x").unwrap();
        fs::write(dir.join("科幻/one.epub"), "x").unwrap();
        fs::write(dir.join("科幻/硬科幻/two.pdf"), "x").unwrap();
        fs::write(dir.join("科幻/cover.jpg"), "x").unwrap();
        fs::write(dir.join("My Clippings.txt"), "x").unwrap();
        fs::write(dir.join("Book.sdr/side.txt"), "x").unwrap();
        fs::write(dir.join(".hidden/secret.txt"), "x").unwrap();
        fs::write(dir.join("dictionaries/dict.mobi"), "x").unwrap();
        let mut out = Vec::new();
        super::collect_book_files(&dir, &mut out, 0, true);
        out.sort();
        let names: Vec<String> = out.iter().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, vec!["root.txt".to_string(), "科幻/one.epub".to_string(), "科幻/硬科幻/two.pdf".to_string()]);
        assert!(super::is_library_book_path("/mnt/us/books/a.txt"));
        assert!(super::is_library_book_path("/mnt/us/documents/b.mobi"));
        assert!(!super::is_library_book_path("/mnt/us/legado-kindle/data/book.txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn upsert_imported_preserves_progress_and_is_separate_from_prepare() {
        let dir = std::env::temp_dir().join(format!("legado-store-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone());
        let imported = ImportedBook {
            id: "0123456789abcdef".to_string(),
            title: "测试书".to_string(),
            author: "作者".to_string(),
            format: "txt".to_string(),
            source_path: dir.join("测试书.txt").display().to_string(),
            chapter_count: 2,
            cover_url: String::new(),
            added_at: 1,
            last_read: 1,
        };
        let book: Book = imported.into();
        assert!(store.load_library().iter().all(|b| b.id != book.id), "导入解析阶段不应写入书库");
        let saved = store.upsert_imported(book);
        assert!(store.load_library().iter().any(|b| b.id == saved.id));
        store.update_progress(&saved.id, ReadingProgress { chapter: 1, char_offset: 2, percent: 25 });
        let again: Book = ImportedBook {
            id: saved.id.clone(),
            title: "测试书".to_string(),
            author: "作者".to_string(),
            format: "txt".to_string(),
            source_path: dir.join("测试书.txt").display().to_string(),
            chapter_count: 3,
            cover_url: String::new(),
            added_at: 2,
            last_read: 2,
        }.into();
        let merged = store.upsert_imported(again);
        assert_eq!(merged.progress.chapter, 1);
        assert_eq!(merged.progress.char_offset, 2);
        assert_eq!(merged.chapter_count, 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_records_trim_and_sanitize() {
        let dir = std::env::temp_dir().join(format!("legado-cache-rec-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone());
        for i in 0..35 {
            let mut idx: Vec<usize> = (0..70).map(|j| i * 100 + j).collect();
            idx.push(i * 100);
            let rec = CacheRecord {
                book_url: format!("https://example.com/book/{}", i),
                book_name: format!("书{}", i),
                planned: 100, success: 80, fail: 2, fail_indexes: idx,
                retrying: 1, last_error: format!("错误\n{}", i), update_time: i as i64 + 1,
            };
            store.save_cache_record(&rec);
        }
        let map = store.load_cache_records();
        assert_eq!(map.len(), 30, "最多保留 30 本");
        assert!(map.contains_key("https://example.com/book/34"));
        assert!(!map.contains_key("https://example.com/book/0"), "按更新时间淘汰最旧记录");
        let r = map.get("https://example.com/book/34").unwrap();
        assert_eq!(r.fail_indexes.len(), 60, "失败章节最多保留 60 个且去重");
        assert!(!r.last_error.contains('\n'), "错误原因需去掉换行");
        store.remove_cache_record("https://example.com/book/34");
        assert!(!store.load_cache_records().contains_key("https://example.com/book/34"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_cache_files_evicts_oldest() {
        let dir = std::env::temp_dir().join(format!("legado-prune-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut files = Vec::new();
        for i in 0..4u64 {
            let p = dir.join(format!("{}.bin", i));
            fs::write(&p, vec![0u8; 10]).unwrap();
            files.push((UNIX_EPOCH + Duration::from_secs(i + 1), 10, p));
        }
        let removed = prune_cache_files(&mut files, 20, 100);
        assert_eq!(removed, 2, "超过字节配额时淘汰最旧文件");
        assert!(!dir.join("0.bin").exists());
        assert!(!dir.join("1.bin").exists());
        assert!(dir.join("2.bin").exists());
        assert!(dir.join("3.bin").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
