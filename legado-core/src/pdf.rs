//! PDF 支持（hayro 纯 Rust 光栅化）：
//! 导入时把每页登记为「整页图片」章节（复用固定版式 EPUB 的正文图片管线），
//! 打开页面时由 extract_pdf_pages 按需把 PDF 页渲染成灰度 raw 写入 images/<hash>.bin。
use anyhow::{anyhow, bail, Context, Result};
use hayro::hayro_interpret::font::{FontData, FontQuery};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, String as PdfString};
use hayro::hayro_syntax::xref::XRef;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
pub use legado_ipc::image::GrayImage;
use legado_ipc::image::{image_marker, PDF_RENDER_MAX_SIDE};
use legado_ipc::local_book::{Chapter, PdfOutlineItem, PdfRenderOptions};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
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

fn open_pdf(path: &Path) -> Result<Pdf> {
    let meta = std::fs::metadata(path).with_context(|| format!("读取 PDF 失败: {}", path.display()))?;
    if meta.len() > MAX_INPUT {
        bail!("PDF 过大: {} 字节（上限 {}）", meta.len(), MAX_INPUT);
    }
    let bytes = std::fs::read(path).with_context(|| format!("读取 PDF 失败: {}", path.display()))?;
    Pdf::new(Arc::new(bytes)).map_err(|e| {
        let s = e.to_string();
        if s.contains("decrypt") {
            anyhow!("PDF 已加密，需要口令（暂不支持）")
        } else {
            anyhow!("PDF 无法解析: {}", s)
        }
    })
}

/// 回退字体：优先环境变量 / 应用 assets / 设备自带中文宋体。
fn resolve_font_path(data_dir: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("LEGADO_PDF_FONT") {
        let pb = PathBuf::from(p);
        if pb.is_file() { return Some(pb); }
    }
    let root = data_dir.parent().unwrap_or(data_dir);
    let cands = [
        root.join("assets").join("pdf-font.ttf"),
        root.join("assets").join("ui-font.ttf"),
        data_dir.join("pdf-font.ttf"),
        PathBuf::from("/usr/java/lib/fonts/STSongMedium.ttf"),
        PathBuf::from("/usr/java/lib/fonts/STHeitiMedium.ttf"),
    ];
    cands.into_iter().find(|p| p.is_file())
}

static FONT_CACHE: OnceLock<Mutex<Option<(PathBuf, FontData)>>> = OnceLock::new();

fn load_fallback_font(data_dir: &Path) -> Option<(FontData, u32)> {
    let path = resolve_font_path(data_dir)?;
    let cache = FONT_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, d)) = guard.as_ref() {
        if p == &path { return Some((d.clone(), 0)); }
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            let d: FontData = Arc::new(bytes);
            *guard = Some((path, d.clone()));
            Some((d, 0))
        }
        Err(e) => {
            eprintln!("pdf fallback font load failed: {} ({})", path.display(), e);
            None
        }
    }
}

fn build_settings(cjk: Option<(FontData, u32)>) -> InterpreterSettings {
    InterpreterSettings {
        font_resolver: Arc::new(move |query| match query {
            FontQuery::Standard(s) => Some(s.get_font_data()),
            FontQuery::Fallback(f) => {
                if let Some((data, idx)) = &cjk {
                    // 未嵌入的 CJK 字体统一用回退字体（含拉丁字形）
                    return Some((data.clone(), *idx));
                }
                let sf = f.pick_standard_font();
                Some(sf.get_font_data())
            }
        }),
        ..Default::default()
    }
}

fn render_pixmap_gray(pix: &hayro::vello_cpu::Pixmap) -> GrayImage {
    let w = pix.width() as usize;
    let h = pix.height() as usize;
    let rgba = pix.data_as_u8_slice();
    let mut px = Vec::with_capacity(w * h);
    for p in rgba.chunks_exact(4) {
        let (r, g, b) = (p[0] as u32, p[1] as u32, p[2] as u32);
        px.push(((299 * r + 587 * g + 114 * b) / 1000) as u8);
    }
    GrayImage::new(w, h, px)
}

