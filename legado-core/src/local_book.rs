//! 本地电子书导入/解析：由 legado-engine 承担 TXT/EPUB/HTML/MOBI 解析、
//! 章节/图片/封面缓存落盘，主程序只接收 ImportedBook 元数据。
use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use legado_ipc::local_book::{analyze_name_author, clean_book_title, Chapter, ImportedBook, PdfOutlineItem};
pub use legado_ipc::local_book::DocReflowOptions;
pub use legado_ipc::local_book::PdfRenderOptions;
use legado_parse::image::{decode_bytes, GrayImage};
fn mobi_import_legacy(
    path: &Path,
    ep_cover: &mut Option<Vec<u8>>,
    ep_image_index: &mut Vec<(String, String)>,
    fmt: &'static str,
) -> anyhow::Result<(String, String, Vec<Chapter>, &'static str)> {
    // 同 EPUB：只读图片头建索引，打开章节时再按记录号按需解码
    let parsed = legado_parse::mobi::parse_mobi_lazy(path).map_err(|e| anyhow::anyhow!(e))?;
    let (mut t, mut a) = analyze_name_author(path);
    if !parsed.title.trim().is_empty() { t = parsed.title; }
    if !parsed.author.trim().is_empty() { a = parsed.author; }
    *ep_cover = parsed.cover;
    *ep_image_index = parsed.image_index;
    Ok((t, a, parsed.chapters, fmt))
}

fn epub_import_legacy(
    path: &Path,
    ep_cover: &mut Option<Vec<u8>>,
    ep_image_index: &mut Vec<(String, String)>,
) -> anyhow::Result<(String, String, Vec<Chapter>, &'static str)> {
    // 懒加载：只解析目录/正文并读图片头建索引（hash -> zip 路径），不整张解码正文图片。
    // 真正解码推迟到打开章节时由 extract_book_images 按需完成：导入快、缓存只增长看过的图，
    // 也避免多插图合集在 worker 里撑爆内存。
    let parsed = legado_parse::epub::parse_epub_lazy(path).map_err(|e| anyhow::anyhow!(e))?;
    let mut a = parsed.author;
    if a.trim().is_empty() { a = analyze_name_author(path).1; }
    *ep_cover = parsed.cover;
    *ep_image_index = parsed.image_index;
    Ok((parsed.title, a, parsed.chapters, "epub"))
}


/// 固定版式 EPUB 新引擎导入结果（懒渲染页）。旧路径可按 feature / 环境变量回退。
#[cfg(feature = "doc-engine")]
struct DocFixedEpubImport {
    title: String,
    author: String,
    chapters: Vec<Chapter>,
    image_index: Vec<(String, String)>,
    cover: Option<GrayImage>,
    /// 可重排文档的文本层元数据：(每章归一化文本, 每章每页起始字符偏移, 懒章节, 图文混排模式)
    reflow_meta: Option<(Vec<String>, Vec<Vec<usize>>, bool, bool)>,
}

#[cfg(feature = "doc-engine")]
fn doc_engine_fixed_epub_enabled() -> bool {
    match std::env::var("LEGADO_DOC_FIXED_EPUB").ok().as_deref() {
        Some("0") | Some("false") | Some("off") | Some("legacy") | Some("OLD") => false,
        _ => true,
    }
}

#[cfg(feature = "doc-engine")]
fn doc_font_dir(data_dir: &Path) -> Option<PathBuf> {
    let root = data_dir.parent().unwrap_or(data_dir);
    let assets = root.join("assets");
    if assets.is_dir() { Some(assets) }
    else if data_dir.is_dir() { Some(data_dir.to_path_buf()) }
    else { None }
}

#[cfg(feature = "doc-engine")]
thread_local! {
    // engine 为单线程请求循环：缓存最近打开的 legado-doc 文档（路径+mtime+长度校验），
    // 翻页懒提取重排页时复用已解析 EPUB 与章节布局缓存，避免每页重新读整包解析。
    static DOC_OPEN_CACHE: std::cell::RefCell<Option<(String, u64, u64, std::rc::Rc<legado_doc::Document>)>> =
        std::cell::RefCell::new(None);
}

#[cfg(feature = "doc-engine")]
fn doc_open_epub(path: &Path, data_dir: &Path) -> Option<std::rc::Rc<legado_doc::Document>> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64).unwrap_or(0);
    let len = meta.len();
    let key = path.display().to_string();
    let hit = DOC_OPEN_CACHE.with(|c| c.borrow().as_ref().and_then(|(k, m, l, d)| {
        if *k == key && *m == mtime && *l == len { Some(d.clone()) } else { None }
    }));
    if let Some(d) = hit { return Some(d); }
    let bytes = fs::read(path).ok()?;
    let opts = legado_doc::OpenOptions { password: None, font_dir: doc_font_dir(data_dir), font_file: None };
    let doc = std::rc::Rc::new(legado_doc::Document::open_bytes(bytes, &opts).ok()?);
    DOC_OPEN_CACHE.with(|c| { *c.borrow_mut() = Some((key, mtime, len, doc.clone())); });
    Some(doc)
}

/// 把 AZW3/MOBI 转成缓存 EPUB（保留章节 HTML、CSS 与内嵌 FONT 字体），返回缓存路径。
#[cfg(feature = "doc-engine")]
fn mobi_doc_epub_path(path: &Path, data_dir: &Path) -> Option<PathBuf> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let path_key = format!("{:016x}", fnv1a(&path.display().to_string()));
    let dir = data_dir.join("doc_mobi_cache");
    let file = dir.join(format!("{}-{:x}-{}.epub", path_key, mtime, meta.len()));
    if file.is_file() { return Some(file); }
    let bytes = legado_parse::mobi::convert_mobi_to_epub(path).ok()?;
    fs::create_dir_all(&dir).ok()?;
    let prefix = format!("{}-", path_key);
    let cur_name = file.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name();
            let s = name.to_string_lossy();
            if s.starts_with(&prefix) && s.ends_with(".epub") && s != cur_name {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    write_atomic(&file, &bytes).ok()?;
    Some(file)
}

/// 按扩展名打开本地书文档：EPUB/PDF 直接打开，MOBI/AZW3 先转换为缓存 EPUB。
#[cfg(feature = "doc-engine")]
fn doc_open_book(path: &Path, data_dir: &Path) -> Option<std::rc::Rc<legado_doc::Document>> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "mobi" | "azw" | "prc" | "azw3") {
        let epub = mobi_doc_epub_path(path, data_dir)?;
        return doc_open_epub(&epub, data_dir);
    }
    doc_open_epub(path, data_dir)
}

#[cfg(feature = "doc-engine")]
fn epub_page_hash(path: &Path, idx: usize, w: usize, h: usize) -> String {
    format!("{:016x}", fnv1a(&format!("epubpage|{}|{}|{}x{}", path.display(), idx, w, h)))
}

#[cfg(feature = "doc-engine")]
fn collect_outline_titles(outline: &[legado_doc::Outline], level: u8, out: &mut std::collections::HashMap<usize, (String, u8)>) {
    for item in outline {
        if let Some(page) = item.page {
            let title = item.title.trim();
            if !title.is_empty() {
                let lvl = level.min(4);
                let slot = out.entry(page).or_insert_with(|| (title.to_string(), lvl));
                if lvl < slot.1 {
                    slot.1 = lvl;
                    slot.0 = title.to_string();
                }
            }
        }
        collect_outline_titles(&item.children, level.saturating_add(1).min(4), out);
    }
}

/// 用 legado-doc 打开 EPUB；若为固定版式则只建页目录/索引并渲染首页封面，正文页懒渲染。
/// 可重排 EPUB 或关闭开关/解析失败时返回 None，由旧 parse_epub_lazy 路径处理。
#[cfg(feature = "doc-engine")]
fn try_import_fixed_epub_doc(data_dir: &Path, path: &Path) -> Option<DocFixedEpubImport> {
    if !doc_engine_fixed_epub_enabled() { return None; }
    let doc = doc_open_epub(path, data_dir)?;
    if doc.kind() != legado_doc::DocKind::Epub || !doc.is_fixed_layout() { return None; }
    let n = doc.page_count();
    if n == 0 || n > 20000 { return None; }
    // 目录标题/层级来自 NAV/NCX（与旧路径章节标题兼容）
    let mut titles: std::collections::HashMap<usize, (String, u8)> = std::collections::HashMap::new();
    collect_outline_titles(&doc.outline(), 0, &mut titles);
    let mut chapters = Vec::with_capacity(n);
    let mut image_index = Vec::with_capacity(n);
    for i in 0..n {
        let info = doc.page_info(i).ok()?;
        let (fw, fh) = (info.width_pt, info.height_pt);
        if !(fw.is_finite() && fh.is_finite()) || fw <= 0.0 || fh <= 0.0 { continue; }
        let (w, h) = legado_ipc::image::fit_dims(fw.round().max(1.0) as usize, fh.round().max(1.0) as usize, 1080, 1600);
        let hash = epub_page_hash(path, i, w, h);
        let (title, level) = titles.get(&i).cloned().unwrap_or_else(|| (format!("第 {} 页", i + 1), 0));
        chapters.push(Chapter {
            title,
            text: legado_ipc::image::image_marker(&hash, w, h),
            url: String::new(),
            level,
        });
        image_index.push((hash, format!("epubpage:{}:{}:{}", i, w, h)));
    }
    if chapters.is_empty() { return None; }
    // 首页 600x900 缩略封面（失败不影响导入）
    let cover = {
        let req = legado_doc::RenderRequest {
            page: 0, width: 600, height: 900, fit: legado_doc::Fit::Contain,
            include_text: false, include_links: false, crop: None,
        };
        doc.render_page(&req).ok().map(|pi| GrayImage::new(pi.image.width as usize, pi.image.height as usize, pi.image.data))
    };
    let fallback = analyze_name_author(path);
    let title = if doc.title().trim().is_empty() { fallback.0.clone() } else { doc.title().to_string() };
    let mut author = doc.authors().join("; ");
    if author.trim().is_empty() { author = fallback.1; }
    Some(DocFixedEpubImport { title, author, chapters, image_index, cover, reflow_meta: None })
}


