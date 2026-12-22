use crate::Chapter;
use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::OnceLock;
use zip::ZipArchive;

struct HtmlRes {
    heading: Regex,
    heading_elem: Regex,
    title_tag: Regex,
}

fn res() -> &'static HtmlRes {
    static R: OnceLock<HtmlRes> = OnceLock::new();
    R.get_or_init(|| HtmlRes {
        // 不再整体跳过 svg：EPUB 常用 <svg><image xlink:href=.../></svg> 包一层图片，
        // rewrite_images 会先把 image 换成标记，跳过 svg 会把标记一起吞掉。
        heading: Regex::new(r"(?is)<h[1-4]\b[^>]*>(.*?)</h[1-4]\s*>").unwrap(),
        heading_elem: Regex::new(r"(?is)<h([1-6])\b[^>]*>(.*?)</h[1-6]\s*>").unwrap(),
        title_tag: Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap(),
        // ruby 注音：只保留被注音的正文，去掉 <rt>/<rp> 里的读音文本（对应 Legado Book.rubyTag 处理）
    })
}

pub use legado_ipc::html::html_to_text;

fn first_heading(html: &str) -> Option<String> {
    for c in res().heading.captures_iter(html) {
        let t = html_to_text(&c[1]).replace('\n', " ");
        let t = t.trim().to_string();
        let n = t.chars().count();
        if n > 0 && n <= 40 { return Some(t); }
    }
    None
}

fn title_tag(html: &str) -> Option<String> {
    let c = res().title_tag.captures(html)?;
    let t = plain_fragment(&c[1]);
    if t.is_empty() { return None; }
    let n = t.chars().count();
    if n > 60 { return None; }
    // calibre 拆分时可能留下纯 ascii 随机串标题（h8wawasv 这种），忽略
    if t.len() >= 6 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return None; }
    Some(t)
}

pub fn html_to_text_with_title(html: &str) -> (Option<String>, String) {
    (first_heading(html), html_to_text(html))
}

/// 将单份 HTML/HTML 片段按标题元素或“第X章”纯文本标题拆成章节（供 MOBI/AZW3 等复用）。
pub fn parse_html_chapters(html: &str) -> Vec<Chapter> {
    let mut out = Vec::new();
    chapters_from_html(html, &[], &mut out);
    out
}

/// 直接在标签文本里找属性（避免为每个 manifest item 编译正则）
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{}=", name.to_ascii_lowercase());
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find(&needle) {
        let abs = idx + pos;
        let before_ok = abs == 0 || {
            let b = lower.as_bytes()[abs - 1];
            !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':')
        };
        let mut j = abs + needle.len();
        let bytes = tag.as_bytes();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        if before_ok && j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
            let q = bytes[j] as char;
            if let Some(end) = tag[j + 1..].find(q) {
                return Some(tag[j + 1..j + 1 + end].to_string());
            }
        }
        idx = abs + needle.len();
    }
    None
}

fn dirname(path: &str) -> String {
    match path.rfind('/') { Some(i) => path[..i].to_string(), None => String::new() }
}