fn render_page_with_crop<'a>(
    pdf: &'a Pdf,
    cache: &RenderCache<'a>,
    settings: &InterpreterSettings,
    idx: usize,
    max_w: u32,
    max_h: u32,
    crop: Option<CropBox>,
) -> Result<(GrayImage, u128)> {
    let max_w = max_w.clamp(16, MAX_SIDE);
    let max_h = max_h.clamp(16, MAX_SIDE);
    let pages = pdf.pages();
    let page = pages.get(idx).ok_or_else(|| anyhow!("页索引越界: {} (共 {} 页)", idx, pages.len()))?;
    let (pw, ph) = page.render_dimensions();
    if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 {
        return Err(anyhow!("页面尺寸非法: {}x{}", pw, ph));
    }
    let (bx0, by0, bx1, by1) = match crop {
        Some(b) if b.width() > 0.0 && b.height() > 0.0 => (
            b.x0.clamp(0.0, 1.0), b.y0.clamp(0.0, 1.0),
            b.x1.clamp(0.0, 1.0), b.y1.clamp(0.0, 1.0),
        ),
        _ => (0.0, 0.0, 1.0, 1.0),
    };
    let (bx0, by0, bx1, by1) = if bx1 <= bx0 || by1 <= by0 {
        (0.0, 0.0, 1.0, 1.0)
    } else {
        (bx0, by0, bx1, by1)
    };
    let crop_w_pt = pw * (bx1 - bx0);
    let crop_h_pt = ph * (by1 - by0);
    if !(crop_w_pt > 0.0 && crop_h_pt > 0.0) {
        return Err(anyhow!("裁剪区域非法: {}x{}", crop_w_pt, crop_h_pt));
    }
    // 裁剪区等比适配目标尺寸；hayro 无平移矩阵，先整页渲染再像素裁剪
    let mut scale = (max_w as f32 / crop_w_pt).min(max_h as f32 / crop_h_pt);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(anyhow!("页面缩放比例非法: {}", scale));
    }
    // 限制裁剪前整页位图单边不超过硬上限，防止窄裁剪放大时内存暴涨
    let full_side = (pw * scale).max(ph * scale);
    if full_side > MAX_SIDE as f32 {
        scale *= MAX_SIDE as f32 / full_side;
    }
    let t0 = Instant::now();
    let pix = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hayro::render(
            page,
            cache,
            settings,
            &RenderSettings::default(),
            &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE },
        )
    }))
    .map_err(|_| anyhow!("渲染 panic（页面 {}）", idx))?;
    let ms = t0.elapsed().as_millis();
    let img = render_pixmap_gray(&pix);
    if img.w == 0 || img.h == 0 { return Err(anyhow!("渲染结果为空")); }
    let img = if (bx0, by0, bx1, by1) != (0.0, 0.0, 1.0, 1.0) {
        let sx0 = ((bx0 * img.w as f32).round() as usize).min(img.w.saturating_sub(1));
        let sy0 = ((by0 * img.h as f32).round() as usize).min(img.h.saturating_sub(1));
        let sx1 = ((bx1 * img.w as f32).round() as usize).clamp(sx0 + 1, img.w);
        let sy1 = ((by1 * img.h as f32).round() as usize).clamp(sy0 + 1, img.h);
        img.crop(sx0, sy0, sx1 - sx0, sy1 - sy0)
    } else {
        img
    };
    Ok((img, ms))
}

fn render_page_with<'a>(
    pdf: &'a Pdf,
    cache: &RenderCache<'a>,
    settings: &InterpreterSettings,
    idx: usize,
    max_w: u32,
    max_h: u32,
) -> Result<(GrayImage, u128)> {
    render_page_with_crop(pdf, cache, settings, idx, max_w, max_h, None)
}

/// 已打开的 PDF 文档（逐页渲染；bench 可跨页复用 RenderCache）。
pub struct PdfDoc {
    pub open_ms: u128,
    pub file_len: usize,
    pdf: Pdf,
    settings: InterpreterSettings,
}

