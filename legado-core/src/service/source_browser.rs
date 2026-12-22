use serde::Serialize;
use super::book_service::ShowBrowserRequest;

#[derive(Debug, Clone, Serialize)]
pub struct BrowserPage {
    pub url: String,
    pub html: String,
}

pub fn await_browser(_request: ShowBrowserRequest) -> Result<BrowserPage, String> {
    Err("browser not available".to_string())
}

pub fn await_external_window(_request: ShowBrowserRequest) -> Result<BrowserPage, String> {
    Err("browser not available".to_string())
}

pub fn request_external_window(_request: ShowBrowserRequest) -> Result<(), String> {
    Err("browser not available".to_string())
}