/// 可重排 EPUB 新布局开关：环境变量 LEGADO_DOC_REFLOW_EPUB=1/0 全局强制；
/// 未设置时检查按书标记 data_dir/doc_reflow/<path-hash>.on|.off 与全局 data_dir/doc_reflow.enable。
/// 扫描 EPUB 内 CSS/XHTML 是否含 CSS3 复杂排版特征（flex/grid/渐变/阴影/动画/伪元素等）；
/// 命中才自动走 legado-doc 整页渲染，普通纯文本小说仍走旧文本排版以保留字号/行距等阅读设置。
#[cfg(feature = "doc-engine")]
fn epub_needs_doc_reflow(path: &Path) -> bool {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext != "epub" { return false; }
    let Ok(file) = fs::File::open(path) else { return false; };
    let Ok(mut zip) = zip::ZipArchive::new(file) else { return false; };
    use std::io::Read;
    const KEYS: [&str; 16] = [
        "display:flex", "display: flex", "display:grid", "display: grid",
        "gradient(", "box-shadow", "text-shadow", "@keyframes", "animation:", "animation-name",
        "transform:", "counter-increment", "counter-reset", "var(--", "clip-path", "::before",
    ];
    let mut scanned = 0usize;
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else { continue; };
        let name = f.name().to_ascii_lowercase();
        if !(name.ends_with(".css") || name.ends_with(".xhtml") || name.ends_with(".html") || name.ends_with(".htm")) { continue; }
        if f.size() > 512 * 1024 { continue; }
        let mut buf = String::new();
        let _ = f.take(256 * 1024).read_to_string(&mut buf);
        scanned += buf.len();
        let low = buf.to_ascii_lowercase();
        if KEYS.iter().any(|k| low.contains(k)) { return true; }
        if scanned > 1024 * 1024 { break; }
    }
    false
}

#[cfg(feature = "doc-engine")]
fn doc_engine_reflow_enabled(path: &Path, data_dir: &Path) -> bool {
    if let Ok(v) = std::env::var("LEGADO_DOC_REFLOW_EPUB") {
        match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "yes" | "new" => return true,
            "0" | "false" | "off" | "no" | "legacy" => return false,
            _ => {}
        }
    }
    let key = format!("{:016x}", fnv1a(&path.display().to_string()));
    let dir = data_dir.join("doc_reflow");
    if dir.join(format!("{}.off", key)).is_file() { return false; }
    if dir.join(format!("{}.on", key)).is_file() { return true; }
    if data_dir.join("doc_reflow.enable").is_file() { return true; }
    if data_dir.join("doc_reflow.disable").is_file() { return false; }
    epub_needs_doc_reflow(path)
}

/// 查询可重排 EPUB 新布局开关（环境变量 > 按书标记 > 全局标记）。
#[cfg(feature = "doc-engine")]
pub fn doc_reflow_enabled_for(path: &Path, data_dir: &Path) -> bool {
    doc_engine_reflow_enabled(path, data_dir)
}

/// 设置按书可重排开关：Some(true) 开、Some(false) 关、None 清除按书标记（回落到全局/默认）。
#[cfg(feature = "doc-engine")]
pub fn set_doc_reflow_enabled(data_dir: &Path, path: &Path, enabled: Option<bool>) -> anyhow::Result<()> {
    let key = format!("{:016x}", fnv1a(&path.display().to_string()));
    let dir = data_dir.join("doc_reflow");
    fs::create_dir_all(&dir).map_err(|_| anyhow::anyhow!("create reflow switch dir failed"))?;
    let on = dir.join(format!("{}.on", key));
    let off = dir.join(format!("{}.off", key));
    match enabled {
        Some(true) => {
            let _ = fs::remove_file(&off);
            write_atomic(&on, b"1").map_err(|_| anyhow::anyhow!("write reflow switch failed"))?;
        }
        Some(false) => {
            let _ = fs::remove_file(&on);
            write_atomic(&off, b"0").map_err(|_| anyhow::anyhow!("write reflow switch failed"))?;
        }
        None => {
            let _ = fs::remove_file(&on);
            let _ = fs::remove_file(&off);
        }
    }
    Ok(())
}

/// 设置全局可重排开关：Some(true) 开、Some(false) 关（写 doc_reflow.off 覆盖全局默认）、None 清除。
#[cfg(feature = "doc-engine")]
pub fn set_doc_reflow_global(data_dir: &Path, enabled: Option<bool>) -> anyhow::Result<()> {
    fs::create_dir_all(data_dir).map_err(|_| anyhow::anyhow!("create data dir failed"))?;
    let enable = data_dir.join("doc_reflow.enable");
    let disable = data_dir.join("doc_reflow.disable");
    match enabled {
        Some(true) => {
            let _ = fs::remove_file(&disable);
            write_atomic(&enable, b"1").map_err(|_| anyhow::anyhow!("write reflow switch failed"))?;
        }
        Some(false) => {
            let _ = fs::remove_file(&enable);
            write_atomic(&disable, b"0").map_err(|_| anyhow::anyhow!("write reflow switch failed"))?;
        }
        None => {
            let _ = fs::remove_file(&enable);
            let _ = fs::remove_file(&disable);
        }
    }
    Ok(())
}

#[cfg(feature = "doc-engine")]
fn doc_reflow_options() -> legado_doc::ReflowOptions {
    let mut opts = legado_doc::ReflowOptions::default();
    if let Ok(f) = std::env::var("LEGADO_PDF_FONT") {
        if Path::new(&f).is_file() { opts.font_file = Some(f); }
    }
    opts
}

/// 用 legado-doc 解析可重排 EPUB：每章按当前阅读视口/字号排成若干整页图（reflowpage 规格懒渲染），
/// 章节文本由图片标记组成，阅读器按每页一图整屏显示，保留 legado-doc 的 CSS3 排版效果。
#[cfg(feature = "doc-engine")]
fn try_import_reflow_doc(data_dir: &Path, path: &Path, reflow: Option<&DocReflowOptions>, skip_cover: bool) -> Option<DocFixedEpubImport> {
    if !doc_engine_reflow_enabled(path, data_dir) { return None; }
    let t_imp = std::time::Instant::now();
    let doc = doc_open_book(path, data_dir)?;
    let t_open = t_imp.elapsed().as_millis();
    if doc.kind() != legado_doc::DocKind::Epub || !doc.is_reflowable() { return None; }
    let n = doc.reflow_chapter_count();
    if n == 0 || n > 20000 { return None; }
    let layout = reflow.cloned().unwrap_or_default();
    let opts = build_reflow_opts(reflow);
    let mut titles: std::collections::HashMap<usize, (String, u8)> = std::collections::HashMap::new();
    collect_outline_titles(&doc.outline(), 0, &mut titles);
    let mut chapters = Vec::with_capacity(n);
    let image_index: Vec<(String, String)> = Vec::new();
    let mut doc_texts: Vec<String> = Vec::with_capacity(n);
    let mut doc_starts: Vec<Vec<usize>> = Vec::with_capacity(n);
    let mut ms_text = 0u128;
    for i in 0..n {
        let spine_idx = doc.reflow_chapter_spine_index(i);
        let (title, level) = spine_idx
            .and_then(|si| titles.get(&si).cloned())
            .unwrap_or_else(|| (format!("第 {} 章", i + 1), 0));
        // 章节页标记按需排版（首次打开该章时由 reflow_chapter_pages 生成），打开书不再全本排版
        chapters.push(Chapter { title, text: format!("reflowdefer:{}", i), url: format!("docreflow:{}", i), level });
        // 读者侧搜索/笔记/选区使用章节归一化文本偏移：只做轻量文本提取，不排版
        let t2 = std::time::Instant::now();
        doc_texts.push(doc.reflow_chapter_text(i).unwrap_or_default());
        doc_starts.push(Vec::new());
        ms_text += t2.elapsed().as_millis();
    }
    if chapters.is_empty() { return None; }
    // 首页 600x900 缩略封面；升级已有封面的旧书跳过重排封面（省一次整章布局与栅格化）
    let cover = if skip_cover { None } else {
        let mut copts = opts.clone();
        copts.width = 600; copts.height = 900; copts.font_size = 24.0; copts.line_height = 1.5;
        copts.margin_top = 24.0; copts.margin_bottom = 24.0; copts.margin_left = 24.0; copts.margin_right = 24.0;
        let t_cover = std::time::Instant::now();
        let c = doc.reflow_render_page(0, 0, &copts).ok().map(|pi| GrayImage::new(pi.image.width as usize, pi.image.height as usize, pi.image.data));
        eprintln!("reflow_import_cover ms={}", t_cover.elapsed().as_millis());
        c
    };
    let fallback = analyze_name_author(path);
    let title = if doc.title().trim().is_empty() { fallback.0.clone() } else { doc.title().to_string() };
    let mut author = doc.authors().join("; ");
    if author.trim().is_empty() { author = fallback.1; }
    eprintln!("reflow_import chapters={} open_ms={} total_ms={} text_ms={} skip_cover={}", chapters.len(), t_open, t_imp.elapsed().as_millis(), ms_text, skip_cover);
    Some(DocFixedEpubImport { title, author, chapters, image_index, cover, reflow_meta: Some((doc_texts, doc_starts, true, layout.vector)) })
}

