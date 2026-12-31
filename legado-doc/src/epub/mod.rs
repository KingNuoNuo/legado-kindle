//! EPUB container/package layer for fixed-layout (pre-paginated) books.
//! Independent of legado-parse::epub: ZIP + roxmltree parsing, metadata, spine,
//! NAV/NCX outline and page frame detection.

pub mod fonts;
pub mod render;
pub mod script;

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use zip::ZipArchive;
use crate::api::{
    DocError, DocLayout, LinkTarget, OpenOptions, Outline, PageImage, PageInfo, RenderRequest,
    Result, MAX_DOC_BYTES,
};
use fonts::Fonts;

const MAX_RESOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CACHE_BYTES: usize = 24 * 1024 * 1024;
const DEFAULT_PAGE_W: f32 = 600.0;
const DEFAULT_PAGE_H: f32 = 800.0;

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    pub language: String,
    pub identifier: String,
}

#[derive(Clone, Debug)]
pub struct ManifestItem {
    pub id: String,
    pub href: String,
    pub media_type: String,
    pub properties: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind { Xhtml, Svg, Image }

#[derive(Clone, Debug)]
pub struct SpinePage {
    pub index: usize,
    pub path: String,
    pub media_type: String,
    pub kind: PageKind,
    pub frame_w: f32,
    pub frame_h: f32,
}

pub struct ResourceCache {
    map: HashMap<String, Arc<Vec<u8>>>,
    total: usize,
}

impl ResourceCache {
    fn new() -> Self { Self { map: HashMap::new(), total: 0 } }
    fn get(&mut self, key: &str) -> Option<Arc<Vec<u8>>> { self.map.get(key).cloned() }
    fn insert(&mut self, key: String, data: Arc<Vec<u8>>) {
        let len = data.len();
        if len > 2 * 1024 * 1024 || len > MAX_CACHE_BYTES { return; }
        while self.total + len > MAX_CACHE_BYTES {
            if let Some((k, _)) = self.map.iter().next().map(|(k, v)| (k.clone(), v.len())) {
                if let Some(old) = self.map.remove(&k) { self.total = self.total.saturating_sub(old.len()); }
            } else { break; }
        }
        self.total += len;
        self.map.insert(key, data);
    }
}

pub struct EpubDocument {
    pub meta: Metadata,
    pub pages: Vec<SpinePage>,
    pub outline: Vec<Outline>,
    pub fixed_layout: bool,
    pub byte_len: usize,
    zip: Mutex<ZipArchive<Cursor<Vec<u8>>>>,
    names: HashMap<String, String>,
    cache: Mutex<ResourceCache>,
    pub fonts: Mutex<Option<Fonts>>,
    font_dir: Option<PathBuf>,
    embedded_fonts: Vec<Vec<u8>>,
    page_index: HashMap<String, usize>,
    pub reflow_cache: Mutex<Vec<(usize, u64, Arc<crate::layout::ReflowChapter>)>>,
}

impl std::fmt::Debug for EpubDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EpubDocument")
            .field("title", &self.meta.title)
            .field("pages", &self.pages.len())
            .field("fixed_layout", &self.fixed_layout)
            .finish()
    }
}

pub fn norm_key(path: &str) -> String {
    let mut out = String::new();
    for seg in path.replace('\\', "/").split('/') {
        if seg.is_empty() || seg == "." { continue; }
        out.push('/');
        out.push_str(seg);
    }
    let trimmed = out.trim_start_matches('/').to_ascii_lowercase();
    trimmed
}

pub fn dirname(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => String::new(),
    }
}

