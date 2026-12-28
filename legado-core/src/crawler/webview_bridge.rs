//! WebView 渲染桥（设备端）：把 webView:true 请求与 startBrowserAwait/showBrowser
//! 排队到 cache/webview-queue/，由电脑端一隅助手轮询认领并用 WebView2 渲染。
//! 设备 Web 服务（legado-kindle-rs/src/web.rs）负责 /webview/tasks、/webview/result 与心跳文件。
use crate::crawler::fetcher::{FetchResponse, HttpMethod, RequestSpec};
use crate::crawler::source_session::SourceCookieJar;
use crate::service::book_service::ShowBrowserRequest;
use crate::service::webview_cookies::CookieRecord;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static ROOT: OnceLock<PathBuf> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(1);

/// 心跳有效期：一隅助手每 0.9-2 秒轮询一次，超过该窗口视为离线。
const HEARTBEAT_FRESH_MS: u64 = 10_000;

pub fn configure_root(root: &Path) {
    let _ = ROOT.set(root.to_path_buf());
}

fn queue_dir() -> Option<PathBuf> {
    ROOT.get().map(|r| r.join("cache").join("webview-queue"))
}

fn heartbeat_path() -> Option<PathBuf> {
    ROOT.get().map(|r| r.join("cache").join("webview-heartbeat"))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn agent_online() -> bool {
    let Some(path) = heartbeat_path() else { return false; };
    let Ok(text) = std::fs::read_to_string(path) else { return false; };
    let Ok(ts) = text.trim().parse::<u64>() else { return false; };
    now_ms().abs_diff(ts) <= HEARTBEAT_FRESH_MS
}

fn next_id() -> String {
    format!("{}-{}-{}", now_ms(), std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed))
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn method_name(method: &HttpMethod) -> &'static str {
    match method {
        HttpMethod::GET => "GET",
        HttpMethod::POST => "POST",
        HttpMethod::HEAD => "HEAD",
        HttpMethod::PUT => "PUT",
        HttpMethod::PATCH => "PATCH",
        HttpMethod::DELETE => "DELETE",
    }
}

fn header_cookie_pairs(headers: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (key, value) in headers {
        if !key.eq_ignore_ascii_case("cookie") {
            continue;
        }
        for part in value.split(';') {
            let part = part.trim();
            let Some((name, val)) = part.split_once('=') else { continue; };
            let name = name.trim();
            if name.is_empty() { continue; }
            out.push((name.to_string(), val.trim().to_string()));
        }
    }
    out
}

/// 合并书源会话 Cookie 与请求头 Cookie：jar 里已有的同名项优先（保持 WebView 回传的新鲜值），
/// 请求头里的其余 Cookie 作为补充注入 WebView。
pub fn combined_cookies(
    jar: Option<&SourceCookieJar>,
    headers: &[(String, String)],
    target_url: &str,
) -> Vec<CookieRecord> {
    let mut out = jar.map(|j| j.snapshot()).unwrap_or_default();
    let host = url::Url::parse(target_url.trim())
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_default();
    let secure = target_url.trim().starts_with("https://");
    for (name, value) in header_cookie_pairs(headers) {
        if out.iter().any(|c| c.name == name) {
            continue;
        }
        out.push(CookieRecord {
            name,
            value,
            domain: host.clone(),
            path: "/".to_string(),
            secure,
            http_only: false,
        });
    }
    out
}

/// 把 WebView 回传的 Cookie 写回书源会话 jar（按完整作用域，含 HttpOnly）。
pub fn apply_cookie_records(jar: &SourceCookieJar, final_url: &str, cookies: &[CookieRecord]) {
    let Ok(url) = url::Url::parse(final_url.trim()) else { return; };
    if url.scheme() != "http" && url.scheme() != "https" { return; }
    for cookie in cookies {
        let name = cookie.name.trim();
        if name.is_empty() { continue; }
        let path = if cookie.path.trim().is_empty() { "/" } else { cookie.path.trim() };
        let _ = jar.set_detailed(
            name,
            cookie.value.trim(),
            cookie.domain.trim(),
            path,
            cookie.secure,
            cookie.http_only,
            &url,
        );
    }
}

