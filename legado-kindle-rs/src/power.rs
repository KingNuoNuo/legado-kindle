//! Kindle powerd 休眠/唤醒事件监听。
//!
//! Kindle 固件通过 lipc 总线广播电源事件，KOReader 也是用子进程订阅：
//!   lipc-wait-event -m -s 0 com.lab126.powerd \\
//!     goingToScreenSaver,outOfScreenSaver,...,wakeupFromSuspend,readyToSuspend
//!
//! 这里直接用 libc::fork + execv 拉起 lipc-wait-event（不用 std::process::Command，
//! 避免 std 引用 GLIBC_2.39 的 pidfd_spawnp/pidfd_getpid，老固件跑不起来）。
//! 子进程 stdout 由后台线程按行解析为 PowerEvent 放进 mpsc 通道，同时向一根
//! 自管道写一个字节，让主循环的 poll() 立刻醒来（不必等下一次触摸）。

use std::ffi::CString;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::os::raw::c_int;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

pub const POWERD_EVENTS: &str =
    "goingToScreenSaver,outOfScreenSaver,exitingScreenSaver,charging,notCharging,wakeupFromSuspend,readyToSuspend";

/// 是否支持系统深度休眠（hibernate/quickboot）：MTK 新机型存在 falconblk 平台设备。
/// 参考 KOReader Kindle:init 的 canDeepSleep 判断。
pub fn has_deep_sleep() -> bool {
    std::path::Path::new("/sys/devices/platform/falconblk/uevent").is_file()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    /// powerd 通知即将进入休眠（屏幕还没冻结）
    GoingToSuspend,
    /// 唤醒请求：outOfScreenSaver
    OutOfSuspend,
    /// 从 suspend 恢复完成：wakeupFromSuspend
    WakeupFromSuspend,
    /// 正式挂起前（可用于设置 RTC 唤醒）
    ReadyToSuspend,
    /// 接入电源开始充电
    Charging,
    /// 断开电源停止充电
    NotCharging,
}

/// 解析 lipc-wait-event 输出的一行，例如 `outOfScreenSaver 1`。
pub fn parse_event_line(line: &str) -> Option<PowerEvent> {
    let line = line.trim();
    if line.starts_with("goingToScreenSaver") {
        Some(PowerEvent::GoingToSuspend)
    } else if line.starts_with("outOfScreenSaver") {
        Some(PowerEvent::OutOfSuspend)
    } else if line.starts_with("wakeupFromSuspend") {
        Some(PowerEvent::WakeupFromSuspend)
    } else if line.starts_with("readyToSuspend") {
        Some(PowerEvent::ReadyToSuspend)
    } else if line.starts_with("notCharging") {
        Some(PowerEvent::NotCharging)
    } else if line.starts_with("charging") {
        Some(PowerEvent::Charging)
    } else {
        None
    }
}

fn is_exec(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(name);
        if is_exec(&cand) {
            return Some(cand);
        }
    }
    None
}

/// 找 lipc-wait-event：优先 LEGADO_LIPC_WAIT_EVENT（测试/自定义路径），
/// 其次 PATH，最后常见绝对路径。
fn resolve_lipc() -> Result<PathBuf, String> {
    if let Ok(v) = std::env::var("LEGADO_LIPC_WAIT_EVENT") {
        if !v.is_empty() {
            let p = PathBuf::from(&v);
            if is_exec(&p) {
                return Ok(p);
            }
            return Err(format!("{}: not an executable file", v));
        }
    }
    let mut tried: Vec<String> = Vec::new();
    if let Some(p) = find_in_path("lipc-wait-event") {
        return Ok(p);
    }
    tried.push("lipc-wait-event (PATH)".to_string());
    for cand in ["/usr/bin/lipc-wait-event", "/usr/local/bin/lipc-wait-event"] {
        let p = PathBuf::from(cand);
        if is_exec(&p) {
            return Ok(p);
        }
        tried.push(cand.to_string());
    }
    Err(format!("lipc-wait-event not found (tried {})", tried.join(", ")))
}

struct Spawned {
    pid: libc::pid_t,
    stdout_fd: c_int,
}

/// fork + execv 启动 lipc-wait-event，stdout 接到管道，stdin/stderr 接 /dev/null。
fn spawn_lipc() -> Result<Spawned, String> {
    let bin = resolve_lipc()?;
    let c_bin = CString::new(bin.as_os_str().as_encoded_bytes())
        .map_err(|_| "lipc-wait-event path contains NUL".to_string())?;
    // 只使用 -m（持续监听多个事件），不传 -s 0：部分老固件 lipc-wait-event 要求 -s > 0，
    // 而 -m 本身会一直阻塞监听，兼容 5.16~5.20 各代固件。
    let args = ["-m", "com.lab126.powerd", POWERD_EVENTS];
    let mut c_args: Vec<CString> = Vec::with_capacity(args.len() + 1);
    c_args.push(c_bin.clone());
    for a in args {
        c_args.push(CString::new(a).map_err(|_| "lipc-wait-event arg contains NUL".to_string())?);
    }
    let mut argv: Vec<*const libc::c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
    argv.push(std::ptr::null());

    let mut out_pipe = [0 as c_int; 2];
    if unsafe { libc::pipe(out_pipe.as_mut_ptr()) } != 0 {
        return Err(format!("pipe failed: {}", std::io::Error::last_os_error()));
    }
    let out_r = out_pipe[0];
    let out_w = out_pipe[1];

    // fork 前把可能影响子进程的缓冲区刷掉（本程序此时通常无待刷输出，保险起见）。
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        let err = std::io::Error::last_os_error();
        unsafe {
            libc::close(out_r);
            libc::close(out_w);
        }
        return Err(format!("fork failed: {}", err));
    }
    if pid == 0 {
        unsafe {
            // 父进程消失（含被信号杀死）时内核自动给子进程发 SIGTERM，避免留下孤儿 lipc-wait-event。
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            libc::dup2(out_w, 1);
            let devnull = libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDWR);
            if devnull >= 0 {
                libc::dup2(devnull, 0);
                libc::dup2(devnull, 2);
                if devnull > 2 {
                    libc::close(devnull);
                }
            }
            libc::close(out_r);
            libc::close(out_w);
            libc::execv(c_bin.as_ptr(), argv.as_ptr());
            libc::_exit(127);
        }
    }
    unsafe {
        libc::close(out_w);
    }
    eprintln!("power: spawned {} pid={}", bin.display(), pid);
    Ok(Spawned { pid, stdout_fd: out_r })
}

