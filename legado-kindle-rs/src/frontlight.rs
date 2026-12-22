//! 屏幕前置阅读灯控制：通过系统 /usr/bin/lipc-get-prop、/usr/bin/lipc-set-prop
//! 访问 com.lab126.powerd 的 flIntensity（0..flMaxIntensity，KPW6 实测 0..24）。
//! 不使用 std::process::Command（KPW6 固件 glibc 2.35 不兼容其新符号），
//! 直接用 libc fork + pipe + execv，并带超时保护，避免 LIPC 卡住界面。

use std::ffi::CString;
use std::time::{Duration, Instant};

const GET_BIN: &str = "/usr/bin/lipc-get-prop";
const SET_BIN: &str = "/usr/bin/lipc-set-prop";
const PUBLISHER: &str = "com.lab126.powerd";
const CMD_TIMEOUT_MS: u64 = 900;

pub fn clamp_level(v: i32, max: i32) -> i32 {
    v.clamp(0, max.max(0))
}

/// 执行 LIPC 命令；capture=true 时捕获 stdout（只取前几 KB），否则丢弃输出。
fn exec_lipc(bin: &str, args: &[&str], capture: bool) -> Result<String, String> {
    if !std::path::Path::new(bin).is_file() {
        return Err(format!("{} 不存在", bin));
    }
    let c_bin = CString::new(bin).map_err(|_| "bin path contains NUL".to_string())?;
    let mut c_args: Vec<CString> = Vec::with_capacity(args.len() + 1);
    c_args.push(c_bin.clone());
    for a in args {
        c_args.push(CString::new(*a).map_err(|_| "arg contains NUL".to_string())?);
    }
    let mut argv: Vec<*const libc::c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
    argv.push(std::ptr::null());

    let mut pipe_fds = [-1 as libc::c_int; 2];
    if capture && unsafe { libc::pipe(pipe_fds.as_mut_ptr()) } != 0 {
        return Err(format!("pipe: {}", std::io::Error::last_os_error()));
    }
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        if capture {
            unsafe { libc::close(pipe_fds[0]); libc::close(pipe_fds[1]); }
        }
        return Err(format!("fork: {}", std::io::Error::last_os_error()));
    }
    if pid == 0 {
        unsafe {
            let devnull = libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDWR);
            if devnull >= 0 {
                libc::dup2(devnull, 0);
                if capture { libc::dup2(pipe_fds[1], 1); } else { libc::dup2(devnull, 1); }
                libc::dup2(devnull, 2);
                if devnull > 2 { libc::close(devnull); }
            }
            if capture {
                libc::close(pipe_fds[0]);
                libc::close(pipe_fds[1]);
            }
            libc::execv(c_bin.as_ptr(), argv.as_ptr());
            libc::_exit(127);
        }
    }
    let mut out = String::new();
    if capture {
        unsafe { libc::close(pipe_fds[1]); }
        let fd = pipe_fds[0];
        let deadline = Instant::now() + Duration::from_millis(CMD_TIMEOUT_MS);
        let mut buf = [0u8; 256];
        loop {
            let remain = deadline.saturating_duration_since(Instant::now());
            if remain.is_zero() { break; }
            let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let ms = (remain.as_millis() as i64).clamp(1, 100) as libc::c_int;
            let pr = unsafe { libc::poll(&mut pfd, 1, ms) };
            if pr < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted { continue; }
                break;
            }
            if pr == 0 { continue; }
            let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n > 0 {
                out.push_str(&String::from_utf8_lossy(&buf[..n as usize]));
                if out.len() > 4096 { break; }
            } else {
                break;
            }
        }
        unsafe { libc::close(fd); }
    }
    let deadline = Instant::now() + Duration::from_millis(CMD_TIMEOUT_MS);
    let mut status: libc::c_int = 0;
    loop {
        let w = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if w == pid { break; }
        if w < 0 { break; }
        if Instant::now() >= deadline {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
                libc::waitpid(pid, &mut status, 0);
            }
            return Err("命令超时".to_string());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let code = if wifexited(status) { wexitstatus(status) } else { -1 };
    if code != 0 {
        return Err(format!("退出码 {}", code));
    }
    Ok(out.trim().to_string())
}

fn wifexited(status: libc::c_int) -> bool {
    status & 0x7f == 0
}

