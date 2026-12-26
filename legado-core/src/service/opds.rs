//! OPDS 书库客户端：读取 OPDS 1.2（Atom XML）目录、遍历导航并解析可下载书目，按需下载到本地导入。
//!
//! 协议要点：
//! - 目录是 Atom Feed；导航条目用 `rel="subsection"` / `type="...opds-catalog..."` 指向子目录；
//! - 书目录目用 `rel^="http://opds-spec.org/acquisition"` 指向文件（EPUB/TXT/HTML/MOBI/AZW3）；
//! - 封面用 `rel="http://opds-spec.org/image"` 或 `.../image/thumbnail`；
//! - 认证：可选 HTTP Basic（用户名/密码），公开目录留空即可；
//! - 请求走直连（`no_proxy`），与飞牛书库一致。

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use sxd_document::dom::{ChildOfElement, ChildOfRoot, Element};
use sxd_document::parser;

const DEFAULT_TIMEOUT_SECS: u32 = 20;
const MAX_TIMEOUT_SECS: u32 = 120;
const MAX_ERROR_BODY: usize = 120;
const MAX_FEEDS: usize = 24;
const MAX_DEPTH: usize = 4;
const MAX_BOOKS: usize = 500;

/// 规范化 OPDS 地址：去空白与末尾 `/`；只接受 http/https。
pub fn normalize_base(base: &str) -> Result<String> {
    let b = base.trim().trim_end_matches('/');
    if b.is_empty() {
        bail!("OPDS 地址为空");
    }
    let lower = b.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        bail!("OPDS 地址需以 http:// 或 https:// 开头");
    }
    Ok(b.to_string())
}

fn effective_timeout(timeout: u32) -> u32 {
    if timeout == 0 { DEFAULT_TIMEOUT_SECS } else { timeout.min(MAX_TIMEOUT_SECS) }
}

/// 入口：`action` = `info` | `shelf` | `download`。
pub fn handle(
    action: &str,
    base: &str,
    username: &str,
    password: &str,
    params: &Value,
    timeout: u32,
    save_dir: Option<&Path>,
) -> Result<Value> {
    let base = normalize_base(base)?;
    let secs = effective_timeout(timeout);
    match action {
        "info" => info(&base, username, password, secs),
        "shelf" => shelf(&base, username, password, secs),
        "download" => download(&base, username, password, params, secs, save_dir),
        other => bail!("unknown opds action: {other}"),
    }
}

/// 测试连接：读取目录首页并确认是 Atom Feed。
pub fn info(base: &str, username: &str, password: &str, secs: u32) -> Result<Value> {
    let client = client(secs)?;
    let (final_url, xml) = fetch_text(&client, base, username, password, secs)?;
    let feed = parse_feed(&xml, &final_url).map_err(|e| anyhow!("不是有效的 OPDS/Atom 目录：{e}"))?;
    Ok(json!({
        "title": feed.title,
        "entries": feed.entries.len(),
        "url": final_url,
    }))
}

/// 拉取 OPDS 书库：从目录首页 BFS 遍历导航，收集可下载书目。
pub fn shelf(base: &str, username: &str, password: &str, secs: u32) -> Result<Value> {
    let client = client(secs)?;
    let mut seen_feeds: HashSet<String> = HashSet::new();
    let mut seen_books: HashSet<String> = HashSet::new();
    let mut queue: Vec<(String, usize)> = vec![(base.to_string(), 0)];
    let mut feeds_fetched = 0usize;
    let mut books: Vec<Value> = Vec::new();
    let mut root_title = String::new();
    while !queue.is_empty() {
        if feeds_fetched >= MAX_FEEDS || books.len() >= MAX_BOOKS { break; }
        let (url, depth) = queue.remove(0);
        if !seen_feeds.insert(url.clone()) { continue; }
        let (final_url, xml) = match fetch_text(&client, &url, username, password, secs) {
            Ok(v) => v,
            Err(e) => {
                if feeds_fetched == 0 { return Err(e); }
                eprintln!("opds feed failed {}: {}", url, e);
                continue;
            }
        };
        let xml = if final_url != url {
            // 首页重定向（如少写 /）：后续相对链接以最终地址为基准
            if feeds_fetched == 0 { queue.insert(0, (final_url.clone(), depth)); }
            xml
        } else { xml };
        let feed = match parse_feed(&xml, &final_url) {
            Ok(f) => f,
            Err(e) => {
                if feeds_fetched == 0 { bail!("不是有效的 OPDS/Atom 目录：{e}"); }
                continue;
            }
        };
        feeds_fetched += 1;
        if root_title.is_empty() { root_title = feed.title.clone(); }
        for entry in feed.entries {
            if !entry.acquisitions.is_empty() {
                if books.len() >= MAX_BOOKS { break; }
                if let Some((key, book)) = entry.into_book() {
                    if seen_books.insert(key) { books.push(book); }
                }
                continue;
            }
            if depth < MAX_DEPTH {
                for next in entry.nav_links {
                    if !seen_feeds.contains(&next) { queue.push((next, depth + 1)); }
                }
            }
        }
    }
    Ok(json!({
        "title": root_title,
        "feeds": feeds_fetched,
        "books": books,
    }))
}

