//! PDF 支持（hayro 纯 Rust 光栅化）：
//! 导入时把每页登记为「整页图片」章节（复用固定版式 EPUB 的正文图片管线），
//! 打开页面时由 extract_pdf_pages 按需把 PDF 页渲染成灰度 raw 写入 images/<hash>.bin。
use anyhow::{anyhow, bail, Context, Result};
use hayro::hayro_interpret::font::{FontData, FontQuery};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
pub use legado_ipc::image::GrayImage;
use legado_ipc::image::image_marker;
use legado_ipc::local_book::Chapter;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

/// 单页渲染目标上限（覆盖 7 寸 300PPI 的 1272×1696，小屏由阅读器缩放）
pub const PDF_PAGE_MAX_W: usize = 1272;
pub const PDF_PAGE_MAX_H: usize = 1696;
/// 单边像素硬上限（防畸形页面撑爆内存）
const MAX_SIDE: u32 = 2400;
/// 输入文件上限 256 MiB
const MAX_INPUT: u64 = 256 * 1024 * 1024;
/// 页数上限
const MAX_PAGES: usize = 20000;

pub struct ParsedPdf {
    pub chapters: Vec<Chapter>,
    pub image_index: Vec<(String, String)>,
    pub cover: Option<GrayImage>,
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

fn render_page_with<'a>(
    pdf: &'a Pdf,
    cache: &RenderCache<'a>,
    settings: &InterpreterSettings,
    idx: usize,
    max_w: u32,
    max_h: u32,
) -> Result<(GrayImage, u128)> {
    let max_w = max_w.clamp(16, MAX_SIDE);
    let max_h = max_h.clamp(16, MAX_SIDE);
    let pages = pdf.pages();
    let page = pages.get(idx).ok_or_else(|| anyhow!("页索引越界: {} (共 {} 页)", idx, pages.len()))?;
    let (pw, ph) = page.render_dimensions();
    if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 {
        return Err(anyhow!("页面尺寸非法: {}x{}", pw, ph));
    }
    let scale = (max_w as f32 / pw).min(max_h as f32 / ph);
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
    Ok((img, ms))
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

/// 导入时懒解析：只读页尺寸建目录/图片索引 + 渲染首页封面，不渲染正文页面。
pub fn parse_pdf_lazy(path: &Path, data_dir: &Path) -> Result<ParsedPdf> {
    let pdf = open_pdf(path)?;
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
    Ok(ParsedPdf { chapters, image_index, cover })
}

/// 按 images.idx 的 page:i:w:h 规格按需渲染指定页，写入 sink（YDR1 灰度 raw）。
pub fn extract_pdf_pages(
    path: &Path,
    data_dir: &Path,
    targets: &[(String, String)],
    sink: &mut dyn FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<Vec<String>> {
    let doc = PdfDoc::open(path, data_dir, None)?;
    let mut done = Vec::new();
    for (hash, spec) in targets {
        let Some(rest) = spec.strip_prefix("page:") else { continue };
        let mut it = rest.split(':');
        let Some(idx) = it.next().and_then(|s| s.parse::<usize>().ok()) else { continue };
        let w = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(PDF_PAGE_MAX_W as u32);
        let h = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(PDF_PAGE_MAX_H as u32);
        match doc.render_page_gray(idx, w, h) {
            Ok(img) => {
                sink(hash, &img.encode_raw()).map_err(|e| anyhow!(e))?;
                done.push(hash.clone());
            }
            Err(e) => eprintln!("pdf page {} render failed: {:#}", idx, e),
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_pdf() -> Vec<u8> {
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

        let mut got: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sink = |h: &str, raw: &[u8]| -> Result<(), String> {
            got.push((h.to_string(), raw.to_vec()));
            Ok(())
        };
        let done = extract_pdf_pages(&path, &dir, &parsed.image_index, &mut sink).unwrap();
        assert_eq!(done.len(), 1);
        let img = GrayImage::decode_raw(&got[0].1).expect("raw image");
        // hayro 内部按 (尺寸*scale) 截断，实际像素可能比标记尺寸少 1px，属正常
        assert!((img.w as i32 - m.w as i32).abs() <= 1 && (img.h as i32 - m.h as i32).abs() <= 1, "got {}x{}, marker {}x{}", img.w, img.h, m.w, m.h);
        assert!(img.px.iter().any(|&p| p < 128), "page should contain dark ink");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
