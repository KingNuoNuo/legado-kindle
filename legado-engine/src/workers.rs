use legado_core::client::LegadoClient;
use legado_core::model::book_source::BookSource;
use serde_json::json;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

/// 后台预取任务：由独立线程使用自己的 LegadoClient 抓下一章并写入
/// books/<book_id>/prefetch/<chapter>.json，不阻塞主请求循环。
pub(crate) struct PrefetchJob {
    pub(crate) source: BookSource,
    pub(crate) chapter_url: String,
    pub(crate) book_url: String,
    pub(crate) book_name: String,
    pub(crate) chapter_title: String,
    pub(crate) chapter_index: i32,
    pub(crate) book_id: String,
    pub(crate) root_dir: PathBuf,
}

/// 发现页封面后台抓取任务：由独立线程下载图片、解码缩放后直接落盘
/// explore-covers/<hash>.bin（失败写 .bad），主程序只读 raw 缓存。
#[cfg_attr(not(feature = "local-import"), allow(dead_code))]
pub(crate) struct CoverJob {
    pub(crate) url: String,
    pub(crate) referer: Option<String>,
    pub(crate) timeout: u64,
    pub(crate) reverse_proxy: bool,
    pub(crate) root_dir: PathBuf,
    pub(crate) hash: String,
}

#[cfg(feature = "local-import")]
pub(crate) fn spawn_cover_worker() -> Sender<CoverJob> {
    let (tx, rx) = mpsc::channel::<CoverJob>();
    let _ = std::thread::Builder::new().name("engine-cover".to_string()).spawn(move || {
        let mut client: Option<LegadoClient> = None;
        for job in rx {
            if client.is_none() {
                match LegadoClient::new(&job.root_dir) {
                    Ok(c) => client = Some(c),
                    Err(e) => { eprintln!("cover init failed: {}", e); continue; }
                }
            }
            let c = client.as_ref().unwrap();
            let t0 = Instant::now();
            match c.fetch_bytes_ex(&job.url, job.referer.as_deref(), job.timeout, job.reverse_proxy) {
                Ok(bytes) if !bytes.is_empty() => {
                    let ok = legado_core::local_book::ingest_explore_cover(&job.root_dir.join("cache"), &job.hash, &bytes);
                    if !ok { eprintln!("cover decode {} failed", job.hash); }
                    eprintln!("cover fetch {} bytes={} ok={} ms={}", job.hash, bytes.len(), ok, t0.elapsed().as_millis());
                }
                Ok(_) => {
                    legado_core::local_book::mark_explore_cover_failed(&job.root_dir.join("cache"), &job.hash);
                    eprintln!("cover fetch {} empty ms={}", job.hash, t0.elapsed().as_millis());
                }
                Err(e) => {
                    legado_core::local_book::mark_explore_cover_failed(&job.root_dir.join("cache"), &job.hash);
                    eprintln!("cover fetch {} failed: {:#} ms={}", job.hash, e, t0.elapsed().as_millis());
                }
            }
        }
    });
    tx
}

pub(crate) fn spawn_prefetch_worker() -> Sender<PrefetchJob> {
    let (tx, rx) = mpsc::channel::<PrefetchJob>();
    let _ = std::thread::Builder::new().name("engine-prefetch".to_string()).spawn(move || {
        let mut client: Option<LegadoClient> = None;
        for job in rx {
            if client.is_none() {
                match LegadoClient::new(&job.root_dir) {
                    Ok(c) => client = Some(c),
                    Err(e) => { eprintln!("prefetch init failed: {}", e); continue; }
                }
            }
            let c = client.as_ref().unwrap();
            let t0 = Instant::now();
            match c.content(&job.source, &job.chapter_url, &job.book_url, &job.book_name, &job.chapter_title, job.chapter_index) {
                Ok(text) if !text.trim().is_empty() => {
                    let dir = job.root_dir.join("cache").join("books").join(&job.book_id).join("prefetch");
                    let path = dir.join(format!("{}.json", job.chapter_index));
                    let tmp = dir.join(format!("{}.json.tmp", job.chapter_index));
                    let payload = json!({
                        "url": job.chapter_url,
                        "title": job.chapter_title,
                        "text": text,
                    });
                    let mut ok = false;
                    if std::fs::create_dir_all(&dir).is_ok() {
                        if let Ok(s) = serde_json::to_string(&payload) {
                            if std::fs::write(&tmp, s.as_bytes()).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                                ok = true;
                            } else {
                                let _ = std::fs::remove_file(&tmp);
                            }
                        }
                    }
                    if ok {
                        eprintln!("prefetch ok book={} chapter={} ms={}", job.book_id, job.chapter_index, t0.elapsed().as_millis());
                    } else {
                        eprintln!("prefetch write failed book={} chapter={}", job.book_id, job.chapter_index);
                    }
                }
                Ok(_) => eprintln!("prefetch empty book={} chapter={}", job.book_id, job.chapter_index),
                Err(e) => eprintln!("prefetch failed book={} chapter={}: {:#}", job.book_id, job.chapter_index, e),
            }
        }
    });
    tx
}
