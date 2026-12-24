use crate::fb::{ViewTransform, SCREEN_H, SCREEN_W};
use std::os::raw::{c_int, c_ulong};
use std::time::Instant;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_SW: u16 = 5;
const SW_LID: u16 = 0;
const KEY_PAGEUP: u16 = 104;
const KEY_PAGEDOWN: u16 = 109;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_UP: u16 = 103;
const KEY_DOWN: u16 = 108;
const KEY_VOLUMEUP: u16 = 115;
const KEY_VOLUMEDOWN: u16 = 114;
const KEY_ENTER: u16 = 28;
#[cfg(test)]
const KEY_POWER: u16 = 116;
const BTN_TOUCH: u16 = 0x14a;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;
const EVIOCGRAB: c_ulong = 0x40044590;

/// 输入设备 fd 设为 close-on-exec：避免子进程（SSH 服务、lipc-wait-event 等）继承已独占抓取的 fd。
/// 否则应用退出后残留子进程仍持有该抓取，后续启动会 EVIOCGRAB EBUSY 且收不到触摸事件。
fn set_cloexec(fd: libc::c_int) {
    unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC); }
}
fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// 创建非阻塞 inotify 实例并监视指定路径（事件驱动热插拔，替代定时扫描）。
/// 返回监听 fd，失败返回 -1（调用方回退到低频轮询）。
fn inotify_watch(path: &str, mask: u32) -> c_int {
    let c = match std::ffi::CString::new(path) { Ok(c) => c, Err(_) => return -1 };
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 { return -1; }
    let wd = unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask) };
    if wd < 0 { unsafe { libc::close(fd); } return -1; }
    fd
}

