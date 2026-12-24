//! 飞牛书库（FnReader）客户端：`/api/m/info`、`/api/m/shelf`、`/api/m/progress`。
//!
//! FnReader 是跑在 NAS 上的 Legado 书源服务端（4.0.21+，5.x 兼容）。本模块只做三件事：
//! 校验连接/令牌、拉取书架、回传阅读进度；书源规则解析仍走既有 `rule_engine`。
//!
//! 协议要点（FnReader `docs/手机接入API.md`）：
//! - 鉴权：请求头 `X-Api-Token: <token>`（优先 header，避免 token 进日志/URL）。
//! - `GET  /api/m/info`     → `{app, version, tokenRequired, endpoints:[...]}`
//! - `GET  /api/m/shelf`    → `{books:[{bookUrl, name, author, durChapterIndex, totalChapterNum, ...}]}`
//! - `POST /api/m/progress` → 请求体 `{bookUrl, index, pos, title}`，返回 `{ok:true}` 之类
//!
//! 错误信息直接面向用户（App 会原样显示在状态行/提示里），统一用中文：
//! - 401/403 → 「token 无效」
//! - 409     → 「目录生成中，稍后重试」
//! - 连不上  → 「连不上飞牛书库（base）：…」
//! - 超时    → 「飞牛书库请求超时（N 秒）」
//!
//! 请求走直连（`no_proxy`）：FnReader 在局域网里，系统代理（Clash 等）反而可能把
//! 局域网地址转出去导致失败。

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::time::Duration;

/// 默认超时（秒）；调用方传 0 时使用。
const DEFAULT_TIMEOUT_SECS: u32 = 20;
/// 超时上限（秒），与 worker 其他网络 op 的 clamp 保持一致。
const MAX_TIMEOUT_SECS: u32 = 60;
/// 错误信息里截取的响应体最大字符数，避免大 HTML 灌进界面。
const MAX_ERROR_BODY: usize = 120;

/// 规范化 FnReader 地址：去空白与末尾 `/`；只接受 http/https。
pub fn normalize_base(base: &str) -> Result<String> {
    let b = base.trim().trim_end_matches('/');
    if b.is_empty() {
        bail!("飞牛书库地址为空");
    }
    let lower = b.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        bail!("飞牛书库地址需以 http:// 或 https:// 开头");
    }
    Ok(b.to_string())
}

fn effective_timeout(timeout: u32) -> u32 {
    if timeout == 0 { DEFAULT_TIMEOUT_SECS } else { timeout.min(MAX_TIMEOUT_SECS) }
}

/// 入口：`action` = `info` | `shelf` | `progress`。
pub fn handle(action: &str, base: &str, token: &str, params: &Value, timeout: u32) -> Result<Value> {
    let base = normalize_base(base)?;
    let secs = effective_timeout(timeout);
    match action {
        "info" => info(&base, token, secs),
        "shelf" => shelf(&base, token, secs),
        "progress" => progress(&base, token, params, secs),
        other => bail!("unknown fnreader action: {other}"),
    }
}

/// 校验连接并读取 `/api/m/info`（token 校验 + 版本/接口列表）。
pub fn info(base: &str, token: &str, secs: u32) -> Result<Value> {
    let token = require_token(token)?;
    let url = format!("{base}/api/m/info");
    let client = client(secs)?;
    let resp = client
        .get(&url)
        .header("X-Api-Token", token)
        .send()
        .map_err(|e| send_err(base, secs, e))?;
    read_json(resp, "连接校验")
}

/// 拉取书架：`/api/m/shelf`，要求响应含 `books` 数组，原样透传。
pub fn shelf(base: &str, token: &str, secs: u32) -> Result<Value> {
    let token = require_token(token)?;
    let url = format!("{base}/api/m/shelf");
    let client = client(secs)?;
    let resp = client
        .get(&url)
        .header("X-Api-Token", token)
        .send()
        .map_err(|e| send_err(base, secs, e))?;
    let v = read_json(resp, "书架")?;
    if !v.get("books").map(Value::is_array).unwrap_or(false) {
        bail!("飞牛书库书架响应缺少 books 数组");
    }
    Ok(v)
}

