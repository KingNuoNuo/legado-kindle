//! PDF backend: hayro 0.10 (pure Rust) rasterization + text/link/outline layer.
//! All failures are mapped to the crate-wide ASCII `DocError` surface.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use hayro::hayro_interpret::font::{FontData, FontQuery, GlyphRun};
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image as PdfImage,
    ImageDrawProps, InterpreterCache, InterpreterSettings, RenderContent, SoftMask,
};
use hayro::hayro_syntax::object::{
    Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Rect as PdfRect, String as PdfString,
};
use hayro::hayro_syntax::Pdf;
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use crate::api::{
    DocError, Fit, GrayImage, Link, LinkTarget, Metadata, OpenOptions, Outline, PageImage,
    PageInfo, PdfImageBlock, RectF, RenderRequest, Result, TextRun, MAX_DOC_BYTES, MAX_PAGE_PIXELS, MAX_RENDER_SIDE,
};

const MAX_PDF_PAGES: usize = 20_000;

pub struct PdfDocument {
    pdf: Pdf,
    settings: InterpreterSettings,
    outline: Vec<Outline>,
    meta: Metadata,
    page_refs: HashMap<ObjectIdentifier, usize>,
    named_dests: HashMap<Vec<u8>, usize>,
}

impl std::fmt::Debug for PdfDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfDocument")
            .field("pages", &self.pdf.pages().len())
            .finish()
    }
}

fn decode_pdf_text(bytes: &[u8]) -> String {
    fn utf16(data: &[u8], be: bool) -> String {
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    }
    let s = if bytes.starts_with(&[0xFE, 0xFF]) {
        utf16(&bytes[2..], true)
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        utf16(&bytes[2..], false)
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.to_string()
    } else {
        let mut out = String::with_capacity(bytes.len());
        for &b in bytes {
            let ch = match b {
                0x18 => '˘', 0x19 => 'ˇ', 0x1A => 'ˆ', 0x1B => '˙', 0x1C => '˝', 0x1D => '˛', 0x1E => '˚', 0x1F => '˜',
                0x80 => '•', 0x81 => '†', 0x82 => '‡', 0x83 => '…', 0x84 => '—', 0x85 => '–', 0x86 => 'ƒ', 0x87 => '⁄',
                0x88 => '‹', 0x89 => '›', 0x8A => '−', 0x8B => '‰', 0x8C => '„', 0x8D => '“', 0x8E => '”', 0x8F => '‘',
                0x90 => '’', 0x91 => '‚', 0x92 => '™', 0x93 => 'ﬁ', 0x94 => 'ﬂ', 0x95 => 'Ł', 0x96 => 'Œ', 0x97 => 'Š',
                0x98 => 'Ÿ', 0x99 => 'Ž', 0x9A => 'ı', 0x9B => 'ł', 0x9C => 'œ', 0x9D => 'š', 0x9E => 'ž', 0xA0 => '€',
                _ => b as char,
            };
            if !ch.is_control() { out.push(ch); }
        }
        out
    };
    s.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string()
}

fn resolve_font_path(options: &OpenOptions) -> Option<PathBuf> {
    if let Some(p) = &options.font_file {
        if p.is_file() { return Some(p.clone()); }
    }
    if let Ok(p) = std::env::var("LEGADO_PDF_FONT") {
        let pb = PathBuf::from(p);
        if pb.is_file() { return Some(pb); }
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(dir) = &options.font_dir {
        cands.push(dir.join("pdf-font.ttf"));
        cands.push(dir.join("ui-font.ttf"));
        cands.push(dir.join("assets").join("pdf-font.ttf"));
        cands.push(dir.join("assets").join("ui-font.ttf"));
        if let Some(parent) = dir.parent() {
            cands.push(parent.join("assets").join("pdf-font.ttf"));
            cands.push(parent.join("assets").join("ui-font.ttf"));
        }
    }
    cands.push(PathBuf::from("/usr/java/lib/fonts/STSongMedium.ttf"));
    cands.push(PathBuf::from("/usr/java/lib/fonts/STHeitiMedium.ttf"));
    cands.into_iter().find(|p| p.is_file())
}

fn build_settings(cjk: Option<(FontData, u32)>) -> InterpreterSettings {
    InterpreterSettings {
        font_resolver: Arc::new(move |query| match query {
            FontQuery::Standard(s) => Some(s.get_font_data()),
            FontQuery::Fallback(f) => {
                if let Some((data, idx)) = &cjk {
                    return Some((data.clone(), *idx));
                }
                let sf = f.pick_standard_font();
                Some(sf.get_font_data())
            }
        }),
        ..Default::default()
    }
}

fn dest_key_bytes<'a>(v: MaybeRef<Object<'a>>, xref: &'a hayro::hayro_syntax::xref::XRef) -> Option<Vec<u8>> {
    match v {
        MaybeRef::Ref(r) => {
            let id: ObjectIdentifier = r.into();
            if let Some(s) = xref.get::<PdfString>(id) { Some(s.as_bytes().to_vec()) }
            else { xref.get::<Name>(id).map(|n| n.as_ref().to_vec()) }
        }
        MaybeRef::NotRef(obj) => match obj {
            Object::String(s) => Some(s.as_bytes().to_vec()),
            Object::Name(n) => Some(n.as_ref().to_vec()),
            _ => None,
        },
    }
}

