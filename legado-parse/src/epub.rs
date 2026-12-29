use crate::Chapter;
use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::{LazyLock, OnceLock};
use zip::ZipArchive;

// 这些固定正则原先在每次解析 EPUB 的函数里重新编译（一次整本解析要编译十几次）。
// 统一提升为进程级静态，只编译一次。
static RE_ROOTFILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<rootfile\b[^>]*>").unwrap());
static RE_ENCRYPTION_METHOD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<encryptionmethod\b[^>]*>").unwrap());
static RE_META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<meta\b[^>]*>"#).unwrap());
static RE_REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<reference\b[^>]*>"#).unwrap());
static RE_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<item\b[^>]*>").unwrap());
static RE_SPINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<spine\b[^>]*>").unwrap());
static RE_SPINE_BODY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<spine\b[^>]*>(.*?)</spine>").unwrap());
static RE_ITEMREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<itemref\b[^>]*>").unwrap());
static RE_NAVPOINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<navpoint\b").unwrap());
static RE_NAVLABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<navlabel\b[^>]*>\s*<text\b[^>]*>(.*?)</text>").unwrap());
static RE_NAV_CONTENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<content\b[^>]*\bsrc\s*=\s*["']([^"']+)["']"#).unwrap());
static RE_NAV_BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<nav\b[^>]*>.*?</nav>").unwrap());
static RE_NAV_A: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<a\b[^>]*\bhref\s*=\s*["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap());
static RE_NAV_ALT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<img\b[^>]*\balt\s*=\s*["']([^"']*)["']"#).unwrap());
static RE_DC_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<dc:title[^>]*>(.*?)</dc:title>").unwrap());
static RE_DC_CREATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<dc:creator[^>]*>(.*?)</dc:creator>").unwrap());

struct HtmlRes {
    heading: Regex,
    heading_elem: Regex,
    title_tag: Regex,
    /// <img>/<image> 标签匹配（含 (?i)，编译成本高，必须全局只编译一次）
    img_tag: Regex,
    /// 通用 id/name 属性捕获，find_anchor 用它再比对捕获值，避免每个 fragment 编译一次正则
    anchor_attr: Regex,
}

pub(crate) fn img_tag_re() -> &'static Regex {
    &res().img_tag
}

fn res() -> &'static HtmlRes {
    static R: OnceLock<HtmlRes> = OnceLock::new();
    R.get_or_init(|| HtmlRes {
        // 不再整体跳过 svg：EPUB 常用 <svg><image xlink:href=.../></svg> 包一层图片，
        // rewrite_images 会先把 image 换成标记，跳过 svg 会把标记一起吞掉。
        heading: Regex::new(r"(?is)<h[1-4]\b[^>]*>(.*?)</h[1-4]\s*>").unwrap(),
        heading_elem: Regex::new(r"(?is)<h([1-6])\b[^>]*>(.*?)</h[1-6]\s*>").unwrap(),
        title_tag: Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap(),
        img_tag: Regex::new(r"(?is)<(?:img|image)\b[^>]*>").unwrap(),
        anchor_attr: Regex::new(r#"(?i)(?:id|name)\s*=\s*["']([^"']+)["']"#).unwrap(),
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

/// XML/HTML 属性值里的字符引用（&amp; 等）还原
fn decode_attr_entities(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let win = &tail[..tail.len().min(12)];
        let decoded = win.find(';').and_then(|end| {
            let body = &tail[1..end];
            let d: Option<String> = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| c.to_string())
            } else if let Some(dec) = body.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string())
            } else {
                match body {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "nbsp" => Some("\u{00A0}".to_string()),
                    _ => None,
                }
            };
            d.map(|d| (d, end + 1))
        });
        if let Some((d, used)) = decoded {
            out.push_str(&d);
            rest = &tail[used..];
        } else {
            out.push('&');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

fn find_attr(tag: &str, name: &str, allow_ns_suffix: bool) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = name.to_ascii_lowercase();
    let bytes = tag.as_bytes();
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find(&needle) {
        let abs = idx + pos;
        idx = abs + needle.len();
        let before_ok = abs == 0 || {
            let b = lower.as_bytes()[abs - 1];
            !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') && (allow_ns_suffix || b != b':')
        };
        if !before_ok { continue; }
        let mut j = abs + needle.len();
        if j < bytes.len() && !(bytes[j].is_ascii_whitespace() || bytes[j] == b'=') { continue; }
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        if j >= bytes.len() || bytes[j] != b'=' { continue; }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        if j >= bytes.len() { return None; }
        let val = if bytes[j] == b'"' || bytes[j] == b'\'' {
            let q = bytes[j];
            let start = j + 1;
            let end = tag[start..].find(q as char).map(|e| start + e)?;
            &tag[start..end]
        } else {
            let start = j;
            let mut end = j;
            while end < bytes.len() && !bytes[end].is_ascii_whitespace() && bytes[end] != b'>' && bytes[end] != b'/' { end += 1; }
            &tag[start..end]
        };
        return Some(decode_attr_entities(val));
    }
    None
}

/// 直接在标签文本里找属性（严格属性名：href 不会命中 xlink:href）
fn attr(tag: &str, name: &str) -> Option<String> {
    find_attr(tag, name, false)
}

/// 供 MOBI 解析等复用：宽松匹配属性名并还原实体
pub(crate) fn attr_value(tag: &str, name: &str) -> Option<String> {
    find_attr(tag, name, true)
}

fn dirname(path: &str) -> String {
    match path.rfind('/') { Some(i) => path[..i].to_string(), None => String::new() }
}

fn resolve(base_dir: &str, href: &str) -> String {
    let href = href.trim();
    let href = href.split('#').next().unwrap_or(href);
    let href = href.split('?').next().unwrap_or(href);
    let decoded = percent_encoding::percent_decode_str(href).decode_utf8_lossy().replace('\\', "/");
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
    let path = path.split('?').next().unwrap_or(path);
    let full = if path.is_empty() { String::new() } else { resolve(base_dir, path) };
    let fragment = percent_encoding::percent_decode_str(frag).decode_utf8_lossy().to_string();
    (full, fragment)
}

/// 压缩包条目名归一：统一分隔符、去掉 ./ 与空段、大小写不敏感。
fn norm_zip_key(name: &str) -> String {
    let s = name.replace('\\', "/");
    let mut out = String::with_capacity(s.len());
    for part in s.split('/') {
        if part.is_empty() || part == "." { continue; }
        if !out.is_empty() { out.push('/'); }
        out.push_str(part);
    }
    out.to_lowercase()
}

type NameMap = HashMap<String, String>;

fn build_name_map(zip: &mut ZipArchive<File>) -> NameMap {
    let mut map: NameMap = HashMap::new();
    // 只读中央目录里的文件名即可；逐个 by_index 会为每个条目读一次本地头，千章 EPUB 要多花几十毫秒
    for raw in zip.file_names() {
        if raw.ends_with('/') { continue; }
        map.entry(norm_zip_key(raw)).or_insert_with(|| raw.to_string());
    }
    map
}

fn zip_real_name(names: &NameMap, path: &str) -> Option<String> {
    names.get(&norm_zip_key(path)).cloned()
}

fn read_zip_bytes(zip: &mut ZipArchive<File>, names: &NameMap, path: &str) -> Option<Vec<u8>> {
    let real = zip_real_name(names, path)?;
    let mut f = zip.by_name(&real).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// XHTML/XML 文本解码：BOM 优先，其次 XML 声明 encoding / meta charset，其余走通用编码探测。
fn decode_markup(bytes: &[u8]) -> String {
    if bytes.is_empty() { return String::new(); }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) || bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return crate::txt::decode_text(bytes);
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
    let label = ["encoding=", "charset="].iter().find_map(|key| {
        let pos = head.find(key)?;
        let rest = head[pos + key.len()..].trim_start_matches([' ', '\t']);
        let raw = if let Some(s) = rest.strip_prefix('"') {
            s.split('"').next().unwrap_or("")
        } else if let Some(s) = rest.strip_prefix('\'') {
            s.split('\'').next().unwrap_or("")
        } else {
            rest.split(|c: char| c.is_whitespace() || matches!(c, '>' | ';' | '?' | '"' | '\'')).next().unwrap_or("")
        };
        if raw.is_empty() { None } else { Some(raw.to_string()) }
    });
    if let Some(label) = label {
        if label != "utf-8" && label != "utf8" {
            return crate::txt::decode_text_charset(bytes, &label);
        }
    }
    crate::txt::decode_text(bytes)
}

fn read_zip_string(zip: &mut ZipArchive<File>, names: &NameMap, path: &str) -> Option<String> {
    let buf = read_zip_bytes(zip, names, path)?;
    if buf.is_empty() { return Some(String::new()); }
    Some(decode_markup(&buf))
}

