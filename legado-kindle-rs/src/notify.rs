//! 后台任务完成后唤醒主循环 poll 的事件通知：eventfd 优先、pipe2 兜底。
//! 主循环在 poll 集合末尾追加读端，后台线程写入结果后调用 notify()；
//! 设置 LEGADO_EVENT_NOTIFY=0 可关闭，退回定时轮询。

use std::sync::OnceLock;

struct Notify {
    read_fd: i32,
    write_fd: i32,
    eventfd: bool,
    enabled: bool,
}

static NOTIFY: OnceLock<Notify> = OnceLock::new();

fn notify_enabled() -> bool {
    match std::env::var("LEGADO_EVENT_NOTIFY").ok() {
        Some(v) => !matches!(v.trim(), "0" | "false" | "FALSE" | "off" | "no"),
        None => true,
    }
}

pub fn init() {
    let _ = NOTIFY.get_or_init(|| {
        if !notify_enabled() {
            return Notify { read_fd: -1, write_fd: -1, eventfd: false, enabled: false };
        }
        #[cfg(target_os = "linux")]
        unsafe {
            let fd = libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC);
            if fd >= 0 {
                return Notify { read_fd: fd, write_fd: fd, eventfd: true, enabled: true };
            }
            let mut fds = [-1i32; 2];
            if libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) == 0 {
                return Notify { read_fd: fds[0], write_fd: fds[1], eventfd: false, enabled: true };
            }
        }
        Notify { read_fd: -1, write_fd: -1, eventfd: false, enabled: false }
    });
}

/// 后台线程写入结果后调用：唤醒主循环 poll，立即处理新状态。
pub fn notify() {
    let Some(n) = NOTIFY.get() else { return; };
    if !n.enabled { return; }
    unsafe {
        if n.eventfd {
            let one: u64 = 1;
            let _ = libc::write(n.write_fd, &one as *const u64 as *const libc::c_void, 8);
        } else {
            let one: u8 = 1;
            let _ = libc::write(n.write_fd, &one as *const u8 as *const libc::c_void, 1);
        }
    }
}

/// 主循环处理完通知后清空计数，避免 poll 立即再次返回。
pub fn drain() {
    let Some(n) = NOTIFY.get() else { return; };
    if !n.enabled { return; }
    unsafe {
        if n.eventfd {
            let mut v: u64 = 0;
            let _ = libc::read(n.read_fd, &mut v as *mut u64 as *mut libc::c_void, 8);
        } else {
            let mut buf = [0u8; 64];
            while libc::read(n.read_fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) > 0 {}
        }
    }
}

/// 主循环 poll 使用的读端；未启用/未初始化返回 -1。
pub fn poll_fd() -> i32 {
    match NOTIFY.get() {
        Some(n) if n.enabled => n.read_fd,
        _ => -1,
    }
}