fn wexitstatus(status: libc::c_int) -> i32 {
    (status >> 8) & 0xff
}

fn read_prop(name: &str) -> Option<i32> {
    lipc_get_int(PUBLISHER, name)
}

/// 查询类 LIPC 调用：PW6 等固件的 lipc-get-prop 偶发退出码 127/139（工具自身崩溃/加载失败），
/// 参考 kindle-legado 只对查询重试一次，绝不重试写操作。
fn exec_lipc_query(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut res = exec_lipc(bin, args, true);
    if let Err(e) = &res {
        if e == "退出码 127" || e == "退出码 139" {
            std::thread::sleep(std::time::Duration::from_millis(20));
            res = exec_lipc(bin, args, true);
        }
    }
    res
}

/// 读取任意 LIPC 服务的整数属性（只读，带子进程超时保护）。
pub fn lipc_get_int(publisher: &str, name: &str) -> Option<i32> {
    exec_lipc_query(GET_BIN, &[publisher, name]).ok()?.trim().parse::<i32>().ok()
}

/// 读取任意 LIPC 服务的字符串属性（只读）。
pub fn lipc_get(publisher: &str, name: &str) -> Option<String> {
    exec_lipc_query(GET_BIN, &[publisher, name]).ok().map(|s| s.trim().to_string())
}

/// 设置 LIPC 整数属性。
pub fn lipc_set_int(publisher: &str, name: &str, v: i32) -> Result<(), String> {
    let s = v.to_string();
    exec_lipc(SET_BIN, &["-i", publisher, name, &s], false).map(|_| ())
}

/// 设置 LIPC 字符串属性。
pub fn lipc_set(publisher: &str, name: &str, v: &str) -> Result<(), String> {
    exec_lipc(SET_BIN, &[publisher, name, v], false).map(|_| ())
}

pub fn read_intensity() -> Option<i32> {
    read_prop("flIntensity")
}

pub fn read_max_intensity() -> Option<i32> {
    read_prop("flMaxIntensity").filter(|v| (1..=255).contains(v))
}

pub fn set_intensity(v: i32) -> Result<(), String> {
    let s = v.to_string();
    exec_lipc(SET_BIN, &["-i", PUBLISHER, "flIntensity", &s], false).map(|_| ())
}

/// 暖光档位（KPW6：com.lab126.powerd currentAmberLevel，0..24，powerd 内部混光到双通道背光）
pub fn read_amber_level() -> Option<i32> {
    read_prop("currentAmberLevel")
}

pub fn set_amber_level(v: i32) -> Result<(), String> {
    let s = v.to_string();
    exec_lipc(SET_BIN, &["-i", PUBLISHER, "currentAmberLevel", &s], false).map(|_| ())
}

/// 唤醒后恢复前置灯状态（参考 KOReader KindlePowerD:afterResume）：
/// - 亮灯时通过 LIPC 重新写入亮度/暖光，避免系统恢复的档位与 App 状态不一致；
/// - 关灯时除 LIPC 0 外再写常见背光 sysfs（老机型 <=PW3 的 lipc 0 并非真正关灯）。
pub fn restore_after_resume(intensity: Option<i32>, amber: Option<i32>) {
    // 若 App 尚未从硬件同步过亮度（用户没打开过亮度面板），读取当前硬件值再写回，
    // 避免用默认 0 把系统原本的亮度关掉。
    let v = match intensity {
        Some(v) => v.max(0),
        None => match read_intensity() {
            Some(v) => v.max(0),
            None => return,
        },
    };
    let a = match amber {
        Some(a) => Some(a.max(0)),
        None => read_amber_level().map(|x| x.max(0)),
    };
    if let Err(e) = set_intensity(v) {
        eprintln!("frontlight: resume set_intensity({}) failed: {}", v, e);
    }
    if let Some(a) = a {
        if let Err(e) = set_amber_level(a) {
            eprintln!("frontlight: resume set_amber_level({}) failed: {}", a, e);
        }
    }
    if v == 0 {
        for p in [
            "/sys/class/backlight/max77696-bl/brightness",
            "/sys/class/backlight/max77796-bl/brightness",
            "/sys/class/backlight/lm3697-bl1/brightness",
            "/sys/class/backlight/lm3697-bl0/brightness",
            "/sys/devices/system/fl_tps6116x/fl_tps6116x0/fl_intensity",
            "/sys/class/backlight/bl/brightness",
            "/sys/class/backlight/fp9966-bl1/brightness",
            "/sys/class/backlight/fp9966-bl0/brightness",
            "/sys/class/backlight/fp9967-bl1/brightness",
            "/sys/class/backlight/fp9967-bl0/brightness",
            "/sys/class/backlight/fp9967-bl3/brightness",
        ] {
            if std::path::Path::new(p).is_file() {
                let _ = std::fs::write(p, b"0");
            }
        }
    }
}

