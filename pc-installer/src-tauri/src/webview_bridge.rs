//! WebView 渲染桥（电脑端）：轮询设备 /webview/tasks，用 WebView2 渲染页面后回传结果。
//! - kind=render：书源规则 webView:true，隐藏窗口加载页面，等待加载并执行 webJs，取回 HTML / 最终 URL / Cookie。
//! - kind=browser：startBrowserAwait / showBrowser，显示窗口让用户完成验证或登录，用户关窗后回传页面。
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub struct BridgeState {
    running: AtomicBool,
    started: AtomicBool,
    addr: Mutex<String>,
    active: AtomicUsize,
    last_status: Mutex<String>,
    last_task: Mutex<String>,
}

fn state() -> &'static Arc<BridgeState> {
    static S: OnceLock<Arc<BridgeState>> = OnceLock::new();
    S.get_or_init(|| {
        Arc::new(BridgeState {
            running: AtomicBool::new(false),
            started: AtomicBool::new(false),
            addr: Mutex::new(String::new()),
            active: AtomicUsize::new(0),
            last_status: Mutex::new("未启动".to_string()),
            last_task: Mutex::new(String::new()),
        })
    })
}

fn set_status(s: &str) {
    let st = state();
    if let Ok(mut g) = st.last_status.lock() {
        *g = s.to_string();
    }
}

