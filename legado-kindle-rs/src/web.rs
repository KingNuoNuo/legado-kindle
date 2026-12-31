//! 内置 Web 传书/管理服务：移植 legado-eink 的静态页面与 HTTP 接口（不包含 MCP）。
//! 运行在独立线程，通过自管道通知主循环刷新书架/书源变化。
use crate::model::{Book, Chapter, HighlightRule, ReadConfig, ReadingProgress, ReplaceRule};
use crate::storage::{now_ts, Store};
use legado_ipc::WorkerRequest;
use base64::Engine as _;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::io::RawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_BODY: usize = 96 * 1024 * 1024;
const PLACEHOLDER_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAHgAAACgCAAAAADiYvdMAAAAyklEQVR4nO3NMQGAMADEwBL/WtHA/AbSgZyBe95zB5feU6zBq1axBq9axRq8ahVr8KpVrMGrVrEGr1rFGrxqFWvwqlWswatWsQavWsUavGoVa/CqVazBq1axBq9axRq8ahVr8KpVrMGrVrEGr1rFGrxqFWvwqlWswatWsQavWsUavGoVa/CqVazBq1axBq9axRq8ahVr8KpVrMGrVrEGr1rFGrxqFWvwqlWswatWsQavWsUavGoVa/CqVazBq1axBq9axRq86vw8/gDkTQIuMx6ApwAAAABJRU5ErkJggg==";

struct Asset {
    path: &'static str,
    bytes: &'static [u8],
    mime: &'static str,
}