/// 下载书目文件到本地 `save_dir/name`，返回落盘路径与字节数。
pub fn download(
    base: &str,
    username: &str,
    password: &str,
    params: &Value,
    secs: u32,
    save_dir: Option<&Path>,
) -> Result<Value> {
    let url = params.get("url").and_then(Value::as_str).map(str::trim).unwrap_or("");
    if url.is_empty() { bail!("OPDS 下载缺少 url"); }
    let name = params.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
    if name.is_empty() || name.len() > 96 || name == "." || name == ".."
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        bail!("OPDS 下载文件名非法");
    }
    let dir = save_dir.ok_or_else(|| anyhow!("OPDS 下载缺少保存目录"))?;
    let abs = resolve_url(base, url).unwrap_or_else(|_| url.to_string());
    let client = client(secs)?;
    let mut req = client.get(&abs);
    let auth = auth_header(username, password);
    if !auth.is_empty() { req = req.header("Authorization", auth); }
    let mut resp = req.send().map_err(|e| send_err(&abs, secs, e))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        let text = resp.text().unwrap_or_default();
        return Err(map_http_error(status, &text, "下载"));
    }
    std::fs::create_dir_all(dir).with_context(|| format!("创建 OPDS 下载目录失败: {}", dir.display()))?;
    // 下载进度文件：与 BookOrbit 同格式，主程序「正在加载」弹窗轮询显示百分比
    let progress_path = dir.join(DOWNLOAD_PROGRESS_FILE);
    let total = resp.content_length().unwrap_or(0);
    write_download_progress(&progress_path, 0, total);
    let dest = dir.join(name);
    let tmp = dir.join(format!(".{}.{}.tmp", name, std::process::id()));
    let mut f = match std::fs::File::create(&tmp) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::fs::remove_file(&progress_path);
            return Err(anyhow!("创建 OPDS 下载临时文件失败: {e}"));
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
                let _ = std::fs::remove_file(&tmp);
                let _ = std::fs::remove_file(&progress_path);
                return Err(anyhow!("OPDS 下载读取失败: {e}"));
            }
        };
        if n == 0 { break; }
        written += n as u64;
        if let Err(e) = f.write_all(&buf[..n]) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&progress_path);
            return Err(anyhow!("写入 OPDS 下载文件失败: {e}"));
        }
        let now = std::time::Instant::now();
        if written.saturating_sub(last_bytes) >= 256 * 1024 || now.duration_since(last_emit).as_millis() >= 200 {
            last_bytes = written;
            last_emit = now;
            write_download_progress(&progress_path, written, total);
        }
    }
    drop(f);
    let _ = std::fs::remove_file(&progress_path);
    if written == 0 {
        let _ = std::fs::remove_file(&tmp);
        bail!("OPDS 下载失败：文件为空");
    }
    if let Err(e) = std::fs::rename(&tmp, &dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(anyhow!("保存 OPDS 下载文件失败: {e}"));
    }
    Ok(json!({ "path": dest.display().to_string(), "bytes": written }))
}

/// 下载进度文件（位于下载目录内）：主程序读取 downloaded/total 显示百分比。
pub(crate) const DOWNLOAD_PROGRESS_FILE: &str = ".download-progress";