/// 回传阅读进度：`POST /api/m/progress`，请求体 `{bookUrl, index, pos, title}`。
pub fn progress(base: &str, token: &str, params: &Value, secs: u32) -> Result<Value> {
    let token = require_token(token)?;
    let book_url = params
        .get("bookUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if book_url.is_empty() {
        bail!("飞牛书库进度回传缺少 bookUrl");
    }
    let index = params.get("index").and_then(Value::as_i64).unwrap_or(0).max(0);
    let pos = params.get("pos").and_then(Value::as_i64).unwrap_or(0).max(0);
    let title = params.get("title").and_then(Value::as_str).unwrap_or("");
    let url = format!("{base}/api/m/progress");
    let client = client(secs)?;
    let resp = client
        .post(&url)
        .header("X-Api-Token", token)
        .json(&json!({ "bookUrl": book_url, "index": index, "pos": pos, "title": title }))
        .send()
        .map_err(|e| send_err(base, secs, e))?;
    let status = resp.status().as_u16();
    let text = resp.text().unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(map_http_error(status, &text, "进度回传"));
    }
    // 200 空体或非 JSON 都按成功处理（FnReader 正常返回 {ok:true}）。
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(json!({ "ok": true }));
    }
    Ok(serde_json::from_str::<Value>(trimmed).unwrap_or_else(|_| json!({ "ok": true })))
}

fn require_token(token: &str) -> Result<&str> {
    let t = token.trim();
    if t.is_empty() {
        bail!("飞牛书库 token 为空，请在设置中填写访问令牌");
    }
    Ok(t)
}

fn client(secs: u32) -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(secs as u64))
        .connect_timeout(Duration::from_secs(secs.min(10) as u64))
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .no_proxy()
        .build()
        .context("创建飞牛书库 HTTP 客户端失败")
}

fn read_json(resp: reqwest::blocking::Response, what: &str) -> Result<Value> {
    let status = resp.status().as_u16();
    let text = resp.text().unwrap_or_default();
    if !(200..300).contains(&status) {
        return Err(map_http_error(status, &text, what));
    }
    serde_json::from_str::<Value>(text.trim())
        .map_err(|e| anyhow!("飞牛书库{what}响应不是合法 JSON：{e}"))
}

fn map_http_error(status: u16, body: &str, what: &str) -> anyhow::Error {
    match status {
        401 | 403 => anyhow!("飞牛书库{what}失败：token 无效（{status}）"),
        409 => anyhow!("飞牛书库{what}失败：目录生成中，稍后重试（409）"),
        _ => {
            let snippet = truncate(&body.trim().replace(['\r', '\n'], " "), MAX_ERROR_BODY);
            if snippet.is_empty() {
                anyhow!("飞牛书库{what}失败：HTTP {status}")
            } else {
                anyhow!("飞牛书库{what}失败：HTTP {status}：{snippet}")
            }
        }
    }
}