impl PdfDoc {
    pub fn open(path: &Path, data_dir: &Path, font_override: Option<&Path>) -> Result<Self> {
        let t0 = Instant::now();
        let file_len = std::fs::metadata(path).map(|m| m.len() as usize).unwrap_or(0);
        let pdf = open_pdf(path)?;
        let cjk = match font_override {
            Some(fp) => std::fs::read(fp).ok().map(|b| { let d: FontData = Arc::new(b); (d, 0u32) }),
            None => load_fallback_font(data_dir),
        };
        Ok(Self { open_ms: t0.elapsed().as_millis(), file_len, pdf, settings: build_settings(cjk) })
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    pub fn page_dims(&self, idx: usize) -> Option<(f32, f32)> {
        self.pdf.pages().get(idx).map(|p| p.render_dimensions())
    }

    pub fn page_sizes(&self) -> Vec<(f32, f32)> {
        self.pdf.pages().iter().map(|p| p.render_dimensions()).collect()
    }

    /// 渲染单页为灰度图（每次新建 RenderCache；常驻会话按页请求时用）。
    pub fn render_page_gray(&self, idx: usize, max_w: u32, max_h: u32) -> Result<GrayImage> {
        let cache = RenderCache::new();
        render_page_with(&self.pdf, &cache, &self.settings, idx, max_w, max_h).map(|(img, _)| img)
    }

    /// 按目标尺寸 + 可选裁剪框渲染单页灰度。
    /// crop=None 时行为与 render_page_gray 完全一致；crop=Some(box) 时只输出裁剪区并等比适配 max_w x max_h。
    pub fn render_page_cropped(&self, idx: usize, max_w: u32, max_h: u32, crop: Option<CropBox>) -> Result<GrayImage> {
        let cache = RenderCache::new();
        render_page_with_crop(&self.pdf, &cache, &self.settings, idx, max_w, max_h, crop).map(|(img, _)| img)
    }

    /// 顺序渲染多页（复用同一个 RenderCache），回调返回 false 可提前停止。
    pub fn render_pages_stream<F>(&self, max_w: u32, max_h: u32, max_pages: Option<usize>, mut on_page: F) -> usize
    where
        F: FnMut(usize, Result<(GrayImage, u128)>) -> bool,
    {
        let pages = self.page_count();
        let n = match max_pages { Some(m) => pages.min(m), None => pages };
        let cache = RenderCache::new();
        let mut done = 0usize;
        for i in 0..n {
            let r = render_page_with(&self.pdf, &cache, &self.settings, i, max_w, max_h);
            done += 1;
            if !on_page(i, r) { break; }
        }
        done
    }
}

/// 解码 PDF 文本字符串（UTF-16BE/LE、UTF-8 或 PDFDocEncoding 近似）。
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
        // PDFDocEncoding 近似：控制区与 0x80-0xA0 常见印刷符号映射，其余按 Latin-1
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

/// 从可能为间接引用的字符串/名称对象取出字节（名称树键）。
fn dest_key_bytes<'a>(v: MaybeRef<Object<'a>>, xref: &'a XRef) -> Option<Vec<u8>> {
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

/// 目标数组（显式目标）首项通常为页对象间接引用，也兼容页索引/名称。
fn dest_page_from_array<'a>(
    arr: &Array<'a>,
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

/// 从字典的指定键解析目标页：数组 / 命名目标 / 间接目标字典 /D。
fn dest_from_dict<'a>(
    dict: &Dict<'a>,
    key: &[u8],
    xref: &'a XRef,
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

/// 解析命名目标值（可能为间接引用/数组/目标字典）。
fn dest_value_page<'a>(
    v: MaybeRef<Object<'a>>,
    xref: &'a XRef,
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

/// 递归收集 PDF /Names /Dests 名称树（键为字符串/名称，值为目标）。
fn collect_name_tree<'a>(
    node: &Dict<'a>,
    xref: &'a XRef,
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

/// 收集命名目标：目录 /Dests 字典与 /Names /Dests 名称树。
fn collect_named_dests<'a>(
    root: &Dict<'a>,
    xref: &'a XRef,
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

/// 解析单个大纲条目的目标页：/Dest 或 /A GoTo 动作。
fn outline_entry_page<'a>(
    item: &Dict<'a>,
    xref: &'a XRef,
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

/// 顺序遍历大纲树（First/Next，递归 First 子项）。
fn walk_outline<'a>(
    mut cur: Option<Dict<'a>>,
    depth: usize,
    xref: &'a XRef,
    page_refs: &HashMap<ObjectIdentifier, usize>,
    named: &HashMap<Vec<u8>, usize>,
    page_count: usize,
    out: &mut Vec<PdfOutlineItem>,
    visited: &mut HashSet<ObjectIdentifier>,
) {
    while let Some(item) = cur {
        if depth > 16 || out.len() >= 2000 { break; }
        if let Some(id) = item.obj_id() {
            if !visited.insert(id) { break; }
        }
        let title = item.get::<PdfString>(b"Title").map(|s| decode_pdf_text(s.as_bytes())).unwrap_or_default();
        if !title.is_empty() {
            if let Some(p) = outline_entry_page(&item, xref, page_refs, named) {
                if p < page_count {
                    let dup = out.last().map(|e| e.page == p && e.title == title).unwrap_or(false);
                    if !dup {
                        out.push(PdfOutlineItem { title, page: p, level: depth.min(4) as u8 });
                    }
                }
            }
        }
        if let Some(first) = item.get::<Dict>(b"First") {
            walk_outline(Some(first), depth + 1, xref, page_refs, named, page_count, out, visited);
        }
        cur = item.get::<Dict>(b"Next");
    }
}