fn dest_page_from_array(
    arr: &Array<'_>,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
) -> Option<usize> {
    match arr.raw_iter().next()? {
        MaybeRef::Ref(r) => page_refs.get(&ObjectIdentifier::new(r.obj_number, r.gen_number)).copied(),
        MaybeRef::NotRef(obj) => match obj {
            Object::Number(n) => {
                let i = n.as_i64();
                if i >= 0 && i < 100_000 { Some(i as usize) } else { None }
            }
            Object::Dict(d) => d.obj_id().and_then(|id| page_refs.get(&id).copied()),
            Object::Name(n) => named.get(n.as_ref()).copied(),
            Object::String(s) => named.get(s.as_bytes()).copied(),
            _ => None,
        },
    }
}

fn dest_from_dict(
    dict: &Dict<'_>,
    key: &[u8],
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
    depth: usize,
) -> Option<usize> {
    if depth > 8 { return None; }
    if let Some(arr) = dict.get::<Array>(key) {
        return dest_page_from_array(&arr, page_refs, named);
    }
    if let Some(name) = dict.get::<Name>(key) {
        return named.get(name.as_ref()).copied();
    }
    if let Some(s) = dict.get::<PdfString>(key) {
        return named.get(s.as_bytes()).copied();
    }
    if let Some(inner) = dict.get::<Dict>(key) {
        if let Some(p) = dest_from_dict(&inner, b"D", xref, page_refs, named, depth + 1) { return Some(p); }
        if let Some(p) = dest_from_dict(&inner, b"Dest", xref, page_refs, named, depth + 1) { return Some(p); }
    }
    None
}

fn dest_value_page(
    v: MaybeRef<Object<'_>>,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
    depth: usize,
) -> Option<usize> {
    if depth > 8 { return None; }
    match v {
        MaybeRef::Ref(r) => {
            let id: ObjectIdentifier = r.into();
            if let Some(arr) = xref.get::<Array>(id) {
                return dest_page_from_array(&arr, page_refs, named);
            }
            if let Some(d) = xref.get::<Dict>(id) {
                return dest_from_dict(&d, b"D", xref, page_refs, named, depth + 1)
                    .or_else(|| dest_from_dict(&d, b"Dest", xref, page_refs, named, depth + 1));
            }
            if let Some(s) = xref.get::<PdfString>(id) {
                return named.get(s.as_bytes()).copied();
            }
            xref.get::<Name>(id).and_then(|n| named.get(n.as_ref()).copied())
        }
        MaybeRef::NotRef(obj) => match obj {
            Object::Array(arr) => dest_page_from_array(&arr, page_refs, named),
            Object::Dict(d) => dest_from_dict(&d, b"D", xref, page_refs, named, depth + 1)
                .or_else(|| dest_from_dict(&d, b"Dest", xref, page_refs, named, depth + 1)),
            Object::Name(n) => named.get(n.as_ref()).copied(),
            Object::String(s) => named.get(s.as_bytes()).copied(),
            _ => None,
        },
    }
}

fn collect_name_tree(
    node: &Dict<'_>,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &mut HashMap<Vec<u8>, usize>,
    visited: &mut HashSet<ObjectIdentifier>,
    depth: usize,
) {
    if depth > 32 || named.len() >= 4096 { return; }
    if let Some(id) = node.obj_id() {
        if !visited.insert(id) { return; }
    }
    if let Some(names) = node.get::<Array>(b"Names") {
        let mut it = names.raw_iter();
        let mut pending: Vec<(Vec<u8>, usize)> = Vec::new();
        loop {
            let Some(k) = it.next() else { break; };
            let Some(v) = it.next() else { break; };
            let Some(kb) = dest_key_bytes(k, xref) else { continue; };
            if let Some(p) = dest_value_page(v, xref, page_refs, named, 0) {
                pending.push((kb, p));
            }
        }
        for (kb, p) in pending {
            named.entry(kb).or_insert(p);
        }
    }
    if let Some(kids) = node.get::<Array>(b"Kids") {
        for kid in kids.iter::<Dict>() {
            collect_name_tree(&kid, xref, page_refs, named, visited, depth + 1);
        }
    }
}

