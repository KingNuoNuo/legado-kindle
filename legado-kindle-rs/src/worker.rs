//! 主程序侧的 worker 进程管理与 JSON 行协议客户端。
//! 不用 std::process::Command：交叉工具链会链接 pidfd_spawnp 等 GLIBC_2.39 符号，
//! 而 Kindle 固件常见 glibc 2.35，这里直接用 libc fork + pipe + execv。
use serde_json::{json, Map, Value};
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::RawFd;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use legado_ipc::{ReplaceRuleStep, WorkerRequest};

pub struct WorkerClient {
    root_dir: PathBuf,
    pid: libc::pid_t,
    write_fd: RawFd,
    fd: RawFd,
    buf: Vec<u8>,
    next_id: u64,
    pending: bool,
    pending_id: u64,
    deadline: Option<Instant>,
    last_active: Instant,
}

/// 首次请求引擎时才把二进制复制到 dest 再执行（/mnt/us 可能 noexec，启动时也无需拷贝大文件）。
/// 源已在 /tmp 下直接使用；dest 已是最新（大小与 mtime 未变化）时复用，避免每次请求重拷。
fn stage_worker_to(src: &Path, dest: &Path) -> PathBuf {
    if src.parent() == dest.parent() || src == dest {
        return src.to_path_buf();
    }
    let fresh = match (std::fs::metadata(src), std::fs::metadata(dest)) {
        (Ok(s), Ok(d)) => {
            let len_ok = s.len() == d.len();
            let mtime_ok = match (s.modified(), d.modified()) {
                (Ok(sm), Ok(dm)) => dm >= sm,
                _ => true,
            };
            len_ok && mtime_ok
        }
        _ => false,
    };
    if fresh { return dest.to_path_buf(); }
    let tmp = dest.with_file_name(format!(
        "{}.stage.{}",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("worker"),
        std::process::id()
    ));
    let copied = std::fs::copy(src, &tmp)
        .and_then(|_| std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)))
        .and_then(|_| std::fs::rename(&tmp, dest));
    match copied {
        Ok(_) => {
            eprintln!("worker staged: {} -> {}", src.display(), dest.display());
            dest.to_path_buf()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            eprintln!("worker stage failed ({}), run in place: {}", e, src.display());
            src.to_path_buf()
        }
    }
}

/// 引擎统一暂存到 /tmp/legado-engine-run（run.sh 清理逻辑按该进程名匹配）。
fn stage_worker_exe(src: &Path) -> PathBuf {
    if src.starts_with("/tmp") {
        return src.to_path_buf();
    }
    stage_worker_to(src, Path::new("/tmp/legado-engine-run"))
}

impl WorkerClient {
    pub fn new(root_dir: &Path) -> Result<Self, String> {
        Ok(WorkerClient {
            root_dir: root_dir.to_path_buf(),
            pid: 0,
            write_fd: -1,
            fd: -1,
            buf: Vec::new(),
            next_id: 0,
            pending: false,
            pending_id: 0,
            deadline: None,
            last_active: Instant::now(),
        })
    }


    pub fn is_running(&self) -> bool { self.pid > 0 }

    pub fn fd(&self) -> Option<RawFd> {
        if self.pending && self.fd >= 0 { Some(self.fd) } else { None }
    }

    pub fn remaining_ms(&self) -> i32 {
        match self.deadline {
            Some(d) => {
                let now = Instant::now();
                if d <= now { 0 } else { d.saturating_duration_since(now).as_millis().min(i32::MAX as u128) as i32 }
            }
            None => 1000,
        }
    }