/// 从 PDF 源文件解析内嵌大纲（旧书懒补目录用）。
pub fn extract_pdf_outline_from_path(path: &Path) -> Result<Vec<PdfOutlineItem>> {
    let pdf = open_pdf(path)?;
    Ok(extract_pdf_outline(&pdf))
}

/// 解析 PDF 内嵌书签/大纲（Catalog /Outlines），按文档顺序展开为章节目录（标题、0 基页索引）。
/// 无大纲或结构损坏时返回空列表，由调用方回退到按页目录。
pub fn extract_pdf_outline(pdf: &Pdf) -> Vec<PdfOutlineItem> {
    let xref = pdf.xref();
    let page_count = pdf.pages().len();
    if page_count == 0 { return Vec::new(); }
    let Some(root) = xref.get::<Dict>(xref.root_id()) else { return Vec::new(); };
    let Some(outlines) = root.get::<Dict>(b"Outlines") else { return Vec::new(); };
    let Some(first) = outlines.get::<Dict>(b"First") else { return Vec::new(); };
    let mut page_refs: HashMap<ObjectIdentifier, usize> = HashMap::new();
    for (i, p) in pdf.pages().iter().enumerate() {
        if let Some(id) = p.raw().obj_id() {
            page_refs.insert(id, i);
        }
    }
    let named = collect_named_dests(&root, xref, &page_refs);
    let mut out: Vec<PdfOutlineItem> = Vec::new();
    let mut visited: HashSet<ObjectIdentifier> = HashSet::new();
    if let Some(id) = outlines.obj_id() { visited.insert(id); }
    walk_outline(Some(first), 0, xref, &page_refs, &named, page_count, &mut out, &mut visited);
    out
}

/// 导入时懒解析：只读页尺寸建目录/图片索引 + 解析内嵌大纲 + 渲染首页封面，不渲染正文页面。
pub fn parse_pdf_lazy(path: &Path, data_dir: &Path) -> Result<ParsedPdf> {
    let pdf = open_pdf(path)?;
    let outline = extract_pdf_outline(&pdf);
    let pages = pdf.pages();
    let n = pages.len();
    if n == 0 { bail!("PDF 没有页面"); }
    if n > MAX_PAGES { bail!("PDF 页数过多: {}", n); }
    let mut chapters = Vec::with_capacity(n);
    let mut image_index = Vec::with_capacity(n);
    for (i, page) in pages.iter().enumerate() {
        let (pw, ph) = page.render_dimensions();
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
    }
    if chapters.is_empty() { bail!("PDF 没有有效页面"); }
    // 封面：首页缩略图（600×900 内），失败不影响导入
    let cover = {
        let settings = build_settings(load_fallback_font(data_dir));
        let cache = RenderCache::new();
        render_page_with(&pdf, &cache, &settings, 0, 600, 900).ok().map(|(img, _)| img)
    };
    Ok(ParsedPdf { chapters, image_index, cover, outline })
}

/// 按 images.idx 的 page 规格在目标尺寸内渲染单页（默认渲染参数）。
pub fn render_spec_page(doc: &PdfDoc, spec: &PageSpec, max_w: u32, max_h: u32) -> Result<(GrayImage, Option<String>)> {
    render_spec_page_opts(doc, spec, max_w, max_h, &PdfRenderOptions::default())
}

