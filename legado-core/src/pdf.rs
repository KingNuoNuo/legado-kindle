//! PDF 支持（hayro 纯 Rust 光栅化）：
//! 导入时把每页登记为「整页图片」章节（复用固定版式 EPUB 的正文图片管线），
//! 打开页面时由 extract_pdf_pages 按需把 PDF 页渲染成灰度 raw 写入 images/<hash>.bin。
use anyhow::{anyhow, bail, Result};
use legado_doc::{Document, Fit, OpenOptions, Outline, RectF, RenderRequest};
pub use legado_ipc::image::GrayImage;
use legado_ipc::image::{image_marker, PDF_RENDER_MAX_SIDE};
use legado_ipc::local_book::{Chapter, PdfOutlineItem, PdfRenderOptions};
use std::path::Path;
use std::time::Instant;

/// 单页渲染目标上限（覆盖 7 寸 300PPI 的 1272×1696，小屏由阅读器缩放）
pub const PDF_PAGE_MAX_W: usize = 1272;
pub const PDF_PAGE_MAX_H: usize = 1696;
/// 单边像素硬上限（防畸形页面撑爆内存）
const MAX_SIDE: u32 = PDF_RENDER_MAX_SIDE;
/// 白边检测阈值：灰度 >= 245 视为白
const CROP_WHITE_THRESHOLD: u8 = 245;
/// 白边检测采样步长（像素）
const CROP_STEP: usize = 4;
/// 输入文件上限 256 MiB
const MAX_INPUT: u64 = 256 * 1024 * 1024;
/// 页数上限
const MAX_PAGES: usize = 20000;

pub struct ParsedPdf {
    pub chapters: Vec<Chapter>,
    pub image_index: Vec<(String, String)>,
    pub cover: Option<GrayImage>,
    /// PDF 内嵌书签/大纲（章节标题 -> 0 基页索引）；无大纲时为空
    pub outline: Vec<PdfOutlineItem>,
    /// 每页纯文本（整页模式全文搜索用，与 chapters 一一对应）
    pub search_texts: Vec<String>,
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn page_hash(path: &Path, idx: usize, w: usize, h: usize) -> String {
    format!("{:016x}", fnv1a(&format!("pdfpage|{}|{}|{}x{}", path.display(), idx, w, h)))
}

fn target_dims(pw: f32, ph: f32, max_w: usize, max_h: usize) -> (usize, usize) {
    let scale = (max_w as f32 / pw).min(max_h as f32 / ph);
    let w = ((pw * scale).round() as usize).max(1);
    let h = ((ph * scale).round() as usize).max(1);
    (w, h)
}

/// 裁剪框（页面归一化坐标 0..1，基于整页渲染图）。None 表示整页不裁剪。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl CropBox {
    pub fn width(&self) -> f32 { (self.x1 - self.x0).max(0.0) }
    pub fn height(&self) -> f32 { (self.y1 - self.y0).max(0.0) }
}

/// images.idx 中 PDF 页规格：`page:{idx}:{w}:{h}` 或 `page:{idx}:{w}:{h}:{cx}:{cy}:{cw}:{ch}`。
/// w x h 为基准渲染尺寸；cx/cy/cw/ch 为相对基准尺寸的像素裁剪框（已记录即不再重复检测白边）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSpec {
    pub idx: usize,
    pub w: u32,
    pub h: u32,
    pub crop: Option<(u32, u32, u32, u32)>,
}

/// 解析 images.idx 的 page 规格。
pub fn parse_page_spec(spec: &str) -> Option<PageSpec> {
    let rest = spec.strip_prefix("page:")?;
    let p: Vec<&str> = rest.split(':').collect();
    if p.len() != 3 && p.len() != 7 { return None; }
    let idx: usize = p[0].parse().ok()?;
    let w: u32 = p[1].parse().ok()?;
    let h: u32 = p[2].parse().ok()?;
    if w == 0 || h == 0 { return None; }
    let crop = if p.len() == 7 {
        let cx: u32 = p[3].parse().ok()?;
        let cy: u32 = p[4].parse().ok()?;
        let cw: u32 = p[5].parse().ok()?;
        let ch: u32 = p[6].parse().ok()?;
        if cw == 0 || ch == 0 { return None; }
        Some((cx, cy, cw, ch))
    } else {
        None
    };
    Some(PageSpec { idx, w, h, crop })
}

/// 格式化页规格写回 images.idx。
pub fn format_page_spec(spec: &PageSpec) -> String {
    match spec.crop {
        Some((cx, cy, cw, ch)) => format!("page:{}:{}:{}:{}:{}:{}:{}", spec.idx, spec.w, spec.h, cx, cy, cw, ch),
        None => format!("page:{}:{}:{}", spec.idx, spec.w, spec.h),
    }
}

/// 把规格里的像素裁剪框换算为归一化裁剪框；整页框返回 None（等于不裁剪）。
fn cropbox_from_spec(spec: &PageSpec) -> Option<CropBox> {
    let (cx, cy, cw, ch) = spec.crop?;
    if spec.w == 0 || spec.h == 0 || cw == 0 || ch == 0 { return None; }
    if cx == 0 && cy == 0 && cw >= spec.w && ch >= spec.h { return None; }
    let x0 = (cx as f32 / spec.w as f32).clamp(0.0, 1.0);
    let y0 = (cy as f32 / spec.h as f32).clamp(0.0, 1.0);
    let x1 = (cx.saturating_add(cw) as f32 / spec.w as f32).clamp(0.0, 1.0);
    let y1 = (cy.saturating_add(ch) as f32 / spec.h as f32).clamp(0.0, 1.0);
    if x1 <= x0 || y1 <= y0 { return None; }
    Some(CropBox { x0, y0, x1, y1 })
}

/// 在灰度图上检测四周白边，返回裁剪框 (x, y, w, h)（源像素坐标）。
/// 按页独立检测；空白页或几乎没有白边时返回 None。
pub fn detect_white_crop(img: &GrayImage) -> Option<(usize, usize, usize, usize)> {
    detect_white_crop_with(img, CROP_WHITE_THRESHOLD, CROP_STEP)
}

/// 可按阈值与安全边距控制的白边检测：像素灰度小于 threshold 视为有内容；
/// 检测结果四周保留 margin 像素空白，避免贴边裁切。
pub fn detect_white_crop_with(img: &GrayImage, threshold: u8, margin: usize) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (img.w, img.h);
    if w < 16 || h < 16 || img.px.len() < w * h { return None; }
    let thr = threshold;
    let (mut min_x, mut min_y) = (w, h);
    let (mut max_x, mut max_y) = (0usize, 0usize);
    let mut found = false;
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if img.px[row + x] < thr {
                found = true;
                if x < min_x { min_x = x; }
                if x + 1 > max_x { max_x = x + 1; }
                if y < min_y { min_y = y; }
                if y + 1 > max_y { max_y = y + 1; }
            }
        }
    }
    if !found { return None; }
    let left = min_x.saturating_sub(margin);
    let top = min_y.saturating_sub(margin);
    let right = (max_x + margin).min(w);
    let bottom = (max_y + margin).min(h);
    let cw = right.saturating_sub(left);
    let ch = bottom.saturating_sub(top);
    if cw < 16 || ch < 16 { return None; }
    if cw >= w.saturating_sub(2) && ch >= h.saturating_sub(2) { return None; }
    Some((left, top, cw, ch))
}

