//! 书源登录：连接设备 Web 服务，打开 WebView2 登录窗口并在关窗后读取 Cookie 同步到设备。
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const WINDOW_LABEL: &str = "source-login";

/// 规范化设备 Web 地址：补 http://、去尾部斜杠。
pub fn normalize_base(addr: &str) -> String {
    let mut a = addr.trim().trim_end_matches('/').to_string();
    if a.is_empty() {
        return String::new();
    }
    if !a.starts_with("http://") && !a.starts_with("https://") {
        a = format!("http://{a}");
    }
    a
}

fn parse_envelope(v: Value, action: &str) -> Result<Value, String> {
    let ok = v.get("isSuccess").and_then(|x| x.as_bool()).unwrap_or(false);
    if ok {
        Ok(v.get("data").cloned().unwrap_or(Value::Null))
    } else {
        let msg = v.get("errorMsg").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        Err(if msg.is_empty() { format!("{action}失败") } else { format!("{action}失败：{msg}") })
    }
}

/// 拉取设备上的书源登录摘要列表。
pub fn fetch_login_list(addr: &str) -> Result<Vec<Value>, String> {
    let base = normalize_base(addr);
    if base.is_empty() {
        return Err("请先填写设备地址".to_string());
    }
    let url = format!("{base}/booksource/loginList");
    let resp = ureq::get(&url)
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|e| format!("连接设备失败：{e}"))?;
    let v: Value = resp.into_json().map_err(|e| format!("解析设备返回失败：{e}"))?;
    let data = parse_envelope(v, "读取书源列表")?;
    match data {
        Value::Array(a) => Ok(a),
        _ => Err("设备返回格式异常".to_string()),
    }
}

/// 把 Cookie 写入（或清除）设备上对应书源的请求头。
pub fn set_cookie(addr: &str, source_url: &str, cookie: &str) -> Result<Value, String> {
    let base = normalize_base(addr);
    if base.is_empty() {
        return Err("请先填写设备地址".to_string());
    }
    let url = format!("{base}/booksource/cookie");
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(10))
        .send_json(json!({"url": source_url, "cookie": cookie}))
        .map_err(|e| format!("写入设备失败：{e}"))?;
    let v: Value = resp.into_json().map_err(|e| format!("解析设备返回失败：{e}"))?;
    parse_envelope(v, "同步 Cookie")
}

/// 把 (name, value) 列表拼成请求头 Cookie 字符串。
pub fn format_cookie_header<'a, I: IntoIterator<Item = (&'a str, &'a str)>>(items: I) -> String {
    let mut out: Vec<String> = Vec::new();
    for (name, value) in items {
        let n = name.trim();
        if n.is_empty() {
            continue;
        }
        out.push(format!("{}={}", n, value.trim()));
    }
    out.join("; ")
}

pub fn cookie_pair_count(cookie: &str) -> usize {
    cookie
        .split(';')
        .filter(|p| {
            let p = p.trim();
            !p.is_empty() && p.contains('=')
        })
        .count()
}

const LOGIN_HINT_JS: &str = r#"(function(){
  try {
    var add = function () {
      if (!document.body || document.getElementById('__yiyu_login_hint')) return;
      var d = document.createElement('div');
      d.id = '__yiyu_login_hint';
      d.style.cssText = 'position:fixed;left:50%;bottom:14px;transform:translateX(-50%);z-index:2147483647;background:rgba(23,22,20,.88);color:#fff;font:12px/1.5 "Microsoft YaHei",sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none;box-shadow:0 4px 14px rgba(0,0,0,.25);max-width:90vw;text-align:center;';
      d.textContent = '登录完成后直接关闭本窗口，Cookie 会自动同步到设备';
      document.body.appendChild(d);
    };
    if (document.body) add(); else document.addEventListener('DOMContentLoaded', add);
  } catch (e) {}
})();"#;

