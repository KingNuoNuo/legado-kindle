//! BookOrbit 书库客户端：REST API（API Key）书架/封面/下载 + KOReader kosync 兼容进度同步。
//!
//! 协议要点（对照 BookOrbit v3.10–v3.12 源码）：
//! - REST：\`GET {base}/api/v1/health|auth/me|app-info|libraries\`，
//!   \`POST /api/v1/books/query\`（page 从 0 起、size ≤100），\`GET /api/v1/books/{id}\`，
//!   \`GET /api/v1/books/{id}/thumbnail|cover\`，\`GET /api/v1/books/files/{fileId}/download\`；
//!   认证 \`Authorization: Bearer bok_…\`（需 LibraryDownload 权限才能下载）；
//! - 进度：KOReader kosync 兼容端点 \`GET /koreader/users/auth\`、\`GET /koreader/syncs/progress/{digest}\`、
//!   \`PUT /koreader/syncs/progress\`，头 \`x-auth-user\` + \`x-auth-key = md5(密码)\`；
//!   \`digest\` = KOReader \`util.partialMD5(file)\`（偏移 1024<<(2*i) 各读 1024 字节后 MD5）；
//! - 全部直连（\`no_proxy\`），与飞牛书库 / OPDS 一致。

use crate::local_book::save_cover_bytes;
use anyhow::{anyhow, bail, Context, Result};
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_TIMEOUT_SECS: u32 = 20;
const MAX_TIMEOUT_SECS: u32 = 120;
const MAX_ERROR_BODY: usize = 120;
const MAX_BOOKS: usize = 500;
const PAGE_SIZE: usize = 100;
const MAX_PAGES: usize = 10;
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const READABLE_FORMATS: [&str; 6] = ["epub", "azw3", "mobi", "txt", "html", "azw"];

fn now_ts() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn effective_timeout(timeout: u32) -> u32 {
    if timeout == 0 { DEFAULT_TIMEOUT_SECS } else { timeout.min(MAX_TIMEOUT_SECS) }
}

/// 规范化 BookOrbit 地址：去空白与末尾 \`/\`，剥离 \`/api/v1\`、\`/api/v1/koreader\`、\`/api/v1/opds\` 后缀；只接受 http/https。
pub fn normalize_base(input: &str) -> Result<String> {
    let mut b = input.trim().to_string();
    loop {
        while b.ends_with('/') { b.pop(); }
        let mut stripped = false;
        for suffix in ["/api/v1/koreader", "/api/v1/opds", "/api/v1"] {
            if b.ends_with(suffix) && b.len() > suffix.len() {
                b.truncate(b.len() - suffix.len());
                stripped = true;
                break;
            }
        }
        if !stripped { break; }
    }
    while b.ends_with('/') { b.pop(); }
    if b.is_empty() { bail!("BookOrbit 地址为空"); }
    let low = b.to_ascii_lowercase();
    if !low.starts_with("http://") && !low.starts_with("https://") {
        bail!("BookOrbit 地址需以 http:// 或 https:// 开头");
    }
    Ok(b)
}

fn api(base: &str, path: &str) -> String {
    format!("{}/api/v1{}", base, path)
}

fn client(secs: u32) -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(secs as u64))
        .connect_timeout(Duration::from_secs(secs.min(10) as u64))
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .no_proxy()
        .build()
        .context("创建 BookOrbit HTTP 客户端失败")
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars { out.push('…'); break; }
        out.push(ch);
    }
    out
}

fn md5_hex(s: &str) -> String {
    hex::encode(Md5::digest(s.as_bytes()))
}