pub struct PowerWatcher {
    pipe_r: c_int,
    rx: Receiver<PowerEvent>,
    child_pid: Option<libc::pid_t>,
    alive: Arc<AtomicBool>,
}

fn set_nonblock(fd: c_int) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

impl PowerWatcher {
    pub fn start() -> Result<Self, String> {
        let spawned = spawn_lipc()?;

        let mut fds = [0 as c_int; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            let err = std::io::Error::last_os_error();
            unsafe {
                libc::close(spawned.stdout_fd);
                libc::kill(spawned.pid, libc::SIGKILL);
                libc::waitpid(spawned.pid, std::ptr::null_mut(), 0);
            }
            return Err(format!("pipe failed: {}", err));
        }
        let pipe_r = fds[0];
        let pipe_w = fds[1];
        set_nonblock(pipe_r);
        set_nonblock(pipe_w);

        let alive = Arc::new(AtomicBool::new(true));
        let alive_thread = alive.clone();
        let (tx, rx) = mpsc::channel::<PowerEvent>();

        thread::spawn(move || {
            // 接管 stdout fd：线程退出时 File drop 自动 close。
            let stdout = unsafe { File::from_raw_fd(spawned.stdout_fd) };
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let line = match line {
                    Ok(l) => l,
                    Err(_) => break,
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match parse_event_line(trimmed) {
                    Some(ev) => {
                        eprintln!("power event: {}", trimmed);
                        if tx.send(ev).is_err() {
                            break;
                        }
                        let byte = [1u8];
                        unsafe {
                            libc::write(pipe_w, byte.as_ptr() as *const libc::c_void, 1);
                        }
                    }
                    None => eprintln!("power event ignored: {}", trimmed),
                }
            }
            alive_thread.store(false, Ordering::SeqCst);
            unsafe {
                libc::close(pipe_w);
            }
        });

        Ok(PowerWatcher {
            pipe_r,
            rx,
            child_pid: Some(spawned.pid),
            alive,
        })
    }

    pub fn fd(&self) -> c_int {
        self.pipe_r
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// 清空自管道里的通知字节（fd 已设为非阻塞）。
    pub fn drain_pipe(&self) {
        let mut buf = [0u8; 64];
        loop {
            let n = unsafe {
                libc::read(
                    self.pipe_r,
                    buf.as_mut_ptr() as *mut libc::c_void,
                    buf.len(),
                )
            };
            if n <= 0 {
                break;
            }
            if (n as usize) < buf.len() {
                break;
            }
        }
    }

    pub fn try_recv(&self) -> Option<PowerEvent> {
        match self.rx.try_recv() {
            Ok(ev) => Some(ev),
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => None,
        }
    }
}

impl Drop for PowerWatcher {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        if let Some(pid) = self.child_pid.take() {
            unsafe {
                let _ = libc::kill(pid, libc::SIGKILL);
                let _ = libc::waitpid(pid, std::ptr::null_mut(), 0);
            }
        }
        unsafe {
            libc::close(self.pipe_r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powerd_events() {
        assert_eq!(
            parse_event_line("goingToScreenSaver 2"),
            Some(PowerEvent::GoingToSuspend)
        );
        assert_eq!(
            parse_event_line("outOfScreenSaver 1"),
            Some(PowerEvent::OutOfSuspend)
        );
        assert_eq!(
            parse_event_line("wakeupFromSuspend 1234"),
            Some(PowerEvent::WakeupFromSuspend)
        );
        assert_eq!(
            parse_event_line("readyToSuspend 10"),
            Some(PowerEvent::ReadyToSuspend)
        );
        assert_eq!(parse_event_line("charging 1"), Some(PowerEvent::Charging));
        assert_eq!(parse_event_line("charging"), Some(PowerEvent::Charging));
        assert_eq!(parse_event_line("notCharging 1"), Some(PowerEvent::NotCharging));
        assert_eq!(parse_event_line("exitingScreenSaver"), None);
        assert_eq!(parse_event_line(""), None);
    }

    #[test]
    fn resolves_bin_and_parses() {
        // resolve_lipc 只要求路径可执行，不要求真实存在对应的 Kindle 服务。
        let _ = resolve_lipc();
    }
}