/// 读干 inotify fd 里已排队的事件；返回是否有事件（不解析具体内容，调用方直接重扫/重读）。
fn drain_inotify(fd: c_int) -> bool {
    if fd < 0 { return false; }
    let mut buf = [0u8; 1024];
    let mut any = false;
    loop {
        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        if n > 0 { any = true; continue; }
        break;
    }
    any
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputEvent { tv_sec: libc::c_long, tv_usec: libc::c_long, type_: u16, code: u16, value: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AbsInfo { value: i32, minimum: i32, maximum: i32, fuzz: i32, flat: i32, resolution: i32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    Tap(i32, i32),
    LongPress(i32, i32),
    SwipeLeft,
    SwipeRight,
    /// 按下后移动超过阈值：发出 DragStart（按下起点），随后每次移动 DragMove（当前位置）
    DragStart(i32, i32),
    DragMove(i32, i32),
    /// 拖拽结束（抬起）；未发生拖拽时仍按 Tap/LongPress 处理
    DragEnd(i32, i32),
    PagePrev,
    PageNext,
}

pub struct Input {
    fd: c_int,
    max_x: i32,
    max_y: i32,
    view: ViewTransform,
    down: bool,
    x: i32,
    y: i32,
    start_x: i32,
    start_y: i32,
    valid_x: bool,
    valid_y: bool,
    down_at: Option<Instant>,
    /// 本次按下是否已进入拖拽（移动超过阈值）
    dragged: bool,
}

fn eviocgabs(abs: u16) -> c_ulong {
    // _IOR('E', 0x40 + abs, struct input_absinfo)
    ((2u64 << 30) | ((std::mem::size_of::<AbsInfo>() as u64) << 16) | ((b'E' as u64) << 8) | (0x40 + abs as u64)) as c_ulong
}

impl Input {
    pub fn open(path: &str, view: ViewTransform) -> Result<Self, String> {
        let cpath = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY) };
        if fd < 0 { return Err(format!("open input {} failed: {}", path, std::io::Error::last_os_error())); }
        set_cloexec(fd);
        let mut max_x = SCREEN_W as i32;
        let mut max_y = SCREEN_H as i32;
        unsafe {
            let mut ax: AbsInfo = std::mem::zeroed();
            if libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_X) as _, &mut ax) == 0 && ax.maximum > 0 { max_x = ax.maximum; }
            let mut ay: AbsInfo = std::mem::zeroed();
            if libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_Y) as _, &mut ay) == 0 && ay.maximum > 0 { max_y = ay.maximum; }
        }
        // 独占触摸输入，避免系统 UI 同时收到点击（若已被其他程序独占则记录错误继续运行）
        let grab = unsafe { libc::ioctl(fd, EVIOCGRAB as _, 1i32) };
        if grab == 0 {
            eprintln!("input {} grabbed exclusively", path);
        } else {
            eprintln!("input {} grab failed: {} (继续共享读取)", path, std::io::Error::last_os_error());
        }
        eprintln!("input {} opened: abs max {}x{}", path, max_x, max_y);
        Ok(Input { fd, max_x, max_y, view, down: false, x: 0, y: 0, start_x: 0, start_y: 0, valid_x: false, valid_y: false, down_at: None, dragged: false })
    }

    /// 重新打开触摸设备：长休眠唤醒后驱动可能重置，旧 fd 不再产生事件时恢复读取。
    /// 先打开新 fd 再关闭旧 fd，避免打开失败时失去输入；关闭旧 fd 后再独占抓取。
    pub fn reopen(&mut self, path: &str) {
        let cpath = match std::ffi::CString::new(path) { Ok(c) => c, Err(_) => return };
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY) };
        if fd < 0 {
            eprintln!("input reopen {} failed: {} (keep old fd)", path, std::io::Error::last_os_error());
            return;
        }
        set_cloexec(fd);
        let mut max_x = SCREEN_W as i32;
        let mut max_y = SCREEN_H as i32;
        unsafe {
            let mut ax: AbsInfo = std::mem::zeroed();
            if libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_X) as _, &mut ax) == 0 && ax.maximum > 0 { max_x = ax.maximum; }
            let mut ay: AbsInfo = std::mem::zeroed();
            if libc::ioctl(fd, eviocgabs(ABS_MT_POSITION_Y) as _, &mut ay) == 0 && ay.maximum > 0 { max_y = ay.maximum; }
        }
        unsafe {
            let _ = libc::ioctl(self.fd, EVIOCGRAB as _, 0i32);
            libc::close(self.fd);
        }
        let grab = unsafe { libc::ioctl(fd, EVIOCGRAB as _, 1i32) };
        self.fd = fd;
        self.max_x = max_x;
        self.max_y = max_y;
        self.down = false;
        self.x = 0; self.y = 0;
        self.start_x = 0; self.start_y = 0;
        self.valid_x = false; self.valid_y = false;
        self.down_at = None;
        self.dragged = false;
        eprintln!("input {} reopened: abs max {}x{} grab={}", path, max_x, max_y, if grab == 0 { "ok" } else { "shared" });
    }

    /// 触摸原始坐标 -> 物理像素（触摸范围通常等于物理分辨率）-> 逻辑设计坐标（反向抵消等比缩放/居中）。
    fn scale_x(&self, raw: i32) -> i32 {
        let phys_w = self.view.phys_w.max(1.0);
        let px = if (self.max_x as f32 - phys_w).abs() < 1.5 { raw as f32 } else { raw as f32 * phys_w / self.max_x.max(1) as f32 };
        self.view.logical_from_phys(px, 0.0).0
    }
    fn scale_y(&self, raw: i32) -> i32 {
        let phys_h = self.view.phys_h.max(1.0);
        let py = if (self.max_y as f32 - phys_h).abs() < 1.5 { raw as f32 } else { raw as f32 * phys_h / self.max_y.max(1) as f32 };
        self.view.logical_from_phys(0.0, py).1
    }

    fn start_press(&mut self) {
        if !self.down {
            self.down = true;
            self.start_x = self.x;
            self.start_y = self.y;
            self.valid_x = false;
            self.valid_y = false;
            self.dragged = false;
            self.down_at = Some(Instant::now());
            eprintln!("press t={} x={} y={}", now_ms(), self.x, self.y);
        }
    }

    /// 按下后移动超过 28px 进入拖拽：首次返回 DragStart(按下起点)，之后每次移动返回 DragMove。
    fn maybe_drag_event(&mut self) -> Option<UiEvent> {
        if !self.down { return None; }
        let dx = self.x - self.start_x;
        let dy = self.y - self.start_y;
        if !self.dragged {
            if dx.abs() > 28 || dy.abs() > 28 {
                self.dragged = true;
                return Some(UiEvent::DragStart(self.start_x, self.start_y));
            }
            return None;
        }
        Some(UiEvent::DragMove(self.x, self.y))
    }

    fn finish_press(&mut self) -> Option<UiEvent> {
        if !self.down { // some stacks only deliver BTN_TOUCH release
            self.down = false;
            return None;
        }
        self.down = false;
        let held = self.down_at.take().map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
        // 若按下后没有收到新的坐标事件，则用当前坐标作为起点
        if !self.valid_x { self.start_x = self.x; }
        if !self.valid_y { self.start_y = self.y; }
        let dx = self.x - self.start_x;
        let dy = self.y - self.start_y;
        let (sx, sy) = (self.start_x, self.start_y);
        eprintln!("release t={} sx={} sy={} x={} y={} held={}ms", now_ms(), sx, sy, self.x, self.y, held);
        self.start_x = 0; self.start_y = 0; self.valid_x = false; self.valid_y = false;
        if self.dragged {
            self.dragged = false;
            return Some(UiEvent::DragEnd(self.x, self.y));
        }
        if dx.abs() > 140 && dx.abs() > dy.abs() * 2 {
            return Some(if dx < 0 { UiEvent::SwipeLeft } else { UiEvent::SwipeRight });
        }
        if dx.abs() < 60 && dy.abs() < 60 {
            if held >= 600 {
                eprintln!("longpress at {},{} (held {}ms)", sx, sy, held);
                return Some(UiEvent::LongPress(sx, sy));
            }
            eprintln!("tap at {},{} (raw max {}x{})", sx, sy, self.max_x, self.max_y);
            return Some(UiEvent::Tap(sx, sy));
        }
        None
    }

    /// 触摸设备 fd，供主循环与电源事件管道一起 poll。
    pub fn fd(&self) -> c_int {
        self.fd
    }

    /// 读取并处理一个 evdev 事件（调用前 fd 必须可读）。
    pub fn read_event(&mut self) -> Option<UiEvent> {
        let mut ev = InputEvent::default();
        let n = unsafe { libc::read(self.fd, &mut ev as *mut InputEvent as *mut libc::c_void, std::mem::size_of::<InputEvent>()) };
        if n != std::mem::size_of::<InputEvent>() as isize { return None; }
        match (ev.type_, ev.code) {
            (EV_ABS, ABS_MT_POSITION_X) | (EV_ABS, ABS_X) => {
                self.x = self.scale_x(ev.value);
                if self.down {
                    if !self.valid_x { self.start_x = self.x; self.valid_x = true; }
                } else {
                    self.start_x = self.x;
                }
                if let Some(e) = self.maybe_drag_event() { return Some(e); }
            }
            (EV_ABS, ABS_MT_POSITION_Y) | (EV_ABS, ABS_Y) => {
                self.y = self.scale_y(ev.value);
                if self.down {
                    if !self.valid_y { self.start_y = self.y; self.valid_y = true; }
                } else {
                    self.start_y = self.y;
                }
                if let Some(e) = self.maybe_drag_event() { return Some(e); }
            }
            (EV_ABS, ABS_MT_TRACKING_ID) => {
                if ev.value >= 0 { self.start_press(); } else { return self.finish_press(); }
            }
            (EV_KEY, BTN_TOUCH) => {
                if ev.value == 1 { self.start_press(); } else if ev.value == 0 { return self.finish_press(); }
            }
            (EV_SYN, _) | _ => {}
        }
        None
    }

    /// 一次读干当前已就绪的触摸事件：连续点击在刷新期间排队时全部取出逐条应用，避免只落一次。
    pub fn drain_events(&mut self) -> Vec<UiEvent> {
        let mut out = Vec::new();
        for _ in 0..256 {
            let mut pfd = libc::pollfd { fd: self.fd, events: libc::POLLIN, revents: 0 };
            let r = unsafe { libc::poll(&mut pfd, 1, 0) };
            if r <= 0 || (pfd.revents & libc::POLLIN) == 0 { break; }
            if let Some(ev) = self.read_event() { out.push(ev); }
        }
        out
    }

    /// 仅等待触摸设备（保留给不使用电源事件的调用方）。
    #[allow(dead_code)]
    pub fn wait_event(&mut self, timeout_ms: i32) -> Option<UiEvent> {
        let mut pfd = libc::pollfd { fd: self.fd, events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if r <= 0 { return None; }
        self.read_event()
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            let _ = libc::ioctl(self.fd, EVIOCGRAB as _, 0i32);
            libc::close(self.fd);
        }
    }
}

