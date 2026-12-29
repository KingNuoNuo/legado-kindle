use super::Ctx;
use crate::util::{need_i32, need_source, need_str, pct_encode, valid_book_id, valid_hash};
use crate::workers::{CoverJob, PrefetchJob};
use legado_core::client::LegadoClient;
use legado_core::model::book_source::BookSource;
use legado_core::model::search::SearchBook;
use legado_core::parser::replace_rule_js::{apply_rules, ReplaceRuleStep};
use serde_json::{json, Value};

const MAX_SEARCH_HITS: usize = 120;

/// 联网搜索 / 书籍抓取 / 正文缓存等核心在线能力。
pub(super) fn handle(op: &str, ctx: &Ctx, req: &Value) -> anyhow::Result<Value> {
    let client = ctx.client;
    let root_dir = ctx.root_dir;
    match op {
        "search" => {
            let source = need_source(req)?;
            let key = need_str(req, "key")?;
            let page = need_i32(req, "page", 1);
            Ok(serde_json::to_value(client.search(&source, &key, page)?)?)
        }
        "explore" => {
            let source = need_source(req)?;
            let rule = need_str(req, "url_rule")?;
            let page = need_i32(req, "page", 1);
            Ok(serde_json::to_value(client.explore(&source, &rule, page)?)?)
        }
        "explore_kinds" => {
            let source = need_source(req)?;
            Ok(serde_json::to_value(client.explore_kinds(&source)?)?)
        }
        "book_info" => {
            let source = need_source(req)?;
            let book_url = need_str(req, "book_url")?;
            Ok(serde_json::to_value(client.book_info(&source, &book_url)?)?)
        }
        "chapter_list" => {
            let source = need_source(req)?;
            let toc_url = need_str(req, "toc_url")?;
            let book_url = need_str(req, "book_url")?;
            Ok(serde_json::to_value(client.chapter_list(&source, &toc_url, &book_url)?)?)
        }
        "content" => {
            let source = need_source(req)?;
            let chapter_url = need_str(req, "chapter_url")?;
            let book_url = need_str(req, "book_url")?;
            let book_name = need_str(req, "book_name").unwrap_or_default();
            let chapter_title = need_str(req, "chapter_title").unwrap_or_default();
            let chapter_index = need_i32(req, "chapter_index", 0);
            let text = client.content(&source, &chapter_url, &book_url, &book_name, &chapter_title, chapter_index)?;
            Ok(Value::String(text))
        }
        "book_bundle" => {
            // 一次请求同时取详情与目录；任一失败以字段形式返回，尽量不丢已有搜索结果信息。
            let source = need_source(req)?;
            let book_url = need_str(req, "book_url")?;
            let (info_val, info_err) = match client.book_info(&source, &book_url) {
                Ok(info) => (serde_json::to_value(info)?, Value::Null),
                Err(e) => (Value::Null, Value::String(e.to_string())),
            };
            let toc_url = info_val.get("tocUrl").and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty()).unwrap_or(&book_url).to_string();
            let (chapters_val, toc_err) = match client.chapter_list(&source, &toc_url, &book_url) {
                Ok(toc) => (serde_json::to_value(toc)?, Value::Null),
                Err(e) => (Value::Array(Vec::new()), Value::String(e.to_string())),
            };
            Ok(json!({
                "info": info_val,
                "info_error": info_err,
                "toc_url": toc_url,
                "chapters": chapters_val,
                "toc_error": toc_err,
            }))
        }
        "search_all" => {
            let key = need_str(req, "key")?;
            let sources = req.get("sources").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let indexed: Vec<(usize, Value)> = sources.into_iter().enumerate().collect();
            let total = indexed.len();
            let want = req.get("threads").and_then(|v| v.as_u64()).unwrap_or(2).clamp(1, 8) as usize;
            let workers = want.min(total.max(1));
            let chunk_size = (total + workers - 1) / workers.max(1);
            let mut per_thread: Vec<Vec<(usize, Result<(String, String, Vec<SearchBook>), String>)>> = Vec::new();
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for chunk in indexed.chunks(chunk_size.max(1)) {
                    let key_ref = &key;
                    handles.push(scope.spawn(move || {
                        let mut out: Vec<(usize, Result<(String, String, Vec<SearchBook>), String>)> = Vec::new();
                        let local_client = LegadoClient::clone(client);
                        for (idx, sv) in chunk {
                            let source: BookSource = match serde_json::from_value(sv.clone()) {
                                Ok(s) => s,
                                Err(e) => { out.push((*idx, Err(format!("search source parse failed: {}", e)))); continue; }
                            };
                            let name = source.book_source_name.clone();
                            let base = source.book_source_url.clone();
                            let res = local_client.search(&source, key_ref, 1)
                                .map(|list| (name.clone(), base.clone(), list))
                                .map_err(|e| format!("search {} failed: {}", name, e));
                            out.push((*idx, res));
                        }
                        out
                    }));
                }
                for h in handles {
                    match h.join() {
                        Ok(v) => per_thread.push(v),
                        Err(_) => eprintln!("search_all worker thread panicked"),
                    }
                }
            });
            let mut all: Vec<_> = per_thread.into_iter().flatten().collect();
            all.sort_by_key(|(idx, _)| *idx);
            let mut hits: Vec<Value> = Vec::new();
            let mut ok = 0usize;
            let mut fail = 0usize;
            for (_, res) in all {
                match res {
                    Ok((name, base, list)) => {
                        ok += 1;
                        for b in list {
                            if b.name.trim().is_empty() { continue; }
                            hits.push(json!({
                                "source_url": base,
                                "source_name": name,
                                "book": b,
                            }));
                        }
                    }
                    Err(e) => { fail += 1; eprintln!("{}", e); }
                }
                if hits.len() >= MAX_SEARCH_HITS { break; }
            }
            Ok(json!({ "hits": hits, "ok": ok, "fail": fail }))
        }
        "http_get" => {
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str());
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let text = client.fetch_text(&url, referer, timeout)?;
            Ok(Value::String(text))
        }
        "fetch_image" => {
            use base64::Engine as _;
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str());
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let bytes = client.fetch_bytes(&url, referer, timeout)?;
            Ok(Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)))
        }
        "fetch_image_cache" => {
            let tx = ctx.cover_tx.ok_or_else(|| anyhow::anyhow!("operation unavailable in this build: fetch_image_cache"))?;
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str()).map(str::to_string);
            let timeout = need_i32(req, "timeout", 8).clamp(1, 60) as u64;
            let hash = need_str(req, "hash")?;
            if !valid_hash(&hash) { return Err(anyhow::anyhow!("invalid hash")); }
            tx.send(CoverJob {
                url,
                referer,
                timeout,
                root_dir: root_dir.to_path_buf(),
                hash,
            }).map_err(|_| anyhow::anyhow!("cover worker unavailable"))?;
            Ok(json!({ "queued": true }))
        }
        "prefetch_content" => {
            let source = need_source(req)?;
            let chapter_url = need_str(req, "chapter_url")?;
            let book_url = need_str(req, "book_url")?;
            let book_name = need_str(req, "book_name").unwrap_or_default();
            let chapter_title = need_str(req, "chapter_title").unwrap_or_default();
            let chapter_index = need_i32(req, "chapter_index", -1);
            let book_id = need_str(req, "book_id")?;
            if !valid_book_id(&book_id) { return Err(anyhow::anyhow!("invalid book_id")); }
            if chapter_index < 0 { return Err(anyhow::anyhow!("invalid chapter_index")); }
            if chapter_url.trim().is_empty() { return Err(anyhow::anyhow!("empty chapter_url")); }
            ctx.prefetch_tx.send(PrefetchJob {
                source,
                chapter_url,
                book_url,
                book_name,
                chapter_title,
                chapter_index,
                book_id,
                root_dir: root_dir.to_path_buf(),
            }).map_err(|_| anyhow::anyhow!("prefetch worker unavailable"))?;
            Ok(json!({ "queued": true }))
        }
        "configure" => {
            let mode = req.get("proxy_mode").and_then(|v| v.as_str()).unwrap_or("system");
            let proxy = req.get("proxy").and_then(|v| v.as_str()).unwrap_or("");
            let ua = req.get("user_agent").and_then(|v| v.as_str()).map(|s| s.to_string());
            let rp_mode = req.get("reverse_proxy_mode").and_then(|v| v.as_str()).unwrap_or("");
            let rp = req.get("reverse_proxy").and_then(|v| v.as_str()).unwrap_or("");
            let rpk = req.get("reverse_proxy_key").and_then(|v| v.as_str()).unwrap_or("");
            let cfp = req.get("cf_proxy").and_then(|v| v.as_str()).unwrap_or("");
            let cfk = req.get("cf_proxy_key").and_then(|v| v.as_str()).unwrap_or("");
            client.configure_network(mode, proxy, ua, rp_mode, rp, rpk, cfp, cfk)
        }
        "apply_replace_js" => {
            let text = need_str(req, "text")?;
            let steps: Vec<ReplaceRuleStep> = serde_json::from_value(
                req.get("steps").cloned().unwrap_or(Value::Array(Vec::new()))
            )?;
            let out = apply_rules(&text, &steps).map_err(|e| anyhow::anyhow!(e))?;
            Ok(Value::String(out))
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
        other => Err(anyhow::anyhow!("unknown content op: {}", other)),
    }
}