fn write_task(task: &Value) -> anyhow::Result<()> {
    let Some(dir) = queue_dir() else { anyhow::bail!("WebView 渲染不可用：缺少数据目录"); };
    std::fs::create_dir_all(&dir)?;
    let id = str_field(task, "id");
    let tmp = dir.join(format!("{id}.task.tmp"));
    let path = dir.join(format!("{id}.task.json"));
    let bytes = serde_json::to_vec(task)?;
    std::fs::write(&tmp, bytes)?;
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

fn cleanup_task_files(id: &str) {
    if let Some(dir) = queue_dir() {
        let _ = std::fs::remove_file(dir.join(format!("{id}.task.json")));
        let _ = std::fs::remove_file(dir.join(format!("{id}.running")));
    }
}

fn wait_result(id: &str, wait: Duration) -> anyhow::Result<Value> {
    let Some(dir) = queue_dir() else { anyhow::bail!("WebView 渲染不可用：缺少数据目录"); };
    let result_path = dir.join(format!("{id}.result.json"));
    let start = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(&result_path) {
            let _ = std::fs::remove_file(&result_path);
            cleanup_task_files(id);
            return serde_json::from_str::<Value>(&text)
                .map_err(|e| anyhow::anyhow!("WebView 返回格式错误: {e}"));
        }
        if start.elapsed() >= wait {
            // 还没被认领的任务直接撤回，避免离线后留下陈旧任务。
            if let Some(dir) = queue_dir() {
                let task_path = dir.join(format!("{id}.task.json"));
                if task_path.exists() { let _ = std::fs::remove_file(task_path); }
            }
            anyhow::bail!("等待一隅助手返回超时");
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

/// 执行 webView:true 请求：排队给一隅助手渲染，等待结果并回填 HTML / 最终 URL / Cookie。
pub fn render(req: &RequestSpec, jar: &SourceCookieJar) -> anyhow::Result<FetchResponse> {
    if queue_dir().is_none() {
        anyhow::bail!("WebView 渲染不可用：缺少数据目录");
    }
    if !agent_online() {
        anyhow::bail!("需要 WebView 渲染：请在电脑上打开「一隅助手」→ 书源登录，连接此设备后重试");
    }
    if !matches!(req.method, HttpMethod::GET) {
        anyhow::bail!("WebView 渲染暂不支持 {} 请求", method_name(&req.method));
    }
    let target_url = crate::crawler::reverse_proxy::unwrap_url_str(&req.url);
    let cookies = combined_cookies(Some(jar), &req.headers, &target_url);
    let user_agent = req.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(crate::crawler::http_client::current_user_agent);
    let delay_ms = req.web_view_delay_time.max(1200).min(15_000);
    let id = next_id();
    let task = json!({
        "id": id,
        "kind": "render",
        "url": target_url,
        "method": "GET",
        "html": "",
        "web_js": req.web_js.clone().unwrap_or_default(),
        "preload_js": "",
        "delay_ms": delay_ms,
        "timeout_ms": 0,
        "title": "",
        "user_agent": user_agent,
        "cookies": serde_json::to_value(&cookies).unwrap_or_else(|_| Value::Array(Vec::new())),
    });
    let started = Instant::now();
    write_task(&task)?;
    let wait = Duration::from_millis((delay_ms + 18_000).min(30_000));
    let result = wait_result(&id, wait)?;
    let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if !ok {
        let err = str_field(&result, "error");
        anyhow::bail!(
            "WebView 渲染失败：{}",
            if err.trim().is_empty() { "一隅助手未返回结果" } else { err.trim() }
        );
    }
    let final_url = {
        let u = str_field(&result, "url");
        if u.trim().is_empty() { target_url } else { u }
    };
    if let Some(list) = result.get("cookies").and_then(Value::as_array) {
        let records: Vec<CookieRecord> = list
            .iter()
            .filter_map(|v| serde_json::from_value::<CookieRecord>(v.clone()).ok())
            .collect();
        apply_cookie_records(jar, &final_url, &records);
    }
    let html = str_field(&result, "html");
    if html.trim().is_empty() {
        anyhow::bail!("WebView 渲染结果为空");
    }
    let response_url = crate::crawler::reverse_proxy::unwrap_url_str(&final_url);
    eprintln!(
        "webview render ok url={} bytes={} ms={}",
        response_url,
        html.len(),
        started.elapsed().as_millis()
    );
    Ok(FetchResponse {
        url: response_url,
        status: 200,
        body: html,
        raw_body: Vec::new(),
        content_type: Some("text/html; charset=utf-8".to_string()),
        headers: Vec::new(),
        is_successful: true,
    })
}

pub struct BrowserOutcome {
    pub url: String,
    pub html: String,
    pub cookies: Vec<CookieRecord>,
}

/// 交互式浏览器任务：kind=browser 会在一隅助手中弹出可见窗口，等待用户完成操作并关闭窗口。
/// wait_on_close=false 时（startBrowser）只排队打开窗口，不等待结果。
pub fn run_browser(
    req: &ShowBrowserRequest,
    cookies: &[CookieRecord],
    timeout_ms: u64,
    wait_on_close: bool,
) -> anyhow::Result<BrowserOutcome> {
    if queue_dir().is_none() {
        anyhow::bail!("browser not available");
    }
    if !agent_online() {
        anyhow::bail!("需要 WebView 渲染：请在电脑上打开「一隅助手」→ 书源登录，连接此设备后重试");
    }
    let id = next_id();
    let task = json!({
        "id": id,
        "kind": "browser",
        "url": req.url,
        "method": "GET",
        "html": req.html.clone().unwrap_or_default(),
        "preload_js": req.preload_js.clone().unwrap_or_default(),
        "web_js": "",
        "delay_ms": 0,
        "timeout_ms": if wait_on_close { timeout_ms } else { 0 },
        "title": req.title.clone().unwrap_or_default(),
        "user_agent": "",
        "cookies": serde_json::to_value(cookies).unwrap_or_else(|_| Value::Array(Vec::new())),
    });
    write_task(&task)?;
    if !wait_on_close {
        return Ok(BrowserOutcome { url: req.url.clone(), html: String::new(), cookies: Vec::new() });
    }
    let result = wait_result(&id, Duration::from_millis(timeout_ms.saturating_add(5_000)))?;
    let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if !ok {
        let err = str_field(&result, "error");
        anyhow::bail!(
            "{}",
            if err.trim().is_empty() { "等待页面操作超时" } else { err.trim() }
        );
    }
    let url = {
        let u = str_field(&result, "url");
        if u.trim().is_empty() { req.url.clone() } else { u }
    };
    let html = str_field(&result, "html");
    let cookies = result
        .get("cookies")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(|v| serde_json::from_value::<CookieRecord>(v.clone()).ok()).collect())
        .unwrap_or_default();
    Ok(BrowserOutcome { url, html, cookies })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn combined_cookies_keeps_jar_value_and_adds_header_pairs() {
        let jar = SourceCookieJar::new(None);
        let url = url::Url::parse("https://book.washai.net/book/a.html").unwrap();
        jar.set_detailed("fresh", "jar", ".book.washai.net", "/", true, true, &url).unwrap();
        let headers = vec![("Cookie".to_string(), "fresh=header; extra=1".to_string())];
        let merged = combined_cookies(Some(&jar), &headers, url.as_str());
        assert!(merged.iter().any(|c| c.name == "fresh" && c.value == "jar"));
        assert!(merged.iter().any(|c| c.name == "extra" && c.value == "1" && c.domain == "book.washai.net"));
    }

    #[test]
    fn render_roundtrip_through_queue() {
        let root = std::env::temp_dir().join(format!("legado-wv-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cache").join("webview-queue")).unwrap();
        configure_root(&root);
        let heartbeat = root.join("cache").join("webview-heartbeat");
        std::fs::write(&heartbeat, now_ms().to_string()).unwrap();
        let jar = SourceCookieJar::new(None);
        let url = url::Url::parse("https://book.washai.net/book/1/2.html").unwrap();
        jar.set_detailed("jar_cookie", "jv", ".book.washai.net", "/", true, false, &url).unwrap();

        let queue = root.join("cache").join("webview-queue");
        let (tx, rx) = mpsc::channel::<Value>();
        let q2 = queue.clone();
        let hb2 = heartbeat.clone();
        let assistant = std::thread::spawn(move || {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(6) {
                let _ = std::fs::write(&hb2, now_ms().to_string());
                if let Ok(rd) = std::fs::read_dir(&q2) {
                    for ent in rd.flatten() {
                        let name = ent.file_name().to_string_lossy().to_string();
                        if !name.ends_with(".task.json") { continue; }
                        let path = ent.path();
                        let running = path.with_file_name(name.replace(".task.json", ".running"));
                        if std::fs::rename(&path, &running).is_err() { continue; }
                        let task: Value = serde_json::from_str(&std::fs::read_to_string(&running).unwrap()).unwrap();
                        let id = str_field(&task, "id");
                        let _ = tx.send(task.clone());
                        let result = json!({
                            "id": id,
                            "ok": true,
                            "url": "https://book.washai.net/book/1/2.html",
                            "html": "<div id=\"showReading\"><div class=\"readChapterAppendBody\"><p>第一段正文</p><p>第二段正文</p></div></div>",
                            "cookies": [{
                                "name": "novel_front_proof",
                                "value": "pv",
                                "domain": "book.washai.net",
                                "path": "/",
                                "secure": true,
                                "http_only": false
                            }]
                        });
                        std::fs::write(q2.join(format!("{id}.result.json")), serde_json::to_vec(&result).unwrap()).unwrap();
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(80));
            }
        });
        let spec = RequestSpec {
            url: "https://book.washai.net/book/1/2.html".to_string(),
            method: HttpMethod::GET,
            headers: vec![("Cookie".to_string(), "header_cookie=hv".to_string())],
            web_view: true,
            web_js: Some("document.documentElement.outerHTML".to_string()),
            web_view_delay_time: 100,
            ..Default::default()
        };
        let res = render(&spec, &jar).expect("render");
        assistant.join().unwrap();
        let task = rx.recv().unwrap();
        assert_eq!(str_field(&task, "kind"), "render");
        assert_eq!(str_field(&task, "url"), "https://book.washai.net/book/1/2.html");
        assert_eq!(str_field(&task, "web_js"), "document.documentElement.outerHTML");
        let sent = task.get("cookies").and_then(|v| v.as_array()).unwrap();
        assert!(sent.iter().any(|c| c.get("name").and_then(|v| v.as_str()) == Some("jar_cookie")));
        assert!(sent.iter().any(|c| c.get("name").and_then(|v| v.as_str()) == Some("header_cookie")));
        assert!(res.body.contains("第一段正文"));
        assert_eq!(res.status, 200);
        let stored = jar.get(&url);
        assert!(stored.contains("novel_front_proof=pv"), "stored={stored}");
        // 心跳过期时必须立即报离线错误，而不是空等。
        std::fs::write(&heartbeat, "1").unwrap();
        assert!(!agent_online());
        let err = render(&spec, &jar).unwrap_err().to_string();
        assert!(err.contains("一隅助手"), "err={err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