pub(crate) fn write_download_progress(path: &Path, done: u64, total: u64) {
    let _ = std::fs::write(path, format!("stage=download\ndownloaded={done}\ntotal={total}\n"));
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars { out.push('…'); break; }
        out.push(ch);
    }
    out
}

fn client(secs: u32) -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(secs as u64))
        .connect_timeout(Duration::from_secs(secs.min(10) as u64))
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .no_proxy()
        .build()
        .context("创建 OPDS HTTP 客户端失败")
}

fn auth_header(username: &str, password: &str) -> String {
    use base64::Engine as _;
    let u = username.trim();
    let p = password;
    if u.is_empty() && p.trim().is_empty() { return String::new(); }
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", u, p).as_bytes());
    format!("Basic {}", token)
}

fn fetch_text(
    client: &reqwest::blocking::Client,
    url: &str,
    username: &str,
    password: &str,
    secs: u32,
) -> Result<(String, String)> {
    let mut req = client.get(url);
    let auth = auth_header(username, password);
    if !auth.is_empty() { req = req.header("Authorization", auth); }
    let resp = req.send().map_err(|e| send_err(url, secs, e))?;
    let final_url = resp.url().to_string();
    let status = resp.status().as_u16();
    let text = resp.text().unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(map_http_error(status, &text, "目录"));
    }
    Ok((final_url, text))
}

fn map_http_error(status: u16, body: &str, what: &str) -> anyhow::Error {
    match status {
        401 | 403 => anyhow!("OPDS {what}失败：需要用户名或密码（{status}）"),
        404 => anyhow!("OPDS {what}失败：地址不存在（404）"),
        405 => anyhow!("OPDS 目录不支持该访问方式（405），请填写目录地址而不是下载链接"),
        _ => {
            let snippet = truncate(&body.trim().replace(['\r', '\n'], " "), MAX_ERROR_BODY);
            if snippet.is_empty() { anyhow!("OPDS {what}失败：HTTP {status}") }
            else { anyhow!("OPDS {what}失败：HTTP {status}：{snippet}") }
        }
    }
}

fn send_err(url: &str, secs: u32, err: reqwest::Error) -> anyhow::Error {
    if err.is_timeout() {
        anyhow!("OPDS 请求超时（{secs} 秒）")
    } else if err.is_connect() {
        anyhow!("连不上 OPDS 服务器（{url}）：{}", truncate(&err.to_string(), MAX_ERROR_BODY))
    } else {
        anyhow!("OPDS 请求失败：{}", truncate(&err.to_string(), MAX_ERROR_BODY))
    }
}

fn resolve_url(base: &str, href: &str) -> Result<String> {
    let href = href.trim();
    if href.starts_with("http://") || href.starts_with("https://") { return Ok(href.to_string()); }
    let b = url::Url::parse(base).map_err(|e| anyhow!("目录地址无效: {e}"))?;
    b.join(href).map(|u| u.to_string()).map_err(|e| anyhow!("链接无效: {e}"))
}

struct ParsedFeed { title: String, entries: Vec<ParsedEntry> }
struct ParsedEntry {
    title: String,
    author: String,
    summary: String,
    id: String,
    links: Vec<Link>,
    acquisitions: Vec<(String, String)>,
    nav_links: Vec<String>,
}
struct Link { rel: String, ty: String, href: String }

impl ParsedEntry {
    /// 有可下载链接 → 转换为书目 JSON（返回 (去重键, value)）。
    fn into_book(self) -> Option<(String, Value)> {
        let (url, fmt) = self.acquisitions.into_iter().next()?;
        let title = self.title.trim().trim_matches('"').trim().to_string();
        let title = if title.is_empty() { "未命名".to_string() } else { title };
        let cover = self.links.iter()
            .find(|l| {
                let r = l.rel.to_ascii_lowercase();
                r == "http://opds-spec.org/image" || r == "http://opds-spec.org/cover"
                    || r.ends_with("/image") || r == "x-stanza-cover-image"
            })
            .or_else(|| self.links.iter().find(|l| {
                let r = l.rel.to_ascii_lowercase();
                r.contains("thumbnail")
            }))
            .or_else(|| self.links.iter().find(|l| l.ty.starts_with("image/")))
            .map(|l| l.href.clone())
            .unwrap_or_default();
        Some((url.clone(), json!({
            "id": self.id,
            "title": title,
            "author": self.author,
            "intro": self.summary,
            "coverUrl": cover,
            "bookUrl": url,
            "format": fmt,
        })))
    }
}