/// container.xml 缺失/损坏时退化：在压缩包里找 *.opf（优先 content.opf）
fn find_opf_path(zip: &mut ZipArchive<File>, names: &NameMap) -> Option<String> {
    if let Some(container) = read_zip_string(zip, names, "META-INF/container.xml") {
        let mut first: Option<String> = None;
        for m in RE_ROOTFILE.find_iter(&container) {
            let Some(fp) = attr(m.as_str(), "full-path") else { continue; };
            let fp = fp.trim().trim_start_matches('/').to_string();
            if fp.is_empty() { continue; }
            let media = attr(m.as_str(), "media-type").unwrap_or_default().to_ascii_lowercase();
            if media.contains("oebps-package") || media.contains("package+xml") {
                return Some(fp);
            }
            if first.is_none() { first = Some(fp); }
        }
        if first.is_some() { return first; }
    }
    let mut opfs: Vec<String> = names.values().filter(|n| n.to_ascii_lowercase().ends_with(".opf")).cloned().collect();
    opfs.sort_by_key(|n| (!n.to_ascii_lowercase().ends_with("content.opf"), n.len()));
    opfs.into_iter().next()
}

/// 是否含非字体混淆（即 DRM）加密项；EPUB 只允许字体混淆算法，其余视为加密出版。
fn has_drm_encryption(xml: &str) -> bool {
    let low = xml.to_ascii_lowercase();
    if !low.contains("encryptionmethod") { return false; }
    let mut found = false;
    for m in RE_ENCRYPTION_METHOD.find_iter(xml) {
        found = true;
        let alg = attr(m.as_str(), "Algorithm").unwrap_or_default().to_ascii_lowercase();
        let font_only = alg == "http://www.idpf.org/2008/embedding" || alg == "http://ns.adobe.com/pdf/enc#rc";
        if !font_only { return true; }
    }
    // 有 EncryptionMethod 但解析不出算法：保守当作加密
    !found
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
    /// 懒加载模式下的图片索引：(hash, zip 内路径)，供 worker 打开章节时按需解码。
    pub image_index: Vec<(String, String)>,
    /// 封面原始图片字节（JPEG/PNG/WebP/GIF 等，由导入侧解码缓存）。
    pub cover: Option<Vec<u8>>,
}

/// 正文图片输出：Collect 收集进 Vec（parse_epub 用）；Stream 逐张交给回调（导入时边解析边写盘，
/// 避免像多插图合集那样把整本图片的灰度 raw 全部攒在内存里）。
enum ImageOut<'a> {
    Collect(&'a mut Vec<(String, Vec<u8>)>),
    Stream(&'a mut dyn FnMut(&str, &[u8]) -> Result<(), String>),
    /// 只读图片头算 hash 与显示尺寸，记录 (hash, zip 路径) 索引，不整张解码。
    Lazy(&'a mut Vec<(String, String)>),
}

impl ImageOut<'_> {
    fn emit(&mut self, hash: &str, data: &[u8]) -> Result<(), String> {
        match self {
            ImageOut::Collect(v) => { v.push((hash.to_string(), data.to_vec())); Ok(()) }
            ImageOut::Stream(f) => f(hash, data),
            ImageOut::Lazy(_) => Ok(()),
        }
    }
}

/// 与 attr() 类似，但允许属性名带命名空间前缀（如 xlink:href）。
fn attr_lenient(tag: &str, name: &str) -> Option<String> {
    find_attr(tag, name, true)
}

fn zip_image_bytes(zip: &mut ZipArchive<File>, names: &NameMap, full: &str) -> Option<Vec<u8>> {
    let buf = read_zip_bytes(zip, names, full)?;
    if buf.is_empty() { None } else { Some(buf) }
}

/// 把 XHTML 中的 <img>/<image> 替换为私有区图片标记，并把解码后的灰度图放入 images。
/// 无法定位/解码的图片直接忽略，不影响正文文字。
fn rewrite_images(
    html: &str,
    base_dir: &str,
    zip: &mut ZipArchive<File>,
    names: &NameMap,
    images: &mut ImageOut,
    seen: &mut crate::image::ImageSeen,
) -> Result<String, String> {
    let re = img_tag_re();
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
        let key = norm_zip_key(&full);
        // 懒加载模式：只读图片头得到宽高并生成标记，真实解码留给打开章节时按需做
        if let ImageOut::Lazy(index) = images {
            if let Some(cached) = seen.get(&key).cloned() {
                if let Some((hash, w, hgt)) = cached {
                    out.push_str("<p>");
                    out.push_str(&crate::image::image_marker(&hash, w, hgt));
                    out.push_str("</p>");
                }
                continue;
            }
            let Some(raw) = zip_image_bytes(zip, names, &full) else { seen.insert(key.clone(), None); continue; };
            let Some((ow, oh)) = crate::image::image_dims(&raw) else { seen.insert(key.clone(), None); continue; };
            let (fw, fh) = legado_ipc::image::fit_dims(ow, oh, 1080, 1600);
            let hash = crate::image::body_image_hash(&key, raw.len(), fw, fh);
            seen.insert(key.clone(), Some((hash.clone(), fw, fh)));
            index.push((hash.clone(), full.clone()));
            out.push_str("<p>");
            out.push_str(&crate::image::image_marker(&hash, fw, fh));
            out.push_str("</p>");
            continue;
        }
        // 同一图片整本会被反复引用（如每章页眉 logo），命中缓存就不必再读/解压压缩包
        if let Some(cached) = seen.get(&key).cloned() {
            if let Some((hash, w, hgt)) = cached {
                out.push_str("<p>");
                out.push_str(&crate::image::image_marker(&hash, w, hgt));
                out.push_str("</p>");
            }
            continue;
        }
        let got = match zip_image_bytes(zip, names, &full) {
            Some(raw) => crate::image::add_body_image(seen, key.clone(), &raw),
            None => { seen.insert(key.clone(), None); None }
        };
        if let Some((hash, w, hgt, data)) = got {
            if let Some(d) = data { images.emit(&hash, &d)?; }
            out.push_str("<p>");
            out.push_str(&crate::image::image_marker(&hash, w, hgt));
            out.push_str("</p>");
        }
    }
    out.push_str(&html[last..]);
    Ok(out)
}

/// 从一个 XHTML 页面里取第一张能解码的本地图片（封面页/首章兜底用）。
fn first_image_of_html(zip: &mut ZipArchive<File>, names: &NameMap, html_path: &str) -> Option<Vec<u8>> {
    let content = read_zip_string(zip, names, html_path)?;
    let re = img_tag_re();
    let base_dir = dirname(html_path);
    for m in re.find_iter(&content) {
        let tag = m.as_str();
        let src = if tag.len() >= 4 && tag[..4].eq_ignore_ascii_case("<img") {
            attr_lenient(tag, "src")
        } else {
            attr_lenient(tag, "xlink:href").or_else(|| attr_lenient(tag, "href"))
        };
        let Some(src) = src else { continue; };
        let src = src.trim();
        if src.is_empty() || src.starts_with("data:") || src.starts_with("http://") || src.starts_with("https://") { continue; }
        let clean = src.split('#').next().unwrap_or(src).split('?').next().unwrap_or(src);
        let full = resolve(&base_dir, clean);
        if let Some(raw) = zip_image_bytes(zip, names, &full) {
            if crate::image::decode_bytes(&raw).is_some() { return Some(raw); }
        }
    }
    None
}

/// 是否正文 XHTML：优先看 media-type，缺失/写错时按扩展名兜底。
fn is_html_item(mt: &str, href: &str) -> bool {
    let mt = mt.trim().to_ascii_lowercase();
    if mt.contains("html") || mt.contains("x-oeb1-document") || mt.contains("dtbook") { return true; }
    if !(mt.is_empty() || mt.contains("xml")) { return false; }
    let path = href.split(|c| c == '?' || c == '#').next().unwrap_or(href).to_ascii_lowercase();
    path.ends_with(".xhtml") || path.ends_with(".html") || path.ends_with(".htm") || path.ends_with(".xht")
}


/// 判断 OPF 是否为固定版式（EPUB3 rendition:layout=pre-paginated / Apple fixed-layout / comic）。
fn is_fixed_layout(opf: &str) -> bool {
    let re_meta = Regex::new(r"(?is)<meta\b[^>]*>").unwrap();
    for m in re_meta.find_iter(opf) {
        let tag = m.as_str();
        let prop = attr(tag, "property").unwrap_or_default();
        let name = attr(tag, "name").unwrap_or_default();
        let content = attr(tag, "content").unwrap_or_default();
        if prop.eq_ignore_ascii_case("rendition:layout") {
            if content.eq_ignore_ascii_case("pre-paginated") { return true; }
            let rest = &opf[m.end()..];
            if let Some(pos) = rest.find("</meta>") {
                let inner = &rest[..pos];
                if !inner.contains('<') && inner.trim().eq_ignore_ascii_case("pre-paginated") { return true; }
            }
        }
        if name.eq_ignore_ascii_case("fixed-layout") && content.eq_ignore_ascii_case("true") { return true; }
        if name.eq_ignore_ascii_case("book-type") && content.eq_ignore_ascii_case("comic") { return true; }
    }
    let re_spine = Regex::new(r"(?is)<spine\b[^>]*>(.*?)</spine>").unwrap();
    if let Some(sp) = re_spine.captures(opf) {
        let re_ref = Regex::new(r"(?is)<itemref\b[^>]*>").unwrap();
        for m in re_ref.find_iter(&sp[1]) {
            if let Some(props) = attr(m.as_str(), "properties") {
                if props.split_whitespace().any(|p| p == "rendition:layout-pre-paginated") { return true; }
            }
        }
    }
    false
}