/// 按书籍排版设置对已裁剪的页面灰度图做画面调整：对比度/纸面亮度/去底灰/文字加深 →
/// 边缘锐化 → 二值化 → 夜间反色 → 页面旋转。
pub fn apply_render_options(img: GrayImage, opts: &PdfRenderOptions) -> GrayImage {
    let mut out = img;
    if out.px.len() < out.w * out.h || out.w == 0 || out.h == 0 { return out; }
    // 1) 亮度/对比度/去底灰/文字加深合并成 256 级 LUT，一次遍历完成
    let need_lut = (opts.contrast - 1.0).abs() > 1e-3 || opts.brightness != 0
        || opts.bg_remove || opts.text_darken > 0;
    if need_lut {
        let mut lut = [0u8; 256];
        let gamma = 1.0 + 0.45 * (opts.text_darken.min(2) as f32);
        for (i, slot) in lut.iter_mut().enumerate() {
            let mut v = i as f32;
            if (opts.contrast - 1.0).abs() > 1e-3 {
                v = (v - 128.0) * opts.contrast.clamp(0.5, 2.0) + 128.0;
            }
            v += opts.brightness.clamp(-40, 40) as f32;
            v = v.clamp(0.0, 255.0);
            if opts.bg_remove {
                // 把扫描底灰（白点约 215）推到纯白，并压掉浅灰纸纹
                v = (v * 255.0 / 215.0).min(255.0);
            }
            if opts.text_darken > 0 {
                v = 255.0 * (v / 255.0).clamp(0.0, 1.0).powf(gamma);
            }
            *slot = v.round().clamp(0.0, 255.0) as u8;
        }
        for px in out.px.iter_mut() { *px = lut[*px as usize]; }
    }
    // 位图模式默认文字增黑：抗锯齿笔画常落在浅灰区，按暗部分位压黑暗部并保持亮底不变
    if !opts.vector_text {
        auto_text_contrast(&mut out);
    }
    // 2) 边缘锐化：3x3 拉普拉斯锐化核，补强细笔画
    if opts.sharpen && out.w >= 3 && out.h >= 3 {
        let (w, h) = (out.w, out.h);
        let src = out.px.clone();
        let mut dst = src.clone();
        for y in 1..h - 1 {
            let row = y * w;
            for x in 1..w - 1 {
                let c = src[row + x] as i32 * 5
                    - src[row - w + x] as i32 - src[row + w + x] as i32
                    - src[row + x - 1] as i32 - src[row + x + 1] as i32;
                dst[row + x] = c.clamp(0, 255) as u8;
            }
        }
        out.px = dst;
    }
    // 3) 二值化：纯黑白输出
    if opts.binarize {
        for px in out.px.iter_mut() { *px = if *px < 165 { 0 } else { 255 }; }
    }
    // 4) 夜间反色
    if opts.invert {
        for px in out.px.iter_mut() { *px = 255 - *px; }
    }
    // 5) 页面旋转（90/270 交换宽高）
    match opts.rotation % 360 {
        90 => out = rotate_gray(&out, 90),
        180 => out = rotate_gray(&out, 180),
        270 => out = rotate_gray(&out, 270),
        _ => {}
    }
    out
}

/// 位图文字增黑：仅处理浅底页面（亮像素≥45%）。把 1.5% 暗分位到 232 之间的灰度
/// 重新压到 0..232（轻微 gamma），让抗锯齿笔画更黑；232 以上的纸面/底纹保持原样。
fn auto_text_contrast(out: &mut GrayImage) {
    let n = out.w * out.h;
    if n == 0 || out.px.len() < n { return; }
    let mut hist = [0u32; 256];
    for &v in &out.px[..n] { hist[v as usize] += 1; }
    let bright: u32 = hist[232..].iter().sum();
    if (bright as u64) * 100 < (n as u64) * 45 { return; }
    let clip = (((n as u64) * 15) / 1000).max(1) as u32;
    let mut acc = 0u32;
    let mut lo = 255usize;
    for (i, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= clip { lo = i; break; }
    }
    let lo = lo.clamp(40, 150);
    let hi = 232usize;
    if lo + 20 >= hi { return; }
    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = if i >= hi { i as u8 } else {
            let t = ((i as f32 - lo as f32) / (hi as f32 - lo as f32)).clamp(0.0, 1.0);
            (hi as f32 * t.powf(1.25)).round().clamp(0.0, 255.0) as u8
        };
    }
    for v in out.px[..n].iter_mut() { *v = lut[*v as usize]; }
}

fn rotate_gray(img: &GrayImage, deg: u16) -> GrayImage {
    let (w, h) = (img.w, img.h);
    if img.px.len() < w * h || w == 0 || h == 0 { return img.clone(); }
    match deg {
        180 => {
            let mut px = vec![255u8; w * h];
            for y in 0..h { for x in 0..w { px[(h - 1 - y) * w + (w - 1 - x)] = img.px[y * w + x]; } }
            GrayImage::new(w, h, px)
        }
        90 | 270 => {
            let (nw, nh) = (h, w);
            let mut px = vec![255u8; nw * nh];
            for y in 0..h {
                for x in 0..w {
                    let (nx, ny) = if deg == 90 { (h - 1 - y, x) } else { (y, w - 1 - x) };
                    px[ny * nw + nx] = img.px[y * w + x];
                }
            }
            GrayImage::new(nw, nh, px)
        }
        _ => img.clone(),
    }
}


/// 依据在整页渲染图（img_w x img_h）上检测到的像素裁剪框生成新的页规格。
fn page_spec_with_crop(spec: &PageSpec, left: usize, top: usize, cw: usize, ch: usize, img_w: usize, img_h: usize) -> PageSpec {
    let sx = spec.w as f32 / img_w.max(1) as f32;
    let sy = spec.h as f32 / img_h.max(1) as f32;
    let cx = ((left as f32) * sx).round().clamp(0.0, spec.w.saturating_sub(1) as f32) as u32;
    let cy = ((top as f32) * sy).round().clamp(0.0, spec.h.saturating_sub(1) as f32) as u32;
    let cw2 = ((cw as f32) * sx).round().clamp(1.0, (spec.w - cx) as f32) as u32;
    let ch2 = ((ch as f32) * sy).round().clamp(1.0, (spec.h - cy) as f32) as u32;
    PageSpec { idx: spec.idx, w: spec.w, h: spec.h, crop: Some((cx, cy, cw2, ch2)) }
}

fn open_doc(path: &Path, data_dir: &Path, font_override: Option<&Path>) -> Result<Document> {
    let meta = std::fs::metadata(path).map_err(|_| anyhow!("read PDF failed: {}", path.display()))?;
    if meta.len() > MAX_INPUT {
        bail!("PDF too large: {} bytes (limit {})", meta.len(), MAX_INPUT);
    }
    let bytes = std::fs::read(path).map_err(|_| anyhow!("read PDF failed: {}", path.display()))?;
    let opts = OpenOptions {
        password: None,
        font_dir: Some(data_dir.to_path_buf()),
        font_file: font_override.map(|p| p.to_path_buf()),
    };
    Document::open_bytes(bytes, &opts).map_err(|e| anyhow!("PDF parse failed: {e}"))
}

