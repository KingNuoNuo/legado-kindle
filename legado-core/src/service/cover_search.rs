//! 网络封面搜索：按书名/作者并发尝试 Google Books、豆瓣读书、起点中文网、番茄小说、Open Library，下载图片并写入封面缓存。

use crate::client::LegadoClient;
use crate::local_book::{ingest_explore_cover, save_cover_bytes};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;

fn fnv16(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}

fn norm_title(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn douban_large_cover(pic: &str) -> String {
    if let Some(pos) = pic.find("/view/subject/s/") {
        format!("{}/view/subject/l/{}", &pic[..pos], &pic[pos + "/view/subject/s/".len()..])
    } else {
        pic.to_string()
    }
}

fn try_urls(
    client: &LegadoClient,
    cache_dir: &Path,
    book_id: &str,
    source: &str,
    urls: &[String],
    referer: Option<&str>,
    secs: u64,
) -> Option<Value> {
    for url in urls {
        match client.fetch_bytes(url, referer, secs) {
            Ok(bytes) if !bytes.is_empty() => {
                if save_cover_bytes(cache_dir, book_id, &bytes) {
                    return Some(json!({ "saved": true, "source": source, "url": url }));
                }
                eprintln!("cover_search: {} image decode failed: {}", source, url);
            }
            Ok(_) => eprintln!("cover_search: {} empty body: {}", source, url),
            Err(e) => eprintln!("cover_search: {} download failed {}: {}", source, url, e),
        }
    }
    None
}

fn google_candidates(client: &LegadoClient, title: &str, author: &str, secs: u64) -> Result<Vec<String>> {
    let fetch = |q: &str| -> Result<Vec<String>> {
        let url = format!(
            "https://www.googleapis.com/books/v1/volumes?q={}&maxResults=8&printType=books",
            urlencoding::encode(q)
        );
        let text = client.fetch_text(&url, None, secs)?;
        let v: Value = serde_json::from_str(&text)?;
        let mut urls = Vec::new();
        if let Some(items) = v.get("items").and_then(Value::as_array) {
            for it in items {
                let Some(links) = it.pointer("/volumeInfo/imageLinks") else { continue; };
                for key in ["thumbnail", "smallThumbnail"] {
                    if let Some(u) = links.get(key).and_then(Value::as_str) {
                        let u = if let Some(rest) = u.strip_prefix("http://") { format!("https://{}", rest) } else { u.to_string() };
                        if !urls.contains(&u) { urls.push(u); }
                    }
                }
            }
        }
        Ok(urls)
    };
    let q = if author.is_empty() { format!("intitle:{}", title) } else { format!("intitle:{} inauthor:{}", title, author) };
    let urls = fetch(&q)?;
    if urls.is_empty() && !author.is_empty() { fetch(&format!("intitle:{}", title)) } else { Ok(urls) }
}

fn douban_candidates(client: &LegadoClient, title: &str, author: &str, secs: u64) -> Result<Vec<String>> {
    let fetch = |q: &str| -> Result<Vec<String>> {
        let url = format!("https://book.douban.com/j/subject_suggest?q={}", urlencoding::encode(q));
        let text = client.fetch_text(&url, Some("https://book.douban.com/"), secs)?;
        let arr: Value = serde_json::from_str(&text)?;
        let Some(items) = arr.as_array() else { return Ok(Vec::new()); };
        let nt = norm_title(title);
        let mut scored: Vec<(i32, String)> = Vec::new();
        for it in items {
            let Some(pic) = it.get("pic").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else { continue; };
            let name = it.get("title").and_then(Value::as_str).unwrap_or("");
            let auth = it.get("author_name").and_then(Value::as_str).unwrap_or("");
            let nn = norm_title(name);
            let mut score = 0;
            if !nt.is_empty() && nn == nt { score += 100; }
            else if !nt.is_empty() && (nn.contains(&nt) || nt.contains(&nn)) { score += 50; }
            if !author.is_empty() && auth.contains(author) { score += 30; }
            let pic = if pic.starts_with("//") { format!("https:{}", pic) } else { pic.to_string() };
            scored.push((score, douban_large_cover(&pic)));
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let mut urls = Vec::new();
        for (_, u) in scored { if !urls.contains(&u) && urls.len() < 4 { urls.push(u); } }
        Ok(urls)
    };
    let q = if author.is_empty() { title.to_string() } else { format!("{} {}", title, author) };
    let urls = fetch(&q)?;
    if urls.is_empty() && !author.is_empty() { fetch(title) } else { Ok(urls) }
}

fn qidian_large_cover(pic: &str) -> String {
    if let Some(pos) = pic.rfind('/') {
        let tail = &pic[pos + 1..];
        if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
            return format!("{}/600", &pic[..pos]);
        }
    }
    pic.to_string()
}

/// 起点中文网移动搜索页（m.qidian.com/search）内嵌 SSR JSON，读取书名/作者/封面并按匹配度排序。
fn qidian_candidates(client: &LegadoClient, title: &str, author: &str, secs: u64) -> Result<Vec<String>> {
    let url = format!("https://m.qidian.com/search?kw={}", urlencoding::encode(title));
    let html = client.fetch_text(&url, Some("https://m.qidian.com/"), secs)?;
    let marker = "id=\"vite-plugin-ssr_pageContext\"";
    let Some(pos) = html.find(marker) else { return Ok(Vec::new()); };
    let Some(gt) = html[pos..].find('>') else { return Ok(Vec::new()); };
    let start = pos + gt + 1;
    let Some(end) = html[start..].find("</script>") else { return Ok(Vec::new()); };
    let v: Value = serde_json::from_str(&html[start..start + end])?;
    let Some(records) = v.pointer("/pageContext/pageProps/pageData/bookInfo/records").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let nt = norm_title(title);
    let na = norm_title(author);
    let mut scored: Vec<(i32, String)> = Vec::new();
    for it in records {
        let Some(pic) = it.get("imgUrl").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else { continue; };
        let name = it.get("bName").and_then(Value::as_str).unwrap_or("");
        let auth = it.get("bAuth").and_then(Value::as_str).unwrap_or("");
        let nn = norm_title(name);
        let an = norm_title(auth);
        let mut score = 0i32;
        if !nt.is_empty() && nn == nt { score += 100; }
        else if !nt.is_empty() && !nn.is_empty() && (nn.contains(&nt) || nt.contains(&nn)) { score += 60; }
        if !na.is_empty() && !an.is_empty() && (an.contains(&na) || na.contains(&an)) { score += 120; }
        let pic = if pic.starts_with("//") { format!("https:{}", pic) } else { pic.to_string() };
        scored.push((score, qidian_large_cover(&pic)));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let mut urls = Vec::new();
    for (_, u) in scored { if !urls.contains(&u) && urls.len() < 4 { urls.push(u); } }
    Ok(urls)
}

/// 番茄小说封面 CDN 的 p*-tt.bytecdn.cn 域名会返回 403 domain forbidden，替换为可用的 p*-novel.byteimg.com。
fn fanqie_cover_url(pic: &str) -> String {
    let u = if let Some(rest) = pic.strip_prefix("//") {
        format!("https://{}", rest)
    } else if let Some(rest) = pic.strip_prefix("http://") {
        format!("https://{}", rest)
    } else {
        pic.to_string()
    };
    if let Some(rest) = u.strip_prefix("https://") {
        if let Some(slash) = rest.find('/') {
            let host = &rest[..slash];
            if let Some(prefix) = host.strip_suffix("-tt.bytecdn.cn") {
                return format!("https://{}-novel.byteimg.com/{}", prefix, &rest[slash + 1..]);
            }
        }
    }
    u
}

/// 番茄小说频道搜索接口（novel.snssdk.com），读取 ret_data 中的 title/author/thumb_url 并按匹配度排序。
fn fanqie_candidates(client: &LegadoClient, title: &str, author: &str, secs: u64) -> Result<Vec<String>> {
    let url = format!(
        "https://novel.snssdk.com/api/novel/channel/homepage/search/search/v1/?q={}&aid=1967",
        urlencoding::encode(title)
    );
    let text = client.fetch_text(&url, None, secs)?;
    let v: Value = serde_json::from_str(&text)?;
    let Some(items) = v.pointer("/data/ret_data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let nt = norm_title(title);
    let na = norm_title(author);
    let mut scored: Vec<(i32, String)> = Vec::new();
    for it in items {
        let Some(pic) = it.get("thumb_url").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else { continue; };
        let name = it.get("title").and_then(Value::as_str).unwrap_or("");
        let auth = it.get("author").and_then(Value::as_str).unwrap_or("");
        let nn = norm_title(name);
        let an = norm_title(auth);
        let mut score = 0i32;
        if !nt.is_empty() && nn == nt { score += 100; }
        else if !nt.is_empty() && !nn.is_empty() && (nn.contains(&nt) || nt.contains(&nn)) { score += 60; }
        if !na.is_empty() && !an.is_empty() && (an.contains(&na) || na.contains(&an)) { score += 120; }
        scored.push((score, fanqie_cover_url(pic)));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let mut urls = Vec::new();
    for (_, u) in scored { if !urls.contains(&u) && urls.len() < 4 { urls.push(u); } }
    Ok(urls)
}

fn openlibrary_candidates(client: &LegadoClient, title: &str, author: &str, secs: u64) -> Result<Vec<String>> {
    let mut url = format!(
        "https://openlibrary.org/search.json?title={}&limit=8&fields=cover_i,title,author_name",
        urlencoding::encode(title)
    );
    if !author.is_empty() { url.push_str(&format!("&author={}", urlencoding::encode(author))); }
    let text = client.fetch_text(&url, None, secs)?;
    let v: Value = serde_json::from_str(&text)?;
    let mut urls = Vec::new();
    if let Some(docs) = v.get("docs").and_then(Value::as_array) {
        for doc in docs {
            if let Some(id) = doc.get("cover_i").and_then(Value::as_i64) {
                let u = format!("https://covers.openlibrary.org/b/id/{}-L.jpg", id);
                if !urls.contains(&u) { urls.push(u); }
                if urls.len() >= 4 { break; }
            }
        }
    }
    if urls.is_empty() && !author.is_empty() {
        openlibrary_candidates(client, title, "", secs)
    } else {
        Ok(urls)
    }
}

/// 搜索并下载网络封面，成功写入 cover.bin 后返回 `{saved, source, url}`。
pub fn fetch_cover(
    client: &LegadoClient,
    cache_dir: &Path,
    book_id: &str,
    title: &str,
    author: &str,
    timeout_secs: u64,
) -> Result<Value> {
    let title = title.trim();
    if title.is_empty() { return Err(anyhow!("书名为空，无法搜索封面")); }
    let author = author.trim();
    let secs = timeout_secs.clamp(3, 30);

    match google_candidates(client, title, author, secs) {
        Ok(urls) if !urls.is_empty() => {
            if let Some(v) = try_urls(client, cache_dir, book_id, "Google Books", &urls, None, secs) { return Ok(v); }
        }
        Ok(_) => eprintln!("cover_search: google no items"),
        Err(e) => eprintln!("cover_search: google failed: {}", e),
    }
    match douban_candidates(client, title, author, secs) {
        Ok(urls) if !urls.is_empty() => {
            if let Some(v) = try_urls(client, cache_dir, book_id, "豆瓣读书", &urls, Some("https://book.douban.com/"), secs) { return Ok(v); }
        }
        Ok(_) => eprintln!("cover_search: douban no items"),
        Err(e) => eprintln!("cover_search: douban failed: {}", e),
    }
    match openlibrary_candidates(client, title, author, secs) {
        Ok(urls) if !urls.is_empty() => {
            if let Some(v) = try_urls(client, cache_dir, book_id, "Open Library", &urls, None, secs) { return Ok(v); }
        }
        Ok(_) => eprintln!("cover_search: openlibrary no items"),
        Err(e) => eprintln!("cover_search: openlibrary failed: {}", e),
    }
    Err(anyhow!("未找到匹配封面（已尝试 Google Books / 豆瓣读书 / Open Library）"))
}

/// 收集封面候选（本地图片 + 网络搜索），并写入预览图到 `{cache}/explore-covers/<hash>.bin`。
/// 返回 `{candidates:[{kind,hash,source,label,url,referer,path}]}`，kind=local|network。
pub fn collect_candidates(
    client: &LegadoClient,
    cache_dir: &Path,
    title: &str,
    author: &str,
    paths: &[String],
    cover_url: &str,
    cover_referer: &str,
    cover_reverse_proxy: bool,
    timeout_secs: u64,
) -> Result<Value> {
    let secs = timeout_secs.clamp(3, 25);
    let mut out: Vec<Value> = Vec::new();
    let mut seen_hash: HashSet<String> = HashSet::new();
    // 本地图片优先
    for p in paths.iter().take(6) {
        let path = Path::new(p);
        if !path.is_file() { continue; }
        let Ok(bytes) = std::fs::read(path) else { continue; };
        if bytes.is_empty() { continue; }
        let hash = fnv16(&format!("local:{}", p));
        if !seen_hash.insert(hash.clone()) { continue; }
        if ingest_explore_cover(cache_dir, &hash, &bytes) {
            let label = path.file_name().and_then(|s| s.to_str()).unwrap_or("图片").to_string();
            out.push(json!({
                "kind": "local", "hash": hash, "source": "本地图片", "label": label,
                "url": "", "referer": "", "path": p
            }));
        }
    }
    // 网络候选：书源封面 + Google Books / 豆瓣读书 / 起点中文网 / 番茄小说 / Open Library 并发查询并各自下载，
    // 各来源查询与单张图片下载仍用较短超时；某个来源首次下载失败即放弃其余图片。
    let qsecs = secs.min(5);
    let isecs = secs.min(5);
    let title = title.trim().to_string();
    let author = author.trim().to_string();
    let cover_url = cover_url.trim().to_string();
    let cover_referer = cover_referer.trim().to_string();
    let has_cover = !cover_url.is_empty() && (cover_url.starts_with("http://") || cover_url.starts_with("https://"));
    if !title.is_empty() || has_cover {
        let (cover_list, per_source): (Vec<Value>, Vec<Vec<Value>>) = std::thread::scope(|scope| {
            let cover_handle = if has_cover {
                let c = LegadoClient::clone(client);
                let url = cover_url.clone();
                let referer = cover_referer.clone();
                Some(scope.spawn(move || -> Vec<Value> {
                    let hash = fnv16(&url);
                    let referer_opt = if referer.is_empty() { None } else { Some(referer.as_str()) };
                    match c.fetch_bytes_ex(&url, referer_opt, secs, cover_reverse_proxy) {
                        Ok(bytes) if !bytes.is_empty() => {
                            if ingest_explore_cover(cache_dir, &hash, &bytes) {
                                return vec![json!({
                                    "kind": "network", "hash": hash, "source": "书源封面", "label": "书源封面",
                                    "url": url, "referer": referer, "path": "", "reverse_proxy": cover_reverse_proxy
                                })];
                            }
                        }
                        Ok(_) => {}
                        Err(e) => eprintln!("cover_candidates: 书源封面 failed {}: {}", url, e),
                    }
                    Vec::new()
                }))
            } else { None };
            let mut handles = Vec::new();
            if !title.is_empty() {
                let specs: [(&str, Option<&str>, fn(&LegadoClient, &str, &str, u64) -> Result<Vec<String>>); 5] = [
                    ("Google Books", None, google_candidates),
                    ("豆瓣读书", Some("https://book.douban.com/"), douban_candidates),
                    ("起点中文网", Some("https://m.qidian.com/"), qidian_candidates),
                    ("番茄小说", Some("https://fanqienovel.com/"), fanqie_candidates),
                    ("Open Library", None, openlibrary_candidates),
                ];
                for (source, referer, query_fn) in specs {
                    let client = LegadoClient::clone(client);
                    let title = title.clone();
                    let author = author.clone();
                    handles.push(scope.spawn(move || -> Vec<Value> {
                        let query_secs = if source == "Open Library" { qsecs.min(3) } else { qsecs };
                        let urls = match query_fn(&client, &title, &author, query_secs) {
                            Ok(u) => u,
                            Err(e) => { eprintln!("cover_candidates: {} failed: {}", source, e); return Vec::new(); }
                        };
                        let limit = if source == "豆瓣读书" || source == "起点中文网" || source == "番茄小说" { 4 } else { 2 };
                        let dl_secs = if source == "Open Library" { isecs.min(3) } else { isecs };
                        let mut list: Vec<Value> = Vec::new();
                        let mut local_seen: HashSet<String> = HashSet::new();
                        let mut taken = 0usize;
                        for url in urls {
                            if taken >= limit { break; }
                            let hash = fnv16(&url);
                            if !local_seen.insert(hash.clone()) { continue; }
                            match client.fetch_bytes(&url, referer, dl_secs) {
                                Ok(bytes) if !bytes.is_empty() => {
                                    if ingest_explore_cover(cache_dir, &hash, &bytes) {
                                        list.push(json!({
                                            "kind": "network", "hash": hash, "source": source, "label": source,
                                            "url": url, "referer": referer.unwrap_or(""), "path": "", "reverse_proxy": false
                                        }));
                                        taken += 1;
                                    }
                                }
                                Ok(_) => {}
                                Err(e) => {
                                    eprintln!("cover_candidates: {} download failed {}: {}", source, url, e);
                                    break;
                                }
                            }
                        }
                        list
                    }));
                }
            }
            let cover_list = cover_handle.and_then(|h| h.join().ok()).unwrap_or_default();
            let per_source = handles.into_iter().filter_map(|h| h.join().ok()).collect();
            (cover_list, per_source)
        });
        // 书源封面优先，再按固定来源顺序合并，总数受 18 张上限约束（弹窗每页 6 张，翻页浏览）
        for item in cover_list.into_iter().chain(per_source.into_iter().flatten()) {
            if out.len() >= 18 { break; }
            let Some(hash) = item.get("hash").and_then(Value::as_str) else { continue };
            if seen_hash.insert(hash.to_string()) { out.push(item); }
        }
    }
    Ok(json!({ "candidates": out }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn douban_large_cover_upgrades_size_segment() {
        assert_eq!(
            douban_large_cover("https://img3.doubanio.com/view/subject/s/public/s2768378.jpg"),
            "https://img3.doubanio.com/view/subject/l/public/s2768378.jpg"
        );
        assert_eq!(douban_large_cover("https://img.example.com/a.jpg"), "https://img.example.com/a.jpg");
    }

    #[test]
    fn norm_title_ignores_punctuation_and_case() {
        assert_eq!(norm_title(" 三体 · Three Body "), "三体threebody");
    }

    #[test]
    fn fanqie_cover_url_switches_cdn_host() {
        assert_eq!(
            fanqie_cover_url("https://p6-tt.bytecdn.cn/novel-pic/abc~tplv-shrink:640:0.image"),
            "https://p6-novel.byteimg.com/novel-pic/abc~tplv-shrink:640:0.image"
        );
        assert_eq!(
            fanqie_cover_url("//p3-tt.bytecdn.cn/novel-pic/abc~tplv-shrink:640:0.image"),
            "https://p3-novel.byteimg.com/novel-pic/abc~tplv-shrink:640:0.image"
        );
        assert_eq!(
            fanqie_cover_url("https://p3-novel.byteimg.com/novel-pic/abc.image"),
            "https://p3-novel.byteimg.com/novel-pic/abc.image"
        );
    }
}