fn eviocgbit(ev: u16, len: usize) -> c_ulong {
    ((2u64 << 30) | ((len as u64) << 16) | ((b'E' as u64) << 8) | (0x20 + ev as u64)) as c_ulong
}

fn eviocgname(len: usize) -> c_ulong {
    ((2u64 << 30) | ((len as u64) << 16) | ((b'E' as u64) << 8) | 0x06) as c_ulong
}

fn eviocgsw(len: usize) -> c_ulong {
    ((2u64 << 30) | ((len as u64) << 16) | ((b'E' as u64) << 8) | 0x1b) as c_ulong
}

fn bit_is_set(bits: &[u8], code: u16) -> bool {
    let i = code as usize;
    i / 8 < bits.len() && (bits[i / 8] & (1u8 << (i % 8))) != 0
}

fn read_evdev_name(fd: c_int) -> String {
    let mut buf = [0u8; 128];
    let r = unsafe { libc::ioctl(fd, eviocgname(buf.len()) as _, buf.as_mut_ptr()) };
    if r > 0 {
        let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..n]).trim().to_string()
    } else {
        String::new()
    }
}

fn event_device_paths() -> Vec<String> {
    let mut v: Vec<(u32, String)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/input") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(num_s) = name.strip_prefix("event") {
                if let Ok(num) = num_s.parse::<u32>() {
                    v.push((num, format!("/dev/input/{}", name)));
                }
            }
        }
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// 翻页键映射：内置实体键（PageUp/PageDown、左右键）与蓝牙翻页器常见键码
/// （方向键、音量键、AB Shutter 等遥控的 VolumeUp/Enter）统一映射为上一页/下一页。
/// 只处理按下（value=1），忽略抬起与自动重复。
pub fn key_code_event(code: u16, value: i32) -> Option<UiEvent> {
    if value != 1 { return None; }
    match code {
        KEY_PAGEUP | KEY_LEFT | KEY_UP | KEY_VOLUMEUP => Some(UiEvent::PagePrev),
        KEY_PAGEDOWN | KEY_RIGHT | KEY_DOWN | KEY_VOLUMEDOWN | KEY_ENTER => Some(UiEvent::PageNext),
        _ => None,
    }
}