/// 按当前阅读设置构建 legado-doc 排版参数；未提供时用引擎默认。
#[cfg(feature = "doc-engine")]
fn build_reflow_opts(reflow: Option<&DocReflowOptions>) -> legado_doc::ReflowOptions {
    let layout = reflow.cloned().unwrap_or_default();
    let mut opts = doc_reflow_options();
    opts.width = layout.width;
    opts.height = layout.height;
    opts.margin_top = layout.margin_top;
    opts.margin_bottom = layout.margin_bottom;
    opts.margin_left = layout.margin_left;
    opts.margin_right = layout.margin_right;
    opts.font_size = layout.font_size;
    opts.line_height = layout.line_height;
    opts.letter_spacing = layout.letter_spacing;
    opts.paragraph_spacing = layout.paragraph_spacing;
    opts.indent_chars = layout.indent_chars;
    opts.justify = layout.justify;
    if let Some(f) = layout.font_file.as_deref() {
        if let Some(p) = resolve_font_file(f) { opts.font_file = Some(p); }
    }
    opts
}

/// 解析阅读设置里的字体路径：优先原路径，其次 /usr/java/lib/fonts/<名称>[.ttf]。
#[cfg(feature = "doc-engine")]
fn resolve_font_file(f: &str) -> Option<String> {
    let p = Path::new(f);
    if p.is_file() { return Some(f.to_string()); }
    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or(f);
    let mut cands = vec![Path::new("/usr/java/lib/fonts").join(name)];
    let low = name.to_ascii_lowercase();
    if !low.ends_with(".ttf") && !low.ends_with(".otf") && !low.ends_with(".ttc") {
        cands.push(Path::new("/usr/java/lib/fonts").join(format!("{}.ttf", name)));
    }
    cands.into_iter().find(|c| c.is_file()).map(|c| c.to_string_lossy().to_string())
}

/// 生成某章页标记与 images.idx 条目（hash/spec 由书路径+排版参数决定，可重入）。
#[cfg(feature = "doc-engine")]
fn reflow_chapter_markers(path: &Path, chapter: usize, pages: usize, opts: &legado_doc::ReflowOptions, vector: bool) -> (String, Vec<(String, String)>) {
    let mode = if vector { "v" } else { "b" };
    let mut lines: Vec<String> = Vec::with_capacity(pages);
    let mut entries: Vec<(String, String)> = Vec::with_capacity(pages);
    for p in 0..pages {
        let spec = format!(
            "reflowpage:{}:{}:{}:{}:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{}:{}:{}",
            chapter, p, opts.width, opts.height, opts.font_size, opts.line_height,
            opts.margin_top, opts.margin_bottom, opts.margin_left, opts.margin_right,
            opts.paragraph_spacing, opts.letter_spacing, opts.indent_chars, if opts.justify { 1 } else { 0 },
            mode,
        );
        let hash = format!("{:016x}", fnv1a(&format!("reflowpage|{}|{}", path.display(), spec)));
        lines.push(legado_ipc::image::image_marker(&hash, opts.width as usize, opts.height as usize));
        entries.push((hash, spec));
    }
    (lines.join("\n"), entries)
}

/// 懒排版：按需返回某章的图片标记文本与每页起始字符偏移，并把页规格合并进 images.idx。
/// 返回 JSON: { lines, starts, pages }。
#[cfg(feature = "doc-engine")]
pub fn reflow_chapter_pages(
    data_dir: &Path,
    path: &Path,
    book_id: &str,
    chapter: usize,
    reflow: Option<&DocReflowOptions>,
) -> anyhow::Result<serde_json::Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    let doc = doc_open_book(path, data_dir).ok_or_else(|| anyhow::anyhow!("reflow epub open failed"))?;
    if !doc.is_reflowable() { anyhow::bail!("not a reflowable epub"); }
    let opts = build_reflow_opts(reflow);
    let vector = reflow.map(|r| r.vector).unwrap_or(true);
    let pages = doc.reflow_page_count(chapter, &opts).map_err(|e| anyhow::anyhow!("{}", e))?;
    let (lines, entries) = reflow_chapter_markers(path, chapter, pages, &opts, vector);
    let starts: Vec<usize> = (0..pages).map(|p| doc.reflow_page_start_char(chapter, p, &opts).unwrap_or(0)).collect();
    let book_dir = books_dir(data_dir).join(book_id);
    let idx_path = book_dir.join("images.idx");
    let mut map: std::collections::HashMap<String, String> = fs::read_to_string(&idx_path).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    for (h, spec) in &entries { map.insert(h.clone(), spec.clone()); }
    let json = serde_json::to_string(&map)?;
    write_atomic(&idx_path, json.as_bytes())?;
    // 页面超链接与命名锚点：阅读器点击跳转/目录/脚注用（页坐标，与页宽高一致）
    let mut page_links: Vec<serde_json::Value> = Vec::with_capacity(pages);
    for p in 0..pages {
        let links = doc.reflow_page_links(chapter, p, &opts).unwrap_or_default();
        let items: Vec<serde_json::Value> = links.iter().map(|l| {
            use legado_doc::LinkTarget as T;
            let r = &l.rect;
            match &l.target {
                T::Page(pg) => serde_json::json!([r.x, r.y, r.width, r.height, "p", *pg as i64]),
                T::Anchor(a) => serde_json::json!([r.x, r.y, r.width, r.height, "a", a]),
                T::Chapter(ch, anc) => serde_json::json!([r.x, r.y, r.width, r.height, "c", *ch as i64, anc.clone().unwrap_or_default()]),
                T::Uri(u) => serde_json::json!([r.x, r.y, r.width, r.height, "u", u]),
            }
        }).collect();
        page_links.push(serde_json::Value::Array(items));
    }
    let anchors: serde_json::Map<String, serde_json::Value> = doc.reflow_chapter_anchors(chapter, &opts)
        .unwrap_or_default().into_iter()
        .map(|(k, pg)| (k, serde_json::json!(pg as i64)))
        .collect();
    Ok(serde_json::json!({ "lines": lines, "starts": starts, "pages": pages, "links": page_links, "anchors": anchors }))
}

/// 可重排 EPUB 页数（按视口与字号）。
#[cfg(feature = "doc-engine")]
pub fn doc_reflow_page_count(path: &Path, data_dir: &Path, chapter: usize, width: u32, height: u32, font_size: f32, line_height: f32) -> anyhow::Result<usize> {
    let doc = doc_open_book(path, data_dir).ok_or_else(|| anyhow::anyhow!("open epub failed"))?;
    let mut opts = doc_reflow_options();
    opts.width = width; opts.height = height; opts.font_size = font_size; opts.line_height = line_height;
    doc.reflow_page_count(chapter, &opts).map_err(|e| anyhow::anyhow!(e.to_string()))
}

/// 可重排 EPUB 字符偏移 -> 页号（阅读器进度/笔记/搜索定位）。
#[cfg(feature = "doc-engine")]
pub fn doc_reflow_page_for_offset(path: &Path, data_dir: &Path, chapter: usize, offset: usize, width: u32, height: u32, font_size: f32, line_height: f32) -> anyhow::Result<usize> {
    let doc = doc_open_book(path, data_dir).ok_or_else(|| anyhow::anyhow!("open epub failed"))?;
    let mut opts = doc_reflow_options();
    opts.width = width; opts.height = height; opts.font_size = font_size; opts.line_height = line_height;
    doc.reflow_page_for_offset(chapter, offset, &opts).map_err(|e| anyhow::anyhow!(e.to_string()))
}

/// 可重排 EPUB 锚点 -> 页号（目录/脚注跳转）。
#[cfg(feature = "doc-engine")]
pub fn doc_reflow_anchor_page(path: &Path, data_dir: &Path, chapter: usize, anchor: &str, width: u32, height: u32, font_size: f32, line_height: f32) -> anyhow::Result<Option<usize>> {
    let doc = doc_open_book(path, data_dir).ok_or_else(|| anyhow::anyhow!("open epub failed"))?;
    let mut opts = doc_reflow_options();
    opts.width = width; opts.height = height; opts.font_size = font_size; opts.line_height = line_height;
    doc.reflow_anchor_page(chapter, anchor, &opts).map_err(|e| anyhow::anyhow!(e.to_string()))
}

