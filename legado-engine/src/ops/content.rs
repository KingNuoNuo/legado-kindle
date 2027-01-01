use super::Ctx;
use crate::util::{need_i32, need_source, need_str, pct_encode, valid_book_id, valid_hash};
use crate::workers::{CoverJob, PrefetchJob};
use legado_core::client::LegadoClient;
use legado_core::model::book_source::BookSource;
use legado_core::model::search::SearchBook;
use legado_core::parser::replace_rule_js::{apply_rules, ReplaceRuleStep};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_SEARCH_HITS: usize = 120;
const SEARCH_BATCH_DEADLINE_SECS: u64 = 30;

#[derive(Clone)]
struct SearchSourceProgress {
    url: String,
    name: String,
    status: u8,
    count: usize,
}

struct SearchProgress {
    key: String,
    total: usize,
    sources: Vec<SearchSourceProgress>,
    hits: Vec<Value>,
    ok: usize,
    fail: usize,
    unfinished: usize,
    done: usize,
    finished: bool,
}

fn write_search_progress(root_dir: &std::path::Path, state: &SearchProgress) {
    let dir = root_dir.join("cache");
    if std::fs::create_dir_all(&dir).is_err() { return; }
    let path = dir.join("search-progress.json");
    let tmp = dir.join(format!("search-progress.json.tmp.{}", std::process::id()));
    let value = json!({
        "key": state.key,
        "total": state.total,
        "done": state.done,
        "ok": state.ok,
        "fail": state.fail,
        "unfinished": state.unfinished,
        "finished": state.finished,
        "sources": state.sources.iter().map(|s| json!({"url": s.url, "name": s.name, "status": s.status, "count": s.count})).collect::<Vec<_>>(),
        "hits": state.hits,
    });
    if let Ok(text) = serde_json::to_string(&value) {
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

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
            let total = sources.len();
            let want = req.get("threads").and_then(|v| v.as_u64()).unwrap_or(16).clamp(1, 16) as usize;
            let workers = want.min(total.max(1));
            let mut src_states: Vec<SearchSourceProgress> = Vec::with_capacity(total);
            for sv in &sources {
                src_states.push(SearchSourceProgress {
                    url: sv.get("bookSourceUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: sv.get("bookSourceName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    status: 0,
                    count: 0,
                });
            }
            let state = Arc::new(Mutex::new(SearchProgress {
                key: key.clone(), total, sources: src_states, hits: Vec::new(),
                ok: 0, fail: 0, unfinished: 0, done: 0, finished: false,
            }));
            write_search_progress(root_dir, &state.lock().unwrap_or_else(|e| e.into_inner()));
            let next = Arc::new(AtomicUsize::new(0));
            let finished_flag = Arc::new(AtomicBool::new(false));
            let deadline = Instant::now() + Duration::from_secs(SEARCH_BATCH_DEADLINE_SECS);
            let (tx, rx) = mpsc::channel::<()>();
            for _ in 0..workers {
                let local_client = LegadoClient::clone(client);
                let key = key.clone();
                let sources = sources.clone();
                let state = state.clone();
                let next = next.clone();
                let finished_flag = finished_flag.clone();
                let tx = tx.clone();
                let root = root_dir.to_path_buf();
                let _ = std::thread::spawn(move || loop {
                    if finished_flag.load(Ordering::SeqCst) { break; }
                    let idx = next.fetch_add(1, Ordering::SeqCst);
                    if idx >= sources.len() { break; }
                    let source: BookSource = match serde_json::from_value(sources[idx].clone()) {
                        Ok(s) => s,
                        Err(e) => {
                            if !finished_flag.load(Ordering::SeqCst) {
                                let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
                                if idx < st.sources.len() { st.sources[idx].status = 3; }
                                st.fail += 1; st.done += 1;
                                write_search_progress(&root, &st);
                            }
                            eprintln!("search source parse failed: {}", e);
                            let _ = tx.send(());
                            continue;
                        }
                    };
                    let name = source.book_source_name.clone();
                    let base = source.book_source_url.clone();
                    if !finished_flag.load(Ordering::SeqCst) {
                        let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
                        if idx < st.sources.len() { st.sources[idx].status = 1; }
                    }
                    let res = local_client.search(&source, &key, 1);
                    if finished_flag.load(Ordering::SeqCst) { break; }
                    let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
                    if finished_flag.load(Ordering::SeqCst) { break; }
                    if idx < st.sources.len() {
                        match &res {
                            Ok(list) => { st.sources[idx].status = 2; st.sources[idx].count = list.len(); }
                            Err(_) => { st.sources[idx].status = 3; }
                        }
                    }
                    match res {
                        Ok(list) => {
                            st.ok += 1;
                            for b in list {
                                if b.name.trim().is_empty() { continue; }
                                if st.hits.len() >= MAX_SEARCH_HITS { break; }
                                st.hits.push(json!({
                                    "source_url": base,
                                    "source_name": name,
                                    "book": b,
                                }));
                            }
                        }
                        Err(e) => { st.fail += 1; eprintln!("search {} failed: {}", name, e); }
                    }
                    st.done += 1;
                    write_search_progress(&root, &st);
                    drop(st);
                    let _ = tx.send(());
                });
            }
            loop {
                let done_count = state.lock().unwrap_or_else(|e| e.into_inner()).done;
                if done_count >= total { break; }
                let now = Instant::now();
                if now >= deadline { break; }
                let wait = (deadline - now).min(Duration::from_millis(100));
                match rx.recv_timeout(wait) {
                    Ok(_) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            finished_flag.store(true, Ordering::SeqCst);
            drop(tx);
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            let mut unfinished = 0usize;
            for s in st.sources.iter_mut() {
                if s.status < 2 { s.status = 4; unfinished += 1; }
            }
            st.unfinished = unfinished;
            st.finished = true;
            write_search_progress(root_dir, &st);
            let result = json!({
                "hits": st.hits.clone(),
                "ok": st.ok,
                "fail": st.fail,
                "unfinished": unfinished,
            });
            Ok(result)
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
            let reverse_proxy = req.get("reverse_proxy").and_then(|v| v.as_bool()).unwrap_or(false);
            tx.send(CoverJob {
                url,
                referer,
                timeout,
                reverse_proxy,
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
            let rp_strategy = req.get("reverse_proxy_strategy").and_then(|v| v.as_str()).unwrap_or("fixed");
            // 旧客户端未发 enabled 字段：mode 非 off 视为启用
            let rp_enabled = req.get("reverse_proxy_enabled").and_then(|v| v.as_bool()).unwrap_or(rp_mode != "off");
            let rp = req.get("reverse_proxy").and_then(|v| v.as_str()).unwrap_or("");
            let rpk = req.get("reverse_proxy_key").and_then(|v| v.as_str()).unwrap_or("");
            let cfp = req.get("cf_proxy").and_then(|v| v.as_str()).unwrap_or("");
            let cfk = req.get("cf_proxy_key").and_then(|v| v.as_str()).unwrap_or("");
            client.configure_network(mode, proxy, ua, rp_mode, rp_enabled, rp, rpk, cfp, cfk, rp_strategy)
        }
        "apply_replace_js" => {
            let text = need_str(req, "text")?;
            let steps: Vec<ReplaceRuleStep> = serde_json::from_value(
                req.get("steps").cloned().unwrap_or(Value::Array(Vec::new()))
            )?;
            let out = apply_rules(&text, &steps).map_err(|e| anyhow::anyhow!(e))?;
            Ok(Value::String(out))
        }
        "dict_local" => {
            let path = need_str(req, "path")?;
            let key = req.get("key").and_then(|v| v.as_str()).unwrap_or("");
            if key.trim().is_empty() {
                let (name, count) = legado_core::dict::inspect_dict_file(&path).map_err(|e| anyhow::anyhow!(e))?;
                Ok(json!({ "name": name, "count": count }))
            } else {
                let values = legado_core::dict::lookup_local_dict(&path, key).map_err(|e| anyhow::anyhow!(e))?;
                Ok(json!({ "values": values }))
            }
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