fn resolve(base_dir: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or(href);
    let decoded = percent_encoding::percent_decode_str(href).decode_utf8_lossy().to_string();
    if decoded.starts_with('/') { return decoded.trim_start_matches('/').to_string(); }
    let mut parts: Vec<&str> = base_dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in decoded.split('/') {
        match p {
            "" | "." => {}
            ".." => { parts.pop(); }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn resolve_toc(base_dir: &str, href: &str) -> (String, String) {
    let (path, frag) = match href.split_once('#') { Some((p, f)) => (p, f), None => (href, "") };
    let full = if path.is_empty() { String::new() } else { resolve(base_dir, path) };
    let fragment = percent_encoding::percent_decode_str(frag).decode_utf8_lossy().to_string();
    (full, fragment)
}

fn read_zip_string(zip: &mut ZipArchive<File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    if buf.is_empty() { return Some(String::new()); }
    Some(crate::txt::decode_text(&buf))
}

fn plain_fragment(s: &str) -> String {
    let s = s.trim();
    if !s.contains('<') && !s.contains('&') {
        return s.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    html_to_text(s).replace('\n', " ").trim().to_string()
}

fn norm_title(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// 元数据缺标题时，从文件名去掉括号备注得到书名
fn stem_title(stem: &str) -> String {
    let cut = [" (", "（", " [", "【"].iter().filter_map(|p| stem.find(p)).min().unwrap_or(stem.len());
    stem[..cut].trim().to_string()
}

#[derive(Clone, Debug)]
pub struct ParsedEpub {
    pub title: String,
    pub author: String,
    pub chapters: Vec<Chapter>,
    /// (hash, 灰度原图 raw 字节)，正文中的图片标记引用同一 hash。
    pub images: Vec<(String, Vec<u8>)>,
    /// 封面原始图片字节（JPEG/PNG/WebP/GIF 等，由导入侧解码缓存）。
    pub cover: Option<Vec<u8>>,
}

fn hash_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}

/// 与 attr() 类似，但允许属性名带命名空间前缀（如 xlink:href）。
fn attr_lenient(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{}=", name.to_ascii_lowercase());
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find(&needle) {
        let abs = idx + pos;
        let before_ok = abs == 0 || {
            let b = lower.as_bytes()[abs - 1];
            !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        };
        let mut j = abs + needle.len();
        let bytes = tag.as_bytes();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        if before_ok && j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
            let q = bytes[j] as char;
            if let Some(end) = tag[j + 1..].find(q) {
                return Some(tag[j + 1..j + 1 + end].to_string());
            }
        }
        idx = abs + needle.len();
    }
    None
}

fn zip_image_bytes(zip: &mut ZipArchive<File>, full: &str) -> Option<Vec<u8>> {
    let mut f = zip.by_name(full).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    if buf.is_empty() { None } else { Some(buf) }
}

/// 把 XHTML 中的 <img>/<image> 替换为私有区图片标记，并把解码后的灰度图放入 images。
/// 无法定位/解码的图片直接忽略，不影响正文文字。
fn rewrite_images(
    html: &str,
    base_dir: &str,
    zip: &mut ZipArchive<File>,
    images: &mut Vec<(String, Vec<u8>)>,
    seen: &mut HashMap<String, String>,
) -> String {
    let re = Regex::new(r"(?is)<(?:img|image)\b[^>]*>").unwrap();
    let mut out = String::with_capacity(html.len());
    let mut last = 0usize;
    for m in re.find_iter(html) {
        out.push_str(&html[last..m.start()]);
        last = m.end();
        let tag = m.as_str();
        let src = if tag.len() >= 4 && tag[..4].eq_ignore_ascii_case("<img") {
            attr_lenient(tag, "src")
        } else {
            attr_lenient(tag, "xlink:href").or_else(|| attr_lenient(tag, "href"))
        };
        let Some(src) = src else { continue; };
        let src = src.trim();
        if src.is_empty() || src.starts_with("data:") || src.starts_with("http://") || src.starts_with("https://") {
            continue;
        }
        let clean = src.split('#').next().unwrap_or(src).split('?').next().unwrap_or(src);
        let full = resolve(base_dir, clean);
        if let Some(raw) = zip_image_bytes(zip, &full) {
            let key = format!("{}:{}", full, raw.len());
            let hash = if let Some(h) = seen.get(&key) {
                h.clone()
            } else {
                let Some(img) = crate::image::decode_bytes(&raw) else { continue; };
                // 正文长图限制在 1080×1600，避免单张图占满内存或超出多页高度
                let img = img.resize_fit(1080, 1600);
                let h = hash_hex(&format!("{}:{}:{}", key, img.w, img.h));
                seen.insert(key, h.clone());
                images.push((h.clone(), img.encode_raw()));
                h
            };
            // 从 images 里找刚存的尺寸（已存在时从 hash 无法反推，用 marker 里额外记录：直接查 raw）
            let (w, hgt) = images.iter().find(|(ih, _)| *ih == hash)
                .and_then(|(_, raw)| crate::image::GrayImage::decode_raw(raw))
                .map(|im| (im.w, im.h))
                .unwrap_or((640, 800));
            out.push_str("<p>");
            out.push_str(&crate::image::image_marker(&hash, w, hgt));
            out.push_str("</p>");
        }
    }
    out.push_str(&html[last..]);
    out
}

/// 从 OPF 里找封面图片：properties="cover-image" > <meta name="cover"> > id/href 含 cover。
fn extract_cover(opf: &str, base: &str, manifest: &HashMap<String, (String, String, String)>, zip: &mut ZipArchive<File>) -> Option<Vec<u8>> {
    let mut candidates: Vec<String> = Vec::new();
    for (_, (href, mt, props)) in manifest.iter() {
        if mt.starts_with("image/") && props.split_whitespace().any(|p| p == "cover-image") {
            candidates.insert(0, resolve(base, href));
        }
    }
    let re_meta = Regex::new(r#"(?is)<meta\b[^>]*>"#).unwrap();
    for m in re_meta.find_iter(opf) {
        if attr(m.as_str(), "name").map(|v| v.eq_ignore_ascii_case("cover")).unwrap_or(false) {
            if let Some(id) = attr(m.as_str(), "content") {
                if let Some((href, mt, _)) = manifest.get(&id) {
                    if mt.starts_with("image/") { candidates.push(resolve(base, href)); }
                }
            }
        }
    }
    let mut fallback: Vec<String> = Vec::new();
    for (id, (href, mt, _)) in manifest.iter() {
        if !mt.starts_with("image/") { continue; }
        let low_h = href.to_ascii_lowercase();
        let low_id = id.to_ascii_lowercase();
        if low_h.contains("cover") || low_id.contains("cover") { fallback.push(resolve(base, href)); }
    }
    candidates.extend(fallback);
    let re_ref = Regex::new(r#"(?is)<reference\b[^>]*>"#).unwrap();
    for m in re_ref.find_iter(opf) {
        if attr(m.as_str(), "type").map(|v| v.eq_ignore_ascii_case("cover")).unwrap_or(false) {
            if let Some(href) = attr(m.as_str(), "href") {
                let full = resolve(base, &href);
                if let Some((_, (img_href, mt, _))) = manifest.iter().find(|(_, (h, _, _))| resolve(base, h) == full) {
                    if mt.starts_with("image/") { candidates.push(resolve(base, img_href)); }
                }
            }
        }
    }
    let mut tried: Vec<String> = Vec::new();
    for path in candidates {
        if tried.contains(&path) { continue; }
        tried.push(path.clone());
        if let Some(bytes) = zip_image_bytes(zip, &path) {
            if crate::image::decode_bytes(&bytes).is_some() { return Some(bytes); }
        }
    }
    None
}

/// 首次需要封面时直接从 EPUB 提取（旧版导入的书没有 cover.bin 也能补齐真实封面）。
pub fn extract_cover_file(path: &std::path::Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut zip = ZipArchive::new(file).ok()?;
    let container = read_zip_string(&mut zip, "META-INF/container.xml")?;
    let re_root = Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#).ok()?;
    let opf_path = re_root.captures(&container).map(|c| c[1].to_string())?;
    let opf = read_zip_string(&mut zip, &opf_path)?;
    let base = dirname(&opf_path);
    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    let re_item = Regex::new(r"(?is)<item\b[^>]*>").unwrap();
    for m in re_item.find_iter(&opf) {
        let tag = m.as_str();
        if let (Some(id), Some(href), Some(mt)) = (attr(tag, "id"), attr(tag, "href"), attr(tag, "media-type")) {
            let props = attr(tag, "properties").unwrap_or_default();
            manifest.insert(id, (href, mt, props));
        }
    }
    extract_cover(&opf, &base, &manifest, &mut zip)
}

/// 旧版导入的 EPUB 是否含封面以外的正文图片资源（决定首次打开是否需要重新解析升级）。
pub fn has_content_images(path: &std::path::Path) -> bool {
    let file = match File::open(path) { Ok(f) => f, Err(_) => return false };
    let mut zip = match ZipArchive::new(file) { Ok(z) => z, Err(_) => return false };
    let container = match read_zip_string(&mut zip, "META-INF/container.xml") { Some(c) => c, None => return false };
    let re_root = match Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#) { Ok(r) => r, Err(_) => return false };
    let opf_path = match re_root.captures(&container).map(|c| c[1].to_string()) { Some(p) => p, None => return false };
    let opf = match read_zip_string(&mut zip, &opf_path) { Some(s) => s, None => return false };
    // 直接统计 manifest 里的图片项：封面图之外只要还有图片，就值得升级一次
    let re_item = Regex::new(r"(?is)<item\b[^>]*>").unwrap();
    let mut image_count = 0usize;
    for m in re_item.find_iter(&opf) {
        let tag = m.as_str();
        if let (Some(id), Some(href), Some(mt)) = (attr(tag, "id"), attr(tag, "href"), attr(tag, "media-type")) {
            if mt.starts_with("image/") {
                let is_cover = href.to_ascii_lowercase().contains("cover") || id.to_ascii_lowercase().contains("cover")
                    || attr(tag, "properties").map(|p| p.split_whitespace().any(|x| x == "cover-image")).unwrap_or(false);
                if !is_cover { image_count += 1; }
            }
        }
    }
    image_count > 0
}

#[derive(Clone, Debug)]
struct TocEntry {
    title: String,
    full: String,
    fragment: String,
}

/// 在原始 HTML 中定位 fragment 对应的元素起点（id/name 属性所在标签的 '<'）
fn find_anchor(html: &str, fragment: &str) -> Option<usize> {
    let decoded = percent_encoding::percent_decode_str(fragment).decode_utf8_lossy();
    let frag = decoded.trim();
    if frag.is_empty() { return None; }
    let re = Regex::new(&format!(r#"(?i)(?:id|name)\s*=\s*["']{}["']"#, regex::escape(frag))).ok()?;
    for m in re.find_iter(html) {
        if let Some(lt) = html[..m.start()].rfind('<') {
            if !html[lt..m.start()].contains('>') { return Some(lt); }
        }
    }
    None
}

/// 同一份 XHTML 被目录拆成多个 fragment 章节时，按锚点位置切片（对应 Legado 的 fragment/chunk）
fn slice_by_fragments(html: &str, entries: &[TocEntry]) -> Option<Vec<(String, String)>> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let pos = if e.fragment.is_empty() {
            if i == 0 { Some(0) } else { None }
        } else {
            find_anchor(html, &e.fragment)
        };
        if let Some(p) = pos {
            if !found.iter().any(|(q, _)| *q == p) {
                found.push((p, e.title.clone()));
            }
        }
    }
    if found.len() < 2 { return None; }
    found.sort_by_key(|(p, _)| *p);
    let mut out = Vec::new();
    for k in 0..found.len() {
        let start = found[k].0;
        let end = if k + 1 < found.len() { found[k + 1].0 } else { html.len() };
        if end <= start { continue; }
        let text = html_to_text(&html[start..end]);
        if text.trim().is_empty() { continue; }
        out.push((found[k].1.clone(), text));
    }
    if out.len() >= 2 { Some(out) } else { None }
}

/// 一份 XHTML 内出现多个“第X章/卷X”等标题元素时按标题元素切章（calibre 等合并文件）
fn split_by_heading_elements(html: &str) -> Option<Vec<(String, String)>> {
    let mut heads: Vec<(usize, usize, String)> = Vec::new();
    for c in res().heading_elem.captures_iter(html) {
        let m = c.get(0).unwrap();
        if let Some((_, prev_end, _)) = heads.last() {
            if m.start() < *prev_end { continue; }
        }
        let inner = html_to_text(&c[2]).replace('\n', " ");
        let inner = inner.trim();
        if inner.is_empty() || inner.chars().count() > 60 { continue; }
        if crate::txt::heading_title_line(inner).is_none() { continue; }
        heads.push((m.start(), m.end(), inner.to_string()));
    }
    if heads.len() < 2 { return None; }
    let mut out = Vec::new();
    for i in 0..heads.len() {
        let start = heads[i].0;
        let end = if i + 1 < heads.len() { heads[i + 1].0 } else { html.len() };
        let text = html_to_text(&html[start..end]);
        if !text.trim().is_empty() { out.push((heads[i].2.clone(), text)); }
    }
    if out.len() >= 2 { Some(out) } else { None }
}

/// 去掉正文开头与章节标题重复的行（含“第1章”换行“天生风流种”这种拆分标题）
fn push_chapter(out: &mut Vec<Chapter>, title: String, text: String) {
    let title = title.trim().to_string();
    let mut lines: Vec<&str> = text.lines().collect();
    while lines.first().map(|l| l.trim().is_empty()).unwrap_or(false) { lines.remove(0); }
    let ct_norm = norm_title(&title);
    let mut acc = String::new();
    let mut removed = false;
    if !ct_norm.is_empty() {
        while lines.len() > 1 {
            let first = lines[0].trim();
            if first.is_empty() { lines.remove(0); removed = true; continue; }
            let first_norm = norm_title(first);
            if first_norm.is_empty() || first_norm.chars().count() > 30 { break; }
            let candidate = format!("{}{}", acc, first_norm);
            if ct_norm.starts_with(&candidate) {
                acc = candidate;
                lines.remove(0);
                removed = true;
                if acc == ct_norm { break; }
            } else {
                break;
            }
        }
    }
    let body = if removed { lines.join("\n") } else { text };
    let body = body.trim().to_string();
    if body.is_empty() { return; }
    let title = if title.is_empty() { format!("第{}节", out.len() + 1) } else { title };
    out.push(Chapter { title, text: body, url: String::new() });
}

/// 单章标题选择：TOC 与 HTML 标题前缀相同但 HTML 标题更完整时（如 TOC “第1章”、
/// 正文 heading “第1章 天生风流种”），优先保留更完整的那个。
fn choose_title(toc: String, heading: Option<String>) -> String {
    let toc = toc.trim().to_string();
    let h = heading.unwrap_or_default();
    let h = h.trim().to_string();
    if toc.is_empty() { return h; }
    if !h.is_empty() {
        let tn = norm_title(&toc);
        let hn = norm_title(&h);
        if hn.starts_with(&tn) && hn.chars().count() > tn.chars().count() { return h; }
    }
    toc
}

fn chapters_from_html(html: &str, entries: &[TocEntry], out: &mut Vec<Chapter>) {
    // 1) 目录把同一文件拆成多章：优先按 fragment 锚点切片
    if entries.len() >= 2 {
        if let Some(chunks) = slice_by_fragments(html, entries) {
            for (title, text) in chunks { push_chapter(out, title, text); }
            return;
        }
        if let Some(chunks) = split_by_heading_elements(html) {
            for (i, (htitle, text)) in chunks.into_iter().enumerate() {
                let title = entries.get(i).map(|e| e.title.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or(htitle);
                push_chapter(out, title, text);
            }
            return;
        }
    }
    // 2) 单文件内塞了多章（无可用目录或目录未拆分）
    if let Some(chunks) = split_by_heading_elements(html) {
        for (htitle, text) in chunks { push_chapter(out, htitle, text); }
        return;
    }
    // 2b) 标题不在 <h1>~<h6> 里（如 <p>第1章 ...</p>）时，用纯文本标题行兜底切分
    let plain = html_to_text(html);
    let pieces = crate::txt::parse_heading_chapters(&plain, false);
    if pieces.len() >= 2 {
        for (i, ch) in pieces.into_iter().enumerate() {
            let title = entries.get(i).map(|e| e.title.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or(ch.title);
            push_chapter(out, title, ch.text);
        }
        return;
    }
    // 3) 整份文件一章：标题顺序参考 Legado pickChapterTitle（TOC > h1~h4 > <title>）
    let (heading, text) = html_to_text_with_title(html);
    if text.trim().is_empty() { return; }
    let toc_title = entries.first().map(|e| e.title.trim().to_string()).unwrap_or_default();
    let mut title = choose_title(toc_title, heading);
    if title.is_empty() { title = title_tag(html).unwrap_or_default(); }
    if title.is_empty() { title = format!("第{}节", out.len() + 1); }
    push_chapter(out, title, text);
}

pub fn parse_epub(path: &std::path::Path) -> Result<ParsedEpub, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let container = read_zip_string(&mut zip, "META-INF/container.xml").ok_or("missing META-INF/container.xml")?;
    let re_root = Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#).unwrap();
    let opf_path = re_root.captures(&container).map(|c| c[1].to_string()).ok_or("no rootfile in container.xml")?;
    let opf = read_zip_string(&mut zip, &opf_path).ok_or("cannot read OPF")?;
    let base = dirname(&opf_path);

    let mut title = String::new();
    let re_title = Regex::new(r"(?is)<dc:title[^>]*>(.*?)</dc:title>").unwrap();
    if let Some(c) = re_title.captures(&opf) { title = plain_fragment(&c[1]); }
    let re_author = Regex::new(r"(?is)<dc:creator[^>]*>(.*?)</dc:creator>").unwrap();
    let mut authors: Vec<String> = Vec::new();
    for c in re_author.captures_iter(&opf) {
        let a = plain_fragment(&c[1]);
        if !a.is_empty() && !authors.contains(&a) { authors.push(a); }
    }
    let author = authors.join(" / ");
    if title.is_empty() {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("未命名");
        title = stem_title(stem);
        if title.is_empty() { title = "未命名".to_string(); }
    }

    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    let re_item = Regex::new(r"(?is)<item\b[^>]*>").unwrap();
    for m in re_item.find_iter(&opf) {
        let tag = m.as_str();
        if let (Some(id), Some(href), Some(mt)) = (attr(tag, "id"), attr(tag, "href"), attr(tag, "media-type")) {
            let props = attr(tag, "properties").unwrap_or_default();
            manifest.insert(id, (href, mt, props));
        }
    }
    let cover = extract_cover(&opf, &base, &manifest, &mut zip);
    let mut ncx_href: Option<String> = None;
    let mut nav_href: Option<String> = None;
    for (_, (href, mt, props)) in manifest.iter() {
        if mt.contains("ncx") { ncx_href = Some(href.clone()); }
        if props.split_whitespace().any(|p| p == "nav") { nav_href = Some(href.clone()); }
    }

    // 目录按顺序保留（含 fragment），参考 Legado 的 tableOfContents.tocReferences
    let mut ncx_entries: Vec<TocEntry> = Vec::new();
    if let Some(href) = ncx_href {
        if let Some(ncx) = read_zip_string(&mut zip, &resolve(&base, &href)) {
            // 只解析 <navMap> 里的目录项，避免把后面的 <pageList> 页码当成章节
            let lower = ncx.to_ascii_lowercase();
            let nav_src: &str = match (lower.find("<navmap"), lower.find("</navmap>")) {
                (Some(s), Some(e)) if e > s => &ncx[s..e],
                _ => ncx.as_str(),
            };
            let re_label = Regex::new(r"(?is)<navLabel[^>]*>\s*<text[^>]*>(.*?)</text>").unwrap();
            let re_content = Regex::new(r#"(?is)<content[^>]*src\s*=\s*["']([^"']+)["']"#).unwrap();
            let labels: Vec<String> = re_label.captures_iter(nav_src).map(|c| plain_fragment(&c[1])).collect();
            let contents: Vec<String> = re_content.captures_iter(nav_src).map(|c| c[1].to_string()).collect();
            let ncx_base = dirname(&resolve(&base, &href));
            for (l, c) in labels.into_iter().zip(contents.into_iter()) {
                if l.is_empty() { continue; }
                let (full, fragment) = resolve_toc(&ncx_base, &c);
                ncx_entries.push(TocEntry { title: l, full, fragment });
            }
        }
    }
    let mut nav_entries: Vec<TocEntry> = Vec::new();
    if let Some(href) = nav_href {
        if let Some(nav) = read_zip_string(&mut zip, &resolve(&base, &href)) {
            let re_a = Regex::new(r#"(?is)<a[^>]*href\s*=\s*["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap();
            let nav_base = dirname(&resolve(&base, &href));
            for c in re_a.captures_iter(&nav) {
                let t = plain_fragment(&c[2]);
                if t.is_empty() { continue; }
                let (full, fragment) = resolve_toc(&nav_base, &c[1]);
                nav_entries.push(TocEntry { title: t, full, fragment });
            }
        }
    }
    let toc_entries = if !ncx_entries.is_empty() { ncx_entries } else { nav_entries };
    let mut toc_for_file: HashMap<String, Vec<TocEntry>> = HashMap::new();
    for e in toc_entries {
        if e.full.is_empty() { continue; }
        toc_for_file.entry(e.full.clone()).or_default().push(e);
    }

    let mut spine_ids: Vec<String> = Vec::new();
    let re_spine = Regex::new(r"(?is)<spine\b[^>]*>(.*?)</spine>").unwrap();
    if let Some(sp) = re_spine.captures(&opf) {
        let re_ref = Regex::new(r#"(?is)<itemref\b[^>]*idref\s*=\s*["']([^"']+)["']"#).unwrap();
        for c in re_ref.captures_iter(&sp[1]) { spine_ids.push(c[1].to_string()); }
    }

    let mut chapters = Vec::new();
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen_images: HashMap<String, String> = HashMap::new();
    for id in spine_ids {
        if let Some((href, mt, props)) = manifest.get(&id) {
            if !(mt.contains("html") || mt.contains("xml")) { continue; }
            if props.split_whitespace().any(|p| p == "nav") { continue; }
            let full = resolve(&base, href);
            if let Some(content) = read_zip_string(&mut zip, &full) {
                let content = rewrite_images(&content, &dirname(&full), &mut zip, &mut images, &mut seen_images);
                let empty: Vec<TocEntry> = Vec::new();
                let entries = toc_for_file.get(&full).unwrap_or(&empty);
                chapters_from_html(&content, entries, &mut chapters);
            }
        }
    }
    if chapters.is_empty() { return Err("未找到可读的 EPUB 章节".to_string()); }
    Ok(ParsedEpub { title, author, chapters, images, cover })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn img_tag_prefix_and_src_attr() {
        let re = Regex::new(r"(?is)<(?:img|image)\b[^>]*>").unwrap();
        let tag = re.find(r#"<p>x</p><img src="../Images/a.jpg" alt="x"/>"#).unwrap().as_str();
        assert!(tag.len() >= 4 && tag[..4].eq_ignore_ascii_case("<img"), "tag={}", tag);
        assert_eq!(attr_lenient(tag, "src").as_deref(), Some("../Images/a.jpg"));
        let svg_tag = r#"<image xlink:href="../Images/b.png"/>"#;
        assert_eq!(attr_lenient(svg_tag, "xlink:href").as_deref(), Some("../Images/b.png"));
    }

    #[test]
    fn html_entities_and_paragraphs() {
        let html = "<html><head><title>x</title><style>p{}</style></head><body><h1>第一章 海边的早晨</h1><p>清晨的阳光洒在沙滩上，&ldquo;你好。&rdquo;The morning sun rises.</p><p>第二段&hellip;&hellip;<br/>换行</p></body></html>";
        let (h, text) = html_to_text_with_title(html);
        assert_eq!(h.as_deref(), Some("第一章 海边的早晨"));
        assert!(text.contains("清晨的阳光洒在沙滩上，“你好。”The morning sun rises."), "actual={}", text);
        assert!(text.contains("第二段……"), "actual={}", text);
        assert!(!text.contains("p{}"));
        assert!(!text.contains("color"));
    }

    #[test]
    fn html_joins_cjk_newline_keeps_explicit_space() {
        let html = "<p>深夜的图书馆里，\n只有一束灯光。</p><h1>第一章 初见</h1>";
        let text = html_to_text(html);
        assert!(text.contains("深夜的图书馆里，只有一束灯光。"), "actual={}", text);
        assert!(text.contains("第一章 初见"), "actual={}", text);
    }

    #[test]
    fn split_multi_chapter_by_fragments() {
        let html = "<html><body><h1 id=\"c1\">第1章 起步</h1><p>第一段内容。</p><h1 id=\"c2\">第2章 继续</h1><p>第二段内容。</p></body></html>";
        let entries = vec![
            TocEntry { title: "第1章 起步".into(), full: "a.xhtml".into(), fragment: "c1".into() },
            TocEntry { title: "第2章 继续".into(), full: "a.xhtml".into(), fragment: "c2".into() },
        ];
        let mut out = Vec::new();
        chapters_from_html(html, &entries, &mut out);
        assert_eq!(out.len(), 2, "{:?}", out.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(out[0].title, "第1章 起步");
        assert!(out[0].text.contains("第一段内容"));
        assert!(!out[0].text.contains("第1章"));
        assert!(!out[0].text.contains("第二段"));
        assert_eq!(out[1].title, "第2章 继续");
        assert!(out[1].text.contains("第二段内容"));
        assert!(!out[1].text.contains("第2章"));
    }

    #[test]
    fn split_multi_chapter_by_heading_elements() {
        let html = "<html><body><h2>第1章 天生风流种</h2><p>正文一。</p><h2><span>第2章</span><br/>继续</h2><p>正文二。</p></body></html>";
        let mut out = Vec::new();
        chapters_from_html(html, &[], &mut out);
        assert_eq!(out.len(), 2, "{:?}", out.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(out[0].title, "第1章 天生风流种");
        assert!(out[0].text.contains("正文一"));
        assert_eq!(out[1].title, "第2章 继续");
        assert!(out[1].text.contains("正文二"));
        assert!(!out[1].text.contains("第2章"));
    }

    #[test]
    fn title_tag_skips_random_ascii() {
        assert_eq!(title_tag("<title>第3章 夜色</title>"), Some("第3章 夜色".to_string()));
        assert_eq!(title_tag("<title>h8wawasv</title>"), None);
    }

    #[test]
    fn ruby_annotation_keeps_base_text() {
        let html = "<p>漢<ruby>字<rp>(</rp><rt>じ</rt><rp>)</rp></ruby>を読む。</p>";
        let text = html_to_text(html);
        assert!(text.contains("漢字を読む。"), "actual={}", text);
        assert!(!text.contains("じ"), "actual={}", text);
        assert!(!text.contains("<"), "actual={}", text);
    }

    #[test]
    fn table_cells_become_paragraph_breaks() {
        let html = "<table><tr><td>甲</td><td>乙</td></tr></table>";
        let text = html_to_text(html);
        assert!(text.contains("甲") && text.contains("乙"), "actual={}", text);
        assert!(text.lines().count() >= 2, "actual={}", text);
    }

    #[test]
    fn text_heading_fallback_without_h_tags() {
        let html = "<p>第1章 起点</p><p>正文一。</p><p>第2章 继续</p><p>正文二。</p>";
        let mut out = Vec::new();
        chapters_from_html(html, &[], &mut out);
        assert_eq!(out.len(), 2, "{:?}", out.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(out[0].title, "第1章 起点");
        assert_eq!(out[0].text, "正文一。");
        assert_eq!(out[1].title, "第2章 继续");
        assert_eq!(out[1].text, "正文二。");
    }

    #[test]
    fn choose_title_prefers_fuller_heading() {
        assert_eq!(choose_title("第1章".to_string(), Some("第1章 天生风流种".to_string())), "第1章 天生风流种");
        assert_eq!(choose_title("第2章 继续".to_string(), Some("第2章".to_string())), "第2章 继续");
        assert_eq!(choose_title("".to_string(), Some("第3章".to_string())), "第3章");
    }
}