/// 按 reflowpage:{chapter}:{page}:{w}:{h}:{font} 规格渲染可重排页到 images/<hash>.bin。
#[cfg(feature = "doc-engine")]
fn extract_reflow_epub_pages_doc(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
    reflow: Option<&legado_ipc::local_book::DocReflowOptions>,
) -> Result<Vec<String>, String> {
    let t_ex = std::time::Instant::now();
    let Some(doc) = doc_open_book(path, data_dir) else { return Err("reflow epub open failed".to_string()); };
    let t_open = t_ex.elapsed().as_millis();
    if !doc.is_reflowable() { return Err("not a reflowable epub".to_string()); }
    let mut done = Vec::new();
    for (hash, spec) in targets {
        let Some(rest) = spec.strip_prefix("reflowpage:") else { continue; };
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() < 5 { continue; }
        let (Ok(ch), Ok(page), Ok(w), Ok(h)) = (parts[0].parse::<usize>(), parts[1].parse::<usize>(), parts[2].parse::<u32>(), parts[3].parse::<u32>()) else { continue; };
        if w == 0 || h == 0 || w > 2400 || h > 2400 { continue; }
        let mut opts = doc_reflow_options();
        if let Some(rf) = reflow.and_then(|r| r.font_file.as_deref()) {
            if let Some(p) = resolve_font_file(rf) { opts.font_file = Some(p); }
        }
        opts.width = w; opts.height = h;
        if let Ok(fs) = parts[4].parse::<f32>() { if fs >= 6.0 && fs <= 200.0 { opts.font_size = fs; } }
        if parts.len() >= 6 { if let Ok(lh) = parts[5].parse::<f32>() { if lh >= 1.0 && lh <= 4.0 { opts.line_height = lh; } } }
        let pf = |idx: usize, lo: f32, hi: f32| -> Option<f32> {
            parts.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= lo && *v <= hi)
        };
        if let Some(v) = pf(6, 0.0, 1000.0) { opts.margin_top = v; }
        if let Some(v) = pf(7, 0.0, 1000.0) { opts.margin_bottom = v; }
        if let Some(v) = pf(8, 0.0, 1000.0) { opts.margin_left = v; }
        if let Some(v) = pf(9, 0.0, 1000.0) { opts.margin_right = v; }
        if let Some(v) = pf(10, 0.0, 10.0) { opts.paragraph_spacing = v; }
        if let Some(v) = pf(11, -0.5, 2.0) { opts.letter_spacing = v; }
        if let Some(v) = parts.get(12).and_then(|s| s.parse::<u8>().ok()) { if v <= 8 { opts.indent_chars = v; } }
        if let Some(v) = parts.get(13).and_then(|s| s.parse::<u8>().ok()) { opts.justify = v != 0; }
        let vector = parts.get(14).map(|m| *m == "v").unwrap_or(false);
        if vector {
            match doc.reflow_page_display_list(ch, page, &opts) {
                Ok(bytes) => {
                    sink(hash, &bytes)?;
                    done.push(hash.clone());
                }
                Err(e) => eprintln!("reflow epub chapter {} page {} display list failed: {}", ch, page, e),
            }
            continue;
        }
        match doc.reflow_render_page(ch, page, &opts) {
            Ok(pi) => {
                let img = GrayImage::new(pi.image.width as usize, pi.image.height as usize, pi.image.data);
                sink(hash, &img.encode_raw())?;
                done.push(hash.clone());
            }
            Err(e) => eprintln!("reflow epub chapter {} page {} render failed: {}", ch, page, e),
        }
    }
    eprintln!("reflow_pages targets={} done={} open_ms={} total_ms={}", targets.len(), done.len(), t_open, t_ex.elapsed().as_millis());
    Ok(done)
}

/// 按 images.idx 的 epubpage:{idx}:{w}:{h} 规格懒渲染固定版式页并写入 sink（YDR1 灰度 raw）。
#[cfg(feature = "doc-engine")]
fn extract_fixed_epub_pages_doc(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    let Some(doc) = doc_open_epub(path, data_dir) else { return Err("fixed epub open failed".to_string()); };
    let mut done = Vec::new();
    for (hash, spec) in targets {
        let Some(rest) = spec.strip_prefix("epubpage:") else { continue; };
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() != 3 { continue; }
        let (Ok(idx), Ok(w), Ok(h)) = (parts[0].parse::<usize>(), parts[1].parse::<u32>(), parts[2].parse::<u32>()) else { continue; };
        if idx >= doc.page_count() || w == 0 || h == 0 { continue; }
        let req = legado_doc::RenderRequest {
            page: idx, width: w, height: h, fit: legado_doc::Fit::Contain,
            include_text: false, include_links: false, crop: None,
        };
        match doc.render_page(&req) {
            Ok(pi) => {
                let img = GrayImage::new(pi.image.width as usize, pi.image.height as usize, pi.image.data);
                sink(hash, &img.encode_raw())?;
                done.push(hash.clone());
            }
            Err(e) => eprintln!("fixed epub page {} render failed: {}", idx, e),
        }
    }
    Ok(done)
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn now_ts() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; }
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("tmp");
    let tmp = path.with_file_name(format!(".{}.{}.{}.tmp", name, std::process::id(), seq));
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn valid_book_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn books_dir(data_dir: &Path) -> PathBuf { data_dir.join("books") }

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

fn save_chapters(data_dir: &Path, id: &str, chapters: &[Chapter]) -> anyhow::Result<()> {
    let d = books_dir(data_dir).join(id);
    fs::create_dir_all(&d).with_context(|| format!("创建书籍目录失败: {}", d.display()))?;
    let mut body: Vec<u8> = Vec::new();
    let mut toc: Vec<TocEntry> = Vec::with_capacity(chapters.len());
    for c in chapters {
        let off = body.len() as u64;
        body.extend_from_slice(c.text.as_bytes());
        toc.push(TocEntry { title: c.title.clone(), url: c.url.clone(), off, len: c.text.len() as u64, level: c.level });
    }
    let toc_json = serde_json::to_string(&toc)?;
    write_atomic(&d.join("chapters.txt"), &body)?;
    write_atomic(&d.join("toc.json"), toc_json.as_bytes())?;
    let _ = fs::remove_file(d.join("chapters.json"));
    Ok(())
}

fn save_chapter_images(data_dir: &Path, id: &str, images: &[(String, Vec<u8>)]) -> anyhow::Result<()> {
    let dir = books_dir(data_dir).join(id).join("images");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    for (hash, raw) in images {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { continue; }
        write_atomic(&dir.join(format!("{}.bin", hash)), raw)?;
    }
    write_atomic(&dir.join(".v4"), b"4")?;
    Ok(())
}

/// 写 EPUB 正文图片索引：JSON 对象 { hash: zip 内路径 }，供打开章节时按需解码。
fn save_image_index(data_dir: &Path, id: &str, index: &[(String, String)]) -> anyhow::Result<()> {
    let d = books_dir(data_dir).join(id);
    fs::create_dir_all(&d).with_context(|| format!("创建书籍目录失败: {}", d.display()))?;
    let map: std::collections::HashMap<&str, &str> = index.iter().map(|(h, p)| (h.as_str(), p.as_str())).collect();
    let json = serde_json::to_string(&map)?;
    write_atomic(&d.join("images.idx"), json.as_bytes())?;
    Ok(())
}

/// 写 PDF 内嵌大纲目录：JSON 数组 [{title, page}]，主程序阅读器目录使用。
fn save_pdf_outline(data_dir: &Path, id: &str, outline: &[PdfOutlineItem]) -> anyhow::Result<()> {
    let d = books_dir(data_dir).join(id);
    fs::create_dir_all(&d).with_context(|| format!("创建书籍目录失败: {}", d.display()))?;
    let json = serde_json::to_string(outline)?;
    write_atomic(&d.join("pdf_toc.json"), json.as_bytes())?;
    Ok(())
}

fn mark_images_current(data_dir: &Path, id: &str) -> anyhow::Result<()> {
    if !valid_book_id(id) { anyhow::bail!("invalid book_id"); }
    let dir = books_dir(data_dir).join(id).join("images");
    fs::create_dir_all(&dir)?;
    write_atomic(&dir.join(".v4"), b"4")?;
    Ok(())
}

fn save_cover_gray(data_dir: &Path, id: &str, img: &GrayImage) -> bool {
    if !valid_book_id(id) { return false; }
    let img: GrayImage = img.resize_fit(600, 900);
    let book_dir = books_dir(data_dir).join(id);
    let ok = write_atomic(&book_dir.join("cover.bin"), &img.encode_raw()).is_ok();
    if ok { let _ = write_atomic(&book_dir.join("cover.v2"), b"2"); }
    ok
}

pub fn save_cover_bytes(data_dir: &Path, id: &str, bytes: &[u8]) -> bool {
    if !valid_book_id(id) { return false; }
    let Some(img) = decode_bytes(bytes) else { return false; };
    let img: GrayImage = img.resize_fit(600, 900);
    let book_dir = books_dir(data_dir).join(id);
    let ok = write_atomic(&book_dir.join("cover.bin"), &img.encode_raw()).is_ok();
    if ok { let _ = write_atomic(&book_dir.join("cover.v2"), b"2"); }
    ok
}

fn sidecar_cover(path: &Path) -> Option<Vec<u8>> {
    let stem = path.file_stem()?.to_str()?;
    let dir = path.parent()?;
    for ext in ["jpg", "jpeg", "png", "webp", "gif", "bmp"] {
        for name in [format!("{}.{}", stem, ext), format!("{}.cover.{}", stem, ext)] {
            let p = dir.join(&name);
            if p != path && p.is_file() {
                if let Ok(bytes) = fs::read(&p) {
                    if decode_bytes(&bytes).is_some() { return Some(bytes); }
                }
            }
        }
    }
    None
}

/// 解析本地书籍并写入章节/图片/封面缓存，返回元数据（不修改 library.json）。
pub fn import_book(data_dir: &Path, path: &Path, txt_rules: &[String]) -> anyhow::Result<ImportedBook> {
    import_book_with_charset(data_dir, path, txt_rules, "")
}

