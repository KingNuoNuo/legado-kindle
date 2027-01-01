mod content;
#[cfg(feature = "local-import")]
mod local;
#[cfg(feature = "services")]
mod services;

use crate::util::need_str;
use crate::workers::{CoverJob, PrefetchJob};
use legado_core::client::LegadoClient;
use serde_json::{json, Value};
use std::path::Path;
#[cfg(feature = "local-import")]
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// 请求处理期间共享的只读依赖（client + 数据根目录 + 后台任务队列）。
pub(crate) struct Ctx<'a> {
    pub(crate) client: &'a LegadoClient,
    pub(crate) root_dir: &'a Path,
    pub(crate) prefetch_tx: &'a Sender<PrefetchJob>,
    pub(crate) cover_tx: Option<&'a Sender<CoverJob>>,
}

#[cfg(feature = "local-import")]
impl Ctx<'_> {
    pub(crate) fn data_dir(&self) -> PathBuf { self.root_dir.join("data") }
    pub(crate) fn cache_dir(&self) -> PathBuf { self.root_dir.join("cache") }
}

/// 未编入当前构建的已知操作（feature 关闭时给明确错误，而不是 unknown op）。
fn disabled_in_build(op: &str) -> bool {
    let no_local = !cfg!(feature = "local-import");
    let no_services = !cfg!(feature = "services");
    (no_local && matches!(op,
        "import_book" | "upgrade_local_book" | "reflow_chapter_pages" | "extract_epub_cover" | "extract_book_images"
        | "pdf_set_reflow" | "render_pdf_page" | "extract_pdf_outline" | "pdf_open" | "pdf_render"
        | "cover_from_file" | "cover_from_url" | "image_png"
        | "backup_create" | "backup_restore" | "fetch_image_cache"))
        || (no_services && matches!(op,
            "update_check" | "update_install" | "fnreader" | "opds" | "bookorbit"
            | "feedback_submit" | "feedback_query" | "feedback_delete" | "webdav"
            | "cover_online" | "cover_candidates"))
}

pub(crate) fn handle(ctx: &Ctx, req: &Value) -> anyhow::Result<Value> {
    let op = need_str(req, "op")?;
    match op.as_str() {
        "ping" => Ok(json!({ "pong": true, "pid": std::process::id() })),
        "search" | "explore" | "explore_kinds" | "book_info" | "chapter_list" | "content"
        | "book_bundle" | "search_all" | "http_get" | "prefetch_content" | "configure"
        | "apply_replace_js" | "dict_lookup" | "dict_local" | "fetch_image" | "fetch_image_cache" => {
            content::handle(&op, ctx, req)
        }
        #[cfg(feature = "local-import")]
        "import_book" | "upgrade_local_book" | "reflow_chapter_pages" | "extract_epub_cover" | "extract_book_images"
        | "pdf_set_reflow" | "render_pdf_page" | "extract_pdf_outline" | "pdf_open" | "pdf_render"
        | "cover_from_file" | "cover_from_url" | "image_png"
        | "backup_create" | "backup_restore" => local::handle(&op, ctx, req),
        #[cfg(feature = "services")]
        "update_check" | "update_install" | "fnreader" | "opds" | "bookorbit"
        | "feedback_submit" | "feedback_query" | "feedback_delete" | "webdav"
        | "cover_online" | "cover_candidates" => services::handle(&op, ctx, req),
        other => {
            if disabled_in_build(other) {
                Err(anyhow::anyhow!("operation unavailable in this build: {}", other))
            } else {
                Err(anyhow::anyhow!("unknown op: {}", other))
            }
        }
    }
}