fn collect_named_dests(
    root: &Dict<'_>,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
) -> HashMap<Vec<u8>, usize> {
    let mut named: HashMap<Vec<u8>, usize> = HashMap::new();
    if let Some(dests) = root.get::<Dict>(b"Dests") {
        let mut pending: Vec<(Vec<u8>, usize)> = Vec::new();
        for (k, v) in dests.entries() {
            if let Some(p) = dest_value_page(v, xref, page_refs, &named, 0) {
                pending.push((k.as_ref().to_vec(), p));
            }
        }
        for (k, p) in pending {
            named.entry(k).or_insert(p);
        }
    }
    if let Some(names) = root.get::<Dict>(b"Names") {
        if let Some(tree) = names.get::<Dict>(b"Dests") {
            let mut visited = HashSet::new();
            collect_name_tree(&tree, xref, page_refs, &mut named, &mut visited, 0);
        }
    }
    named
}

fn outline_entry_page(
    item: &Dict<'_>,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
) -> Option<usize> {
    if let Some(p) = dest_from_dict(item, b"Dest", xref, page_refs, named, 0) {
        return Some(p);
    }
    if let Some(action) = item.get::<Dict>(b"A") {
        let is_goto = action.get::<Name>(b"S").map(|s| s.as_ref() == b"GoTo").unwrap_or(false);
        if is_goto {
            return dest_from_dict(&action, b"D", xref, page_refs, named, 0);
        }
    }
    None
}

fn walk_outline(
    mut cur: Option<Dict<'_>>,
    depth: usize,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
    page_count: usize,
    out: &mut Vec<Outline>,
    visited: &mut HashSet<ObjectIdentifier>,
    total: &mut usize,
) {
    while let Some(item) = cur {
        if depth > 16 || *total >= 2000 { break; }
        if let Some(id) = item.obj_id() {
            if !visited.insert(id) { break; }
        }
        let title = item.get::<PdfString>(b"Title").map(|s| decode_pdf_text(s.as_bytes())).unwrap_or_default();
        let mut children = Vec::new();
        if let Some(first) = item.get::<Dict>(b"First") {
            walk_outline(Some(first), depth + 1, xref, page_refs, named, page_count, &mut children, visited, total);
        }
        let page = outline_entry_page(&item, xref, page_refs, named).filter(|p| *p < page_count);
        if !title.is_empty() {
            let dup = out.last().map(|e| e.page == page && e.title == title).unwrap_or(false);
            if !dup {
                *total += 1;
                out.push(Outline { title, page, children });
            }
        } else if !children.is_empty() {
            out.extend(children);
        }
        cur = item.get::<Dict>(b"Next");
    }
}

fn extract_outline(pdf: &Pdf, page_refs: &HashMap<ObjectIdentifier, usize>, named: &HashMap<Vec<u8>, usize>) -> Vec<Outline> {
    let xref = pdf.xref();
    let page_count = pdf.pages().len();
    if page_count == 0 { return Vec::new(); }
    let Some(root) = xref.get::<Dict>(xref.root_id()) else { return Vec::new(); };
    let Some(outlines) = root.get::<Dict>(b"Outlines") else { return Vec::new(); };
    let Some(first) = outlines.get::<Dict>(b"First") else { return Vec::new(); };
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    if let Some(id) = outlines.obj_id() { visited.insert(id); }
    let mut total = 0usize;
    walk_outline(Some(first), 0, xref, page_refs, named, page_count, &mut out, &mut visited, &mut total);
    out
}

fn page_ref_map(pdf: &Pdf) -> HashMap<ObjectIdentifier, usize> {
    let mut page_refs = HashMap::new();
    for (i, p) in pdf.pages().iter().enumerate() {
        if let Some(id) = p.raw().obj_id() {
            page_refs.insert(id, i);
        }
    }
    page_refs
}

fn render_pixmap_gray(pix: &hayro::vello_cpu::Pixmap) -> GrayImage {
    let w = pix.width() as u32;
    let h = pix.height() as u32;
    let rgba = pix.data_as_u8_slice();
    let mut data = Vec::with_capacity((w as usize) * (h as usize));
    for p in rgba.chunks_exact(4) {
        let (r, g, b) = (p[0] as u32, p[1] as u32, p[2] as u32);
        data.push(((299 * r + 587 * g + 114 * b) / 1000) as u8);
    }
    GrayImage { width: w, height: h, data }
}

#[derive(Clone, Copy)]
struct CropNorm { x0: f32, y0: f32, x1: f32, y1: f32 }

