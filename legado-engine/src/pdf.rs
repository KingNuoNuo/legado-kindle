//! PDF 渲染入口（POC/接入）：渲染逻辑在 legado-core::pdf（hayro 纯 Rust 光栅化），
//! 这里提供引擎 IPC（pdf_open / pdf_render）与命令行基准（--pdf-bench）。
use anyhow::{anyhow, Result};
use legado_core::pdf::{GrayImage, PdfDoc};
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn cache_dir_of(root: &Path) -> PathBuf { root.join("cache") }

fn save_gray_png(img: &GrayImage, out: &Path) -> Result<u64> {
    if let Some(parent) = out.parent() { let _ = std::fs::create_dir_all(parent); }
    let im = image::GrayImage::from_raw(img.w as u32, img.h as u32, img.px.clone())
        .ok_or_else(|| anyhow!("灰度缓冲尺寸不匹配"))?;
    im.save(out).map_err(|e| anyhow!("写出 PNG 失败: {}", e))?;
    Ok(std::fs::metadata(out).map(|m| m.len()).unwrap_or(0))
}

// ---------------- 常驻进程内的 PDF 会话（逐页流式请求，复用已打开的文档） ----------------

thread_local! {
    static SESSION: RefCell<Option<(PathBuf, PdfDoc)>> = const { RefCell::new(None) };
}

pub struct PdfInfo {
    pub pages: usize,
    pub open_ms: u128,
    pub bytes: usize,
    pub page_sizes: Vec<(f32, f32)>,
}

pub fn session_open(path: &Path, root_dir: &Path, font: Option<&Path>) -> Result<PdfInfo> {
    SESSION.with(|cell| {
        let mut slot = cell.borrow_mut();
        let same = slot.as_ref().map(|(p, _)| p == path).unwrap_or(false);
        if !same {
            let doc = PdfDoc::open(path, &cache_dir_of(root_dir), font)?;
            *slot = Some((path.to_path_buf(), doc));
        }
        let (_, doc) = slot.as_ref().unwrap();
        Ok(PdfInfo {
            pages: doc.page_count(),
            open_ms: doc.open_ms,
            bytes: doc.file_len,
            page_sizes: doc.page_sizes(),
        })
    })
}

pub struct PageRender {
    pub width: usize,
    pub height: usize,
    pub render_ms: u128,
    pub png_bytes: u64,
}

pub fn session_render(path: &Path, page: usize, max_w: u32, max_h: u32, out_png: &Path) -> Result<PageRender> {
    SESSION.with(|cell| {
        let slot = cell.borrow();
        let (p, doc) = slot.as_ref().ok_or_else(|| anyhow!("PDF 未打开，先调用 pdf_open"))?;
        if p != path {
            return Err(anyhow!("当前会话打开的是 {}，不是 {}", p.display(), path.display()));
        }
        let t0 = Instant::now();
        let img = doc.render_page_gray(page, max_w, max_h)?;
        let render_ms = t0.elapsed().as_millis();
        let png_bytes = save_gray_png(&img, out_png)?;
        Ok(PageRender { width: img.w, height: img.h, render_ms, png_bytes })
    })
}

/// 命令行基准：legado-engine --pdf-bench <pdf> --out <dir> [--max-w 1272 --max-h 1696] [--pages N] [--font <ttf>]
/// 逐页渲染并即时打印耗时（流式输出），整本复用同一个 RenderCache。
pub fn bench(root_dir: &Path, pdf_path: &str, out_dir: &str, max_w: u32, max_h: u32, max_pages: Option<usize>, font: Option<&str>) -> Result<()> {
    let doc = PdfDoc::open(Path::new(pdf_path), &cache_dir_of(root_dir), font.map(Path::new))?;
    let pages = doc.page_count();
    println!("pdf_open pages={} open_ms={} bytes={} font={}", pages, doc.open_ms, doc.file_len, font.unwrap_or("-"));
    let _ = std::io::stdout().flush();
    std::fs::create_dir_all(out_dir)?;
    let n = match max_pages { Some(m) => pages.min(m), None => pages };
    let t_all = Instant::now();
    let mut ok_pages = 0usize;
    let mut fail_pages = 0usize;
    doc.render_pages_stream(max_w, max_h, Some(n), |i, r| {
        match r {
            Ok((img, ms)) => {
                let out = Path::new(out_dir).join(format!("page_{:03}.png", i));
                match save_gray_png(&img, &out) {
                    Ok(bytes) => {
                        ok_pages += 1;
                        println!("page={} w={} h={} render_ms={} png_bytes={}", i, img.w, img.h, ms, bytes);
                    }
                    Err(e) => { fail_pages += 1; println!("page={} png_error={:#}", i, e); }
                }
            }
            Err(e) => { fail_pages += 1; println!("page={} error={:#}", i, e); }
        }
        let _ = std::io::stdout().flush();
        true
    });
    let total = t_all.elapsed().as_millis();
    println!("pdf_done pages={} ok={} fail={} total_ms={} avg_ms={:.1}", n, ok_pages, fail_pages, total, total as f64 / n.max(1) as f64);
    Ok(())
}