/// 同 import_book，但可指定本地 TXT 的文本编码（"" = 自动识别）。
pub fn import_book_with_charset(data_dir: &Path, path: &Path, txt_rules: &[String], charset: &str) -> anyhow::Result<ImportedBook> {
    import_book_with_charset_into(data_dir, path, txt_rules, charset, "")
}

/// 同 import_book_with_charset，但可指定目标书籍缓存 ID（用于「更新目录」/重解析覆盖原书缓存）。
/// target_id 为空或非法时仍按原规则生成新 ID。
pub fn import_book_with_charset_into(
    data_dir: &Path,
    path: &Path,
    txt_rules: &[String],
    charset: &str,
    target_id: &str,
) -> anyhow::Result<ImportedBook> {
    import_book_with_charset_into_opts(data_dir, path, txt_rules, charset, target_id, None)
}

/// 同 import_book_with_charset_into，另可传入可重排 EPUB/MOBI 整页渲染参数（主程序按当前阅读设置提供）。
pub fn import_book_with_charset_into_opts(
    data_dir: &Path,
    path: &Path,
    txt_rules: &[String],
    charset: &str,
    target_id: &str,
    reflow: Option<&DocReflowOptions>,
) -> anyhow::Result<ImportedBook> {
    let _ = reflow;
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let mut ep_image_index: Vec<(String, String)> = Vec::new();
    let mut ep_cover: Option<Vec<u8>> = None;
    let mut ep_cover_gray: Option<GrayImage> = None;
    let mut pdf_outline: Vec<PdfOutlineItem> = Vec::new();
    let mut pdf_search_texts: Vec<String> = Vec::new();
    let mut doc_reflow_meta: Option<(Vec<String>, Vec<Vec<usize>>, bool, bool)> = None;
    #[cfg(feature = "doc-engine")]
    let reflow_skip_cover = valid_book_id(target_id) && books_dir(data_dir).join(target_id).join("cover.bin").is_file();
    let (title, author, chapters, format) = match ext.as_str() {
        "txt" => {
            let bytes = fs::read(path).with_context(|| format!("读取失败: {}", path.display()))?;
            let chapters = legado_parse::txt::parse_txt_with_rules_charset(&bytes, txt_rules, charset);
            let (t, a) = analyze_name_author(path);
            (t, a, chapters, "txt")
        }
        "epub" => {
            // 固定版式 EPUB 优先走新文档引擎（legado-doc），只建页索引并渲染首页封面；
            // 正文页由 extract_book_images 按 epubpage 规格懒渲染。可重排书/开关关闭时走旧路径。
            #[cfg(feature = "doc-engine")]
            {
                if let Some(imp) = try_import_fixed_epub_doc(data_dir, path) {
                    ep_cover_gray = imp.cover;
                    ep_image_index = imp.image_index;
                    (imp.title, imp.author, imp.chapters, "epub")
                } else if let Some(imp) = try_import_reflow_doc(data_dir, path, reflow, reflow_skip_cover) {
                    ep_cover_gray = imp.cover;
                    ep_image_index = imp.image_index;
                    doc_reflow_meta = imp.reflow_meta;
                    (imp.title, imp.author, imp.chapters, "epub")
                } else {
                    epub_import_legacy(path, &mut ep_cover, &mut ep_image_index)?
                }
            }
            #[cfg(not(feature = "doc-engine"))]
            {
                epub_import_legacy(path, &mut ep_cover, &mut ep_image_index)?
            }
        }
        "html" | "htm" | "xhtml" => {
            let bytes = fs::read(path).map_err(|e| anyhow::anyhow!("读取失败: {}", e))?;
            let html = legado_parse::txt::decode_text(&bytes);
            let (heading, body) = legado_parse::epub::html_to_text_with_title(&html);
            let mut chapters = legado_parse::txt::parse_text(&body);
            if chapters.len() == 1 && chapters[0].title == "正文" {
                if let Some(h) = heading { chapters[0].title = h; }
            }
            let (t, a) = analyze_name_author(path);
            (t, a, chapters, "html")
        }
        "mobi" | "azw" | "prc" | "azw3" => {
            let fmt = if ext == "azw3" { "azw3" } else { "mobi" };
            #[cfg(feature = "doc-engine")]
            {
                if let Some(imp) = try_import_reflow_doc(data_dir, path, reflow, reflow_skip_cover) {
                    ep_cover_gray = imp.cover;
                    ep_image_index = imp.image_index;
                    doc_reflow_meta = imp.reflow_meta;
                    (imp.title, imp.author, imp.chapters, fmt)
                } else {
                    mobi_import_legacy(path, &mut ep_cover, &mut ep_image_index, fmt)?
                }
            }
            #[cfg(not(feature = "doc-engine"))]
            {
                mobi_import_legacy(path, &mut ep_cover, &mut ep_image_index, fmt)?
            }
        }
        "pdf" => {
            // 懒加载：每页登记为「整页图片」章节，正文页在打开时由 extract_book_images 按需渲染
            let parsed = crate::pdf::parse_pdf_lazy(path, data_dir)?;
            ep_cover_gray = parsed.cover;
            ep_image_index = parsed.image_index;
            pdf_outline = parsed.outline;
            pdf_search_texts = parsed.search_texts;
            let (t, a) = analyze_name_author(path);
            (t, a, parsed.chapters, "pdf")
        }
        _ => anyhow::bail!("不支持的文件类型: {}", ext),
    };
    let title = clean_book_title(&title);
    let id = if valid_book_id(target_id) {
        target_id.to_string()
    } else {
        format!("{:016x}", fnv1a(&format!("{}|{}|{}", path.display(), title, format)))
    };
    save_chapters(data_dir, &id, &chapters)?;
    // 可重排文档文本层元数据（章节归一化文本 + 每页起始字符）；非重排导入清掉旧文件
    let book_dir = books_dir(data_dir).join(&id);
    // 重新导入/重排版后旧的分章懒排版缓存全部失效
    if let Ok(rd) = fs::read_dir(&book_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("reflow_ch_") && name.ends_with(".json") { let _ = fs::remove_file(e.path()); }
        }
    }
    let meta_path = book_dir.join("doc_reflow.json");
    match doc_reflow_meta {
        Some((texts, starts, lazy, vector)) => {
            let json = serde_json::json!({ "texts": texts, "starts": starts, "lazy": lazy, "vector": vector }).to_string();
            write_atomic(&meta_path, json.as_bytes())?;
        }
        None => { let _ = fs::remove_file(&meta_path); }
    }
    if format == "epub" || format == "mobi" || format == "azw3" || format == "pdf" {
        save_image_index(data_dir, &id, &ep_image_index)?;
        // 图片目录先建空目录并写 .v2 标记：懒提取随后按 images.idx 往里写 <hash>.bin
        save_chapter_images(data_dir, &id, &[])?;
    }
    if format == "pdf" {
        save_pdf_outline(data_dir, &id, &pdf_outline)?;
        let json = serde_json::json!({ "texts": pdf_search_texts }).to_string();
        write_atomic(&book_dir.join("pdf_search_texts.json"), json.as_bytes())?;
    }
    let cover_bytes = ep_cover.or_else(|| sidecar_cover(path));
    let cover_saved = if let Some(img) = ep_cover_gray {
        save_cover_gray(data_dir, &id, &img)
    } else {
        cover_bytes.map(|bytes| save_cover_bytes(data_dir, &id, &bytes)).unwrap_or(false)
    };
    let now = now_ts();
    let cover_url = if cover_saved {
        books_dir(data_dir).join(&id).join("cover.bin").display().to_string()
    } else { String::new() };
    Ok(ImportedBook {
        id,
        title,
        author,
        format: format.to_string(),
        source_path: path.display().to_string(),
        chapter_count: chapters.len(),
        cover_url,
        added_at: now,
        last_read: now,
    })
}

/// 每本书正文图片缓存上限（字节）：超限时按最久未访问（mtime）淘汰旧图，当前章图片受保护。
pub const IMAGE_CACHE_CAP_BYTES: u64 = legado_ipc::image::BOOK_IMAGE_CACHE_CAP_BYTES;

fn collect_image_bins(dir: &Path, out: &mut Vec<(std::time::SystemTime, u64, PathBuf)>) -> u64 {
    let mut total: u64 = 0;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name();
            if !name.to_string_lossy().ends_with(".bin") { continue; }
            let Ok(meta) = e.metadata() else { continue; };
            if !meta.is_file() { continue; }
            total = total.saturating_add(meta.len());
            out.push((meta.modified().unwrap_or(UNIX_EPOCH), meta.len(), e.path()));
        }
    }
    total
}

fn enforce_image_cache_cap(images_dir: &Path, cap: u64, protect: &[String]) {
    let mut entries: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let mut total = collect_image_bins(images_dir, &mut entries);
    if total <= cap { return; }
    let protect: std::collections::HashSet<&str> = protect.iter().map(|s| s.as_str()).collect();
    entries.sort_by_key(|(t, _, _)| *t);
    for (_, len, p) in entries {
        if total <= cap { break; }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue; };
        if protect.contains(stem) { continue; }
        if fs::remove_file(&p).is_ok() { total = total.saturating_sub(len); }
    }
}