impl CropNorm {
    fn full() -> Self { Self { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 } }
    fn from_request(crop: Option<RectF>) -> Self {
        let Some(r) = crop else { return Self::full(); };
        if !(r.x.is_finite() && r.y.is_finite() && r.width.is_finite() && r.height.is_finite()) {
            return Self::full();
        }
        let x0 = r.x.clamp(0.0, 1.0);
        let y0 = r.y.clamp(0.0, 1.0);
        let x1 = (r.x + r.width).clamp(0.0, 1.0);
        let y1 = (r.y + r.height).clamp(0.0, 1.0);
        if x1 <= x0 || y1 <= y0 { return Self::full(); }
        Self { x0, y0, x1, y1 }
    }
    fn is_full(&self) -> bool {
        self.x0 <= 0.0 && self.y0 <= 0.0 && self.x1 >= 1.0 && self.y1 >= 1.0
    }
}

fn scale_for(fit: Fit, rw: f32, rh: f32, cw: f32, ch: f32) -> (f32, f32) {
    match fit {
        Fit::Stretch => (rw / cw, rh / ch),
        Fit::Cover => {
            let s = (rw / cw).max(rh / ch);
            (s, s)
        }
        Fit::Contain => {
            let s = (rw / cw).min(rh / ch);
            (s, s)
        }
    }
}

fn map_rect(transform: &hayro::kurbo::Affine, rect: PdfRect) -> RectF {
    let p0 = *transform * hayro::kurbo::Point::new(rect.x0, rect.y0);
    let p1 = *transform * hayro::kurbo::Point::new(rect.x1, rect.y1);
    let (x0, x1) = (p0.x.min(p1.x) as f32, p0.x.max(p1.x) as f32);
    let (y0, y1) = (p0.y.min(p1.y) as f32, p0.y.max(p1.y) as f32);
    RectF::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

fn link_label(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Uri(u) => u.clone(),
        LinkTarget::Page(p) => format!("page:{p}"),
        LinkTarget::Anchor(a) => format!("#{a}"),
        LinkTarget::Chapter(c, a) => match a {
            Some(a) => format!("chapter:{c}#{a}"),
            None => format!("chapter:{c}"),
        },
    }
}

fn map_text_rect(rect: RectF, off_x: f32, off_y: f32, clip_w: f32, clip_h: f32) -> Option<RectF> {
    let x0 = (rect.x - off_x).max(0.0);
    let y0 = (rect.y - off_y).max(0.0);
    let x1 = (rect.x + rect.width - off_x).min(clip_w);
    let y1 = (rect.y + rect.height - off_y).min(clip_h);
    if x1 - x0 < 0.5 || y1 - y0 < 0.5 { return None; }
    Some(RectF::new(x0, y0, x1 - x0, y1 - y0))
}

struct TextCollector {
    runs: Vec<TextRun>,
    images: Vec<PdfImageBlock>,
    collect_images: bool,
    page_w: f32,
    page_h: f32,
}

