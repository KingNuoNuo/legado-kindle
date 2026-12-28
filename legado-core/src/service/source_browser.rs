use serde::Serialize;
use super::book_service::ShowBrowserRequest;

#[derive(Debug, Clone, Serialize)]
pub struct BrowserPage {
    pub url: String,
    pub html: String,
}

fn open(request: &ShowBrowserRequest, timeout_ms: u64, wait_on_close: bool) -> Result<BrowserPage, String> {
    let cookies = crate::parser::js::webview_cookie_context(&request.url);
    let outcome = crate::crawler::webview_bridge::run_browser(request, &cookies, timeout_ms, wait_on_close)
        .map_err(|e| format!("{:#}", e))?;
    if wait_on_close && !outcome.cookies.is_empty() {
        crate::parser::js::webview_store_cookies(&outcome.url, &outcome.cookies);
    }
    Ok(BrowserPage { url: outcome.url, html: outcome.html })
}

/// 打开交互式窗口并等待用户关闭（showBrowser / 内联 HTML 的 startBrowserAwait）。
pub fn await_browser(request: ShowBrowserRequest) -> Result<BrowserPage, String> {
    open(&request, 180_000, true)
}

/// 打开独立窗口并阻塞等待用户关窗（startBrowserAwait(http://...)）。
pub fn await_external_window(request: ShowBrowserRequest) -> Result<BrowserPage, String> {
    open(&request, 180_000, true)
}

/// 只打开独立窗口，不等待结果（startBrowser / showBrowser 纯网址分支）。
pub fn request_external_window(request: ShowBrowserRequest) -> Result<(), String> {
    open(&request, 0, false).map(|_| ())
}
