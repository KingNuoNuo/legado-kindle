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

/// 各机型前置灯/暖光 sysfs 路径（参考 KOReader device.lua 的 fl_intensity_files / warmth_intensity_files）。
/// LIPC 负责常规读写（powerd 知道各机型硬件曲线）；sysfs 路径用于关灯补写和 LIPC 读取失败时兜底。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlPaths {
    /// 0 档能否由 powerd 真正关灯（<=PW3/Voyage 为 false：0 需映射为 lipc 1 档并手动写 sysfs 0）
    pub can_turn_off: bool,
    pub intensity: &'static [&'static str],
    pub warmth: &'static [&'static str],
}

const NO_PATHS: &[&str] = &[];
const FL_PATHS_PW3: &[&str] = &["/sys/class/backlight/max77696-bl/brightness"];
const FL_PATHS_BL: &[&str] = &["/sys/class/backlight/bl/brightness"];
const FL_PATHS_MAX77796: &[&str] = &["/sys/class/backlight/max77796-bl/brightness"];
const FL_PATHS_LM3697: &[&str] = &["/sys/class/backlight/lm3697-bl1/brightness"];
const FL_PATHS_LM3697_WARM: &[&str] = &["/sys/class/backlight/lm3697-bl0/brightness"];
const FL_PATHS_FP9966: &[&str] = &["/sys/class/backlight/fp9966-bl1/brightness"];
const FL_PATHS_FP9966_WARM: &[&str] = &["/sys/class/backlight/fp9966-bl0/brightness"];
const FL_PATHS_FP9967: &[&str] = &["/sys/class/backlight/fp9967-bl1/brightness"];
const FL_PATHS_FP9967_WARM: &[&str] = &["/sys/class/backlight/fp9967-bl0/brightness"];
const FL_PATHS_SCRIBE3: &[&str] = &["/sys/class/backlight/fp9967-bl0/brightness", "/sys/class/backlight/fp9967-bl3/brightness"];
const FL_PATHS_SCRIBE3_WARM: &[&str] = &["/sys/class/backlight/fp9967-bl1/brightness", "/sys/class/backlight/fp9967-bl2/brightness"];

pub fn paths_for_model(id: &str) -> FlPaths {
    match id {
        // 老机型：lipc 0 档并非真正关灯（KOReader canTurnFrontlightOff = no）
        "pw1" => FlPaths { can_turn_off: false, intensity: &["/sys/devices/system/fl_tps6116x/fl_tps6116x0/fl_intensity"], warmth: NO_PATHS },
        "voyage" | "pw3" => FlPaths { can_turn_off: false, intensity: FL_PATHS_PW3, warmth: NO_PATHS },
        "pw2" => FlPaths { can_turn_off: false, intensity: FL_PATHS_PW3, warmth: NO_PATHS },
        "oasis1" => FlPaths { can_turn_off: true, intensity: FL_PATHS_PW3, warmth: NO_PATHS },
        "pw4" | "kt4" => FlPaths { can_turn_off: true, intensity: FL_PATHS_BL, warmth: NO_PATHS },
        "oasis2" => FlPaths { can_turn_off: true, intensity: FL_PATHS_MAX77796, warmth: NO_PATHS },
        "oasis3" => FlPaths { can_turn_off: true, intensity: FL_PATHS_LM3697, warmth: FL_PATHS_LM3697_WARM },
        "pw5" | "pw5se" | "kt5" => FlPaths { can_turn_off: true, intensity: FL_PATHS_FP9966, warmth: FL_PATHS_FP9966_WARM },
        "pw6" | "kt6" => FlPaths { can_turn_off: true, intensity: FL_PATHS_FP9967, warmth: FL_PATHS_FP9967_WARM },
        "scribe1" | "scribe2" => FlPaths { can_turn_off: true, intensity: FL_PATHS_FP9966, warmth: FL_PATHS_FP9966_WARM },
        "scribe3" => FlPaths { can_turn_off: true, intensity: FL_PATHS_SCRIBE3, warmth: FL_PATHS_SCRIBE3_WARM },
        // pw7/kt7：KOReader 尚未收录前光路径，暂只用 LIPC；拿到真机 sysfs 再补
        _ => FlPaths { can_turn_off: true, intensity: NO_PATHS, warmth: NO_PATHS },
    }
}

static FL_PATHS: std::sync::OnceLock<FlPaths> = std::sync::OnceLock::new();