/// 仅读取图片头部的宽高（用于在多个候选图里挑出整页大图）。
fn image_dimensions(bytes: &[u8]) -> Option<(usize, usize)> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 { None } else { Some((w as usize, h as usize)) }
}

/// 页面上可见的“页码”文本（如 "3" / "第 3 页"）不视为正文，仍按整页图片处理。
fn is_page_folio(text: &str) -> bool {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() { return true; }
    if t.chars().count() > 12 { return false; }
    t.chars().all(|c| c.is_ascii_digit()
        || "-—–·.()（）第页之".contains(c)
        || "零一二三四五六七八九十百千".contains(c))
}

/// 提取 XHTML/SVG 里的 <img src> / <image xlink:href|href> 引用。
fn find_image_refs(html: &str) -> Vec<String> {
    let re = Regex::new(r"(?is)<(?:img|image)\b[^>]*>").unwrap();
    let mut out = Vec::new();
    for m in re.find_iter(html) {
        let tag = m.as_str();
        let src = if tag.len() >= 4 && tag[..4].eq_ignore_ascii_case("<img") {
            attr_lenient(tag, "src")
        } else {
            attr_lenient(tag, "xlink:href").or_else(|| attr_lenient(tag, "href"))
        };
        let Some(src) = src else { continue; };
        let src = src.trim();
        if src.is_empty() || src.starts_with("data:") || src.starts_with("http://") || src.starts_with("https://") { continue; }
        out.push(src.to_string());
    }
    out
}

/// 固定版式页有时用 CSS background-image 铺整页图。
fn find_css_images(html: &str) -> Vec<String> {
    let re = Regex::new(r#"(?is)url\(\s*['"]?([^'")]+)['"]?\s*\)"#).unwrap();
    let mut out = Vec::new();
    for c in re.captures_iter(html) {
        let s = c[1].trim();
        let low = s.to_ascii_lowercase();
        if s.is_empty() || s.starts_with("data:") || s.starts_with("http://") || s.starts_with("https://") { continue; }
        if [".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp"].iter().any(|e| low.ends_with(e)) {
            out.push(s.to_string());
        }
    }
    out
}

/// 从 SVG 里抽取 <text> 文本（仅用于没有位图的纯矢量页兜底）。
fn svg_text(svg: &str) -> String {
    let re = Regex::new(r"(?is)<text\b[^>]*>(.*?)</text\s*>").unwrap();
    let mut out: Vec<String> = Vec::new();
    for c in re.captures_iter(svg) {
        let t = plain_fragment(&c[1]);
        if !t.is_empty() { out.push(t); }
    }
    out.join("\n")
}

fn push_page_chapter(chapters: &mut Vec<Chapter>, title: &str, hash: &str, w: usize, h: usize, level: u8) {
    let title = title.trim();
    let title = if title.is_empty() { format!("第{}页", chapters.len() + 1) } else { title.to_string() };
    chapters.push(Chapter { title, text: crate::image::image_marker(hash, w, h), url: String::new(), level });
}

/// 把一张整页图片写入正文图片管线并追加一页章节；失败返回 false。
#[allow(clippy::too_many_arguments)]
fn push_page_image(
    zip: &mut ZipArchive<File>,
    names: &NameMap,
    full: &str,
    title: &str,
    chapters: &mut Vec<Chapter>,
    images: &mut ImageOut,
    seen: &mut crate::image::ImageSeen,
    cover: &mut Option<Vec<u8>>,
    level: u8,
) -> Result<bool, String> {
    push_page_image_depth(zip, names, full, title, chapters, images, seen, cover, 0, level)
}

#[allow(clippy::too_many_arguments)]
fn push_page_image_depth(
    zip: &mut ZipArchive<File>,
    names: &NameMap,
    full: &str,
    title: &str,
    chapters: &mut Vec<Chapter>,
    images: &mut ImageOut,
    seen: &mut crate::image::ImageSeen,
    cover: &mut Option<Vec<u8>>,
    depth: usize,
    level: u8,
) -> Result<bool, String> {
    if depth > 4 { return Ok(false); }
    // 外层是 SVG 包装页（<svg><image href="page.jpg"/></svg>）：继续找里面的位图
    if full.to_ascii_lowercase().ends_with(".svg") {
        if let Some(svg) = read_zip_string(zip, names, full) {
            for href in find_image_refs(&svg) {
                let img_full = resolve(&dirname(full), &href);
                if push_page_image_depth(zip, names, &img_full, title, chapters, images, seen, cover, depth + 1, level)? { return Ok(true); }
            }
        }
        return Ok(false);
    }
    let key = norm_zip_key(full);
    if let Some(cached) = seen.get(&key).cloned() {
        if let Some((hash, w, h)) = cached {
            push_page_chapter(chapters, title, &hash, w, h, level);
            return Ok(true);
        }
        return Ok(false);
    }
    let Some(bytes) = zip_image_bytes(zip, names, full) else {
        seen.insert(key, None);
        return Ok(false);
    };
    // 懒加载模式：只读图片头生成索引与标记，真正解码交给打开章节时按需完成
    if let ImageOut::Lazy(index) = images {
        let Some((ow, oh)) = crate::image::image_dims(&bytes) else {
            seen.insert(key, None);
            return Ok(false);
        };
        let (fw, fh) = legado_ipc::image::fit_dims(ow, oh, 1080, 1600);
        let hash = crate::image::body_image_hash(&key, bytes.len(), fw, fh);
        if cover.is_none() { *cover = Some(bytes); }
        seen.insert(key, Some((hash.clone(), fw, fh)));
        index.push((hash.clone(), full.to_string()));
        push_page_chapter(chapters, title, &hash, fw, fh, level);
        return Ok(true);
    }
    let Some((hash, w, h, data)) = crate::image::add_body_image(seen, key, &bytes) else {
        return Ok(false);
    };
    if cover.is_none() { *cover = Some(bytes); }
    if let Some(d) = data { images.emit(&hash, &d)?; }
    push_page_chapter(chapters, title, &hash, w, h, level);
    Ok(true)
}

/// 固定版式书里的一页：直接图片 / SVG / 包一层整页图片的 XHTML 按整页图片处理；
/// 有实质文字的页面退回可重排正文，避免丢字。
#[allow(clippy::too_many_arguments)]
fn fixed_page_chapter(
    zip: &mut ZipArchive<File>,
    names: &NameMap,
    base: &str,
    id: &str,
    manifest: &HashMap<String, (String, String, String)>,
    toc_for_file: &HashMap<String, Vec<TocEntry>>,
    chapters: &mut Vec<Chapter>,
    images: &mut ImageOut,
    seen: &mut crate::image::ImageSeen,
    cover: &mut Option<Vec<u8>>,
) -> Result<(), String> {
    let Some((href, mt, props)) = manifest.get(id) else { return Ok(()); };
    if props.split_whitespace().any(|p| p == "nav") { return Ok(()); }
    let full = resolve(base, href);
    let key = norm_zip_key(&full);
    let empty: Vec<TocEntry> = Vec::new();
    let entries = toc_for_file.get(&key).unwrap_or(&empty);
    let label = entries.first().map(|e| e.title.trim().to_string()).unwrap_or_default();
    let toc_level = entries.first().map(|e| e.level).unwrap_or(0);
    let dir = dirname(&full);
    if mt.starts_with("image/svg") {
        if let Some(svg) = read_zip_string(zip, names, &full) {
            for img_href in find_image_refs(&svg) {
                let img_full = resolve(&dir, &img_href);
                if push_page_image(zip, names, &img_full, &label, chapters, images, seen, cover, toc_level)? { return Ok(()); }
            }
            let txt = svg_text(&svg);
            if !txt.trim().is_empty() { push_chapter(chapters, label, txt, toc_level); }
        }
        return Ok(());
    }
    if mt.starts_with("image/") {
        push_page_image(zip, names, &full, &label, chapters, images, seen, cover, toc_level)?;
        return Ok(());
    }
    if !(mt.contains("html") || mt.contains("xml")) { return Ok(()); }
    let Some(content) = read_zip_string(zip, names, &full) else { return Ok(()); };
    let text = html_to_text(&content);
    let text_trim = text.trim();
    if text_trim.is_empty() || is_page_folio(text_trim) {
        let mut refs = find_image_refs(&content);
        if refs.is_empty() { refs = find_css_images(&content); }
        // 多个候选图时优先取面积最大的（排除出版社 logo 之类小图）
        let mut ranked: Vec<(usize, String)> = refs.into_iter().map(|href| {
            let img_full = resolve(&dir, &href);
            let area = zip_image_bytes(zip, names, &img_full)
                .and_then(|b| image_dimensions(&b))
                .map(|(w, h)| w.saturating_mul(h))
                .unwrap_or(0);
            (area, img_full)
        }).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, img_full) in ranked {
            if push_page_image(zip, names, &img_full, &label, chapters, images, seen, cover, toc_level)? { return Ok(()); }
        }
    }
    // 有文字或没找到可用页图：按可重排正文解析（保留文字与内嵌图片）
    let content = rewrite_images(&content, &dir, zip, names, images, seen)?;
    let mut tmp = Vec::new();
    chapters_from_html(&content, entries, &mut tmp);
    chapters.extend(tmp);
    Ok(())
}