fn is_bluetooth_keyboard_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    ["bluetooth", "keyboard", "remote", "shutter", "yichip", "hid", "bt-", "bt_", " bt "]
        .iter().any(|k| l.contains(k))
}

struct KeyDev {
    fd: c_int,
    path: String,
    name: String,
    grabbed: bool,
    has_prev: bool,
    has_next: bool,
    is_bt: bool,
}

fn event_bustype(path: &str) -> Option<u32> {
    let name = path.rsplit('/').next()?;
    let s = std::fs::read_to_string(format!("/sys/class/input/{}/device/id/bustype", name)).ok()?;
    u32::from_str_radix(s.trim(), 16).ok()
}

fn open_key_device(path: &str, bt_enabled: bool) -> Option<KeyDev> {
    let cpath = std::ffi::CString::new(path).ok()?;
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    if fd < 0 { return None; }
    set_cloexec(fd);
    let mut bits = [0u8; 96];
    let r = unsafe { libc::ioctl(fd, eviocgbit(EV_KEY, bits.len()) as _, bits.as_mut_ptr()) };
    if r < 0 {
        unsafe { libc::close(fd); }
        return None;
    }
    let has_prev = bit_is_set(&bits, KEY_PAGEUP) || bit_is_set(&bits, KEY_LEFT)
        || bit_is_set(&bits, KEY_UP) || bit_is_set(&bits, KEY_VOLUMEUP);
    let has_next = bit_is_set(&bits, KEY_PAGEDOWN) || bit_is_set(&bits, KEY_RIGHT)
        || bit_is_set(&bits, KEY_DOWN) || bit_is_set(&bits, KEY_VOLUMEDOWN) || bit_is_set(&bits, KEY_ENTER);
    if !(has_prev || has_next) {
        unsafe { libc::close(fd); }
        return None;
    }
    let name = read_evdev_name(fd);
    // BUS_BLUETOOTH=5；kindle-hid-passthrough 的 UHID 设备按名称识别
    let is_bt = event_bustype(path) == Some(5) || is_bluetooth_keyboard_name(&name);
    if is_bt && !bt_enabled {
        unsafe { libc::close(fd); }
        return None;
    }
    let grab = unsafe { libc::ioctl(fd, EVIOCGRAB as _, 1i32) };
    Some(KeyDev { fd, path: path.to_string(), name, grabbed: grab == 0, has_prev, has_next, is_bt })
}

