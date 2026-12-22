use std::sync::Mutex;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ShowBrowserRequest {
    pub url: String,
    pub html: Option<String>,
    pub preload_js: Option<String>,
    pub options: Option<Value>,
    pub title: Option<String>,
    pub await_result: bool,
    pub panel_id: Option<String>,
    pub external_window: bool,
    pub book_source_url: Option<String>,
    pub await_panel_id: Option<String>,
}

static BROWSER_REQUEST: Mutex<Option<ShowBrowserRequest>> = Mutex::new(None);

pub fn set_show_browser_request(req: ShowBrowserRequest) {
    if let Ok(mut slot) = BROWSER_REQUEST.lock() { *slot = Some(req); }
}

pub fn take_show_browser_request() -> Option<ShowBrowserRequest> {
    BROWSER_REQUEST.lock().ok().and_then(|mut slot| slot.take())
}

pub fn cookie_site_root(host: &str) -> String {
    let parts: Vec<&str> = host.split('.').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 { format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]) } else { host.to_string() }
}