const ASSETS: &[Asset] = &[
    Asset { path: "/", bytes: include_bytes!("../assets/web/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/index.html", bytes: include_bytes!("../assets/web/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/eink.css", bytes: include_bytes!("../assets/web/eink.css"), mime: "text/css; charset=utf-8" },
    Asset { path: "/eink.js", bytes: include_bytes!("../assets/web/eink.js"), mime: "application/javascript; charset=utf-8" },
    Asset { path: "/shared.css", bytes: include_bytes!("../assets/web/shared.css"), mime: "text/css; charset=utf-8" },
    Asset { path: "/bookshelf", bytes: include_bytes!("../assets/web/bookshelf/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/bookshelf/index.html", bytes: include_bytes!("../assets/web/bookshelf/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/booksource", bytes: include_bytes!("../assets/web/booksource/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/booksource/index.html", bytes: include_bytes!("../assets/web/booksource/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/explore", bytes: include_bytes!("../assets/web/explore/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/explore/index.html", bytes: include_bytes!("../assets/web/explore/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/fileManage", bytes: include_bytes!("../assets/web/fileManage/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/fileManage/index.html", bytes: include_bytes!("../assets/web/fileManage/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/resources", bytes: include_bytes!("../assets/web/resources/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/resources/index.html", bytes: include_bytes!("../assets/web/resources/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/reader", bytes: include_bytes!("../assets/web/reader/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/reader/index.html", bytes: include_bytes!("../assets/web/reader/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/rules", bytes: include_bytes!("../assets/web/rules/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/rules/index.html", bytes: include_bytes!("../assets/web/rules/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/bug", bytes: include_bytes!("../assets/web/bug/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/bug/", bytes: include_bytes!("../assets/web/bug/index.html"), mime: "text/html; charset=utf-8" },
    Asset { path: "/bug/index.html", bytes: include_bytes!("../assets/web/bug/index.html"), mime: "text/html; charset=utf-8" },
];

/// 空闲自动关闭阈值：10 分钟无请求且未充电时停止 Web 服务（释放端口、省掉常连 Wi-Fi 的开销）。
pub const WEB_IDLE_CLOSE_MS: u64 = 10 * 60 * 1000;
/// 并发请求上限：避免每个连接无限开线程拖慢主线程和耗电。
const MAX_CONCURRENT_REQUESTS: usize = 8;

fn now_ms_u64() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub struct WebHandle {
    pub read_fd: RawFd,
    pub write_fd: RawFd,
    pub dirty: Arc<AtomicBool>,
    pub port: u16,
    /// 本次启动是否临时插入了 wlan0 防火墙放行规则（停止时撤销）
    firewall_inserted: bool,
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
    /// 最近一次请求/连接活动时间（Unix 毫秒），用于空闲自动关闭
    last_req_ms: Arc<AtomicU64>,
    /// 当前进行中的请求数
    active: Arc<AtomicUsize>,
    /// 在线资源配置被 Web 端修改（主循环据此重载对应配置）
    resource_dirty: Arc<AtomicBool>,
    /// 网络设置（代理 / 反代 / User-Agent）被 Web 端修改（主循环据此下发后台引擎）
    network_dirty: Arc<AtomicBool>,
}

impl WebHandle {
    pub fn fd(&self) -> RawFd { self.read_fd }

    /// 距离最近一次请求活动的毫秒数。
    pub fn idle_ms(&self) -> u64 {
        now_ms_u64().saturating_sub(self.last_req_ms.load(Ordering::Relaxed))
    }

    /// 当前进行中的请求数（大于 0 时不做空闲关闭）。
    pub fn active_requests(&self) -> usize { self.active.load(Ordering::Relaxed) }

    /// 在线资源配置是否被 Web 端修改过（读取并清零）。
    pub fn take_resources_dirty(&self) -> bool { self.resource_dirty.swap(false, Ordering::SeqCst) }

    /// 网络设置是否被 Web 端修改过（读取并清零）。
    pub fn take_network_dirty(&self) -> bool { self.network_dirty.swap(false, Ordering::SeqCst) }

    /// 停止 Web 服务：唤醒阻塞的 accept 并等待监听线程退出，释放端口后可再次开启。
    pub fn stop(&mut self) {
        if self.join.is_none() { return; }
        self.stop.store(true, Ordering::SeqCst);
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(250));
        if let Some(j) = self.join.take() { let _ = j.join(); }
        if self.firewall_inserted { firewall_close(self.port); self.firewall_inserted = false; }
    }
    /// 主循环收到管道可读后调用：排空通知字节并返回是否需要刷新界面。
    pub fn take_dirty(&self) -> bool {
        // 只读一次排空当前通知字节；循环 read 会在阻塞管道上卡死主线程
        let mut buf = [0u8; 64];
        let _ = unsafe { libc::read(self.read_fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        self.dirty.swap(false, Ordering::SeqCst)
    }
}

impl Drop for WebHandle {
    fn drop(&mut self) {
        self.stop();
        if self.read_fd >= 0 { unsafe { libc::close(self.read_fd); } }
        if self.write_fd >= 0 { unsafe { libc::close(self.write_fd); } }
    }
}

/// Kindle 固件 iptables INPUT 默认策略为 DROP，wlan0 只放行 22 端口；Web 服务启动时临时放行监听端口，停止时撤销。
/// 只改内存中的运行时规则，不改 /etc/sysconfig/iptables 等系统分区文件；无 iptables 或非 Linux 环境静默跳过。
#[cfg(target_os = "linux")]
fn iptables_bin() -> &'static str {
    for p in ["/usr/sbin/iptables", "/sbin/iptables", "/usr/bin/iptables", "/bin/iptables"] {
        if std::path::Path::new(p).exists() { return p; }
    }
    "iptables"
}

#[cfg(target_os = "linux")]
fn iptables_run(args: &[&str]) -> bool {
    std::process::Command::new(iptables_bin())
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn firewall_open(port: u16) -> bool {
    let port_s = port.to_string();
    let rule = ["-i", "wlan0", "-p", "tcp", "--dport", port_s.as_str(), "-j", "ACCEPT"];
    let mut check = vec!["-C", "INPUT"];
    check.extend_from_slice(&rule);
    if iptables_run(&check) { return false; }
    let mut add = vec!["-I", "INPUT", "1"];
    add.extend_from_slice(&rule);
    if iptables_run(&add) {
        eprintln!("web: firewall allowed tcp {} on wlan0", port);
        true
    } else {
        false
    }
}

#[cfg(target_os = "linux")]
fn firewall_close(port: u16) {
    let port_s = port.to_string();
    for _ in 0..4 {
        let args = ["-D", "INPUT", "-i", "wlan0", "-p", "tcp", "--dport", port_s.as_str(), "-j", "ACCEPT"];
        if !iptables_run(&args) { break; }
    }
}

#[cfg(not(target_os = "linux"))]
fn firewall_open(_port: u16) -> bool { false }

#[cfg(not(target_os = "linux"))]
fn firewall_close(_port: u16) {}

pub fn start(store: &Store, port: u16) -> Option<WebHandle> {
    let mut fds = [0 as libc::c_int; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        eprintln!("web: pipe failed: {}", std::io::Error::last_os_error());
        return None;
    }
    let addr = format!("0.0.0.0:{}", port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("web: bind {} failed: {}", addr, e);
            unsafe { libc::close(fds[0]); libc::close(fds[1]); }
            return None;
        }
    };
    let firewall_inserted = firewall_open(port);
    let dirty = Arc::new(AtomicBool::new(false));
    let resource_dirty = Arc::new(AtomicBool::new(false));
    let resource_dirty_clone = resource_dirty.clone();
    let network_dirty = Arc::new(AtomicBool::new(false));
    let network_dirty_clone = network_dirty.clone();
    let data_dir = store.root.clone();
    let write_fd = fds[1];
    let dirty_clone = dirty.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();
    let last_req_ms = Arc::new(AtomicU64::new(now_ms_u64()));
    let last_clone = last_req_ms.clone();
    let active = Arc::new(AtomicUsize::new(0));
    let active_clone = active.clone();
    let join = match thread::Builder::new().name("legado-web".to_string()).spawn(move || {
        for conn in listener.incoming() {
            if stop_clone.load(Ordering::SeqCst) { break; }
            match conn {
                Ok(mut stream) => {
                    if stop_clone.load(Ordering::SeqCst) { break; }
                    last_clone.store(now_ms_u64(), Ordering::Relaxed);
                    if active_clone.load(Ordering::Relaxed) >= MAX_CONCURRENT_REQUESTS {
                        let resp = "HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 24\r\nConnection: close\r\n\r\n服务繁忙，请稍后再试";
                        let _ = stream.write_all(resp.as_bytes());
                        continue;
                    }
                    active_clone.fetch_add(1, Ordering::Relaxed);
                    let dir = data_dir.clone();
                    let d = dirty_clone.clone();
                    let rd = resource_dirty_clone.clone();
                    let nd = network_dirty_clone.clone();
                    let act = active_clone.clone();
                    let last = last_clone.clone();
                    let spawned = thread::Builder::new().name("legado-web-req".to_string()).spawn(move || {
                        struct ReqGuard { active: Arc<AtomicUsize>, last: Arc<AtomicU64> }
                        impl Drop for ReqGuard {
                            fn drop(&mut self) {
                                self.active.fetch_sub(1, Ordering::Relaxed);
                                self.last.store(now_ms_u64(), Ordering::Relaxed);
                            }
                        }
                        let _guard = ReqGuard { active: act, last };
                        let st = Store::new(dir);
                        handle_connection(stream, &st, write_fd, &d, &rd, &nd);
                    });
                    if spawned.is_err() { active_clone.fetch_sub(1, Ordering::Relaxed); }
                }
                Err(e) => {
                    if stop_clone.load(Ordering::SeqCst) { break; }
                    if e.kind() != std::io::ErrorKind::Interrupted {
                        eprintln!("web accept failed: {}", e);
                    }
                }
            }
        }
    }) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("web: spawn thread failed: {}", e);
            if firewall_inserted { firewall_close(port); }
            unsafe { libc::close(fds[0]); libc::close(fds[1]); }
            return None;
        }
    };
    eprintln!("web: listening on http://0.0.0.0:{}", port);
    Some(WebHandle { read_fd: fds[0], write_fd: fds[1], dirty, port, firewall_inserted, stop, join: Some(join), last_req_ms, active, resource_dirty, network_dirty })
}

fn notify(write_fd: RawFd, dirty: &Arc<AtomicBool>) {
    dirty.store(true, Ordering::SeqCst);
    let byte = [1u8; 1];
    let _ = unsafe { libc::write(write_fd, byte.as_ptr() as *const libc::c_void, 1) };
}

fn notify_wake(write_fd: RawFd) {
    let byte = [1u8; 1];
    let _ = unsafe { libc::write(write_fd, byte.as_ptr() as *const libc::c_void, 1) };
}

/// 设备当前输入框快照：Web 端「在线输入」轮询读取
#[derive(Clone, Default, PartialEq)]
pub struct RemoteInputSnapshot {
    pub active: bool,
    pub target: String,
    pub title: String,
    pub hint: String,
    pub text: String,
    pub multiline: bool,
    pub digits_only: bool,
}

#[derive(Clone)]
struct RemoteInputPending {
    id: u64,
    target: String,
    text: String,
}

/// 主循环取走的待写入请求
pub struct RemoteInputRequest {
    pub id: u64,
    pub target: String,
    pub text: String,
}

struct RemoteInputBridge {
    snapshot: RemoteInputSnapshot,
    seq: u64,
    next_id: u64,
    pending: Option<RemoteInputPending>,
    ack: Option<(u64, bool, String)>,
}

fn remote_input_bridge() -> &'static Mutex<RemoteInputBridge> {
    static BRIDGE: OnceLock<Mutex<RemoteInputBridge>> = OnceLock::new();
    BRIDGE.get_or_init(|| Mutex::new(RemoteInputBridge {
        snapshot: RemoteInputSnapshot::default(),
        seq: 0,
        next_id: 0,
        pending: None,
        ack: None,
    }))
}

/// 主循环发布设备输入框快照；内容或目标变化时序号自增，供 Web 端增量跟随。
pub fn publish_remote_input(snap: RemoteInputSnapshot) {
    let mut b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
    if b.snapshot != snap {
        b.snapshot = snap;
        b.seq = b.seq.wrapping_add(1);
    }
}

/// 主循环读取待写入设备输入框的请求（不消费，处理完由 finish_remote_input 确认）。
pub fn take_pending_remote_input() -> Option<RemoteInputRequest> {
    let b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
    b.pending.as_ref().map(|p| RemoteInputRequest {
        id: p.id,
        target: p.target.clone(),
        text: p.text.clone(),
    })
}

/// 主循环处理完写入请求后回执并清理 pending。
pub fn finish_remote_input(id: u64, ok: bool, msg: &str) {
    let mut b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
    if b.pending.as_ref().map(|p| p.id) == Some(id) {
        b.pending = None;
    }
    b.ack = Some((id, ok, msg.to_string()));
}

fn remote_input_json(s: &RemoteInputSnapshot, seq: u64) -> Value {
    json!({
        "seq": seq,
        "active": s.active,
        "target": s.target,
        "title": s.title,
        "hint": s.hint,
        "text": s.text,
        "multiline": s.multiline,
        "digitsOnly": s.digits_only,
    })
}

const MAX_REMOTE_INPUT: usize = 2 * 1024 * 1024;

fn handle_remote_input_get(query: &HashMap<String, String>) -> (u16, &'static str, Vec<u8>, bool) {
    let since = query.get("since").and_then(|v| v.trim().parse::<u64>().ok());
    let b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(since) = since {
        if since == b.seq {
            return api_ok(json!({ "unchanged": true, "seq": b.seq }));
        }
    }
    api_ok(remote_input_json(&b.snapshot, b.seq))
}

fn handle_remote_input_apply(body: &[u8], write_fd: RawFd) -> (u16, &'static str, Vec<u8>, bool) {
    if body.len() > MAX_REMOTE_INPUT { return api_err("输入内容过大"); }
    let Some(v) = json_body(body) else { return api_err("数据格式错误"); };
    let target = v.get("target").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if target.is_empty() { return api_err("缺少输入框标识，请先刷新"); }
    let Some(text) = v.get("text").and_then(Value::as_str).map(|s| s.to_string()) else {
        return api_err("缺少输入框内容");
    };
    if text.len() > MAX_REMOTE_INPUT { return api_err("输入内容过长（上限 2MB）"); }
    let id = {
        let mut b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
        if b.pending.is_some() { return api_err("上一次修改仍在处理中，请稍后再试"); }
        b.next_id = b.next_id.wrapping_add(1).max(1);
        let id = b.next_id;
        b.pending = Some(RemoteInputPending { id, target, text });
        b.ack = None;
        id
    };
    notify_wake(write_fd);
    let deadline = Instant::now() + Duration::from_millis(1800);
    loop {
        {
            let b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
            if let Some((aid, ok, msg)) = b.ack.clone() {
                if aid == id {
                    if ok {
                        let seq = b.seq;
                        let input = remote_input_json(&b.snapshot, seq);
                        return api_ok(json!({ "message": msg, "input": input }));
                    }
                    return api_err(&msg);
                }
            }
        }
        if Instant::now() >= deadline {
            let mut b = remote_input_bridge().lock().unwrap_or_else(|e| e.into_inner());
            if b.pending.as_ref().map(|p| p.id) == Some(id) { b.pending = None; }
            return api_err("设备未响应，可能正在休眠；请点亮设备后重试");
        }
        thread::sleep(Duration::from_millis(20));
    }
}


fn handle_connection(mut stream: TcpStream, store: &Store, write_fd: RawFd, dirty: &Arc<AtomicBool>, res_dirty: &Arc<AtomicBool>, net_dirty: &Arc<AtomicBool>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let req = match read_request(&mut stream) {
        Some(r) => r,
        None => return,
    };
    let (method, target, headers, body) = req;
    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target.as_str(), ""),
    };
    let path = percent_decode(raw_path);
    let query = parse_query(raw_query);
    let origin = headers.get("origin").cloned().unwrap_or_default();
    if method == "OPTIONS" {
        let resp = format!(
            "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type, authorization, x-web-auth\r\nAccess-Control-Allow-Origin: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            origin
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }
    // 可选基础认证：与 legado-eink WebAuthGuard 兼容（Basic/Bearer/X-Web-Auth/?auth=）
    let cfg = store.load_config();
    let expect = cfg.web_password.trim().to_string();
    if !expect.is_empty() && !auth_allowed(&headers, &query, &expect) {
        let resp = format!(
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"legado\"\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 24\r\nConnection: close\r\n\r\n需要 Web 认证密码",
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }
    // 文件 / 规则下载：直接以附件形式返回，带 Content-Disposition
    if method == "GET" || method == "HEAD" {
        if let Some((ctype, disp, bytes)) = handle_download(store, &path, &query) {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Disposition: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {}\r\nConnection: close\r\n\r\n",
                ctype, disp, bytes.len(), origin
            );
            let _ = stream.write_all(head.as_bytes());
            if method != "HEAD" { let _ = stream.write_all(&bytes); }
            return;
        }
    }
    let (status, ctype, body_out, changed) = if let Some(ans) = handle_api(store, &method, &path, &query, &headers, &body, write_fd, dirty, res_dirty, net_dirty) {
        ans
    } else if method == "GET" || method == "HEAD" {
        let mut p = path.as_str();
        if p.ends_with('/') {
            // "/" 已由静态资源表直接覆盖；其余目录追加 index.html
            if p != "/" { p = &path[..path.len()]; }
        }
        let lookup = if p == "/" {
            "/index.html".to_string()
        } else if p.ends_with('/') {
            format!("{}index.html", p)
        } else if !p.rsplit('/').next().unwrap_or("").contains('.') {
            format!("{}/index.html", p.trim_end_matches('/'))
        } else {
            p.to_string()
        };
        match ASSETS.iter().find(|a| a.path == lookup || a.path == path) {
            Some(a) => (200u16, a.mime, if method == "HEAD" { Vec::new() } else { a.bytes.to_vec() }, false),
            None => (404u16, "text/plain; charset=utf-8", format!("404 Not Found: {}", path).into_bytes(), false),
        }
    } else {
        (404u16, "text/plain; charset=utf-8", format!("404 Not Found: {}", path).into_bytes(), false)
    };
    if changed { notify(write_fd, dirty); }
    let reason = match status {
        200 => "OK", 202 => "Accepted", 400 => "Bad Request", 401 => "Unauthorized", 404 => "Not Found",
        405 => "Method Not Allowed", 409 => "Conflict", 413 => "Payload Too Large", 415 => "Unsupported Media Type",
        429 => "Too Many Requests", 500 => "Internal Server Error", 502 => "Bad Gateway", 503 => "Service Unavailable",
        504 => "Gateway Timeout", _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type, authorization, x-web-auth\r\nAccess-Control-Allow-Origin: {}\r\nConnection: close\r\n\r\n",
        status, reason, ctype, body_out.len(), origin
    );
    let _ = stream.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = stream.write_all(&body_out);
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String, HashMap<String, String>, Vec<u8>)> {
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 8192];
    let header_end;
    loop {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 { return None; }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_bytes(&buf, b"\r\n\r\n") {
            header_end = pos;
            break;
        }
        if buf.len() > 128 * 1024 { return None; }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let target = parts.next()?.to_string();
    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY { return None; }
    let mut body: Vec<u8> = buf[header_end + 4..].to_vec();
    while body.len() < len {
        let need = len - body.len();
        let take = need.min(tmp.len());
        let n = stream.read(&mut tmp[..take]).ok()?;
        if n == 0 { break; }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(len);
    Some((method, target, headers, body))
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn auth_allowed(headers: &HashMap<String, String>, query: &HashMap<String, String>, expect: &str) -> bool {
    if let Some(a) = headers.get("authorization") {
        let a = a.trim();
        if a.len() > 6 && a[..6].eq_ignore_ascii_case("Basic ") {
            if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(a[6..].trim()) {
                if let Ok(decoded) = String::from_utf8(raw) {
                    let pass = decoded.split_once(':').map(|(_, p)| p).unwrap_or(&decoded);
                    if pass == expect || decoded == expect { return true; }
                }
            }
        } else if a.len() > 7 && a[..7].eq_ignore_ascii_case("Bearer ") {
            if a[7..].trim() == expect { return true; }
        }
    }
    if headers.get("x-web-auth").map(|v| v.trim()) == Some(expect) { return true; }
    query.get("auth").map(|v| v.as_str()) == Some(expect)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                out.push(b'%'); i += 1;
            }
            b'+' => { out.push(b' '); i += 1; }
            b => { out.push(b); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(q: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if q.is_empty() { return out; }
    for pair in q.split('&') {
        if pair.is_empty() { continue; }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        out.insert(percent_decode(k), percent_decode(v));
    }
    out
}

fn ok_json(data: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"isSuccess": true, "errorMsg": "", "data": data})).unwrap_or_default()
}
fn err_json(msg: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({"isSuccess": false, "errorMsg": msg, "data": null})).unwrap_or_default()
}
fn api_ok(data: Value) -> (u16, &'static str, Vec<u8>, bool) { (200, "application/json; charset=utf-8", ok_json(data), false) }
fn api_err(msg: &str) -> (u16, &'static str, Vec<u8>, bool) { (200, "application/json; charset=utf-8", err_json(msg), false) }
fn json_body(body: &[u8]) -> Option<Value> {
    let text = String::from_utf8_lossy(body);
    let text = text.trim().trim_start_matches('\u{feff}');
    serde_json::from_str(text).ok()
}
fn parse_form(body: &[u8]) -> HashMap<String, String> {
    let s = String::from_utf8_lossy(body);
    parse_query(s.trim())
}

struct Multipart {
    fields: HashMap<String, String>,
    files: HashMap<String, Vec<u8>>,
}

fn parse_multipart(content_type: &str, body: &[u8]) -> Multipart {
    let mut out = Multipart { fields: HashMap::new(), files: HashMap::new() };
    let Some(boundary) = content_type.split(';').find_map(|p| {
        let p = p.trim();
        p.strip_prefix("boundary=").map(|b| b.trim_matches('"').to_string())
    }) else { return out; };
    let delim = format!("--{}", boundary).into_bytes();
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut start = 0usize;
    while let Some(pos) = find_bytes(&body[start..], &delim) {
        let abs = start + pos;
        if abs > start {
            let mut chunk = &body[start..abs];
            if chunk.ends_with(b"\r\n") { chunk = &chunk[..chunk.len() - 2]; }
            if !chunk.is_empty() { parts.push(chunk.to_vec()); }
        }
        start = abs + delim.len();
    }
    // 尾部内容（闭合 --boundary-- 之前）
    if start < body.len() {
        let mut chunk = &body[start..];
        if !chunk.starts_with(b"--") {
            if chunk.starts_with(b"\r\n") { chunk = &chunk[2..]; }
            let end = find_bytes(chunk, &delim).unwrap_or(chunk.len());
            let mut c = &chunk[..end];
            if c.ends_with(b"\r\n") { c = &c[..c.len() - 2]; }
            if !c.is_empty() { parts.push(c.to_vec()); }
        }
    }
    for part in parts {
        let Some(hpos) = find_bytes(&part, b"\r\n\r\n") else { continue; };
        let head = String::from_utf8_lossy(&part[..hpos]);
        let content = &part[hpos + 4..];
        let mut name = String::new();
        let mut is_file = false;
        for line in head.split("\r\n") {
            if line.to_ascii_lowercase().starts_with("content-disposition:") {
                for seg in line.split(';') {
                    let seg = seg.trim();
                    if let Some(v) = seg.strip_prefix("name=") { name = v.trim_matches('"').to_string(); }
                    if seg.starts_with("filename=") { is_file = true; }
                }
            }
        }
        if name.is_empty() { continue; }
        if is_file { out.files.insert(name, content.to_vec()); }
        else { out.fields.insert(name, String::from_utf8_lossy(content).to_string()); }
    }
    out
}

fn body_fields(headers: &HashMap<String, String>, body: &[u8]) -> (HashMap<String, String>, HashMap<String, Vec<u8>>) {
    let ct = headers.get("content-type").map(|s| s.as_str()).unwrap_or("");
    if ct.to_ascii_lowercase().starts_with("multipart/form-data") {
        let mp = parse_multipart(ct, body);
        (mp.fields, mp.files)
    } else if ct.to_ascii_lowercase().contains("application/x-www-form-urlencoded") {
        (parse_form(body), HashMap::new())
    } else {
        (HashMap::new(), HashMap::new())
    }
}

/// Web 接口统一走常驻 worker 线程池，避免每个请求新建 legado-engine。
fn worker_sync(store: &Store, req: WorkerRequest, timeout: Duration) -> Result<Value, String> {
    crate::worker::pooled_request(&store.root, req, timeout)
}

fn book_key(b: &Book) -> String {
    if b.is_online {
        if !b.book_url.trim().is_empty() { b.book_url.clone() } else { format!("online:{}", b.id) }
    } else {
        format!("local:{}", b.id)
    }
}

fn find_book(library: &[Book], key: &str) -> Option<Book> {
    library.iter().find(|b| {
        b.id == key || book_key(b) == key || (!b.source_path.is_empty() && b.source_path == key)
            || (!b.book_url.is_empty() && b.book_url == key)
    }).cloned()
}

fn book_summary(store: &Store, b: &Book) -> Value {
    let origin_name = b.source_url.clone();
    json!({
        "name": b.title,
        "author": b.author,
        "bookUrl": book_key(b),
        "origin": origin_name,
        "originName": origin_name,
        "kind": "",
        "latestChapterTitle": b.latest_chapter,
        "durChapterTitle": "",
        "durChapterIndex": b.progress.chapter,
        "durChapterPos": b.progress.char_offset,
        "chapterCount": b.chapter_count,
        "isLocal": !b.is_online,
        "coverUrl": b.cover_url,
        "hasCover": store.cover_path(&b.id).is_file(),
        "lastRead": b.last_read,
        "intro": b.intro,
        "totalWordCount": 0,
        "_id": b.id,
        "_format": b.format,
        "category": b.category,
    })
}

fn chapter_json(ch: &Chapter, idx: usize, key: &str) -> Value {
    json!({"index": idx, "title": ch.title, "url": if ch.url.is_empty() { key.to_string() } else { ch.url.clone() }, "bookUrl": key, "isVolume": false})
}

fn save_library(store: &Store, lib: &[Book]) { store.save_library(lib); }

/// 分类名称校验：去空白、限长，禁止与书架固定筛选重名
fn check_category_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() { return Err("请输入分类名称".to_string()); }
    if name.chars().count() > 24 { return Err("分类名称最多 24 个字".to_string()); }
    if name == "全部" || name == "未分类" { return Err("该名称为系统保留，请换一个".to_string()); }
    if name.chars().any(|c| c == '\n' || c == '\r' || c == '\t') { return Err("分类名称不能包含控制字符".to_string()); }
    Ok(name.to_string())
}

/// 分类列表：先按 lib_categories 配置顺序，再补上仅存在于书籍上的分类（与 App 端一致）
fn merged_categories(cfg: &ReadConfig, lib: &[Book]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in &cfg.lib_categories {
        let name = c.trim();
        if name.is_empty() { continue; }
        if !out.iter().any(|x| x == name) { out.push(name.to_string()); }
    }
    let mut extra: Vec<String> = Vec::new();
    for b in lib {
        let name = b.category.trim();
        if name.is_empty() { continue; }
        if out.iter().any(|x| x == name) || extra.iter().any(|x| x == name) { continue; }
        extra.push(name.to_string());
    }
    extra.sort();
    out.extend(extra);
    out
}

fn book_matches_url(b: &Book, key: &str) -> bool {
    let k2 = strip_tag_suffix(key);
    b.id == k2 || book_key(b) == k2 || (!b.book_url.is_empty() && strip_tag_suffix(&b.book_url) == k2)
        || (!b.source_path.is_empty() && b.source_path == k2)
}

fn save_source_list(store: &Store, sources: &[Value]) {
    if let Ok(s) = serde_json::to_string_pretty(sources) { let _ = fs::write(store.sources_path(), s); }
}

fn source_url(v: &Value) -> String { v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").trim().to_string() }
fn source_name(v: &Value) -> String { v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("").trim().to_string() }
fn source_enabled(v: &Value) -> bool {
    match v.get("enabled") {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(1) != 0,
        _ => true,
    }
}

fn host_core(url: &str) -> String {
    let host = url.split_once("://").map(|(_, r)| r).unwrap_or(url).split('/').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase();
    host.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("wap.").to_string()
}

fn match_source(sources: &[Value], url: &str, hint: Option<&str>) -> Option<Value> {
    if let Some(h) = hint.filter(|s| !s.trim().is_empty()) {
        if let Some(s) = sources.iter().find(|s| source_url(s) == h.trim()) { return Some(s.clone()); }
    }
    let host = host_core(url);
    sources.iter().filter(|s| {
        let su = source_url(s);
        !su.is_empty() && (url.starts_with(&su) || (!host.is_empty() && host_core(&su) == host))
    }).max_by_key(|s| source_url(s).len()).cloned()
}

fn strip_tag_suffix(url: &str) -> &str { url.split(",{").next().unwrap_or(url).trim() }

fn safe_roots(store: &Store) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for p in ["/mnt/us"] {
        let pb = PathBuf::from(p);
        if pb.is_dir() {
            if let Ok(c) = fs::canonicalize(&pb) { roots.push(c); }
        }
    }
    if let Some(parent) = store.dir.parent() {
        if let Ok(c) = fs::canonicalize(parent) { roots.push(c); }
    }
    if let Ok(c) = fs::canonicalize(&store.dir) { roots.push(c); }
    roots.sort(); roots.dedup(); roots
}

fn path_inside(roots: &[PathBuf], p: &Path) -> bool {
    roots.iter().any(|r| p == r || p.starts_with(r))
}

fn safe_dir(store: &Store, raw: Option<&str>) -> Option<PathBuf> {
    let roots = safe_roots(store);
    let candidate = match raw.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let books = PathBuf::from("/mnt/us/books");
            if books.is_dir() { books } else if Path::new("/mnt/us").is_dir() { PathBuf::from("/mnt/us") } else { store.dir.clone() }
        }
    };
    let canon = fs::canonicalize(&candidate).ok()?;
    if !canon.is_dir() || !path_inside(&roots, &canon) { return None; }
    Some(canon)
}

fn safe_child(store: &Store, raw: &str) -> Option<PathBuf> {
    if raw.trim().is_empty() { return None; }
    let roots = safe_roots(store);
    let canon = fs::canonicalize(PathBuf::from(raw)).ok()?;
    if !path_inside(&roots, &canon) || roots.iter().any(|r| r == &canon) { return None; }
    Some(canon)
}

fn unique_target(dir: &Path, name: &str) -> PathBuf {
    let clean = name.rsplit('/').next().unwrap_or(name).rsplit('\\').next().unwrap_or(name);
    let mut target = dir.join(clean);
    if !target.exists() { return target; }
    let (base, ext) = match clean.rsplit_once('.') {
        Some((b, e)) => (b.to_string(), format!(".{}", e)),
        None => (clean.to_string(), String::new()),
    };
    for i in 1..10000 {
        target = dir.join(format!("{} ({}){}", base, i, ext));
        if !target.exists() { return target; }
    }
    target
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for ent in fs::read_dir(src)? {
        let ent = ent?;
        let sp = ent.path();
        let dp = dst.join(ent.file_name());
        if sp.is_dir() { copy_dir_recursive(&sp, &dp)?; } else { fs::copy(&sp, &dp)?; }
    }
    Ok(())
}

fn is_book_name(n: &str) -> bool {
    let low = n.to_ascii_lowercase();
    [".txt", ".epub", ".html", ".htm", ".xhtml", ".mobi", ".azw", ".azw3", ".prc", ".pdf"].iter().any(|e| low.ends_with(e))
}

fn is_font_name(n: &str) -> bool {
    let low = n.to_ascii_lowercase();
    low.ends_with(".ttf") || low.ends_with(".otf")
}

fn placeholder_png() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(PLACEHOLDER_PNG_B64).unwrap_or_default()
}

/// 让 worker 把灰度 raw 缓存（YDR1）编码为 PNG；主程序不再依赖 image 解码/编码。
fn worker_image_png(store: &Store, path: &Path) -> Option<Vec<u8>> {
    let val = worker_sync(store, WorkerRequest::ImagePng { path: path.display().to_string() }, Duration::from_secs(20)).ok()?;
    let b64 = val.as_str()?;
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

fn mime_of(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" }
    else if bytes.starts_with(&[0xFF, 0xD8]) { "image/jpeg" }
    else if bytes.starts_with(b"GIF8") { "image/gif" }
    else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" { "image/webp" }
    else { "application/octet-stream" }
}

fn read_cached_cover(store: &Store, path: &str) -> Option<Vec<u8>> {
    let p = path.trim();
    if p.is_empty() { return None; }
    let lib = store.load_library();
    if let Some(b) = find_book(&lib, p).or_else(|| lib.iter().find(|b| b.id == p).cloned()) {
        let cp = store.cover_path(&b.id);
        if cp.is_file() {
            if let Some(png) = worker_image_png(store, &cp) { return Some(png); }
            if let Ok(bytes) = fs::read(&cp) { return Some(bytes); }
        }
        if b.cover_url.starts_with("http://") || b.cover_url.starts_with("https://") {
            return fetch_remote_image(store, &b.cover_url, Some(&b.source_url)).ok();
        }
    }
    if p.starts_with("http://") || p.starts_with("https://") {
        return fetch_remote_image(store, p, None).ok();
    }
    // 允许读取限定根目录内的图片或 raw 缓存
    let roots = safe_roots(store);
    let pb = PathBuf::from(p);
    let canon = fs::canonicalize(&pb).unwrap_or(pb);
    if path_inside(&roots, &canon) && canon.is_file() {
        if canon.extension().and_then(|s| s.to_str()) == Some("bin") {
            if let Some(png) = worker_image_png(store, &canon) { return Some(png); }
        }
        return fs::read(&canon).ok();
    }
    None
}

fn fetch_remote_image(store: &Store, url: &str, referer: Option<&str>) -> Result<Vec<u8>, String> {
    let val = worker_sync(store, WorkerRequest::FetchImage { url: url.to_string(), referer: referer.unwrap_or("").to_string(), timeout: 20 }, Duration::from_secs(25))?;
    let b64 = val.as_str().ok_or_else(|| "图片响应格式错误".to_string())?;
    base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())
}

fn api_cover(store: &Store, path: &str) -> (u16, &'static str, Vec<u8>, bool) {
    match read_cached_cover(store, path) {
        Some(bytes) if !bytes.is_empty() => (200, mime_of(&bytes), bytes, false),
        _ => (200, "image/png", placeholder_png(), false),
    }
}

fn offline_chapters(store: &Store, key: &str) -> Option<(Book, Vec<Chapter>)> {
    let lib = store.load_library();
    let b = find_book(&lib, key)?;
    let chapters = store.load_chapters(&b.id).unwrap_or_default();
    Some((b, chapters))
}

/// 在线书目录 JSON（引擎 BookChapter）转章节：isVolume 卷项为顶层，卷内章节缩进一级。
fn chapters_from_toc_json(arr: &[Value]) -> Vec<Chapter> {
    let mut items: Vec<(String, String, bool)> = Vec::new();
    for c in arr {
        let title = c.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if title.is_empty() { continue; }
        let url = c.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let is_volume = c.get("isVolume").and_then(|x| x.as_bool()).unwrap_or(false);
        items.push((title, url, is_volume));
    }
    let has_volume = items.iter().any(|x| x.2);
    let mut in_volume = false;
    items.into_iter().map(|(title, url, is_volume)| {
        let level = if is_volume { in_volume = true; 0 } else if has_volume && in_volume { 1 } else { 0 };
        Chapter { title, text: String::new(), url, level }
    }).collect()
}

fn online_toc(store: &Store, b: &Book, src: &Value) -> Result<Vec<Chapter>, String> {
    let toc_url = if b.toc_url.trim().is_empty() { b.book_url.clone() } else { b.toc_url.clone() };
    let val = worker_sync(store, WorkerRequest::ChapterList {
        source: src.clone(), toc_url, book_url: b.book_url.clone(),
    }, Duration::from_secs(45))?;
    let arr = val.as_array().cloned().unwrap_or_default();
    Ok(chapters_from_toc_json(&arr))
}

fn add_book_by_url(store: &Store, url: &str, hint_origin: Option<&str>) -> Result<Value, String> {
    let url = url.trim();
    if url.is_empty() { return Err("请填写书籍地址".to_string()); }
    if !url.starts_with("http://") && !url.starts_with("https://") { return Err("地址必须以 http:// 或 https:// 开头".to_string()); }
    let bare = strip_tag_suffix(url).to_string();
    let lib = store.load_library();
    if let Some(ex) = lib.iter().find(|b| !b.book_url.is_empty() && strip_tag_suffix(&b.book_url) == bare) {
        return Ok(json!({"existed": true, "name": ex.title}));
    }
    let sources = store.load_sources();
    let src_opt = match_source(&sources, url, hint_origin);
    let reverse_proxy = src_opt.as_ref()
        .and_then(|s| s.get("reverseProxy"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut name = String::new();
    let mut author = String::new();
    let mut intro = String::new();
    let mut cover_url = String::new();
    let mut toc_url = String::new();
    let mut latest = String::new();
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut info_fetched = false;
    let mut source_url_used = String::new();
    let mut source_name_used = String::new();
    if let Some(src) = src_opt {
        source_url_used = source_url(&src);
        source_name_used = source_name(&src);
        let res = worker_sync(store, WorkerRequest::BookBundle { source: src.clone(), book_url: url.to_string() }, Duration::from_secs(50));
        if let Ok(v) = res {
            let info = v.get("info").cloned().unwrap_or(Value::Null);
            if !info.is_null() {
                name = info.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                author = info.get("author").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                intro = info.get("intro").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                cover_url = info.get("coverUrl").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                toc_url = info.get("tocUrl").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                latest = info.get("latestChapterTitle").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                info_fetched = !author.is_empty();
            }
            if let Some(arr) = v.get("chapters").and_then(|x| x.as_array()) {
                chapters = chapters_from_toc_json(arr);
            }
        }
    }
    if name.is_empty() {
        let seg = url.trim_end_matches('/').rsplit('/').next().unwrap_or("").split('?').next().unwrap_or("");
        name = if seg.is_empty() { "未命名书籍".to_string() } else { seg.to_string() };
    }
    if toc_url.is_empty() { toc_url = url.to_string(); }
    let id = format!("{:016x}", fnv1a_str(&format!("{}|online", bare)));
    store.save_chapters(&id, &chapters).map_err(|e| format!("保存目录失败: {}", e))?;
    let now = now_ts();
    let mut book = Book {
        id: id.clone(), title: name.clone(), author: author.clone(), format: "online".to_string(),
        source_path: String::new(), chapter_count: chapters.len(), added_at: now, last_read: now,
        progress: ReadingProgress::default(), bookmarks: Vec::new(), is_online: true,
        book_url: url.to_string(), toc_url: toc_url.clone(), source_url: source_url_used.clone(),
        intro: intro.clone(), cover_url: cover_url.clone(), latest_chapter: latest.clone(),
        favorite: false, collection: String::new(), category: String::new(), category_manual: true,
        re_segment: false, read_simulating: false, sim_start_date: String::new(), sim_start_chapter: None, sim_daily_chapters: 2, charset: String::new(),
    };
    // 在线封面交给 worker 下载/解码/缩放并落 cover.bin；失败不影响加书
    if !cover_url.is_empty() {
        let req = WorkerRequest::CoverFromUrl {
            book_id: id.clone(), url: cover_url.clone(), referer: source_url_used.clone(), timeout: 20, reverse_proxy,
        };
        if let Ok(saved) = worker_sync(store, req, Duration::from_secs(25)) {
            if saved.as_bool().unwrap_or(false) { book.cover_url = store.cover_path(&id).display().to_string(); }
        }
    }
    let mut lib = store.load_library();
    // 网络请求期间可能已有相同地址入库，再查一次避免重复
    if let Some(ex) = lib.iter().find(|b| !b.book_url.is_empty() && strip_tag_suffix(&b.book_url) == bare) {
        return Ok(json!({"existed": true, "name": ex.title}));
    }
    lib.push(book.clone());
    save_library(store, &lib);
    Ok(json!({"existed": false, "name": name, "author": author, "origin": source_name_used, "infoFetched": info_fetched}))
}

fn fnv1a_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn refresh_toc(store: &Store, key: &str) -> Result<(Book, Vec<Chapter>), String> {
    let lib = store.load_library();
    let mut book = find_book(&lib, key).ok_or_else(|| "未找到对应书籍".to_string())?;
    if !book.is_online {
        let chapters = store.load_chapters(&book.id).unwrap_or_default();
        return Ok((book, chapters));
    }
    let sources = store.load_sources();
    let src = match_source(&sources, &book.book_url, Some(&book.source_url))
        .or_else(|| sources.iter().find(|s| source_url(s) == book.source_url).cloned())
        .ok_or_else(|| "未找到对应书源，请检查书源配置".to_string())?;
    let chapters = online_toc(store, &book, &src)?;
    if !chapters.is_empty() {
        store.save_chapters(&book.id, &chapters)?;
        book.chapter_count = chapters.len();
        let mut lib2 = store.load_library();
        if let Some(b) = lib2.iter_mut().find(|b| b.id == book.id) { b.chapter_count = chapters.len(); }
        save_library(store, &lib2);
    }
    Ok((book, chapters))
}

/// Web 阅读器按纯文本渲染，去掉只供原生排版使用的图片标记，避免私有区字符变豆腐块。
fn strip_image_markers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_mark = false;
    for ch in text.chars() {
        if ch == crate::image::IMG_MARK_START { in_mark = true; continue; }
        if ch == crate::image::IMG_MARK_END { in_mark = false; continue; }
        if !in_mark { out.push(ch); }
    }
    out
}

/// 供原生在线加书成功后，在后台独立 worker 拉取真实封面并写入 cover.bin（不阻塞阅读打开）。
pub fn download_cover_in_background(root_dir: PathBuf, book_id: String, cover_url: String, referer: String, reverse_proxy: bool) {
    let url = cover_url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) { return; }
    let _ = thread::Builder::new().name("legado-cover".to_string()).spawn(move || {
        let store = Store::new(root_dir);
        if store.cover_path(&book_id).is_file() { return; }
        let req = WorkerRequest::CoverFromUrl { book_id: book_id.clone(), url, referer, timeout: 15, reverse_proxy };
        if let Ok(v) = worker_sync(&store, req, Duration::from_secs(22)) {
            if v.as_bool().unwrap_or(false) {
                eprintln!("cover cached for {}", book_id);
            }
        }
    });
}

fn chapter_content(store: &Store, key: &str, index: usize) -> Result<String, String> {
    let (book, chapters) = offline_chapters(store, key).ok_or_else(|| "未找到".to_string())?;
    let ch = chapters.get(index).ok_or_else(|| "未找到".to_string())?;
    if !ch.text.trim().is_empty() { return Ok(ch.text.clone()); }
    if !book.is_online { return Ok(ch.text.clone()); }
    let sources = store.load_sources();
    let src = sources.iter().find(|s| source_url(s) == book.source_url)
        .cloned()
        .or_else(|| match_source(&sources, &book.book_url, Some(&book.source_url)))
        .ok_or_else(|| "未找到书源".to_string())?;
    let content = worker_sync(store, WorkerRequest::Content {
        source: src.clone(), chapter_url: ch.url.clone(), book_url: book.book_url.clone(),
        book_name: book.title.clone(), chapter_title: ch.title.clone(), chapter_index: index as i32,
    }, Duration::from_secs(40))?;
    let text = content.as_str().unwrap_or("").to_string();
    if !text.trim().is_empty() {
        // 写回章节缓存，网页与原生阅读器共用同一份正文
        if let Ok(mut chs) = store.load_chapters(&book.id) {
            if let Some(c) = chs.get_mut(index) { c.text = text.clone(); }
            let _ = store.save_chapters(&book.id, &chs);
        }
    }
    Ok(text)
}

fn fnv_hex(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

/// 导入接口统一取内容：优先表单 postData，其次上传文件，最后原始请求体。
fn import_payload(headers: &HashMap<String, String>, body: &[u8]) -> String {
    let (fields, files) = body_fields(headers, body);
    if let Some(s) = fields.get("postData") { return s.clone(); }
    if let Some(b) = files.values().next() { return String::from_utf8_lossy(b).to_string(); }
    String::from_utf8_lossy(body).to_string()
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') { out.push(*b as char); }
        else { out.push_str(&format!("%{:02X}", b)); }
    }
    out
}

fn attachment_disposition(filename: &str) -> String {
    let ascii: String = filename.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
    format!("attachment; filename=\"{}\"; filename*=UTF-8''{}", ascii, url_encode_component(filename))
}

fn download_mime(name: &str) -> &'static str {
    let low = name.to_ascii_lowercase();
    if low.ends_with(".txt") { "text/plain; charset=utf-8" }
    else if low.ends_with(".epub") { "application/epub+zip" }
    else if low.ends_with(".html") || low.ends_with(".htm") || low.ends_with(".xhtml") { "text/html; charset=utf-8" }
    else if low.ends_with(".json") { "application/json; charset=utf-8" }
    else if low.ends_with(".ttf") { "font/ttf" }
    else if low.ends_with(".otf") { "font/otf" }
    else if low.ends_with(".pdf") { "application/pdf" }
    else if low.ends_with(".jpg") || low.ends_with(".jpeg") { "image/jpeg" }
    else if low.ends_with(".png") { "image/png" }
    else { "application/octet-stream" }
}

/// 文件与规则下载：返回 (Content-Type, Content-Disposition, 文件内容)。
fn handle_download(store: &Store, path: &str, query: &HashMap<String, String>) -> Option<(&'static str, String, Vec<u8>)> {
    match path {
        "/file/download" => {
            let raw = query.get("path").map(|s| s.as_str()).unwrap_or("");
            let f = safe_child(store, raw)?;
            if f.is_dir() { return None; }
            let bytes = fs::read(&f).ok()?;
            let name = f.file_name().and_then(|s| s.to_str()).unwrap_or("file");
            Some((download_mime(name), attachment_disposition(name), bytes))
        }
        "/rules/download" => {
            let kind = query.get("type").map(|s| s.as_str()).unwrap_or("");
            let ts = now_ts();
            match kind {
                "replace" => {
                    let body = serde_json::to_string_pretty(&store.load_replace_rules()).unwrap_or_else(|_| "[]".to_string());
                    Some(("application/json; charset=utf-8", attachment_disposition(&format!("replaceRules_{}.json", ts)), body.into_bytes()))
                }
                "highlight" => {
                    let rules = store.load_highlight_rules();
                    let payload = json!({"type": "highlightRule", "rules": rules});
                    let body = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
                    Some(("application/json; charset=utf-8", attachment_disposition(&format!("highlightRules_{}.json", ts)), body.into_bytes()))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn replace_rules_json(store: &Store) -> Vec<Value> {
    serde_json::to_value(store.load_replace_rules()).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn save_rule_list(store: &Store, vals: Vec<Value>) {
    let rules: Vec<ReplaceRule> = vals.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    store.save_replace_rules(&rules);
}

// ==================== 在线资源（WebDAV / OPDS / 飞牛书库 / BookOrbit） ====================

/// 读取 JSON 文件为对象（缺失/损坏返回空对象），保留原有字段。
fn res_read_obj(path: &std::path::Path) -> serde_json::Map<String, Value> {
    fs::read_to_string(path).ok()
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| match v { Value::Object(m) => Some(m), _ => None })
        .unwrap_or_default()
}

fn res_write_obj(path: &std::path::Path, map: &serde_json::Map<String, Value>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
    let s = serde_json::to_string_pretty(&Value::Object(map.clone())).unwrap_or_else(|_| "{}".to_string());
    crate::fsutil::write_atomic_str(path, &s)
}

fn res_str<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim()
}

fn res_has(v: &Value, k: &str) -> bool { v.get(k).is_some() }
fn res_bool(v: &Value, k: &str) -> Option<bool> { v.get(k).and_then(Value::as_bool) }

fn res_valid_http_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

fn res_normalize_base(input: &str) -> String {
    let mut s = input.trim().to_string();
    while s.ends_with('/') { s.pop(); }
    s
}

/// 与设备端 BookOrbit 地址规范化一致：剥离 /api/v1* 后缀与末尾斜杠。
fn res_normalize_bookorbit(input: &str) -> String {
    let mut b = input.trim().to_string();
    loop {
        while b.ends_with('/') { b.pop(); }
        let mut stripped = false;
        for suffix in ["/api/v1/koreader", "/api/v1/opds", "/api/v1"] {
            if b.ends_with(suffix) && b.len() > suffix.len() {
                b.truncate(b.len() - suffix.len());
                stripped = true;
                break;
            }
        }
        if !stripped { break; }
    }
    while b.ends_with('/') { b.pop(); }
    b
}

#[derive(Clone, Default)]
struct SavedResources {
    webdav_url: String, webdav_account: String, webdav_password: String, webdav_dir: String, webdav_device: String, webdav_enabled: bool,
    opds_base: String, opds_user: String, opds_pass: String, opds_enabled: bool,
    fn_base: String, fn_token: String, fn_enabled: bool, fn_progress: bool, fn_search: bool,
    bo_base: String, bo_key: String, bo_user: String, bo_pass: String, bo_enabled: bool, bo_progress: bool,
}

fn load_saved_resources(store: &Store) -> SavedResources {
    let cfg = store.load_config();
    let opds = res_read_obj(&store.dir.join("opds.json"));
    let fnd = res_read_obj(&store.dir.join("fnreader.json"));
    let bo = res_read_obj(&store.dir.join("bookorbit.json"));
    let gs = |m: &serde_json::Map<String, Value>, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let gb = |m: &serde_json::Map<String, Value>, k: &str, d: bool| m.get(k).and_then(Value::as_bool).unwrap_or(d);
    SavedResources {
        webdav_url: cfg.webdav_url.clone(), webdav_account: cfg.webdav_account.clone(), webdav_password: cfg.webdav_password.clone(),
        webdav_dir: cfg.webdav_dir.clone(), webdav_device: cfg.webdav_device_name.clone(), webdav_enabled: cfg.webdav_backup_enabled,
        opds_base: gs(&opds, "base_url"), opds_user: gs(&opds, "username"), opds_pass: gs(&opds, "password"), opds_enabled: gb(&opds, "enabled", false),
        fn_base: gs(&fnd, "base_url"), fn_token: gs(&fnd, "token"), fn_enabled: gb(&fnd, "enabled", false), fn_progress: gb(&fnd, "report_progress", true), fn_search: gb(&fnd, "search", false),
        bo_base: gs(&bo, "base_url"), bo_key: gs(&bo, "api_key"), bo_user: gs(&bo, "koreader_user"), bo_pass: gs(&bo, "koreader_key"), bo_enabled: gb(&bo, "enabled", false), bo_progress: gb(&bo, "report_progress", true),
    }
}

/// 网络设置页状态：代理模式 / 代理地址 / 反代整组 / 默认 UA；Key 只返回是否已保存。
fn network_state_json(cfg: &ReadConfig) -> Value {
    json!({
        "proxyMode": cfg.network_proxy_mode.min(2),
        "proxy": cfg.network_proxy.trim(),
        "userAgent": cfg.network_user_agent.trim(),
        "reverseProxyEnabled": crate::ui::network::reverse_proxy_enabled(cfg),
        "reverseProxyPreferred": crate::ui::network::reverse_proxy_preferred(cfg),
        "reverseProxyAuto": crate::ui::network::reverse_proxy_auto(cfg),
        "reverseProxy": cfg.network_reverse_proxy.trim(),
        "hasReverseProxyKey": !cfg.network_reverse_proxy_key.trim().is_empty(),
        "cfProxy": cfg.network_cf_proxy.trim(),
        "hasCfProxyKey": !cfg.network_cf_proxy_key.trim().is_empty(),
    })
}

/// 写入与 APP 端一致结构的 network.json，供引擎读取。
fn write_network_json(store: &Store, cfg: &ReadConfig) {
    let mode = match cfg.network_proxy_mode { 1 => "manual", 2 => "direct", _ => "system" };
    let v = json!({
        "proxy_mode": mode,
        "proxy": cfg.network_proxy.trim(),
        "user_agent": cfg.network_user_agent.trim(),
        "reverse_proxy_enabled": crate::ui::network::reverse_proxy_enabled(cfg),
        "reverse_proxy_mode": crate::ui::network::reverse_proxy_mode_str(cfg),
        "reverse_proxy_strategy": crate::ui::network::reverse_proxy_strategy_str(cfg),
        "reverse_proxy": cfg.network_reverse_proxy.trim(),
        "reverse_proxy_key": cfg.network_reverse_proxy_key.trim(),
        "cf_proxy": cfg.network_cf_proxy.trim(),
        "cf_proxy_key": cfg.network_cf_proxy_key.trim(),
    });
    let _ = fs::create_dir_all(&store.dir);
    let _ = fs::write(store.dir.join("network.json"), serde_json::to_string_pretty(&v).unwrap_or_default());
}

/// 把网络设置同步给常驻请求池引擎（后台线程执行，避免占用 Web 请求）。
fn push_network_config(store: &Store, cfg: &ReadConfig) {
    let dir = store.root.clone();
    let cfg = cfg.clone();
    let _ = thread::Builder::new().name("legado-net-cfg".to_string()).spawn(move || {
        let st = Store::new(dir);
        let mode = match cfg.network_proxy_mode { 1 => "manual", 2 => "direct", _ => "system" };
        let req = WorkerRequest::Configure {
            proxy_mode: mode.to_string(),
            proxy: cfg.network_proxy.trim().to_string(),
            user_agent: cfg.network_user_agent.trim().to_string(),
            reverse_proxy_mode: crate::ui::network::reverse_proxy_mode_str(&cfg).to_string(),
            reverse_proxy_enabled: Some(crate::ui::network::reverse_proxy_enabled(&cfg)),
            reverse_proxy: cfg.network_reverse_proxy.trim().to_string(),
            reverse_proxy_key: cfg.network_reverse_proxy_key.trim().to_string(),
            cf_proxy: cfg.network_cf_proxy.trim().to_string(),
            cf_proxy_key: cfg.network_cf_proxy_key.trim().to_string(),
            reverse_proxy_strategy: crate::ui::network::reverse_proxy_strategy_str(&cfg).to_string(),
        };
        let _ = worker_sync(&st, req, Duration::from_secs(15));
    });
}

/// 在线资源页首屏状态：不返回密码/令牌等敏感字段，只返回是否已保存。
fn resources_state(store: &Store) -> Value {
    let s = load_saved_resources(store);
    let cfg = store.load_config();
    json!({
        "webdav": {
            "url": s.webdav_url, "account": s.webdav_account, "hasPassword": !s.webdav_password.is_empty(),
            "dir": s.webdav_dir, "deviceName": s.webdav_device, "enabled": s.webdav_enabled,
        },
        "opds": {
            "baseUrl": s.opds_base, "username": s.opds_user, "hasPassword": !s.opds_pass.is_empty(), "enabled": s.opds_enabled,
        },
        "fnreader": {
            "baseUrl": s.fn_base, "hasToken": !s.fn_token.is_empty(), "enabled": s.fn_enabled,
            "reportProgress": s.fn_progress, "search": s.fn_search,
        },
        "bookorbit": {
            "baseUrl": s.bo_base, "hasApiKey": !s.bo_key.is_empty(), "koreaderUser": s.bo_user,
            "hasKoreaderKey": !s.bo_pass.is_empty(), "enabled": s.bo_enabled, "reportProgress": s.bo_progress,
        },
        "network": network_state_json(&cfg),
    })
}

/// 保存单个服务的配置；密码/令牌/API Key 留空表示保持原值。
fn resource_save(store: &Store, body: &[u8], net_dirty: &Arc<AtomicBool>) -> Result<(), String> {
    let v = json_body(body).ok_or("格式不对")?;
    let svc = res_str(&v, "service");
    match svc {
        "webdav" => {
            let mut cfg = store.load_config();
            if let Some(x) = v.get("url").and_then(Value::as_str) {
                let u = x.trim();
                cfg.webdav_url = if u.is_empty() { "https://dav.jianguoyun.com/dav/".to_string() } else { u.to_string() };
                if !res_valid_http_url(&cfg.webdav_url) { return Err("WebDAV 地址需以 http:// 或 https:// 开头".to_string()); }
            }
            if res_has(&v, "account") { cfg.webdav_account = res_str(&v, "account").to_string(); }
            if let Some(p) = v.get("password").and_then(Value::as_str) { if !p.is_empty() { cfg.webdav_password = p.to_string(); } }
            if res_has(&v, "dir") { cfg.webdav_dir = res_str(&v, "dir").trim_matches('/').to_string(); }
            if res_has(&v, "deviceName") { cfg.webdav_device_name = res_str(&v, "deviceName").to_string(); }
            if let Some(b) = res_bool(&v, "enabled") { cfg.webdav_backup_enabled = b; }
            store.save_config_now(&cfg);
            Ok(())
        }
        "opds" => {
            let path = store.dir.join("opds.json");
            let mut m = res_read_obj(&path);
            if let Some(x) = v.get("baseUrl").and_then(Value::as_str) {
                let b = res_normalize_base(x);
                if !b.is_empty() && !res_valid_http_url(&b) { return Err("OPDS 地址需以 http:// 或 https:// 开头".to_string()); }
                m.insert("base_url".to_string(), json!(b));
            }
            if res_has(&v, "username") { m.insert("username".to_string(), json!(res_str(&v, "username"))); }
            if let Some(p) = v.get("password").and_then(Value::as_str) { if !p.is_empty() { m.insert("password".to_string(), json!(p)); } }
            if let Some(b) = res_bool(&v, "enabled") { m.insert("enabled".to_string(), json!(b)); }
            m.entry("last_sync".to_string()).or_insert(json!(0));
            m.entry("username".to_string()).or_insert(json!(""));
            m.entry("password".to_string()).or_insert(json!(""));
            res_write_obj(&path, &m).map_err(|e| format!("保存失败：{}", e))
        }
        "fnreader" => {
            let path = store.dir.join("fnreader.json");
            let mut m = res_read_obj(&path);
            if let Some(x) = v.get("baseUrl").and_then(Value::as_str) {
                let b = res_normalize_base(x);
                if !b.is_empty() && !res_valid_http_url(&b) { return Err("飞牛书库地址需以 http:// 或 https:// 开头".to_string()); }
                m.insert("base_url".to_string(), json!(b));
            }
            if let Some(t) = v.get("token").and_then(Value::as_str) { if !t.trim().is_empty() { m.insert("token".to_string(), json!(t.trim())); } }
            if let Some(b) = res_bool(&v, "enabled") { m.insert("enabled".to_string(), json!(b)); }
            if let Some(b) = res_bool(&v, "reportProgress") { m.insert("report_progress".to_string(), json!(b)); }
            if let Some(b) = res_bool(&v, "search") { m.insert("search".to_string(), json!(b)); }
            m.entry("last_sync".to_string()).or_insert(json!(0));
            m.entry("token".to_string()).or_insert(json!(""));
            m.entry("report_progress".to_string()).or_insert(json!(true));
            m.entry("search".to_string()).or_insert(json!(false));
            res_write_obj(&path, &m).map_err(|e| format!("保存失败：{}", e))
        }
        "bookorbit" => {
            let path = store.dir.join("bookorbit.json");
            let mut m = res_read_obj(&path);
            if let Some(x) = v.get("baseUrl").and_then(Value::as_str) {
                let b = res_normalize_bookorbit(x);
                if !b.is_empty() && !res_valid_http_url(&b) { return Err("BookOrbit 地址需以 http:// 或 https:// 开头".to_string()); }
                m.insert("base_url".to_string(), json!(b));
            }
            if let Some(t) = v.get("apiKey").and_then(Value::as_str) { if !t.trim().is_empty() { m.insert("api_key".to_string(), json!(t.trim())); } }
            if res_has(&v, "koreaderUser") { m.insert("koreader_user".to_string(), json!(res_str(&v, "koreaderUser"))); }
            if let Some(t) = v.get("koreaderKey").and_then(Value::as_str) { if !t.trim().is_empty() { m.insert("koreader_key".to_string(), json!(t.trim())); } }
            if let Some(b) = res_bool(&v, "enabled") { m.insert("enabled".to_string(), json!(b)); }
            if let Some(b) = res_bool(&v, "reportProgress") { m.insert("report_progress".to_string(), json!(b)); }
            m.entry("last_sync".to_string()).or_insert(json!(0));
            m.entry("api_key".to_string()).or_insert(json!(""));
            m.entry("koreader_user".to_string()).or_insert(json!(""));
            m.entry("koreader_key".to_string()).or_insert(json!(""));
            m.entry("report_progress".to_string()).or_insert(json!(true));
            m.entry("device_id".to_string()).or_insert(json!(""));
            res_write_obj(&path, &m).map_err(|e| format!("保存失败：{}", e))
        }
        "network" => {
            let mut cfg = store.load_config();
            if let Some(m) = v.get("proxyMode").and_then(Value::as_u64) {
                if m > 2 { return Err("代理模式参数无效".to_string()); }
                cfg.network_proxy_mode = m as u8;
            }
            if let Some(x) = v.get("proxy").and_then(Value::as_str) {
                let p = x.trim().to_string();
                if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://") || p.starts_with("socks5://") || p.starts_with("socks5h://")) {
                    return Err("代理地址需以 http:// 或 socks5:// 开头".to_string());
                }
                cfg.network_proxy = p;
            }
            if let Some(x) = v.get("userAgent").and_then(Value::as_str) {
                cfg.network_user_agent = x.trim().to_string();
            }
            if let Some(b) = res_bool(&v, "reverseProxyEnabled") {
                cfg.network_reverse_proxy_enabled = Some(b);
            }
            if let Some(p) = v.get("reverseProxyPreferred").and_then(Value::as_u64) {
                if p != 1 && p != 2 { return Err("首选线路参数无效".to_string()); }
                cfg.network_reverse_proxy_mode = Some(p as u8);
            }
            if let Some(x) = v.get("reverseProxy").and_then(Value::as_str) {
                let p = x.trim().trim_end_matches('/').to_string();
                if !p.is_empty() && !res_valid_http_url(&p) {
                    return Err("自建服务器地址需以 http:// 或 https:// 开头".to_string());
                }
                cfg.network_reverse_proxy = p;
            }
            if let Some(x) = v.get("cfProxy").and_then(Value::as_str) {
                let p = x.trim().trim_end_matches('/').to_string();
                if !p.is_empty() && !res_valid_http_url(&p) {
                    return Err("Cloudflare Worker 地址需以 http:// 或 https:// 开头".to_string());
                }
                cfg.network_cf_proxy = p;
            }
            if let Some(k) = v.get("reverseProxyKey").and_then(Value::as_str) {
                let k = k.trim();
                if !k.is_empty() { cfg.network_reverse_proxy_key = k.to_string(); }
            }
            if let Some(k) = v.get("cfProxyKey").and_then(Value::as_str) {
                let k = k.trim();
                if !k.is_empty() { cfg.network_cf_proxy_key = k.to_string(); }
            }
            // 启用反代但首选线路仍是旧值 0/空时，按已配置的线路补全
            if crate::ui::network::reverse_proxy_enabled(&cfg)
                && cfg.network_reverse_proxy_mode != Some(1)
                && cfg.network_reverse_proxy_mode != Some(2)
            {
                let pref = if crate::ui::network::reverse_proxy_configured(&cfg, 1) { 1 }
                    else if crate::ui::network::reverse_proxy_configured(&cfg, 2) { 2 }
                    else { 1 };
                cfg.network_reverse_proxy_mode = Some(pref);
            }
            // 自动切换：开启需要两条线路都完整；线路不完整时自动关闭
            let both = crate::ui::network::reverse_proxy_both_configured(&cfg);
            match res_bool(&v, "reverseProxyAuto") {
                Some(true) => {
                    if !both {
                        let missing = {
                            let self_ok = crate::ui::network::reverse_proxy_configured(&cfg, 1);
                            let cf_ok = crate::ui::network::reverse_proxy_configured(&cfg, 2);
                            if !self_ok && !cf_ok { "「自建服务器」与「Cloudflare Worker」" }
                            else if !self_ok { "「自建服务器」" }
                            else { "「Cloudflare Worker」" }
                        };
                        return Err(format!("开启自动切换需要两条线路都填好地址与访问 Key，请先完善{}", missing));
                    }
                    cfg.network_reverse_proxy_strategy = Some(1);
                }
                Some(false) => cfg.network_reverse_proxy_strategy = Some(0),
                None => {
                    if !both && cfg.network_reverse_proxy_strategy.unwrap_or(0) != 0 {
                        cfg.network_reverse_proxy_strategy = Some(0);
                    }
                }
            }
            store.save_config_now(&cfg);
            write_network_json(store, &cfg);
            push_network_config(store, &cfg);
            net_dirty.store(true, Ordering::SeqCst);
            Ok(())
        }
        _ => Err("未知服务".to_string()),
    }
}

/// 测试连接：优先用请求里填写的值（未保存也可先测），留空字段回退到已保存配置。
fn resource_test(store: &Store, body: &[u8]) -> Result<String, String> {
    let v = json_body(body).ok_or("格式不对")?;
    let svc = res_str(&v, "service");
    let saved = load_saved_resources(store);
    let pick = |key: &str, fallback: &str| -> String {
        match v.get(key).and_then(Value::as_str) {
            Some(x) if !x.trim().is_empty() => x.trim().to_string(),
            _ => fallback.to_string(),
        }
    };
    match svc {
        "webdav" => {
            let url_in = pick("url", &saved.webdav_url);
            let mut url = if url_in.is_empty() { "https://dav.jianguoyun.com/dav/".to_string() } else { url_in };
            if !res_valid_http_url(&url) { return Err("WebDAV 地址需以 http:// 或 https:// 开头".to_string()); }
            if !url.ends_with('/') { url.push('/'); }
            let dir = pick("dir", &saved.webdav_dir);
            let dir_trim = dir.trim_matches('/');
            if !dir_trim.is_empty() { url.push_str(dir_trim); url.push('/'); }
            let account = pick("account", &saved.webdav_account);
            let password = pick("password", &saved.webdav_password);
            if account.is_empty() || password.is_empty() { return Err("请先填写 WebDAV 账号和密码".to_string()); }
            let call = |action: &str| -> Result<Value, String> {
                worker_sync(store, WorkerRequest::Webdav {
                    action: action.to_string(), url: url.clone(), account: account.clone(), password: password.clone(),
                    file: String::new(), timeout: 15,
                }, Duration::from_secs(25))
            };
            let res = match call("list") {
                Ok(_) => Ok(()),
                Err(_) => match call("mkdir") {
                    Ok(_) => call("list").map(|_| ()),
                    Err(e) => Err(e),
                },
            };
            match res {
                Ok(_) => Ok(format!("连接成功：{}", url)),
                Err(e) => Err(format!("连接失败：{}", e)),
            }
        }
        "opds" => {
            let base = res_normalize_base(&pick("baseUrl", &saved.opds_base));
            if base.is_empty() { return Err("请先填写 OPDS 地址".to_string()); }
            let username = pick("username", &saved.opds_user);
            let password = pick("password", &saved.opds_pass);
            let out = worker_sync(store, WorkerRequest::Opds {
                action: "info".to_string(), base, username, password, params: json!({}), timeout: 15,
            }, Duration::from_secs(25)).map_err(|e| format!("连接失败：{}", e))?;
            let title = out.get("title").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let entries = out.get("entries").and_then(Value::as_u64).unwrap_or(0);
            Ok(if title.is_empty() { format!("连接成功 · 目录 {} 项", entries) } else { format!("连接成功：{} · {} 项", title, entries) })
        }
        "fnreader" => {
            let base = res_normalize_base(&pick("baseUrl", &saved.fn_base));
            if base.is_empty() { return Err("请先填写飞牛书库地址".to_string()); }
            let token = pick("token", &saved.fn_token);
            if token.is_empty() { return Err("请先填写访问令牌".to_string()); }
            let out = worker_sync(store, WorkerRequest::FnReader {
                action: "info".to_string(), base, token, params: Value::Null, timeout: 10,
            }, Duration::from_secs(20)).map_err(|e| format!("连接失败：{}", e))?;
            let ver = out.get("version").and_then(Value::as_str).unwrap_or("").trim().to_string();
            Ok(if ver.is_empty() { "连接成功".to_string() } else { format!("连接成功 · FnReader {}", ver) })
        }
        "bookorbit" => {
            let base = res_normalize_bookorbit(&pick("baseUrl", &saved.bo_base));
            if base.is_empty() { return Err("请先填写 BookOrbit 地址".to_string()); }
            let api_key = pick("apiKey", &saved.bo_key);
            if api_key.is_empty() { return Err("请先填写 API Key".to_string()); }
            let koreader_user = pick("koreaderUser", &saved.bo_user);
            let koreader_key = pick("koreaderKey", &saved.bo_pass);
            let out = worker_sync(store, WorkerRequest::BookOrbit {
                action: "info".to_string(), base, api_key, koreader_user, koreader_key, params: Value::Null, timeout: 10,
            }, Duration::from_secs(20)).map_err(|e| format!("连接失败：{}", e))?;
            let ver = out.get("version").and_then(Value::as_str).unwrap_or("").trim().to_string();
            Ok(if ver.is_empty() { "连接成功".to_string() } else { format!("连接成功 · BookOrbit {}", ver) })
        }
        _ => Err("未知服务".to_string()),
    }
}

fn handle_webview_bridge_api(store: &Store, method: &str, path: &str, body: &[u8]) -> Option<(u16, &'static str, Vec<u8>, bool)> {
    match (method, path) {
        ("GET", "/booksource/loginList") => Some(api_ok(Value::Array(bridge_login_list(store)))),
        ("POST", "/booksource/cookie") => {
            let Some(v) = json_body(body) else { return Some(api_err("参数格式错误")); };
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let cookie = v.get("cookie").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if url.is_empty() { return Some(api_err("缺少书源地址")); }
            let mut list = store.load_sources();
            let Some(pos) = list.iter().position(|s| source_url(s) == url) else {
                return Some(api_err("未找到书源，请检查书源地址"));
            };
            match set_source_header_cookie(&mut list[pos], &cookie) {
                Ok(count) => {
                    save_source_list(store, &list);
                    let mut r = api_ok(json!({ "cookieCount": count }));
                    r.3 = true;
                    Some(r)
                }
                Err(e) => Some(api_err(&e)),
            }
        }
        ("GET", "/webview/ping") => {
            touch_webview_heartbeat(store);
            cleanup_webview_queue(store);
            Some(api_ok(Value::Array(Vec::new())))
        }
        ("GET", "/webview/tasks") => {
            touch_webview_heartbeat(store);
            Some(api_ok(Value::Array(claim_webview_tasks(store))))
        }
        ("POST", "/webview/result") => {
            let Some(v) = json_body(body) else { return Some(api_err("参数格式错误")); };
            let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if id.is_empty() { return Some(api_err("缺少任务 id")); }
            let safe = safe_task_id(&id);
            let dir = store.cache_dir.join("webview-queue");
            if fs::create_dir_all(&dir).is_err() { return Some(api_err("创建任务目录失败")); }
            let tmp = dir.join(format!("{}.result.tmp", safe));
            let path = dir.join(format!("{}.result.json", safe));
            let bytes = serde_json::to_vec(&v).unwrap_or_default();
            if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, &path).is_ok() {
                let _ = fs::remove_file(dir.join(format!("{}.running", safe)));
                let _ = fs::remove_file(dir.join(format!("{}.task.json", safe)));
                Some(api_ok(Value::Null))
            } else {
                let _ = fs::remove_file(&tmp);
                Some(api_err("保存渲染结果失败"))
            }
        }
        _ => None,
    }
}

fn safe_task_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn touch_webview_heartbeat(store: &Store) {
    let _ = fs::create_dir_all(&store.cache_dir);
    let _ = fs::write(store.cache_dir.join("webview-heartbeat"), now_ms_u64().to_string());
}

fn cleanup_webview_queue(store: &Store) {
    let dir = store.cache_dir.join("webview-queue");
    let Ok(rd) = fs::read_dir(&dir) else { return; };
    let now = SystemTime::now();
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_file() { continue; }
        let stale = ent.metadata().ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| now.duration_since(t).ok())
            .map(|d| d.as_secs() > 15 * 60)
            .unwrap_or(false);
        if stale { let _ = fs::remove_file(&path); }
    }
}

fn claim_webview_tasks(store: &Store) -> Vec<Value> {
    cleanup_webview_queue(store);
    let dir = store.cache_dir.join("webview-queue");
    let Ok(rd) = fs::read_dir(&dir) else { return Vec::new(); };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !name.ends_with(".task.json") { continue; }
        let path = ent.path();
        let modified = ent.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        files.push((modified, path));
    }
    files.sort_by_key(|(t, _)| *t);
    let mut out = Vec::new();
    for (_, path) in files.into_iter().take(2) {
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else { continue; };
        let id = name.trim_end_matches(".task.json").to_string();
        let running = dir.join(format!("{}.running", id));
        if fs::rename(&path, &running).is_err() { continue; }
        let Ok(text) = fs::read_to_string(&running) else { let _ = fs::remove_file(&running); continue; };
        match serde_json::from_str::<Value>(&text) {
            Ok(mut v) => {
                let missing = v.get("id").and_then(|x| x.as_str()).map(|s| s.trim().is_empty()).unwrap_or(true);
                if missing {
                    if let Some(obj) = v.as_object_mut() { obj.insert("id".to_string(), json!(id)); }
                }
                out.push(v);
            }
            Err(_) => { let _ = fs::remove_file(&running); }
        }
    }
    out
}

fn bridge_string(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

fn header_cookie_value(src: &Value) -> Option<String> {
    match src.get("header")? {
        Value::String(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with("@js:") || trimmed.starts_with("<js>") { return None; }
            let parsed: Value = serde_json::from_str(trimmed).ok()?;
            let obj = parsed.as_object()?;
            obj.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
                .and_then(|(_, v)| v.as_str().map(str::trim).map(str::to_string))
                .filter(|s| !s.is_empty())
        }
        Value::Object(obj) => obj.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
            .and_then(|(_, v)| v.as_str().map(str::trim).map(str::to_string))
            .filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn cookie_pair_count(cookie: &str) -> usize {
    cookie.split(';').filter(|p| {
        let t = p.trim();
        !t.is_empty() && t.contains('=')
    }).count()
}

fn set_source_header_cookie(src: &mut Value, cookie: &str) -> Result<usize, String> {
    let Some(src_obj) = src.as_object_mut() else { return Err("书源格式错误".to_string()); };
    let mut obj = match src_obj.get("header") {
        None | Some(Value::Null) => serde_json::Map::new(),
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() { serde_json::Map::new() }
            else if trimmed.starts_with("@js:") || trimmed.starts_with("<js>") {
                return Err("该书源使用脚本请求头，无法写入 Cookie".to_string());
            } else {
                let parsed: Value = serde_json::from_str(trimmed)
                    .map_err(|_| "该书源请求头不是 JSON 格式，无法写入 Cookie".to_string())?;
                parsed.as_object().cloned()
                    .ok_or_else(|| "该书源请求头不是 JSON 对象，无法写入 Cookie".to_string())?
            }
        }
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err("该书源请求头格式不支持写入 Cookie".to_string()),
    };
    let existing: Vec<String> = obj.keys().filter(|k| k.eq_ignore_ascii_case("cookie")).cloned().collect();
    if cookie.is_empty() {
        for k in existing { obj.remove(&k); }
        if obj.is_empty() {
            src_obj.insert("header".to_string(), Value::String(String::new()));
        } else {
            src_obj.insert("header".to_string(), Value::String(serde_json::to_string(&Value::Object(obj)).unwrap_or_default()));
        }
        return Ok(0);
    }
    let mut first = true;
    for k in existing {
        if first {
            obj.insert(k, Value::String(cookie.to_string()));
            first = false;
        } else {
            obj.remove(&k);
        }
    }
    if first {
        obj.insert("Cookie".to_string(), Value::String(cookie.to_string()));
    }
    let header_text = serde_json::to_string(&Value::Object(obj)).map_err(|e| format!("保存请求头失败：{}", e))?;
    src_obj.insert("header".to_string(), Value::String(header_text));
    Ok(cookie_pair_count(cookie))
}

fn bridge_login_list(store: &Store) -> Vec<Value> {
    let sources = store.load_sources();
    let mut items: Vec<(u8, Value)> = Vec::new();
    for src in sources {
        let url = source_url(&src);
        if url.is_empty() { continue; }
        let name = source_name(&src);
        let group = bridge_string(&src, "group");
        let login_url = bridge_string(&src, "loginUrl");
        let login_ui_raw = src.get("loginUi");
        let has_login_ui = match login_ui_raw {
            Some(Value::String(s)) => !s.trim().is_empty(),
            Some(Value::Bool(b)) => *b,
            Some(Value::Array(a)) => !a.is_empty(),
            _ => false,
        };
        let login_check = bridge_string(&src, "loginCheckJs");
        let login_kind = if has_login_ui {
            "ui"
        } else if login_url.starts_with("http://") || login_url.starts_with("https://") {
            "url"
        } else if !login_url.is_empty() || !login_check.is_empty() {
            "script"
        } else {
            "none"
        };
        let cookie = header_cookie_value(&src).unwrap_or_default();
        let count = cookie_pair_count(&cookie);
        let has_cookie = count > 0;
        let rank = if login_kind != "none" { 0 } else if has_cookie { 1 } else { 2 };
        items.push((rank, json!({
            "url": url,
            "name": name,
            "group": group,
            "loginUrl": login_url,
            "loginKind": login_kind,
            "hasCookie": has_cookie,
            "cookieCount": count,
        })));
    }
    items.sort_by_key(|(rank, _)| *rank);
    items.into_iter().map(|(_, v)| v).collect()
}

fn handle_api(store: &Store, method: &str, path: &str, query: &HashMap<String, String>,
              headers: &HashMap<String, String>, body: &[u8], write_fd: RawFd, dirty: &Arc<AtomicBool>, res_dirty: &Arc<AtomicBool>, net_dirty: &Arc<AtomicBool>) -> Option<(u16, &'static str, Vec<u8>, bool)> {
    if let Some(ans) = crate::feedback::handle_api(store, method, path, query, headers, body, write_fd, dirty) {
        return Some(ans);
    }
    if let Some(ans) = handle_webview_bridge_api(store, method, path, body) {
        return Some(ans);
    }
    match (method, path) {
        ("GET", "/api/input") => return Some(handle_remote_input_get(query)),
        ("POST", "/api/input/apply") => return Some(handle_remote_input_apply(body, write_fd)),
        _ => {}
    }
    let q = |k: &str| query.get(k).map(|s| s.as_str()).unwrap_or("");
    match (method, path) {
        ("GET", "/getBookSources") => {
            Some(api_ok(Value::Array(store.load_sources())))
        }
        ("GET", "/getBookSource") => {
            let url = q("url");
            match store.load_sources().into_iter().find(|s| source_url(s) == url) {
                Some(s) => Some(api_ok(s)),
                None => Some(api_err("未找到源，请检查书源地址")),
            }
        }
        ("POST", "/saveBookSource") => {
            let Some(v) = json_body(body) else { return Some(api_err("转换源失败")); };
            if source_name(&v).is_empty() || source_url(&v).is_empty() { return Some(api_err("源名称和URL不能为空")); }
            let mut list = store.load_sources();
            if let Some(pos) = list.iter().position(|s| source_url(s) == source_url(&v)) { list[pos] = v; } else { list.push(v); }
            save_source_list(store, &list);
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("POST", "/saveBookSources") => {
            let Some(v) = json_body(body) else { return Some(api_err("转换源失败")); };
            let arr = match v { Value::Array(a) => a, _ => vec![v] };
            let mut list = store.load_sources();
            let mut saved: Vec<Value> = Vec::new();
            for src in arr {
                if source_name(&src).is_empty() || source_url(&src).is_empty() { continue; }
                if let Some(pos) = list.iter().position(|s| source_url(s) == source_url(&src)) { list[pos] = src.clone(); } else { list.push(src.clone()); }
                saved.push(src);
            }
            if saved.is_empty() { return Some(api_err("转换源失败")); }
            save_source_list(store, &list);
            let mut r = api_ok(Value::Array(saved)); r.3 = true; Some(r)
        }
        ("POST", "/deleteBookSources") => {
            let Some(v) = json_body(body) else { return Some(api_err("数据格式错误")); };
            let arr = match v { Value::Array(a) => a, _ => vec![v] };
            let mut urls: Vec<String> = Vec::new();
            for item in arr {
                match item {
                    Value::String(s) => urls.push(s),
                    _ => { let u = source_url(&item); if !u.is_empty() { urls.push(u); } }
                }
            }
            let mut list = store.load_sources();
            list.retain(|s| !urls.iter().any(|u| u == &source_url(s)));
            save_source_list(store, &list);
            let mut r = api_ok(json!("已执行")); r.3 = true; Some(r)
        }
        ("POST", "/importBookSourcesFromUrl") => {
            let url = q("url").trim().to_string();
            if !url.starts_with("http://") && !url.starts_with("https://") { return Some(api_err("地址需以 http:// 或 https:// 开头")); }
            let text = match worker_sync(store, WorkerRequest::HttpGet { url: url.clone(), timeout: 20 }, Duration::from_secs(25)) {
                Ok(v) => v.as_str().unwrap_or("").to_string(),
                Err(e) => return Some(api_err(&format!("下载失败：{}", e))),
            };
            let parsed: Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
                Ok(v) => v, Err(e) => return Some(api_err(&format!("解析失败：{}", e))),
            };
            let arr = match parsed { Value::Array(a) => a, Value::Object(_) => vec![parsed], _ => return Some(api_err("内容不是 JSON 对象或数组")) };
            let mut list = store.load_sources();
            let mut saved: Vec<Value> = Vec::new();
            for mut src in arr {
                normalize_bool_fields(&mut src);
                if source_name(&src).is_empty() || source_url(&src).is_empty() { continue; }
                if let Some(pos) = list.iter().position(|s| source_url(s) == source_url(&src)) { list[pos] = src.clone(); } else { list.push(src.clone()); }
                saved.push(src);
            }
            if saved.is_empty() { return Some(api_err("未解析到任何书源")); }
            save_source_list(store, &list);
            let mut r = api_ok(Value::Array(saved)); r.3 = true; Some(r)
        }
        ("POST", "/booksource/test") => {
            let (fields, _) = body_fields(headers, body);
            let url = fields.get("url").map(|s| s.as_str()).unwrap_or(q("url"));
            let key = fields.get("key").map(|s| s.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or("我的");
            let src = match store.load_sources().into_iter().find(|s| source_url(s) == url) {
                Some(s) => s, None => return Some(api_err("未找到该书源")),
            };
            let start = Instant::now();
            match worker_sync(store, WorkerRequest::Search { source: src.clone(), key: key.to_string(), page: 1 }, Duration::from_secs(30)) {
                Ok(v) => {
                    let arr = v.as_array().cloned().unwrap_or_default();
                    let books: Vec<Value> = arr.iter().take(20).map(|b| json!({
                        "name": b.get("name").cloned().unwrap_or(json!("")),
                        "author": b.get("author").cloned().unwrap_or(json!("")),
                        "bookUrl": b.get("bookUrl").cloned().unwrap_or(json!("")),
                        "latest": b.get("lastChapter").or_else(|| b.get("latestChapterTitle")).cloned().unwrap_or(json!("")),
                        "kind": b.get("kind").cloned().unwrap_or(json!("")),
                        "intro": b.get("intro").and_then(|x| x.as_str()).unwrap_or("").chars().take(120).collect::<String>(),
                    })).collect();
                    Some(api_ok(json!({"key": key, "cost": start.elapsed().as_millis() as u64, "count": arr.len(), "books": books})))
                }
                Err(e) => Some(api_err(&format!("测试失败（{}ms）：{}", start.elapsed().as_millis(), e))),
            }
        }
        ("GET", "/exploreList") => {
            let only = q("url");
            let sources = store.load_sources();
            let mut out: Vec<Value> = Vec::new();
            for s in sources {
                if !source_enabled(&s) { continue; }
                if !only.is_empty() && source_url(&s) != only { continue; }
                let raw = s.get("exploreUrl").and_then(|x| x.as_str()).unwrap_or("").trim();
                if raw.is_empty() { continue; }
                if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(raw) {
                    for item in arr {
                        let title = item.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let url = item.get("url").and_then(|x| x.as_str()).unwrap_or("").trim();
                        if title.is_empty() || url.is_empty() { continue; }
                        out.push(json!({"sourceName": source_name(&s), "sourceUrl": source_url(&s), "title": title, "url": url}));
                    }
                }
            }
            if out.is_empty() { Some(api_err("没有可用的发现分类，请先给书源配置发现地址")) } else { Some(api_ok(Value::Array(out))) }
        }
        ("GET", "/exploreBooks") => {
            let src_url = q("source");
            let url = q("url");
            let page: i32 = q("page").parse().unwrap_or(1).clamp(1, 999);
            if src_url.is_empty() || url.is_empty() { return Some(api_err("参数source/url不能为空")); }
            let src = match store.load_sources().into_iter().find(|s| source_url(s) == src_url) {
                Some(s) => s, None => return Some(api_err("未找到书源")),
            };
            match worker_sync(store, WorkerRequest::Explore { source: src.clone(), url_rule: url.to_string(), page }, Duration::from_secs(35)) {
                Ok(v) => {
                    let arr = v.as_array().cloned().unwrap_or_default();
                    if arr.is_empty() { return Some(api_err("这个分类没有解析到书籍")); }
                    let sname = source_name(&src);
                    let base = source_url(&src);
                    let items: Vec<Value> = arr.iter().map(|b| {
                        let bu = b.get("bookUrl").and_then(|x| x.as_str()).unwrap_or("");
                        let full = if bu.starts_with("http") { bu.to_string() }
                            else if base.starts_with("http") { format!("{}/{}", base.trim_end_matches('/'), bu.trim_start_matches('/')) }
                            else { bu.to_string() };
                        json!({
                            "name": b.get("name").cloned().unwrap_or(json!("")),
                            "author": b.get("author").cloned().unwrap_or(json!("")),
                            "bookUrl": full,
                            "origin": base,
                            "originName": sname,
                            "intro": b.get("intro").cloned().unwrap_or(json!("")),
                            "coverUrl": b.get("coverUrl").cloned().unwrap_or(json!("")),
                            "kind": b.get("kind").cloned().unwrap_or(json!("")),
                            "wordCount": b.get("wordCount").cloned().unwrap_or(json!("")),
                        })
                    }).collect();
                    Some(api_ok(Value::Array(items)))
                }
                Err(e) => Some(api_err(&format!("解析失败：{}", e))),
            }
        }
        ("GET", "/bookshelf/list") => {
            let lib = store.load_library();
            Some(api_ok(Value::Array(lib.iter().map(|b| book_summary(store, b)).collect())))
        }
        ("GET", "/bookshelf/categories") => {
            let cfg = store.load_config();
            let lib = store.load_library();
            Some(api_ok(Value::Array(merged_categories(&cfg, &lib).into_iter().map(Value::String).collect())))
        }
        ("POST", "/bookshelf/category/add") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let raw = v.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let name = match check_category_name(raw) { Ok(n) => n, Err(e) => return Some(api_err(&e)) };
            let mut cfg = store.load_config();
            let lib = store.load_library();
            if merged_categories(&cfg, &lib).iter().any(|c| c == &name) {
                return Some(api_err(&format!("分类「{}」已存在", name)));
            }
            cfg.lib_categories.push(name.clone());
            store.save_config_now(&cfg);
            let mut r = api_ok(json!({"name": name})); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/category/rename") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let old = v.get("old").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let raw_new = v.get("new").and_then(|x| x.as_str()).unwrap_or("");
            let new_name = match check_category_name(raw_new) { Ok(n) => n, Err(e) => return Some(api_err(&e)) };
            if old.is_empty() { return Some(api_err("分类不存在")); }
            let mut cfg = store.load_config();
            let mut lib = store.load_library();
            let cats = merged_categories(&cfg, &lib);
            if !cats.iter().any(|c| c == &old) { return Some(api_err("分类不存在")); }
            if old == new_name { return Some(api_ok(json!({"renamed": 0}))); }
            if cats.iter().any(|c| c == &new_name) {
                return Some(api_err(&format!("分类「{}」已存在", new_name)));
            }
            if let Some(slot) = cfg.lib_categories.iter_mut().find(|c| c.trim() == old) {
                *slot = new_name.clone();
            } else {
                cfg.lib_categories.push(new_name.clone());
            }
            store.save_config_now(&cfg);
            let mut moved = 0usize;
            for b in lib.iter_mut() {
                if b.category.trim() == old {
                    b.category = new_name.clone();
                    b.category_manual = true;
                    moved += 1;
                }
            }
            if moved > 0 { save_library(store, &lib); }
            let mut r = api_ok(json!({"renamed": moved})); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/category/remove") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if name.is_empty() { return Some(api_err("分类不存在")); }
            let mut cfg = store.load_config();
            let mut lib = store.load_library();
            let cats = merged_categories(&cfg, &lib);
            if !cats.iter().any(|c| c == &name) { return Some(api_err("分类不存在")); }
            let before = cfg.lib_categories.len();
            cfg.lib_categories.retain(|c| c.trim() != name);
            if cfg.lib_categories.len() != before { store.save_config_now(&cfg); }
            let mut moved = 0usize;
            for b in lib.iter_mut() {
                if b.category.trim() == name {
                    b.category.clear();
                    b.category_manual = true;
                    moved += 1;
                }
            }
            if moved > 0 { save_library(store, &lib); }
            let mut r = api_ok(json!({"removed": true, "moved": moved})); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/category/move") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let dir = v.get("dir").and_then(|x| x.as_i64()).unwrap_or(0);
            if dir != -1 && dir != 1 { return Some(api_err("参数错误")); }
            let mut cfg = store.load_config();
            let lib = store.load_library();
            let mut cats = merged_categories(&cfg, &lib);
            let Some(idx) = cats.iter().position(|c| c == &name) else { return Some(api_err("分类不存在")); };
            let ni = idx as i64 + dir;
            if ni < 0 || ni as usize >= cats.len() {
                return Some(api_ok(Value::Array(cats.into_iter().map(Value::String).collect())));
            }
            cats.swap(idx, ni as usize);
            cfg.lib_categories = cats.clone();
            store.save_config_now(&cfg);
            let mut r = api_ok(Value::Array(cats.into_iter().map(Value::String).collect())); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/category/assign") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let urls: Vec<String> = match v.get("urls") {
                Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
                Some(Value::String(s)) => vec![s.clone()],
                _ => Vec::new(),
            };
            if urls.is_empty() { return Some(api_err("请指定书籍")); }
            let raw_cat = v.get("category").and_then(|x| x.as_str()).unwrap_or("");
            let category = if raw_cat.trim().is_empty() { String::new() } else {
                match check_category_name(raw_cat) { Ok(n) => n, Err(e) => return Some(api_err(&e)) }
            };
            let mut cfg = store.load_config();
            let mut lib = store.load_library();
            if !category.is_empty() {
                let cats = merged_categories(&cfg, &lib);
                if !cats.iter().any(|c| c == &category) {
                    cfg.lib_categories.push(category.clone());
                    store.save_config_now(&cfg);
                }
            }
            let mut moved = 0usize;
            for b in lib.iter_mut() {
                if urls.iter().any(|u| book_matches_url(b, u)) {
                    if b.category != category || !b.category_manual {
                        b.category = category.clone();
                        b.category_manual = true;
                        moved += 1;
                    }
                }
            }
            if moved > 0 { save_library(store, &lib); }
            let mut r = api_ok(json!({"updated": moved, "category": category})); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/book/rename") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let author = v.get("author").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if url.is_empty() { return Some(api_err("未找到书籍")); }
            if name.is_empty() { return Some(api_err("书名不能为空")); }
            if name.chars().count() > 120 { return Some(api_err("书名过长")); }
            if author.chars().count() > 60 { return Some(api_err("作者名过长")); }
            let mut lib = store.load_library();
            let Some(b) = lib.iter_mut().find(|b| book_matches_url(b, &url)) else { return Some(api_err("未找到书籍")); };
            if b.title == name && b.author == author {
                return Some(api_ok(json!({"name": name, "author": author})));
            }
            b.title = name.clone();
            b.author = author.clone();
            save_library(store, &lib);
            let mut r = api_ok(json!({"name": name, "author": author})); r.3 = true; Some(r)
        }
        ("GET", "/getBookshelf") => {
            let lib = store.load_library();
            let items: Vec<Value> = lib.iter().map(|b| json!({
                "name": b.title, "author": b.author, "bookUrl": book_key(b), "origin": b.source_url,
                "originName": b.source_url, "coverUrl": b.cover_url, "intro": b.intro,
                "durChapterIndex": b.progress.chapter, "durChapterPos": b.progress.char_offset,
                "latestChapterTitle": b.latest_chapter, "totalChapterNum": b.chapter_count,
            })).collect();
            Some(api_ok(Value::Array(items)))
        }
        ("GET", "/bookshelf/addByUrl") => {
            match add_book_by_url(store, q("url"), None) {
                Ok(mut v) => { let mut r = api_ok(v.take()); r.3 = true; Some(r) }
                Err(e) => Some(api_err(&e)),
            }
        }
        ("GET", "/bookshelf/addFromSearch") => {
            let url = q("url"); let origin = q("origin");
            match add_book_by_url(store, url, if origin.is_empty() { None } else { Some(origin) }) {
                Ok(v) => { let existed = v.get("existed").and_then(|x| x.as_bool()).unwrap_or(false); let name = v.get("name").cloned().unwrap_or(json!("")); let mut r = api_ok(json!({"existed": existed, "name": name})); r.3 = true; Some(r) }
                Err(e) => Some(api_err(&e)),
            }
        }
        ("GET", "/bookshelf/search") => {
            let key = q("key").trim().to_string();
            if key.is_empty() { return Some(api_err("请填写搜索关键词")); }
            let sources: Vec<Value> = store.load_sources().into_iter().filter(source_enabled).collect();
            if sources.is_empty() { return Some(api_err("没有启用的书源")); }
            let threads = store.load_config().search_threads.clamp(1, 16);
            match worker_sync(store, WorkerRequest::SearchAll { key: key.clone(), sources, threads }, Duration::from_secs(80)) {
                Ok(v) => {
                    let hits = v.get("hits").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                    let lib = store.load_library();
                    let mut out: Vec<Value> = Vec::new();
                    for h in hits {
                        let b = h.get("book").cloned().unwrap_or(Value::Null);
                        let bu = b.get("bookUrl").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let origin = h.get("source_url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let origin_name = h.get("source_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let existed = lib.iter().any(|x| !x.book_url.is_empty() && strip_tag_suffix(&x.book_url) == strip_tag_suffix(&bu));
                        out.push(json!({
                            "name": b.get("name").cloned().unwrap_or(json!("")),
                            "author": b.get("author").cloned().unwrap_or(json!("")),
                            "bookUrl": bu,
                            "origin": origin,
                            "originName": origin_name,
                            "kind": b.get("kind").cloned().unwrap_or(json!("")),
                            "intro": b.get("intro").cloned().unwrap_or(json!("")),
                            "latestChapterTitle": b.get("lastChapter").cloned().unwrap_or(json!("")),
                            "coverUrl": b.get("coverUrl").cloned().unwrap_or(json!("")),
                            "existed": existed,
                        }));
                    }
                    if out.is_empty() { Some(api_err("没有搜索到结果")) } else { Some(api_ok(Value::Array(out))) }
                }
                Err(e) => Some(api_err(&format!("搜索失败：{}", e))),
            }
        }
        ("POST", "/bookshelf/delete") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对，应为 URL 数组")); };
            let keys: Vec<String> = match v {
                Value::Array(a) => a.into_iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
                _ => Vec::new(),
            };
            let mut lib = store.load_library();
            let before = lib.len();
            let mut removed_ids: Vec<String> = Vec::new();
            lib.retain(|b| {
                let hit = keys.iter().any(|k| {
                    let k2 = strip_tag_suffix(k);
                    b.id == k2 || book_key(b) == k2 || (!b.book_url.is_empty() && strip_tag_suffix(&b.book_url) == k2)
                        || (!b.source_path.is_empty() && b.source_path == k2)
                });
                if hit { removed_ids.push(b.id.clone()); !hit } else { true }
            });
            for id in &removed_ids { let _ = fs::remove_dir_all(store.cache_dir.join("books").join(id)); }
            let deleted = before - lib.len();
            save_library(store, &lib);
            let mut r = api_ok(json!({"deleted": deleted})); r.3 = true; Some(r)
        }
        ("POST", "/bookshelf/progress") => {
            let val = json_body(body).unwrap_or(Value::Null);
            let url = val.get("url").and_then(|x| x.as_str()).or_else(|| query.get("url").map(|s| s.as_str())).unwrap_or("").to_string();
            let index = val.get("index").and_then(|x| x.as_i64()).unwrap_or(0).max(0) as usize;
            let pos = val.get("pos").and_then(|x| x.as_i64()).unwrap_or(0).max(0) as usize;
            let mut lib = store.load_library();
            let mut changed = false;
            if let Some(b) = lib.iter_mut().find(|b| book_key(b) == url || b.id == url || (!b.book_url.is_empty() && b.book_url == url)) {
                if b.progress.chapter != index || b.progress.char_offset != pos {
                    b.progress.chapter = index; b.progress.char_offset = pos; b.last_read = now_ts();
                    changed = true;
                }
            }
            if changed { save_library(store, &lib); }
            let mut r = api_ok(json!(if changed { "已回传" } else { "无变化" }));
            r.3 = changed;
            Some(r)
        }
        ("POST", "/saveBookProgress") => {
            let val = json_body(body).unwrap_or(Value::Null);
            let name = val.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let author = val.get("author").and_then(|x| x.as_str()).unwrap_or("");
            let idx = val.get("durChapterIndex").and_then(|x| x.as_i64()).unwrap_or(0).max(0) as usize;
            let pos = val.get("durChapterPos").and_then(|x| x.as_i64()).unwrap_or(0).max(0) as usize;
            let mut lib = store.load_library();
            if let Some(b) = lib.iter_mut().find(|b| b.title == name && (author.is_empty() || b.author == author)) {
                b.progress.chapter = idx; b.progress.char_offset = pos;
                save_library(store, &lib);
            }
            Some(api_ok(json!("")))
        }
        ("POST", "/saveBook") => {
            let _ = json_body(body);
            Some(api_ok(json!("")))
        }
        ("POST", "/deleteBook") => {
            let val = json_body(body).unwrap_or(Value::Null);
            let key = val.get("bookUrl").and_then(|x| x.as_str()).or_else(|| val.get("url").and_then(|x| x.as_str())).unwrap_or("");
            let lib = store.load_library();
            if let Some(b) = find_book(&lib, key) {
                let mut lib2 = lib;
                lib2.retain(|x| x.id != b.id);
                let _ = fs::remove_dir_all(store.cache_dir.join("books").join(&b.id));
                save_library(store, &lib2);
            }
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("GET", "/bookshelf/cacheDetail") => {
            let key = q("url");
            match offline_chapters(store, key) {
                Some((b, chs)) => {
                    let items: Vec<Value> = chs.iter().enumerate().map(|(i, c)| json!({
                        "index": i, "title": c.title, "isVolume": false, "cached": c.text.trim().is_empty() == false,
                    })).collect();
                    Some(api_ok(json!({
                        "name": b.title, "author": b.author, "coverUrl": b.cover_url,
                        "durChapterIndex": b.progress.chapter, "durChapterPos": b.progress.char_offset,
                        "total": chs.len(),
                        "cache": {"isRun": false, "summary": "", "remaining": 0, "wait": 0, "onDownload": 0, "success": 0},
                        "chapters": items,
                    })))
                }
                None => Some(api_err("书不在书架上")),
            }
        }
        ("GET", "/bookshelf/cacheStatus") => {
            Some(api_ok(json!({"isRun": false, "summary": "", "remaining": 0, "wait": 0, "onDownload": 0, "success": 0})))
        }
        ("POST", "/bookshelf/cache") => Some(api_err("原生版暂不支持后台整本缓存，可直接打开章节按需读取")),
        ("POST", "/bookshelf/cacheStop") => Some(api_ok(json!("已停止缓存"))),
        ("GET", "/getChapterList") => {
            let key = q("url");
            match offline_chapters(store, key) {
                Some((_, chs)) if !chs.is_empty() => {
                    let items: Vec<Value> = chs.iter().enumerate().map(|(i, c)| chapter_json(c, i, key)).collect();
                    Some(api_ok(Value::Array(items)))
                }
                Some((b, _)) if b.is_online => match refresh_toc(store, key) {
                    Ok((_, chs)) => {
                        let items: Vec<Value> = chs.iter().enumerate().map(|(i, c)| chapter_json(c, i, key)).collect();
                        Some(api_ok(Value::Array(items)))
                    }
                    Err(e) => Some(api_err(&e)),
                },
                Some(_) => Some(api_err("书籍内容为空")),
                None => Some(api_err("未找到")),
            }
        }
        ("GET", "/refreshToc") => {
            let key = q("url");
            match refresh_toc(store, key) {
                Ok((_, chs)) => {
                    let items: Vec<Value> = chs.iter().enumerate().map(|(i, c)| chapter_json(c, i, key)).collect();
                    let mut r = api_ok(Value::Array(items)); r.3 = true; Some(r)
                }
                Err(e) => Some(api_err(&e)),
            }
        }
        ("GET", "/getBookContent") => {
            let key = q("url");
            let index: usize = match q("index").parse() { Ok(v) => v, Err(_) => return Some(api_err("参数index不能为空, 请指定目录序号")) };
            match chapter_content(store, key, index) {
                Ok(text) => Some(api_ok(json!(strip_image_markers(&text)))),
                Err(e) => Some(api_err(&e)),
            }
        }
        ("GET", "/cover") => Some(api_cover(store, q("path"))),
        ("GET", "/image") => {
            let path = if !q("path").is_empty() { q("path") } else { q("url") };
            let bytes = if path.starts_with("http://") || path.starts_with("https://") {
                fetch_remote_image(store, path, query.get("referer").map(|s| s.as_str())).ok()
            } else { read_cached_cover(store, path) };
            match bytes {
                Some(b) if !b.is_empty() => Some((200, mime_of(&b), b, false)),
                _ => Some((404, "text/plain; charset=utf-8", b"image not found".to_vec(), false)),
            }
        }
        ("GET", "/getReadConfig") => {
            let p = store.dir.join("web_read_config.json");
            match fs::read_to_string(&p) {
                Ok(s) if !s.trim().is_empty() => Some(api_ok(json!(s))),
                _ => Some(api_err("没有配置")),
            }
        }
        ("POST", "/saveReadConfig") => {
            let s = String::from_utf8_lossy(body).to_string();
            let _ = fs::write(store.dir.join("web_read_config.json"), s);
            Some(api_ok(json!("")))
        }
        ("GET", "/getReplaceRules") => {
            let s = serde_json::to_string(&store.load_replace_rules()).unwrap_or_else(|_| "[]".to_string());
            Some(api_ok(json!(s)))
        }
        ("POST", "/saveReplaceRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let mut vals = replace_rules_json(store);
            let key = v.get("pattern").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if let Some(pos) = vals.iter().position(|r| r.get("pattern").and_then(|x| x.as_str()).unwrap_or("") == key && r.get("name").and_then(|x| x.as_str()).unwrap_or("") == name) {
                vals[pos] = v;
            } else { vals.push(v); }
            save_rule_list(store, vals);
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("POST", "/deleteReplaceRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let key = v.get("pattern").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let mut vals = replace_rules_json(store);
            vals.retain(|r| !(r.get("pattern").and_then(|x| x.as_str()).unwrap_or("") == key && r.get("name").and_then(|x| x.as_str()).unwrap_or("") == name));
            save_rule_list(store, vals);
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("POST", "/testReplaceRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let rule = v.get("rule").cloned().unwrap_or(Value::Null);
            let rule = if let Some(s) = rule.as_str() { serde_json::from_str::<Value>(s).unwrap_or(Value::Null) } else { rule };
            let pattern = rule.get("pattern").and_then(|x| x.as_str()).unwrap_or("");
            if pattern.is_empty() { return Some(api_err("替换规则不能为空")); }
            let replacement = rule.get("replacement").and_then(|x| x.as_str()).unwrap_or("");
            let is_regex = rule.get("isRegex").and_then(|x| x.as_bool()).unwrap_or(false);
            let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("");
            let content = if is_regex {
                match regex::Regex::new(pattern) {
                    Ok(re) => re.replace_all(text, replacement).into_owned(),
                    Err(e) => return Some(api_err(&format!("正则错误: {}", e))),
                }
            } else { text.replace(pattern, replacement) };
            Some(api_ok(json!(content)))
        }
        ("GET", "/getHighlightRules") => {
            let s = serde_json::to_string(&store.load_highlight_rules()).unwrap_or_else(|_| "[]".to_string());
            Some(api_ok(json!(s)))
        }
        ("POST", "/saveHighlightRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let mut rule: HighlightRule = match serde_json::from_value(v) { Ok(r) => r, Err(e) => return Some(api_err(&format!("规则格式不对：{}", e))) };
            if rule.pattern.trim().is_empty() { return Some(api_err("匹配内容不能为空")); }
            if rule.style.trim().is_empty() { rule.style = "{}".to_string(); }
            let mut rules = store.load_highlight_rules();
            let pos = if !rule.uuid.trim().is_empty() { rules.iter().position(|r| r.uuid == rule.uuid) } else { None }
                .or_else(|| rules.iter().position(|r| r.name == rule.name && r.pattern == rule.pattern));
            if let Some(pos) = pos {
                if rule.uuid.trim().is_empty() { rule.uuid = rules[pos].uuid.clone(); }
                if rule.order == 0 { rule.order = rules[pos].order; }
                rules[pos] = rule;
            } else {
                if rule.uuid.trim().is_empty() {
                    rule.uuid = format!("{:016x}", fnv_hex(&format!("{}|{}", rule.name, rule.pattern)));
                }
                if rule.order == 0 { rule.order = rules.iter().map(|r| r.order).max().unwrap_or(0) + 1; }
                rules.push(rule);
            }
            rules.sort_by_key(|r| r.order);
            store.save_highlight_rules(&rules);
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("POST", "/deleteHighlightRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let uuid = v.get("uuid").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let pattern = v.get("pattern").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let mut rules = store.load_highlight_rules();
            let before = rules.len();
            rules.retain(|r| !((!uuid.is_empty() && r.uuid == uuid) || (uuid.is_empty() && r.name == name && r.pattern == pattern)));
            if rules.len() == before { return Some(api_err("未找到该高亮规则")); }
            store.save_highlight_rules(&rules);
            let mut r = api_ok(json!("")); r.3 = true; Some(r)
        }
        ("POST", "/importHighlightRules") => {
            let raw = import_payload(headers, body);
            let incoming = crate::highlight::parse_rules_json(&raw);
            if incoming.is_empty() { return Some(api_err("没有解析到高亮规则")); }
            let mut rules = store.load_highlight_rules();
            let mut added = 0usize; let mut updated = 0usize;
            for mut rule in incoming {
                let pos = rules.iter().position(|r| (!rule.uuid.trim().is_empty() && r.uuid == rule.uuid) || (r.name == rule.name && r.pattern == rule.pattern));
                if let Some(pos) = pos {
                    if rule.uuid.trim().is_empty() { rule.uuid = rules[pos].uuid.clone(); }
                    if rule.order == 0 { rule.order = rules[pos].order; }
                    rules[pos] = rule; updated += 1;
                } else {
                    if rule.uuid.trim().is_empty() { rule.uuid = format!("{:016x}", fnv_hex(&format!("{}|{}", rule.name, rule.pattern))); }
                    if rule.order == 0 { rule.order = rules.iter().map(|r| r.order).max().unwrap_or(0) + 1; }
                    rules.push(rule); added += 1;
                }
            }
            rules.sort_by_key(|r| r.order);
            store.save_highlight_rules(&rules);
            let mut r = api_ok(json!(format!("高亮规则：新增 {}，更新 {}（共 {} 条）", added, updated, rules.len()))); r.3 = true; Some(r)
        }
        ("POST", "/testHighlightRule") => {
            let Some(v) = json_body(body) else { return Some(api_err("格式不对")); };
            let rule_val = v.get("rule").cloned().unwrap_or(Value::Null);
            let rule_val = if let Some(s) = rule_val.as_str() { serde_json::from_str::<Value>(s).unwrap_or(Value::Null) } else { rule_val };
            let mut rule: HighlightRule = match serde_json::from_value(rule_val) { Ok(r) => r, Err(e) => return Some(api_err(&format!("规则格式不对：{}", e))) };
            rule.is_enabled = true;
            let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("");
            let ranges = crate::highlight::compute_ranges(text, &[rule]);
            let chars: Vec<char> = text.chars().collect();
            let mut samples: Vec<String> = Vec::new();
            for rg in ranges.iter().take(20) {
                let s: String = chars[rg.start.min(chars.len())..rg.end.min(chars.len())].iter().collect();
                if !s.is_empty() { samples.push(s); }
            }
            Some(api_ok(json!({"count": ranges.len(), "samples": samples})))
        }
        ("POST", "/importReplaceRules") => {
            let raw = import_payload(headers, body);
            let v: Value = match serde_json::from_str(raw.trim().trim_start_matches('\u{feff}')) { Ok(v) => v, Err(e) => return Some(api_err(&format!("解析失败：{}", e))) };
            let items: Vec<Value> = match v { Value::Array(a) => a, Value::Object(o) => match o.get("rules") { Some(Value::Array(a)) => a.clone(), _ => vec![Value::Object(o)] }, _ => Vec::new() };
            let mut vals = replace_rules_json(store);
            let mut added = 0usize; let mut updated = 0usize;
            for it in items {
                if it.get("bookSourceName").is_some() || it.get("bookSourceUrl").is_some() { continue; }
                if it.get("style").is_some() && it.get("replacement").is_none() { continue; }
                let pattern = it.get("pattern").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if pattern.is_empty() { continue; }
                let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("未命名规则").to_string();
                let mut rule = json!({
                    "name": name, "group": it.get("group").and_then(|x| x.as_str()).unwrap_or(""),
                    "pattern": pattern, "replacement": it.get("replacement").and_then(|x| x.as_str()).unwrap_or(""),
                    "isRegex": it.get("isRegex").and_then(|x| x.as_bool()).unwrap_or(false),
                    "isEnabled": it.get("isEnabled").and_then(|x| x.as_bool()).unwrap_or(true),
                    "order": it.get("order").and_then(|x| x.as_i64()).unwrap_or(0),
                });
                let pos = vals.iter().position(|r| r.get("pattern").and_then(|x| x.as_str()).unwrap_or("") == pattern && r.get("name").and_then(|x| x.as_str()).unwrap_or("") == rule["name"].as_str().unwrap_or(""));
                if let Some(pos) = pos {
                    if rule["order"].as_i64().unwrap_or(0) == 0 { rule["order"] = vals[pos].get("order").cloned().unwrap_or(json!(0)); }
                    vals[pos] = rule; updated += 1;
                } else { vals.push(rule); added += 1; }
            }
            save_rule_list(store, vals);
            let total = store.load_replace_rules().len();
            let mut r = api_ok(json!(format!("替换规则：新增 {}，更新 {}（共 {} 条）", added, updated, total))); r.3 = true; Some(r)
        }
        // ---------- 在线资源（WebDAV / OPDS / 飞牛书库 / BookOrbit） ----------
        ("GET", "/resources/get") => Some(api_ok(resources_state(store))),
        ("POST", "/resources/save") => match resource_save(store, body, net_dirty) {
            Ok(()) => { res_dirty.store(true, Ordering::SeqCst); let mut r = api_ok(json!("已保存")); r.3 = true; Some(r) }
            Err(e) => Some(api_err(&e)),
        },
        ("POST", "/resources/test") => match resource_test(store, body) {
            Ok(msg) => Some(api_ok(json!(msg))),
            Err(e) => Some(api_err(&e)),
        },
        ("GET", "/file/list") => {
            let dir = match safe_dir(store, query.get("path").map(|s| s.as_str())) {
                Some(d) => d,
                None => return Some(api_err("目录不可访问")),
            };
            let mut entries: Vec<Value> = Vec::new();
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') { continue; }
                    let p = ent.path();
                    let meta = ent.metadata().ok();
                    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    let size = meta.as_ref().map(|m| if is_dir { 0 } else { m.len() }).unwrap_or(0);
                    entries.push(json!({"name": name, "path": p.display().to_string(), "isDir": is_dir, "size": size,
                        "isBook": !is_dir && is_book_name(&name), "isFont": !is_dir && is_font_name(&name)}));
                }
            }
            entries.sort_by(|a, b| {
                let ad = a.get("isDir").and_then(|x| x.as_bool()).unwrap_or(false);
                let bd = b.get("isDir").and_then(|x| x.as_bool()).unwrap_or(false);
                bd.cmp(&ad).then_with(|| a.get("name").and_then(|x| x.as_str()).unwrap_or("").to_ascii_lowercase().cmp(&b.get("name").and_then(|x| x.as_str()).unwrap_or("").to_ascii_lowercase()))
            });
            let roots: Vec<Value> = safe_roots(store).iter().map(|r| json!({"path": r.display().to_string(), "name": r.file_name().and_then(|s| s.to_str()).unwrap_or("/")})).collect();
            let parent = dir.parent().map(|p| p.display().to_string()).unwrap_or_default();
            Some(api_ok(json!({"path": dir.display().to_string(), "parent": parent, "fontDir": store.dir, "roots": roots, "entries": entries})))
        }
        ("POST", "/file/mkdir") => {
            let (fields, _) = body_fields(headers, body);
            let dir = match safe_dir(store, fields.get("path").map(|s| s.as_str()).or_else(|| query.get("path").map(|s| s.as_str()))) {
                Some(d) => d, None => return Some(api_err("目录不可访问")),
            };
            let name = fields.get("name").map(|s| s.trim()).unwrap_or("").to_string();
            if name.is_empty() || name.contains('/') || name == "." || name == ".." { return Some(api_err("文件夹名称不合法")); }
            let target = dir.join(&name);
            if target.exists() { return Some(api_err("同名文件夹已存在")); }
            match fs::create_dir_all(&target) {
                Ok(_) => Some(api_ok(json!(format!("已创建 {}", name)))),
                Err(e) => Some(api_err(&format!("创建失败：{}", e))),
            }
        }
        ("POST", "/file/delete") => {
            let (fields, _) = body_fields(headers, body);
            let raw_paths = fields.get("paths").cloned().or_else(|| query.get("paths").cloned()).unwrap_or_default();
            let paths: Vec<String> = serde_json::from_str(&raw_paths).unwrap_or_default();
            let mut ok = 0usize; let mut fail = 0usize;
            for p in paths {
                if let Some(f) = safe_child(store, &p) {
                    let r = if f.is_dir() { fs::remove_dir_all(&f) } else { fs::remove_file(&f) };
                    if r.is_ok() { ok += 1; } else { fail += 1; }
                } else { fail += 1; }
            }
            Some(api_ok(json!(format!("已删除 {} 项{}", ok, if fail > 0 { format!("，失败 {} 项", fail) } else { String::new() }))))
        }
        ("POST", "/file/paste") => {
            let (fields, _) = body_fields(headers, body);
            let dest = match safe_dir(store, fields.get("dest").map(|s| s.as_str()).or_else(|| query.get("dest").map(|s| s.as_str()))) {
                Some(d) => d, None => return Some(api_err("目标目录不可访问")),
            };
            let raw_paths = fields.get("paths").cloned().unwrap_or_default();
            let paths: Vec<String> = serde_json::from_str(&raw_paths).unwrap_or_default();
            let mode = fields.get("mode").map(|s| s.as_str()).unwrap_or("copy");
            let move_mode = mode == "move";
            let mut ok = 0usize; let mut fail = 0usize;
            for p in paths {
                let Some(src) = safe_child(store, &p) else { fail += 1; continue; };
                let name = src.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                let target = unique_target(&dest, name);
                let done = if src.is_dir() {
                    let r = copy_dir_recursive(&src, &target);
                    if r.is_ok() && move_mode { let _ = fs::remove_dir_all(&src); }
                    r.is_ok()
                } else if move_mode {
                    fs::rename(&src, &target).or_else(|_| fs::copy(&src, &target).map(|_| { let _ = fs::remove_file(&src); })).is_ok()
                } else { fs::copy(&src, &target).is_ok() };
                if done { ok += 1; } else { fail += 1; }
            }
            Some(api_ok(json!(format!("{}{} 项{}", if move_mode { "已移动 " } else { "已复制 " }, ok, if fail > 0 { format!("，失败 {} 项", fail) } else { String::new() }))))
        }
        ("POST", "/file/upload") => {
            let (fields, files) = body_fields(headers, body);
            let dir = match safe_dir(store, fields.get("path").map(|s| s.as_str())) {
                Some(d) => d, None => return Some(api_err("目录不可访问")),
            };
            let raw_name = fields.get("fileName").cloned().unwrap_or_default();
            let name = raw_name.rsplit('/').next().unwrap_or(&raw_name).rsplit('\\').next().unwrap_or(&raw_name).to_string();
            if name.is_empty() || name == "." || name == ".." { return Some(api_err("fileName 不能为空")); }
            let bytes = if let Some(b) = files.get("file") { b.clone() }
                else if let Some(s) = fields.get("fileData") {
                    let payload = s.split_once("base64,").map(|(_, p)| p).unwrap_or(s.as_str());
                    base64::engine::general_purpose::STANDARD.decode(payload).unwrap_or_default()
                } else { return Some(api_err("fileData 不能为空")); };
            if bytes.is_empty() { return Some(api_err("文件为空")); }
            let target = unique_target(&dir, &name);
            if let Err(e) = fs::write(&target, &bytes) { return Some(api_err(&format!("保存失败：{}", e))); }
            let mut msg = format!("已保存 {}（{} KB）", target.file_name().and_then(|s| s.to_str()).unwrap_or(&name), bytes.len() / 1024);
            let to_shelf = fields.get("toShelf").map(|s| s.as_str()).unwrap_or("true") != "false";
            if to_shelf && is_book_name(&name) {
                match store.import_path(&target) {
                    Ok(_) => { msg.push_str("，已加入书架"); let mut r = api_ok(json!(msg)); r.3 = true; return Some(r); }
                    Err(e) => msg.push_str(&format!("，加入书架失败：{}", e)),
                }
            }
            Some(api_ok(json!(msg)))
        }
        ("POST", "/file/setFontDir") => {
            let dir = match safe_dir(store, query.get("path").map(|s| s.as_str())) {
                Some(d) => d, None => return Some(api_err("目录不可访问")),
            };
            let _ = fs::write(store.dir.join("font_dir.txt"), dir.display().to_string());
            Some(api_ok(json!(format!("字体目录已设为 {}", dir.display()))))
        }
        _ => None,
    }
}

fn normalize_bool_fields(v: &mut Value) {
    if let Value::Object(map) = v {
        for key in ["enabled", "enabledExplore", "enabledCookieJar", "eventListener", "customButton"] {
            if let Some(Value::Number(n)) = map.get(key) {
                let b = n.as_i64().unwrap_or(1) != 0;
                map.insert(key.to_string(), Value::Bool(b));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_and_percent_decode() {
        let q = parse_query("url=http%3A%2F%2Fa.b%2Fc%3Fx%3D1&key=%E4%BD%A0%E5%A5%BD&plus=a+b");
        assert_eq!(q.get("url").map(|s| s.as_str()), Some("http://a.b/c?x=1"));
        assert_eq!(q.get("key").map(|s| s.as_str()), Some("你好"));
        assert_eq!(q.get("plus").map(|s| s.as_str()), Some("a b"));
    }

    #[test]
    fn host_match_and_strip_suffix() {
        assert_eq!(host_core("https://m.biqug5.com/book/1"), "biqug5.com");
        assert_eq!(host_core("http://www.biqug5.com/x"), "biqug5.com");
        assert_eq!(strip_tag_suffix("https://x/y,{\"webView\":true}"), "https://x/y");
    }

    #[test]
    fn multipart_fields_and_file() {
        let body = b"--BOUND\r\nContent-Disposition: form-data; name=\"path\"\r\n\r\n/mnt/us\r\n--BOUND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n--BOUND--\r\n";
        let mp = parse_multipart("multipart/form-data; boundary=BOUND", body);
        assert_eq!(mp.fields.get("path").map(|s| s.as_str()), Some("/mnt/us"));
        assert_eq!(mp.files.get("file").map(|v| v.as_slice()), Some(&b"hello"[..]));
    }

    #[test]
    fn auth_matches_basic_bearer_and_query() {
        let mut h = HashMap::new();
        h.insert("authorization".to_string(), format!("Basic {}", base64::engine::general_purpose::STANDARD.encode("user:secret")));
        assert!(auth_allowed(&h, &HashMap::new(), "secret"));
        assert!(!auth_allowed(&h, &HashMap::new(), "other"));
        let mut q = HashMap::new();
        q.insert("auth".to_string(), "secret".to_string());
        assert!(auth_allowed(&HashMap::new(), &q, "secret"));
    }

    fn temp_store(tag: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("legado-web-test-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone());
        (store, dir)
    }

    #[test]
    fn source_header_cookie_roundtrip() {
        let mut src = json!({
            "bookSourceUrl": "https://book.washai.net",
            "bookSourceName": "书海阁",
            "header": "{\"User-Agent\":\"UA\",\"Cookie\":\"old=1\"}"
        });
        assert_eq!(header_cookie_value(&src).as_deref(), Some("old=1"));
        assert_eq!(set_source_header_cookie(&mut src, "a=1; b=2").unwrap(), 2);
        let header = src.get("header").and_then(|v| v.as_str()).unwrap();
        let parsed: Value = serde_json::from_str(header).unwrap();
        assert_eq!(parsed.get("User-Agent").and_then(|v| v.as_str()), Some("UA"));
        assert_eq!(parsed.get("Cookie").and_then(|v| v.as_str()), Some("a=1; b=2"));
        assert_eq!(header_cookie_value(&src).as_deref(), Some("a=1; b=2"));
        assert_eq!(set_source_header_cookie(&mut src, "").unwrap(), 0);
        assert_eq!(header_cookie_value(&src), None);
        let header = src.get("header").and_then(|v| v.as_str()).unwrap();
        let parsed: Value = serde_json::from_str(header).unwrap();
        assert_eq!(parsed.get("User-Agent").and_then(|v| v.as_str()), Some("UA"));

        let mut scripted = json!({
            "bookSourceUrl": "https://x.test",
            "header": "@js:result"
        });
        assert!(set_source_header_cookie(&mut scripted, "a=1").is_err());
    }

    #[test]
    fn login_list_reports_url_kind_and_cookie() {
        let (store, dir) = temp_store("loginlist");
        store.save_sources(&[
            json!({
                "bookSourceUrl": "https://book.washai.net",
                "bookSourceName": "书海阁",
                "group": "正版",
                "loginUrl": "https://book.washai.net/login.html",
                "header": "{\"Cookie\":\"sid=1; uid=2\"}"
            }),
            json!({
                "bookSourceUrl": "https://plain.test",
                "bookSourceName": "普通源"
            })
        ]);
        let list = bridge_login_list(&store);
        assert_eq!(list.len(), 2);
        let first = &list[0];
        assert_eq!(first.get("url").and_then(|v| v.as_str()), Some("https://book.washai.net"));
        assert_eq!(first.get("loginKind").and_then(|v| v.as_str()), Some("url"));
        assert_eq!(first.get("hasCookie").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(first.get("cookieCount").and_then(|v| v.as_u64()), Some(2));
        assert_eq!(first.get("group").and_then(|v| v.as_str()), Some("正版"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn http_req(port: u16, method: &str, path: &str, body: &str) -> Value {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(req.as_bytes()).unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        let text = String::from_utf8_lossy(&raw);
        let body = text.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
        serde_json::from_str(body).unwrap_or_else(|e| panic!("bad response json: {e}: {text}"))
    }

    #[test]
    fn bridge_endpoints_over_http() {
        let (store, dir) = temp_store("bridgehttp");
        store.save_sources(&[json!({
            "bookSourceUrl": "https://book.washai.net",
            "bookSourceName": "书海阁",
            "loginUrl": "https://book.washai.net/login.html",
            "header": "{\"User-Agent\":\"UA\"}"
        })]);
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let mut handle = start(&store, port).expect("web start");
        let v = http_req(port, "GET", "/booksource/loginList", "");
        assert_eq!(v.get("isSuccess").and_then(|x| x.as_bool()), Some(true));
        let list = v.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].get("name").and_then(|x| x.as_str()), Some("书海阁"));

        let v = http_req(port, "POST", "/booksource/cookie", r#"{"url":"https://book.washai.net","cookie":"sid=abc; uid=1"}"#);
        assert_eq!(v.get("isSuccess").and_then(|x| x.as_bool()), Some(true));
        assert_eq!(v.get("data").and_then(|d| d.get("cookieCount")).and_then(|x| x.as_u64()), Some(2));
        let saved = store.load_sources();
        let header = saved[0].get("header").and_then(|x| x.as_str()).unwrap();
        let parsed: Value = serde_json::from_str(header).unwrap();
        assert_eq!(parsed.get("Cookie").and_then(|x| x.as_str()), Some("sid=abc; uid=1"));
        assert_eq!(parsed.get("User-Agent").and_then(|x| x.as_str()), Some("UA"));

        let queue = store.cache_dir.join("webview-queue");
        fs::create_dir_all(&queue).unwrap();
        fs::write(queue.join("t-1.task.json"), r#"{"id":"t-1","kind":"render","url":"https://book.washai.net/a"}"#).unwrap();
        let v = http_req(port, "GET", "/webview/tasks", "");
        assert_eq!(v.get("isSuccess").and_then(|x| x.as_bool()), Some(true));
        let tasks = v.get("data").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].get("id").and_then(|x| x.as_str()), Some("t-1"));
        assert!(store.cache_dir.join("webview-heartbeat").is_file());
        assert!(queue.join("t-1.running").is_file());

        let v = http_req(port, "POST", "/webview/result", r#"{"id":"t-1","ok":true,"url":"https://book.washai.net/a","html":"<p>hi</p>","cookies":[]}"#);
        assert_eq!(v.get("isSuccess").and_then(|x| x.as_bool()), Some(true));
        assert!(queue.join("t-1.result.json").is_file());
        assert!(!queue.join("t-1.running").is_file());

        handle.stop();
        let _ = fs::remove_dir_all(&dir);
    }
}