/// 翻页键监听：支持多个设备同时工作，热插拔优先用 /dev/input 的 inotify 事件驱动
/// （不可用时回退到 10 秒周期扫描），避免待机时每 2 秒唤醒一次 CPU。
/// 覆盖内置实体键（fsr_keypad/gpiokey/gpio-keys/kindle-input-pt）与蓝牙翻页器
/// （通过 HID/UHID 暴露的键盘或媒体遥控设备）；独占读取避免框架重复响应。
pub struct KeyWatcher {
    devs: Vec<KeyDev>,
    last_scan: Option<Instant>,
    bt_enabled: bool,
    /// /dev/input inotify 监听 fd（-1 表示不可用，回退到 10s 周期扫描）
    hot_fd: c_int,
}

const KEY_SCAN_FALLBACK_SECS: u64 = 10;

impl KeyWatcher {
    pub fn discover() -> Self {
        let hot_fd = inotify_watch(
            "/dev/input",
            libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB | libc::IN_MOVED_TO | libc::IN_MOVED_FROM,
        );
        if hot_fd < 0 { eprintln!("keys: inotify unavailable, fallback to {}s hotplug scan", KEY_SCAN_FALLBACK_SECS); }
        let mut w = KeyWatcher { devs: Vec::new(), last_scan: None, bt_enabled: true, hot_fd };
        w.rescan(true);
        w
    }

    pub fn hotplug_fd(&self) -> c_int { self.hot_fd }

    /// 主循环收到 inotify 可读：读干事件并立即重扫设备（新插入的蓝牙翻页器无需等周期扫描）。
    pub fn drain_hotplug(&mut self) -> bool {
        if self.hot_fd < 0 { return false; }
        if drain_inotify(self.hot_fd) { self.rescan(false); true } else { false }
    }

    /// inotify fd 异常（极少见）：关闭并回退到周期扫描，避免 poll 空转。
    pub fn close_hotplug(&mut self) {
        if self.hot_fd >= 0 {
            unsafe { libc::close(self.hot_fd); }
            self.hot_fd = -1;
            self.last_scan = Some(Instant::now());
        }
    }

    /// 运行时开关蓝牙翻页器监听：关闭时释放并忽略蓝牙/HID 键盘设备，保留内置实体翻页键。
    pub fn set_bt_enabled(&mut self, enabled: bool) {
        if self.bt_enabled == enabled { return; }
        self.bt_enabled = enabled;
        self.last_scan = None;
        self.rescan(false);
        eprintln!("keys: bluetooth page turner {}", if enabled { "enabled" } else { "disabled" });
    }

    fn rescan(&mut self, initial: bool) {
        self.last_scan = Some(Instant::now());
        let paths = event_device_paths();
        let before = self.devs.len();
        let mut kept = Vec::new();
        for d in self.devs.drain(..) {
            let keep = paths.iter().any(|p| p == &d.path) && (!d.is_bt || self.bt_enabled);
            if keep {
                kept.push(d);
            } else {
                if d.grabbed { unsafe { let _ = libc::ioctl(d.fd, EVIOCGRAB as _, 0i32); } }
                unsafe { libc::close(d.fd); }
                eprintln!("keys: removed {}{}", d.path, if d.is_bt { " (bluetooth)" } else { "" });
            }
        }
        self.devs = kept;
        for path in paths {
            if self.devs.iter().any(|d| d.path == path) { continue; }
            if let Some(d) = open_key_device(&path, self.bt_enabled) {
                let kind = if d.is_bt { " (bluetooth/remote)" } else { "" };
                eprintln!("keys: opened {} name={} prev={} next={} grab={}{}",
                    d.path, d.name, d.has_prev, d.has_next, if d.grabbed { "ok" } else { "shared" }, kind);
                self.devs.push(d);
            }
        }
        if initial && self.devs.is_empty() {
            eprintln!("keys: no page-turn key device found (hotplug scan enabled)");
        } else if !initial && self.devs.len() != before {
            eprintln!("keys: active devices={}", self.devs.len());
        }
    }