    fn find_worker(&self) -> Result<PathBuf, String> {
        if let Ok(p) = std::env::var("LEGADO_WORKER") {
            if !p.trim().is_empty() { return Ok(PathBuf::from(p)); }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for name in ["legado-engine", "legado-titan"] {
                    let cand = dir.join(name);
                    if cand.is_file() { return Ok(cand); }
                }
            }
        }
        Err("找不到 legado-engine（应与主程序放在同一目录，或设置 LEGADO_WORKER）".to_string())
    }

    fn cleanup(&mut self) {
        if self.write_fd >= 0 { unsafe { libc::close(self.write_fd); } self.write_fd = -1; }
        if self.fd >= 0 { unsafe { libc::close(self.fd); } self.fd = -1; }
        if self.pid > 0 {
            unsafe {
                libc::kill(self.pid, libc::SIGKILL);
                let mut status: libc::c_int = 0;
                let _ = libc::waitpid(self.pid, &mut status, 0);
            }
            self.pid = 0;
        }
        self.buf.clear();
        self.pending = false;
        self.deadline = None;
        self.pending_id = 0;
    }

    fn spawn(&mut self) -> Result<(), String> {
        if self.pid > 0 {
            let mut status: libc::c_int = 0;
            let r = unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
            if r == 0 { return Ok(()); }
            // 进程已退出或状态异常，清理后重启
            self.cleanup();
        }
        let exe = stage_worker_exe(&self.find_worker()?);
        let c_exe = CString::new(exe.as_os_str().as_bytes()).map_err(|_| "worker 路径包含 NUL".to_string())?;
        let c_arg0 = CString::new("legado-engine").unwrap();
        let c_flag = CString::new("--data").unwrap();
        let c_dir = CString::new(self.root_dir.as_os_str().as_bytes()).map_err(|_| "数据目录包含 NUL".to_string())?;
        let mut in_pipe = [0 as libc::c_int; 2];
        let mut out_pipe = [0 as libc::c_int; 2];
        if unsafe { libc::pipe(in_pipe.as_mut_ptr()) } != 0 {
            return Err(format!("创建 stdin 管道失败: {}", io::Error::last_os_error()));
        }
        if unsafe { libc::pipe(out_pipe.as_mut_ptr()) } != 0 {
            let e = io::Error::last_os_error();
            unsafe { libc::close(in_pipe[0]); libc::close(in_pipe[1]); }
            return Err(format!("创建 stdout 管道失败: {}", e));
        }
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            let e = io::Error::last_os_error();
            unsafe { libc::close(in_pipe[0]); libc::close(in_pipe[1]); libc::close(out_pipe[0]); libc::close(out_pipe[1]); }
            return Err(format!("fork worker 失败: {}", e));
        }
        if pid == 0 {
            unsafe {
                libc::dup2(in_pipe[0], 0);
                libc::dup2(out_pipe[1], 1);
                libc::close(in_pipe[0]); libc::close(in_pipe[1]);
                libc::close(out_pipe[0]); libc::close(out_pipe[1]);
                // 不把主程序的帧缓冲/输入设备等描述符带给 worker
                for fd in 3..256 { libc::close(fd); }
                // 父进程异常退出时让内核自动结束 worker，避免留下孤儿进程
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong, 0, 0, 0);
                if libc::getppid() == 1 { libc::_exit(0); }
                let args = [c_exe.as_ptr(), c_arg0.as_ptr(), c_flag.as_ptr(), c_dir.as_ptr(), std::ptr::null()];
                libc::execv(c_exe.as_ptr(), args.as_ptr());
                libc::_exit(127);
            }
        }
        // 父进程
        unsafe {
            libc::close(in_pipe[0]);
            libc::close(out_pipe[1]);
            let flags = libc::fcntl(out_pipe[0], libc::F_GETFL);
            if flags >= 0 { libc::fcntl(out_pipe[0], libc::F_SETFL, flags | libc::O_NONBLOCK); }
            libc::fcntl(in_pipe[1], libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(out_pipe[0], libc::F_SETFD, libc::FD_CLOEXEC);
        }
        eprintln!("worker spawned: {} pid={}", exe.display(), pid);
        self.pid = pid;
        self.write_fd = in_pipe[1];
        self.fd = out_pipe[0];
        self.buf.clear();
        self.last_active = Instant::now();
        Ok(())
    }

    fn write_request(&mut self, op: &str, fields: Value) -> Result<u64, String> {
        self.spawn()?;
        let id = self.next_id + 1;
        self.next_id = id;
        let mut obj = match fields {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        obj.insert("id".to_string(), json!(id));
        obj.insert("op".to_string(), json!(op));
        let mut line = serde_json::to_string(&Value::Object(obj)).map_err(|e| e.to_string())?;
        line.push('\n');
        let data = line.as_bytes();
        let mut off = 0usize;
        while off < data.len() {
            let n = unsafe { libc::write(self.write_fd, data[off..].as_ptr() as *const libc::c_void, data.len() - off) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted { continue; }
                self.cleanup();
                return Err(format!("写入 worker 失败: {}", e));
            }
            if n == 0 {
                self.cleanup();
                return Err("写入 worker 返回 0".to_string());
            }
            off += n as usize;
        }
        self.last_active = Instant::now();
        Ok(id)
    }

    fn read_available(&mut self) -> Option<Result<Value, String>> {
        if !self.pending || self.fd < 0 { return None; }
        loop {
            let mut chunk = [0u8; 65536];
            let n = unsafe { libc::read(self.fd, chunk.as_mut_ptr() as *mut libc::c_void, chunk.len()) };
            if n > 0 {
                self.buf.extend_from_slice(&chunk[..n as usize]);
                continue;
            }
            if n == 0 {
                self.cleanup();
                return Some(Err("后台进程意外退出".to_string()));
            }
            let err = io::Error::last_os_error();
            match err.kind() {
                io::ErrorKind::WouldBlock => break,
                io::ErrorKind::Interrupted => continue,
                _ => {
                    self.cleanup();
                    return Some(Err(format!("读取 worker 失败: {}", err)));
                }
            }
        }
        if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let text = String::from_utf8_lossy(&line[..line.len().saturating_sub(1)]).to_string();
            let expect_id = self.pending_id;
            self.pending = false;
            self.deadline = None;
            self.pending_id = 0;
            self.last_active = Instant::now();
            let val: Value = match serde_json::from_str(text.trim()) {
                Ok(v) => v,
                Err(e) => return Some(Err(format!("worker 响应格式错误: {}", e))),
            };
            if let Some(id) = val.get("id").and_then(|v| v.as_u64()) {
                if expect_id != 0 && id != expect_id {
                    return Some(Err(format!("worker 响应 id 不匹配: {} != {}", id, expect_id)));
                }
            }
            let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            if ok {
                return Some(Ok(val.get("result").cloned().unwrap_or(Value::Null)));
            }
            let msg = val.get("error").and_then(|v| v.as_str()).unwrap_or("后台返回未知错误").to_string();
            return Some(Err(msg));
        }
        None
    }

    /// 立即取消当前异步请求：杀掉后台 worker，下一次请求会自动重启进程。
    pub fn cancel_async(&mut self) { self.cleanup(); }

    /// 发起异步请求，立即返回；结果由 poll_async_ready / check_timeout 取回。
    pub fn start_async(&mut self, req: WorkerRequest, timeout: Duration) -> Result<(), String> {
        if self.pending { return Err("后台任务尚未完成".to_string()); }
        let id = self.write_request(req.op(), req.fields())?;
        self.pending = true;
        self.pending_id = id;
        self.deadline = Some(Instant::now() + timeout);
        Ok(())
    }

    pub fn poll_async_ready(&mut self) -> Option<Result<Value, String>> {
        self.read_available()
    }

    pub fn check_timeout(&mut self) -> Option<Result<Value, String>> {
        if self.pending {
            if let Some(d) = self.deadline {
                if Instant::now() >= d {
                    self.cleanup();
                    return Some(Err("后台处理超时".to_string()));
                }
            }
        }
        None
    }

    /// 同步请求：只用于短操作（如 @js 净化规则），后台已有异步任务时拒绝。
    pub fn request_sync(&mut self, req: WorkerRequest, timeout: Duration) -> Result<Value, String> {
        if self.pending { return Err("后台任务尚未完成".to_string()); }
        let id = self.write_request(req.op(), req.fields())?;
        self.pending = true;
        self.pending_id = id;
        self.deadline = Some(Instant::now() + timeout);
        loop {
            let rem = self.remaining_ms();
            if rem <= 0 { self.cleanup(); return Err("后台处理超时".to_string()); }
            let mut pfd = libc::pollfd { fd: self.fd, events: libc::POLLIN, revents: 0 };
            let r = unsafe { libc::poll(&mut pfd, 1, rem) };
            if r < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted { continue; }
                self.cleanup();
                return Err(format!("等待 worker 失败: {}", e));
            }
            if r == 0 {
                self.cleanup();
                return Err("后台处理超时".to_string());
            }
            if let Some(res) = self.read_available() { return res; }
        }
    }

    pub fn apply_replace_js(&mut self, text: &str, steps: &[ReplaceRuleStep]) -> Result<String, String> {
        let res = self.request_sync(
            WorkerRequest::ApplyReplaceJs { text: text.to_string(), steps: steps.to_vec() },
            Duration::from_secs(12),
        )?;
        res.as_str().map(str::to_string).ok_or_else(|| "净化脚本返回格式错误".to_string())
    }

    /// 距空闲回收还有多少毫秒；未运行/有任务时返回 -1，用于主循环精确设置 poll 超时。
    pub fn idle_remaining_ms(&self, idle: Duration) -> i32 {
        if self.pending || self.pid <= 0 { return -1; }
        let elapsed = self.last_active.elapsed();
        if elapsed >= idle { 0 } else {
            (idle - elapsed).as_millis().min(i32::MAX as u128) as i32
        }
    }

    pub fn maybe_stop_idle(&mut self, idle: Duration) -> bool {
        if !self.pending && self.pid > 0 && self.last_active.elapsed() >= idle {
            eprintln!("worker idle, stopping to free memory");
            self.cleanup();
            true
        } else {
            false
        }
    }
}