/// 把 hayro 图像回调转为重排用灰度图块（合成白底、超尺寸等比缩小、过滤装饰性小图/整页底图）。
fn pdf_collect_image(image: PdfImage<'_, '_>, props: &ImageDrawProps<'_>, page_w: f32, page_h: f32) -> Option<PdfImageBlock> {
    let tr = props.transform;
    let (iw, ih) = (image.width() as f64, image.height() as f64);
    if iw <= 0.0 || ih <= 0.0 { return None; }
    let mut x0 = f64::INFINITY; let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY; let mut y1 = f64::NEG_INFINITY;
    for (u, v) in [(0.0, 0.0), (iw, 0.0), (iw, ih), (0.0, ih)] {
        let p = tr * hayro::kurbo::Point::new(u, v);
        x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y);
    }
    let rect = RectF::new(x0 as f32, y0 as f32, (x1 - x0).max(0.0) as f32, (y1 - y0).max(0.0) as f32);
    if !rect.x.is_finite() || !rect.y.is_finite() || !rect.width.is_finite() || !rect.height.is_finite() { return None; }
    if rect.width < 18.0 || rect.height < 18.0 { return None; }
    if page_w > 1.0 && page_h > 1.0 && rect.width * rect.height > page_w * page_h * 0.88 { return None; }
    let block = match image {
        PdfImage::Raster(r) => {
            let mut out: Option<(u32, u32, Vec<u8>)> = None;
            r.with_rgba(|data, alpha| {
                use hayro::hayro_interpret::ImageData;
                let (w, h, mut gray) = match &data {
                    ImageData::Rgb(d) => {
                        let n = (d.width as usize).saturating_mul(d.height as usize);
                        let mut v = Vec::with_capacity(n);
                        for i in 0..n {
                            let p = i * 3;
                            if p + 2 >= d.data.len() { break; }
                            let l = (299u32 * d.data[p] as u32 + 587u32 * d.data[p + 1] as u32 + 114u32 * d.data[p + 2] as u32 + 500) / 1000;
                            v.push(l as u8);
                        }
                        (d.width, d.height, v)
                    }
                    ImageData::Luma(d) => (d.width, d.height, d.data.clone()),
                };
                if w == 0 || h == 0 || gray.len() < (w as usize) * (h as usize) { return; }
                gray.truncate((w as usize) * (h as usize));
                if let Some(a) = alpha {
                    if a.width == w && a.height == h && a.data.len() >= gray.len() {
                        for i in 0..gray.len() {
                            let av = a.data[i] as u32;
                            let g = gray[i] as u32;
                            gray[i] = ((g * av + 255 * (255 - av)) / 255) as u8;
                        }
                    }
                }
                // 跳过近似纯色/空白图块
                let (mut mn, mut mx) = (255u8, 0u8);
                for &g in gray.iter().step_by(((gray.len() / 2000).max(1)) as usize) {
                    if g < mn { mn = g; }
                    if g > mx { mx = g; }
                }
                if (mx as i32 - mn as i32) < 6 { return; }
                out = Some((w, h, gray));
            }, None);
            let (w, h, gray) = out?;
            const MAX_SIDE: u32 = 900;
            let scale = (MAX_SIDE as f32 / w.max(h).max(1) as f32).min(1.0);
            let (nw, nh) = (((w as f32) * scale).round().max(1.0) as u32, ((h as f32) * scale).round().max(1.0) as u32);
            let data = if nw == w && nh == h {
                gray
            } else {
                // 盒式平均下采样，避免文字/线条锯齿
                let mut dst = vec![0u8; (nw as usize) * (nh as usize)];
                for dy in 0..nh as usize {
                    let sy0 = dy * h as usize / nh as usize;
                    let sy1 = ((dy + 1) * h as usize / nh as usize).max(sy0 + 1).min(h as usize);
                    for dx in 0..nw as usize {
                        let sx0 = dx * w as usize / nw as usize;
                        let sx1 = ((dx + 1) * w as usize / nw as usize).max(sx0 + 1).min(w as usize);
                        let mut sum = 0u32; let mut cnt = 0u32;
                        for sy in sy0..sy1 {
                            let row = sy * w as usize;
                            for sx in sx0..sx1 {
                                sum += gray[row + sx] as u32;
                                cnt += 1;
                            }
                        }
                        dst[dy * nw as usize + dx] = if cnt > 0 { (sum / cnt) as u8 } else { 255 };
                    }
                }
                dst
            };
            PdfImageBlock { rect, width: nw, height: nh, gray: data }
        }
        PdfImage::Stencil(_) => return None,
    };
    Some(block)
}

impl<'a> Device<'a> for TextCollector {
    fn draw_path(&mut self, _: &hayro::kurbo::BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, image: PdfImage<'a, '_>, props: ImageDrawProps<'a>) {
        if !self.collect_images || self.images.len() >= 24 { return; }
        if let Some(block) = pdf_collect_image(image, &props, self.page_w, self.page_h) {
            self.images.push(block);
        }
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, glyph_run: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
        let vertical = matches!(glyph_run.writing_mode(), hayro::hayro_interpret::hayro_cmap::WritingMode::Vertical);
        let mut text = String::new();
        let mut rect: Option<RectF> = None;
        let mut font_size = 0.0f32;
        for g in glyph_run.glyphs() {
            if let Some(u) = g.as_unicode() {
                match u {
                    BfString::Char(c) => text.push(c),
                    BfString::String(s) => text.push_str(&s),
                }
            }
            let tr = g.transform();
            let c = tr.as_coeffs();
            let ox = c[4] as f32;
            let oy = c[5] as f32;
            let fs = (((c[0] * c[0] + c[1] * c[1]) as f64).sqrt() as f32) * 1000.0;
            if !fs.is_finite() || fs <= 0.0 || fs > 4096.0 { continue; }
            if font_size <= 0.0 { font_size = fs; }
            let adv = if g.as_unicode().map(|u| match u { BfString::Char(c) => c.is_ascii(), BfString::String(s) => s.is_ascii() }).unwrap_or(true) {
                fs * 0.55
            } else {
                fs * 1.0
            };
            let gr = if vertical {
                RectF::new(ox - fs * 0.5, oy, fs, adv.max(fs * 0.5))
            } else {
                RectF::new(ox, oy - fs * 0.85, adv.max(fs * 0.35), fs * 1.05)
            };
            rect = Some(match rect {
                Some(r) => {
                    let x0 = r.x.min(gr.x);
                    let y0 = r.y.min(gr.y);
                    let x1 = r.right().max(gr.right());
                    let y1 = r.bottom().max(gr.bottom());
                    RectF::new(x0, y0, x1 - x0, y1 - y0)
                }
                None => gr,
            });
        }
        if text.trim().is_empty() { return; }
        let Some(rect) = rect else { return; };
        self.runs.push(TextRun {
            text,
            rect,
            font_size: font_size.max(1.0),
            link: None,
            char_start: 0,
            char_len: 0,
        });
    }
}