/// 从 OPF 里找封面图片：properties="cover-image" > <meta name="cover"> > id/href 含 cover。
/// 旧式 EPUB 的封面常是一张 XHTML 封面页，此时取该页里的第一张图。
fn extract_cover(opf: &str, base: &str, manifest: &HashMap<String, (String, String, String)>, zip: &mut ZipArchive<File>, names: &NameMap) -> Option<Vec<u8>> {
    let mut candidates: Vec<String> = Vec::new();
    let mut page_candidates: Vec<String> = Vec::new();
    for (_, (href, mt, props)) in manifest.iter() {
        if mt.starts_with("image/") && props.split_whitespace().any(|p| p == "cover-image") {
            candidates.insert(0, resolve(base, href));
        }
    }
    for m in RE_META.find_iter(opf) {
        if attr(m.as_str(), "name").map(|v| v.eq_ignore_ascii_case("cover")).unwrap_or(false) {
            if let Some(id) = attr(m.as_str(), "content") {
                if let Some((href, mt, _)) = manifest.get(&id) {
                    if mt.starts_with("image/") { candidates.push(resolve(base, href)); }
                    else { page_candidates.push(resolve(base, href)); }
                }
            }
        }
    }
    let mut fallback: Vec<String> = Vec::new();
    for (id, (href, mt, _)) in manifest.iter() {
        let low_h = href.to_ascii_lowercase();
        let low_id = id.to_ascii_lowercase();
        if !(low_h.contains("cover") || low_id.contains("cover")) { continue; }
        if mt.starts_with("image/") { fallback.push(resolve(base, href)); }
        else if is_html_item(mt, href) { page_candidates.push(resolve(base, href)); }
    }
    candidates.extend(fallback);
    for m in RE_REFERENCE.find_iter(opf) {
        if attr(m.as_str(), "type").map(|v| v.eq_ignore_ascii_case("cover")).unwrap_or(false) {
            if let Some(href) = attr(m.as_str(), "href") {
                let full = resolve(base, &href);
                if let Some((_, (img_href, mt, _))) = manifest.iter().find(|(_, (h, _, _))| norm_zip_key(&resolve(base, h)) == norm_zip_key(&full)) {
                    if mt.starts_with("image/") { candidates.push(resolve(base, img_href)); }
                    else { page_candidates.push(full); }
                } else {
                    page_candidates.push(full);
                }
            }
        }
    }
    let mut tried: Vec<String> = Vec::new();
    for path in candidates {
        let key = norm_zip_key(&path);
        if tried.contains(&key) { continue; }
        tried.push(key);
        if let Some(bytes) = zip_image_bytes(zip, names, &path) {
            if crate::image::decode_bytes(&bytes).is_some() { return Some(bytes); }
        }
    }
    for page in page_candidates {
        let key = norm_zip_key(&page);
        if tried.contains(&key) { continue; }
        tried.push(key);
        if let Some(bytes) = first_image_of_html(zip, names, &page) { return Some(bytes); }
    }
    None
}

/// 首次需要封面时直接从 EPUB 提取（旧版导入的书没有 cover.bin 也能补齐真实封面）。
pub fn extract_cover_file(path: &std::path::Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut zip = ZipArchive::new(file).ok()?;
    let names = build_name_map(&mut zip);
    let opf_path = find_opf_path(&mut zip, &names)?;
    let opf = read_zip_string(&mut zip, &names, &opf_path)?;
    let base = dirname(&opf_path);
    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    for m in RE_ITEM.find_iter(&opf) {
        let tag = m.as_str();
        if let (Some(id), Some(href), Some(mt)) = (attr(tag, "id"), attr(tag, "href"), attr(tag, "media-type")) {
            let props = attr(tag, "properties").unwrap_or_default();
            manifest.insert(id, (href, mt, props));
        }
    }
    if let Some(cover) = extract_cover(&opf, &base, &manifest, &mut zip, &names) { return Some(cover); }
    // 无封面元数据的旧 EPUB：按 spine 顺序找第一张正文图，通常就是封面页
    if let Some(sp) = RE_SPINE_BODY.captures(&opf) {
        for m in RE_ITEMREF.find_iter(&sp[1]) {
            let Some(id) = attr(m.as_str(), "idref") else { continue; };
            let Some((href, mt, props)) = manifest.get(&id) else { continue; };
            if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav")) { continue; }
            if !is_html_item(mt, href) { continue; }
            if let Some(img) = first_image_of_html(&mut zip, &names, &resolve(&base, href)) { return Some(img); }
        }
    }
    None
}

/// 旧版导入的 EPUB 是否含封面以外的正文图片资源（决定首次打开是否需要重新解析升级）。
pub fn has_content_images(path: &std::path::Path) -> bool {
    let file = match File::open(path) { Ok(f) => f, Err(_) => return false };
    let mut zip = match ZipArchive::new(file) { Ok(z) => z, Err(_) => return false };
    let names = build_name_map(&mut zip);
    let Some(opf_path) = find_opf_path(&mut zip, &names) else { return false; };
    let Some(opf) = read_zip_string(&mut zip, &names, &opf_path) else { return false; };
    // 固定版式书一律重新解析升级（旧版只会把它当纯文本拆章）
    if is_fixed_layout(&opf) { return true; }
    // 直接统计 manifest 里的图片项：封面图之外只要还有图片，就值得升级一次
    let mut image_count = 0usize;
    for m in RE_ITEM.find_iter(&opf) {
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
    /// 目录层级（NCX navPoint 嵌套深度 / EPUB3 nav 嵌套 ol 深度，0 顶层）
    level: u8,
}

/// 在原始 HTML 中定位 fragment 对应的元素起点（id/name 属性所在标签的 '<'）
fn find_anchor(html: &str, fragment: &str) -> Option<usize> {
    let decoded = percent_encoding::percent_decode_str(fragment).decode_utf8_lossy();
    let frag = decoded.trim();
    if frag.is_empty() { return None; }
    for c in res().anchor_attr.captures_iter(html) {
        if c.get(1).map(|v| v.as_str()) != Some(frag) { continue; }
        let m = c.get(0)?;
        if let Some(lt) = html[..m.start()].rfind('<') {
            if !html[lt..m.start()].contains('>') { return Some(lt); }
        }
    }
    None
}

/// 同一份 XHTML 被目录拆成多个 fragment 章节时，按锚点位置切片（对应 Legado 的 fragment/chunk）
fn slice_by_fragments(html: &str, entries: &[TocEntry]) -> Option<Vec<(String, String, u8)>> {
    let mut found: Vec<(usize, String, u8)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let pos = if e.fragment.is_empty() {
            if i == 0 { Some(0) } else { None }
        } else {
            find_anchor(html, &e.fragment)
        };
        if let Some(p) = pos {
            if !found.iter().any(|(q, _, _)| *q == p) {
                found.push((p, e.title.clone(), e.level));
            }
        }
    }
    if found.len() < 2 { return None; }
    found.sort_by_key(|(p, _, _)| *p);
    let mut out = Vec::new();
    for k in 0..found.len() {
        // 第一个锚点之前若还有正文，并入第一节，避免丢失
        let start = if k == 0 { 0 } else { found[k].0 };
        let end = if k + 1 < found.len() { found[k + 1].0 } else { html.len() };
        if end <= start { continue; }
        let text = html_to_text(&html[start..end]);
        if text.trim().is_empty() { continue; }
        out.push((found[k].1.clone(), text, found[k].2));
    }
    if out.len() >= 2 { Some(out) } else { None }
}