fn parse_feed(xml: &str, feed_url: &str) -> std::result::Result<ParsedFeed, String> {
    let xml = xml.trim_start_matches('\u{feff}');
    let package = parser::parse(xml).map_err(|e| format!("XML 解析失败: {e}"))?;
    let doc = package.as_document();
    let root = doc.root().children().into_iter().find_map(|c| match c {
        ChildOfRoot::Element(el) => Some(el),
        _ => None,
    }).ok_or_else(|| "空 XML".to_string())?;
    let root_name = root.name().local_part().to_ascii_lowercase();
    if root_name != "feed" {
        return Err(format!("根元素是 <{}>，不是 Atom <feed>", root_name));
    }
    let xml_base = attr(root, "base").map(str::trim).filter(|s| !s.is_empty());
    let base = match xml_base {
        Some(b) => resolve_url(feed_url, b).unwrap_or_else(|_| feed_url.to_string()),
        None => feed_url.to_string(),
    };
    let title = child_elements(root).iter()
        .find(|e| e.name().local_part().eq_ignore_ascii_case("title"))
        .map(|e| clean_text(&text_of(*e)))
        .unwrap_or_default();
    let mut entries = Vec::new();
    for ent in child_elements(root) {
        if !ent.name().local_part().eq_ignore_ascii_case("entry") { continue; }
        let children = child_elements(ent);
        let e_title = children.iter().find(|e| e.name().local_part().eq_ignore_ascii_case("title"))
            .map(|e| clean_text(&text_of(*e))).unwrap_or_default();
        let e_id = children.iter().find(|e| e.name().local_part().eq_ignore_ascii_case("id"))
            .map(|e| clean_text(&text_of(*e))).unwrap_or_default();
        let e_author = children.iter().find(|e| e.name().local_part().eq_ignore_ascii_case("author"))
            .map(|a| child_elements(*a).iter()
                .find(|e| e.name().local_part().eq_ignore_ascii_case("name"))
                .map(|e| clean_text(&text_of(*e))).unwrap_or_default())
            .unwrap_or_default();
        let mut summary = String::new();
        for tag in ["summary", "content"] {
            if let Some(e) = children.iter().find(|e| e.name().local_part().eq_ignore_ascii_case(tag)) {
                let t = clean_text(&text_of(*e));
                if !t.is_empty() { summary = t; break; }
            }
        }
        let mut links: Vec<Link> = Vec::new();
        for c in &children {
            if !c.name().local_part().eq_ignore_ascii_case("link") { continue; }
            let href = attr(*c, "href").unwrap_or("").trim().to_string();
            if href.is_empty() { continue; }
            let abs = resolve_url(&base, &href).unwrap_or_else(|_| href.clone());
            links.push(Link {
                rel: attr(*c, "rel").unwrap_or("").trim().to_string(),
                ty: attr(*c, "type").unwrap_or("").trim().to_ascii_lowercase(),
                href: abs,
            });
        }
        // 可下载链接：优先 open-access，其余 acquisition 次之；跳过 sample / borrow / buy
        let mut acq_any: Vec<(String, String)> = Vec::new();
        let mut acq_open: Vec<(String, String)> = Vec::new();
        for l in &links {
            let rel = l.rel.to_ascii_lowercase();
            if !rel.contains("acquisition") { continue; }
            if rel.contains("sample") || rel.contains("borrow") || rel.contains("buy") { continue; }
            if let Some(fmt) = link_format(&l.ty, &l.href) {
                let pair = (l.href.clone(), fmt.to_string());
                if rel.contains("open-access") {
                    if !acq_open.iter().any(|(_, f)| f == fmt) { acq_open.push(pair.clone()); }
                }
                if !acq_any.iter().any(|(_, f)| f == fmt) { acq_any.push(pair); }
            }
        }
        let acquisitions = if acq_open.is_empty() { acq_any } else { acq_open };
        let mut nav_links: Vec<String> = Vec::new();
        for l in &links {
            let rel = l.rel.to_ascii_lowercase();
            let ty = l.ty.to_ascii_lowercase();
            let is_nav = rel == "subsection" || rel.contains("subsection")
                || (ty.contains("opds-catalog") && ty.contains("navigation"))
                || (rel == "alternate" && ty.contains("opds-catalog"));
            if is_nav && !nav_links.contains(&l.href) { nav_links.push(l.href.clone()); }
        }
        if !e_title.is_empty() || !links.is_empty() {
            entries.push(ParsedEntry { title: e_title, author: e_author, summary, id: e_id, links, acquisitions, nav_links });
        }
    }
    Ok(ParsedFeed { title, entries })
}