fn merge_text_runs(runs: Vec<TextRun>) -> Vec<TextRun> {
    let mut out: Vec<TextRun> = Vec::new();
    for run in runs {
        let mut merged = false;
        if let Some(last) = out.last_mut() {
            let fs = last.font_size.max(run.font_size);
            let same_line = (last.rect.y - run.rect.y).abs() <= fs * 0.35;
            let same_size = (last.font_size - run.font_size).abs() <= fs * 0.2;
            let gap = run.rect.x - last.rect.right();
            if same_line && same_size && gap >= -fs && gap <= fs * 2.5 {
                if gap > fs * 0.35 && !last.text.ends_with(' ') && !run.text.starts_with(' ') {
                    last.text.push(' ');
                }
                last.text.push_str(&run.text);
                let x0 = last.rect.x.min(run.rect.x);
                let y0 = last.rect.y.min(run.rect.y);
                let x1 = last.rect.right().max(run.rect.right());
                let y1 = last.rect.bottom().max(run.rect.bottom());
                last.rect = RectF::new(x0, y0, x1 - x0, y1 - y0);
                merged = true;
            }
        }
        if !merged { out.push(run); }
    }
    let mut offset = 0usize;
    for r in out.iter_mut() {
        r.char_start = offset;
        r.char_len = r.text.chars().count();
        offset += r.char_len;
    }
    out
}

impl PdfDocument {
    pub fn open(data: Vec<u8>, options: &OpenOptions) -> Result<Self> {
        if data.len() > MAX_DOC_BYTES { return Err(DocError::Limit("document size")); }
        if data.is_empty() { return Err(DocError::InvalidFormat("empty input")); }
        let password = options.password.as_deref().unwrap_or("");
        let pdf = match Pdf::new_with_password(data, password) {
            Ok(p) => p,
            Err(hayro::hayro_syntax::LoadPdfError::Decryption(_)) => {
                if password.is_empty() {
                    return Err(DocError::PasswordRequired);
                }
                return Err(DocError::InvalidPassword);
            }
            Err(hayro::hayro_syntax::LoadPdfError::Invalid) => {
                return Err(DocError::InvalidFormat("invalid PDF"));
            }
        };
        let pages = pdf.pages().len();
        if pages == 0 { return Err(DocError::InvalidFormat("no pages")); }
        if pages > MAX_PDF_PAGES { return Err(DocError::Limit("page count")); }

        let font = resolve_font_path(options)
            .and_then(|p| std::fs::read(&p).ok())
            .filter(|b| !b.is_empty() && b.len() <= 32 * 1024 * 1024)
            .map(|b| (Arc::new(b) as FontData, 0u32));
        let settings = build_settings(font);

        let page_refs = page_ref_map(&pdf);
        let named_dests = {
            let xref = pdf.xref();
            xref.get::<Dict>(xref.root_id())
                .map(|root| collect_named_dests(&root, xref, &page_refs))
                .unwrap_or_default()
        };
        let outline = extract_outline(&pdf, &page_refs, &named_dests);
        let raw_meta = pdf.metadata();
        let mut meta = Metadata::default();
        if let Some(t) = &raw_meta.title {
            meta.title = decode_pdf_text(t);
        }
        if let Some(a) = &raw_meta.author {
            let author = decode_pdf_text(a);
            if !author.is_empty() { meta.authors.push(author); }
        }
        Ok(Self { pdf, settings, outline, meta, page_refs, named_dests })
    }

    pub fn metadata(&self) -> &Metadata { &self.meta }
    pub fn page_count(&self) -> usize { self.pdf.pages().len() }
    pub fn outline(&self) -> &[Outline] { &self.outline }