pub fn resolve_href(base_dir: &str, href: &str) -> String {
    let raw = href.split('#').next().unwrap_or(href);
    let raw = raw.split('?').next().unwrap_or(raw);
    let decoded = percent_encoding::percent_decode_str(raw).decode_utf8_lossy().to_string();
    let decoded = decoded.replace('\\', "/");
    let combined = if decoded.starts_with('/') {
        decoded.trim_start_matches('/').to_string()
    } else if base_dir.is_empty() {
        decoded
    } else {
        format!("{}/{}", base_dir.trim_end_matches('/'), decoded)
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => { parts.pop(); }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn build_name_map(zip: &mut ZipArchive<Cursor<Vec<u8>>>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for i in 0..zip.len() {
        if let Ok(f) = zip.by_index(i) {
            map.entry(norm_key(f.name())).or_insert_with(|| f.name().to_string());
        }
    }
    map
}

fn read_zip_entry(zip: &mut ZipArchive<Cursor<Vec<u8>>>, names: &HashMap<String, String>, path: &str) -> Option<Vec<u8>> {
    let key = norm_key(path);
    let real = names.get(&key)?;
    let f = zip.by_name(real).ok()?;
    if f.size() > MAX_RESOURCE_BYTES { return None; }
    let mut out = Vec::with_capacity(f.size().min(1024 * 1024) as usize);
    let mut limited = f.take(MAX_RESOURCE_BYTES + 1);
    if limited.read_to_end(&mut out).is_err() || out.len() as u64 > MAX_RESOURCE_BYTES { return None; }
    Some(out)
}

fn read_text(zip: &mut ZipArchive<Cursor<Vec<u8>>>, names: &HashMap<String, String>, path: &str) -> Option<String> {
    let bytes = read_zip_entry(zip, names, path)?;
    Some(String::from_utf8_lossy(&bytes).to_string())
}

fn parse_viewport_meta(content: &str) -> Option<(f32, f32)> {
    let low = content.to_ascii_lowercase();
    let mut width: Option<f32> = None;
    let mut height: Option<f32> = None;
    for part in low.split(|c: char| matches!(c, ',' | ';')) {
        let p = part.trim();
        if let Some(v) = p.strip_prefix("width") {
            let v = v.trim().trim_start_matches('=').trim_start_matches(':').trim();
            if let Some(n) = parse_first_num(v) { width = Some(n); }
        } else if let Some(v) = p.strip_prefix("height") {
            let v = v.trim().trim_start_matches('=').trim_start_matches(':').trim();
            if let Some(n) = parse_first_num(v) { height = Some(n); }
        }
    }
    if let (Some(w), Some(h)) = (width, height) {
        if w >= 1.0 && h >= 1.0 { return Some((w, h)); }
    }
    // fallback: "600x800" / "600 800"
    let nums: Vec<f32> = low.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .filter(|v| *v >= 16.0 && *v <= 20000.0)
        .collect();
    if nums.len() >= 2 { return Some((nums[0], nums[1])); }
    None
}

fn parse_first_num(s: &str) -> Option<f32> {
    let num: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    num.parse::<f32>().ok()
}

fn scan_xhtml_viewport(content: &str) -> Option<(f32, f32)> {
    let low = content.to_ascii_lowercase();
    let mut idx = 0usize;
    while let Some(pos) = low[idx..].find("<meta") {
        let start = idx + pos;
        let end = low[start..].find('>').map(|e| start + e).unwrap_or(low.len());
        let tag = &low[start..end];
        if tag.contains("viewport") {
            if let Some(cpos) = tag.find("content=") {
                let rest = &tag[cpos + 8..];
                let quote = rest.chars().next()?;
                if quote == '"' || quote == '\'' {
                    if let Some(qend) = rest[1..].find(quote) {
                        if let Some(frame) = parse_viewport_meta(&rest[1..1 + qend]) {
                            return Some(frame);
                        }
                    }
                }
            }
        }
        idx = end + 1;
        if idx >= low.len() { break; }
    }
    None
}

fn svg_frame(content: &str) -> Option<(f32, f32)> {
    let doc = roxmltree::Document::parse(content).ok()?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("svg") { return None; }
    let num = |name: &str| -> Option<f32> {
        let v = root.attributes().find(|a| a.name().eq_ignore_ascii_case(name))?.value().trim();
        parse_first_num(v)
    };
    let (w, h) = (num("width"), num("height"));
    if let (Some(w), Some(h)) = (w, h) {
        if w > 0.0 && h > 0.0 { return Some((w, h)); }
    }
    if let Some(vb) = root.attributes().find(|a| a.name().eq_ignore_ascii_case("viewbox")).map(|a| a.value()) {
        let nums: Vec<f32> = vb.split(|c: char| c.is_ascii_whitespace() || c == ',').filter_map(|s| s.parse::<f32>().ok()).collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 { return Some((nums[2], nums[3])); }
    }
    None
}

fn parse_container(xml: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    for node in doc.descendants() {
        if node.is_element() && node.tag_name().name().eq_ignore_ascii_case("rootfile") {
            if let Some(p) = node.attributes().find(|a| a.name().eq_ignore_ascii_case("full-path")).map(|a| a.value()) {
                return Some(p.to_string());
            }
        }
    }
    None
}

struct OpfData {
    meta: Metadata,
    manifest: HashMap<String, ManifestItem>,
    spine: Vec<(String, String, bool)>, // idref, properties, linear
    fixed_layout: bool,
    viewport: Option<(f32, f32)>,
    toc_id: Option<String>,
}

fn node_text(node: roxmltree::Node<'_, '_>) -> String {
    node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>()
}

fn parse_opf(opf: &str) -> Result<OpfData> {
    let doc = roxmltree::Document::parse(opf).map_err(|_| DocError::InvalidFormat("invalid OPF XML"))?;
    let mut data = OpfData {
        meta: Metadata::default(),
        manifest: HashMap::new(),
        spine: Vec::new(),
        fixed_layout: false,
        viewport: None,
        toc_id: None,
    };
    for node in doc.descendants() {
        if !node.is_element() { continue; }
        let name = node.tag_name().name().to_ascii_lowercase();
        match name.as_str() {
            "title" if data.meta.title.is_empty() => {
                data.meta.title = node_text(node).trim().to_string();
            }
            "creator" => {
                let t = node_text(node).trim().to_string();
                if !t.is_empty() { data.meta.authors.push(t); }
            }
            "language" if data.meta.language.is_empty() => {
                data.meta.language = node_text(node).trim().to_string();
            }
            "identifier" if data.meta.identifier.is_empty() => {
                data.meta.identifier = node_text(node).trim().to_string();
            }
            "meta" => {
                let attr = |n: &str| node.attributes().find(|a| a.name().eq_ignore_ascii_case(n)).map(|a| a.value().trim().to_string()).unwrap_or_default();
                let prop = attr("property");
                let mname = attr("name");
                let content = attr("content");
                let text = node_text(node).trim().to_string();
                let value = if !content.is_empty() { content.clone() } else { text.clone() };
                if prop.eq_ignore_ascii_case("rendition:layout") && value.eq_ignore_ascii_case("pre-paginated") {
                    data.fixed_layout = true;
                }
                if mname.eq_ignore_ascii_case("rendition:layout") && value.eq_ignore_ascii_case("pre-paginated") {
                    data.fixed_layout = true;
                }
                if (mname.eq_ignore_ascii_case("fixed-layout") || prop.eq_ignore_ascii_case("fixed-layout"))
                    && value.eq_ignore_ascii_case("true") {
                    data.fixed_layout = true;
                }
                if prop.eq_ignore_ascii_case("rendition:viewport") || mname.eq_ignore_ascii_case("rendition:viewport")
                    || mname.eq_ignore_ascii_case("viewport") {
                    if let Some(frame) = parse_viewport_meta(&value) { data.viewport = Some(frame); }
                }
                if mname.eq_ignore_ascii_case("original-resolution") {
                    if let Some(frame) = parse_viewport_meta(&value) { data.viewport = Some(frame); }
                }
            }
            "item" => {
                let attr = |n: &str| node.attributes().find(|a| a.name().eq_ignore_ascii_case(n)).map(|a| a.value().to_string()).unwrap_or_default();
                let id = attr("id");
                let href = attr("href");
                let media_type = attr("media-type");
                let properties = attr("properties");
                if !id.is_empty() && !href.is_empty() {
                    data.manifest.insert(id.clone(), ManifestItem { id, href, media_type, properties });
                }
            }
            "spine" => {
                if let Some(toc) = node.attributes().find(|a| a.name().eq_ignore_ascii_case("toc")).map(|a| a.value().to_string()) {
                    data.toc_id = Some(toc);
                }
            }
            "itemref" => {
                let attr = |n: &str| node.attributes().find(|a| a.name().eq_ignore_ascii_case(n)).map(|a| a.value().to_string()).unwrap_or_default();
                let idref = attr("idref");
                let props = attr("properties");
                let linear = !attr("linear").eq_ignore_ascii_case("no");
                if props.split_whitespace().any(|p| p.eq_ignore_ascii_case("rendition:layout-pre-paginated")) {
                    data.fixed_layout = true;
                }
                if !idref.is_empty() { data.spine.push((idref, props, linear)); }
            }
            _ => {}
        }
    }
    Ok(data)
}

fn parse_nav_tree(node: roxmltree::Node<'_, '_>, base_dir: &str, pages: &HashMap<String, usize>, depth: usize) -> Vec<Outline> {
    if depth > 16 { return Vec::new(); }
    let mut out = Vec::new();
    for child in node.children().filter(|n| n.is_element()) {
        if !child.tag_name().name().eq_ignore_ascii_case("li") { continue; }
        let mut link_href = String::new();
        let mut title = String::new();
        let mut nested: Vec<Outline> = Vec::new();
        for sub in child.children().filter(|n| n.is_element()) {
            let n = sub.tag_name().name().to_ascii_lowercase();
            if n == "a" {
                if let Some(h) = sub.attributes().find(|a| a.name().eq_ignore_ascii_case("href")) { link_href = h.value().to_string(); }
                title = node_text(sub).trim().to_string();
            } else if n == "ol" || n == "ul" {
                nested.extend(parse_nav_tree(sub, base_dir, pages, depth + 1));
            }
        }
        let page = if link_href.is_empty() { None } else {
            let full = resolve_href(base_dir, &link_href);
            pages.get(&norm_key(&full)).copied()
        };
        if !title.is_empty() || !nested.is_empty() {
            out.push(Outline { title, page, children: nested });
        }
    }
    out
}

fn parse_ncx_tree(node: roxmltree::Node<'_, '_>, base_dir: &str, pages: &HashMap<String, usize>, depth: usize) -> Vec<Outline> {
    if depth > 16 { return Vec::new(); }
    let mut out = Vec::new();
    for child in node.children().filter(|n| n.is_element()) {
        if !child.tag_name().name().eq_ignore_ascii_case("navpoint") { continue; }
        let mut title = String::new();
        let mut src = String::new();
        for sub in child.children().filter(|n| n.is_element()) {
            if sub.tag_name().name().eq_ignore_ascii_case("navlabel") {
                title = node_text(sub).trim().to_string();
            } else if sub.tag_name().name().eq_ignore_ascii_case("content") {
                if let Some(s) = sub.attributes().find(|a| a.name().eq_ignore_ascii_case("src")) { src = s.value().to_string(); }
            }
        }
        let nested = parse_ncx_tree(child, base_dir, pages, depth + 1);
        let page = if src.is_empty() { None } else {
            let full = resolve_href(base_dir, &src);
            pages.get(&norm_key(&full)).copied()
        };
        out.push(Outline { title, page, children: nested });
    }
    out
}

impl EpubDocument {
    pub fn open(data: Vec<u8>, options: &OpenOptions) -> Result<Self> {
        if data.len() > MAX_DOC_BYTES {
            return Err(DocError::Limit("document size"));
        }
        if !data.starts_with(b"PK\x03\x04") {
            return Err(DocError::InvalidFormat("not a zip container"));
        }
        let byte_len = data.len();
        let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|_| DocError::InvalidFormat("invalid zip container"))?;
        let names = build_name_map(&mut zip);
        let container_xml = read_text(&mut zip, &names, "META-INF/container.xml")
            .ok_or(DocError::InvalidFormat("missing container.xml"))?;
        let opf_path = parse_container(&container_xml).ok_or(DocError::InvalidFormat("missing OPF rootfile"))?;
        let opf_path = resolve_href("", &opf_path);
        let opf_base = dirname(&opf_path);
        let opf_text = read_text(&mut zip, &names, &opf_path).ok_or(DocError::InvalidFormat("missing OPF"))?;
        let parsed = parse_opf(&opf_text)?;
        let fixed_layout = parsed.fixed_layout;
        let default_frame = parsed.viewport.unwrap_or((DEFAULT_PAGE_W, DEFAULT_PAGE_H));

        // Resolve manifest paths.
        let mut manifest: HashMap<String, ManifestItem> = HashMap::new();
        for (id, item) in parsed.manifest {
            manifest.insert(id, ManifestItem {
                id: item.id,
                href: resolve_href(&opf_base, &item.href),
                media_type: item.media_type,
                properties: item.properties,
            });
        }

        // Build pages from spine.
        let mut pages: Vec<SpinePage> = Vec::new();
        let mut page_index: HashMap<String, usize> = HashMap::new();
        for (idref, _props, _linear) in &parsed.spine {
            let Some(item) = manifest.get(idref) else { continue; };
            let low_mt = item.media_type.to_ascii_lowercase();
            let low_path = item.href.to_ascii_lowercase();
            let kind = if low_mt.contains("image/svg") || low_path.ends_with(".svg") {
                PageKind::Svg
            } else if low_mt.starts_with("image/") || low_path.ends_with(".jpg") || low_path.ends_with(".jpeg")
                || low_path.ends_with(".png") || low_path.ends_with(".gif") || low_path.ends_with(".webp") || low_path.ends_with(".bmp") {
                PageKind::Image
            } else {
                PageKind::Xhtml
            };
            let mut frame = default_frame;
            match kind {
                PageKind::Xhtml => {
                    if let Some(text) = read_text(&mut zip, &names, &item.href) {
                        if let Some(vf) = scan_xhtml_viewport(&text) { frame = vf; }
                    }
                }
                PageKind::Svg => {
                    if let Some(text) = read_text(&mut zip, &names, &item.href) {
                        if let Some(sf) = svg_frame(&text) { frame = sf; }
                    }
                }
                PageKind::Image => {}
            }
            let idx = pages.len();
            page_index.insert(norm_key(&item.href), idx);
            pages.push(SpinePage {
                index: idx,
                path: item.href.clone(),
                media_type: item.media_type.clone(),
                kind,
                frame_w: frame.0.max(1.0),
                frame_h: frame.1.max(1.0),
            });
        }

        // Outline: NAV first, then NCX.
        let mut outline: Vec<Outline> = Vec::new();
        if let Some(nav_item) = manifest.values().find(|m| m.properties.split_whitespace().any(|p| p.eq_ignore_ascii_case("nav"))) {
            if let Some(nav_text) = read_text(&mut zip, &names, &nav_item.href) {
                if let Ok(doc) = roxmltree::Document::parse(&nav_text) {
                    let base = dirname(&nav_item.href);
                    let navs: Vec<roxmltree::Node<'_, '_>> = doc.descendants().filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("nav")).collect();
                    let toc_nav = navs.iter().find(|n| n.attributes().any(|a| a.name().eq_ignore_ascii_case("type") && a.value().to_ascii_lowercase().contains("toc")));
                    let chosen = toc_nav.or_else(|| navs.first());
                    if let Some(nav) = chosen {
                        for child in nav.children().filter(|n| n.is_element()) {
                            if child.tag_name().name().eq_ignore_ascii_case("ol") || child.tag_name().name().eq_ignore_ascii_case("ul") {
                                outline.extend(parse_nav_tree(child, &base, &page_index, 0));
                            }
                        }
                    }
                }
            }
        }
        if outline.is_empty() {
            let ncx_item = parsed.toc_id.as_ref().and_then(|id| manifest.get(id))
                .or_else(|| manifest.values().find(|m| m.media_type.to_ascii_lowercase().contains("dtbncx")));
            if let Some(ncx) = ncx_item {
                if let Some(ncx_text) = read_text(&mut zip, &names, &ncx.href) {
                    if let Ok(doc) = roxmltree::Document::parse(&ncx_text) {
                        let base = dirname(&ncx.href);
                        if let Some(navmap) = doc.descendants().find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("navmap")) {
                            outline.extend(parse_ncx_tree(navmap, &base, &page_index, 0));
                        }
                    }
                }
            }
        }

        // For reflowable books, outline page indices are converted from spine index to reflow chapter index.
        if !fixed_layout {
            let mut spine_to_ch = HashMap::new();
            let mut ch = 0usize;
            for p in &pages {
                if p.kind == PageKind::Xhtml { spine_to_ch.insert(p.index, ch); ch += 1; }
            }
            fn remap_outline(items: &mut Vec<Outline>, map: &HashMap<usize, usize>) {
                for it in items.iter_mut() {
                    if let Some(p) = it.page { it.page = map.get(&p).copied(); }
                    remap_outline(&mut it.children, map);
                }
            }
            remap_outline(&mut outline, &spine_to_ch);
        }

        // Embedded fonts (bounded).
        let mut embedded: Vec<Vec<u8>> = Vec::new();
        let mut font_total = 0usize;
        for item in manifest.values() {
            let low_mt = item.media_type.to_ascii_lowercase();
            let low_path = item.href.to_ascii_lowercase();
            if low_mt.starts_with("font/") || low_path.ends_with(".ttf") || low_path.ends_with(".otf") || low_path.ends_with(".ttc") {
                if let Some(bytes) = read_zip_entry(&mut zip, &names, &item.href) {
                    if bytes.len() <= 16 * 1024 * 1024 && font_total + bytes.len() <= 32 * 1024 * 1024 {
                        font_total += bytes.len();
                        embedded.push(bytes);
                    }
                }
            }
        }
        let font_dir = options.font_dir.clone();

        Ok(Self {
            meta: parsed.meta,
            pages,
            outline,
            fixed_layout,
            byte_len,
            zip: Mutex::new(zip),
            names,
            cache: Mutex::new(ResourceCache::new()),
            fonts: Mutex::new(None),
            font_dir,
            embedded_fonts: embedded,
            page_index,
            reflow_cache: Mutex::new(Vec::new()),
        })
    }

    pub fn layout(&self) -> DocLayout {
        if self.fixed_layout { DocLayout::Fixed } else { DocLayout::Reflowable }
    }

    pub fn page_count(&self) -> usize {
        if self.fixed_layout { self.pages.len() } else { 0 }
    }

    pub fn font_dir(&self) -> Option<&Path> { self.font_dir.as_deref() }
    pub fn embedded_fonts(&self) -> &[Vec<u8>] { &self.embedded_fonts }

    pub fn reflow_chapter_count(&self) -> usize {
        if self.fixed_layout { return 0; }
        self.pages.iter().filter(|p| p.kind == PageKind::Xhtml).count()
    }

    pub fn reflow_chapter_page(&self, chapter: usize) -> Option<&SpinePage> {
        if self.fixed_layout { return None; }
        self.pages.iter().filter(|p| p.kind == PageKind::Xhtml).nth(chapter)
    }

    pub fn reflow_chapter_path(&self, chapter: usize) -> Option<&str> {
        self.reflow_chapter_page(chapter).map(|p| p.path.as_str())
    }
    pub fn reflow_chapter_spine_index(&self, chapter: usize) -> Option<usize> {
        self.reflow_chapter_page(chapter).map(|p| p.index)
    }

    pub fn page_info(&self, index: usize) -> Result<PageInfo> {
        if !self.fixed_layout { return Err(DocError::Unsupported("reflowable epub requires reflow api")); }
        let p = self.pages.get(index).ok_or(DocError::PageOutOfRange(index))?;
        Ok(PageInfo { index, width_pt: p.frame_w, height_pt: p.frame_h, label: None })
    }

    pub fn read_resource(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        let key = norm_key(path);
        if let Ok(mut cache) = self.cache.lock() {
            if let Some(data) = cache.get(&key) { return Some(data); }
        }
        let bytes = {
            let mut zip = self.zip.lock().ok()?;
            read_zip_entry(&mut zip, &self.names, path)?
        };
        let arc = Arc::new(bytes);
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, arc.clone());
        }
        Some(arc)
    }

    pub fn page_path(&self, index: usize) -> Option<&str> {
        self.pages.get(index).map(|p| p.path.as_str())
    }

    pub fn resolve_page_ref(&self, current_path: &str, href: &str) -> Option<LinkTarget> {
        let href = href.trim();
        if href.is_empty() { return None; }
        let low = href.to_ascii_lowercase();
        if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("mailto:") {
            return Some(LinkTarget::Uri(href.to_string()));
        }
        if let Some(frag) = href.strip_prefix('#') {
            return Some(LinkTarget::Anchor(frag.to_string()));
        }
        let clean = href.split('#').next().unwrap_or(href);
        let frag = href.split('#').nth(1).map(|s| s.to_string());
        let base = dirname(current_path);
        let target = resolve_href(&base, clean);
        let key = norm_key(&target);
        if let Some(idx) = self.page_index.get(&key) {
            if frag.is_some() && Some(*idx) == self.page_index.get(&norm_key(current_path)).copied() {
                return Some(LinkTarget::Anchor(frag.unwrap_or_default()));
            }
            return Some(LinkTarget::Page(*idx));
        }
        None
    }

    pub fn resolve_resource(&self, current_path: &str, href: &str) -> Option<String> {
        let href = href.trim();
        if href.is_empty() || href.starts_with("data:") || href.starts_with("http://") || href.starts_with("https://") { return None; }
        let clean = href.split('#').next().unwrap_or(href).split('?').next().unwrap_or(href);
        let base = dirname(current_path);
        Some(resolve_href(&base, clean))
    }

    pub fn render_page(&self, request: &RenderRequest) -> Result<PageImage> {
        if !self.fixed_layout {
            return Err(DocError::Unsupported("reflowable epub requires reflow api"));
        }
        render::render_fixed_page(self, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_and_href_parsing() {
        assert_eq!(parse_viewport_meta("width=600, height=800"), Some((600.0, 800.0)));
        assert_eq!(parse_viewport_meta("width=480;height=640;initial-scale=1"), Some((480.0, 640.0)));
        assert_eq!(parse_viewport_meta("600x800"), Some((600.0, 800.0)));
        assert_eq!(parse_viewport_meta("600 800"), Some((600.0, 800.0)));
        assert_eq!(resolve_href("OEBPS/text", "../images/a%20b.png"), "OEBPS/images/a b.png");
        assert_eq!(norm_key("OEBPS\\Text\\A.xhtml"), "oebps/text/a.xhtml");
    }

    #[test]
    fn opf_fixed_layout_spine_manifest_outline() {
        let opf = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="uid">urn:test</dc:identifier>
  <dc:title>固定版式测试书</dc:title>
  <dc:creator>作者甲</dc:creator>
  <dc:language>zh-CN</dc:language>
  <meta property="rendition:layout">pre-paginated</meta>
  <meta property="rendition:viewport">600 800</meta>
 </metadata>
 <manifest>
  <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  <item id="p1" href="text/p1.xhtml" media-type="application/xhtml+xml"/>
  <item id="p2" href="text/p2.svg" media-type="image/svg+xml"/>
  <item id="img" href="images/x.png" media-type="image/png"/>
  <item id="font" href="fonts/f.ttf" media-type="font/ttf"/>
 </manifest>
 <spine toc="ncx"><itemref idref="p1"/><itemref idref="p2"/></spine>
</package>"#;
        let data = parse_opf(opf).expect("opf");
        assert!(data.fixed_layout);
        assert_eq!(data.viewport, Some((600.0, 800.0)));
        assert_eq!(data.meta.title, "固定版式测试书");
        assert_eq!(data.meta.authors, vec!["作者甲".to_string()]);
        assert_eq!(data.meta.language, "zh-CN");
        assert_eq!(data.spine.len(), 2);
        assert_eq!(data.manifest.len(), 5);
        assert_eq!(data.manifest.get("p2").unwrap().media_type, "image/svg+xml");
        let bad = parse_opf("<not-xml");
        assert!(bad.is_err());
        assert!(bad.err().unwrap().to_string().is_ascii());
    }

    #[test]
    fn nav_tree_outline_pages() {
        let nav = r#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
<nav epub:type="toc"><ol>
<li><a href="text/p1.xhtml">第一章</a></li>
<li><a href="text/p2.svg#top">第二章</a><ol><li><a href="text/p1.xhtml#s1">小节</a></li></ol></li>
</ol></nav></body></html>"#;
        let doc = roxmltree::Document::parse(nav).unwrap();
        let mut pages = HashMap::new();
        pages.insert("oebps/text/p1.xhtml".to_string(), 0usize);
        pages.insert("oebps/text/p2.svg".to_string(), 1usize);
        let nav_node = doc.descendants().find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("nav")).unwrap();
        let ol = nav_node.children().find(|n| n.is_element()).unwrap();
        let outline = parse_nav_tree(ol, "oebps", &pages, 0);
        assert_eq!(outline.len(), 2);
        assert_eq!(outline[0].page, Some(0));
        assert_eq!(outline[1].page, Some(1));
        assert_eq!(outline[1].children.len(), 1);
        assert_eq!(outline[1].children[0].title, "小节");
    }
}