fn doc_gray_to_ipc(img: legado_doc::GrayImage) -> GrayImage {
    GrayImage::new(img.width as usize, img.height as usize, img.data)
}

fn flatten_outline(items: &[Outline], level: u8, out: &mut Vec<PdfOutlineItem>) {
    if out.len() >= 2000 { return; }
    for item in items {
        if out.len() >= 2000 { break; }
        if let Some(page) = item.page {
            if !item.title.is_empty() {
                out.push(PdfOutlineItem { title: item.title.clone(), page, level: level.min(4) });
            }
        }
        flatten_outline(&item.children, level.saturating_add(1), out);
    }
}

fn outline_items(doc: &Document) -> Vec<PdfOutlineItem> {
    let mut out = Vec::new();
    flatten_outline(&doc.outline(), 0, &mut out);
    out
}

/// 从 PDF 源文件解析内嵌大纲（旧书懒补目录用）。
pub fn extract_pdf_outline_from_path(path: &Path) -> Result<Vec<PdfOutlineItem>> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let doc = open_doc(path, dir, None)?;
    Ok(outline_items(&doc))
}


/// PDF 重排后的一章文本（一页一章，进度/目录与整页模式一一对应）。
pub struct PdfReflowChapter {
    pub title: String,
    pub text: String,
    pub level: u8,
    /// 页内超链接（按文本行标签匹配目标页/外部链接）
    pub links: Vec<PdfReflowLink>,
}

/// PDF 重排章节内的可点击链接：text 为链接所在文本行标签，kind="p" 跳页（target 为页索引）、"u" 外部链接。
pub struct PdfReflowLink {
    pub text: String,
    pub kind: String,
    pub target: usize,
    pub url: String,
}

/// PDF 重排整本抽取结果：章节文本 + 去重后的正文图像（hash -> YDR1 灰度 raw）。
pub struct PdfReflowBook {
    pub chapters: Vec<PdfReflowChapter>,
    pub images: Vec<(String, Vec<u8>)>,
}

#[derive(Clone)]
struct PdfLine {
    text: String,
    x0: f32,
    x1: f32,
    cy: f32,
    fs: f32,
}