    pub fn page_info(&self, index: usize) -> Result<PageInfo> {
        let page = self.pdf.pages().get(index).ok_or(DocError::PageOutOfRange(index))?;
        let (w, h) = page.render_dimensions();
        if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
            return Err(DocError::InvalidFormat("invalid page size"));
        }
        Ok(PageInfo { index, width_pt: w, height_pt: h, label: None })
    }

    pub fn page_sizes(&self) -> Vec<(f32, f32)> {
        self.pdf.pages().iter().map(|p| p.render_dimensions()).collect()
    }

    /// 提取页面文字层（不栅格化），用于 PDF 重排；坐标为页面坐标系，字号为估算值。
    pub fn extract_page_text_runs(&self, index: usize) -> Result<Vec<TextRun>> {
        Ok(self.extract_page_reflow(index)?.0)
    }

    /// 提取页面文字块 + 内嵌图像块（均不做整页栅格化），用于 PDF 图文混排重排。
    pub fn extract_page_reflow(&self, index: usize) -> Result<(Vec<TextRun>, Vec<PdfImageBlock>)> {
        let pages = self.pdf.pages();
        let page = pages.get(index).ok_or(DocError::PageOutOfRange(index))?;
        let (pw, ph) = page.render_dimensions();
        if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 {
            return Err(DocError::InvalidFormat("invalid page size"));
        }
        let transform = page.initial_transform(true).to_kurbo();
        let mut text_settings = self.settings.clone();
        text_settings.render_content = RenderContent::PAGE;
        let target = hayro::kurbo::Rect::new(0.0, 0.0, pw as f64, ph as f64);
        let interp_cache = InterpreterCache::new();
        let mut ctx = Context::new(transform, target, &interp_cache, page.xref(), text_settings);
        let mut collector = TextCollector { runs: Vec::new(), images: Vec::new(), collect_images: true, page_w: pw as f32, page_h: ph as f32 };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            hayro::hayro_interpret::interpret_page(page, &mut ctx, &mut collector);
        }));
        Ok((merge_text_runs(collector.runs), collector.images))
    }

    /// 提取页面链接注释（页坐标，与文字块同坐标系）。
    pub fn extract_page_links(&self, index: usize) -> Result<Vec<Link>> {
        let pages = self.pdf.pages();
        let page = pages.get(index).ok_or(DocError::PageOutOfRange(index))?;
        let (pw, ph) = page.render_dimensions();
        if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 {
            return Err(DocError::InvalidFormat("invalid page size"));
        }
        let transform = page.initial_transform(true).to_kurbo();
        Ok(self.collect_links(page, &transform, 0.0, 0.0, pw as f32, ph as f32))
    }

    fn render_with_cache<'a>(&'a self, request: &RenderRequest, cache: &RenderCache<'a>) -> Result<PageImage> {
        let (rw, rh) = request.clamped()?;
        let pages = self.pdf.pages();
        let page = pages.get(request.page).ok_or(DocError::PageOutOfRange(request.page))?;
        let (pw, ph) = page.render_dimensions();
        if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 {
            return Err(DocError::InvalidFormat("invalid page size"));
        }
        let crop = CropNorm::from_request(request.crop);
        let crop_w = pw * (crop.x1 - crop.x0);
        let crop_h = ph * (crop.y1 - crop.y0);
        if !(crop_w > 0.0 && crop_h > 0.0) {
            return Err(DocError::InvalidFormat("invalid crop rectangle"));
        }
        let (mut xs, mut ys) = scale_for(request.fit, rw as f32, rh as f32, crop_w, crop_h);
        if !(xs.is_finite() && ys.is_finite()) || xs <= 0.0 || ys <= 0.0 {
            return Err(DocError::InvalidFormat("invalid render scale"));
        }
        // Cap the full-page pixmap so narrow crops or huge MediaBox pages cannot exhaust memory.
        let max_side_scale = MAX_RENDER_SIDE as f32 / pw.max(ph);
        let full_px = (pw as f64) * (ph as f64);
        let budget_scale = if full_px > 0.0 {
            ((MAX_PAGE_PIXELS as f64) / full_px).sqrt() as f32
        } else { max_side_scale };
        let cap = max_side_scale.min(budget_scale).max(0.00001);
        let factor = (cap / xs).min(cap / ys).min(1.0);
        xs *= factor;
        ys *= factor;
        let full_w = ((pw * xs).round() as u32).max(1);
        let full_h = ((ph * ys).round() as u32).max(1);
        if full_w as u64 * full_h as u64 > MAX_PAGE_PIXELS {
            return Err(DocError::Limit("page pixel budget"));
        }

        let settings = self.settings.clone();
        let pix = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            hayro::render(
                page,
                cache,
                &settings,
                &RenderSettings::default(),
                &PixmapSettings { x_scale: xs, y_scale: ys, bg_color: WHITE },
            )
        }))
        .map_err(|_| DocError::InvalidFormat("render panic"))?;
        let full_img = render_pixmap_gray(&pix);
        if full_img.width == 0 || full_img.height == 0 {
            return Err(DocError::InvalidFormat("empty render"));
        }

        let (sx0, sy0, cw, ch) = if crop.is_full() {
            (0u32, 0u32, full_img.width, full_img.height)
        } else {
            let sx0 = ((crop.x0 * full_img.width as f32).round() as u32).min(full_img.width.saturating_sub(1));
            let sy0 = ((crop.y0 * full_img.height as f32).round() as u32).min(full_img.height.saturating_sub(1));
            let sx1 = ((crop.x1 * full_img.width as f32).round() as u32).clamp(sx0 + 1, full_img.width);
            let sy1 = ((crop.y1 * full_img.height as f32).round() as u32).clamp(sy0 + 1, full_img.height);
            (sx0, sy0, sx1 - sx0, sy1 - sy0)
        };
        let image = if crop.is_full() { full_img } else { full_img.crop(sx0, sy0, cw, ch) };
        let out_w = image.width as f32;
        let out_h = image.height as f32;

        let mut links: Vec<Link> = Vec::new();
        if request.include_links {
            let transform = hayro::kurbo::Affine::scale_non_uniform(xs as f64, ys as f64)
                * page.initial_transform(true).to_kurbo();
            links = self.collect_links(page, &transform, sx0 as f32, sy0 as f32, out_w, out_h);
        }

        let mut text_runs: Vec<TextRun> = Vec::new();
        if request.include_text {
            let transform = hayro::kurbo::Affine::scale_non_uniform(xs as f64, ys as f64)
                * page.initial_transform(true).to_kurbo();
            let target = hayro::kurbo::Rect::new(0.0, 0.0, full_img_w(pw, xs) as f64, full_img_h(ph, ys) as f64);
            let mut text_settings = settings.clone();
            text_settings.render_content = RenderContent::PAGE;
            let interp_cache = InterpreterCache::new();
            let mut ctx = Context::new(transform, target, &interp_cache, page.xref(), text_settings);
            let mut collector = TextCollector { runs: Vec::new(), images: Vec::new(), collect_images: false, page_w: 0.0, page_h: 0.0 };
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                hayro::hayro_interpret::interpret_page(page, &mut ctx, &mut collector);
            }));
            let merged = merge_text_runs(collector.runs);
            for mut run in merged {
                let Some(rect) = map_text_rect(run.rect, sx0 as f32, sy0 as f32, out_w, out_h) else { continue; };
                run.rect = rect;
                if let Some(link) = links.iter().find(|l| rects_overlap(&l.rect, &run.rect)) {
                    run.link = Some(link_label(&link.target));
                }
                text_runs.push(run);
            }
        }

        Ok(PageImage { page: request.page, image, text_runs, links })
    }

    fn collect_links(
        &self,
        page: &hayro::hayro_syntax::page::Page<'_>,
        transform: &hayro::kurbo::Affine,
        off_x: f32,
        off_y: f32,
        clip_w: f32,
        clip_h: f32,
    ) -> Vec<Link> {
        let mut out = Vec::new();
        let Some(annots) = page.raw().get::<Array>(b"Annots") else { return out; };
        let xref = self.pdf.xref();
        for annot in annots.filter_iter::<Dict>() {
            let is_link = annot.get::<Name>(b"Subtype").map(|n| n.as_ref() == b"Link").unwrap_or(false);
            if !is_link { continue; }
            let Some(rect) = annot.get::<PdfRect>(b"Rect") else { continue; };
            let mapped = map_rect(transform, rect);
            let Some(rect) = map_text_rect(mapped, off_x, off_y, clip_w, clip_h) else { continue; };
            let target = if let Some(action) = annot.get::<Dict>(b"A") {
                let s = action.get::<Name>(b"S").map(|n| n.as_ref().to_vec()).unwrap_or_default();
                if s == b"URI" {
                    action.get::<PdfString>(b"URI")
                        .map(|u| decode_pdf_text(u.as_bytes()))
                        .filter(|u| !u.is_empty())
                        .map(LinkTarget::Uri)
                } else if s == b"GoTo" {
                    dest_from_dict(&action, b"D", xref, &self.page_refs, &self.named_dests, 0)
                        .filter(|p| *p < self.page_count())
                        .map(LinkTarget::Page)
                } else {
                    None
                }
            } else {
                dest_from_dict(&annot, b"Dest", xref, &self.page_refs, &self.named_dests, 0)
                    .filter(|p| *p < self.page_count())
                    .map(LinkTarget::Page)
            };
            if let Some(target) = target {
                out.push(Link { rect, target });
            }
        }
        out
    }

    pub fn render_page(&self, request: &RenderRequest) -> Result<PageImage> {
        let cache = RenderCache::new();
        self.render_with_cache(request, &cache)
    }

    /// Stream pages reusing one hayro render cache (bench / prefetch path).
    pub fn render_pages_stream<F>(&self, base: &RenderRequest, max_pages: Option<usize>, mut on_page: F) -> usize
    where
        F: FnMut(usize, Result<PageImage>) -> bool,
    {
        let total = self.page_count();
        let n = max_pages.map(|m| total.min(m)).unwrap_or(total);
        let cache = RenderCache::new();
        let mut done = 0usize;
        for i in 0..n {
            let mut req = base.clone();
            req.page = i;
            let r = self.render_with_cache(&req, &cache);
            done += 1;
            if !on_page(i, r) { break; }
        }
        done
    }
}

fn full_img_w(pw: f32, xs: f32) -> u32 { ((pw * xs).round() as u32).max(1) }
fn full_img_h(ph: f32, ys: f32) -> u32 { ((ph * ys).round() as u32).max(1) }

fn rects_overlap(a: &RectF, b: &RectF) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