/// 打开独立 WebView2 登录窗口；关窗后读取登录地址、窗口当前地址与书源站点域名的 Cookie
/// 合并后同步到设备。`site_url` 为书源站点地址（可为空），用于一并收集该站点的 Cookie。
pub fn open_login_window(
    app: &AppHandle,
    addr: String,
    source_url: String,
    source_name: String,
    login_url: String,
    site_url: String,
) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(WINDOW_LABEL) {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = tauri::Url::parse(login_url.trim()).map_err(|e| format!("登录地址无效：{e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("只支持 http/https 登录地址".to_string());
    }
    let title = format!("书源登录 — {}", source_name);
    let win = WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::External(url.clone()))
        .title(title)
        .inner_size(920.0, 760.0)
        .min_inner_size(720.0, 560.0)
        .center()
        .initialization_script(LOGIN_HINT_JS)
        .on_page_load(|_w, payload| {
            crate::paths::log_line(&format!("login page load url={}", payload.url()));
        })
        .build()
        .map_err(|e| format!("打开登录窗口失败：{e}"))?;
    crate::paths::log_line(&format!(
        "login window built url={}",
        win.url().map(|u| u.to_string()).unwrap_or_default()
    ));
    let app_handle = app.clone();
    let closing = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    win.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            if closing.load(std::sync::atomic::Ordering::SeqCst) {
                // 同步完成后的第二次关闭：放行
                return;
            }
            closing.store(true, std::sync::atomic::Ordering::SeqCst);
            api.prevent_close();
            let addr2 = addr.clone();
            let src2 = source_url.clone();
            let app2 = app_handle.clone();
            let url2 = url.clone();
            let site2 = tauri::Url::parse(site_url.trim()).ok();
            // Windows WebView2 不能在事件处理器里直接读 Cookie，需在独立线程读取
            std::thread::spawn(move || {
                let win = app2.get_webview_window(WINDOW_LABEL);
                let current = win.as_ref().and_then(|w| w.url().ok());
                let urls = collect_cookie_urls(&url2, current.as_ref(), site2.as_ref());
                let mut groups: Vec<Vec<(String, String)>> = Vec::new();
                if let Some(w) = &win {
                    for u in &urls {
                        match w.cookies_for_url(u.clone()) {
                            Ok(list) => groups.push(
                                list.iter()
                                    .map(|c| (c.name().to_string(), c.value().to_string()))
                                    .collect(),
                            ),
                            Err(e) => crate::paths::log_line(&format!(
                                "login cookies error url={} err={e}",
                                u
                            )),
                        }
                    }
                } else {
                    crate::paths::log_line("login window missing");
                }
                let pairs = merge_cookie_pairs(groups);
                let cookie = format_cookie_header(pairs.iter().map(|(n, v)| (n.as_str(), v.as_str())));
                let count = cookie_pair_count(&cookie);
                crate::paths::log_line(&format!(
                    "login window closed source={} cookies={}",
                    src2, count
                ));
                let payload = if cookie.is_empty() {
                    json!({
                        "sourceUrl": src2,
                        "ok": false,
                        "message": "未检测到登录 Cookie，可能未完成登录或窗口提前关闭",
                        "cookieCount": 0,
                    })
                } else {
                    match set_cookie(&addr2, &src2, &cookie) {
                        Ok(_) => json!({
                            "sourceUrl": src2,
                            "ok": true,
                            "message": format!("已同步 {} 项 Cookie 到设备", count),
                            "cookieCount": count,
                        }),
                        Err(e) => json!({
                            "sourceUrl": src2,
                            "ok": false,
                            "message": e,
                            "cookieCount": count,
                        }),
                    }
                };
                if let Some(w) = app2.get_webview_window(WINDOW_LABEL) {
                    let _ = w.close();
                }
                let _ = app2.emit("source-login-result", payload);
            });
        }
    });
    Ok(())
}

fn url_host_key(u: &tauri::Url) -> String {
    format!(
        "{}://{}",
        u.scheme().to_ascii_lowercase(),
        u.host_str().unwrap_or("").to_ascii_lowercase()
    )
}