fn prune_global_image_cache(data_dir: &Path, cap: u64, protect_book: &str, protect: &[String]) {
    let books = books_dir(data_dir);
    let mut entries: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    if let Ok(rd) = fs::read_dir(&books) {
        for ent in rd.flatten() {
            let img_dir = ent.path().join("images");
            if !img_dir.is_dir() { continue; }
            total = total.saturating_add(collect_image_bins(&img_dir, &mut entries));
        }
    }
    if total <= cap { return; }
    let protected: std::collections::HashSet<PathBuf> = protect.iter()
        .map(|h| books.join(protect_book).join("images").join(format!("{}.bin", h)))
        .collect();
    entries.sort_by_key(|(t, _, _)| *t);
    for (_, len, p) in entries {
        if total <= cap { break; }
        if protected.contains(&p) { continue; }
        if fs::remove_file(&p).is_ok() { total = total.saturating_sub(len); }
    }
}

/// 全库正文图片缓存上限（512MB）：跨书按 mtime 淘汰最久未访问的图片，当前章受保护。
/// 5 秒内最多巡检一次，避免分批提取时反复扫描全库。
fn enforce_global_image_cache_cap(data_dir: &Path, protect_book: &str, protect: &[String]) {
    static LAST_PRUNE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let last = LAST_PRUNE_MS.load(std::sync::atomic::Ordering::Relaxed);
    if now_ms.saturating_sub(last) < 5000 { return; }
    LAST_PRUNE_MS.store(now_ms, std::sync::atomic::Ordering::Relaxed);
    prune_global_image_cache(data_dir, legado_ipc::image::GLOBAL_IMAGE_CACHE_CAP_BYTES, protect_book, protect);
}

/// 按 images.idx 索引从源 EPUB / MOBI / AZW3 解码指定正文图片，写入 books/<id>/images/<hash>.bin。
/// 已存在的跳过；源文件缺失/被替换导致 hash 不符的跳过，由主程序继续显示占位。
/// 每本缓存总量控制在 IMAGE_CACHE_CAP_BYTES 内，超限淘汰最久未访问且不在 protect 中的图片。
pub fn extract_book_images(data_dir: &Path, path: &Path, book_id: &str, hashes: &[String], protect: &[String]) -> anyhow::Result<Value> {
    extract_book_images_opts(data_dir, path, book_id, hashes, protect, &legado_ipc::local_book::PdfRenderOptions::default(), None)
}

/// 同 extract_book_images，可按书籍 PDF 排版参数渲染页面（裁边/画面调整/旋转）。
pub fn extract_book_images_opts(data_dir: &Path, path: &Path, book_id: &str, hashes: &[String], protect: &[String], pdf_opts: &legado_ipc::local_book::PdfRenderOptions, reflow: Option<&legado_ipc::local_book::DocReflowOptions>) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    if hashes.is_empty() { return Ok(json!({ "extracted": [] })); }
    // 源文件已被删除/移走时无法再提取，静默返回空让正文继续显示占位
    if !path.is_file() { return Ok(json!({ "extracted": [] })); }
    let book_dir = books_dir(data_dir).join(book_id);
    let Ok(idx_text) = fs::read_to_string(book_dir.join("images.idx")) else {
        return Ok(json!({ "extracted": [] }));
    };
    let mut index: std::collections::HashMap<String, String> = serde_json::from_str(&idx_text).unwrap_or_default();
    let images_dir = book_dir.join("images");
    fs::create_dir_all(&images_dir)?;
    let mut targets: Vec<(String, String)> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for h in hashes {
        // hash 只允许字母数字，禁止路径分隔符和 ..
        if h.is_empty() || h.len() > 64 || !h.bytes().all(|b| b.is_ascii_alphanumeric()) { continue; }
        if !seen.insert(h.as_str()) { continue; }
        if images_dir.join(format!("{}.bin", h)).is_file() { continue; }
        if let Some(zp) = index.get(h) { targets.push((h.clone(), zp.clone())); }
    }
    if targets.is_empty() { return Ok(json!({ "extracted": [] })); }
    let mut sink = |hash: &str, raw: &[u8]| -> Result<(), String> {
        write_atomic(&images_dir.join(format!("{}.bin", hash)), raw).map_err(|e| e.to_string())
    };
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut updated_specs: Vec<(String, String)> = Vec::new();
    let done = match ext.as_str() {
        "epub" => {
            let mut out: Vec<String> = Vec::new();
            let mut legacy_targets: Vec<(String, String)> = Vec::new();
            let mut doc_targets: Vec<(String, String)> = Vec::new();
            let mut reflow_targets: Vec<(String, String)> = Vec::new();
            for (h, spec) in &targets {
                if spec.starts_with("epubpage:") { doc_targets.push((h.clone(), spec.clone())); }
                else if spec.starts_with("reflowpage:") { reflow_targets.push((h.clone(), spec.clone())); }
                else { legacy_targets.push((h.clone(), spec.clone())); }
            }
            if !legacy_targets.is_empty() {
                out.extend(legado_parse::epub::extract_epub_images(path, &legacy_targets, &mut sink).map_err(|e| anyhow::anyhow!(e))?);
            }
            if !doc_targets.is_empty() {
                #[cfg(feature = "doc-engine")]
                {
                    out.extend(extract_fixed_epub_pages_doc(path, data_dir, &doc_targets, &mut sink).map_err(|e| anyhow::anyhow!(e))?);
                }
                #[cfg(not(feature = "doc-engine"))]
                {
                    eprintln!("fixed epub pages skipped: doc-engine feature disabled");
                }
            }
            if !reflow_targets.is_empty() {
                #[cfg(feature = "doc-engine")]
                {
                    out.extend(extract_reflow_epub_pages_doc(path, data_dir, &reflow_targets, &mut sink, reflow).map_err(|e| anyhow::anyhow!(e))?);
                }
                #[cfg(not(feature = "doc-engine"))]
                {
                    eprintln!("reflow epub pages skipped: doc-engine feature disabled");
                }
            }
            Ok::<Vec<String>, anyhow::Error>(out)
        }
        "mobi" | "azw" | "prc" | "azw3" => {
            let mut out: Vec<String> = Vec::new();
            let mut legacy_targets: Vec<(String, String)> = Vec::new();
            let mut reflow_targets: Vec<(String, String)> = Vec::new();
            for (h, spec) in &targets {
                if spec.starts_with("reflowpage:") { reflow_targets.push((h.clone(), spec.clone())); }
                else { legacy_targets.push((h.clone(), spec.clone())); }
            }
            if !legacy_targets.is_empty() {
                out.extend(legado_parse::mobi::extract_mobi_images(path, &legacy_targets, &mut sink).map_err(|e| anyhow::anyhow!(e))?);
            }
            if !reflow_targets.is_empty() {
                #[cfg(feature = "doc-engine")]
                {
                    out.extend(extract_reflow_epub_pages_doc(path, data_dir, &reflow_targets, &mut sink, reflow).map_err(|e| anyhow::anyhow!(e))?);
                }
                #[cfg(not(feature = "doc-engine"))]
                {
                    eprintln!("reflow mobi pages skipped: doc-engine feature disabled");
                }
            }
            Ok::<Vec<String>, anyhow::Error>(out)
        }
        "pdf" => {
            let (done, texts) = crate::pdf::extract_pdf_pages_opts(path, data_dir, &targets, &mut updated_specs, &mut sink, pdf_opts)
                .map_err(|e| anyhow::anyhow!("{:#}", e))?;
            let tdir = book_dir.join("pdf_text");
            let _ = fs::create_dir_all(&tdir);
            for (h, js) in &texts {
                if h.len() <= 64 && h.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    let _ = write_atomic(&tdir.join(format!("{}.json", h)), js.as_bytes());
                }
            }
            Ok::<Vec<String>, anyhow::Error>(done)
        }
        _ => Ok(Vec::new()),
    }?;
    // PDF 首次渲染检测出的白边裁剪框回写 images.idx，后续重渲染/缓存淘汰后再提取直接复用
    if !updated_specs.is_empty() {
        for (h, spec) in updated_specs { index.insert(h, spec); }
        let json = serde_json::to_string(&index)?;
        write_atomic(&book_dir.join("images.idx"), json.as_bytes())?;
    }
    // 本次新提取的与当前章引用的图片都视为热数据，优先淘汰其它最久未访问的旧图
    let mut keep: Vec<String> = protect.to_vec();
    keep.extend(done.iter().cloned());
    enforce_image_cache_cap(&images_dir, IMAGE_CACHE_CAP_BYTES, &keep);
    enforce_global_image_cache_cap(data_dir, book_id, &keep);
    Ok(json!({ "extracted": done }))
}

/// 按目标视口像素尺寸重渲染 PDF 单页（沿用 images.idx 中缓存的裁剪框），覆盖 images/<hash>.bin。
/// 规格尚无裁剪框时（旧数据）本次渲染后检测白边并回写 images.idx。
pub fn render_pdf_page(data_dir: &Path, path: &Path, book_id: &str, hash: &str, width: u32, height: u32) -> anyhow::Result<Value> {
    render_pdf_page_opts(data_dir, path, book_id, hash, width, height, &legado_ipc::local_book::PdfRenderOptions::default())
}