fn send_err(base: &str, secs: u32, err: reqwest::Error) -> anyhow::Error {
    if err.is_timeout() {
        anyhow!("飞牛书库请求超时（{secs} 秒）")
    } else if err.is_connect() {
        anyhow!("连不上飞牛书库（{base}）：{}", truncate(&err.to_string(), MAX_ERROR_BODY))
    } else {
        anyhow!("飞牛书库请求失败：{}", truncate(&err.to_string(), MAX_ERROR_BODY))
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    struct Captured {
        method: String,
        path: String,
        headers: Vec<(String, String)>,
        body: String,
    }

    fn header<'a>(cap: &'a Captured, name: &str) -> Option<&'a str> {
        cap.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    /// 起一个只服务一次的本地 HTTP 桩：捕获请求后按 (status, body) 回应。
    fn mock_server(status: u16, body: &'static str) -> (String, mpsc::Receiver<Captured>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf: Vec<u8> = Vec::new();
            let mut tmp = [0u8; 4096];
            let header_end = loop {
                match stream.read(&mut tmp) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => {
                        buf.extend_from_slice(&tmp[..n]);
                        if let Some(pos) = find(&buf, b"\r\n\r\n") {
                            break pos + 4;
                        }
                    }
                }
            };
            let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
            let mut lines = head.split("\r\n");
            let first = lines.next().unwrap_or("");
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let mut headers: Vec<(String, String)> = Vec::new();
            let mut content_len = 0usize;
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    let v = v.trim();
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        content_len = v.parse().unwrap_or(0);
                    }
                    headers.push((k.trim().to_string(), v.to_string()));
                }
            }
            while buf.len() < header_end + content_len {
                match stream.read(&mut tmp) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&tmp[..n]),
                }
            }
            let end = buf.len().min(header_end + content_len);
            let captured = Captured {
                method,
                path,
                headers,
                body: String::from_utf8_lossy(&buf[header_end..end]).to_string(),
            };
            let _ = tx.send(captured);
            let reason = match status {
                200 => "OK",
                401 => "Unauthorized",
                403 => "Forbidden",
                409 => "Conflict",
                500 => "Internal Server Error",
                _ => "OK",
            };
            let resp = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        });
        (format!("http://{addr}"), rx)
    }

    #[test]
    fn info_sends_token_header_and_parses_json() {
        let (base, rx) = mock_server(
            200,
            r#"{"app":"阅读","version":"5.1.1","tokenRequired":true,"endpoints":["/api/m/shelf"]}"#,
        );
        // 末尾多带的斜杠应被 normalize_base 去掉，请求路径不能出现 //api。
        let v = handle("info", &format!("{base}/"), "tok-123", &json!({}), 5).expect("info ok");
        assert_eq!(v["version"], "5.1.1");
        assert_eq!(v["tokenRequired"], true);
        let cap = rx.recv().expect("captured");
        assert_eq!(cap.method, "GET");
        assert_eq!(cap.path, "/api/m/info");
        assert_eq!(header(&cap, "x-api-token"), Some("tok-123"));
    }

    #[test]
    fn shelf_returns_books_payload() {
        let (base, rx) = mock_server(
            200,
            r#"{"books":[{"bookUrl":"https://example.com/book/1","name":"诡秘之主","author":"爱潜水的乌贼","durChapterIndex":128,"totalChapterNum":2400}]}"#,
        );
        let v = handle("shelf", &base, "tok", &json!({}), 5).expect("shelf ok");
        assert_eq!(v["books"][0]["name"], "诡秘之主");
        assert_eq!(v["books"][0]["durChapterIndex"], 128);
        assert_eq!(v["books"][0]["totalChapterNum"], 2400);
        let cap = rx.recv().expect("captured");
        assert_eq!(cap.method, "GET");
        assert_eq!(cap.path, "/api/m/shelf");
        assert_eq!(header(&cap, "x-api-token"), Some("tok"));
    }

    #[test]
    fn shelf_without_books_array_is_reported() {
        let (base, _rx) = mock_server(200, r#"{"ok":true}"#);
        let err = handle("shelf", &base, "tok", &json!({}), 5).expect_err("should fail");
        assert!(err.to_string().contains("books"), "err = {err}");
    }

    #[test]
    fn progress_posts_json_body_with_token() {
        let (base, rx) = mock_server(200, r#"{"ok":true}"#);
        let params = json!({
            "bookUrl": "https://example.com/book/1",
            "index": 128,
            "pos": 42,
            "title": "第 128 章 雾起"
        });
        let v = handle("progress", &base, "tok", &params, 5).expect("progress ok");
        assert_eq!(v["ok"], true);
        let cap = rx.recv().expect("captured");
        assert_eq!(cap.method, "POST");
        assert_eq!(cap.path, "/api/m/progress");
        assert_eq!(header(&cap, "x-api-token"), Some("tok"));
        let body: Value = serde_json::from_str(&cap.body).expect("json body");
        assert_eq!(body["bookUrl"], "https://example.com/book/1");
        assert_eq!(body["index"], 128);
        assert_eq!(body["pos"], 42);
        assert_eq!(body["title"], "第 128 章 雾起");
    }

    #[test]
    fn progress_empty_body_is_treated_as_ok() {
        let (base, _rx) = mock_server(200, "");
        let params = json!({"bookUrl": "https://example.com/book/1", "index": 0});
        let v = handle("progress", &base, "tok", &params, 5).expect("progress ok");
        assert_eq!(v["ok"], true);
    }

    #[test]
    fn progress_without_book_url_is_rejected() {
        let err = handle("progress", "http://127.0.0.1:1", "tok", &json!({"index": 3}), 5)
            .expect_err("should fail");
        assert!(err.to_string().contains("bookUrl"), "err = {err}");
    }

    #[test]
    fn unauthorized_maps_to_token_invalid() {
        let (base, _rx) = mock_server(401, r#"{"error":"token 无效"}"#);
        let err = handle("shelf", &base, "bad", &json!({}), 5).expect_err("401");
        let msg = err.to_string();
        assert!(msg.contains("token 无效"), "msg = {msg}");
        assert!(msg.contains("401"), "msg = {msg}");
    }

    #[test]
    fn conflict_maps_to_retry_message() {
        let (base, _rx) = mock_server(409, r#"{"error":"TOC_COOLDOWN"}"#);
        let err = handle("shelf", &base, "tok", &json!({}), 5).expect_err("409");
        assert!(err.to_string().contains("目录生成中"), "msg = {err}");
    }

    #[test]
    fn server_error_maps_to_http_status_with_snippet() {
        let (base, _rx) = mock_server(500, "boom");
        let err = handle("info", &base, "tok", &json!({}), 5).expect_err("500");
        let msg = err.to_string();
        assert!(msg.contains("HTTP 500"), "msg = {msg}");
        assert!(msg.contains("boom"), "msg = {msg}");
    }

    #[test]
    fn non_json_success_body_is_reported() {
        let (base, _rx) = mock_server(200, "<html>oops</html>");
        let err = handle("info", &base, "tok", &json!({}), 5).expect_err("bad json");
        assert!(err.to_string().contains("不是合法 JSON"), "msg = {err}");
    }

    #[test]
    fn connect_refused_maps_to_cannot_connect() {
        // 先占一个端口再释放，保证该端口无人监听。
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let err = handle("shelf", &format!("http://{addr}"), "tok", &json!({}), 5)
            .expect_err("refused");
        let msg = err.to_string();
        assert!(msg.contains("连不上飞牛书库"), "msg = {msg}");
    }

    #[test]
    fn invalid_base_is_rejected() {
        let err = handle("info", "ftp://192.168.1.10:1122", "tok", &json!({}), 5).expect_err("bad base");
        assert!(err.to_string().contains("http://"), "msg = {err}");
        let err = handle("info", "   ", "tok", &json!({}), 5).expect_err("empty base");
        assert!(err.to_string().contains("地址为空"), "msg = {err}");
    }

    #[test]
    fn empty_token_is_rejected_before_request() {
        let err = handle("info", "http://127.0.0.1:1", "   ", &json!({}), 5).expect_err("empty token");
        assert!(err.to_string().contains("token"), "msg = {err}");
    }

    #[test]
    fn unknown_action_is_rejected() {
        let err = handle("delete", "http://127.0.0.1:1", "tok", &json!({}), 5).expect_err("unknown");
        assert!(err.to_string().contains("unknown fnreader action"), "msg = {err}");
    }

    #[test]
    fn timeout_is_clamped_and_zero_uses_default() {
        assert_eq!(effective_timeout(0), DEFAULT_TIMEOUT_SECS);
        assert_eq!(effective_timeout(999), MAX_TIMEOUT_SECS);
        assert_eq!(effective_timeout(5), 5);
    }
}
