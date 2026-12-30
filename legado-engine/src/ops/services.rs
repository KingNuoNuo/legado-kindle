use super::Ctx;
use crate::pdf;
use crate::util::{need_i32, need_str, pct_encode};
use serde_json::{json, Value};
use std::path::Path;

/// 解析 WebDAV PROPFIND 的 multistatus XML，返回 [{name, is_dir, size}]。
fn parse_dav_entries(xml: &str) -> Vec<Value> {
    fn percent_decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out: Vec<u8> = Vec::with_capacity(b.len());
        let mut i = 0usize;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() {
                let hi = (b[i + 1] as char).to_digit(16);
                let lo = (b[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) { out.push((h * 16 + l) as u8); i += 3; continue; }
            }
            out.push(b[i]); i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    fn unescape(s: &str) -> String {
        s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'")
    }
    let lower = xml.to_ascii_lowercase();
    let mut out: Vec<Value> = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<d:response").or_else(|| lower[pos..].find("<response")) {
        let start = pos + rel;
        let end = lower[start..].find("</d:response").or_else(|| lower[start..].find("</response")).map(|e| start + e).unwrap_or(xml.len());
        let block = &xml[start..end];
        let bl = block.to_ascii_lowercase();
        let href = bl.find("href").and_then(|h| {
            let rest = &block[h + 4..];
            let gt = rest.find('>')?;
            let tail = &rest[gt + 1..];
            let lt = tail.find('<')?;
            Some(tail[..lt].trim().to_string())
        }).unwrap_or_default();
        let is_dir = bl.contains("collection");
        let size = bl.find("getcontentlength").and_then(|h| {
            let rest = &block[h..];
            let gt = rest.find('>')?;
            let tail = &rest[gt + 1..];
            let lt = tail.find('<')?;
            tail[..lt].trim().parse::<u64>().ok()
        }).unwrap_or(0);
        let clean = unescape(&href);
        let trimmed = clean.trim_end_matches('/');
        let name = percent_decode(trimmed.rsplit('/').next().unwrap_or(""));
        if !name.is_empty() {
            out.push(json!({ "name": name, "is_dir": is_dir, "size": size }));
        }
        pos = if end > start { end + 1 } else { start + 1 };
        if pos >= lower.len() { break; }
    }
    out
}