fn get_addr() -> String {
    state().addr.lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn status() -> Value {
    let st = state();
    json!({
        "running": st.running.load(Ordering::SeqCst),
        "addr": get_addr(),
        "active": st.active.load(Ordering::SeqCst),
        "lastStatus": st.last_status.lock().map(|g| g.clone()).unwrap_or_default(),
        "lastTask": st.last_task.lock().map(|g| g.clone()).unwrap_or_default(),
    })
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn str_field_or(v: &Value, key: &str, default: &str) -> String {
    let s = str_field(v, key);
    if s.trim().is_empty() { default.to_string() } else { s }
}

fn envelope_data(v: Value, action: &str) -> Result<Value, String> {
    if v.get("isSuccess").and_then(|x| x.as_bool()).unwrap_or(false) {
        Ok(v.get("data").cloned().unwrap_or(Value::Null))
    } else {
        let msg = str_field(&v, "errorMsg");
        Err(if msg.trim().is_empty() { format!("{action}失败") } else { format!("{action}失败：{msg}") })
    }
}

fn fetch_tasks(addr: &str, claim: bool) -> Result<Vec<Value>, String> {
    let base = crate::source_login::normalize_base(addr);
    if base.is_empty() {
        return Err("设备地址为空".to_string());
    }
    let path = if claim { "webview/tasks" } else { "webview/ping" };
    let resp = ureq::get(&format!("{base}/{path}"))
        .timeout(Duration::from_secs(4))
        .call()
        .map_err(|e| format!("无法连接设备：{e}"))?;
    let v: Value = resp.into_json().map_err(|e| format!("解析设备返回失败：{e}"))?;
    let data = envelope_data(v, "读取渲染任务")?;
    Ok(data.as_array().cloned().unwrap_or_default())
}

fn post_result(addr: &str, payload: &Value) -> Result<(), String> {
    let base = crate::source_login::normalize_base(addr);
    if base.is_empty() {
        return Err("设备地址为空".to_string());
    }
    let resp = ureq::post(&format!("{base}/webview/result"))
        .timeout(Duration::from_secs(6))
        .send_json(payload.clone())
        .map_err(|e| format!("回传结果失败：{e}"))?;
    let v: Value = resp.into_json().map_err(|e| format!("解析设备返回失败：{e}"))?;
    envelope_data(v, "回传渲染结果").map(|_| ())
}

/// 启动桥：记住设备地址并开始轮询（幂等）。
pub fn start(app: AppHandle, addr: String) -> Value {
    let st = state();
    let base = crate::source_login::normalize_base(&addr);
    if let Ok(mut g) = st.addr.lock() {
        *g = base;
    }
    st.running.store(true, Ordering::SeqCst);
    if !st.started.swap(true, Ordering::SeqCst) {
        let app2 = app.clone();
        tauri::async_runtime::spawn_blocking(move || poll_loop(app2));
        let app3 = app;
        tauri::async_runtime::spawn_blocking(move || heartbeat_loop(app3));
    }
    set_status("已开启，等待渲染任务");
    status()
}

pub fn stop() -> Value {
    state().running.store(false, Ordering::SeqCst);
    set_status("已停止");
    status()
}

fn heartbeat_loop(_app: AppHandle) {
    let st = state();
    loop {
        std::thread::sleep(Duration::from_millis(2000));
        if !st.running.load(Ordering::SeqCst) {
            continue;
        }
        let addr = get_addr();
        if addr.is_empty() {
            continue;
        }
        let _ = fetch_tasks(&addr, false);
    }
}

fn poll_loop(app: AppHandle) {
    let st = state();
    loop {
        std::thread::sleep(Duration::from_millis(900));
        if !st.running.load(Ordering::SeqCst) {
            continue;
        }
        let addr = get_addr();
        if addr.is_empty() {
            continue;
        }
        if st.active.load(Ordering::SeqCst) >= 2 {
            continue;
        }
        match fetch_tasks(&addr, true) {
            Ok(tasks) => {
                if tasks.is_empty() {
                    let cur = st.last_status.lock().map(|g| g.clone()).unwrap_or_default();
                    if cur.starts_with("无法连接") || cur == "未启动" {
                        set_status("已连接，等待渲染任务");
                    }
                    continue;
                }
                for task in tasks {
                    if !st.running.load(Ordering::SeqCst) {
                        break;
                    }
                    let id = str_field(&task, "id");
                    let kind = str_field_or(&task, "kind", "render");
                    let url = str_field(&task, "url");
                    let short: String = url.chars().take(72).collect();
                    if let Ok(mut g) = st.last_task.lock() {
                        *g = format!("[{kind}] {short}");
                    }
                    set_status(&format!("正在渲染：{short}"));
                    st.active.fetch_add(1, Ordering::SeqCst);
                    let mut result = process_task(&app, &task);
                    if let Some(obj) = result.as_object_mut() {
                        obj.insert("id".to_string(), json!(id));
                    }
                    if let Err(e) = post_result(&addr, &result) {
                        set_status(&e);
                    } else if url.starts_with("http") {
                        set_status(&format!("已回传：{short}"));
                    }
                    st.active.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(e) => set_status(&e),
        }
    }
}

const INTERACTIVE_HINT_JS: &str = r#"(function(){
  try {
    var add = function () {
      if (!document.body || document.getElementById('__yiyu_bridge_hint')) return;
      var d = document.createElement('div');
      d.id = '__yiyu_bridge_hint';
      d.style.cssText = 'position:fixed;left:50%;bottom:14px;transform:translateX(-50%);z-index:2147483647;background:rgba(23,22,20,.88);color:#fff;font:12px/1.5 "Microsoft YaHei",sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none;max-width:92vw;text-align:center;box-shadow:0 4px 14px rgba(0,0,0,.25);';
      d.textContent = '完成页面操作（验证/登录）后直接关闭本窗口';
      document.body.appendChild(d);
    };
    if (document.body) add(); else document.addEventListener('DOMContentLoaded', add);
  } catch (e) {}
})();"#;

fn write_html_page(id: &str, base_url: &str, html: &str) -> Result<std::path::PathBuf, String> {
    let dir = crate::paths::data_dir().join("webview-pages");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建页面目录失败：{e}"))?;
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let path = dir.join(format!("{safe}.html"));
    let mut out = String::new();
    if base_url.starts_with("http://") || base_url.starts_with("https://") {
        let base_tag = format!("<base href=\"{}\">", base_url.replace('"', "&quot;"));
        if let Some(pos) = html.to_ascii_lowercase().find("<head>") {
            let cut = pos + 6;
            out.push_str(&html[..cut]);
            out.push_str(&base_tag);
            out.push_str(&html[cut..]);
        } else {
            out.push_str(&base_tag);
            out.push_str(html);
        }
    } else {
        out.push_str(html);
    }
    std::fs::write(&path, out).map_err(|e| format!("写入临时页面失败：{e}"))?;
    Ok(path)
}

fn eval_js_sync(win: &tauri::WebviewWindow, js: String, timeout: Duration) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    win.eval_with_callback(js, move |raw| {
        let _ = tx.send(raw);
    })
    .map_err(|e| format!("执行页面脚本失败：{e}"))?;
    match rx.recv_timeout(timeout) {
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(Value::String(s)) => Ok(s),
            Ok(Value::Null) => Ok(String::new()),
            _ => Ok(raw),
        },
        Err(_) => Err("页面脚本执行超时".to_string()),
    }
}