/// 按书籍排版参数重渲染单页：沿用/检测裁剪框，再应用对比度、亮度、锐化、二值化、反色、旋转。
pub fn render_spec_page_opts(
    doc: &PdfDoc,
    spec: &PageSpec,
    max_w: u32,
    max_h: u32,
    opts: &PdfRenderOptions,
) -> Result<(GrayImage, Option<String>)> {
    if opts.crop_enabled {
        if let Some(crop) = cropbox_from_spec(spec) {
            let img = doc.render_page_cropped(spec.idx, max_w, max_h, Some(crop))?;
            return Ok((apply_render_options(img, opts), None));
        }
        if spec.crop.is_none() {
            let base = doc.render_page_gray(spec.idx, spec.w, spec.h)?;
            let detected = detect_white_crop_with(&base, opts.crop_threshold, opts.crop_margin as usize);
            if let Some((left, top, cw, ch)) = detected {
                let ns = page_spec_with_crop(spec, left, top, cw, ch, base.w, base.h);
                let out = match cropbox_from_spec(&ns) {
                    Some(crop) => doc.render_page_cropped(spec.idx, max_w, max_h, Some(crop))?,
                    None => doc.render_page_gray(spec.idx, max_w, max_h)?,
                };
                return Ok((apply_render_options(out, opts), Some(format_page_spec(&ns))));
            }
        }
    }
    let img = doc.render_page_gray(spec.idx, max_w, max_h)?;
    Ok((apply_render_options(img, opts), None))
}

/// 按 images.idx 的 page 规格按需渲染指定页（默认渲染参数）。
pub fn extract_pdf_pages(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    updated_specs: &mut Vec<(String, String)>,
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>> {
    extract_pdf_pages_opts(path, data_dir, targets, updated_specs, sink, &PdfRenderOptions::default())
}

/// 按书籍排版参数提取/重渲染 PDF 页并写入 sink（YDR1 灰度 raw）。
/// 首次渲染某页时检测白边并把裁剪框规格放入 updated_specs 供调用方回写 images.idx；
/// 关闭自动裁边时不检测、不写裁剪规格。
pub fn extract_pdf_pages_opts(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    updated_specs: &mut Vec<(String, String)>,
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
    opts: &PdfRenderOptions,
) -> Result<Vec<String>> {
    let doc = PdfDoc::open(path, data_dir, None)?;
    let mut done = Vec::new();
    for (hash, spec_str) in targets {
        let Some(spec) = parse_page_spec(spec_str) else { continue };
        let rendered = render_spec_page_opts(&doc, &spec, spec.w, spec.h, opts);
        match rendered {
            Ok((img, new_spec)) => {
                sink(hash, &img.encode_raw()).map_err(|e| anyhow!(e))?;
                if let Some(ns) = new_spec {
                    if ns != *spec_str { updated_specs.push((hash.clone(), ns)); }
                }
                done.push(hash.clone());
            }
            Err(e) => eprintln!("pdf page {} render failed: {:#}", spec.idx, e),
        }
    }
    Ok(done)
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
        let done = extract_pdf_pages(&path, &dir, &parsed.image_index, &mut updated, &mut sink).unwrap();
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
        let done2 = extract_pdf_pages(&path, &dir, &targets, &mut updated2, &mut sink2).unwrap();
        assert_eq!(done2.len(), 1);
        assert!(updated2.is_empty(), "cached crop box should be reused");
        let img2 = GrayImage::decode_raw(&got2[0].1).expect("raw image 2");
        assert!(img2.px.iter().any(|&p| p < 128));
        let r1 = img.w as f32 / img.h as f32;
        let r2 = img2.w as f32 / img2.h as f32;
        assert!((r1 - r2).abs() < 0.05, "aspect {} vs {}", r1, r2);

        // A：按目标尺寸重渲染裁剪区，输出不超过目标且仍是裁剪页
        let doc = PdfDoc::open(&path, &dir, None).unwrap();
        let (hi, ns) = render_spec_page(&doc, &spec, 800, 1000).unwrap();
        assert!(ns.is_none(), "known crop should not re-detect");
        assert!(hi.w <= 800 && hi.h <= 1000 && hi.w > 1 && hi.h > 1);
        assert!(hi.px.iter().any(|&p| p < 128));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