impl Drop for WorkerClient {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// 常驻请求池只需一个线程：导入、打开升级、图片提取等一次性请求串行执行，
/// 避免同时在 980MB 内存的设备上常驻多个引擎进程。
const WORKER_POOL_THREADS: usize = 1;
/// 主界面在线请求 client 的空闲回收时间（秒）
pub const WORKER_IDLE_SECS: u64 = 60;
/// 请求池引擎的空闲回收时间（秒）：本地阅读时图片分批提取较频繁，保留久一点减少重复拉起进程。
const POOL_WORKER_IDLE_SECS: u64 = 300;

struct PoolJob {
    dir: PathBuf,
    req: WorkerRequest,
    timeout: Duration,
    reply: mpsc::Sender<Result<Value, String>>,
}

struct WorkerPool {
    senders: Vec<mpsc::Sender<PoolJob>>,
    next: Mutex<usize>,
}

static WORKER_POOL: OnceLock<WorkerPool> = OnceLock::new();

/// 常驻 worker 线程池：每个线程独占一个 WorkerClient，worker 子进程的
/// PR_SET_PDEATHSIG 绑定在常驻线程上，因此不会随一次性的请求线程退出。
/// 空闲超过 POOL_WORKER_IDLE_SECS 秒停止 worker 进程释放内存，下次请求在同一线程重新拉起。
fn worker_pool() -> &'static WorkerPool {
    WORKER_POOL.get_or_init(|| {
        let mut senders = Vec::new();
        for i in 0..WORKER_POOL_THREADS {
            let (tx, rx) = mpsc::channel::<PoolJob>();
            senders.push(tx);
            let _ = std::thread::Builder::new().name(format!("legado-worker-pool-{}", i)).spawn(move || {
                let mut client: Option<(PathBuf, WorkerClient)> = None;
                loop {
                    // 没有常驻 worker 时直接阻塞等任务（零周期唤醒）；有 worker 时按回收截止时间等待
                    let job = if client.is_some() {
                        match rx.recv_timeout(Duration::from_secs(POOL_WORKER_IDLE_SECS)) {
                            Ok(job) => job,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                let stopped = client.as_mut()
                                    .map(|(_, c)| c.maybe_stop_idle(Duration::from_secs(POOL_WORKER_IDLE_SECS)))
                                    .unwrap_or(false);
                                if stopped {
                                    eprintln!("worker idle, stopping to free memory");
                                    client = None;
                                }
                                continue;
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match rx.recv() {
                            Ok(job) => job,
                            Err(_) => break,
                        }
                    };
                    let need_new = match client.as_ref() {
                        Some((dir, _)) => dir != &job.dir,
                        None => true,
                    };
                    if need_new {
                        client = match WorkerClient::new(&job.dir) {
                            Ok(c) => Some((job.dir.clone(), c)),
                            Err(e) => { let _ = job.reply.send(Err(e)); continue; }
                        };
                    }
                    let res = match client.as_mut() {
                        Some((_, c)) => c.request_sync(job.req, job.timeout),
                        None => Err("worker unavailable".to_string()),
                    };
                    let _ = job.reply.send(res);
                }
            });
        }
        WorkerPool { senders, next: Mutex::new(0) }
    })
}

/// 通过常驻 worker 池执行同步请求（Web 接口、备份、单本导入等一次性请求复用）。
pub fn pooled_request(dir: &Path, req: WorkerRequest, timeout: Duration) -> Result<Value, String> {
    let pool = worker_pool();
    let idx = {
        let mut next = pool.next.lock().unwrap_or_else(|e| e.into_inner());
        let idx = *next % pool.senders.len();
        *next = next.wrapping_add(1);
        idx
    };
    let (tx, rx) = mpsc::channel();
    pool.senders[idx]
        .send(PoolJob { dir: dir.to_path_buf(), req, timeout, reply: tx })
        .map_err(|_| "worker pool unavailable".to_string())?;
    rx.recv_timeout(timeout + Duration::from_secs(5)).map_err(|_| "后台处理超时".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_request_serializes_original_protocol() {
        let req = WorkerRequest::Search {
            source: serde_json::json!({"bookSourceUrl": "https://example.com"}),
            key: "斗破".to_string(),
            page: 2,
        };
        assert_eq!(req.op(), "search");
        let line = serde_json::to_string(&req).unwrap();
        assert!(line.contains("\"op\":\"search\""));
        let fields = req.fields();
        assert!(fields.get("op").is_none());
        assert_eq!(fields.get("key").and_then(|v| v.as_str()), Some("斗破"));
        assert_eq!(fields.get("page").and_then(|v| v.as_i64()), Some(2));
        let req2 = WorkerRequest::Webdav {
            action: "list".to_string(), url: "https://dav.example.com".to_string(),
            account: "u".to_string(), password: "p".to_string(), file: String::new(), timeout: 20,
        };
        assert_eq!(req2.op(), "webdav");
        assert_eq!(req2.fields().get("timeout").and_then(|v| v.as_u64()), Some(20));
    }

    #[test]
    fn stage_worker_copies_once_and_updates_changed_source() {
        let root = std::env::temp_dir().join(format!("legado-worker-stage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let a = root.join("a");
        let b = root.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let src = a.join("legado-engine");
        let dest = b.join("legado-engine-run");
        std::fs::write(&src, b"v1").unwrap();
        assert_eq!(stage_worker_to(&src, &dest), dest);
        assert_eq!(std::fs::read(&dest).unwrap(), b"v1");
        assert_eq!(std::fs::metadata(&dest).unwrap().permissions().mode() & 0o777, 0o755);
        let m1 = std::fs::metadata(&dest).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(stage_worker_to(&src, &dest), dest);
        assert_eq!(std::fs::metadata(&dest).unwrap().modified().unwrap(), m1);
        std::fs::write(&src, b"v2-longer").unwrap();
        assert_eq!(stage_worker_to(&src, &dest), dest);
        assert_eq!(std::fs::read(&dest).unwrap(), b"v2-longer");
        let _ = std::fs::remove_dir_all(&root);
    }
}
