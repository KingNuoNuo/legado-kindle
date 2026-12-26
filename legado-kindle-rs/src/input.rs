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

/// 触摸原始轴值 -> 物理像素（触摸范围通常等于物理分辨率；不一致时按比例缩放）。
fn raw_to_phys(raw: i32, max: i32, phys: f32) -> f32 {
    let phys = phys.max(1.0);
    if (max as f32 - phys).abs() < 1.5 { raw as f32 } else { raw as f32 * phys / max.max(1) as f32 }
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
        let px = raw_to_phys(raw, self.max_x, self.view.phys_w);
        self.view.logical_from_phys(px, 0.0).0
    }
    fn scale_y(&self, raw: i32) -> i32 {
        let py = raw_to_phys(raw, self.max_y, self.view.phys_h);
        self.view.logical_from_phys(0.0, py).1
    }
    /// 横屏逻辑坐标（1696×1272）：原始 X 轴决定横屏逻辑 y，原始 Y 轴决定横屏逻辑 x，
    /// 与 Canvas::set_landscape / Framebuffer::transpose_landscape_to_portrait_dir 的旋转方向一致
    ///（左横原始 Y 与逻辑 x 反向，右横原始 X 与逻辑 y 反向）。
    fn scale_y_landscape(&self, raw_x: i32) -> i32 {
        let px = raw_to_phys(raw_x, self.max_x, self.view.phys_w);
        self.view.landscape_logical_for_dir(crate::fb::orientation(), px, 0.0).1
    }
    fn scale_x_landscape(&self, raw_y: i32) -> i32 {
        let py = raw_to_phys(raw_y, self.max_y, self.view.phys_h);
        self.view.landscape_logical_for_dir(crate::fb::orientation(), 0.0, py).0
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
        if let Some(ev) = classify_swipe(dx, dy) {
            return Some(ev);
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
        let land = crate::fb::is_landscape();
        match (ev.type_, ev.code) {
            (EV_ABS, ABS_MT_POSITION_X) | (EV_ABS, ABS_X) => {
                if land {
                    // 横屏：原始 X 轴对应横屏逻辑 y
                    self.y = self.scale_y_landscape(ev.value);
                    if self.down {
                        if !self.valid_y { self.start_y = self.y; self.valid_y = true; }
                    } else {
                        self.start_y = self.y;
                    }
                } else {
                    self.x = self.scale_x(ev.value);
                    if self.down {
                        if !self.valid_x { self.start_x = self.x; self.valid_x = true; }
                    } else {
                        self.start_x = self.x;
                    }
                }
                if let Some(e) = self.maybe_drag_event() { return Some(e); }
            }
            (EV_ABS, ABS_MT_POSITION_Y) | (EV_ABS, ABS_Y) => {
                if land {
                    // 横屏：原始 Y 轴对应横屏逻辑 x（方向与竖屏 y 相反）
                    self.x = self.scale_x_landscape(ev.value);
                    if self.down {
                        if !self.valid_x { self.start_x = self.x; self.valid_x = true; }
                    } else {
                        self.start_x = self.x;
                    }
                } else {
                    self.y = self.scale_y(ev.value);
                    if self.down {
                        if !self.valid_y { self.start_y = self.y; self.valid_y = true; }
                    } else {
                        self.start_y = self.y;
                    }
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

/// 滑动方向判定：dx/dy 已是当前方向的逻辑坐标差（横屏时输入层直接映射到 1696×1272 逻辑坐标，
/// 与 Canvas::set_landscape 使用同一旋转方向），这里只按横向位移判断翻页。
fn classify_swipe(dx: i32, dy: i32) -> Option<UiEvent> {
    if dx.abs() > 140 && dx.abs() > dy.abs() * 2 {
        Some(if dx < 0 { UiEvent::SwipeLeft } else { UiEvent::SwipeRight })
    } else {
        None
    }
}

/// 触控设备能力评分：按 evdev 能力位（而非设备名）判断是否为触摸屏，参考 KOReader/FBInk 的 fbink_input_scan。
/// - 支持 MT 协议 B（ABS_MT_POSITION_X/Y）得分更高；
/// - 单点触摸需要 ABS_X/ABS_Y 且带 BTN_TOUCH；
/// - 手写笔（名称含 wacom/stylus/digitizer）与纯按键设备排除。
fn touch_capability_score(abs_bits: &[u8], key_bits: &[u8], name: &str) -> Option<i32> {
    let low = name.to_ascii_lowercase();
    if ["wacom", "stylus", "digitizer"].iter().any(|k| low.contains(k)) { return None; }
    let mt = bit_is_set(abs_bits, ABS_MT_POSITION_X) && bit_is_set(abs_bits, ABS_MT_POSITION_Y);
    let st = bit_is_set(abs_bits, ABS_X) && bit_is_set(abs_bits, ABS_Y) && bit_is_set(key_bits, BTN_TOUCH);
    if !mt && !st { return None; }
    let mut score = 0;
    if mt { score += 3; }
    if st { score += 1; }
    if bit_is_set(key_bits, BTN_TOUCH) { score += 1; }
    if ["touch", "pt_mt", "fts", "cyttsp", "mtk-tpd", "synaptics", "elan", "goodix"].iter().any(|k| low.contains(k)) {
        score += 2;
    }
    Some(score)
}

#[derive(Clone, Debug)]
pub struct TouchCandidate { pub path: String, pub name: String, pub score: i32 }

/// 扫描 /dev/input/event*，按能力评分返回候选触摸设备（高分优先，同分按 event 序号）。
pub fn touch_candidates() -> Vec<TouchCandidate> {
    let mut out: Vec<TouchCandidate> = Vec::new();
    for path in event_device_paths() {
        let cpath = match std::ffi::CString::new(path.as_str()) { Ok(c) => c, Err(_) => continue };
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
        if fd < 0 { continue; }
        let mut abs_bits = [0u8; 16];
        let mut key_bits = [0u8; 96];
        let ra = unsafe { libc::ioctl(fd, eviocgbit(EV_ABS, abs_bits.len()) as _, abs_bits.as_mut_ptr()) };
        let rk = unsafe { libc::ioctl(fd, eviocgbit(EV_KEY, key_bits.len()) as _, key_bits.as_mut_ptr()) };
        let name = read_evdev_name(fd);
        unsafe { libc::close(fd); }
        if ra < 0 || rk < 0 { continue; }
        if let Some(score) = touch_capability_score(&abs_bits, &key_bits, &name) {
            out.push(TouchCandidate { path, name, score });
        }
    }
    out.sort_by(|a, b| b.score.cmp(&a.score));
    out
}

/// 打开触摸设备：优先使用显式路径（非 "auto"），失败或 auto 时按 evdev 能力自动扫描；
/// 仍失败再退回常见的 event0/event1，避免机型号漂移导致整个应用直接退出。
pub fn open_touch(preferred: &str, view: ViewTransform) -> Result<(Input, String), String> {
    let pref = preferred.trim();
    if !pref.is_empty() && pref != "auto" {
        match Input::open(pref, view) {
            Ok(i) => { eprintln!("input: using configured touch {}", pref); return Ok((i, pref.to_string())); }
            Err(e) => eprintln!("input: configured touch {} unavailable: {}; falling back to capability scan", pref, e),
        }
    }
    let cands = touch_candidates();
    for c in &cands {
        if c.path == pref { continue; }
        match Input::open(&c.path, view) {
            Ok(i) => {
                eprintln!("input: auto-detected touch {} name={} score={}", c.path, c.name, c.score);
                return Ok((i, c.path.clone()));
            }
            Err(e) => eprintln!("input: candidate {} ({}) open failed: {}", c.path, c.name, e),
        }
    }
    for p in ["/dev/input/event0", "/dev/input/event1"] {
        if p == pref { continue; }
        if let Ok(i) = Input::open(p, view) {
            eprintln!("input: fallback touch {}", p);
            return Ok((i, p.to_string()));
        }
    }
    Err(format!("未找到可用的触摸输入设备（配置 {}，能力扫描候选 {} 个）", pref, cands.len()))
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

/// 按机型映射翻页键：Oasis 1/2/3 的 PAGEUP/PAGEDOWN 物理方向与普通机型相反
/// （参考 KOReader event_map：Oasis 104=下一页 / 109=上一页；Voyage/PW3 104=上一页 / 109=下一页）。
/// 其余键码与蓝牙翻页器保持通用映射。
pub fn key_code_event_for(code: u16, value: i32, oasis_keys: bool) -> Option<UiEvent> {
    if value != 1 { return None; }
    if oasis_keys {
        match code {
            KEY_PAGEUP => return Some(UiEvent::PageNext),
            KEY_PAGEDOWN => return Some(UiEvent::PagePrev),
            _ => {}
        }
    }
    key_code_event(code, value)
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
    /// Oasis 1/2/3 物理翻页键方向与普通机型相反
    oasis_keys: bool,
    /// /dev/input inotify 监听 fd（-1 表示不可用，回退到 10s 周期扫描）
    hot_fd: c_int,
}

const KEY_SCAN_FALLBACK_SECS: u64 = 10;

impl KeyWatcher {
    pub fn discover() -> Self {
        Self::discover_for_model("")
    }

    /// 按机型创建 KeyWatcher：Oasis 1/2/3 需要对调 PAGEUP/PAGEDOWN 的翻页方向。
    pub fn discover_for_model(model_id: &str) -> Self {
        let hot_fd = inotify_watch(
            "/dev/input",
            libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB | libc::IN_MOVED_TO | libc::IN_MOVED_FROM,
        );
        if hot_fd < 0 { eprintln!("keys: inotify unavailable, fallback to {}s hotplug scan", KEY_SCAN_FALLBACK_SECS); }
        let oasis_keys = matches!(model_id, "oasis1" | "oasis2" | "oasis3");
        if oasis_keys { eprintln!("keys: Oasis page keys inverted (104=next, 109=prev)"); }
        let mut w = KeyWatcher { devs: Vec::new(), last_scan: None, bt_enabled: true, oasis_keys, hot_fd };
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
                if let Some(u) = key_code_event_for(ev.code, ev.value, self.oasis_keys) {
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

    #[test]
    fn oasis_page_keys_are_inverted() {
        assert_eq!(key_code_event_for(KEY_PAGEUP, 1, true), Some(UiEvent::PageNext));
        assert_eq!(key_code_event_for(KEY_PAGEDOWN, 1, true), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event_for(KEY_PAGEUP, 1, false), Some(UiEvent::PagePrev));
        assert_eq!(key_code_event_for(KEY_PAGEDOWN, 1, false), Some(UiEvent::PageNext));
        assert_eq!(key_code_event_for(KEY_ENTER, 1, true), Some(UiEvent::PageNext));
        assert_eq!(key_code_event_for(KEY_PAGEUP, 0, true), None);
    }

    #[test]
    fn touch_capability_scoring_prefers_mt_and_excludes_pen() {
        let mut abs_mt = [0u8; 16];
        abs_mt[ABS_MT_POSITION_X as usize / 8] |= 1 << (ABS_MT_POSITION_X % 8);
        abs_mt[ABS_MT_POSITION_Y as usize / 8] |= 1 << (ABS_MT_POSITION_Y % 8);
        let mut key = [0u8; 96];
        key[BTN_TOUCH as usize / 8] |= 1 << (BTN_TOUCH % 8);
        assert!(touch_capability_score(&abs_mt, &key, "cyttsp5_mt").unwrap() >= 6);
        assert!(touch_capability_score(&abs_mt, &key, "Wacom I2C Digitizer").is_none());
        let mut abs_st = [0u8; 16];
        abs_st[ABS_X as usize / 8] |= 1 << (ABS_X % 8);
        abs_st[ABS_Y as usize / 8] |= 1 << (ABS_Y % 8);
        assert!(touch_capability_score(&abs_st, &key, "unknown").is_some());
        assert!(touch_capability_score(&abs_st, &[0u8; 96], "unknown").is_none());
        assert!(touch_capability_score(&[0u8; 16], &key, "gpio-keys").is_none());
    }

    #[test]
    fn swipe_direction_uses_current_logical_coords() {
        assert_eq!(classify_swipe(-200, 10), Some(UiEvent::SwipeLeft));
        assert_eq!(classify_swipe(200, 10), Some(UiEvent::SwipeRight));
        assert_eq!(classify_swipe(5, 200), None);
        assert_eq!(classify_swipe(10, 10), None);
    }

    #[test]
    fn landscape_touch_maps_like_frame_transpose() {
        // PW6 1272×1696：横屏逻辑 x 与原始 y 反向，横屏逻辑 y 与原始 x 同向
        let v = crate::fb::uniform_view_transform(1272, 1696);
        let (x0, y0) = v.landscape_logical_from_portrait_phys(5.0, 100.0);
        let (x1, y1) = v.landscape_logical_from_portrait_phys(5.0, 300.0);
        assert_eq!((y1 - y0, x1 - x0), (0, -200));
        assert_eq!(classify_swipe(x1 - x0, y1 - y0), Some(UiEvent::SwipeLeft));
        // 原始 x 增大 -> 横屏逻辑 y 增大，纵向滑动不翻页
        let (x2, y2) = v.landscape_logical_from_portrait_phys(300.0, 5.0);
        let (x3, y3) = v.landscape_logical_from_portrait_phys(100.0, 5.0);
        assert_eq!(x2, x3);
        assert!(y2 > y3);
        assert_eq!(classify_swipe(x3 - x2, y3 - y2), None);
        // 原始范围与物理分辨率不同（如 4096 级触摸）按比例换算
        assert!((raw_to_phys(2048, 4096, 1072.0) - 536.0).abs() < 1e-3);
        assert_eq!(raw_to_phys(1072, 1072, 1072.0), 1072.0);
    }

    #[test]
    fn landscape_touch_round_trips_render_coordinates() {
        for (pw, ph) in [(1272usize, 1696usize), (1072, 1448), (1860, 2480), (1236, 1648)] {
            let v = crate::fb::uniform_view_transform(pw, ph);
            let lv = v.landscape();
            for &(lx_l, ly_l) in &[(0i32, 0i32), (100, 100), (848, 636), (1600, 1200), (1695, 1271)] {
                // 绘制映射：横屏逻辑 -> 横屏物理像素 -> 转置 -> 竖屏物理像素
                let x_land = (lv.off_x + lx_l as f32 * lv.scale).round();
                let y_land = (lv.off_y + ly_l as f32 * lv.scale).round();
                let px_p = y_land;
                let py_p = ph as f32 - 1.0 - x_land;
                let (rx, ry) = v.landscape_logical_from_portrait_phys(px_p, py_p);
                assert!((rx - lx_l).abs() <= 1 && (ry - ly_l).abs() <= 1,
                    "device {}x{} point ({},{}) -> ({},{})", pw, ph, lx_l, ly_l, rx, ry);
            }
        }
    }

    #[test]
    fn landscape_right_touch_maps_like_frame_transpose() {
        let v = crate::fb::uniform_view_transform(1272, 1696);
        // 右横：原始 y 增大 -> 横屏逻辑 x 增大；原始 x 增大 -> 横屏逻辑 y 减小
        let (x0, y0) = v.landscape_logical_for_dir(crate::fb::ORIENT_RIGHT, 5.0, 100.0);
        let (x1, y1) = v.landscape_logical_for_dir(crate::fb::ORIENT_RIGHT, 5.0, 300.0);
        assert_eq!((y1 - y0, x1 - x0), (0, 200));
        assert_eq!(classify_swipe(x1 - x0, y1 - y0), Some(UiEvent::SwipeRight));
        let (x2, y2) = v.landscape_logical_for_dir(crate::fb::ORIENT_RIGHT, 300.0, 5.0);
        let (x3, y3) = v.landscape_logical_for_dir(crate::fb::ORIENT_RIGHT, 100.0, 5.0);
        assert_eq!(x2, x3);
        assert!(y2 < y3);
        for (pw, ph) in [(1272usize, 1696usize), (1072, 1448), (1860, 2480), (1236, 1648)] {
            let v = crate::fb::uniform_view_transform(pw, ph);
            let lv = v.landscape();
            for &(lx_l, ly_l) in &[(0i32, 0i32), (100, 100), (848, 636), (1600, 1200), (1695, 1271)] {
                let x_land = (lv.off_x + lx_l as f32 * lv.scale).round();
                let y_land = (lv.off_y + ly_l as f32 * lv.scale).round();
                // 右横转置：x_land = py_p、y_land = pw - 1 - px_p
                let px_p = pw as f32 - 1.0 - y_land;
                let py_p = x_land;
                let (rx, ry) = v.landscape_logical_for_dir(crate::fb::ORIENT_RIGHT, px_p, py_p);
                assert!((rx - lx_l).abs() <= 1 && (ry - ly_l).abs() <= 1,
                    "device {}x{} point ({},{}) -> ({},{})", pw, ph, lx_l, ly_l, rx, ry);
            }
        }
    }
}