/// KOReader \`util.partialMD5(filepath)\`：i=-1..=10 时 seek 到 \`1024 << (2*i)\`（i=-1 为 256），
/// 每次最多读 1024 字节（读不到即停），按顺序拼接后取 MD5 十六进制。
pub fn partial_md5(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path).with_context(|| format!("打开文件失败: {}", path.display()))?;
    let mut hasher = Md5::new();
    let mut sample = [0u8; 1024];
    for i in -1i32..=10 {
        let shift = 2 * i;
        let offset: u64 = if shift >= 0 { 1024u64 << shift } else { 1024u64 >> (-shift) };
        f.seek(SeekFrom::Start(offset)).with_context(|| format!("文件定位失败: {}", path.display()))?;
        let mut n = 0usize;
        while n < sample.len() {
            match f.read(&mut sample[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(anyhow!("读取文件失败: {e}")),
            }
        }
        if n == 0 { break; }
        hasher.update(&sample[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn send_err(url: &str, secs: u32, err: reqwest::Error) -> anyhow::Error {
    if err.is_timeout() {
        anyhow!("BookOrbit 请求超时（{} 秒）", secs)
    } else if err.is_connect() {
        anyhow!("连不上 BookOrbit 服务器（{}）：{}", url, truncate(&err.to_string(), MAX_ERROR_BODY))
    } else {
        anyhow!("BookOrbit 请求失败：{}", truncate(&err.to_string(), MAX_ERROR_BODY))
    }
}

fn map_http_error(status: u16, body: &str, what: &str, koreader: bool) -> anyhow::Error {
    let low = body.to_ascii_lowercase();
    match status {
        401 => {
            if koreader { anyhow!("BookOrbit {what}失败：KOReader 用户名或密码错误（401）") }
            else { anyhow!("BookOrbit {what}失败：API Key 无效或已过期（401）") }
        }
        403 => {
            if low.contains("api_key_read_only") {
                anyhow!("BookOrbit {what}失败：API Key 为只读，需要「读取与写入」权限（403）")
            } else if low.contains("librarydownload") || low.contains("download") {
                anyhow!("BookOrbit {what}失败：API Key 缺少下载权限（403）")
            } else if low.contains("sync is disabled") {
                anyhow!("BookOrbit {what}失败：KOReader 同步已关闭（403）")
            } else {
                anyhow!("BookOrbit {what}失败：无权访问（403）{}", snippet(body))
            }
        }
        404 => anyhow!("BookOrbit {what}失败：资源不存在（404）{}", snippet(body)),
        429 => anyhow!("BookOrbit {what}失败：请求过于频繁，请稍后再试（429）"),
        _ => {
            if (300..400).contains(&status) {
                anyhow!("BookOrbit {what}失败：地址被重定向（HTTP {status}），请检查 base_url 或反代配置")
            } else if snippet(body).is_empty() {
                anyhow!("BookOrbit {what}失败：HTTP {status}")
            } else {
                anyhow!("BookOrbit {what}失败：HTTP {status}{}", snippet(body))
            }
        }
    }
}

fn snippet(body: &str) -> String {
    let raw = body.trim().replace(['\r', '\n'], " ");
    let msg = serde_json::from_str::<Value>(body.trim()).ok()
        .and_then(|v| {
            v.get("message").or_else(|| v.get("error")).map(|m| match m {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
        })
        .unwrap_or(raw);
    let t = truncate(msg.trim(), MAX_ERROR_BODY);
    if t.is_empty() { String::new() } else { format!("：{t}") }
}

fn finish_response(resp: reqwest::blocking::Response, secs: u32, what: &str, koreader: bool) -> Result<reqwest::blocking::Response> {
    let status = resp.status().as_u16();
    if (200..300).contains(&status) { return Ok(resp); }
    let text = resp.text().unwrap_or_default();
    let _ = secs;
    Err(map_http_error(status, &text, what, koreader))
}

fn read_json(resp: reqwest::blocking::Response, what: &str) -> Result<Value> {
    let text = resp.text().map_err(|e| anyhow!("读取 BookOrbit {what}响应失败: {e}"))?;
    if text.trim().is_empty() { return Ok(Value::Null); }
    serde_json::from_str(&text).map_err(|_| anyhow!("BookOrbit {what}返回的不是 JSON（可能被反向代理登录页拦截）"))
}

fn api_request(
    client: &reqwest::blocking::Client,
    method: &str,
    url: &str,
    api_key: &str,
    body: Option<&Value>,
    secs: u32,
    what: &str,
) -> Result<reqwest::blocking::Response> {
    let timeout = Duration::from_secs(secs as u64);
    let mut rb = match method {
        "POST" => client.post(url).timeout(timeout),
        _ => client.get(url).timeout(timeout),
    };
    rb = rb.header("Accept", "application/json");
    if !api_key.trim().is_empty() { rb = rb.header("Authorization", format!("Bearer {}", api_key.trim())); }
    if let Some(b) = body { rb = rb.json(b); }
    let resp = rb.send().map_err(|e| send_err(url, secs, e))?;
    finish_response(resp, secs, what, false)
}

fn api_get_json(client: &reqwest::blocking::Client, url: &str, api_key: &str, secs: u32, what: &str) -> Result<Value> {
    let resp = api_request(client, "GET", url, api_key, None, secs, what)?;
    read_json(resp, what)
}

fn api_post_json(client: &reqwest::blocking::Client, url: &str, api_key: &str, body: &Value, secs: u32, what: &str) -> Result<Value> {
    let resp = api_request(client, "POST", url, api_key, Some(body), secs, what)?;
    read_json(resp, what)
}

fn koreader_request(
    client: &reqwest::blocking::Client,
    method: &str,
    url: &str,
    user: &str,
    key: &str,
    body: Option<&Value>,
    secs: u32,
    what: &str,
) -> Result<reqwest::blocking::Response> {
    let timeout = Duration::from_secs(secs as u64);
    let mut rb = match method {
        "PUT" => client.put(url).timeout(timeout),
        "POST" => client.post(url).timeout(timeout),
        _ => client.get(url).timeout(timeout),
    };
    rb = rb
        .header("Accept", "application/json")
        .header("x-auth-user", user.trim())
        .header("x-auth-key", md5_hex(key.trim()));
    if let Some(b) = body { rb = rb.json(b); }
    let resp = rb.send().map_err(|e| send_err(url, secs, e))?;
    finish_response(resp, secs, what, true)
}

fn permission_strings(v: Option<&Value>) -> Option<Vec<String>> {
    let v = v?;
    match v {
        Value::Null => None,
        Value::Array(a) => Some(a.iter().filter_map(|x| match x {
            Value::String(s) => Some(s.clone()),
            Value::Object(o) => o.get("name").and_then(Value::as_str)
                .or_else(|| o.get("key").and_then(Value::as_str))
                .or_else(|| o.get("permission").and_then(Value::as_str))
                .map(str::to_string),
            _ => None,
        }).collect()),
        Value::Object(o) => Some(o.iter().filter(|(_, v)| v.as_bool() != Some(false)).map(|(k, _)| k.clone()).collect()),
        Value::String(s) => Some(vec![s.clone()]),
        _ => None,
    }
}

fn value_id(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

fn author_names(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| match x {
            Value::String(s) => Some(s.trim().to_string()),
            Value::Object(o) => o.get("name").and_then(Value::as_str).map(|s| s.trim().to_string()),
            _ => None,
        }).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("、"),
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn norm_format(s: &str) -> String {
    let l = s.trim().trim_start_matches('.').to_ascii_lowercase();
    match l.as_str() {
        "htm" | "xhtml" => "html".to_string(),
        other => other.to_string(),
    }
}

fn is_readable_format(fmt: &str) -> bool {
    READABLE_FORMATS.contains(&fmt)
}

fn pick_readable_format(formats: &[String]) -> Option<String> {
    for want in ["epub", "azw3", "mobi", "txt", "html", "azw"] {
        if formats.iter().any(|f| f == want) { return Some(want.to_string()); }
    }
    None
}

fn names_from(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push = |s: &str, out: &mut Vec<String>| {
        let t = s.trim();
        if !t.is_empty() && !out.iter().any(|x| x == t) { out.push(t.to_string()); }
    };
    match v {
        Some(Value::String(s)) => push(s, &mut out),
        Some(Value::Array(a)) => for x in a {
            match x {
                Value::String(s) => push(s, &mut out),
                Value::Object(o) => {
                    if let Some(s) = o.get("name").and_then(Value::as_str) { push(s, &mut out); }
                    if let Some(s) = o.get("series").and_then(|s| s.get("name")).and_then(Value::as_str) { push(s, &mut out); }
                }
                _ => {}
            }
        },
        Some(Value::Object(o)) => {
            if let Some(s) = o.get("name").and_then(Value::as_str) { push(s, &mut out); }
        }
        _ => {}
    }
    out
}

fn extract_series(item: &Value) -> Vec<String> {
    let mut out = names_from(item.get("seriesName"));
    for key in ["series", "seriesMemberships"] {
        for name in names_from(item.get(key)) {
            if !out.iter().any(|x| x == &name) { out.push(name); }
        }
    }
    out
}

fn extract_genres(item: &Value) -> Vec<String> {
    let mut out = names_from(item.get("genres"));
    for key in ["tags", "genreNames"] {
        for name in names_from(item.get(key)) {
            if !out.iter().any(|x| x == &name) { out.push(name); }
        }
    }
    out
}

fn map_book_card(item: &Value, filter_ids: &[i64], library_names: &HashMap<i64, String>, coll_map: &HashMap<String, Vec<String>>) -> Option<Value> {
    let raw_id = item.get("id").or_else(|| item.get("bookId"))?;
    let remote_id = value_id(Some(raw_id))?;
    if !filter_ids.is_empty() {
        if let Some(lid) = item.get("libraryId").and_then(Value::as_i64) {
            if !filter_ids.contains(&lid) { return None; }
        }
    }
    let title = item.get("title").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if title.is_empty() { return None; }
    let author = author_names(item.get("authors"));
    let intro = item.get("description").or_else(|| item.get("intro")).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let mut formats: Vec<String> = Vec::new();
    if let Some(arr) = item.get("formats").or_else(|| item.get("availableFormats")).and_then(Value::as_array) {
        for x in arr {
            if let Some(s) = x.as_str() { formats.push(norm_format(s)); }
            else if let Some(s) = x.get("format").and_then(Value::as_str) { formats.push(norm_format(s)); }
        }
    }
    if formats.is_empty() {
        if let Some(arr) = item.get("files").and_then(Value::as_array) {
            for f in arr {
                if let Some(s) = f.get("format").or_else(|| f.get("extension")).and_then(Value::as_str) {
                    formats.push(norm_format(s));
                }
            }
        }
    }
    formats.sort();
    formats.dedup();
    let readable = formats.is_empty() || formats.iter().any(|f| is_readable_format(f));
    let format = pick_readable_format(&formats)
        .unwrap_or_else(|| formats.first().cloned().unwrap_or_else(|| "epub".to_string()));
    let library_id = item.get("libraryId").and_then(Value::as_i64).unwrap_or(0);
    let library_name = item.get("libraryName").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
        .or_else(|| library_names.get(&library_id).cloned())
        .unwrap_or_default();
    let series = extract_series(item);
    let collections = coll_map.get(&remote_id).cloned().unwrap_or_default();
    let genres = extract_genres(item);
    Some(json!({
        "remoteId": remote_id,
        "title": title,
        "author": author,
        "intro": intro,
        "format": format,
        "formats": formats,
        "readable": readable,
        "libraryId": library_id,
        "libraryName": library_name,
        "series": series,
        "collections": collections,
        "genres": genres,
    }))
}

fn file_id_of(f: &Value) -> Option<String> {
    let raw = f.get("id").or_else(|| f.get("fileId"))?;
    value_id(Some(raw))
}

fn file_format_of(f: &Value) -> String {
    f.get("format").or_else(|| f.get("extension")).or_else(|| f.get("fileFormat"))
        .and_then(Value::as_str).map(norm_format).unwrap_or_default()
}

fn choose_file(files: &[Value], want: &str) -> Option<(String, String)> {
    let mut cands: Vec<(String, String, u8, bool)> = Vec::new();
    for f in files {
        let Some(id) = file_id_of(f) else { continue; };
        let fmt = file_format_of(f);
        let rank = match fmt.as_str() {
            "epub" => 0, "azw3" => 1, "mobi" => 2, "azw" => 2, "txt" => 3, "html" => 4, _ => continue,
        };
        let primary = f.get("isPrimary").or_else(|| f.get("primary")).or_else(|| f.get("isPrimaryFile"))
            .and_then(Value::as_bool).unwrap_or(false);
        cands.push((id, fmt, rank, primary));
    }
    let want = norm_format(want);
    if !want.is_empty() {
        if let Some(c) = cands.iter().find(|c| c.1 == want) {
            return Some((c.0.clone(), c.1.clone()));
        }
    }
    cands.sort_by_key(|c| (if c.3 { 0 } else { 1 }, c.2));
    cands.into_iter().next().map(|c| (c.0, c.1))
}

/// 测试连接：health → auth/me → app-info → libraries（+ 可选 KOReader 进度凭据校验）。
pub fn info(base: &str, api_key: &str, koreader_user: &str, koreader_key: &str, secs: u32) -> Result<Value> {
    let base = normalize_base(base)?;
    let client = client(secs)?;
    let health = api_get_json(&client, &api(&base, "/health"), "", secs, "健康检查")?;
    if health.get("status").and_then(Value::as_str) != Some("ok") {
        bail!("BookOrbit 服务未就绪（health: {}）", truncate(&health.to_string(), 60));
    }
    let me = api_get_json(&client, &api(&base, "/auth/me"), api_key, secs, "认证检查")?;
    let app = api_get_json(&client, &api(&base, "/app-info"), api_key, secs, "版本信息")?;
    let libs = api_get_json(&client, &api(&base, "/libraries"), api_key, secs, "书库列表").unwrap_or(Value::Null);
    let version = app.get("version").and_then(Value::as_str).unwrap_or("").to_string();
    let features = app.get("features").cloned().unwrap_or(json!([]));
    let username = me.get("username").and_then(Value::as_str)
        .or_else(|| me.get("user").and_then(|u| u.get("username")).and_then(Value::as_str))
        .unwrap_or("").to_string();
    let auth_method = me.get("authenticationMethod").and_then(Value::as_str).unwrap_or("").to_string();
    let perms = permission_strings(me.get("permissions"));
    let superuser = me.get("isSuperuser").and_then(Value::as_bool).unwrap_or(false)
        || me.get("user").and_then(|u| u.get("isSuperuser")).and_then(Value::as_bool).unwrap_or(false);
    let download_ok = match &perms {
        None => true,
        Some(list) => superuser || list.iter().any(|p| p.to_ascii_lowercase().contains("download")),
    };
    let libraries_count = libs.as_array().map(|a| a.len()).unwrap_or(0);
    let koreader_ok = if !koreader_user.trim().is_empty() && !koreader_key.is_empty() {
        match koreader_request(&client, "GET", &api(&base, "/koreader/users/auth"), koreader_user, koreader_key, None, secs, "进度凭据检查") {
            Ok(resp) => read_json(resp, "进度凭据检查").map(|v| {
                v.get("authorized").and_then(Value::as_str) == Some("OK") || v.get("username").and_then(Value::as_str).is_some()
            }).unwrap_or(false),
            Err(_) => false,
        }
    } else { false };
    Ok(json!({
        "base": base,
        "version": version,
        "features": features,
        "username": username,
        "authentication_method": auth_method,
        "permissions": perms.unwrap_or_default(),
        "download_ok": download_ok,
        "libraries_count": libraries_count,
        "koreader_ok": koreader_ok,
    }))
}

/// 拉取书架：libraries + books/query 分页（最多 500 本）。
pub fn shelf(base: &str, api_key: &str, params: &Value, secs: u32) -> Result<Value> {
    let base = normalize_base(base)?;
    let client = client(secs)?;
    let libs = api_get_json(&client, &api(&base, "/libraries"), api_key, secs, "书库列表").unwrap_or(json!([]));
    let filter_ids: Vec<i64> = params.get("library_ids").and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))).collect())
        .unwrap_or_default();
    let mut library_names: HashMap<i64, String> = HashMap::new();
    if let Some(arr) = libs.as_array() {
        for l in arr {
            if let Some(id) = l.get("id").and_then(Value::as_i64) {
                let name = l.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if !name.is_empty() { library_names.insert(id, name); }
            }
        }
    }
    // 收藏夹与成员：读 Key 可访问；失败不影响书架
    let mut collections_out: Vec<Value> = Vec::new();
    let mut coll_map: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(cols) = api_get_json(&client, &api(&base, "/collections"), api_key, secs, "收藏夹列表") {
        if let Some(arr) = cols.as_array() {
            for c in arr.iter().take(20) {
                let Some(cid) = c.get("id").and_then(Value::as_i64) else { continue; };
                let cname = c.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if cname.is_empty() { continue; }
                collections_out.push(json!({ "id": cid, "name": cname }));
                let curl = api(&base, &format!("/collections/{}/books?page=0&size=100", cid));
                if let Ok(cv) = api_get_json(&client, &curl, api_key, secs, "收藏夹书目") {
                    let items = cv.get("items").or_else(|| cv.get("books")).and_then(Value::as_array).cloned()
                        .or_else(|| cv.as_array().cloned()).unwrap_or_default();
                    for it in &items {
                        if let Some(rid) = value_id(it.get("id").or_else(|| it.get("bookId"))) {
                            let list = coll_map.entry(rid).or_default();
                            if !list.iter().any(|x| x == &cname) { list.push(cname.clone()); }
                        }
                    }
                }
            }
        }
    }
    let mut books: Vec<Value> = Vec::new();
    let mut page = 0i64;
    let mut total = 0i64;
    while (page as usize) < MAX_PAGES && books.len() < MAX_BOOKS {
        let body = json!({
            "sort": [{ "field": "addedAt", "dir": "desc" }],
            "pagination": { "page": page, "size": PAGE_SIZE }
        });
        let v = api_post_json(&client, &api(&base, "/books/query"), api_key, &body, secs, "书目查询")?;
        if let Some(t) = v.get("total").and_then(Value::as_i64) { total = t; }
        let items = v.get("items").or_else(|| v.get("books")).and_then(Value::as_array).cloned().unwrap_or_default();
        if items.is_empty() { break; }
        for item in &items {
            if books.len() >= MAX_BOOKS { break; }
            if let Some(card) = map_book_card(item, &filter_ids, &library_names, &coll_map) { books.push(card); }
        }
        page += 1;
        if total > 0 && page * PAGE_SIZE as i64 >= total { break; }
        if items.len() < PAGE_SIZE { break; }
    }
    let libraries: Vec<Value> = libs.as_array().map(|a| a.iter().map(|l| json!({
        "id": l.get("id").and_then(Value::as_i64).unwrap_or(0),
        "name": l.get("name").and_then(Value::as_str).unwrap_or(""),
    })).collect()).unwrap_or_default();
    Ok(json!({
        "libraries": libraries,
        "collections": collections_out,
        "books": books,
        "total": total.max(books.len() as i64),
    }))
}

/// 下载书目可读文件：\`params = { remote_id, name, format? }\`。
pub fn download(base: &str, api_key: &str, params: &Value, secs: u32, save_dir: Option<&Path>) -> Result<Value> {
    let base = normalize_base(base)?;
    let remote_id = value_id(params.get("remote_id").or_else(|| params.get("book_id")))
        .ok_or_else(|| anyhow!("BookOrbit 下载缺少 remote_id"))?;
    let name = params.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if name.is_empty() || name.len() > 120 || name == "." || name == ".."
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        bail!("BookOrbit 下载文件名非法");
    }
    let dir = save_dir.ok_or_else(|| anyhow!("BookOrbit 下载缺少保存目录"))?;
    let client = client(secs)?;
    let detail = api_get_json(&client, &api(&base, &format!("/books/{}", remote_id)), api_key, secs, "书目详情")?;
    let files = detail.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
    let want = params.get("format").and_then(Value::as_str).unwrap_or("");
    let (file_id, fmt) = choose_file(&files, want)
        .ok_or_else(|| anyhow!("BookOrbit 书目没有 legado-kindle 可读的格式（支持 epub/azw3/mobi/txt/html）"))?;
    let url = api(&base, &format!("/books/files/{}/download", file_id));
    let rb = client.get(&url).timeout(Duration::from_secs(secs as u64)).header("Accept", "*/*");
    let rb = if !api_key.trim().is_empty() { rb.header("Authorization", format!("Bearer {}", api_key.trim())) } else { rb };
    let resp = rb.send().map_err(|e| send_err(&url, secs, e))?;
    let mut resp = finish_response(resp, secs, "下载", false)?;
    let total = resp.content_length().unwrap_or(0);
    if total > MAX_DOWNLOAD_BYTES { bail!("BookOrbit 文件过大（{} MB）", total / 1048576); }
    fs::create_dir_all(dir).with_context(|| format!("创建 BookOrbit 下载目录失败: {}", dir.display()))?;
    // 下载进度文件：与 OPDS 同格式，主程序「正在加载」弹窗轮询显示百分比
    let progress_path = dir.join(super::opds::DOWNLOAD_PROGRESS_FILE);
    super::opds::write_download_progress(&progress_path, 0, total);
    let dest = dir.join(&name);
    let tmp = dir.join(format!(".{}.{}.tmp", name, std::process::id()));
    let mut f = match fs::File::create(&tmp) {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_file(&progress_path);
            return Err(anyhow!("创建临时文件失败: {e}"));
        }
    };
    let mut written: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    let mut last_emit = std::time::Instant::now();
    let mut last_bytes: u64 = 0;
    loop {
        let n = match resp.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                drop(f);
                let _ = fs::remove_file(&tmp);
                let _ = fs::remove_file(&progress_path);
                bail!("BookOrbit 下载读取失败: {e}");
            }
        };
        if n == 0 { break; }
        written += n as u64;
        if written > MAX_DOWNLOAD_BYTES {
            drop(f);
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(&progress_path);
            bail!("BookOrbit 文件过大（超过 {} MB）", MAX_DOWNLOAD_BYTES / 1048576);
        }
        if let Err(e) = f.write_all(&buf[..n]) {
            drop(f);
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(&progress_path);
            bail!("写入 BookOrbit 下载文件失败: {e}");
        }
        let now = std::time::Instant::now();
        if written.saturating_sub(last_bytes) >= 256 * 1024 || now.duration_since(last_emit).as_millis() >= 200 {
            last_bytes = written;
            last_emit = now;
            super::opds::write_download_progress(&progress_path, written, total);
        }
    }
    drop(f);
    let _ = fs::remove_file(&progress_path);
    if written == 0 {
        let _ = fs::remove_file(&tmp);
        bail!("BookOrbit 下载失败：文件为空");
    }
    if let Err(e) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        bail!("保存 BookOrbit 下载文件失败: {e}");
    }
    Ok(json!({
        "path": dest.display().to_string(),
        "bytes": written,
        "format": fmt,
        "file_id": file_id,
    }))
}