/// 一份 XHTML 内出现多个“第X章/卷X”等标题元素时按标题元素切章（calibre 等合并文件）。
/// 标题不匹配中文/英文章节规则时（如纯英文标题、非编号章节名），退而按 h1~h3 标题元素切分。
fn split_by_heading_elements(html: &str) -> Option<Vec<(String, String, u8)>> {
    let mut strict: Vec<(usize, usize, String, u8)> = Vec::new();
    let mut any: Vec<(usize, usize, String, u8)> = Vec::new();
    for c in res().heading_elem.captures_iter(html) {
        let m = c.get(0).unwrap();
        let tag_level: u8 = c[1].parse().unwrap_or(6);
        let level = tag_level.saturating_sub(1).min(4);
        let inner = html_to_text(&c[2]).replace('\n', " ");
        let inner = inner.trim();
        if inner.is_empty() || inner.chars().count() > 60 { continue; }
        let overlaps = |list: &Vec<(usize, usize, String, u8)>| list.last().map(|(_, pe, _, _)| m.start() < *pe).unwrap_or(false);
        if tag_level <= 3 && !inner.contains('。') && !overlaps(&any) {
            any.push((m.start(), m.end(), inner.to_string(), level));
        }
        if crate::txt::heading_title_line(inner).is_none() { continue; }
        if overlaps(&strict) { continue; }
        strict.push((m.start(), m.end(), inner.to_string(), level));
    }
    let heads = if strict.len() >= 2 { strict } else if any.len() >= 2 { any } else { return None; };
    let mut out = Vec::new();
    for i in 0..heads.len() {
        let start = heads[i].0;
        let end = if i + 1 < heads.len() { heads[i + 1].0 } else { html.len() };
        let text = html_to_text(&html[start..end]);
        if !text.trim().is_empty() { out.push((heads[i].2.clone(), text, heads[i].3)); }
    }
    if out.len() >= 2 { Some(out) } else { None }
}

/// 去掉正文开头与章节标题重复的行（含“第1章”换行“天生风流种”这种拆分标题）
fn push_chapter(out: &mut Vec<Chapter>, title: String, text: String, level: u8) {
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
    out.push(Chapter { title, text: body, url: String::new(), level: level.min(4) });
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
            for (title, text, level) in chunks { push_chapter(out, title, text, level); }
            return;
        }
        if let Some(chunks) = split_by_heading_elements(html) {
            for (i, (htitle, text, heading_level)) in chunks.into_iter().enumerate() {
                let (title, level) = match entries.get(i) {
                    Some(ent) => {
                        let t = ent.title.trim().to_string();
                        (if t.is_empty() { htitle.clone() } else { t }, ent.level)
                    }
                    None => (htitle, heading_level),
                };
                push_chapter(out, title, text, level);
            }
            return;
        }
    }
    // 2) 单文件内塞了多章（无可用目录或目录未拆分）
    if let Some(chunks) = split_by_heading_elements(html) {
        for (htitle, text, level) in chunks {
            // 有目录时优先用目录条目的层级，标题规则切出的章节仍保留目录层级
            let toc_level = entries.first().map(|e| e.level).unwrap_or(level);
            push_chapter(out, htitle, text, toc_level);
        }
        return;
    }
    // 2b) 标题不在 <h1>~<h6> 里（如 <p>第1章 ...</p>）时，用纯文本标题行兜底切分
    // 先转一次纯文本，后续整份文件一章时直接复用，避免对同一份 XHTML 做两次完整转换
    let plain = html_to_text(html);
    let pieces = crate::txt::parse_heading_chapters(&plain, false);
    if pieces.len() >= 2 {
        for (i, ch) in pieces.into_iter().enumerate() {
            let (title, level) = match entries.get(i) {
                Some(ent) => {
                    let t = ent.title.trim().to_string();
                    (if t.is_empty() { ch.title.clone() } else { t }, ent.level)
                }
                None => (ch.title.clone(), ch.level),
            };
            push_chapter(out, title, ch.text, level);
        }
        return;
    }
    // 3) 整份文件一章：标题顺序参考 Legado pickChapterTitle（TOC > h1~h4 > <title>）
    let heading = first_heading(html);
    let text = plain;
    if text.trim().is_empty() { return; }
    let toc_title = entries.first().map(|e| e.title.trim().to_string()).unwrap_or_default();
    let toc_level = entries.first().map(|e| e.level).unwrap_or(0);
    let mut title = choose_title(toc_title, heading);
    if title.is_empty() { title = title_tag(html).unwrap_or_default(); }
    if title.is_empty() { title = format!("第{}节", out.len() + 1); }
    push_chapter(out, title, text, toc_level);
}

fn parse_ncx_entries(ncx: &str, ncx_path: &str) -> Vec<TocEntry> {
    // 只解析 <navMap> 里的目录项，避免把后面的 <pageList> 页码当成章节
    let lower = ncx.to_ascii_lowercase();
    let nav_src: &str = match (lower.find("<navmap"), lower.find("</navmap>")) {
        (Some(s), Some(e)) if e > s => &ncx[s..e],
        _ => ncx,
    };
    let ncx_base = dirname(ncx_path);
    // 按 <navPoint 切段：嵌套 navPoint 的正则非贪婪匹配会截断，分段后每段只含自己的 label 与 content
    let starts: Vec<usize> = RE_NAVPOINT.find_iter(nav_src).map(|m| m.start()).collect();
    let nav_lower = nav_src.to_ascii_lowercase();
    let mut out = Vec::new();
    for (i, &s) in starts.iter().enumerate() {
        let e = starts.get(i + 1).copied().unwrap_or(nav_src.len());
        let seg = &nav_src[s..e];
        let Some(c) = RE_NAV_CONTENT.captures(seg) else { continue; };
        let title = RE_NAVLABEL.captures(seg).map(|c| plain_fragment(&c[1])).unwrap_or_default();
        if title.is_empty() { continue; }
        let href = decode_attr_entities(&c[1]);
        let (full, fragment) = resolve_toc(&ncx_base, &href);
        if full.is_empty() { continue; }
        // 当前 navPoint 之前尚未闭合的 <navPoint> 数就是层级深度
        let prefix = &nav_lower[..s.min(nav_lower.len())];
        let opens = prefix.matches("<navpoint").count();
        let closes = prefix.matches("</navpoint").count();
        let level = opens.saturating_sub(closes).min(4) as u8;
        out.push(TocEntry { title, full, fragment, level });
    }
    out
}