pub fn render_pdf_page_opts(data_dir: &Path, path: &Path, book_id: &str, hash: &str, width: u32, height: u32, pdf_opts: &legado_ipc::local_book::PdfRenderOptions) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    if hash.is_empty() || hash.len() > 64 || !hash.bytes().all(|b| b.is_ascii_alphanumeric()) {
        anyhow::bail!("invalid hash");
    }
    if !path.is_file() { anyhow::bail!("PDF 源文件不存在"); }
    let book_dir = books_dir(data_dir).join(book_id);
    let idx_path = book_dir.join("images.idx");
    let idx_text = fs::read_to_string(&idx_path).with_context(|| "读取图像索引失败")?;
    let mut index: std::collections::HashMap<String, String> = serde_json::from_str(&idx_text).unwrap_or_default();
    let spec_str = index.get(hash).cloned().ok_or_else(|| anyhow::anyhow!("图像索引中没有该页"))?;
    let spec = crate::pdf::parse_page_spec(&spec_str).ok_or_else(|| anyhow::anyhow!("不是 PDF 页规格"))?;
    let doc = crate::pdf::PdfDoc::open(path, data_dir, None)?;
    let max_side = legado_ipc::image::PDF_RENDER_MAX_SIDE;
    let width = width.clamp(16, max_side);
    let height = height.clamp(16, max_side);
    let (img, new_spec, runs) = crate::pdf::render_spec_page_opts(&doc, &spec, width, height, pdf_opts)?;
    let images_dir = book_dir.join("images");
    fs::create_dir_all(&images_dir)?;
    write_atomic(&images_dir.join(format!("{}.bin", hash)), &img.encode_raw())?;
    {
        let tdir = book_dir.join("pdf_text");
        let _ = fs::create_dir_all(&tdir);
        let _ = write_atomic(&tdir.join(format!("{}.json", hash)), crate::pdf::pdf_page_text_json(&runs).as_bytes());
    }
    if let Some(ns) = new_spec {
        index.insert(hash.to_string(), ns);
        let json = serde_json::to_string(&index)?;
        write_atomic(&idx_path, json.as_bytes())?;
    }
    Ok(json!({ "rendered": true, "w": img.w, "h": img.h }))
}

/// 旧 PDF 懒补大纲目录：pdf_toc.json 缺失时解析源 PDF 书签并写入缓存。
pub fn extract_pdf_outline_file(data_dir: &Path, path: &Path, book_id: &str) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    if !path.is_file() { anyhow::bail!("PDF 源文件不存在"); }
    let book_dir = books_dir(data_dir).join(book_id);
    let toc_path = book_dir.join("pdf_toc.json");
    if toc_path.is_file() {
        let raw = fs::read_to_string(&toc_path).unwrap_or_default();
        // 旧缓存不含层级字段（level），重新解析一次以补齐层级信息
        if raw.contains("\"level\"") {
            let items: Vec<PdfOutlineItem> = serde_json::from_str(&raw).unwrap_or_default();
            return Ok(serde_json::to_value(items)?);
        }
    }
    let outline = crate::pdf::extract_pdf_outline_from_path(path)?;
    save_pdf_outline(data_dir, book_id, &outline)?;
    Ok(serde_json::to_value(outline)?)
}

/// 旧 EPUB 懒升级：有正文图片（含固定版式整页图）或启用 legado-doc 重排整页渲染时重新导入；否则只写 images/.v4 标记完成升级。
pub fn upgrade_local_book(data_dir: &Path, path: &Path, book_id: &str) -> anyhow::Result<Value> {
    upgrade_local_book_opts(data_dir, path, book_id, None)
}

/// 同 upgrade_local_book，可传入当前阅读设置生成的可重排整页渲染参数。
pub fn upgrade_local_book_opts(data_dir: &Path, path: &Path, book_id: &str, reflow: Option<&DocReflowOptions>) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    let _ = reflow;
    // 旧 PDF 懒补整页模式全文搜索缓存（只提文字不栅格化；失败写空数组避免每次打开重复尝试）
    if path.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("pdf")).unwrap_or(false) {
        let texts = crate::pdf::extract_pdf_search_texts(path, data_dir).unwrap_or_default();
        let json = serde_json::json!({ "texts": texts }).to_string();
        let dir = books_dir(data_dir).join(book_id);
        let _ = fs::create_dir_all(&dir);
        let _ = write_atomic(&dir.join("pdf_search_texts.json"), json.as_bytes());
        let _ = mark_images_current(data_dir, book_id);
        return Ok(json!({ "upgraded": false, "book": Value::Null }));
    }
    let doc_reflow = {
        #[cfg(feature = "doc-engine")]
        { doc_engine_reflow_enabled(path, data_dir) }
        #[cfg(not(feature = "doc-engine"))]
        { false }
    };
    if legado_parse::epub::has_content_images(path) || doc_reflow {
        let book = import_book_with_charset_into_opts(data_dir, path, &[], "", book_id, reflow)?;
        Ok(json!({ "upgraded": true, "book": book }))
    } else {
        mark_images_current(data_dir, book_id)?;
        Ok(json!({ "upgraded": false, "book": Value::Null }))
    }
}

/// 切换 PDF 阅读模式：enable=true 生成按页文字重排章节；false 还原整页图片索引章节。
/// 章节数始终等于 PDF 页数，切换后原章节/页码进度保持一致。
pub fn pdf_set_reflow_mode(data_dir: &Path, path: &Path, book_id: &str, enable: bool) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    let book_dir = books_dir(data_dir).join(book_id);
    if enable {
        let pages = crate::pdf::extract_pdf_reflow_book(path, data_dir)?;
        let chapters: Vec<Chapter> = pages.chapters.iter().map(|c| Chapter {
            title: c.title.clone(), text: c.text.clone(), url: String::new(), level: c.level,
        }).collect();
        save_chapters(data_dir, book_id, &chapters)?;
        // 正文图像直接写入 images/<hash>.bin（YDR1 灰度 raw），阅读器按图片标记行懒加载
        let images = book_dir.join("images");
        fs::create_dir_all(&images)?;
        for (hash, raw) in &pages.images {
            if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                write_atomic(&images.join(format!("{}.bin", hash)), raw)?;
            }
        }
        write_atomic(&images.join(".v4"), b"4")?;
        // 已按新流程生成，避免下次打开触发旧图缓存迁移误删重排位图块
        write_atomic(&images.join(".pdfcrop1"), b"1")?;
        // 页内超链接表：章节索引 -> [{t: 行标签, k: "p"/"u", p: 目标页, u: 链接}]
        let mut link_map = serde_json::Map::new();
        for (i, c) in pages.chapters.iter().enumerate() {
            if c.links.is_empty() { continue; }
            let arr: Vec<Value> = c.links.iter().map(|l| json!({ "t": l.text, "k": l.kind, "p": l.target, "u": l.url })).collect();
            link_map.insert(i.to_string(), Value::Array(arr));
        }
        write_atomic(&book_dir.join("pdf_reflow_links.json"), serde_json::to_string(&Value::Object(link_map))?.as_bytes())?;
        Ok(json!({ "reflow": true, "chapters": chapters.len(), "images": pages.images.len() }))
    } else {
        let (chapters, image_index) = crate::pdf::parse_pdf_pages_only(path, data_dir)?;
        save_chapters(data_dir, book_id, &chapters)?;
        save_image_index(data_dir, book_id, &image_index)?;
        let images = book_dir.join("images");
        fs::create_dir_all(&images)?;
        write_atomic(&images.join(".v4"), b"4")?;
        write_atomic(&images.join(".pdfcrop1"), b"1")?;
        let _ = fs::remove_file(book_dir.join("pdf_reflow_links.json"));
        Ok(json!({ "reflow": false, "chapters": chapters.len() }))
    }
}

/// 发现页封面：解码并缩到 320×460 内，写入 explore-covers/<hash>.bin；
/// 解码失败时写 .bad 标记，避免主程序反复重试同一张坏图。
pub fn ingest_explore_cover(data_dir: &Path, hash: &str, bytes: &[u8]) -> bool {
    if hash.is_empty() || hash.len() > 64 || !hash.bytes().all(|b| b.is_ascii_alphanumeric()) { return false; }
    let dir = data_dir.join("explore-covers");
    let bad = dir.join(format!("{}.bad", hash));
    let Some(img) = decode_bytes(bytes) else {
        let _ = write_atomic(&bad, b"1");
        return false;
    };
    let img = img.resize_fit(320, 460);
    let ok = write_atomic(&dir.join(format!("{}.bin", hash)), &img.encode_raw()).is_ok();
    if ok { let _ = fs::remove_file(&bad); }
    ok
}

/// 标记发现页封面抓取/解码失败（网络失败、空响应等）。
pub fn mark_explore_cover_failed(data_dir: &Path, hash: &str) {
    if hash.is_empty() || hash.len() > 64 || !hash.bytes().all(|b| b.is_ascii_alphanumeric()) { return; }
    let _ = write_atomic(&data_dir.join("explore-covers").join(format!("{}.bad", hash)), b"1");
}

/// 读取灰度 raw 缓存（YDR1）并编码为 PNG。
pub fn encode_png_file(path: &Path) -> anyhow::Result<Vec<u8>> {
    let data = fs::read(path).with_context(|| format!("读取图片缓存失败: {}", path.display()))?;
    let img = GrayImage::decode_raw(&data).ok_or_else(|| anyhow::anyhow!("不是灰度 raw 图片缓存"))?;
    legado_parse::image::encode_png(&img).ok_or_else(|| anyhow::anyhow!("PNG 编码失败"))
}