/// 抓取封面：\`params = { remote_id, cache_id }\`，写入本地封面缓存（cover.bin）。
pub fn cover(base: &str, api_key: &str, params: &Value, secs: u32, cache_dir: &Path) -> Result<Value> {
    let base = normalize_base(base)?;
    let remote_id = value_id(params.get("remote_id").or_else(|| params.get("book_id")))
        .ok_or_else(|| anyhow!("BookOrbit 封面缺少 remote_id"))?;
    let cache_id = params.get("cache_id").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let client = client(secs)?;
    let mut last_err: Option<anyhow::Error> = None;
    for path in [format!("/books/{}/thumbnail", remote_id), format!("/books/{}/cover", remote_id)] {
        let url = api(&base, &path);
        let rb = client.get(&url).timeout(Duration::from_secs(secs as u64));
        let rb = if !api_key.trim().is_empty() { rb.header("Authorization", format!("Bearer {}", api_key.trim())) } else { rb };
        let result = match rb.send().map_err(|e| send_err(&url, secs, e)) {
            Ok(resp) => match finish_response(resp, secs, "封面", false) {
                Ok(resp) => resp.bytes().map(|b| b.to_vec()).map_err(|e| anyhow!("读取 BookOrbit 封面失败: {e}")),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        };
        match result {
            Ok(bytes) if !bytes.is_empty() => {
                let saved = !cache_id.is_empty() && save_cover_bytes(cache_dir, &cache_id, &bytes);
                if saved { return Ok(json!({ "saved": true, "bytes": bytes.len() })); }
                last_err = Some(anyhow!("BookOrbit 封面无法解码或缓存 id 非法"));
            }
            Ok(_) => { last_err = Some(anyhow!("BookOrbit 封面为空")); }
            Err(e) => { last_err = Some(e); }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow!("BookOrbit 封面获取失败")))
}

/// 拉取远端进度：\`params = { path }\`。返回 \`{ matched, digest, percentage(0..1), device, device_id, timestamp }\`。
pub fn progress_get(base: &str, koreader_user: &str, koreader_key: &str, params: &Value, secs: u32) -> Result<Value> {
    let base = normalize_base(base)?;
    let path = params.get("path").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if path.is_empty() { bail!("BookOrbit 进度同步缺少本地文件路径"); }
    if koreader_user.trim().is_empty() || koreader_key.trim().is_empty() {
        bail!("未配置 BookOrbit KOReader 进度同步凭据");
    }
    let digest = partial_md5(Path::new(&path))?;
    let client = client(secs)?;
    let url = api(&base, &format!("/koreader/syncs/progress/{}", digest));
    let resp = koreader_request(&client, "GET", &url, koreader_user, koreader_key, None, secs, "拉取进度")?;
    let v = read_json(resp, "拉取进度")?;
    let Some(pct) = v.get("percentage").and_then(Value::as_f64) else {
        return Ok(json!({ "matched": false, "digest": digest }));
    };
    Ok(json!({
        "matched": true,
        "digest": digest,
        "percentage": pct.clamp(0.0, 1.0),
        "progress": v.get("progress").and_then(Value::as_str).unwrap_or(""),
        "device": v.get("device").and_then(Value::as_str).unwrap_or(""),
        "device_id": v.get("device_id").and_then(Value::as_str).unwrap_or(""),
        "timestamp": v.get("timestamp").and_then(Value::as_i64).unwrap_or(0),
    }))
}

/// 推送进度：\`params = { path, percentage(0..1), timestamp?, device?, device_id?, progress? }\`。
pub fn progress_put(base: &str, koreader_user: &str, koreader_key: &str, params: &Value, secs: u32) -> Result<Value> {
    let base = normalize_base(base)?;
    let path = params.get("path").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if path.is_empty() { bail!("BookOrbit 进度同步缺少本地文件路径"); }
    if koreader_user.trim().is_empty() || koreader_key.trim().is_empty() {
        bail!("未配置 BookOrbit KOReader 进度同步凭据");
    }
    let pct = params.get("percentage").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0);
    let digest = partial_md5(Path::new(&path))?;
    let client = client(secs)?;
    let device = params.get("device").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("legado-kindle");
    let device_id = params.get("device_id").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("legado-kindle");
    let ts = params.get("timestamp").and_then(Value::as_i64).unwrap_or_else(now_ts);
    let mut body = json!({
        "document": digest,
        "percentage": pct,
        "device": device,
        "device_id": device_id,
        "timestamp": ts,
    });
    if let Some(prog) = params.get("progress").and_then(Value::as_str) {
        if !prog.is_empty() { body["progress"] = json!(prog); }
    }
    let url = api(&base, "/koreader/syncs/progress");
    let resp = koreader_request(&client, "PUT", &url, koreader_user, koreader_key, Some(&body), secs, "推送进度")?;
    let v = read_json(resp, "推送进度")?;
    Ok(json!({
        "matched": true,
        "digest": digest,
        "document": v.get("document").and_then(Value::as_str).unwrap_or(&digest),
        "timestamp": v.get("timestamp").and_then(Value::as_i64).unwrap_or(ts),
    }))
}

