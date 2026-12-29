//! legado-engine（原 legado-titan）：独立后台进程，承载 legado-core 的网络抓取、书源规则与 QuickJS 沙盒。
//! 协议：stdin 每行一个 JSON 请求 {"id":n,"op":"...",...}；
//!       stdout 每行一个 JSON 响应 {"id":n,"ok":true,"result":...} 或 {"id":n,"ok":false,"error":"..."}。
//! stderr 直接透传日志。
use legado_core::client::LegadoClient;
use legado_core::model::book_source::BookSource;
use legado_core::parser::replace_rule_js::{apply_rules, ReplaceRuleStep};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod pdf;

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

fn write_search_progress(root_dir: &Path, state: &SearchProgress) {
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

/// 后台预取任务：由独立线程使用自己的 LegadoClient 抓下一章并写入
/// books/<book_id>/prefetch/<chapter>.json，不阻塞主请求循环。
struct PrefetchJob {
    source: BookSource,
    chapter_url: String,
    book_url: String,
    book_name: String,
    chapter_title: String,
    chapter_index: i32,
    book_id: String,
    root_dir: PathBuf,
}

/// 发现页封面后台抓取任务：由独立线程下载图片、解码缩放后直接落盘
/// explore-covers/<hash>.bin（失败写 .bad），主程序只读 raw 缓存。
struct CoverJob {
    url: String,
    referer: Option<String>,
    timeout: u64,
    reverse_proxy: bool,
    root_dir: PathBuf,
    hash: String,
}

fn valid_book_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_hash(h: &str) -> bool {
    h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn spawn_cover_worker() -> Sender<CoverJob> {
    let (tx, rx) = mpsc::channel::<CoverJob>();
    let _ = std::thread::Builder::new().name("engine-cover".to_string()).spawn(move || {
        let mut client: Option<LegadoClient> = None;
        for job in rx {
            if client.is_none() {
                match LegadoClient::new(&job.root_dir) {
                    Ok(c) => client = Some(c),
                    Err(e) => { eprintln!("cover init failed: {}", e); continue; }
                }
            }
            let c = client.as_ref().unwrap();
            let t0 = Instant::now();
            match c.fetch_bytes_ex(&job.url, job.referer.as_deref(), job.timeout, job.reverse_proxy) {
                Ok(bytes) if !bytes.is_empty() => {
                    let ok = legado_core::local_book::ingest_explore_cover(&job.root_dir.join("cache"), &job.hash, &bytes);
                    if !ok { eprintln!("cover decode {} failed", job.hash); }
                    eprintln!("cover fetch {} bytes={} ok={} ms={}", job.hash, bytes.len(), ok, t0.elapsed().as_millis());
                }
                Ok(_) => {
                    legado_core::local_book::mark_explore_cover_failed(&job.root_dir.join("cache"), &job.hash);
                    eprintln!("cover fetch {} empty ms={}", job.hash, t0.elapsed().as_millis());
                }
                Err(e) => {
                    legado_core::local_book::mark_explore_cover_failed(&job.root_dir.join("cache"), &job.hash);
                    eprintln!("cover fetch {} failed: {:#} ms={}", job.hash, e, t0.elapsed().as_millis());
                }
            }
        }
    });
    tx
}

fn spawn_prefetch_worker() -> Sender<PrefetchJob> {
    let (tx, rx) = mpsc::channel::<PrefetchJob>();
    let _ = std::thread::Builder::new().name("engine-prefetch".to_string()).spawn(move || {
        let mut client: Option<LegadoClient> = None;
        for job in rx {
            if client.is_none() {
                match LegadoClient::new(&job.root_dir) {
                    Ok(c) => client = Some(c),
                    Err(e) => { eprintln!("prefetch init failed: {}", e); continue; }
                }
            }
            let c = client.as_ref().unwrap();
            let t0 = Instant::now();
            match c.content(&job.source, &job.chapter_url, &job.book_url, &job.book_name, &job.chapter_title, job.chapter_index) {
                Ok(text) if !text.trim().is_empty() => {
                    let dir = job.root_dir.join("cache").join("books").join(&job.book_id).join("prefetch");
                    let path = dir.join(format!("{}.json", job.chapter_index));
                    let tmp = dir.join(format!("{}.json.tmp", job.chapter_index));
                    let payload = json!({
                        "url": job.chapter_url,
                        "title": job.chapter_title,
                        "text": text,
                    });
                    let mut ok = false;
                    if std::fs::create_dir_all(&dir).is_ok() {
                        if let Ok(s) = serde_json::to_string(&payload) {
                            if std::fs::write(&tmp, s.as_bytes()).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                                ok = true;
                            } else {
                                let _ = std::fs::remove_file(&tmp);
                            }
                        }
                    }
                    if ok {
                        eprintln!("prefetch ok book={} chapter={} ms={}", job.book_id, job.chapter_index, t0.elapsed().as_millis());
                    } else {
                        eprintln!("prefetch write failed book={} chapter={}", job.book_id, job.chapter_index);
                    }
                }
                Ok(_) => eprintln!("prefetch empty book={} chapter={}", job.book_id, job.chapter_index),
                Err(e) => eprintln!("prefetch failed book={} chapter={}: {:#}", job.book_id, job.chapter_index, e),
            }
        }
    });
    tx
}

fn need_str(req: &Value, key: &str) -> anyhow::Result<String> {
    req.get(key).and_then(|v| v.as_str()).map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("missing string field: {}", key))
}