/// 低频外部服务：应用更新、远程书库、反馈、WebDAV、在线封面检索（services feature）。
pub(super) fn handle(op: &str, ctx: &Ctx, req: &Value) -> anyhow::Result<Value> {
    let client = ctx.client;
    let root_dir = ctx.root_dir;
    let cache_dir = ctx.cache_dir();
    let data_dir = ctx.data_dir();
    match op {
        "update_check" => {
            let url = need_str(req, "url")?;
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let text = client.fetch_text_update(&url, timeout)?;
            Ok(Value::String(text))
        }
        "update_install" => {
            let url = need_str(req, "url")?;
            let sha256 = req.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
            let size = req.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let version: Vec<u32> = req.get("version")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as u32).collect())
                .unwrap_or_default();
            let timeout = need_i32(req, "timeout", 300).clamp(10, 600) as u64;
            legado_core::update::install_from_url(client, root_dir, &url, sha256, size, &version, timeout)
        }
        "fnreader" => {
            let action = need_str(req, "action")?;
            let base = need_str(req, "base")?;
            let token = req.get("token").and_then(|v| v.as_str()).unwrap_or("");
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u32;
            legado_core::service::fnreader::handle(&action, &base, token, &params, timeout)
        }
        "opds" => {
            let action = need_str(req, "action")?;
            let base = need_str(req, "base")?;
            let username = req.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let password = req.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let timeout = need_i32(req, "timeout", 20).clamp(1, 120) as u32;
            let opds_dir = root_dir.join("import").join("opds");
            legado_core::service::opds::handle(&action, &base, username, password, &params, timeout, Some(opds_dir.as_path()))
        }
        "bookorbit" => {
            let action = need_str(req, "action")?;
            let base = need_str(req, "base")?;
            let api_key = req.get("api_key").and_then(|v| v.as_str()).unwrap_or("");
            let koreader_user = req.get("koreader_user").and_then(|v| v.as_str()).unwrap_or("");
            let koreader_key = req.get("koreader_key").and_then(|v| v.as_str()).unwrap_or("");
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let timeout = need_i32(req, "timeout", 20).clamp(1, 120) as u32;
            let bo_dir = root_dir.join("import").join("bookorbit");
            legado_core::service::bookorbit::handle(&action, &base, api_key, koreader_user, koreader_key, &params, timeout, Some(cache_dir.as_path()), Some(bo_dir.as_path()))
        }
        "feedback_submit" => {
            let url = need_str(req, "url")?;
            let body = need_str(req, "body")?;
            let device_id = req.get("device_id").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let (st, text) = client.feedback_request("POST", &url, device_id, "", Some(body), timeout)?;
            Ok(json!({ "status": st, "body": text }))
        }
        "feedback_query" => {
            let url = need_str(req, "url")?;
            let device_id = req.get("device_id").and_then(|v| v.as_str()).unwrap_or("");
            let token = req.get("token").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let (st, text) = client.feedback_request("GET", &url, device_id, token, None, timeout)?;
            Ok(json!({ "status": st, "body": text }))
        }
        "feedback_delete" => {
            let url = need_str(req, "url")?;
            let device_id = req.get("device_id").and_then(|v| v.as_str()).unwrap_or("");
            let token = req.get("token").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let (st, text) = client.feedback_request("DELETE", &url, device_id, token, None, timeout)?;
            Ok(json!({ "status": st, "body": text }))
        }
        "webdav" => {
            let action = need_str(req, "action")?;
            let url = need_str(req, "url")?;
            let account = req.get("account").and_then(|v| v.as_str()).unwrap_or("");
            let password = req.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = need_i32(req, "timeout", 20).clamp(1, 120) as u64;
            match action.as_str() {
                "mkdir" => {
                    let (st, _) = client.webdav_request("MKCOL", &url, account, password, None, "", timeout)?;
                    if (200..300).contains(&st) || st == 405 { Ok(json!({ "status": st })) }
                    else { Err(anyhow::anyhow!("MKCOL HTTP {}", st)) }
                }
                "upload" => {
                    let path = need_str(req, "file")?;
                    let bytes = std::fs::read(&path)?;
                    let (st, _) = client.webdav_request("PUT", &url, account, password, Some(bytes), "", timeout)?;
                    if (200..300).contains(&st) { Ok(json!({ "status": st })) }
                    else { Err(anyhow::anyhow!("PUT HTTP {}", st)) }
                }
                "download" => {
                    let path = need_str(req, "file")?;
                    let (st, bytes) = client.webdav_request("GET", &url, account, password, None, "", timeout)?;
                    if st == 200 { std::fs::write(&path, &bytes)?; Ok(json!({ "status": st, "size": bytes.len() })) }
                    else { Err(anyhow::anyhow!("GET HTTP {}", st)) }
                }
                "delete" => {
                    let (st, _) = client.webdav_request("DELETE", &url, account, password, None, "", timeout)?;
                    if (200..300).contains(&st) || st == 404 { Ok(json!({ "status": st })) }
                    else { Err(anyhow::anyhow!("DELETE HTTP {}", st)) }
                }
                "list" => {
                    let body = br#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/></d:prop></d:propfind>"#.to_vec();
                    let (st, bytes) = client.webdav_request("PROPFIND", &url, account, password, Some(body), "1", timeout)?;
                    if !((200..300).contains(&st)) { return Err(anyhow::anyhow!("PROPFIND HTTP {}", st)); }
                    let xml = String::from_utf8_lossy(&bytes).to_string();
                    let entries = parse_dav_entries(&xml);
                    Ok(json!({ "status": st, "entries": entries }))
                }
                other => Err(anyhow::anyhow!("unknown webdav action: {}", other)),
            }
        }
        "cover_online" => {
            let book_id = need_str(req, "book_id")?;
            let title = need_str(req, "title")?;
            let author = req.get("author").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = need_i32(req, "timeout", 15).clamp(1, 30) as u64;
            legado_core::service::cover_search::fetch_cover(client, &cache_dir, &book_id, &title, author, timeout)
        }
        "cover_candidates" => {
            let title = need_str(req, "title")?;
            let author = req.get("author").and_then(|v| v.as_str()).unwrap_or("");
            let paths: Vec<String> = req.get("paths")
                .and_then(|v| v.as_array())
                .map(|items| items.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let cover_url = req.get("cover_url").and_then(|v| v.as_str()).unwrap_or("");
            let cover_referer = req.get("cover_referer").and_then(|v| v.as_str()).unwrap_or("");
            let cover_reverse_proxy = req.get("cover_reverse_proxy").and_then(|v| v.as_bool()).unwrap_or(false);
            let timeout = need_i32(req, "timeout", 12).clamp(1, 25) as u64;
            legado_core::service::cover_search::collect_candidates(client, &cache_dir, &title, author, &paths, cover_url, cover_referer, cover_reverse_proxy, timeout)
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
        "dict_lookup" => {
            let url_rule = need_str(req, "url_rule")?;
            let show_rule = req.get("show_rule").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let key = need_str(req, "key")?;
            let timeout = need_i32(req, "timeout", 15).clamp(1, 60) as u64;
            let key_enc = pct_encode(key.trim());
            let url = url_rule.replace("{{key}}", &key_enc).replace("%s", &key_enc);
            let html = client.fetch_text(&url, None, timeout)?;
            let show = show_rule.trim();
            let show = if show.is_empty() { "tag.body@all" } else { show };
            let values = legado_core::parser::rule_engine::RuleEngine::eval_rule_on(show, &html, &url, true);
            Ok(json!({ "url": url, "values": values }))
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
        other => Err(anyhow::anyhow!("unknown service op: {}", other)),
    }
}