/// 入口：\`action\` = info | shelf | download | cover | progress_get | progress_put。
pub fn handle(
    action: &str,
    base: &str,
    api_key: &str,
    koreader_user: &str,
    koreader_key: &str,
    params: &Value,
    timeout: u32,
    cache_dir: Option<&Path>,
    save_dir: Option<&Path>,
) -> Result<Value> {
    let secs = effective_timeout(timeout);
    match action {
        "info" => info(base, api_key, koreader_user, koreader_key, secs),
        "shelf" => shelf(base, api_key, params, secs),
        "download" => download(base, api_key, params, secs, save_dir),
        "cover" => cover(base, api_key, params, secs, cache_dir.ok_or_else(|| anyhow!("BookOrbit 缺少缓存目录"))?),
        "progress_get" => progress_get(base, koreader_user, koreader_key, params, secs),
        "progress_put" => progress_put(base, koreader_user, koreader_key, params, secs),
        other => bail!("unknown bookorbit action: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("bookorbit-test-{}-{}-{}", std::process::id(), name, now_ts()));
        p
    }

    struct MockReq {
        method: String,
        path: String,
        headers: HashMap<String, String>,
        body: String,
    }

    fn mock_server(handler: impl Fn(&MockReq) -> (u16, String) + Send + 'static) -> (String, Arc<Mutex<Vec<MockReq>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock");
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let log2 = log.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf: Vec<u8> = Vec::new();
                let mut tmp = [0u8; 4096];
                loop {
                    match stream.read(&mut tmp) {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&tmp[..n]);
                            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                                let cl = head.lines().find_map(|l| {
                                    let (k, v) = l.split_once(':')?;
                                    if k.eq_ignore_ascii_case("content-length") { v.trim().parse::<usize>().ok() } else { None }
                                }).unwrap_or(0);
                                while buf.len() < pos + 4 + cl {
                                    match stream.read(&mut tmp) { Ok(0) => break, Ok(k) => buf.extend_from_slice(&tmp[..k]), Err(_) => break }
                                }
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let text = String::from_utf8_lossy(&buf).to_string();
                let (head, body) = match text.split_once("\r\n\r\n") { Some((h, b)) => (h, b.to_string()), None => (text.as_str(), String::new()) };
                let mut lines = head.lines();
                let first = lines.next().unwrap_or("");
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                let mut headers = HashMap::new();
                for l in lines {
                    if let Some((k, v)) = l.split_once(':') { headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string()); }
                }
                let req = MockReq { method, path, headers, body };
                log2.lock().unwrap().push(MockReq { method: req.method.clone(), path: req.path.clone(), headers: req.headers.clone(), body: req.body.clone() });
                let (status, resp_body) = handler(&req);
                let reason = match status { 200 => "OK", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", _ => "Error" };
                let resp = format!("HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", status, reason, resp_body.len(), resp_body);
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", port), log)
    }

    #[test]
    fn normalize_base_strips_api_suffixes() {
        assert_eq!(normalize_base("https://books.example.com/").unwrap(), "https://books.example.com");
        assert_eq!(normalize_base("http://h:3000/api/v1/").unwrap(), "http://h:3000");
        assert_eq!(normalize_base("http://h:3000/api/v1/koreader").unwrap(), "http://h:3000");
        assert_eq!(normalize_base("http://h:3000/api/v1/opds/").unwrap(), "http://h:3000");
        assert!(normalize_base("ftp://h").is_err());
        assert!(normalize_base("  ").is_err());
    }

    #[test]
    fn partial_md5_matches_koreader_vectors() {
        let p = temp_path("a");
        let mut data = Vec::new();
        for _ in 0..20 { data.extend_from_slice(&(0u8..=255).collect::<Vec<u8>>()); }
        std::fs::write(&p, &data).unwrap();
        assert_eq!(partial_md5(&p).unwrap(), "a52dff8366b1473d2e13edd2415def67");
        std::fs::remove_file(&p).ok();
        let p2 = temp_path("b");
        std::fs::write(&p2, b"short").unwrap();
        assert_eq!(partial_md5(&p2).unwrap(), "d41d8cd98f00b204e9800998ecf8427e");
        std::fs::remove_file(&p2).ok();
    }

    #[test]
    fn shelf_queries_with_bearer_and_maps_cards() {
        let (base, log) = mock_server(|req| {
            if req.path == "/api/v1/libraries" {
                (200, r#"[{"id":1,"name":"Main"}]"#.to_string())
            } else if req.path == "/api/v1/books/query" {
                (200, r#"{"total":2,"items":[{"id":10,"title":"三体：黑暗森林（精校版）","authors":["刘慈欣"],"formats":["pdf","epub"],"libraryId":1},{"id":11,"title":"无格式","authors":[{"name":"Author"}],"formats":["cbz"]}]}"#.to_string())
            } else { (404, "{}".to_string()) }
        });
        let v = shelf(&base, "bok_test", &json!({}), 5).unwrap();
        let books = v["books"].as_array().unwrap();
        assert_eq!(books.len(), 2);
        assert_eq!(books[0]["title"], "三体：黑暗森林（精校版）");
        assert_eq!(books[0]["author"], "刘慈欣");
        assert_eq!(books[0]["format"], "epub");
        assert_eq!(books[0]["readable"], true);
        assert_eq!(books[1]["readable"], false);
        let l = log.lock().unwrap();
        let q = l.iter().find(|r| r.path == "/api/v1/books/query").expect("query request");
        assert_eq!(q.method, "POST");
        assert_eq!(q.headers.get("authorization").map(String::as_str), Some("Bearer bok_test"));
        let body: Value = serde_json::from_str(&q.body).unwrap();
        assert_eq!(body["pagination"]["page"], 0);
        assert_eq!(body["pagination"]["size"], 100);
    }

    #[test]
    fn progress_put_sends_md5_key_and_payload() {
        let (base, log) = mock_server(|req| {
            if req.path == "/api/v1/koreader/syncs/progress" && req.method == "PUT" {
                (200, r#"{"document":"ok","timestamp":1798117999}"#.to_string())
            } else { (404, "{}".to_string()) }
        });
        let p = temp_path("prog");
        let mut data = Vec::new();
        for _ in 0..20 { data.extend_from_slice(&(0u8..=255).collect::<Vec<u8>>()); }
        std::fs::write(&p, &data).unwrap();
        let v = progress_put(&base, "reader", "secret", &json!({
            "path": p.display().to_string(), "percentage": 0.3765, "device_id": "dev-1234", "timestamp": 1798117747
        }), 5).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(v["matched"], true);
        assert_eq!(v["digest"], "a52dff8366b1473d2e13edd2415def67");
        assert_eq!(v["timestamp"], 1798117999);
        let l = log.lock().unwrap();
        let req = l.iter().find(|r| r.path == "/api/v1/koreader/syncs/progress").expect("put request");
        assert_eq!(req.headers.get("x-auth-user").map(String::as_str), Some("reader"));
        assert_eq!(req.headers.get("x-auth-key").map(String::as_str), Some(md5_hex("secret").as_str()));
        let body: Value = serde_json::from_str(&req.body).unwrap();
        assert_eq!(body["document"], "a52dff8366b1473d2e13edd2415def67");
        assert_eq!(body["percentage"], 0.3765);
        assert_eq!(body["device_id"], "dev-1234");
        assert_eq!(body["timestamp"], 1798117747);
        assert!(body.get("progress").is_none());
    }

    #[test]
    fn download_error_maps_read_only_key() {
        let (base, _log) = mock_server(|req| {
            if req.path == "/api/v1/books/10" { (403, r#"{"message":"API_KEY_READ_ONLY"}"#.to_string()) }
            else { (404, "{}".to_string()) }
        });
        let dir = std::env::temp_dir();
        let err = download(&base, "bok_ro", &json!({"remote_id": 10, "name": "10.epub"}), 5, Some(&dir)).unwrap_err().to_string();
        assert!(err.contains("只读"), "err={err}");
    }
}