fn link_format(ty: &str, href: &str) -> Option<&'static str> {
    let ty = ty.to_ascii_lowercase();
    if ty.contains("epub") { return Some("epub"); }
    if ty.contains("mobipocket") || ty.contains("mobi") || ty.contains("azw3") { return Some("mobi"); }
    if ty.starts_with("text/plain") { return Some("txt"); }
    if ty.starts_with("text/html") || ty.contains("xhtml") { return Some("html"); }
    let path = href.split(['?', '#']).next().unwrap_or(href).to_ascii_lowercase();
    if path.ends_with(".epub") { Some("epub") }
    else if path.ends_with(".txt") { Some("txt") }
    else if path.ends_with(".html") || path.ends_with(".htm") { Some("html") }
    else if path.ends_with(".mobi") || path.ends_with(".azw3") { Some("mobi") }
    else { None }
}

fn attr<'a>(el: Element<'a>, name: &str) -> Option<&'a str> {
    el.attributes().into_iter().find_map(|a| {
        if a.name().local_part().eq_ignore_ascii_case(name) { Some(a.value()) } else { None }
    })
}

fn child_elements<'a>(el: Element<'a>) -> Vec<Element<'a>> {
    el.children().into_iter().filter_map(|c| match c {
        ChildOfElement::Element(e) => Some(e),
        _ => None,
    }).collect()
}

fn text_of(el: Element<'_>) -> String {
    let mut s = String::new();
    for c in el.children() {
        match c {
            ChildOfElement::Text(t) => s.push_str(t.text()),
            ChildOfElement::Element(e) => s.push_str(&text_of(e)),
            _ => {}
        }
    }
    s
}

fn clean_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    fn mock_server(routes: Vec<(&'static str, u16, &'static str, Vec<u8>)>, need_auth: Option<&'static str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock");
        let port = listener.local_addr().unwrap().port();
        let routes = Arc::new(routes);
        let need_auth = need_auth.map(|s| s.to_string());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = match stream { Ok(s) => s, Err(_) => continue };
                let mut buf = Vec::new();
                let mut tmp = [0u8; 2048];
                loop {
                    match s.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&tmp[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") { break; }
                        }
                    }
                }
                let head = String::from_utf8_lossy(&buf).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let auth_ok = match &need_auth {
                    Some(expected) => head.lines().any(|l| {
                        let low = l.to_ascii_lowercase();
                        low.starts_with("authorization:") && l.split_once(':').map(|(_, v)| v.trim() == expected).unwrap_or(false)
                    }),
                    None => true,
                };
                let (status, ctype, body): (u16, &str, Vec<u8>) = if !auth_ok {
                    (401, "text/plain", b"unauthorized".to_vec())
                } else if let Some((_, st, ct, b)) = routes.iter().find(|(p, _, _, _)| *p == path) {
                    (*st, *ct, b.clone())
                } else {
                    (404, "text/plain", b"not found".to_vec())
                };
                let head = format!(
                    "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    status, ctype, body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{}/opds", port)
    }

    const ROOT_FEED: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Test OPDS</title>
  <id>urn:root</id>
  <entry>
    <title>All Books</title><id>urn:nav1</id>
    <link rel="subsection" href="/opds/books.atom" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>
  </entry>
