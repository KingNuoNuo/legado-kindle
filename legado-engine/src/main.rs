//! legado-engine（原 legado-titan）：独立后台进程，承载 legado-core 的网络抓取、书源规则与 QuickJS 沙盒。
//! 协议：stdin 每行一个 JSON 请求 {"id":n,"op":"...",...}；
//!       stdout 每行一个 JSON 响应 {"id":n,"ok":true,"result":...} 或 {"id":n,"ok":false,"error":"..."}。
//! stderr 直接透传日志。
//!
//! 本文件只负责进程入口、stdin/stdout 协议循环与上下文组装；
//! 各领域 op 的实现在 `ops/`，后台任务在 `workers.rs`。
mod ops;
mod util;
mod workers;

use legado_core::client::LegadoClient;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut root_dir = PathBuf::from("/mnt/us/legado-kindle");
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data" if i + 1 < args.len() => { root_dir = PathBuf::from(&args[i + 1]); i += 2; }
            _ => { i += 1; }
        }
    }
    let client = match LegadoClient::new(&root_dir) {
        Ok(c) => c,
        Err(e) => { eprintln!("legado-engine init failed: {}", e); std::process::exit(1); }
    };
    let prefetch_tx = workers::spawn_prefetch_worker();
    #[cfg(feature = "local-import")]
    let cover_tx = Some(workers::spawn_cover_worker());
    #[cfg(not(feature = "local-import"))]
    let cover_tx: Option<std::sync::mpsc::Sender<workers::CoverJob>> = None;
    eprintln!("legado-engine ready pid={} root={}", std::process::id(), root_dir.display());

    let ctx = ops::Ctx {
        client: &client,
        root_dir: &root_dir,
        prefetch_tx: &prefetch_tx,
        cover_tx: cover_tx.as_ref(),
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line { Ok(l) => l, Err(_) => break };
        if line.trim().is_empty() { continue; }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({"id": Value::Null, "ok": false, "error": format!("bad request json: {}", e)});
                let _ = writeln!(out, "{}", resp);
                let _ = out.flush();
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let resp = match ops::handle(&ctx, &req) {
            Ok(result) => json!({"id": id, "ok": true, "result": result}),
            Err(e) => json!({"id": id, "ok": false, "error": format!("{:#}", e)}),
        };
        if writeln!(out, "{}", resp).is_err() { break; }
        if out.flush().is_err() { break; }
    }
}