fn fnv1a_bytes(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in data { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn pdf_join_line_text(cur: &mut String, t: &str, gap_space: bool) {
    let t = t.trim();
    if t.is_empty() { return; }
    if cur.is_empty() { cur.push_str(t); return; }
    let last = cur.chars().last().unwrap();
    let first = t.chars().next().unwrap();
    if last == '-' && first.is_ascii_lowercase() { cur.pop(); cur.push_str(t); return; }
    let ascii_word = last.is_ascii_alphanumeric() && first.is_ascii_alphanumeric();
    let cjk = |c: char| (c as u32) >= 0x2E80;
    if gap_space && !cjk(last) && !cjk(first) {
        if !cur.ends_with(' ') && !t.starts_with(' ') { cur.push(' '); }
    } else if ascii_word {
        cur.push(' ');
    }
    cur.push_str(t);
}

fn pdf_ends_sentence(text: &str) -> bool {
    let t = text.trim_end();
    let Some(c) = t.chars().last() else { return false; };
    matches!(c, '。' | '！' | '？' | '.' | '!' | '?' | ':' | '：' | ';' | '；' | '”' | '’' | '」' | '』' | '）' | ')' | '】') || c == '…'
}

/// 把一页 PDF 文字块 + 图像块重排为段落文本，并按链接注释矩形匹配所在文本行标签。
fn reflow_page_content(
    runs: &[legado_doc::TextRun],
    img_markers: &[(f32, String)],
    raw_links: &[legado_doc::Link],
    page_h: f32,
) -> (String, Vec<PdfReflowLink>) {
    let mut items: Vec<&legado_doc::TextRun> = runs.iter()
        .filter(|r| !r.text.trim().is_empty() && r.rect.height > 0.1 && r.rect.width > 0.1 && r.font_size >= 2.0)
        .collect();
    items.sort_by(|a, b| {
        let ay = a.rect.y + a.rect.height * 0.5;
        let by = b.rect.y + b.rect.height * 0.5;
        ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
    });
    struct RawLine { parts: Vec<(f32, f32, f32, String)>, cy: f32, fs: f32 }
    let mut raw: Vec<RawLine> = Vec::new();
    // 文字块已乘页面 CTM，为自上而下坐标（与链接注释矩形一致）
    for r in items {
        let cy = r.rect.y + r.rect.height * 0.5;
        let h = r.font_size.max(r.rect.height);
        let mut placed = false;
        if let Some(last) = raw.last_mut() {
            if (last.cy - cy).abs() <= last.fs.max(h) * 0.42 {
                last.parts.push((r.rect.x, r.rect.x + r.rect.width, r.font_size, r.text.clone()));
                let n = last.parts.len() as f32;
                last.cy = (last.cy * (n - 1.0) + cy) / n;
                if r.font_size > last.fs { last.fs = r.font_size; }
                placed = true;
            }
        }
        if !placed {
            raw.push(RawLine { parts: vec![(r.rect.x, r.rect.x + r.rect.width, r.font_size, r.text.clone())], cy, fs: h });
        }
    }
    let mut lines: Vec<PdfLine> = Vec::new();
    for rl in raw {
        let mut parts = rl.parts;
        parts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut text = String::new();
        let mut prev_x1: Option<f32> = None;
        for (x0, x1, fs, t) in &parts {
            let gap_space = prev_x1.map(|p| *x0 - p > fs * 0.30).unwrap_or(false);
            pdf_join_line_text(&mut text, t, gap_space);
            prev_x1 = Some(*x1);
        }
        if text.trim().is_empty() { continue; }
        let x0 = parts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let x1 = parts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        lines.push(PdfLine { text, x0, x1, cy: rl.cy, fs: rl.fs });
    }
    if lines.is_empty() && img_markers.is_empty() { return (String::new(), Vec::new()); }

    // 过滤页眉/页脚：位于页面上下边缘且为页码/短行
    if !lines.is_empty() {
        let ph = if page_h > 1.0 { page_h } else { lines.iter().map(|l| l.cy).fold(0.0f32, f32::max) * 1.1 + 1.0 };
        lines.retain(|l| {
            let t = l.text.trim();
            let near_edge = l.cy < ph * 0.055 || l.cy > ph * 0.945;
            if !near_edge { return true; }
            let n = t.chars().count();
            if n > 12 { return true; }
            let page_like = t.chars().all(|c| c.is_ascii_digit() || c.is_ascii_punctuation() || c.is_whitespace() || matches!(c, '页' | '第'))
                || t.to_ascii_lowercase().starts_with("page ");
            !page_like
        });
    }
    // 正文字号：按字符数加权的中位数
    let mut body = 12.0f32;
    if !lines.is_empty() {
        let mut weighted: Vec<(f32, usize)> = lines.iter()
            .filter(|l| l.text.trim().chars().count() >= 4)
            .map(|l| (l.fs, l.text.trim().chars().count()))
            .collect();
        if weighted.is_empty() {
            weighted = lines.iter().map(|l| (l.fs, l.text.trim().chars().count().max(1))).collect();
        }
        weighted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let total_w: usize = weighted.iter().map(|w| w.1).sum();
        let mut acc = 0usize;
        body = weighted.last().map(|w| w.0).unwrap_or(12.0);
        for (fs, w) in &weighted {
            acc += *w;
            if acc * 2 >= total_w { body = *fs; break; }
        }
        body = body.max(1.0);
        lines.retain(|l| l.fs >= body * 0.55);
    }
    let body_left = if lines.is_empty() { 0.0 } else {
        let bl: Vec<&PdfLine> = lines.iter().filter(|l| (l.fs - body).abs() <= body * 0.18).collect();
        if bl.is_empty() { lines.iter().map(|l| l.x0).fold(0.0f32, f32::min) } else { bl.iter().map(|l| l.x0).fold(f32::INFINITY, f32::min) }
    };
    let body_right = if lines.is_empty() { 0.0 } else {
        let bl: Vec<&PdfLine> = lines.iter().filter(|l| (l.fs - body).abs() <= body * 0.18).collect();
        if bl.is_empty() { lines.iter().map(|l| l.x1).fold(0.0f32, f32::max) } else { bl.iter().map(|l| l.x1).fold(f32::NEG_INFINITY, f32::max) }
    };
    let body_left = if body_left.is_finite() { body_left } else { 0.0 };
    let body_right = if body_right.is_finite() { body_right } else { 0.0 };

    // 链接注释 -> 所在文本行标签
    let mut links: Vec<PdfReflowLink> = Vec::new();
    for lk in raw_links {
        let r = &lk.rect;
        if r.width <= 0.0 || r.height <= 0.0 { continue; }
        let mut label = String::new();
        for line in &lines {
            let v_ok = line.cy >= r.y - line.fs * 0.35 && line.cy <= r.y + r.height + line.fs * 0.35;
            let h_ok = line.x1 > r.x - line.fs * 0.5 && line.x0 < r.x + r.width + line.fs * 0.5;
            if v_ok && h_ok {
                pdf_join_line_text(&mut label, line.text.trim(), true);
            }
        }
        let label = label.trim().to_string();
        if label.is_empty() { continue; }
        let (kind, target, url) = match &lk.target {
            legado_doc::LinkTarget::Page(p) => ("p".to_string(), *p, String::new()),
            legado_doc::LinkTarget::Chapter(c, _) => ("p".to_string(), *c, String::new()),
            legado_doc::LinkTarget::Uri(u) => ("u".to_string(), 0usize, u.clone()),
            legado_doc::LinkTarget::Anchor(_) => continue,
        };
        if links.iter().any(|x| x.text == label && x.kind == kind && x.target == target && x.url == url) { continue; }
        links.push(PdfReflowLink { text: label, kind, target, url });
    }

    // 文本行与图片块按 y 顺序混排：图片独占段落（标记行），文本按断段规则拼接
    enum Flow { Line(usize), Image(usize) }
    let mut flow: Vec<(f32, Flow)> = Vec::new();
    for (i, l) in lines.iter().enumerate() { flow.push((l.cy, Flow::Line(i))); }
    for (i, (cy, _)) in img_markers.iter().enumerate() { flow.push((*cy, Flow::Image(i))); }
    flow.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<&PdfLine> = None;
    for (_, item) in &flow {
        match item {
            Flow::Image(idx) => {
                if let Some((_, marker)) = img_markers.get(*idx) {
                    if !cur.is_empty() { paras.push(std::mem::take(&mut cur)); }
                    paras.push(marker.clone());
                    prev = None;
                }
            }
            Flow::Line(idx) => {
                let Some(line) = lines.get(*idx) else { continue; };
                let txt = line.text.trim();
                if txt.is_empty() { continue; }
                let heading = line.fs >= body * 1.22;
                let prev_heading = prev.as_ref().map(|p| p.fs >= body * 1.22).unwrap_or(false);
                let mut brk = prev.is_none() || heading || prev_heading;
                if let Some(p) = &prev {
                    let gap = line.cy - p.cy;
                    if gap > p.fs * 1.95 { brk = true; }
                    if (line.fs - p.fs).abs() > body * 0.15 { brk = true; }
                    if line.x0 > body_left + body * 0.75 && p.x0 <= body_left + body * 0.75 { brk = true; }
                    if p.x1 < body_right - body * 1.0 && pdf_ends_sentence(&p.text) { brk = true; }
                    if p.x1 < body_right - body * 2.2 { brk = true; }
                }
                if brk && !cur.is_empty() { paras.push(std::mem::take(&mut cur)); }
                pdf_join_line_text(&mut cur, txt, false);
                prev = Some(line);
            }
        }
    }
    if !cur.is_empty() { paras.push(cur); }
    paras.retain(|p| !p.trim().is_empty());
    (paras.join("\n"), links)
}

/// 提取整本 PDF 的文字重排章节（每页一章；含图像块与页内链接；无文字层/扫描版报错）。
pub fn extract_pdf_reflow_book(path: &Path, data_dir: &Path) -> Result<PdfReflowBook> {
    let doc = open_doc(path, data_dir, None)?;
    let n = doc.page_count();
    if n == 0 { bail!("PDF has no pages"); }
    if n > MAX_PAGES { bail!("PDF page count too large: {}", n); }
    let outline = outline_items(&doc);
    let mut titles: std::collections::HashMap<usize, (String, u8)> = std::collections::HashMap::new();
    for it in &outline {
        if it.page < n { titles.entry(it.page).or_insert_with(|| (it.title.clone(), it.level)); }
    }
    let mut out: Vec<PdfReflowChapter> = Vec::with_capacity(n);
    let mut all_images: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen_img: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut total_chars = 0usize;
    for i in 0..n {
        let (pw, ph) = doc.page_info(i).map(|info| (info.width_pt, info.height_pt)).unwrap_or((595.0, 842.0));
        let _ = pw;
        let (runs, img_blocks) = doc.pdf_page_reflow(i).unwrap_or_default();
        let mut markers: Vec<(f32, String)> = Vec::new();
        for blk in &img_blocks {
            if blk.width == 0 || blk.height == 0 { continue; }
            let mut key = Vec::with_capacity(blk.gray.len() + 8);
            key.extend_from_slice(&blk.width.to_le_bytes());
            key.extend_from_slice(&blk.height.to_le_bytes());
            key.extend_from_slice(&blk.gray);
            let hash = format!("{:016x}", fnv1a_bytes(&key));
            if seen_img.insert(hash.clone()) {
                let raw = legado_ipc::image::GrayImage::new(blk.width as usize, blk.height as usize, blk.gray.clone()).encode_raw();
                all_images.push((hash.clone(), raw));
            }
            markers.push((blk.rect.y + blk.rect.height * 0.5, image_marker(&hash, blk.width as usize, blk.height as usize)));
        }
        let raw_links = doc.pdf_page_links(i).unwrap_or_default();
        let (text, links) = reflow_page_content(&runs, &markers, &raw_links, ph);
        total_chars += text.chars().filter(|c| !c.is_whitespace()).count();
        let (title, level) = titles.get(&i).cloned().unwrap_or_else(|| (format!("第 {} 页", i + 1), 0));
        out.push(PdfReflowChapter { title, text, level, links });
    }
    if total_chars == 0 { bail!("PDF 无可重排文字（可能为扫描版）"); }
    Ok(PdfReflowBook { chapters: out, images: all_images })
}

/// 只建 PDF 整页章节索引与图片索引（不渲染封面），用于从重排模式切回整页模式。
pub fn parse_pdf_pages_only(path: &Path, data_dir: &Path) -> Result<(Vec<Chapter>, Vec<(String, String)>)> {
    let doc = open_doc(path, data_dir, None)?;
    let n = doc.page_count();
    if n == 0 { bail!("PDF has no pages"); }
    if n > MAX_PAGES { bail!("PDF page count too large: {}", n); }
    let mut chapters = Vec::with_capacity(n);
    let mut image_index = Vec::with_capacity(n);
    for i in 0..n {
        let Ok(info) = doc.page_info(i) else { continue; };
        let (pw, ph) = (info.width_pt, info.height_pt);
        if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 { continue; }
        let (w, h) = target_dims(pw, ph, PDF_PAGE_MAX_W, PDF_PAGE_MAX_H);
        let hash = page_hash(path, i, w, h);
        chapters.push(Chapter { title: format!("第 {} 页", i + 1), text: image_marker(&hash, w, h), url: String::new(), level: 0 });
        image_index.push((hash, format!("page:{}:{}:{}", i, w, h)));
    }
    if chapters.is_empty() { bail!("PDF has no valid pages"); }
    Ok((chapters, image_index))
}

/// 导入时懒解析：只读页尺寸建目录/图片索引 + 解析内嵌大纲 + 渲染首页封面，不渲染正文页面。
pub fn parse_pdf_lazy(path: &Path, data_dir: &Path) -> Result<ParsedPdf> {
    let doc = open_doc(path, data_dir, None)?;
    let outline = outline_items(&doc);
    let n = doc.page_count();
    if n == 0 { bail!("PDF has no pages"); }
    if n > MAX_PAGES { bail!("PDF page count too large: {}", n); }
    let mut chapters = Vec::with_capacity(n);
    let mut image_index = Vec::with_capacity(n);
    let mut search_texts = Vec::with_capacity(n);
    for i in 0..n {
        let Ok(info) = doc.page_info(i) else { continue; };
        let (pw, ph) = (info.width_pt, info.height_pt);
        if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 { continue; }
        let (w, h) = target_dims(pw, ph, PDF_PAGE_MAX_W, PDF_PAGE_MAX_H);
        let hash = page_hash(path, i, w, h);
        chapters.push(Chapter {
            title: format!("第 {} 页", i + 1),
            text: image_marker(&hash, w, h),
            url: String::new(),
            level: 0,
        });
        image_index.push((hash, format!("page:{}:{}:{}", i, w, h)));
        search_texts.push(pdf_page_search_text(&doc, i));
    }
    if chapters.is_empty() { bail!("PDF has no valid pages"); }
    let cover = {
        let req = RenderRequest {
            page: 0, width: 600, height: 900, fit: Fit::Contain,
            include_text: false, include_links: false, crop: None,
        };
        doc.render_page(&req).ok().map(|pi| doc_gray_to_ipc(pi.image))
    };
    Ok(ParsedPdf { chapters, image_index, cover, outline, search_texts })
}

/// 单页纯文本（按阅读顺序合并行，过滤页眉页脚），整页模式全文搜索用。
fn pdf_page_search_text(doc: &Document, i: usize) -> String {
    let ph = doc.page_info(i).map(|x| x.height_pt).unwrap_or(842.0);
    let runs = doc.pdf_page_text_runs(i).unwrap_or_default();
    reflow_page_content(&runs, &[], &[], ph).0
}

/// 重新提取整本 PDF 每页纯文本（旧书懒升级整页模式搜索缓存）。
pub fn extract_pdf_search_texts(path: &Path, data_dir: &Path) -> Result<Vec<String>> {
    let doc = open_doc(path, data_dir, None)?;
    let n = doc.page_count();
    if n > MAX_PAGES { bail!("PDF page count too large: {}", n); }
    let mut out = Vec::with_capacity(n);
    for i in 0..n { out.push(pdf_page_search_text(&doc, i)); }
    Ok(out)
}

/// 已打开的 PDF 文档（逐页渲染；bench 可跨页复用渲染缓存）。
pub struct PdfDoc {
    pub open_ms: u128,
    pub file_len: usize,
    doc: Document,
    page_sizes: Vec<(f32, f32)>,
}

impl PdfDoc {
    pub fn open(path: &Path, data_dir: &Path, font_override: Option<&Path>) -> Result<Self> {
        let t0 = Instant::now();
        let file_len = std::fs::metadata(path).map(|m| m.len() as usize).unwrap_or(0);
        let doc = open_doc(path, data_dir, font_override)?;
        let page_sizes = (0..doc.page_count())
            .map(|i| doc.page_info(i).map(|p| (p.width_pt, p.height_pt)).unwrap_or((0.0, 0.0)))
            .collect();
        Ok(Self { open_ms: t0.elapsed().as_millis(), file_len, doc, page_sizes })
    }

    pub fn page_count(&self) -> usize { self.doc.page_count() }

    pub fn page_dims(&self, idx: usize) -> Option<(f32, f32)> { self.page_sizes.get(idx).copied() }

    pub fn page_sizes(&self) -> Vec<(f32, f32)> { self.page_sizes.clone() }

    fn render_request(&self, idx: usize, max_w: u32, max_h: u32, crop: Option<RectF>) -> RenderRequest {
        RenderRequest {
            page: idx, width: max_w, height: max_h, fit: Fit::Contain,
            include_text: false, include_links: false, crop,
        }
    }

    /// 渲染单页为灰度图 + 文本层（输出位图像素坐标，自上而下）。
    pub fn render_page_full(&self, idx: usize, max_w: u32, max_h: u32, crop: Option<CropBox>) -> Result<(GrayImage, Vec<legado_doc::TextRun>)> {
        let crop = crop.map(|b| RectF::new(b.x0, b.y0, b.width(), b.height()));
        let mut req = self.render_request(idx, max_w, max_h, crop);
        req.include_text = true;
        let pi = self.doc.render_page(&req).map_err(|e| anyhow!("{e}"))?;
        Ok((doc_gray_to_ipc(pi.image), pi.text_runs))
    }

    /// 只渲染位图（不提取文字层），用于关闭「矢量文字层」时。
    pub fn render_page_plain(&self, idx: usize, max_w: u32, max_h: u32, crop: Option<CropBox>) -> Result<GrayImage> {
        let crop = crop.map(|b| RectF::new(b.x0, b.y0, b.width(), b.height()));
        let req = self.render_request(idx, max_w, max_h, crop);
        let pi = self.doc.render_page(&req).map_err(|e| anyhow!("{e}"))?;
        Ok(doc_gray_to_ipc(pi.image))
    }

    /// 渲染单页为灰度图（每次新建渲染缓存；常驻会话按页请求时用）。
    pub fn render_page_gray(&self, idx: usize, max_w: u32, max_h: u32) -> Result<GrayImage> {
        self.render_page_plain(idx, max_w, max_h, None)
    }

    /// 按目标尺寸 + 可选裁剪框渲染单页灰度。
    pub fn render_page_cropped(&self, idx: usize, max_w: u32, max_h: u32, crop: Option<CropBox>) -> Result<GrayImage> {
        self.render_page_plain(idx, max_w, max_h, crop)
    }

    /// 顺序渲染多页（复用同一个渲染缓存），回调返回 false 可提前停止。
    pub fn render_pages_stream<F>(&self, max_w: u32, max_h: u32, max_pages: Option<usize>, mut on_page: F) -> usize
    where
        F: FnMut(usize, Result<(GrayImage, u128)>) -> bool,
    {
        let pages = self.page_count();
        let n = match max_pages { Some(m) => pages.min(m), None => pages };
        let base = self.render_request(0, max_w, max_h, None);
        let Some(pdf) = self.doc.pdf() else {
            for i in 0..n {
                let t0 = Instant::now();
                let r = self.render_page_gray(i, max_w, max_h).map(|img| (img, t0.elapsed().as_millis()));
                if !on_page(i, r) { break; }
            }
            return n;
        };
        let mut last = Instant::now();
        let mut done = 0usize;
        pdf.render_pages_stream(&base, Some(n), |i, r| {
            let ms = last.elapsed().as_millis();
            last = Instant::now();
            done += 1;
            let mapped = r.map(|pi| (doc_gray_to_ipc(pi.image), ms)).map_err(|e| anyhow!("{e}"));
            on_page(i, mapped)
        });
        done
    }
}

/// 按 images.idx 的 page 规格在目标尺寸内渲染单页（默认渲染参数）。
/// PDF 页渲染后的文本块（输出位图像素坐标，自上而下），overlay=true 表示背景已将文字抹白、需阅读器重绘文字。
#[derive(Clone, Debug)]
pub struct PdfPageTextRun {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fs: f32,
    pub text: String,
    pub overlay: bool,
}

/// 文本块序列化为侧栏 JSON（阅读器按页读取叠加文本层）。
pub fn pdf_page_text_json(runs: &[PdfPageTextRun]) -> String {
    let arr: Vec<serde_json::Value> = runs.iter().map(|r| serde_json::json!({
        "x": r.x, "y": r.y, "w": r.w, "h": r.h, "fs": r.fs, "t": r.text, "o": r.overlay as u8
    })).collect();
    serde_json::json!({ "runs": arr }).to_string()
}

/// 把浅色底上的文字区域从位图抹白（由阅读器用矢量字体重绘），并收集文本块；深色底保留原位图文字。
fn whiten_and_collect(img: &mut GrayImage, runs: &[legado_doc::TextRun], can_overlay: bool) -> Vec<PdfPageTextRun> {
    let (w, h) = (img.w as i32, img.h as i32);
    let mut out: Vec<PdfPageTextRun> = Vec::new();
    if w <= 0 || h <= 0 { return out; }
    for r in runs {
        if r.text.trim().is_empty() || r.rect.width < 0.8 || r.rect.height < 0.8 { continue; }
        let rx0 = (r.rect.x.floor() as i32).clamp(0, w - 1);
        let ry0 = (r.rect.y.floor() as i32).clamp(0, h - 1);
        let rx1 = ((r.rect.x + r.rect.width).ceil() as i32).clamp(rx0 + 1, w);
        let ry1 = ((r.rect.y + r.rect.height).ceil() as i32).clamp(ry0 + 1, h);
        // 在文本矩形外圈 1~3 像素采样背景亮度
        let ex0 = (rx0 - 3).max(0); let ey0 = (ry0 - 3).max(0);
        let ex1 = (rx1 + 3).min(w); let ey1 = (ry1 + 3).min(h);
        let mut sum = 0u64; let mut cnt = 0u64;
        for y in ey0..ey1 {
            let row = (y as usize) * img.w;
            for x in ex0..ex1 {
                if x >= rx0 && x < rx1 && y >= ry0 && y < ry1 { continue; }
                sum += img.px[row + x as usize] as u64;
                cnt += 1;
            }
        }
        let avg = if cnt > 0 { sum / cnt } else { 0 };
        let overlay = can_overlay && avg >= 220;
        if overlay {
            let fx0 = (rx0 - 1).max(0); let fy0 = (ry0 - 1).max(0);
            let fx1 = (rx1 + 1).min(w); let fy1 = (ry1 + 1).min(h);
            for y in fy0..fy1 {
                let row = (y as usize) * img.w;
                for x in fx0..fx1 { img.px[row + x as usize] = 255; }
            }
        }
        out.push(PdfPageTextRun {
            x: r.rect.x, y: r.rect.y, w: r.rect.width, h: r.rect.height,
            fs: r.font_size.max(1.0), text: r.text.clone(), overlay,
        });
    }
    out
}

/// 文本块随页面旋转同步变换（与 rotate_gray 的像素映射一致）。
fn rotate_text_runs(runs: &mut [PdfPageTextRun], w: f32, h: f32, deg: u16) {
    match deg % 360 {
        90 => for r in runs.iter_mut() {
            let (x, y, rw, rh) = ((h - (r.y + r.h)).max(0.0), r.x.max(0.0), r.h, r.w);
            r.x = x; r.y = y; r.w = rw; r.h = rh;
        },
        180 => for r in runs.iter_mut() {
            let (x, y) = ((w - (r.x + r.w)).max(0.0), (h - (r.y + r.h)).max(0.0));
            r.x = x; r.y = y;
        },
        270 => for r in runs.iter_mut() {
            let (x, y, rw, rh) = (r.y.max(0.0), (w - (r.x + r.w)).max(0.0), r.h, r.w);
            r.x = x; r.y = y; r.w = rw; r.h = rh;
        },
        _ => {}
    }
}

/// 裁剪区域按自身宽高比适配到目标尺寸，避免输出位图小于显示尺寸被二次放大发虚。
fn crop_target_dims(doc: &PdfDoc, idx: usize, crop: CropBox, max_w: u32, max_h: u32) -> (u32, u32) {
    if let Some((pw, ph)) = doc.page_dims(idx) {
        let rw = pw * crop.width().max(0.001);
        let rh = ph * crop.height().max(0.001);
        if rw > 0.0 && rh > 0.0 {
            let (w, h) = target_dims(rw, rh, max_w as usize, max_h as usize);
            if w > 0 && h > 0 { return (w as u32, h as u32); }
        }
    }
    (max_w, max_h)
}

pub fn render_spec_page(doc: &PdfDoc, spec: &PageSpec, max_w: u32, max_h: u32) -> Result<(GrayImage, Option<String>)> {
    let (img, ns, _) = render_spec_page_opts(doc, spec, max_w, max_h, &PdfRenderOptions::default())?;
    Ok((img, ns))
}

/// 按书籍排版参数重渲染单页：裁剪/抹白文字、对比度亮度锐化二值化反色旋转，并返回文本层。
pub fn render_spec_page_opts(
    doc: &PdfDoc,
    spec: &PageSpec,
    max_w: u32,
    max_h: u32,
    opts: &PdfRenderOptions,
) -> Result<(GrayImage, Option<String>, Vec<PdfPageTextRun>)> {
    // 矢量文字层关闭时只渲染位图：不提取文字块、不抹白、不产出文本层
    let render_with = |w: u32, h: u32, crop: Option<CropBox>| -> Result<(GrayImage, Vec<PdfPageTextRun>)> {
        if opts.vector_text {
            let (mut img, runs) = doc.render_page_full(spec.idx, w, h, crop)?;
            let texts = whiten_and_collect(&mut img, &runs, opts.rotation % 360 == 0);
            Ok((img, texts))
        } else {
            let img = doc.render_page_plain(spec.idx, w, h, crop)?;
            Ok((img, Vec::new()))
        }
    };
    if opts.crop_enabled {
        if let Some(crop) = cropbox_from_spec(spec) {
            let (tw, th) = crop_target_dims(doc, spec.idx, crop, max_w, max_h);
            let (mut img, mut texts) = render_with(tw, th, Some(crop))?;
            let (w0, h0) = (img.w as f32, img.h as f32);
            let img = apply_render_options(img, opts);
            rotate_text_runs(&mut texts, w0, h0, opts.rotation % 360);
            return Ok((img, None, texts));
        }
        if spec.crop.is_none() {
            let base = doc.render_page_gray(spec.idx, spec.w, spec.h)?;
            let detected = detect_white_crop_with(&base, opts.crop_threshold, opts.crop_margin as usize);
            if let Some((left, top, cw, ch)) = detected {
                let ns = page_spec_with_crop(spec, left, top, cw, ch, base.w, base.h);
                let (mut img, mut texts) = match cropbox_from_spec(&ns) {
                    Some(crop) => {
                        let (tw, th) = crop_target_dims(doc, spec.idx, crop, max_w, max_h);
                        render_with(tw, th, Some(crop))?
                    }
                    None => render_with(max_w, max_h, None)?,
                };
                let (w0, h0) = (img.w as f32, img.h as f32);
                let img = apply_render_options(img, opts);
                rotate_text_runs(&mut texts, w0, h0, opts.rotation % 360);
                return Ok((img, Some(format_page_spec(&ns)), texts));
            }
        }
    }
    let (mut img, mut texts) = render_with(max_w, max_h, None)?;
    let (w0, h0) = (img.w as f32, img.h as f32);
    let img = apply_render_options(img, opts);
    rotate_text_runs(&mut texts, w0, h0, opts.rotation % 360);
    Ok((img, None, texts))
}

/// 按 images.idx 的 page 规格按需渲染指定页（默认渲染参数）。
pub fn extract_pdf_pages(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    updated_specs: &mut Vec<(String, String)>,
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>> {
    let (done, _) = extract_pdf_pages_opts(path, data_dir, targets, updated_specs, sink, &PdfRenderOptions::default())?;
    Ok(done)
}

/// 按书籍排版参数提取/重渲染 PDF 页并写入 sink（YDR1 灰度 raw），同时返回每页文本层 JSON。
pub fn extract_pdf_pages_opts(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    updated_specs: &mut Vec<(String, String)>,
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
    opts: &PdfRenderOptions,
) -> Result<(Vec<String>, Vec<(String, String)>)> {
    let doc = PdfDoc::open(path, data_dir, None)?;
    let mut done = Vec::new();
    let mut texts: Vec<(String, String)> = Vec::new();
    // 指定了目标视口物理像素时按屏幕实际像素渲染（避免先按规格尺寸渲染再被阅读器缩放发虚）
    let (view_w, view_h) = if opts.view_w > 0 && opts.view_h > 0 {
        (opts.view_w.min(MAX_SIDE), opts.view_h.min(MAX_SIDE))
    } else { (0, 0) };
    for (hash, spec_str) in targets {
        let Some(spec) = parse_page_spec(spec_str) else { continue };
        let (mw, mh) = if view_w > 0 && view_h > 0 { (view_w, view_h) } else { (spec.w, spec.h) };
        let rendered = render_spec_page_opts(&doc, &spec, mw, mh, opts);
        match rendered {
            Ok((img, new_spec, runs)) => {
                sink(hash, &img.encode_raw()).map_err(|e| anyhow!(e))?;
                texts.push((hash.clone(), pdf_page_text_json(&runs)));
                if let Some(ns) = new_spec {
                    if ns != *spec_str { updated_specs.push((hash.clone(), ns)); }
                }
                done.push(hash.clone());
            }
            Err(e) => eprintln!("pdf page {} render failed: {:#}", spec.idx, e),
        }
    }
    Ok((done, texts))
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn tiny_pdf() -> Vec<u8> {
        let content = b"BT /F1 24 Tf 72 700 Td (Hello PDF 123) Tj ET";
        let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
        objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
        objs.push((2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()));
        objs.push((3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec()));
        objs.push((4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content);
        stream.extend_from_slice(b"\nendstream");
        objs.push((5, stream));
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = [0usize; 6];
        for (n, body) in &objs {
            offs[*n] = out.len();
            out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for n in 1..=5 {
            out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", xref).as_bytes());
        out
    }

    pub(crate) fn outline_pdf() -> Vec<u8> {
        let content = b"BT /F1 20 Tf 72 700 Td (Page) Tj ET";
        let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
        objs.push((1, b"<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_vec()));
        objs.push((2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec()));
        let page = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 7 0 R >>".to_vec();
        objs.push((3, page.clone()));
        objs.push((4, page));
        objs.push((5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
        objs.push((6, b"<< /Type /Outlines /First 9 0 R /Last 10 0 R /Count 2 >>".to_vec()));
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content);
        stream.extend_from_slice(b"\nendstream");
        objs.push((7, stream));
        objs.push((9, b"<< /Title <FEFF7B2C4E007AE0> /Parent 6 0 R /Dest [3 0 R /Fit] /Next 10 0 R >>".to_vec()));
        objs.push((10, b"<< /Title <FEFF7B2C4E8C7AE0> /Parent 6 0 R /Prev 9 0 R /A << /S /GoTo /D [4 0 R /XYZ 0 842 0] >> >>".to_vec()));
        let max_obj = 10usize;
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = vec![0usize; max_obj + 1];
        for (n, body) in &objs {
            offs[*n] = out.len();
            out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", max_obj + 1).as_bytes());
        for n in 1..=max_obj {
            if offs[n] == 0 {
                out.extend_from_slice(b"0000000000 65535 f \n");
            } else {
                out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes());
            }
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", max_obj + 1, xref).as_bytes());
        out
    }

    #[test]
    fn pdf_outline_becomes_chapter_toc() {
        let dir = std::env::temp_dir().join(format!("legado-core-pdf-outline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("outline.pdf");
        std::fs::write(&path, outline_pdf()).unwrap();
        let parsed = parse_pdf_lazy(&path, &dir).unwrap();
        assert_eq!(parsed.chapters.len(), 2);
        assert_eq!(parsed.outline.len(), 2);
        assert_eq!(parsed.outline[0].title, "第一章");
        assert_eq!(parsed.outline[0].page, 0);
        assert_eq!(parsed.outline[1].title, "第二章");
        assert_eq!(parsed.outline[1].page, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_white_crop_finds_content_box() {
        let (w, h) = (100usize, 100usize);
        let mut px = vec![255u8; w * h];
        for y in 30..60 {
            for x in 20..70 { px[y * w + x] = 0; }
        }
        let img = GrayImage::new(w, h, px);
        let (x, y, cw, ch) = detect_white_crop(&img).expect("crop");
        assert!(x <= 20 && y <= 30, "box {} {} {} {}", x, y, cw, ch);
        assert!(x + cw >= 70 && y + ch >= 60, "box {} {} {} {}", x, y, cw, ch);
        assert!(cw < w && ch < h);
        // 空白页不裁剪
        assert!(detect_white_crop(&GrayImage::new(w, h, vec![255; w * h])).is_none());
    }

    #[test]
    fn parse_and_format_page_spec_roundtrip() {
        let s = "page:3:1272:1696:40:30:1200:1630";
        let p = parse_page_spec(s).expect("spec");
        assert_eq!((p.idx, p.w, p.h), (3, 1272, 1696));
        assert_eq!(p.crop, Some((40, 30, 1200, 1630)));
        assert_eq!(format_page_spec(&p), s);
        let legacy = parse_page_spec("page:0:1199:1696").expect("legacy");
        assert!(legacy.crop.is_none());
        assert_eq!(format_page_spec(&legacy), "page:0:1199:1696");
    }

    #[test]
    fn fill_stroke_text_collected_once() {
        let dir = std::env::temp_dir().join(format!("legado-core-pdf-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs.pdf");
        let content = b"BT /F1 24 Tf 72 700 Td 2 Tr (Hello PDF 123) Tj ET";
        let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
        objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
        objs.push((2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()));
        objs.push((3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec()));
        objs.push((4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content);
        stream.extend_from_slice(b"\nendstream");
        objs.push((5, stream));
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = [0usize; 6];
        for (n, body) in &objs {
            offs[*n] = out.len();
            out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for n in 1..=5 { out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes()); }
        out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", xref).as_bytes());
        std::fs::write(&path, out).unwrap();
        let doc = PdfDoc::open(&path, &dir, None).unwrap();
        let spec = parse_page_spec("page:0:595:842").unwrap();
        let (_img, _ns, runs) = render_spec_page_opts(&doc, &spec, 595, 842, &PdfRenderOptions::default()).unwrap();
        let joined: String = runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("|");
        assert_eq!(runs.len(), 1, "FillStroke should yield one run: {:?}", joined);
        assert!(runs[0].text.contains("Hello PDF 123") && !runs[0].text.contains("HHeell"), "duplicated: {:?}", runs[0].text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn render_spec_page_returns_text_runs() {
        let dir = std::env::temp_dir().join(format!("legado-core-pdf-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.pdf");
        std::fs::write(&path, tiny_pdf()).unwrap();
        let doc = PdfDoc::open(&path, &dir, None).unwrap();
        // 无裁剪与自动裁白边两条路径都应带文本层，且坐标换算到输出位图像素
        for spec_str in ["page:0:600:800", "page:0:1272:1696"] {
            let spec = parse_page_spec(spec_str).unwrap();
            let (_img, _ns, runs) = render_spec_page_opts(&doc, &spec, spec.w, spec.h, &PdfRenderOptions::default()).unwrap();
            assert!(!runs.is_empty(), "runs empty for {}", spec_str);
            let r = runs.iter().find(|r| r.text.contains("Hello")).expect("text missing");
            assert!(r.overlay, "light background text should be whiten-overlay");
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.w > 1.0 && r.h > 1.0 && r.fs > 1.0);
        }
        // 已缓存裁剪框分支同样带文本层
        let spec = parse_page_spec("page:0:600:800:60:40:500:300").unwrap();
        let (_img, _ns, runs) = render_spec_page_opts(&doc, &spec, spec.w, spec.h, &PdfRenderOptions::default()).unwrap();
        assert!(runs.iter().any(|r| r.text.contains("Hello")), "cropped runs missing");
        // 关闭矢量文字层：只渲染位图，不产出文本层，且位图保留原文字墨迹
        let mut off = PdfRenderOptions::default();
        off.vector_text = false;
        let (img, _ns, runs) = render_spec_page_opts(&doc, &spec, spec.w, spec.h, &off).unwrap();
        assert!(runs.is_empty(), "vector_text off should produce no runs");
        assert!(img.px.iter().any(|&p| p < 100), "bitmap should keep text ink when vector_text off");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_import_builds_image_chapters_and_extracts_page() {
        let dir = std::env::temp_dir().join(format!("legado-core-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.pdf");
        std::fs::write(&path, tiny_pdf()).unwrap();

        let parsed = parse_pdf_lazy(&path, &dir).unwrap();
        assert_eq!(parsed.chapters.len(), 1);
        assert_eq!(parsed.image_index.len(), 1);
        let m = legado_ipc::image::parse_marker(parsed.chapters[0].text.trim()).expect("marker");
        assert_eq!(m.hash, parsed.image_index[0].0);
        assert!(m.w <= PDF_PAGE_MAX_W && m.h <= PDF_PAGE_MAX_H);
        assert!(parsed.cover.as_ref().map(|c| c.w > 0 && c.h > 0).unwrap_or(false));

        // 首次提取：渲染整页 -> 检测白边 -> 按裁剪框裁剪，并把裁剪框记录进规格
        let mut got: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sink = |h: &str, raw: &[u8]| -> Result<(), String> {
            got.push((h.to_string(), raw.to_vec()));
            Ok(())
        };
        let mut updated: Vec<(String, String)> = Vec::new();
        // 位图模式（关闭矢量文字层）才应保留墨迹；默认矢量文字层会抹白位图文字
        let mut plain = PdfRenderOptions::default();
        plain.vector_text = false;
        let (done, _) = extract_pdf_pages_opts(&path, &dir, &parsed.image_index, &mut updated, &mut sink, &plain).unwrap();
        assert_eq!(done.len(), 1);
        assert_eq!(updated.len(), 1, "crop box should be recorded");
        let spec = parse_page_spec(&updated[0].1).expect("updated spec");
        assert!(spec.crop.is_some());
        assert_eq!(updated[0].1.split(':').count(), 8);
        let img = GrayImage::decode_raw(&got[0].1).expect("raw image");
        assert!(img.w < m.w && img.h < m.h, "cropped {}x{} vs {}x{}", img.w, img.h, m.w, m.h);
        assert!(img.px.iter().any(|&p| p < 128), "page should contain dark ink");

        // 再次提取：直接按已缓存裁剪框渲染，不重复检测，尺寸比例一致
        let mut got2: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sink2 = |h: &str, raw: &[u8]| -> Result<(), String> {
            got2.push((h.to_string(), raw.to_vec()));
            Ok(())
        };
        let mut updated2: Vec<(String, String)> = Vec::new();
        let targets = vec![(m.hash.to_string(), updated[0].1.clone())];
        let (done2, _) = extract_pdf_pages_opts(&path, &dir, &targets, &mut updated2, &mut sink2, &plain).unwrap();
        assert_eq!(done2.len(), 1);
        assert!(updated2.is_empty(), "cached crop box should be reused");
        let img2 = GrayImage::decode_raw(&got2[0].1).expect("raw image 2");
        assert!(img2.px.iter().any(|&p| p < 128));
        let r1 = img.w as f32 / img.h as f32;
        let r2 = img2.w as f32 / img2.h as f32;
        assert!((r1 - r2).abs() < 0.05, "aspect {} vs {}", r1, r2);

        // A：按目标尺寸重渲染裁剪区，输出不超过目标且仍是裁剪页
        let doc = PdfDoc::open(&path, &dir, None).unwrap();
        let (hi, ns, _) = render_spec_page_opts(&doc, &spec, 800, 1000, &plain).unwrap();
        assert!(ns.is_none(), "known crop should not re-detect");
        assert!(hi.w <= 800 && hi.h <= 1000 && hi.w > 1 && hi.h > 1);
        assert!(hi.px.iter().any(|&p| p < 128));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