</feed>"#;

    const BOOKS_FEED: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Books</title><id>urn:books</id>
  <entry>
    <title>Book One &amp; More</title><id>urn:b1</id>
    <author><name>Alice</name></author>
    <summary>Summary 1</summary>
    <link rel="http://opds-spec.org/acquisition/open-access" href="/dl/one.epub" type="application/epub+zip"/>
    <link rel="http://opds-spec.org/image" href="covers/one.jpg" type="image/jpeg"/>
  </entry>
  <entry>
    <title>Book Two</title><id>urn:b2</id>
    <author><name>Bob</name></author>
    <link rel="http://opds-spec.org/acquisition" href="/dl/two.txt" type="text/plain"/>
  </entry>
</feed>"#;

    #[test]
    fn normalize_base_validates_scheme_and_trims() {
        assert_eq!(normalize_base("http://h:8080/opds/").unwrap(), "http://h:8080/opds");
        assert!(normalize_base("ftp://h/opds").is_err());
        assert!(normalize_base("  ").is_err());
    }

    #[test]
    fn info_reads_root_feed_title_and_entries() {
        let base = mock_server(vec![("/opds", 200, "application/atom+xml", ROOT_FEED.as_bytes().to_vec())], None);
        let v = info(&base, "", "", 5).unwrap();
        assert_eq!(v["title"], "Test OPDS");
        assert_eq!(v["entries"], 1);
    }

    #[test]
    fn shelf_crawls_subsection_and_maps_books_and_covers() {
        let base = mock_server(vec![
            ("/opds", 200, "application/atom+xml", ROOT_FEED.as_bytes().to_vec()),
            ("/opds/books.atom", 200, "application/atom+xml", BOOKS_FEED.as_bytes().to_vec()),
        ], None);
        let v = shelf(&base, "", "", 5).unwrap();
        assert_eq!(v["title"], "Test OPDS");
        let books = v["books"].as_array().unwrap();
        assert_eq!(books.len(), 2);
        assert_eq!(books[0]["title"], "Book One & More");
        assert_eq!(books[0]["author"], "Alice");
        assert_eq!(books[0]["intro"], "Summary 1");
        assert_eq!(books[0]["format"], "epub");
        let u0 = books[0]["bookUrl"].as_str().unwrap();
        assert!(u0.starts_with("http://127.0.0.1:") && u0.ends_with("/dl/one.epub"), "u0={u0}");
        let c0 = books[0]["coverUrl"].as_str().unwrap();
        assert!(c0.ends_with("/opds/covers/one.jpg"), "c0={c0}");
        assert_eq!(books[1]["title"], "Book Two");
        assert_eq!(books[1]["format"], "txt");
        assert_eq!(books[1]["coverUrl"], "");
    }

    #[test]
    fn basic_auth_is_sent_and_401_maps_to_chinese_error() {
        let base = mock_server(vec![("/opds", 200, "application/atom+xml", ROOT_FEED.as_bytes().to_vec())], Some("Basic dXNlcjpwYXNz"));
        let v = info(&base, "user", "pass", 5).unwrap();
        assert_eq!(v["title"], "Test OPDS");
        let err = info(&base, "user", "wrong", 5).unwrap_err().to_string();
        assert!(err.contains("需要用户名或密码"), "err={err}");
    }

    #[test]
    fn info_rejects_non_atom_body() {
        let base = mock_server(vec![("/opds", 200, "text/html", b"<html><body>hi</body></html>".to_vec())], None);
        let err = info(&base, "", "", 5).unwrap_err().to_string();
        assert!(err.contains("不是有效的 OPDS/Atom 目录"), "err={err}");
    }

    #[test]
    fn download_writes_file_and_rejects_bad_names() {
        let base = mock_server(vec![("/dl/one.epub", 200, "application/epub+zip", b"EPUBDATA".to_vec())], None);
        let dir = std::env::temp_dir().join(format!("legado-opds-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let params = json!({"url": base.replace("/opds", "/dl/one.epub"), "name": "opds_1.epub"});
        let v = download(&base, "", "", &params, 5, Some(&dir)).unwrap();
        let path = v["path"].as_str().unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"EPUBDATA");
        assert_eq!(v["bytes"], 8);
        let bad = json!({"url": "http://127.0.0.1/dl/x", "name": "../evil.epub"});
        assert!(download(&base, "", "", &bad, 5, Some(&dir)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