fn need_i32(req: &Value, key: &str, default: i32) -> i32 {
    req.get(key).and_then(|v| v.as_i64()).map(|v| v as i32).unwrap_or(default)
}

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

/// 查询参数百分号编码（UTF-8），用于词典 {{key}} 替换。
fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn need_source(req: &Value) -> anyhow::Result<BookSource> {
    let v = req.get("source").cloned().ok_or_else(|| anyhow::anyhow!("missing source"))?;
    Ok(serde_json::from_value::<BookSource>(v)?)
}

fn handle(client: &LegadoClient, req: &Value, root_dir: &Path, prefetch_tx: &Sender<PrefetchJob>, cover_tx: &Sender<CoverJob>) -> anyhow::Result<Value> {
    let data_dir = root_dir.join("data");
    let cache_dir = root_dir.join("cache");
    let op = need_str(req, "op")?;
    match op.as_str() {
        "ping" => Ok(json!({ "pong": true, "pid": std::process::id() })),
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
        "fetch_image" => {
            use base64::Engine as _;
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str());
            let timeout = need_i32(req, "timeout", 20).clamp(1, 60) as u64;
            let bytes = client.fetch_bytes(&url, referer, timeout)?;
            Ok(Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)))
        }
        "fetch_image_cache" => {
            let url = need_str(req, "url")?;
            let referer = req.get("referer").and_then(|v| v.as_str()).map(str::to_string);
            let timeout = need_i32(req, "timeout", 8).clamp(1, 60) as u64;
            let hash = need_str(req, "hash")?;
            if !valid_hash(&hash) { return Err(anyhow::anyhow!("invalid hash")); }
            let reverse_proxy = req.get("reverse_proxy").and_then(|v| v.as_bool()).unwrap_or(false);
            cover_tx.send(CoverJob {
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
            prefetch_tx.send(PrefetchJob {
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
            let pdf_opts: legado_core::local_book::PdfRenderOptions = req.get("pdf_options").cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            legado_core::local_book::extract_book_images_opts(&cache_dir, Path::new(&path), &book_id, &hashes, &protect, &pdf_opts)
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
        other => Err(anyhow::anyhow!("unknown op: {}", other)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut root_dir = PathBuf::from("/mnt/us/legado-kindle");
    let mut bench_pdf: Option<String> = None;
    let mut bench_out = "/tmp/pdf-out".to_string();
    let mut bench_w: u32 = 1072;
    let mut bench_h: u32 = 1448;
    let mut bench_pages: Option<usize> = None;
    let mut bench_font: Option<String> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data" if i + 1 < args.len() => { root_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--pdf-bench" if i + 1 < args.len() => { bench_pdf = Some(args[i + 1].clone()); i += 2; }
            "--out" if i + 1 < args.len() => { bench_out = args[i + 1].clone(); i += 2; }
            "--max-w" if i + 1 < args.len() => { bench_w = args[i + 1].parse().unwrap_or(1072); i += 2; }
            "--max-h" if i + 1 < args.len() => { bench_h = args[i + 1].parse().unwrap_or(1448); i += 2; }
            "--pages" if i + 1 < args.len() => { bench_pages = args[i + 1].parse().ok(); i += 2; }
            "--font" if i + 1 < args.len() => { bench_font = Some(args[i + 1].clone()); i += 2; }
            _ => { i += 1; }
        }
    }
    if let Some(p) = bench_pdf {
        if let Err(e) = pdf::bench(&root_dir, &p, &bench_out, bench_w, bench_h, bench_pages, bench_font.as_deref()) {
            eprintln!("pdf bench failed: {:#}", e);
            std::process::exit(1);
        }
        return;
    }
    let client = match LegadoClient::new(&root_dir) {
        Ok(c) => c,
        Err(e) => { eprintln!("legado-engine init failed: {}", e); std::process::exit(1); }
    };
    let prefetch_tx = spawn_prefetch_worker();
    let cover_tx = spawn_cover_worker();
    eprintln!("legado-engine ready pid={} root={}", std::process::id(), root_dir.display());
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line { Ok(l) => l, Err(_) => break };
        if line.trim().is_empty() { continue; }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({"id": Value::Null, "ok": false, "error": format!("bad request json: {}", e)});
                let _ = writeln!(out, "{}", resp);
                let _ = out.flush();
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let resp = match handle(&client, &req, &root_dir, &prefetch_tx, &cover_tx) {
            Ok(result) => json!({"id": id, "ok": true, "result": result}),
            Err(e) => json!({"id": id, "ok": false, "error": format!("{:#}", e)}),
        };
        if writeln!(out, "{}", resp).is_err() { break; }
        if out.flush().is_err() { break; }
    }
}
