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
pub use legado_ipc::local_book::PdfRenderOptions;
use legado_parse::image::{decode_bytes, GrayImage};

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
    write_atomic(&dir.join(".v3"), b"3")?;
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
    write_atomic(&dir.join(".v3"), b"3")?;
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
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let mut ep_image_index: Vec<(String, String)> = Vec::new();
    let mut ep_cover: Option<Vec<u8>> = None;
    let mut ep_cover_gray: Option<GrayImage> = None;
    let mut pdf_outline: Vec<PdfOutlineItem> = Vec::new();
    let (title, author, chapters, format) = match ext.as_str() {
        "txt" => {
            let bytes = fs::read(path).with_context(|| format!("读取失败: {}", path.display()))?;
            let chapters = legado_parse::txt::parse_txt_with_rules_charset(&bytes, txt_rules, charset);
            let (t, a) = analyze_name_author(path);
            (t, a, chapters, "txt")
        }
        "epub" => {
            // 懒加载：只解析目录/正文并读图片头建索引（hash -> zip 路径），不整张解码正文图片。
            // 真正解码推迟到打开章节时由 extract_book_images 按需完成：导入快、缓存只增长看过的图，
            // 也避免多插图合集在 worker 里撑爆内存。
            let parsed = legado_parse::epub::parse_epub_lazy(path).map_err(|e| anyhow::anyhow!(e))?;
            let mut a = parsed.author;
            if a.trim().is_empty() { a = analyze_name_author(path).1; }
            ep_cover = parsed.cover;
            ep_image_index = parsed.image_index;
            (parsed.title, a, parsed.chapters, "epub")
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
            // 同 EPUB：只读图片头建索引，打开章节时再按记录号按需解码
            let parsed = legado_parse::mobi::parse_mobi_lazy(path).map_err(|e| anyhow::anyhow!(e))?;
            let (mut t, mut a) = analyze_name_author(path);
            if !parsed.title.trim().is_empty() { t = parsed.title; }
            if !parsed.author.trim().is_empty() { a = parsed.author; }
            ep_cover = parsed.cover;
            ep_image_index = parsed.image_index;
            let fmt = if ext == "azw3" { "azw3" } else { "mobi" };
            (t, a, parsed.chapters, fmt)
        }
        "pdf" => {
            // 懒加载：每页登记为「整页图片」章节，正文页在打开时由 extract_book_images 按需渲染
            let parsed = crate::pdf::parse_pdf_lazy(path, data_dir)?;
            ep_cover_gray = parsed.cover;
            ep_image_index = parsed.image_index;
            pdf_outline = parsed.outline;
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
    if format == "epub" || format == "mobi" || format == "azw3" || format == "pdf" {
        save_image_index(data_dir, &id, &ep_image_index)?;
        // 图片目录先建空目录并写 .v2 标记：懒提取随后按 images.idx 往里写 <hash>.bin
        save_chapter_images(data_dir, &id, &[])?;
    }
    if format == "pdf" {
        save_pdf_outline(data_dir, &id, &pdf_outline)?;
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
    extract_book_images_opts(data_dir, path, book_id, hashes, protect, &legado_ipc::local_book::PdfRenderOptions::default())
}

/// 同 extract_book_images，可按书籍 PDF 排版参数渲染页面（裁边/画面调整/旋转）。
pub fn extract_book_images_opts(data_dir: &Path, path: &Path, book_id: &str, hashes: &[String], protect: &[String], pdf_opts: &legado_ipc::local_book::PdfRenderOptions) -> anyhow::Result<Value> {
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
        "epub" => legado_parse::epub::extract_epub_images(path, &targets, &mut sink),
        "mobi" | "azw" | "prc" | "azw3" => legado_parse::mobi::extract_mobi_images(path, &targets, &mut sink),
        "pdf" => crate::pdf::extract_pdf_pages_opts(path, data_dir, &targets, &mut updated_specs, &mut sink, pdf_opts).map_err(|e| format!("{:#}", e)),
        _ => Ok(Vec::new()),
    }.map_err(|e| anyhow::anyhow!(e))?;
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
    let (img, new_spec) = crate::pdf::render_spec_page_opts(&doc, &spec, width, height, pdf_opts)?;
    let images_dir = book_dir.join("images");
    fs::create_dir_all(&images_dir)?;
    write_atomic(&images_dir.join(format!("{}.bin", hash)), &img.encode_raw())?;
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

/// 旧 EPUB 懒升级：有正文图片（含固定版式整页图）则重新导入；否则只写 images/.v3 标记完成升级。
pub fn upgrade_local_book(data_dir: &Path, path: &Path, book_id: &str) -> anyhow::Result<Value> {
    if !valid_book_id(book_id) { anyhow::bail!("invalid book_id"); }
    if legado_parse::epub::has_content_images(path) {
        let book = import_book_with_charset_into(data_dir, path, &[], "", book_id)?;
        Ok(json!({ "upgraded": true, "book": book }))
    } else {
        mark_images_current(data_dir, book_id)?;
        Ok(json!({ "upgraded": false, "book": Value::Null }))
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
        assert!(data_dir.join("books").join("0123456789abcdef").join("images").join(".v3").is_file());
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
        assert!(book_dir.join("images").join(".v3").is_file());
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
