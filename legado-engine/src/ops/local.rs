use super::Ctx;
use crate::util::need_str;
use serde_json::{json, Value};
use std::path::Path;

/// 本地书籍导入/解析、封面图片落盘与本地备份（local-import feature）。
pub(super) fn handle(op: &str, ctx: &Ctx, req: &Value) -> anyhow::Result<Value> {
    let client = ctx.client;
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
            let book = legado_core::local_book::import_book_with_charset(&cache_dir, Path::new(&path), &rules, charset)?;
            Ok(serde_json::to_value(book)?)
        }
        "upgrade_local_book" => {
            let path = need_str(req, "path")?;
            let book_id = need_str(req, "book_id")?;
            legado_core::local_book::upgrade_local_book(&cache_dir, Path::new(&path), &book_id)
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
            legado_core::local_book::extract_book_images(&cache_dir, Path::new(&path), &book_id, &hashes, &protect)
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
            let timeout = crate::util::need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let bytes = client.fetch_bytes(&url, referer.as_deref(), timeout)?;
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
        other => Err(anyhow::anyhow!("unknown local op: {}", other)),
    }
}