/// 需要抓取 Cookie 的地址：登录地址、窗口当前地址、书源站点地址；按 http(s) + 主机去重。
pub fn collect_cookie_urls(
    primary: &tauri::Url,
    current: Option<&tauri::Url>,
    site: Option<&tauri::Url>,
) -> Vec<tauri::Url> {
    let mut out: Vec<tauri::Url> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for u in [Some(primary), current, site].into_iter().flatten() {
        if u.scheme() != "http" && u.scheme() != "https" {
            continue;
        }
        let key = url_host_key(u);
        if key.ends_with("://") || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(u.clone());
    }
    out
}

/// 合并多组 (name, value)：同名 Cookie 以后出现的为准，保持首次出现的顺序。
pub fn merge_cookie_pairs(groups: Vec<Vec<(String, String)>>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for g in groups {
        for (name, value) in g {
            let n = name.trim().to_string();
            if n.is_empty() {
                continue;
            }
            let v = value.trim().to_string();
            if let Some(slot) = out.iter_mut().find(|(k, _)| *k == n) {
                slot.1 = v;
            } else {
                out.push((n, v));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_base_variants() {
        assert_eq!(normalize_base(" 10.0.0.147:1122/ "), "http://10.0.0.147:1122");
        assert_eq!(normalize_base("http://10.0.0.147:1122///"), "http://10.0.0.147:1122");
        assert_eq!(normalize_base("https://a.b/"), "https://a.b");
        assert_eq!(normalize_base("  "), "");
    }

    #[test]
    fn cookie_header_format_and_count() {
        let c = format_cookie_header([("sid", " abc "), ("", "skip"), ("uid", "2")]);
        assert_eq!(c, "sid=abc; uid=2");
        assert_eq!(cookie_pair_count(&c), 2);
        assert_eq!(cookie_pair_count(""), 0);
        assert_eq!(cookie_pair_count("a=1; b; c=3"), 2);
    }

    #[test]
    fn cookie_urls_collect_dedupes_by_host() {
        let u = |s: &str| tauri::Url::parse(s).unwrap();
        let primary = u("https://passport.qidian.com/login?x=1");
        let current = u("https://www.qidian.com/");
        let site = u("https://passport.qidian.com/other");
        let got = collect_cookie_urls(&primary, Some(&current), Some(&site));
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].host_str(), Some("passport.qidian.com"));
        assert_eq!(got[1].host_str(), Some("www.qidian.com"));
        let only = collect_cookie_urls(&u("http://a.b/"), None, None);
        assert_eq!(only.len(), 1);
        let ftp = collect_cookie_urls(&u("ftp://files.a/"), None, Some(&u("https://a.b/?q")));
        assert_eq!(ftp.len(), 1);
        assert_eq!(ftp[0].host_str(), Some("a.b"));
    }

    #[test]
    fn cookie_pairs_merge_overrides_same_name() {
        let groups = vec![
            vec![("sid".to_string(), "old".to_string()), ("uid".to_string(), "1".to_string())],
            vec![("sid".to_string(), "new".to_string()), ("".to_string(), "skip".to_string()), ("t".to_string(), " 9 ".to_string())],
        ];
        let pairs = merge_cookie_pairs(groups);
        assert_eq!(
            pairs,
            vec![
                ("sid".to_string(), "new".to_string()),
                ("uid".to_string(), "1".to_string()),
                ("t".to_string(), "9".to_string()),
            ]
        );
        let header = format_cookie_header(pairs.iter().map(|(n, v)| (n.as_str(), v.as_str())));
        assert_eq!(header, "sid=new; uid=1; t=9");
    }

    #[test]
    fn envelope_parsing() {
        assert_eq!(parse_envelope(json!({"isSuccess": true, "data": [1]}), "x").unwrap(), json!([1]));
        assert_eq!(parse_envelope(json!({"isSuccess": false, "errorMsg": "未找到书源"}), "同步").unwrap_err(), "同步失败：未找到书源");
        assert_eq!(parse_envelope(json!({"isSuccess": false}), "同步").unwrap_err(), "同步失败");
    }
}