fn parse_nav_entries(nav: &str, nav_path: &str) -> Vec<TocEntry> {
    let nav_base = dirname(nav_path);
    // 优先只取 epub:type="toc" / role="doc-toc" 的 <nav>，避免把 landmarks、page-list 当目录
    let mut source: &str = nav;
    for m in RE_NAV_BLOCK.find_iter(nav) {
        let block = m.as_str();
        let open_end = block.find('>').map(|i| i + 1).unwrap_or(block.len());
        let open = &block[..open_end];
        let kind = attr_lenient(open, "epub:type").unwrap_or_default().to_ascii_lowercase();
        let role = attr(open, "role").unwrap_or_default().to_ascii_lowercase();
        if kind.split_whitespace().any(|v| v == "toc") || role == "doc-toc" {
            source = block;
            break;
        }
    }
    let source_lower = source.to_ascii_lowercase();
    let mut out = Vec::new();
    for c in RE_NAV_A.captures_iter(source) {
        let inner = &c[2];
        let mut title = plain_fragment(inner);
        if title.is_empty() {
            // 标题只有图片时取 aria-label / title / img alt
            let whole = c.get(0).map(|m| m.as_str()).unwrap_or("");
            let label = attr(whole, "aria-label")
                .or_else(|| attr(whole, "title"))
                .or_else(|| RE_NAV_ALT.captures(inner).map(|m| decode_attr_entities(&m[1])))
                .unwrap_or_default();
            title = plain_fragment(&label);
        }
        if title.is_empty() { continue; }
        let href = decode_attr_entities(&c[1]);
        let (full, fragment) = resolve_toc(&nav_base, &href);
        if full.is_empty() { continue; }
        // 当前链接前尚未闭合的 <ol>/<ul> 数减根层即层级深度
        let pos = c.get(0).map(|m| m.start()).unwrap_or(0);
        let prefix = &source_lower[..pos.min(source_lower.len())];
        let opens = prefix.matches("<ol").count() + prefix.matches("<ul").count();
        let closes = prefix.matches("</ol").count() + prefix.matches("</ul").count();
        let level = opens.saturating_sub(closes).saturating_sub(1).min(4) as u8;
        out.push(TocEntry { title, full, fragment, level });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn add_spine_file(
    full: &str,
    entries: &[TocEntry],
    zip: &mut ZipArchive<File>,
    names: &NameMap,
    chapters: &mut Vec<Chapter>,
    images: &mut ImageOut,
    seen: &mut crate::image::ImageSeen,
    read_paths: &mut std::collections::HashSet<String>,
) -> Result<(), String> {
    let Some(content) = read_zip_string(zip, names, full) else { return Ok(()); };
    read_paths.insert(norm_zip_key(full));
    let content = rewrite_images(&content, &dirname(full), zip, names, images, seen)?;
    chapters_from_html(&content, entries, chapters);
    Ok(())
}

/// 解析 EPUB，正文图片收进返回值（测试 / 小书用）。
pub fn parse_epub(path: &std::path::Path) -> Result<ParsedEpub, String> {
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut parsed = {
        let mut out = ImageOut::Collect(&mut images);
        parse_epub_core(path, &mut out)?
    };
    parsed.images = images;
    Ok(parsed)
}

/// 解析 EPUB，正文图片逐张交给 sink（hash, YDR1 raw）立即写出，不把整本图片留在内存。
/// 返回的 ParsedEpub.images 为空；sink 返回 Err 时整个解析中止并返回该错误。
pub fn parse_epub_streaming(
    path: &std::path::Path,
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<ParsedEpub, String> {
    let mut out = ImageOut::Stream(sink);
    parse_epub_core(path, &mut out)
}

/// 懒加载解析：只建目录/正文/图片索引（image_index: hash -> zip 路径），不解码正文图片。
/// 真正解码在打开章节时由 extract_epub_images 按需完成。
pub fn parse_epub_lazy(path: &std::path::Path) -> Result<ParsedEpub, String> {
    let mut index: Vec<(String, String)> = Vec::new();
    let mut parsed = {
        let mut out = ImageOut::Lazy(&mut index);
        parse_epub_core(path, &mut out)?
    };
    parsed.image_index = index;
    Ok(parsed)
}

/// 按 images.idx 索引从 EPUB 解码指定图片，逐张交给 sink(hash, YDR1 raw)。
/// 返回成功写出的 hash 列表；单张缺失/损坏跳过，不影响其它图片。
pub fn extract_epub_images(
    path: &std::path::Path,
    targets: &[(String, String)],
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    if targets.is_empty() { return Ok(Vec::new()); }
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let names = build_name_map(&mut zip);
    let mut seen: crate::image::ImageSeen = HashMap::new();
    let mut done: Vec<String> = Vec::new();
    for (hash, zip_path) in targets {
        if hash.is_empty() || hash.contains('/') || hash.contains('\\') { continue; }
        let Some(raw) = zip_image_bytes(&mut zip, &names, zip_path) else { continue; };
        let key = norm_zip_key(zip_path);
        let Some((got_hash, _w, _h, data)) = crate::image::add_body_image(&mut seen, key, &raw) else { continue; };
        // 源文件被改过时 hash 会与正文标记不一致：不写出，避免占位图对不上
        if got_hash != *hash { continue; }
        if let Some(d) = data { sink(&got_hash, &d)?; done.push(got_hash); }
    }
    Ok(done)
}

fn parse_epub_core(path: &std::path::Path, images: &mut ImageOut) -> Result<ParsedEpub, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let names = build_name_map(&mut zip);
    // 只允许字体混淆算法的 encryption.xml；其余按受 DRM 加密处理，给出明确提示
    if let Some(enc) = read_zip_string(&mut zip, &names, "META-INF/encryption.xml") {
        if has_drm_encryption(&enc) {
            return Err("该 EPUB 受 DRM 加密保护，暂不支持".to_string());
        }
    }
    let opf_path = find_opf_path(&mut zip, &names).ok_or("缺少 META-INF/container.xml 且未找到 OPF 文件")?;
    let opf = read_zip_string(&mut zip, &names, &opf_path).ok_or("cannot read OPF")?;
    let base = dirname(&opf_path);

    let mut title = String::new();
    for c in RE_DC_TITLE.captures_iter(&opf) {
        let t = plain_fragment(&c[1]);
        if !t.is_empty() { title = t; break; }
    }
    let mut authors: Vec<String> = Vec::new();
    for c in RE_DC_CREATOR.captures_iter(&opf) {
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
    let mut manifest_order: Vec<(String, String, String, String)> = Vec::new();
    for m in RE_ITEM.find_iter(&opf) {
        let tag = m.as_str();
        if let (Some(id), Some(href), Some(mt)) = (attr(tag, "id"), attr(tag, "href"), attr(tag, "media-type")) {
            let props = attr(tag, "properties").unwrap_or_default();
            manifest.insert(id.clone(), (href.clone(), mt.clone(), props.clone()));
            manifest_order.push((id, href, mt, props));
        }
    }
    let mut cover = extract_cover(&opf, &base, &manifest, &mut zip, &names);

    // spine 阅读顺序与 spine@toc
    struct SpineItem { id: String, props: String }
    let mut spine_items: Vec<SpineItem> = Vec::new();
    let mut spine_toc: Option<String> = None;
    if let Some(m) = RE_SPINE.find(&opf) { spine_toc = attr(m.as_str(), "toc"); }
    if let Some(sp) = RE_SPINE_BODY.captures(&opf) {
        for m in RE_ITEMREF.find_iter(&sp[1]) {
            let tag = m.as_str();
            if let Some(id) = attr(tag, "idref") {
                spine_items.push(SpineItem { id, props: attr(tag, "properties").unwrap_or_default() });
            }
        }
    }
    // 固定版式判定：OPF 元数据声明，或整条 spine 全是图片（无声明漫画书）
    let all_spine_images = !spine_items.is_empty() && spine_items.iter().all(|s| {
        manifest.get(&s.id).map(|(_, mt, _)| mt.starts_with("image/")).unwrap_or(false)
    });
    let fixed_global = is_fixed_layout(&opf) || all_spine_images;

    // 目录：优先 EPUB3 nav，退回 NCX（manifest → spine@toc → 包内 *.ncx）
    let mut nav_path: Option<String> = None;
    let mut ncx_path: Option<String> = None;
    for (_, (href, mt, props)) in manifest.iter() {
        if mt.to_ascii_lowercase().contains("ncx") { ncx_path = Some(resolve(&base, href)); }
        if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav")) { nav_path = Some(resolve(&base, href)); }
    }
    if nav_path.is_none() {
        // 有些 EPUB3 漏写 properties="nav"，按常见文件名兜底
        if let Some((_, (href, _, _))) = manifest.iter().find(|(_, (h, mt, _))| {
            is_html_item(mt, h) && {
                let low = h.to_ascii_lowercase();
                low.ends_with("nav.xhtml") || low.ends_with("nav.html") || low == "toc.xhtml"
            }
        }) {
            nav_path = Some(resolve(&base, href));
        }
    }
    if ncx_path.is_none() {
        if let Some(id) = &spine_toc {
            if let Some((href, _, _)) = manifest.get(id) { ncx_path = Some(resolve(&base, href)); }
        }
    }
    if ncx_path.is_none() {
        let mut ncxs: Vec<String> = names.values().filter(|n| n.to_ascii_lowercase().ends_with(".ncx")).cloned().collect();
        ncxs.sort_by_key(|n| n.len());
        ncx_path = ncxs.into_iter().next();
    }
    let mut toc_entries: Vec<TocEntry> = Vec::new();
    if let Some(p) = &nav_path {
        if let Some(nav) = read_zip_string(&mut zip, &names, p) {
            toc_entries = parse_nav_entries(&nav, p);
        }
    }
    if toc_entries.is_empty() {
        if let Some(p) = &ncx_path {
            if let Some(ncx) = read_zip_string(&mut zip, &names, p) {
                toc_entries = parse_ncx_entries(&ncx, p);
            }
        }
    }
    let mut toc_for_file: HashMap<String, Vec<TocEntry>> = HashMap::new();
    for e in &toc_entries {
        if e.full.is_empty() { continue; }
        toc_for_file.entry(norm_zip_key(&e.full)).or_default().push(e.clone());
    }

    let mut chapters: Vec<Chapter> = Vec::new();
    let mut seen_images: crate::image::ImageSeen = HashMap::new();
    let mut read_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
    let empty: Vec<TocEntry> = Vec::new();
    for item in &spine_items {
        let Some((href, mt, props)) = manifest.get(&item.id) else { continue; };
        if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav")) { continue; }
        let full = resolve(&base, href);
        let key = norm_zip_key(&full);
        if read_paths.contains(&key) { continue; }
        let words: Vec<&str> = item.props.split_whitespace().collect();
        let item_reflow = words.iter().any(|p| *p == "rendition:layout-reflowable");
        let item_fixed = words.iter().any(|p| *p == "rendition:layout-pre-paginated");
        let fixed_item = if item_reflow { false } else if item_fixed { true } else { fixed_global };
        if fixed_item {
            fixed_page_chapter(&mut zip, &names, &base, &item.id, &manifest, &toc_for_file,
                &mut chapters, images, &mut seen_images, &mut cover)?;
            read_paths.insert(key);
            continue;
        }
        if !is_html_item(mt, href) { continue; }
        let entries = toc_for_file.get(&key).map(|v| v.as_slice()).unwrap_or(&empty);
        add_spine_file(&full, entries, &mut zip, &names, &mut chapters, images, &mut seen_images, &mut read_paths)?;
    }
    // spine 缺失/损坏，或目录指向了没进 spine 的章节文件：按 manifest 顺序补齐
    let spine_missing = chapters.is_empty();
    for (_, href, mt, props) in &manifest_order {
        if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav")) { continue; }
        if !is_html_item(mt, href) { continue; }
        let full = resolve(&base, href);
        let key = norm_zip_key(&full);
        if read_paths.contains(&key) { continue; }
        let toc = toc_for_file.get(&key);
        if spine_missing || toc.is_some() {
            let entries = toc.map(|v| v.as_slice()).unwrap_or(&empty);
            add_spine_file(&full, entries, &mut zip, &names, &mut chapters, images, &mut seen_images, &mut read_paths)?;
        }
    }
    // 封面兜底：无封面元数据时按 spine 顺序取第一张正文图（通常首页就是封面图）
    if cover.is_none() {
        for item in &spine_items {
            let Some((href, mt, props)) = manifest.get(&item.id) else { continue; };
            if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav")) { continue; }
            if !is_html_item(mt, href) { continue; }
            if let Some(img) = first_image_of_html(&mut zip, &names, &resolve(&base, href)) {
                cover = Some(img);
                break;
            }
        }
    }
    if chapters.is_empty() { return Err("未找到可读的 EPUB 章节".to_string()); }
    Ok(ParsedEpub { title, author, chapters, images: Vec::new(), image_index: Vec::new(), cover })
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
            TocEntry { title: "第1章 起步".into(), full: "a.xhtml".into(), fragment: "c1".into(), level: 0 },
            TocEntry { title: "第2章 继续".into(), full: "a.xhtml".into(), fragment: "c2".into(), level: 0 },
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


    fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        use image::ImageEncoder as _;
        let px = vec![210u8; (w * h) as usize];
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&px, w, h, image::ExtendedColorType::L8)
            .unwrap();
        out
    }

    fn write_fixed_epub(path: &std::path::Path) {
        use std::io::Write as _;
        use zip::write::FileOptions;
        let file = File::create(path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let stored = FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zw.start_file("mimetype", stored).unwrap();
        zw.write_all(b"application/epub+zip").unwrap();
        zw.start_file("META-INF/container.xml", deflated).unwrap();
        zw.write_all(br#"<container version="1.0"><rootfiles><rootfile full-path="OPS/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
        zw.start_file("OPS/package.opf", deflated).unwrap();
        zw.write_all(r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>固定版式测试</dc:title><dc:creator>作者</dc:creator>
<meta property="rendition:layout">pre-paginated</meta>
</metadata>
<manifest>
<item id="p1" href="Text/p1.xhtml" media-type="application/xhtml+xml"/>
<item id="p1img" href="img/p1.png" media-type="image/png"/>
<item id="p2" href="img/p2.png" media-type="image/png"/>
<item id="p3" href="Text/p3.xhtml" media-type="application/xhtml+xml"/>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
</manifest>
<spine>
<itemref idref="p1"/><itemref idref="p2"/><itemref idref="p3" properties="rendition:layout-reflowable"/>
</spine>
</package>"#.as_bytes()).unwrap();
        zw.start_file("OPS/nav.xhtml", deflated).unwrap();
        zw.write_all(r#"<html><body><nav epub:type="toc"><ol>
<li><a href="Text/p1.xhtml">封面</a></li>
<li><a href="img/p2.png">第二页</a></li>
<li><a href="Text/p3.xhtml">附页</a></li>
</ol></nav></body></html>"#.as_bytes()).unwrap();
        zw.start_file("OPS/Text/p1.xhtml", deflated).unwrap();
        zw.write_all(br#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>p1</title></head><body><svg xmlns="http://www.w3.org/2000/svg"><image xlink:href="../img/p1.png"/></svg></body></html>"#).unwrap();
        zw.start_file("OPS/Text/p3.xhtml", deflated).unwrap();
        zw.write_all(r#"<html><body><h1>附页</h1><p>这里是正文内容。</p></body></html>"#.as_bytes()).unwrap();
        zw.start_file("OPS/img/p1.png", deflated).unwrap();
        zw.write_all(&tiny_png(3, 4)).unwrap();
        zw.start_file("OPS/img/p2.png", deflated).unwrap();
        zw.write_all(&tiny_png(5, 7)).unwrap();
        zw.finish().unwrap();
    }

    #[test]
    fn fixed_layout_meta_variants() {
        assert!(is_fixed_layout(r#"<metadata><meta property="rendition:layout">pre-paginated</meta></metadata>"#));
        assert!(is_fixed_layout(r#"<metadata><meta name="fixed-layout" content="true"/></metadata>"#));
        assert!(is_fixed_layout(r#"<metadata><meta name="book-type" content="comic"/></metadata>"#));
        assert!(is_fixed_layout(r#"<spine><itemref idref="a" properties="rendition:layout-pre-paginated"/></spine>"#));
        assert!(!is_fixed_layout(r#"<metadata><meta property="rendition:layout">reflowable</meta></metadata><spine><itemref idref="a"/></spine>"#));
    }

    #[test]
    fn fixed_layout_epub_pages_become_image_chapters() {
        let dir = std::env::temp_dir().join(format!("legado-fixed-epub-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("fixed.epub");
        write_fixed_epub(&path);
        let parsed = parse_epub(&path).unwrap();
        assert_eq!(parsed.title, "固定版式测试");
        assert_eq!(parsed.chapters.len(), 3, "{:?}", parsed.chapters.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(parsed.chapters[0].title, "封面");
        let m0 = crate::image::parse_marker(parsed.chapters[0].text.trim()).expect("page marker");
        assert_eq!((m0.w, m0.h), (3, 4));
        assert_eq!(parsed.chapters[1].title, "第二页");
        let m1 = crate::image::parse_marker(parsed.chapters[1].text.trim()).expect("page marker");
        assert_eq!((m1.w, m1.h), (5, 7));
        assert_eq!(parsed.chapters[2].title, "附页");
        assert!(parsed.chapters[2].text.contains("这里是正文内容"), "actual={}", parsed.chapters[2].text);
        assert_eq!(parsed.images.len(), 2, "page images: {:?}", parsed.images.iter().map(|(h, b)| (h, b.len())).collect::<Vec<_>>());
        assert!(parsed.images.iter().any(|(h, _)| h == m0.hash));
        assert!(parsed.images.iter().any(|(h, _)| h == m1.hash));
        assert!(parsed.cover.is_some());
        assert!(has_content_images(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn choose_title_prefers_fuller_heading() {
        assert_eq!(choose_title("第1章".to_string(), Some("第1章 天生风流种".to_string())), "第1章 天生风流种");
        assert_eq!(choose_title("第2章 继续".to_string(), Some("第2章".to_string())), "第2章 继续");
        assert_eq!(choose_title("".to_string(), Some("第3章".to_string())), "第3章");
    }

    fn write_test_epub(tag: &str, files: &[(&str, Vec<u8>)]) -> std::path::PathBuf {
        use std::io::Write as _;
        let path = std::env::temp_dir().join(format!("legado-parse-epub-{}-{}.epub", tag, std::process::id()));
        let cursor = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(cursor);
        let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(data).unwrap();
        }
        let cursor = z.finish().unwrap();
        std::fs::write(&path, cursor.into_inner()).unwrap();
        path
    }

    #[test]
    fn epub_without_container_uses_nav_cover_page_and_case_insensitive_names() {
        let png = crate::image::encode_png(&crate::image::GrayImage::new(4, 4, vec![120; 16])).unwrap();
        let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title id = "t">My &amp; Book</dc:title>
  <dc:creator>Author &amp; Co</dc:creator>
 </metadata>
 <manifest>
  <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
  <item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
  <item id="cov" href="text/cover.xhtml" media-type="application/xhtml+xml"/>
  <item id="pic" href="images/pic.png" media-type="image/png"/>
 </manifest>
 <spine>
  <itemref idref = "cov"/>
  <itemref idref="c1"/>
  <itemref idref="c2"/>
 </spine>
 <guide><reference type="cover" href="text/cover.xhtml"/></guide>
</package>"#;
        let nav = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><nav epub:type="landmarks"><ol><li><a href="../text/cover.xhtml">Landmark</a></li></ol></nav><nav epub:type="toc"><ol><li><a href="text/ch1.xhtml">Start &amp; Go</a></li><li><a href="text/ch2.xhtml">Second</a></li></ol></nav></body></html>"#;
        let cover = r#"<html><body><div><img src="../IMAGES/PIC.PNG"/></div></body></html>"#;
        let ch1 = r#"<html><body><h1>Chapter One</h1><p>Hello &amp; world.</p><p><img src="../images/pic.png"/></p></body></html>"#;
        let ch2 = r#"<html><body><h1>Second Heading</h1><p>Body two.</p></body></html>"#;
        let path = write_test_epub("messy", &[
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/nav.xhtml", nav.as_bytes().to_vec()),
            ("OEBPS/text/cover.xhtml", cover.as_bytes().to_vec()),
            ("OEBPS/Text/ch1.xhtml", ch1.as_bytes().to_vec()),
            ("OEBPS/TEXT/CH2.XHTML", ch2.as_bytes().to_vec()),
            ("OEBPS/Images/PIC.PNG", png.clone()),
        ]);
        let parsed = parse_epub(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(parsed.title, "My & Book");
        assert_eq!(parsed.author, "Author & Co");
        let titles: Vec<&str> = parsed.chapters.iter().map(|c| c.title.as_str()).collect();
        assert!(titles.contains(&"Start & Go"), "titles={:?}", titles);
        assert!(titles.contains(&"Second Heading"), "titles={:?}", titles);
        assert!(!titles.contains(&"Landmark"), "titles={:?}", titles);
        assert!(parsed.cover.is_some());
        assert_eq!(parsed.images.len(), 1, "images={}", parsed.images.len());
        assert!(parsed.chapters.iter().any(|c| c.text.contains(crate::image::IMG_MARK_START)));
    }

    #[test]
    fn epub_drm_is_reported_and_font_obfuscation_allowed() {
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>B</dc:title></metadata><manifest><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#;
        let ch = "<html><body><h1>第一章</h1><p>正文。</p></body></html>";
        let enc_drm = r#"<encryption><EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/></encryption>"#;
        let enc_font = r#"<encryption><EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/></encryption>"#;
        let path = write_test_epub("drm", &[
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("META-INF/encryption.xml", enc_drm.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/c1.xhtml", ch.as_bytes().to_vec()),
        ]);
        let err = parse_epub(&path).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert!(err.contains("DRM"), "err={}", err);
        let path2 = write_test_epub("fontobf", &[
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("META-INF/encryption.xml", enc_font.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/c1.xhtml", ch.as_bytes().to_vec()),
        ]);
        assert!(parse_epub(&path2).is_ok());
        let _ = std::fs::remove_file(&path2);
    }

    #[test]
    fn epub_missing_spine_reads_manifest_order() {
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>S</dc:title></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/></manifest></package>"#;
        let a = "<html><body><h1>第一章 甲</h1><p>一。</p></body></html>";
        let b = "<html><body><h1>第二章 乙</h1><p>二。</p></body></html>";
        let path = write_test_epub("nospine", &[
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/a.xhtml", a.as_bytes().to_vec()),
            ("OEBPS/b.xhtml", b.as_bytes().to_vec()),
        ]);
        let parsed = parse_epub(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(parsed.chapters.len(), 2, "{:?}", parsed.chapters.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(parsed.chapters[0].title, "第一章 甲");
        assert_eq!(parsed.chapters[1].title, "第二章 乙");
    }

    #[test]
    fn epub_repeated_image_reference_keeps_marker_and_dedupes() {
        // 像《极品公子》这样每章页眉都引用同一张 logo：缓存命中后每章仍要有图片标记，图片只存一份
        let png = crate::image::encode_png(&crate::image::GrayImage::new(4, 4, vec![90; 16])).unwrap();
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>L</dc:title></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/><item id="p" href="images/logo.png" media-type="image/png"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#;
        let a = r#"<html><body><h1>第一章 甲</h1><p><img src="images/logo.png"/></p><p>一。</p></body></html>"#;
        let b = r#"<html><body><h1>第二章 乙</h1><p><img src="images/logo.png"/></p><p>二。</p></body></html>"#;
        let path = write_test_epub("repeated-img", &[
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/a.xhtml", a.as_bytes().to_vec()),
            ("OEBPS/b.xhtml", b.as_bytes().to_vec()),
            ("OEBPS/images/logo.png", png),
        ]);
        let parsed = parse_epub(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(parsed.chapters.len(), 2, "{:?}", parsed.chapters.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert_eq!(parsed.images.len(), 1, "images={}", parsed.images.len());
        for ch in &parsed.chapters {
            assert!(ch.text.contains(crate::image::IMG_MARK_START), "chapter {} 缺少图片标记: {}", ch.title, ch.text);
        }
    }

    #[test]
    fn epub_streaming_emits_images_to_sink() {
        let png = crate::image::encode_png(&crate::image::GrayImage::new(4, 4, vec![77; 16])).unwrap();
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Stream</dc:title></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/><item id="p" href="images/pic.png" media-type="image/png"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#;
        let a = r#"<html><body><h1>第一章 甲</h1><p><img src="images/pic.png"/></p><p>一。</p></body></html>"#;
        let b = r#"<html><body><h1>第二章 乙</h1><p><img src="images/pic.png"/></p><p>二。</p></body></html>"#;
        let files = [
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/a.xhtml", a.as_bytes().to_vec()),
            ("OEBPS/b.xhtml", b.as_bytes().to_vec()),
            ("OEBPS/images/pic.png", png),
        ];
        let path = write_test_epub("stream-img", &files);
        let mut got: Vec<(String, usize)> = Vec::new();
        let mut sink = |hash: &str, raw: &[u8]| -> Result<(), String> { got.push((hash.to_string(), raw.len())); Ok(()) };
        let parsed = parse_epub_streaming(&path, &mut sink).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(parsed.images.is_empty(), "流式解析不应把图片留在内存");
        assert_eq!(got.len(), 1, "同一张图跨章只应输出一次: {:?}", got);
        assert_eq!(got[0].0.len(), 16);
        assert!(got[0].1 > 12, "应输出 YDR1 头 + 像素: {}", got[0].1);
        assert_eq!(parsed.chapters.len(), 2);
        for ch in &parsed.chapters {
            assert!(ch.text.contains(crate::image::IMG_MARK_START), "chapter {} 缺少图片标记", ch.title);
        }
        // sink 失败要中止整个解析，不能静默丢图
        let path2 = write_test_epub("stream-img-err", &files);
        let mut bad = |_h: &str, _raw: &[u8]| -> Result<(), String> { Err("disk full".to_string()) };
        let err = parse_epub_streaming(&path2, &mut bad).unwrap_err();
        let _ = std::fs::remove_file(&path2);
        assert!(err.contains("disk full"), "err={}", err);
    }

    #[test]
    fn epub_lazy_parse_indexes_and_extracts_images_on_demand() {
        // 懒加载导入只读图片头建索引（hash -> zip 路径），打开章节时再按索引解码，可复现同样 hash
        let png = crate::image::encode_png(&crate::image::GrayImage::new(8, 6, vec![50; 48])).unwrap();
        let container = r#"<?xml version="1.0"?><container version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Lazy</dc:title></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="b" href="b.xhtml" media-type="application/xhtml+xml"/><item id="p" href="images/pic.png" media-type="image/png"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#;
        let a = r#"<html><body><h1>第一章 甲</h1><p><img src="images/pic.png"/></p><p>一。</p></body></html>"#;
        let b = r#"<html><body><h1>第二章 乙</h1><p><img src="images/pic.png"/></p><p>二。</p></body></html>"#;
        let path = write_test_epub("lazy-img", &[
            ("META-INF/container.xml", container.as_bytes().to_vec()),
            ("OEBPS/content.opf", opf.as_bytes().to_vec()),
            ("OEBPS/a.xhtml", a.as_bytes().to_vec()),
            ("OEBPS/b.xhtml", b.as_bytes().to_vec()),
            ("OEBPS/images/pic.png", png.clone()),
        ]);
        let parsed = parse_epub_lazy(&path).unwrap();
        assert!(parsed.images.is_empty(), "懒加载不应把图片 decoded 进内存");
        assert_eq!(parsed.image_index.len(), 1, "同一张图跨章只索引一次: {:?}", parsed.image_index);
        let (hash, zip_path) = &parsed.image_index[0];
        assert_eq!(hash.len(), 16);
        assert_eq!(zip_path, "OEBPS/images/pic.png");
        assert_eq!(*hash, crate::image::body_image_hash(&zip_path.to_lowercase(), png.len(), 8, 6));
        for ch in &parsed.chapters {
            let found = ch.text.lines().filter_map(crate::image::parse_marker)
                .any(|m| m.hash == hash && m.w == 8 && m.h == 6);
            assert!(found, "chapter {} 缺少 (hash,8,6) 图片标记: {}", ch.title, ch.text);
        }
        let mut got: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sink = |h: &str, raw: &[u8]| -> Result<(), String> { got.push((h.to_string(), raw.to_vec())); Ok(()) };
        let done = extract_epub_images(&path, &parsed.image_index, &mut sink).unwrap();
        assert_eq!(done, vec![hash.clone()]);
        let img = crate::image::GrayImage::decode_raw(&got[0].1).unwrap();
        assert_eq!((img.w, img.h), (8, 6));
        // hash 与索引不一致（源文件被替换）时不写出
        let wrong = vec![("0000000000000000".to_string(), zip_path.clone())];
        let mut noop = |_h: &str, _raw: &[u8]| -> Result<(), String> { Ok(()) };
        assert!(extract_epub_images(&path, &wrong, &mut noop).unwrap().is_empty());
        let mut bad = |_h: &str, _raw: &[u8]| -> Result<(), String> { Err("disk full".to_string()) };
        assert!(extract_epub_images(&path, &parsed.image_index, &mut bad).unwrap_err().contains("disk full"));
        let _ = std::fs::remove_file(&path);
        // 只读头算出的尺寸必须和真实解码缩放一致（大图走缩放分支）
        let big = crate::image::GrayImage::new(1200, 100, vec![128; 120_000]);
        let r = big.resize_fit(1080, 1600);
        assert_eq!((r.w, r.h), legado_ipc::image::fit_dims(1200, 100, 1080, 1600));
    }
}
