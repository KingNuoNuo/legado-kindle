import os, shutil, pathlib
SRC = pathlib.Path("/home/jinyu/reader-ref/src")
DST = pathlib.Path("/home/jinyu/legado-core")
if DST.exists(): shutil.rmtree(DST)
(DST / "src").mkdir(parents=True)
for d in ["model", "parser", "crawler", "util"]:
    (DST / "src" / d).mkdir()
# copy selected modules
model_files = ["book.rs", "book_chapter.rs", "book_source.rs", "rule.rs", "search.rs"]
for f in model_files:
    shutil.copy2(SRC / "model" / f, DST / "src/model" / f)
parser_files = ["html.rs", "js.rs", "js_binary.rs", "jsonpath.rs", "replace_rule_js.rs", "rule_analyzer.rs", "rule_engine.rs", "special_content_protector.rs"]
for f in parser_files:
    shutil.copy2(SRC / "parser" / f, DST / "src/parser" / f)
for f in ["fetcher.rs", "http_client.rs", "source_session.rs", "url_analyzer.rs", "mod.rs"]:
    shutil.copy2(SRC / "crawler" / f, DST / "src/crawler" / f)
for f in ["crypto.rs", "hash.rs", "text.rs", "time.rs", "path_safe.rs", "mod.rs"]:
    shutil.copy2(SRC / "util" / f, DST / "src/util" / f)

(DST / "src/model/mod.rs").write_text("pub mod book;\npub mod book_chapter;\npub mod book_source;\npub mod rule;\npub mod search;\n", encoding="utf-8")
(DST / "src/parser/mod.rs").write_text("""pub mod html;
pub mod js;
mod js_binary;
pub mod jsonpath;
pub mod replace_rule_js;
pub mod rule_analyzer;
pub mod rule_engine;
pub mod special_content_protector;
""", encoding="utf-8")
(DST / "src/service").mkdir()
(DST / "src/service/mod.rs").write_text("pub mod book_service;\npub mod source_browser;\npub mod webview_cookies;\n", encoding="utf-8")
(DST / "src/service/book_service.rs").write_text("""use std::sync::Mutex;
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
""", encoding="utf-8")
(DST / "src/service/source_browser.rs").write_text("""use serde::Serialize;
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
""", encoding="utf-8")
(DST / "src/service/webview_cookies.rs").write_text("""use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CookieRecord {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
}
""", encoding="utf-8")
(DST / "src/error.rs").write_text("""use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("internal error: {0:#}")]
    Internal(#[from] anyhow::Error),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
}
""", encoding="utf-8")
(DST / "src/lib.rs").write_text("""pub mod crawler;
pub mod error;
pub mod model;
pub mod parser;
pub mod service;
pub mod util;
""", encoding="utf-8")
(DST / "Cargo.toml").write_text("""[package]
name = "legado-core"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
anyhow = "1"
thiserror = "1"
regex = "1"
fancy-regex = "0.20.2"
scraper = "0.20"
jsonpath_lib = "0.3"
sxd-xpath = "0.4"
sxd-document = "0.3"
encoding_rs = "0.8"
url = "2"
urlencoding = "2"
base64 = "0.22"
aes = "0.8"
cbc = "0.1"
des = "0.8"
ecb = "0.1"
hex = "0.4"
md-5 = "0.10"
sha1 = "0.10"
sha2 = "0.10"
hmac = "0.12"
chrono = { version = "0.4", features = ["serde"] }
cookie = "0.18"
cookie_store = "0.22"
once_cell = "1"
rand = "0.8"
uuid = { version = "1", features = ["v4"] }
reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json", "gzip", "brotli", "deflate", "stream", "blocking", "cookies"] }
tokio = { version = "1", features = ["time"] }
rquickjs = { version = "0.7", features = ["futures", "bindgen"] }
""", encoding="utf-8")
print("created", DST)