/// 异步恢复前置灯，避免唤醒时 LIPC 子进程阻塞主循环。
pub fn restore_after_resume_async(intensity: Option<i32>, amber: Option<i32>) {
    std::thread::spawn(move || restore_after_resume(intensity, amber));
}

/// 异步亮度/暖光写入：LIPC 子进程在独立线程执行，连续点击时合并为最新档位，
/// 主线程只更新界面状态，不再等待 lipc-set-prop 返回。
enum FlOp {
    Intensity(i32),
    Amber(i32),
}

fn fl_tx() -> &'static std::sync::mpsc::Sender<FlOp> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<FlOp>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<FlOp>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut intensity: Option<i32> = None;
                let mut amber: Option<i32> = None;
                match first {
                    FlOp::Intensity(v) => intensity = Some(v),
                    FlOp::Amber(v) => amber = Some(v),
                }
                while let Ok(op) = rx.try_recv() {
                    match op {
                        FlOp::Intensity(v) => intensity = Some(v),
                        FlOp::Amber(v) => amber = Some(v),
                    }
                }
                if let Some(v) = intensity {
                    if let Err(e) = set_intensity(v) { eprintln!("frontlight: set_intensity({}) failed: {}", v, e); }
                }
                if let Some(v) = amber {
                    if let Err(e) = set_amber_level(v) { eprintln!("frontlight: set_amber_level({}) failed: {}", v, e); }
                }
            }
        });
        tx
    })
}

pub fn set_intensity_async(v: i32) -> Result<(), String> {
    if !std::path::Path::new(SET_BIN).is_file() { return Err(format!("{} 不存在", SET_BIN)); }
    fl_tx().send(FlOp::Intensity(v)).map_err(|_| "亮度后台线程不可用".to_string())
}

pub fn set_amber_level_async(v: i32) -> Result<(), String> {
    if !std::path::Path::new(SET_BIN).is_file() { return Err(format!("{} 不存在", SET_BIN)); }
    fl_tx().send(FlOp::Amber(v)).map_err(|_| "暖光后台线程不可用".to_string())
}

/// 启动时后台预读的前置灯状态（避免首次打开亮度面板时同步 fork 三个 lipc-get-prop）。
#[derive(Clone, Copy)]
pub struct FrontlightPreload {
    pub max: Option<i32>,
    pub intensity: Option<i32>,
    pub amber: Option<i32>,
}

static PRELOAD: std::sync::OnceLock<std::sync::Mutex<Option<FrontlightPreload>>> = std::sync::OnceLock::new();

pub fn start_preload() {
    let cell = PRELOAD.get_or_init(|| std::sync::Mutex::new(None));
    let _ = cell;
    static STARTED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    STARTED.get_or_init(|| {
        std::thread::spawn(|| {
            let max = read_max_intensity();
            let intensity = read_intensity();
            let amber = read_amber_level();
            let data = FrontlightPreload { max, intensity, amber };
            if let Some(cell) = PRELOAD.get() {
                if let Ok(mut g) = cell.lock() { *g = Some(data); }
            }
        });
    });
}

/// 取出启动预读结果（一次性）；后台尚未完成时返回 None，由调用方回退同步读取。
pub fn take_preload() -> Option<FrontlightPreload> {
    let cell = PRELOAD.get()?;
    let mut g = cell.lock().ok()?;
    g.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_bounds() {
        assert_eq!(clamp_level(-3, 24), 0);
        assert_eq!(clamp_level(30, 24), 24);
        assert_eq!(clamp_level(12, 24), 12);
    }

    #[test]
    fn exec_capture_echo() {
        let out = exec_lipc("/bin/echo", &["12"], true).unwrap();
        assert_eq!(out, "12");
    }

    #[test]
    fn exec_missing_binary_fails() {
        assert!(exec_lipc("/nonexistent/lipc-get-prop", &["x"], true).is_err());
    }
}
