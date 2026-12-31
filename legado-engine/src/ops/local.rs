use super::Ctx;
use crate::pdf;
use crate::util::{need_i32, need_str};
use serde_json::{json, Value};
use std::path::Path;

/// 本地书籍导入/解析、封面图片落盘与本地备份（local-import feature）。
pub(super) fn handle(op: &str, ctx: &Ctx, req: &Value) -> anyhow::Result<Value> {
    let client = ctx.client;
    let root_dir = ctx.root_dir;
    let cache_dir = ctx.cache_dir();
    let data_dir = ctx.data_dir();
    match op {
        "import_book" => {
            let path = need_str(req, "path")?;
            let rules: Vec<String> = req.get("txt_rules")
                .and_then(|v| v.as_array())
                .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let charset = req.get("charset").and_then(|v| v.as_str()).unwrap_or("");
            let target_id = req.get("target_id").and_then(|v| v.as_str()).unwrap_or("");
            let reflow: Option<legado_core::local_book::DocReflowOptions> = req.get("reflow").cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let book = legado_core::local_book::import_book_with_charset_into_opts(
                &cache_dir, Path::new(&path), &rules, charset, target_id, reflow.as_ref(),
            )?;
            Ok(serde_json::to_value(book)?)
        }
        "reflow_chapter_pages" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            let chapter = req.get("chapter").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let reflow: Option<legado_core::local_book::DocReflowOptions> = req.get("reflow").cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let t = std::time::Instant::now();
            let r = legado_core::local_book::reflow_chapter_pages(&cache_dir, Path::new(&path), &book_id, chapter, reflow.as_ref());
            eprintln!("reflow_chapter_pages {} ch={} ms={}", book_id, chapter, t.elapsed().as_millis());
            r
        }
        "upgrade_local_book" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            let reflow: Option<legado_core::local_book::DocReflowOptions> = req.get("reflow").cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let t = std::time::Instant::now();
            let r = legado_core::local_book::upgrade_local_book_opts(&cache_dir, Path::new(&path), &book_id, reflow.as_ref());
            eprintln!("upgrade_local_book {} ms={}", book_id, t.elapsed().as_millis());
            r
        }
        "pdf_set_reflow" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            let enable = req.get("enable").and_then(|v| v.as_bool()).unwrap_or(false);
            let t = std::time::Instant::now();
            let r = legado_core::local_book::pdf_set_reflow_mode(&cache_dir, Path::new(&path), &book_id, enable);
            eprintln!("pdf_set_reflow {} enable={} ms={}", book_id, enable, t.elapsed().as_millis());
            r
        }
        "extract_epub_cover" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            Ok(json!(legado_core::local_book::extract_epub_cover(&cache_dir, Path::new(&path), &book_id)?))
        }
        "extract_book_images" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            let list = |key: &str| -> Vec<String> {
                req.get(key).and_then(|v| v.as_array())
                    .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default()
            };
            let hashes = list("hashes");
            let protect = list("protect");
            let pdf_opts: legado_core::local_book::PdfRenderOptions = req.get("pdf_options").cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let reflow: Option<legado_core::local_book::DocReflowOptions> = req.get("reflow").cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let t = std::time::Instant::now();
            let r = legado_core::local_book::extract_book_images_opts(&cache_dir, Path::new(&path), &book_id, &hashes, &protect, &pdf_opts, reflow.as_ref());
            eprintln!("extract_book_images {} n={} ms={}", book_id, hashes.len(), t.elapsed().as_millis());
            r
        }
        "render_pdf_page" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            let hash = need_str(req, "hash")?;
            let width = req.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let height = req.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let pdf_opts: legado_core::local_book::PdfRenderOptions = req.get("pdf_options").cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            legado_core::local_book::render_pdf_page_opts(&cache_dir, Path::new(&path), &book_id, &hash, width, height, &pdf_opts)
        }
        "extract_pdf_outline" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            legado_core::local_book::extract_pdf_outline_file(&cache_dir, Path::new(&path), &book_id)
        }
        "cover_from_file" => {
            let book_id = need_str(req, "book_id")?;
            let path = need_str(req, "path")?;
            let bytes = std::fs::read(&path).map_err(|e| anyhow::anyhow!("读取封面图片失败: {}", e))?;
            let saved = legado_core::local_book::save_cover_bytes(&cache_dir, &book_id, &bytes);
            Ok(json!(saved))
        }
        "cover_from_url" => {
            let book_id = need_str(req, "book_id")?;
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str()).map(str::to_string);
            let reverse_proxy = req.get("reverse_proxy").and_then(|v| v.as_bool()).unwrap_or(false);
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let bytes = client.fetch_bytes_ex(&url, referer.as_deref(), timeout, reverse_proxy)?;
            let saved = legado_core::local_book::save_cover_bytes(&cache_dir, &book_id, &bytes);
            Ok(json!(saved))
        }
        "image_png" => {
            use base64::Engine as _;
            let path = need_str(req, "path")?;
            let png = legado_core::local_book::encode_png_file(Path::new(&path))?;
            Ok(Value::String(base64::engine::general_purpose::STANDARD.encode(png)))
        }
        "backup_create" => {
            let target = need_str(req, "target")?;
            let files: Vec<String> = req.get("files")
                .and_then(|v| v.as_array())
                .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let count = legado_core::backup::create_backup(&data_dir, Path::new(&target), &files)?;
            Ok(json!(count))
        }
        "backup_restore" => {
            let zip_path = need_str(req, "zip_path")?;
            let files: Vec<String> = req.get("files")
                .and_then(|v| v.as_array())
                .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let (restored, config) = legado_core::backup::restore_backup(&data_dir, Path::new(&zip_path), &files)?;
            Ok(json!({ "restored": restored, "config": config }))
        }
        "pdf_open" => {
            let path = need_str(req, "path")?;
            let font = req.get("font").and_then(|v| v.as_str()).map(|s| s.to_string());
            let info = pdf::session_open(Path::new(&path), root_dir, font.as_deref().map(Path::new))?;
            Ok(json!({
                "pages": info.pages,
                "open_ms": info.open_ms,
                "bytes": info.bytes,
                "page_sizes": info.page_sizes,
            }))
        }
        "pdf_render" => {
            let path = need_str(req, "path")?;
            let page = need_i32(req, "page", 0).max(0) as usize;
            let max_w = need_i32(req, "width", 1072).max(16) as u32;
            let max_h = need_i32(req, "height", 1448).max(16) as u32;
            let out = need_str(req, "out")?;
            let r = pdf::session_render(Path::new(&path), page, max_w, max_h, Path::new(&out))?;
            Ok(json!({
                "page": page,
                "width": r.width,
                "height": r.height,
                "render_ms": r.render_ms,
                "png_bytes": r.png_bytes,
            }))
        }
        other => Err(anyhow::anyhow!("unknown local op: {}", other)),
    }
}