/// 旧 EPUB 懒提取封面：解出封面字节并解码缩放写入 cover.bin / cover.v2。
pub fn extract_epub_cover(data_dir: &Path, path: &Path, book_id: &str) -> anyhow::Result<bool> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    let Some(bytes) = legado_parse::epub::extract_cover_file(path) else { return Ok(false); };
    Ok(save_cover_bytes(data_dir, book_id, &bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("legado-localbook-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pdf_import_writes_outline_and_lazy_extracts_for_legacy_cache() {
        let root = temp_dir("pdf_outline");
        let data_dir = root.join("data");
        let path = root.join("outline.pdf");
        fs::write(&path, crate::pdf::tests::outline_pdf()).unwrap();
        let book = import_book(&data_dir, &path, &[]).unwrap();
        assert_eq!(book.format, "pdf");
        let toc = data_dir.join("books").join(&book.id).join("pdf_toc.json");
        let items: Vec<PdfOutlineItem> = serde_json::from_str(&fs::read_to_string(&toc).unwrap()).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "第一章");
        assert_eq!(items[0].page, 0);
        assert_eq!(items[1].title, "第二章");
        assert_eq!(items[1].page, 1);
        // 模拟旧书缓存没有大纲文件：懒补应重新解析并落盘
        let _ = fs::remove_file(&toc);
        let v = extract_pdf_outline_file(&data_dir, &path, &book.id).unwrap();
        assert_eq!(v.as_array().map(|a| a.len()), Some(2));
        assert!(toc.is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn import_txt_writes_chapters_and_sidecar_cover() {
        let root = temp_dir("txt");
        let data_dir = root.join("data");
        let book_path = root.join("测试书.txt");
        fs::write(&book_path, "第一章 开始\n正文一\n第二章 继续\n正文二\n").unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAGCAAAAADBUmCpAAAAEUlEQVR4nGNsYGBgYGLAQQAAD1IAjIUL/0cAAAAASUVORK5CYII=")
            .unwrap();
        fs::write(root.join("测试书.png"), png).unwrap();
        let book = import_book(&data_dir, &book_path, &[]).unwrap();
        assert_eq!(book.title, "测试书");
        assert_eq!(book.format, "txt");
        assert!(book.chapter_count >= 2, "chapters={}", book.chapter_count);
        assert!(!book.cover_url.is_empty());
        let book_dir = data_dir.join("books").join(&book.id);
        assert!(book_dir.join("toc.json").is_file());
        assert!(book_dir.join("chapters.txt").is_file());
        assert!(!book_dir.join("chapters.json").exists());
        let cover = fs::read(book_dir.join("cover.bin")).unwrap();
        assert!(cover.starts_with(b"YDR1"));
        assert!(book_dir.join("cover.v2").is_file());
        let toc: Vec<Value> = serde_json::from_str(&fs::read_to_string(book_dir.join("toc.json")).unwrap()).unwrap();
        assert_eq!(toc.len(), book.chapter_count);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reimport_with_target_id_replaces_existing_toc() {
        let root = temp_dir("reimport_toc");
        let data_dir = root.join("data");
        let path = root.join("规则书.txt");
        fs::write(&path, "【一】开篇\n正文一\n【二】继续\n正文二\n").unwrap();
        // 首次导入：无自定义规则，只识别为单章
        let book = import_book(&data_dir, &path, &[]).unwrap();
        let book_dir = data_dir.join("books").join(&book.id);
        let toc = |dir: &Path| -> Vec<Value> {
            serde_json::from_str(&fs::read_to_string(dir.join("toc.json")).unwrap()).unwrap()
        };
        assert_eq!(toc(&book_dir).len(), 1);
        // 更新目录：启用自定义规则后应覆盖原书缓存，而不是写到新 ID 下
        let re = import_book_with_charset_into(
            &data_dir, &path, &[r"^【.+】".to_string()], "", &book.id,
        ).unwrap();
        assert_eq!(re.id, book.id);
        assert_eq!(re.chapter_count, 2);
        assert_eq!(toc(&book_dir).len(), 2);
        assert_eq!(toc(&book_dir)[0]["title"], "【一】开篇");
        assert_eq!(toc(&book_dir)[1]["title"], "【二】继续");
        let entries: Vec<_> = fs::read_dir(data_dir.join("books")).unwrap().flatten().collect();
        assert_eq!(entries.len(), 1, "重解析不应生成新的书籍缓存目录");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn upgrade_non_epub_marks_images_current() {
        let root = temp_dir("upgrade");
        let data_dir = root.join("data");
        let book_path = root.join("普通书.txt");
        fs::write(&book_path, "第一章\n内容").unwrap();
        let out = upgrade_local_book(&data_dir, &book_path, "0123456789abcdef").unwrap();
        assert_eq!(out["upgraded"], false);
        assert!(data_dir.join("books").join("0123456789abcdef").join("images").join(".v4").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_book_id_is_rejected() {
        let root = temp_dir("badid");
        let path = root.join("x.txt");
        fs::write(&path, "x").unwrap();
        assert!(extract_epub_cover(&root.join("data"), &path, "../evil").is_err());
        assert!(upgrade_local_book(&root.join("data"), &path, "").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn epub_lazy_import_then_extract_images_on_demand() {
        use std::io::Write as _;
        let root = temp_dir("epub-lazy");
        let data_dir = root.join("data");
        let book_path = root.join("插图.epub");
        let png = legado_parse::image::encode_png(&legado_parse::image::GrayImage::new(4, 4, vec![100; 16])).unwrap();
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>插图集</dc:title></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="p" href="images/pic.png" media-type="image/png"/></manifest><spine><itemref idref="a"/></spine></package>"#;
        let a = r#"<html><body><h1>第一章 甲</h1><p><img src="images/pic.png"/></p><p>一。</p></body></html>"#;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in [
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/a.xhtml", a.as_bytes().to_vec()),
            ("OEBPS/images/pic.png", png),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(&data).unwrap();
        }
        fs::write(&book_path, z.finish().unwrap().into_inner()).unwrap();
        let book = import_book(&data_dir, &book_path, &[]).unwrap();
        let book_dir = data_dir.join("books").join(&book.id);
        assert!(book_dir.join("images").join(".v4").is_file());
        let idx: std::collections::HashMap<String, String> =
            serde_json::from_str(&fs::read_to_string(book_dir.join("images.idx")).unwrap()).unwrap();
        assert_eq!(idx.len(), 1, "idx={:?}", idx);
        let hash = idx.keys().next().unwrap().clone();
        // 导入时不解码正文图片：images 目录里只有 .v2 标记
        assert!(!book_dir.join("images").join(format!("{}.bin", hash)).is_file());
        let out = extract_book_images(&data_dir, &book_path, &book.id, &[hash.clone()], &[]).unwrap();
        assert_eq!(out["extracted"].as_array().unwrap().len(), 1, "out={}", out);
        let raw = fs::read(book_dir.join("images").join(format!("{}.bin", hash))).unwrap();
        let img = GrayImage::decode_raw(&raw).unwrap();
        assert_eq!((img.w, img.h), (4, 4));
        // 已存在则跳过
        let out2 = extract_book_images(&data_dir, &book_path, &book.id, &[hash.clone()], &[]).unwrap();
        assert!(out2["extracted"].as_array().unwrap().is_empty());
        // 源文件不在时静默返回空
        fs::remove_file(book_dir.join("images").join(format!("{}.bin", hash))).unwrap();
        fs::remove_file(&book_path).unwrap();
        let out3 = extract_book_images(&data_dir, &book_path, &book.id, &[hash], &[]).unwrap();
        assert!(out3["extracted"].as_array().unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn image_cache_evicts_oldest_over_cap_and_skips_protected() {
        let root = temp_dir("imgcap");
        let dir = root.join("images");
        fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let make = |name: &str, size: usize, age_secs: u64| {
            let p = dir.join(name);
            fs::write(&p, vec![1u8; size]).unwrap();
            let t = now - std::time::Duration::from_secs(age_secs);
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&p) { let _ = f.set_modified(t); }
            p
        };
        let old = make("old.bin", 60, 300);
        let mid = make("mid.bin", 60, 200);
        let new = make("new.bin", 60, 100);
        // 总量 180 > 100：先淘汰最旧 old；mid 受保护跳过；再淘汰 new，最终剩 60
        enforce_image_cache_cap(&dir, 100, &["mid".to_string()]);
        assert!(!old.exists(), "最旧且未受保护的 old 应被淘汰");
        assert!(mid.exists(), "当前章图片 mid 受保护应保留");
        assert!(!new.exists(), "mid 跳过后应继续淘汰 new 直到不超上限");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_image_cache_evicts_oldest_across_books() {
        let root = temp_dir("imgcap-global");
        let data_dir = root.join("data");
        let now = SystemTime::now();
        let make = |book: &str, hash: &str, size: usize, age_secs: u64| {
            let dir = data_dir.join("books").join(book).join("images");
            fs::create_dir_all(&dir).unwrap();
            let p = dir.join(format!("{}.bin", hash));
            fs::write(&p, vec![1u8; size]).unwrap();
            let t = now - std::time::Duration::from_secs(age_secs);
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&p) { let _ = f.set_modified(t); }
            p
        };
        let a = make("book-a", "aaaa", 60, 300);
        let b = make("book-b", "bbbb", 60, 200);
        let c = make("book-b", "cccc", 60, 100);
        prune_global_image_cache(&data_dir, 100, "book-b", &["bbbb".to_string()]);
        assert!(!a.exists(), "最旧的其他书图片应被跨书淘汰");
        assert!(b.exists(), "当前书受保护的图片应保留");
        assert!(!c.exists(), "继续淘汰直到不超全库上限");
        let _ = fs::remove_dir_all(&root);
    }
}