/// 机型探测完成后调用一次（main 在 App::new / start_preload 之前）；未调用时按通用模式工作。
pub fn configure(model_id: &str) {
    let _ = FL_PATHS.set(paths_for_model(model_id));
}

fn current_paths() -> FlPaths {
    FL_PATHS.get().copied().unwrap_or(FlPaths { can_turn_off: true, intensity: NO_PATHS, warmth: NO_PATHS })
}

fn first_sysfs_value(files: &[&str]) -> Option<i32> {
    for p in files {
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = s.trim().parse::<i32>() { return Some(v); }
        }
    }
    None
}

fn write_sysfs_zero(files: &[&str]) {
    for p in files {
        if std::path::Path::new(p).is_file() { let _ = std::fs::write(p, b"0"); }
    }
}

/// 把 UI 档位换算为写入 powerd 的 lipc 档位；第二个返回值表示需要额外写 sysfs 强制关灯。
fn lipc_intensity_for(v: i32, can_turn_off: bool) -> (i32, bool) {
    if can_turn_off { (v.max(0), false) }
    else if v > 0 { ((v - 1).max(0), false) }
    else { (0, true) }
}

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

/// 写入 powerd 整数属性（例如 preventScreenSaver=1 阻止自动休眠/屏保）。
pub fn set_powerd_int(name: &str, value: i32) -> Result<(), String> {
    let value = value.to_string();
    exec_lipc(SET_BIN, &[PUBLISHER, name, &value], false).map(|_| ())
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
    let p = current_paths();
    let lipc = read_prop("flIntensity");
    if p.can_turn_off {
        lipc.or_else(|| first_sysfs_value(p.intensity))
    } else {
        // 老机型：lipc 0 不一定是真关灯，读 sysfs 区分；正常值在 lipc 基础上 +1（零档为合成档）
        match lipc {
            Some(v) if v > 0 => Some(v + 1),
            Some(_) => {
                let sys = first_sysfs_value(p.intensity).unwrap_or(0);
                Some(if sys != 0 { 1 } else { 0 })
            }
            None => first_sysfs_value(p.intensity),
        }
    }
}

pub fn read_max_intensity() -> Option<i32> {
    read_prop("flMaxIntensity")
        .filter(|v| (1..=255).contains(v))
        .map(|m| if current_paths().can_turn_off { m } else { m + 1 })
}

pub fn set_intensity(v: i32) -> Result<(), String> {
    let p = current_paths();
    let (lipc_v, force_off) = lipc_intensity_for(v, p.can_turn_off);
    let r = lipc_set_int(PUBLISHER, "flIntensity", lipc_v);
    if force_off {
        // 真关灯：除 lipc 0 外把该机型的亮度与暖光通道都写 0（老机型 lipc 0 并非真正关灯）
        write_sysfs_zero(p.intensity);
        write_sysfs_zero(p.warmth);
    }
    r.map_err(|e| format!("flIntensity={} -> {}", lipc_v, e))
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
    // v == 0 时的 sysfs 强制关灯已由 set_intensity 按机型路径处理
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

    #[test]
    fn model_paths_match_kindle_layout() {
        let s3 = paths_for_model("scribe3");
        assert!(s3.can_turn_off);
        assert_eq!(s3.intensity.len(), 2);
        assert!(s3.warmth.iter().any(|p| p.contains("fp9967-bl2")));
        assert!(paths_for_model("pw6").intensity[0].contains("fp9967-bl1"));
        assert!(paths_for_model("pw5").intensity[0].contains("fp9966-bl1"));
        assert!(paths_for_model("oasis3").warmth[0].contains("lm3697-bl0"));
        assert!(!paths_for_model("pw3").can_turn_off);
        assert!(!paths_for_model("voyage").can_turn_off);
        assert!(paths_for_model("oasis1").can_turn_off);
        assert!(paths_for_model("pw7").intensity.is_empty());
    }

    #[test]
    fn legacy_models_use_synthetic_zero_step() {
        assert_eq!(lipc_intensity_for(0, false), (0, true));
        assert_eq!(lipc_intensity_for(1, false), (0, false));
        assert_eq!(lipc_intensity_for(25, false), (24, false));
        assert_eq!(lipc_intensity_for(0, true), (0, false));
        assert_eq!(lipc_intensity_for(24, true), (24, false));
    }
}