    /// 主循环周期调用：仅在 inotify 不可用时做低频兜底扫描（发现蓝牙翻页器连接/断开）。
    pub fn rescan_if_due(&mut self) {
        if !self.bt_enabled || self.hot_fd >= 0 { return; }
        let due = self.last_scan.map(|t| t.elapsed() >= std::time::Duration::from_secs(KEY_SCAN_FALLBACK_SECS)).unwrap_or(true);
        if due { self.rescan(false); }
    }

    /// 距离下一次兜底扫描的毫秒数，供主循环 poll 超时使用；inotify 可用时不产生定时唤醒。
    pub fn next_scan_ms(&self) -> Option<i32> {
        if !self.bt_enabled || self.hot_fd >= 0 { return None; }
        let t = self.last_scan?;
        let remain = (KEY_SCAN_FALLBACK_SECS * 1000) as i64 - t.elapsed().as_millis() as i64;
        Some(remain.clamp(100, (KEY_SCAN_FALLBACK_SECS * 1000) as i64) as i32)
    }

    pub fn fds(&self) -> Vec<c_int> {
        self.devs.iter().map(|d| d.fd).collect()
    }

    pub fn read_event_at(&mut self, idx: usize) -> Option<UiEvent> {
        let fd = match self.devs.get(idx) { Some(d) => d.fd, None => return None };
        for _ in 0..16 {
            let mut ev = InputEvent::default();
            let n = unsafe { libc::read(fd, &mut ev as *mut InputEvent as *mut libc::c_void, std::mem::size_of::<InputEvent>()) };
            if n != std::mem::size_of::<InputEvent>() as isize { return None; }
            if ev.type_ == EV_KEY {
                if let Some(u) = key_code_event(ev.code, ev.value) {
                    eprintln!("keys: code={} value={} -> {:?}", ev.code, ev.value, u);
                    return Some(u);
                }
            }
        }
        None
    }

    pub fn reopen(&mut self) {
        for d in self.devs.drain(..) {
            if d.grabbed { unsafe { let _ = libc::ioctl(d.fd, EVIOCGRAB as _, 0i32); } }
            unsafe { libc::close(d.fd); }
        }
        if self.hot_fd < 0 {
            self.hot_fd = inotify_watch(
                "/dev/input",
                libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB | libc::IN_MOVED_TO | libc::IN_MOVED_FROM,
            );
        } else {
            drain_inotify(self.hot_fd);
        }
        self.rescan(true);
    }
}