fn page_html(win: &tauri::WebviewWindow) -> String {
    eval_js_sync(
        win,
        "document.documentElement ? document.documentElement.outerHTML : ''".to_string(),
        Duration::from_secs(6),
    )
    .unwrap_or_default()
}

fn process_task(app: &AppHandle, task: &Value) -> Value {
    let id = str_field(task, "id");
    let kind = str_field_or(task, "kind", "render");
    let url = str_field(task, "url");
    let method = str_field_or(task, "method", "GET");
    let html_in = str_field(task, "html");
    let web_js = str_field(task, "web_js");
    let preload_js = str_field(task, "preload_js");
    let delay_ms = task.get("delay_ms").and_then(|x| x.as_u64()).unwrap_or(0);
    let timeout_ms = task.get("timeout_ms").and_then(|x| x.as_u64()).unwrap_or(20_000);
    let title = str_field(task, "title");
    let ua = str_field(task, "user_agent");
    if !method.eq_ignore_ascii_case("GET") {
        return json!({"ok": false, "error": format!("WebView 渲染暂不支持 {method} 请求")});
    }
    let interactive = kind == "browser";
    let safe_id: String = if id.is_empty() {
        format!("t{}", std::process::id())
    } else {
        id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
    };
    let label = format!("wv-{safe_id}");
    let target_url = if !html_in.trim().is_empty() {
        match write_html_page(&safe_id, &url, &html_in) {
            Ok(p) => match tauri::Url::from_file_path(&p) {
                Ok(u) => u,
                Err(_) => return json!({"ok": false, "error": "无法生成页面地址"}),
            },
            Err(e) => return json!({"ok": false, "error": e}),
        }
    } else {
        match tauri::Url::parse(url.trim()) {
            Ok(u) if u.scheme() == "http" || u.scheme() == "https" => u,
            _ => return json!({"ok": false, "error": "渲染地址无效（仅支持 http/https）"}),
        }
    };

    let mut builder = WebviewWindowBuilder::new(app, label.clone(), WebviewUrl::External(target_url.clone()))
        .title(if title.trim().is_empty() { "一隅助手 · WebView" } else { title.trim() })
        .inner_size(if interactive { 980.0 } else { 920.0 }, if interactive { 780.0 } else { 640.0 })
        .center()
        .visible(interactive);
    if !ua.trim().is_empty() {
        builder = builder.user_agent(ua.trim());
    }
    let mut init = String::new();
    if !preload_js.trim().is_empty() {
        init.push_str(&preload_js);
        init.push_str(";\n");
    }
    if interactive && timeout_ms > 0 {
        init.push_str(INTERACTIVE_HINT_JS);
    }
    if !init.is_empty() {
        builder = builder.initialization_script(&init);
    }
    let loads = Arc::new(AtomicUsize::new(0));
    let loads_cb = loads.clone();
    builder = builder.on_page_load(move |_w: tauri::WebviewWindow, payload: PageLoadPayload<'_>| {
        if payload.event() == PageLoadEvent::Finished {
            loads_cb.fetch_add(1, Ordering::SeqCst);
        }
    });
    let win = match builder.build() {
        Ok(w) => w,
        Err(e) => return json!({"ok": false, "error": format!("打开 WebView 窗口失败：{e}")}),
    };

    // 注入书源会话里的 Cookie（并重载一次让首次请求带上）
    let mut injected = 0usize;
    if let Some(arr) = task.get("cookies").and_then(|x| x.as_array()) {
        for c in arr {
            let name = str_field(c, "name");
            let value = str_field(c, "value");
            if name.trim().is_empty() {
                continue;
            }
            let domain = str_field(c, "domain");
            let path = str_field_or(c, "path", "/");
            let secure = c.get("secure").and_then(|x| x.as_bool()).unwrap_or(false);
            let http_only = c.get("http_only").and_then(|x| x.as_bool()).unwrap_or(false);
            let mut b = tauri::webview::cookie::Cookie::build((name, value)).path(path);
            let d = domain.trim().trim_start_matches('.').to_string();
            if !d.is_empty() {
                b = b.domain(d);
            }
            if secure {
                b = b.secure(true);
            }
            if http_only {
                b = b.http_only(true);
            }
            if win.set_cookie(b.build()).is_ok() {
                injected += 1;
            }
        }
    }
    if injected > 0 && html_in.trim().is_empty() {
        let _ = win.navigate(target_url.clone());
    }

    // 仅打开窗口，不等待结果
    if interactive && timeout_ms == 0 {
        let cur = win.url().map(|u| u.to_string()).unwrap_or_else(|_| url.clone());
        return json!({"ok": true, "url": cur, "html": "", "title": "", "cookies": []});
    }

    // 等待加载完成（最多 12 秒）
    let load_start = Instant::now();
    while loads.load(Ordering::SeqCst) == 0 && load_start.elapsed() < Duration::from_millis(12_000) {
        std::thread::sleep(Duration::from_millis(120));
    }

    let close_flag = Arc::new(AtomicBool::new(false));
    let allow_close = Arc::new(AtomicBool::new(false));
    if interactive {
        let cf = close_flag.clone();
        let ac = allow_close.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if ac.load(Ordering::SeqCst) {
                    return;
                }
                api.prevent_close();
                cf.store(true, Ordering::SeqCst);
            }
        });
    }

    let mut timed_out = false;
    if interactive {
        let wait_start = Instant::now();
        while !close_flag.load(Ordering::SeqCst) && wait_start.elapsed() < Duration::from_millis(timeout_ms) {
            std::thread::sleep(Duration::from_millis(150));
        }
        timed_out = !close_flag.load(Ordering::SeqCst);
    } else {
        std::thread::sleep(Duration::from_millis(delay_ms.max(700)));
    }

    let final_url = win.url().ok();
    let final_url_str = final_url.as_ref().map(|u| u.to_string()).unwrap_or_else(|| url.clone());
    let mut body = if !interactive && !web_js.trim().is_empty() {
        let script_lit = serde_json::to_string(&web_js).unwrap_or_else(|_| "\"\"".to_string());
        let wrapped = format!(
            "(function(){{ try {{ var __r = eval({script_lit}); if (__r === undefined || __r === null) return ''; return String(__r); }} catch (e) {{ return ''; }} }})()"
        );
        match eval_js_sync(&win, wrapped, Duration::from_secs(8)) {
            Ok(s) if !s.trim().is_empty() => s,
            _ => page_html(&win),
        }
    } else {
        page_html(&win)
    };
    if body.len() > 8 * 1024 * 1024 {
        body.truncate(8 * 1024 * 1024);
    }
    let cookies: Vec<Value> = final_url
        .as_ref()
        .and_then(|u| win.cookies_for_url(u.clone()).ok())
        .map(|list| {
            list.iter()
                .map(|c| {
                    json!({
                        "name": c.name(),
                        "value": c.value(),
                        "domain": c.domain().unwrap_or(""),
                        "path": c.path().unwrap_or("/"),
                        "secure": c.secure().unwrap_or(false),
                        "http_only": c.http_only().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let page_title = eval_js_sync(&win, "document.title || ''".to_string(), Duration::from_secs(2))
        .unwrap_or_else(|_| title.clone());
    allow_close.store(true, Ordering::SeqCst);
    let _ = win.destroy();

    let mut out = json!({
        "ok": !timed_out,
        "url": final_url_str,
        "html": body,
        "title": page_title,
        "cookies": cookies,
    });
    if timed_out {
        out["error"] = json!("等待操作超时");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_and_envelope() {
        let v = json!({"id": "a-1", "kind": "render", "url": "https://x/", "timeout_ms": 1000});
        assert_eq!(str_field(&v, "id"), "a-1");
        assert_eq!(str_field_or(&v, "method", "GET"), "GET");
        assert_eq!(str_field_or(&v, "title", "默认"), "默认");
        assert_eq!(envelope_data(json!({"isSuccess": true, "data": [1]}), "x").unwrap(), json!([1]));
        assert_eq!(envelope_data(json!({"isSuccess": false, "errorMsg": "未找到"}), "读取").unwrap_err(), "读取失败：未找到");
    }

    #[test]
    fn html_page_writes_base_href() {
        let dir = std::env::temp_dir().join(format!("yiyu-wv-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let html = "<html><head><title>t</title></head><body>hi</body></html>";
        let path = write_html_page("x1", "https://a.test/page", html).unwrap();
        // write_html_page 写到 exe 同级 data/webview-pages，这里直接核对内容
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("<base href=\"https://a.test/page\">"), "text={text}");
        assert!(text.contains("<title>t</title>"));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