impl Drop for KeyWatcher {
    fn drop(&mut self) {
        for d in self.devs.drain(..) {
            if d.grabbed { unsafe { let _ = libc::ioctl(d.fd, EVIOCGRAB as _, 0i32); } }
            unsafe { libc::close(d.fd); }
        }
        if self.hot_fd >= 0 { unsafe { libc::close(self.hot_fd); } }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HallEvent {
    CoverClosed,
    CoverOpened,
}

fn query_sw_lid(fd: c_int) -> Option<bool> {
    let mut bits: libc::c_ulong = 0;
    let len = std::mem::size_of::<libc::c_ulong>();
    let r = unsafe { libc::ioctl(fd, eviocgsw(len) as _, &mut bits) };
    if r < 0 { None } else { Some((bits & 1) != 0) }
}

fn find_hall_input() -> Option<(String, c_int, String, Option<bool>)> {
    let mut matches: Vec<(u8, String, c_int, String, Option<bool>)> = Vec::new();
    for path in event_device_paths() {
        let cpath = match std::ffi::CString::new(path.as_str()) { Ok(c) => c, Err(_) => continue };
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
        if fd < 0 { continue; }
        let mut bits = [0u8; 8];
        let r = unsafe { libc::ioctl(fd, eviocgbit(EV_SW, bits.len()) as _, bits.as_mut_ptr()) };
        if r < 0 || !bit_is_set(&bits, SW_LID) {
            unsafe { libc::close(fd); }
            continue;
        }
        let name = read_evdev_name(fd);
        let lower = name.to_ascii_lowercase();
        // Oasis 2/3 同时有 hall_sensor_disp 和 hall_sensor_usb：优先 disp 显示合盖传感器，排除 usb 霍尔
        let prio = if lower.contains("disp") { 0 }
            else if lower.contains("hall") && !lower.contains("usb") { 1 }
            else if !lower.contains("usb") { 2 }
            else { 3 };
        let init = query_sw_lid(fd);
        matches.push((prio, path, fd, name, init));
    }
    matches.sort_by_key(|m| m.0);
    let mut chosen: Option<(String, c_int, String, Option<bool>)> = None;
    for (prio, path, fd, name, init) in matches {
        if chosen.is_none() {
            chosen = Some((path, fd, name, init));
            let _ = prio;
        } else {
            unsafe { libc::close(fd); }
        }
    }
    chosen
}

/// 霍尔传感器监听：
/// - Oasis 2/3 等有 hall_sensor_disp 输入设备的机型：读取 EV_SW / SW_LID（1=合盖）。
/// - Voyage / Oasis 1 等只有 wario_hall sysfs 的机型：首次读到的值视为“开盖”基线，
///   之后偏离基线视为合盖（兼容不同主板的 GPIO 极性），恢复基线视为开盖。
/// 支持 LEGADO_HALL_FILE 环境变量覆盖 sysfs 路径，便于测试。
/// 仅支持 sysfs 霍尔传感器的机型：改为 5 秒兜底轮询 + inotify 即时感知（原先每 500ms 唤醒一次）。
pub const HALL_SYSFS_POLL_MS: i32 = 5000;

pub struct HallWatcher {
    fd: c_int,
    path: String,
    name: String,
    sysfs_path: Option<String>,
    sysfs_baseline: Option<String>,
    closed: bool,
    is_input: bool,
    /// sysfs 文件的 inotify 监听 fd（-1 表示不可用，仅靠兜底轮询）
    notify_fd: c_int,
}

impl HallWatcher {
    pub fn discover() -> Self {
        let mut w = HallWatcher { fd: -1, path: String::new(), name: String::new(), sysfs_path: None, sysfs_baseline: None, closed: false, is_input: false, notify_fd: -1 };
        if let Ok(envp) = std::env::var("LEGADO_HALL_FILE") {
            let p = envp.trim();
            if !p.is_empty() {
                if let Ok(s) = std::fs::read_to_string(p) {
                    let base = s.trim().to_string();
                    eprintln!("hall: sysfs {} baseline={} (treated as open)", p, base);
                    w.sysfs_path = Some(p.to_string());
                    w.sysfs_baseline = Some(base);
                    w.notify_fd = inotify_watch(p, libc::IN_MODIFY | libc::IN_ATTRIB | libc::IN_CLOSE_WRITE);
                    return w;
                }
            }
        }
        if let Some((path, fd, name, init)) = find_hall_input() {
            let closed = init.unwrap_or(false);
            let state = match init { Some(true) => "closed", Some(false) => "open", None => "unknown" };
            eprintln!("hall: input {} name={} initial={} (SW_LID)", path, name, state);
            w.fd = fd;
            w.path = path;
            w.name = name;
            w.closed = closed;
            w.is_input = true;
            return w;
        }
        for cand in ["/sys/devices/system/wario_hall/wario_hall0/hall_detect", "/sys/class/switch/lid/state", "/sys/class/switch/hall/state"] {
            if let Ok(s) = std::fs::read_to_string(cand) {
                let base = s.trim().to_string();
                eprintln!("hall: sysfs {} baseline={} (treated as open)", cand, base);
                w.sysfs_path = Some(cand.to_string());
                w.sysfs_baseline = Some(base);
                w.notify_fd = inotify_watch(cand, libc::IN_MODIFY | libc::IN_ATTRIB | libc::IN_CLOSE_WRITE);
                return w;
            }
        }
        eprintln!("hall: no hall sensor found");
        w
    }

    pub fn fd(&self) -> c_int { if self.is_input { self.fd } else { -1 } }
    pub fn is_closed(&self) -> bool { self.closed }
    pub fn sysfs_poll_needed(&self) -> bool { self.sysfs_path.is_some() }
    pub fn notify_fd(&self) -> c_int { self.notify_fd }
    /// 读干 sysfs inotify 事件（具体状态由下一轮 poll_sysfs 统一读取判断）。
    pub fn drain_notify(&mut self) { if self.notify_fd >= 0 { drain_inotify(self.notify_fd); } }
    /// inotify fd 异常：关闭并只保留 5s 兜底轮询。
    pub fn close_notify(&mut self) {
        if self.notify_fd >= 0 { unsafe { libc::close(self.notify_fd); } self.notify_fd = -1; }
    }

    pub fn read_event(&mut self) -> Option<HallEvent> {
        if self.fd < 0 { return None; }
        for _ in 0..16 {
            let mut ev = InputEvent::default();
            let n = unsafe { libc::read(self.fd, &mut ev as *mut InputEvent as *mut libc::c_void, std::mem::size_of::<InputEvent>()) };
            if n != std::mem::size_of::<InputEvent>() as isize { return None; }
            if ev.type_ == EV_SW && ev.code == SW_LID {
                let new_closed = ev.value != 0;
                if new_closed != self.closed {
                    self.closed = new_closed;
                    eprintln!("hall: SW_LID value={} -> {}", ev.value, if new_closed { "closed" } else { "open" });
                    return Some(if new_closed { HallEvent::CoverClosed } else { HallEvent::CoverOpened });
                }
            }
        }
        None
    }

    pub fn poll_sysfs(&mut self) -> Option<HallEvent> {
        let path = self.sysfs_path.clone()?;
        let base = self.sysfs_baseline.clone()?;
        let val = std::fs::read_to_string(&path).ok()?.trim().to_string();
        let new_closed = val != base;
        if new_closed != self.closed {
            self.closed = new_closed;
            eprintln!("hall: sysfs {} value={} -> {}", path, val, if new_closed { "closed" } else { "open" });
            return Some(if new_closed { HallEvent::CoverClosed } else { HallEvent::CoverOpened });
        }
        None
    }

    pub fn reopen(&mut self) {
        if !self.is_input { return; }
        if self.fd >= 0 { unsafe { libc::close(self.fd); } }
        self.fd = -1;
        if let Some((path, fd, name, init)) = find_hall_input() {
            self.fd = fd;
            self.path = path;
            self.name = name;
            if let Some(c) = init { self.closed = c; }
            eprintln!("hall: reopened {} name={} closed={}", self.path, self.name, self.closed);
        } else {
            eprintln!("hall: reopen failed (input hall sensor missing)");
        }
    }
}

impl Drop for HallWatcher {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd); }
        }
        if self.notify_fd >= 0 {
            unsafe { libc::close(self.notify_fd); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_codes_map_to_page_events() {
        assert_eq!(key_code_event(KEY_PAGEUP, 1), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event(KEY_PAGEDOWN, 1), Some(UiEvent::PageNext));
        assert_eq!(key_code_event(KEY_LEFT, 1), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event(KEY_RIGHT, 1), Some(UiEvent::PageNext));
        assert_eq!(key_code_event(KEY_PAGEUP, 0), None);
        assert_eq!(key_code_event(KEY_PAGEUP, 2), None);
        assert_eq!(key_code_event(KEY_POWER, 1), None);
        // 蓝牙翻页器常见键码：方向键 / 音量键 / AB Shutter 的 VolumeUp+Enter
        assert_eq!(key_code_event(KEY_UP, 1), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event(KEY_VOLUMEUP, 1), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event(KEY_DOWN, 1), Some(UiEvent::PageNext));
        assert_eq!(key_code_event(KEY_VOLUMEDOWN, 1), Some(UiEvent::PageNext));
        assert_eq!(key_code_event(KEY_ENTER, 1), Some(UiEvent::PageNext));
        assert!(is_bluetooth_keyboard_name("YiChip BT Keyboard"));
        assert!(is_bluetooth_keyboard_name("Bluetooth Remote"));
        assert!(!is_bluetooth_keyboard_name("gpio-keys"));
    }

    #[test]
    fn key_capability_bit_is_little_endian() {
        // KEY=2100 0 0 0 对应 PAGEUP(104)/PAGEDOWN(109)：104/8=13 字节 bit0，109/8=13 字节 bit5
        let mut bits = [0u8; 96];
        bits[104 / 8] |= 1 << (104 % 8);
        bits[109 / 8] |= 1 << (109 % 8);
        assert!(bit_is_set(&bits, KEY_PAGEUP));
        assert!(bit_is_set(&bits, KEY_PAGEDOWN));
        assert!(!bit_is_set(&bits, KEY_LEFT));
        assert!(!bit_is_set(&bits, KEY_RIGHT));
    }
}

