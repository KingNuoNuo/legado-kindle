mod backup;
mod chinese;
mod device;
mod draw;
mod feedback;
mod fb;
mod frontlight;
mod fsutil;
mod highlight;
mod hyphen;
mod icon;
mod image;
mod ime;
mod keyboard;
mod input;
mod model;
mod notify;
mod power;
mod storage;
mod trace;
mod typography;
mod ui;
mod web;
mod worker;

use draw::{Canvas, FontCtx};
use fb::Framebuffer;
use input::{Input, UiEvent, KeyWatcher, HallWatcher, HallEvent};
use std::path::PathBuf;
use storage::Store;
use ui::{App, Screen};

fn default_data_dir() -> PathBuf {
    if let Ok(v) = std::env::var("LEGADO_DATA") {
        if !v.is_empty() { return PathBuf::from(v); }
    }
    let mnt = PathBuf::from("/mnt/us");
    if mnt.is_dir() { return mnt.join("legado-kindle"); }
    PathBuf::from("legado-data")
}

fn resolve_font(path: &str) -> String {
    if std::path::Path::new(path).is_file() { return path.to_string(); }
    for cand in ["/usr/java/lib/fonts/STHeitiMedium.ttf", "/usr/java/lib/fonts/STHeitiBold.ttf", "/usr/java/lib/fonts/Amazon-Ember-Regular.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"] {
        if std::path::Path::new(cand).is_file() { return cand.to_string(); }
    }
    path.to_string()
}

/// 查找第二套界面字体（阿里巴巴普惠体）：显式参数/环境变量 > 数据目录 > 系统字体目录 > 包内 ui-font.ttf。
fn resolve_ui_font(explicit: Option<&str>, data_dir: &std::path::Path, exe_dir: Option<&std::path::Path>) -> Option<String> {
    let mut cands: Vec<String> = Vec::new();
    if let Some(p) = explicit { if !p.is_empty() { cands.push(p.to_string()); } }
    if let Ok(v) = std::env::var("LEGADO_UI_FONT") { if !v.is_empty() { cands.push(v); } }
    cands.push(data_dir.join("assets").join("ui-font.ttf").display().to_string());
    cands.push(data_dir.join("ui-font.ttf").display().to_string());
    cands.push("/mnt/us/legado-kindle/assets/ui-font.ttf".to_string());
    cands.push("/mnt/us/fonts/AlibabaPuHuiTi-3-55-Regular.ttf".to_string());
    cands.push("/mnt/us/fonts/AlibabaPuHuiTi-3-55-Regular-2.ttf".to_string());
    if let Some(dir) = exe_dir {
        cands.push(dir.join("ui-font.ttf").display().to_string());
        cands.push(dir.join("resources").join("ui-font.ttf").display().to_string());
    }
    for c in cands {
        if std::path::Path::new(&c).is_file() { return Some(c); }
    }
    None
}

fn pump_worker(app: &mut App) {
    loop {
        if !app.has_pending() { break; }
        let fd = match app.client.as_ref().and_then(|c| c.fd()) {
            Some(fd) => fd,
            None => {
                app.on_worker_result(Err("后台进程不可用".to_string()));
                continue;
            }
        };
        let timeout = app.client.as_ref().map(|c| c.remaining_ms()).unwrap_or(500).clamp(1, 500);
        let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut pfd, 1, timeout) };
        let mut done: Option<Result<serde_json::Value, String>> = None;
        if r > 0 {
            done = app.client.as_mut().and_then(|c| c.poll_async_ready());
        } else if r == 0 {
            done = app.client.as_mut().and_then(|c| c.check_timeout());
        } else {
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::Interrupted {
                done = Some(Err(format!("等待后台失败: {}", e)));
            }
        }
        if let Some(res) = done {
            app.on_worker_result(res);
        }
    }
}

/// 合并主循环下一次唤醒截止时间：保留最早的一个。
fn merge_wake(wake: &mut Option<std::time::Instant>, at: std::time::Instant) {
    match wake {
        Some(cur) if *cur <= at => {}
        _ => *wake = Some(at),
    }
}

/// 以毫秒偏移合并下一次唤醒；负数表示不设置。
fn merge_wake_ms(wake: &mut Option<std::time::Instant>, now: std::time::Instant, ms: i64) {
    if ms < 0 { return; }
    merge_wake(wake, now + std::time::Duration::from_millis(ms.max(1) as u64));
}

/// 自动翻页计时：首次调用只设定下次到期时间；到期后返回 true 并把计时重置为下一个间隔。
fn auto_turn_due(due: &mut Option<std::time::Instant>, now: std::time::Instant, interval: std::time::Duration) -> bool {
    match due {
        Some(t) => {
            if now >= *t {
                *t = now + interval;
                true
            } else {
                false
            }
        }
        None => {
            *due = Some(now + interval);
            false
        }
    }
}

/// 自动翻页底部进度条：每个停留间隔默认约分 8 步推进（可用 LEGADO_AUTO_BAR_STEPS 覆盖为 4–24），
/// 刷新间隔限制在 0.4–8 秒，减少长间隔下的唤醒与局部刷新次数
const AUTO_TURN_BAR_STEPS: u64 = 8;
const AUTO_TURN_BAR_TICK_MIN_MS: u64 = 400;
const AUTO_TURN_BAR_TICK_MAX_MS: u64 = 8000;

fn auto_turn_bar_steps() -> u64 {
    static STEPS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *STEPS.get_or_init(|| std::env::var("LEGADO_AUTO_BAR_STEPS").ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|v| v.clamp(4, 24))
        .unwrap_or(AUTO_TURN_BAR_STEPS))
}

fn auto_turn_tick_ms(interval_ms: u64) -> u64 {
    let iv = interval_ms.max(1);
    (iv / auto_turn_bar_steps()).clamp(AUTO_TURN_BAR_TICK_MIN_MS, AUTO_TURN_BAR_TICK_MAX_MS).max(1)
}

/// 已停留 elapsed_ms 时进度条显示的进度：按刷新步长量化，只在步进时局部刷新
fn auto_turn_progress_fraction(elapsed_ms: u64, interval_ms: u64) -> f32 {
    let iv = interval_ms.max(1);
    let tick = auto_turn_tick_ms(iv);
    let step = (elapsed_ms.min(iv) / tick) * tick;
    (step as f32 / iv as f32).clamp(0.0, 1.0)
}


/// 自动翻页期间的防休眠守卫：开启时把 powerd 的 preventScreenSaver 置 1，
/// 结束/退出时恢复原值（仅当原值为 0 时才写回 0，避免覆盖用户已开启的设置）。
struct AutoAwakeGuard {
    held: bool,
    restore_zero: bool,
}

impl AutoAwakeGuard {
    fn new() -> Self { Self { held: false, restore_zero: false } }
    fn set(&mut self, on: bool) {
        if on && !self.held {
            let prev = crate::frontlight::lipc_get_int("com.lab126.powerd", "preventScreenSaver").unwrap_or(0);
            if prev == 0 {
                let _ = crate::frontlight::set_powerd_int("preventScreenSaver", 1);
                self.restore_zero = true;
            } else {
                self.restore_zero = false;
            }
            self.held = true;
            eprintln!("auto page: preventScreenSaver on (prev={})", prev);
        } else if !on && self.held {
            if self.restore_zero {
                let _ = crate::frontlight::set_powerd_int("preventScreenSaver", 0);
            }
            self.held = false;
            self.restore_zero = false;
            eprintln!("auto page: preventScreenSaver restored");
        }
    }
}

impl Drop for AutoAwakeGuard {
    fn drop(&mut self) { self.set(false); }
}

/// 翻页方向：同一本书内章节/页号变大 = 下一页(+1)，变小 = 上一页(-1)。
fn page_turn_dir(before: &Option<(String, usize, usize)>, after: &Option<(String, usize, usize)>) -> i8 {
    match (before, after) {
        (Some(b), Some(a)) if b.0 == a.0 => {
            if (a.1, a.2) > (b.1, b.2) { 1 } else if (a.1, a.2) < (b.1, b.2) { -1 } else { 0 }
        }
        _ => 0,
    }
}

fn script_step(app: &mut App, canvas: &mut Canvas, framebuffer: &mut Framebuffer, ev: UiEvent) {
    let t0 = std::time::Instant::now();
    let before_clean = app.clean_key();
    let before_menu = app.reader_menu_open();
    let before_page = app.page_key();
    app.handle_event(ev);
    if app.quit { return; }
    framebuffer.set_page_animation(app.effective_page_anim());
    app.drive_cache();
    pump_worker(app);
    if app.quit { return; }
    // 测试脚本也触发与主循环相同的离线缓存 / 下一章预取 / 发现页封面调度
    app.maybe_request_prefetch();
    app.maybe_request_explore_cover();
    app.maybe_request_bookorbit_cover();
    pump_worker(app);
    if app.quit { return; }
    app.drive_cache();
    let menu_after = app.reader_menu_open();
    let clean = before_clean != app.clean_key();
    let overlay = app.overlay_open();
    let menu_open = !before_menu && menu_after;
    let after_page = app.page_key();
    let page_dir = page_turn_dir(&before_page, &after_page);
    let page_turn = !clean && !menu_open && before_page != after_page;
    let t1 = std::time::Instant::now();
    app.render(canvas);
    let t2 = std::time::Instant::now();
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    framebuffer.skip_wait = app.skip_wait_once;
    app.skip_wait_once = false;
    framebuffer.present(&canvas.buf, clean, page_turn, overlay, page_dir);
    app.flash = false;
    let t3 = std::time::Instant::now();
    crate::trace_log!("timing t={} event={}ms render={}ms present={}ms", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), (t1 - t0).as_millis(), (t2 - t1).as_millis(), (t3 - t2).as_millis());
}

/// 处理一次触摸/实体按键 UI 事件并刷新屏幕；返回 true 表示 App 请求退出。
fn apply_ui_event(app: &mut App, canvas: &mut Canvas, framebuffer: &mut Framebuffer, ev: UiEvent) -> bool {
    let t0 = std::time::Instant::now();
    let before_clean = app.clean_key();
    let before_menu = app.reader_menu_open();
    let before_page = app.page_key();
    app.handle_event(ev);
    if app.quit { return true; }
    framebuffer.set_page_animation(app.effective_page_anim());
    let menu_after = app.reader_menu_open();
    let clean = before_clean != app.clean_key();
    let overlay = app.overlay_open();
    let menu_open = !before_menu && menu_after;
    let after_page = app.page_key();
    let page_dir = page_turn_dir(&before_page, &after_page);
    let page_turn = !clean && !menu_open && before_page != after_page;
    let t1 = std::time::Instant::now();
    app.render(canvas);
    let t2 = std::time::Instant::now();
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    framebuffer.skip_wait = app.skip_wait_once;
    app.skip_wait_once = false;
    framebuffer.present(&canvas.buf, clean, page_turn, overlay, page_dir);
    app.flash = false;
    let t3 = std::time::Instant::now();
    crate::trace_log!("timing t={} event={}ms render={}ms present={}ms", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), (t1 - t0).as_millis(), (t2 - t1).as_millis(), (t3 - t2).as_millis());
    false
}

/// 批量应用一次轮询取到的多个 UI 事件：逐条更新状态，最后只渲染/刷屏一次。
fn apply_ui_events(app: &mut App, canvas: &mut Canvas, framebuffer: &mut Framebuffer, events: &[UiEvent]) -> bool {
    if events.is_empty() { return false; }
    let t0 = std::time::Instant::now();
    let before_clean = app.clean_key();
    let before_menu = app.reader_menu_open();
    let before_page = app.page_key();
    for ev in events {
        app.handle_event(ev.clone());
        if app.quit { return true; }
    }
    framebuffer.set_page_animation(app.effective_page_anim());
    let menu_after = app.reader_menu_open();
    let clean = before_clean != app.clean_key();
    let overlay = app.overlay_open();
    let menu_open = !before_menu && menu_after;
    let after_page = app.page_key();
    let page_dir = page_turn_dir(&before_page, &after_page);
    let page_turn = !clean && !menu_open && before_page != after_page;
    let t1 = std::time::Instant::now();
    app.render(canvas);
    let t2 = std::time::Instant::now();
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    framebuffer.skip_wait = app.skip_wait_once;
    app.skip_wait_once = false;
    framebuffer.present(&canvas.buf, clean, page_turn, overlay, page_dir);
    app.flash = false;
    let t3 = std::time::Instant::now();
    crate::trace_log!("timing t={} events={} event={}ms render={}ms present={}ms", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), events.len(), (t1 - t0).as_millis(), (t2 - t1).as_millis(), (t3 - t2).as_millis());
    false
}

fn poll_script_import(app: &mut App, canvas: &mut Canvas, framebuffer: &mut Framebuffer) {
    // 测试脚本 wait 期间也驱动后台任务（worker / 离线缓存 / 预取 / 发现页封面），与主循环行为一致
    app.drive_cache();
    pump_worker(app);
    app.maybe_request_prefetch();
    app.maybe_request_explore_cover();
    app.maybe_request_bookorbit_cover();
    pump_worker(app);
    app.drive_cache();
    if app.quit { return; }
    let imported = app.poll_import();
    app.tick_cover_flash();
    app.poll_font_previews();
    if imported || app.flash {
        let overlay = app.overlay_open();
        app.render(canvas);
        framebuffer.partial_refresh = true;
        framebuffer.refresh_mode = app.effective_refresh_mode();
        framebuffer.present(&canvas.buf, false, false, overlay, 0);
        app.flash = false;
    }
}

fn write_pgm(path: &str, canvas: &Canvas, dither: bool) -> std::io::Result<()> {
    use std::io::Write;
    let (w, h) = (canvas.phys_w, canvas.phys_h);
    let mut f = std::fs::File::create(path)?;
    writeln!(f, "P5\n{} {}\n255", w, h)?;
    if dither {
        let mut buf = canvas.buf.clone();
        fb::dither_16(&mut buf, w, h);
        f.write_all(&buf)
    } else {
        f.write_all(&canvas.buf)
    }
}

/// 加载休眠屏保用的开屏图（splash.png）：按 run.sh 的查找顺序，解码并缩放到屏幕尺寸。
fn load_screensaver_splash(data_dir: &std::path::Path) -> Option<Vec<u8>> {
    let mut cands: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("LEGADO_SPLASH") {
        if !p.trim().is_empty() { cands.push(std::path::PathBuf::from(p)); }
    }
    // 优先加载打包时预解码的灰度 raw（YDR1），避免慢 CPU 上启动时解析 PNG 耗时数秒
    cands.push(data_dir.join("assets").join("splash.bin"));
    cands.push(data_dir.join("splash.bin"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("splash.bin"));
            cands.push(dir.join("assets").join("splash.bin"));
            cands.push(dir.join("..").join("assets").join("splash.bin"));
        }
    }
    cands.push(data_dir.join("assets").join("splash.png"));
    cands.push(data_dir.join("splash.png"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("splash.png"));
            cands.push(dir.join("assets").join("splash.png"));
            cands.push(dir.join("..").join("assets").join("splash.png"));
        }
    }
    cands.push(data_dir.join("assets").join("icon.png"));
    cands.push(data_dir.join("icon.png"));
    for p in cands {
        let bytes = match std::fs::read(&p) { Ok(b) => b, Err(_) => continue };
        let Some(img) = crate::image::GrayImage::decode_raw(&bytes) else { continue; };
        let img = if img.w == crate::fb::SCREEN_W && img.h == crate::fb::SCREEN_H {
            img
        } else {
            img.resize_bilinear(crate::fb::SCREEN_W, crate::fb::SCREEN_H)
        };
        let n = crate::fb::SCREEN_W * crate::fb::SCREEN_H;
        if img.px.len() >= n {
            eprintln!("splash: loaded {}", p.display());
            return Some(img.px[..n].to_vec());
        }
    }
    eprintln!("screensaver: no splash image found, keep current frame");
    None
}

/// 进入休眠/合盖屏保：显示 splash.png，期间屏蔽触摸与后台重绘。
fn enter_sleep_screen(
    app: &mut App,
    framebuffer: &mut Framebuffer,
    splash_loaded: &mut bool,
    splash_buf: &mut Option<Vec<u8>>,
    screensaver_active: &mut bool,
) {
    // 每一轮新的休眠都必须重画开屏图。这里不再用 screensaver_active 做提前 return：
    // 该标记可能因子唤醒去抖等路径残留为 true，导致再次休眠时跳过开屏图。
    // 幂等由调用方（GoingToSuspend / 合盖）多次触发时重画同一张图来兜底。
    *screensaver_active = true;
    if !*splash_loaded {
        *splash_loaded = true;
        *splash_buf = load_screensaver_splash(&app.store.root);
    }
    if let Some(buf) = splash_buf.as_ref() {
        let t0 = std::time::Instant::now();
        framebuffer.partial_refresh = true;
        framebuffer.refresh_mode = app.effective_refresh_mode();
        framebuffer.present_logical(buf, true, false, false, 0);
        eprintln!("power: screensaver shown {}ms", t0.elapsed().as_millis());
    } else {
        eprintln!("power: no screensaver image, keep current frame");
    }
}

/// 从休眠/合盖唤醒：重开输入设备并整屏 GC16 重绘，1.5s 内只执行一次。
#[allow(clippy::too_many_arguments)]
fn resume_redraw(
    app: &mut App,
    canvas: &mut Canvas,
    framebuffer: &mut Framebuffer,
    input: &mut Input,
    keys: &mut KeyWatcher,
    hall: &mut HallWatcher,
    input_path: &str,
    profile: &device::DeviceProfile,
    screensaver_active: &mut bool,
    last_resume_redraw: &mut Option<std::time::Instant>,
    suspend_started_at: &mut Option<std::time::Instant>,
    frontlight_restore_at: &mut Option<std::time::Instant>,
    banner_clear_at: &mut Option<std::time::Instant>,
    can_deep_sleep: bool,
) {
    let recent = last_resume_redraw.map(|t| t.elapsed() < std::time::Duration::from_millis(1500)).unwrap_or(false);
    if recent { return; }
    let suspend_secs = suspend_started_at.take().map(|t| t.elapsed().as_secs()).unwrap_or(0);
    input.reopen(input_path);
    keys.reopen();
    hall.reopen();
    app.invalidate_battery_cache();
    // 深度睡眠（hibernate）判定：MTK 新机型从休眠恢复后 tracker 文件在 90s 内被更新，
    // 且休眠时长足够长或计时起点丢失（重启式恢复）。该判定同时用于决定是否补刷底部横幅。
    let hib = std::path::Path::new("/var/local/system/powerd/hibernate_session_tracker");
    let tracker_recent = std::fs::metadata(hib)
        .and_then(|md| md.modified())
        .ok()
        .and_then(|mt| std::time::SystemTime::now().duration_since(mt).ok())
        .map(|d| d.as_secs() <= 90)
        .unwrap_or(false);
    let deep_wake = can_deep_sleep && tracker_recent && (suspend_secs >= 3300 || suspend_secs == 0);
    eprintln!("power: resume suspend_secs={} deep_sleep={} tracker_recent={}", suspend_secs, can_deep_sleep, tracker_recent);
    // 唤醒一律直接进入界面：不再有「已唤醒 · 轻触进入」的探测窗口。
    // 之前依赖探测窗口区分后台自唤醒，但会让深度睡眠唤醒后也停在提示上；
    // 改为直接清掉屏保状态并渲染界面，下次休眠由 enter_sleep_screen 重新显示开屏图。
    if *screensaver_active {
        *screensaver_active = false;
        eprintln!("power: screensaver dismissed on resume");
    }
    let t0 = std::time::Instant::now();
    app.render(canvas);
    let t1 = std::time::Instant::now();
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    framebuffer.present(&canvas.buf, true, false, false, 0);
    let t2 = std::time::Instant::now();
    eprintln!("power: resume redraw render={}ms present={}ms", (t1 - t0).as_millis(), (t2 - t1).as_millis());
    app.flash = false;
    *last_resume_redraw = Some(std::time::Instant::now());
    if profile.frontlight {
        *frontlight_restore_at = Some(std::time::Instant::now() + std::time::Duration::from_millis(300));
    }
    if deep_wake {
        eprintln!("power: woke from hibernation, schedule banner clear");
        *banner_clear_at = Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
    }
}

/// 首次触摸/按键/开盖：关闭开屏锁屏并整屏恢复阅读界面
fn dismiss_splash(
    app: &mut App,
    canvas: &mut Canvas,
    framebuffer: &mut Framebuffer,
    screensaver_active: &mut bool,
    last_resume_redraw: &mut Option<std::time::Instant>,
) {
    if !*screensaver_active { return; }
    *screensaver_active = false;
    let t0 = std::time::Instant::now();
    app.render(canvas);
    let t1 = std::time::Instant::now();
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    framebuffer.present(&canvas.buf, true, false, false, 0);
    app.flash = false;
    *last_resume_redraw = Some(std::time::Instant::now());
    eprintln!("power: splash dismissed render={}ms present={}ms", (t1 - t0).as_millis(), t1.elapsed().as_millis());
}

fn main() {
    let boot_t0 = std::time::Instant::now();
    // 先按 Kindle 的时区设置补好 TZ（KPW3 没有 /etc/localtime），再让后续 localtime_r 统一走本地时区
    crate::ui::init_timezone();
    let args: Vec<String> = std::env::args().collect();
    let mut data_dir = default_data_dir();
    let mut font_override: Option<String> = None;
    let mut ui_font_override: Option<String> = None;
    let mut fb_path = "/dev/fb0".to_string();
    let mut input_path = "auto".to_string();
    let mut import_path: Option<String> = None;
    let mut list_only = false;
    let mut scan_only = false;
    let mut render_pgm: Option<String> = None;
    let mut splash_show = false;
    let mut script_path: Option<String> = None;
    let mut fb_save: Option<String> = None;
    let mut fb_restore: Option<String> = None;
    let mut device_info = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data" if i + 1 < args.len() => { data_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--font" if i + 1 < args.len() => { font_override = Some(args[i + 1].clone()); i += 2; }
            "--ui-font" if i + 1 < args.len() => { ui_font_override = Some(args[i + 1].clone()); i += 2; }
            "--fb" if i + 1 < args.len() => { fb_path = args[i + 1].clone(); i += 2; }
            "--input" if i + 1 < args.len() => { input_path = args[i + 1].clone(); i += 2; }
            "--import" if i + 1 < args.len() => { import_path = Some(args[i + 1].clone()); i += 2; }
            "--list" => { list_only = true; i += 1; }
            "--scan" => { scan_only = true; i += 1; }
            "--render-pgm" if i + 1 < args.len() => { render_pgm = Some(args[i + 1].clone()); i += 2; }
            "--splash-show" => { splash_show = true; i += 1; }
            "--script" if i + 1 < args.len() => { script_path = Some(args[i + 1].clone()); i += 2; }
            "--fb-save" if i + 1 < args.len() => { fb_save = Some(args[i + 1].clone()); i += 2; }
            "--fb-restore" if i + 1 < args.len() => { fb_restore = Some(args[i + 1].clone()); i += 2; }
            "--device-info" => { device_info = true; i += 1; }
            "--version" => { println!("legado-kindle {} (native Rust framebuffer UI)", crate::ui::APP_VERSION); return; }
            "-h" | "--help" => {
                println!("legado-kindle [--data DIR] [--font TTF] [--ui-font TTF] [--fb /dev/fb0] [--input auto|/dev/input/eventN]");
                println!("  --import FILE       import TXT/EPUB/HTML and exit");
                println!("  --scan              scan /mnt/us/books and /mnt/us/documents, import new files, then exit");
                println!("  --list              list library books");
                println!("  --render-pgm FILE   render initial UI to PGM and exit");
                println!("  --script FILE       run tap/longpress/swipe/wait script against the real UI");
                println!("  --device-info       print detected Kindle model, screen and refresh backend, then exit");
                println!("  --fb-save FILE      save current visible framebuffer (respecting viewport offsets), then exit");
                println!("  --fb-restore FILE   restore framebuffer saved by --fb-save, then exit");
                return;
            }
            other => { eprintln!("unknown argument: {}", other); std::process::exit(2); }
        }
    }

    if let Some(out) = fb_save {
        match fb::save_visible(&fb_path, &out) {
            Ok(()) => println!("saved {}", out),
            Err(e) => { eprintln!("fb save failed: {}", e); std::process::exit(1); }
        }
        return;
    }
    if let Some(inp) = fb_restore {
        match fb::restore_visible(&fb_path, &inp) {
            Ok(()) => println!("restored {}", inp),
            Err(e) => { eprintln!("fb restore failed: {}", e); std::process::exit(1); }
        }
        return;
    }

    // run.sh 启动最早期调用：只打开帧缓冲并显示开屏图后退出，抢在系统过渡白屏前占屏
    if splash_show {
        let profile = device::detect();
        if profile.supported {
            match Framebuffer::open(&fb_path, &profile) {
                Ok(mut f) => {
                    f.partial_refresh = true;
                    if let Some(splash) = load_screensaver_splash(&data_dir) {
                        let t = std::time::Instant::now();
                        f.present_boot(&splash);
                        eprintln!("boot: early splash shown {}ms", t.elapsed().as_millis());
                    }
                }
                Err(e) => eprintln!("early splash fb open failed: {}", e),
            }
        }
        return;
    }

    if device_info {
        let p = device::detect();
        println!("model: {} ({})", p.id, p.name);
        println!("supported: {} {}", p.supported, p.reason);
        println!("screen: {}x{} dpi={}", p.width, p.height, p.dpi);
        println!("backend: {}", p.backend.label());
        println!("frontlight: {} natural_light: {}", p.frontlight, p.natural_light);
        println!("detected_by: {}", p.detected_by);
        println!("firmware: {}", p.firmware);
        println!("usid_prefix: {}", p.usid_prefix);
        if let Some(info) = fb::query_info(&fb_path) {
            println!("fb: {}x{} stride={} virt_h={} off={},{} bpp={} name={}", info.width, info.height, info.stride, info.virtual_height, info.xoffset, info.yoffset, info.bpp, info.name);
        } else {
            println!("fb: unavailable ({})", fb_path);
        }
        return;
    }

    let ui_base_dir = data_dir.clone();
    // 启动 3 秒后低优先级清理分页/发现页缓存，不阻塞首屏
    {
        let prune_store = Store::new(data_dir.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let n = prune_store.prune_caches();
            if n > 0 { eprintln!("cache: pruned {} old files", n); }
        });
    }
    let store = Store::new(data_dir);
    let config = store.load_config();
    // --font 仅作为本次运行的临时覆盖，不写回用户配置，避免启动脚本覆盖已选字体
    let font_path = match font_override.as_deref() {
        Some(f) => resolve_font(f),
        None => resolve_font(&config.font_path),
    };

    if let Some(p) = import_path {
        match store.import_path(std::path::Path::new(&p)) {
            Ok(b) => println!("导入成功: {} ({} 章, {})", b.title, b.chapter_count, b.format),
            Err(e) => { eprintln!("导入失败: {}", e); std::process::exit(1); }
        }
        return;
    }
    if list_only {
        let books = store.load_library();
        if books.is_empty() { println!("书架为空"); }
        for b in books { println!("{}\t{}\t{}\t{}章\t{}", b.id, b.title, b.format, b.chapter_count, b.source_path); }
        return;
    }
    if scan_only {
        let books_before = store.load_library();
        let mut imported = 0usize;
        let mut import_client = crate::worker::WorkerClient::new(&store.root).ok();
        for p in store.scan_files() {
            let ps = p.display().to_string();
            if books_before.iter().any(|b| b.source_path == ps) { continue; }
            let res = match import_client.as_mut() {
                Some(c) => store.import_path_with(c, &p),
                None => store.import_path(&p),
            };
            match res { Ok(b) => { println!("导入: {} ({}章)", b.title, b.chapter_count); imported += 1; }, Err(e) => eprintln!("失败 {}: {}", ps, e) }
        }
        let books = store.load_library();
        println!("新导入 {} 本，共 {} 本", imported, books.len());
        for b in &books { println!("{}\t{} ({}章)", b.title, b.format, b.chapter_count); }
        return;
    }

    // 尽早打开帧缓冲并显示开屏图作为首帧：不再依赖 fbink 进程和 run.sh 的 dd 屏幕备份
    let profile = device::detect();
    fb::set_device_dpi(profile.dpi);
    eprintln!("device: model={} name={} supported={} backend={} by={} firmware={} usid={}", profile.id, profile.name, profile.supported, profile.backend.label(), profile.detected_by, profile.firmware, profile.usid_prefix);
    // 前置灯/暖光按机型选择 sysfs 路径与 0 档语义（须在 App::new / 前光预读之前配置）
    frontlight::configure(profile.id);
    let mut framebuffer_early: Option<Framebuffer> = if render_pgm.is_none() {
        if !profile.supported {
            eprintln!("legado-kindle: 设备不受支持：{}（{}）", profile.name, profile.reason);
            eprintln!("legado-kindle: 仅支持 Kindle Paperwhite 3 及更新机型；可用 LEGADO_MODEL=pw6 等覆盖检测");
            if !profile.usid_prefix.is_empty() {
                eprintln!("legado-kindle: usid 前缀 {}，请执行 --device-info 并把输出（含 usid/firmware）反馈以便补充支持", profile.usid_prefix);
            }
            std::process::exit(3);
        }
        let mut f = match Framebuffer::open(&fb_path, &profile) {
            Ok(f) => f,
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        };
        f.set_page_animation(config.page_anim && !config.dark_mode);
        f.partial_refresh = true;
        f.refresh_mode = config.refresh_mode;
        let splash_already_shown = std::env::var("LEGADO_SPLASH_SHOWN").ok().as_deref() == Some("1");
        if script_path.is_none() && !splash_already_shown {
            if let Some(splash) = load_screensaver_splash(&store.root) {
                let t = std::time::Instant::now();
                f.present_boot(&splash);
                eprintln!("boot: splash shown {}ms", t.elapsed().as_millis());
            }
        }
        Some(f)
    } else { None };

    let mut font = match FontCtx::load(&font_path) {
        Ok(f) => f,
        Err(e) => { eprintln!("无法加载字体: {}", e); std::process::exit(1); }
    };
    font.attach_system_fallback(&font_path);
    eprintln!("boot: body font {}ms", boot_t0.elapsed().as_millis());
    let exe_dir = std::env::current_exe().ok();
    let exe_dir = exe_dir.as_deref().and_then(|p| p.parent());
    let mut ui_font = match resolve_ui_font(ui_font_override.as_deref(), &ui_base_dir, exe_dir) {
        Some(p) => match FontCtx::load(&p) {
            Ok(f) => { eprintln!("ui font: {}", p); f }
            Err(e) => {
                eprintln!("ui font load failed ({}): {}, fallback to body font", p, e);
                FontCtx::load(&font_path).unwrap_or_else(|e2| { eprintln!("无法加载回退字体: {}", e2); std::process::exit(1); })
            }
        },
        None => {
            eprintln!("ui font not found, fallback to body font");
            FontCtx::load(&font_path).unwrap_or_else(|e2| { eprintln!("无法加载回退字体: {}", e2); std::process::exit(1); })
        }
    };
    eprintln!("boot: ui font {}ms", boot_t0.elapsed().as_millis());
    // UI 字号由全局 Typography 统一管理（档位来自 config.ui_font_tier，随 App::new 应用；
    // 仍可用 LEGADO_UI_SCALE 做临时调试覆盖）。正文/PDF 排版不读取该系数。
    eprintln!("ui font tier configured: {} ({})", config.ui_font_tier, crate::typography::FontTier::from_u8(config.ui_font_tier).label());
    // 封面宋体（约 13MB）不在启动时解析，由 App 在首次绘制无封面占位时按需加载，
    // 启动阶段只决定路径（实测可省 80–340ms 与十余 MB 内存）。
    let cover_font_path = {
        let mut chosen = None;
        if let Ok(p) = std::env::var("LEGADO_COVER_FONT") {
            if std::path::Path::new(&p).is_file() { chosen = Some(p); }
        }
        if chosen.is_none() {
            let p = "/usr/java/lib/fonts/STSongMedium.ttf";
            if std::path::Path::new(p).is_file() { chosen = Some(p.to_string()); }
        }
        chosen.unwrap_or_else(|| font_path.clone())
    };
    eprintln!("boot: cover font deferred ({})", cover_font_path);
    crate::trace::init(script_path.is_some());
    crate::notify::init();
    let mut app = App::new(store, config, font, ui_font, cover_font_path);
    eprintln!("boot: app_new {}ms", boot_t0.elapsed().as_millis());
    // 后台预编译高亮规则正则，避免首次打开书/首次分页时同步编译卡住主线程
    {
        let rules = app.highlight_rules.clone();
        std::thread::spawn(move || crate::highlight::warm_cache(&rules));
    }
    // 后台周期刷新无线/蓝牙状态（lipc 查询要 fork 进程，不能在渲染线程里同步做）
    std::thread::spawn(|| loop {
        let wifi = crate::ui::query_wifi_status();
        let bt = crate::ui::query_bluetooth_status();
        crate::ui::publish_device_status(Some(wifi), Some(bt));
        std::thread::sleep(std::time::Duration::from_secs(20));
    });

    let canvas_view = fb::probe_view(&fb_path);
    if let Some(v) = canvas_view { app.apply_device_scale(v.scale); }
    let mut canvas = match canvas_view {
        Some(v) => {
            eprintln!("canvas: phys={}x{} scale={:.4} offset=({:.1},{:.1})",
                v.phys_w as usize, v.phys_h as usize, v.scale, v.off_x, v.off_y);
            Canvas::from_view(v)
        }
        None => Canvas::new(),
    };
    app.render(&mut canvas);
    eprintln!("boot: render {}ms", boot_t0.elapsed().as_millis());

    if let Some(out) = render_pgm {
        match write_pgm(&out, &canvas, false) { Ok(_) => println!("rendered {}", out), Err(e) => { eprintln!("write pgm failed: {}", e); std::process::exit(1); } }
        return;
    }

    let mut framebuffer = match framebuffer_early.take() {
        Some(f) => f,
        None => match Framebuffer::open(&fb_path, &profile) {
            Ok(f) => f,
            Err(e) => { eprintln!("{}", e); std::process::exit(1); }
        },
    };
    framebuffer.set_page_animation(app.effective_page_anim());
    framebuffer.partial_refresh = true;
    framebuffer.refresh_mode = app.effective_refresh_mode();
    eprintln!("legado-kindle started: books={} at {}ms", app.books.len(), boot_t0.elapsed().as_millis());
    framebuffer.present_boot(&canvas.buf);
    eprintln!("boot: present {}ms", boot_t0.elapsed().as_millis());
    app.flash = false;
    crate::ui::register_busy_host(&mut canvas, &mut framebuffer);

    if let Some(sp) = script_path {
        if let Ok(content) = std::fs::read_to_string(&sp) {
            for raw in content.lines() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') { continue; }
                poll_script_import(&mut app, &mut canvas, &mut framebuffer);
                let parts: Vec<&str> = line.split_whitespace().collect();
                match parts[0] {
                    "tap" if parts.len() >= 3 => {
                        let x: i32 = parts[1].parse().unwrap_or(0);
                        let y: i32 = parts[2].parse().unwrap_or(0);
                        script_step(&mut app, &mut canvas, &mut framebuffer, UiEvent::Tap(x, y));
                        if app.quit { break; }
                        eprintln!("script tap {},{}", x, y);
                    }
                    "longpress" if parts.len() >= 3 => {
                        let x: i32 = parts[1].parse().unwrap_or(0);
                        let y: i32 = parts[2].parse().unwrap_or(0);
                        script_step(&mut app, &mut canvas, &mut framebuffer, UiEvent::LongPress(x, y));
                        if app.quit { break; }
                        eprintln!("script longpress {},{}", x, y);
                    }
                    "drag" if parts.len() >= 5 => {
                        let x1: i32 = parts[1].parse().unwrap_or(0);
                        let y1: i32 = parts[2].parse().unwrap_or(0);
                        let x2: i32 = parts[3].parse().unwrap_or(0);
                        let y2: i32 = parts[4].parse().unwrap_or(0);
                        script_step(&mut app, &mut canvas, &mut framebuffer, UiEvent::DragStart(x1, y1));
                        for k in 1..=4i32 {
                            let x = x1 + (x2 - x1) * k / 4;
                            let y = y1 + (y2 - y1) * k / 4;
                            script_step(&mut app, &mut canvas, &mut framebuffer, UiEvent::DragMove(x, y));
                        }
                        script_step(&mut app, &mut canvas, &mut framebuffer, UiEvent::DragEnd(x2, y2));
                        if app.quit { break; }
                        eprintln!("script drag {},{},{},{}", x1, y1, x2, y2);
                    }
                    "swipe" if parts.len() >= 2 => {
                        let ev = if parts[1] == "right" { UiEvent::SwipeRight } else { UiEvent::SwipeLeft };
                        script_step(&mut app, &mut canvas, &mut framebuffer, ev);
                        if app.quit { break; }
                        eprintln!("script swipe {}", parts[1]);
                    }
                    "key" if parts.len() >= 2 => {
                        let ev = match parts[1] {
                            "prev" | "pageup" | "up" => UiEvent::PagePrev,
                            "next" | "pagedown" | "down" => UiEvent::PageNext,
                            _ => { eprintln!("unknown key {}", parts[1]); continue; }
                        };
                        script_step(&mut app, &mut canvas, &mut framebuffer, ev);
                        if app.quit { break; }
                        eprintln!("script key {}", parts[1]);
                    }
                    "dump" if parts.len() >= 2 => {
                        let dither = false;
                        match write_pgm(parts[1], &canvas, dither) {
                            Ok(_) => eprintln!("script dump {}", parts[1]),
                            Err(e) => eprintln!("script dump failed: {}", e),
                        }
                    }
                    "wait" if parts.len() >= 2 => {
                        let ms: u64 = parts[1].parse().unwrap_or(0);
                        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
                        loop {
                            poll_script_import(&mut app, &mut canvas, &mut framebuffer);
                            let now = std::time::Instant::now();
                            if now >= deadline { break; }
                            let left = (deadline - now).as_millis().min(40) as u64;
                            std::thread::sleep(std::time::Duration::from_millis(left.max(1)));
                        }
                    }
                    other => eprintln!("unknown script line: {}", other),
                }
            }
        } else { eprintln!("cannot read script"); }
        return;
    }

    let view = framebuffer.view_transform();
    // 触摸设备：显式路径优先；auto 或打开失败时按 evdev 能力自动扫描（参考 KOReader fbink_input_scan）
    let (mut input, resolved_input) = match input::open_touch(&input_path, view) {
        Ok(v) => v,
        Err(e) => { eprintln!("{}", e); std::process::exit(1); }
    };
    input_path = resolved_input;
    // 实体翻页键（Voyage/Oasis 1/2/3）与霍尔合盖传感器（Oasis 2/3 的 SW_LID、Voyage/Oasis 1 的 sysfs）
    let mut keys = KeyWatcher::discover_for_model(profile.id);
    keys.set_bt_enabled(true);
    let mut hall = HallWatcher::discover();
    let mut cover_closed = hall.is_closed();

    // 订阅 powerd 休眠/唤醒事件（同 KOReader：lipc-wait-event 子进程）。
    // 没有 lipc-wait-event 时退化为旧行为，不影响正常阅读。
    let mut power = match power::PowerWatcher::start() {
        Ok(w) => { eprintln!("power watcher started: fd={}", w.fd()); Some(w) }
        Err(e) => { eprintln!("power watcher unavailable: {} (will retry)", e); None }
    };
    let mut last_resume_redraw: Option<std::time::Instant> = None;
    let mut last_power_try: Option<std::time::Instant> = if power.is_none() { Some(std::time::Instant::now()) } else { None };
    // power watcher 启动失败后的重试间隔：5s → 10s → 20s → 40s → 60s 封顶，避免缺少 lipc-wait-event 的机型空转唤醒
    let mut power_retry_wait: u64 = 5;
    // 从系统休眠（hibernate）唤醒后，系统“正在唤醒”横幅可能晚于首帧出现，1.5s 后补刷底部区域
    let mut banner_clear_at: Option<std::time::Instant> = None;
    // 休眠开始时间：用于判断是否经历长休眠（hibernate）以及记录唤醒耗时
    let mut suspend_started_at: Option<std::time::Instant> = None;
    // 唤醒后延迟前置灯（等 framework 自己的恢复动作完成后再覆盖，避免被改档）
    let mut frontlight_restore_at: Option<std::time::Instant> = None;
    let can_deep_sleep = power::has_deep_sleep();
    eprintln!("power: deep sleep={} (falconblk)", can_deep_sleep);
    // 休眠屏保：进入休眠时显示开屏图（splash.png），期间屏蔽后台重绘；唤醒后整屏 GC16 恢复 App 界面
    let mut splash_loaded = false;
    let mut splash_buf: Option<Vec<u8>> = None;
    let mut screensaver_active = false;
    // 自动翻页下一次触发时间（对齐开源阅读自动翻页；菜单/浮层/休眠时暂停并重置）
    let mut auto_turn_next: Option<std::time::Instant> = None;
    /// 自动翻页定时提醒到期时间
    let mut auto_reminder_due: Option<std::time::Instant> = None;
    /// 自动翻页期间保持屏幕唤醒（preventScreenSaver）
    let mut auto_awake = AutoAwakeGuard::new();
    /// 阅读页时钟上次重绘的分钟键（unix 分钟）；None 表示当前未显示时钟
    let mut reader_clock_min: Option<u64> = None;

    loop {
        if app.quit { eprintln!("quit requested"); break; }
        framebuffer.set_page_animation(app.effective_page_anim());
        // 蓝牙翻页器热插拔：周期扫描 /dev/input，连接/断开自动增删监听设备
        keys.set_bt_enabled(true);
        keys.rescan_if_due();
        // 电源事件监听子进程可能在长休眠后退出：发现停止时重新拉起，失败按指数退避重试
        if power.as_ref().map(|p| !p.is_alive()).unwrap_or(true) {
            let now = std::time::Instant::now();
            let due = last_power_try.map(|t| now.duration_since(t) >= std::time::Duration::from_secs(power_retry_wait)).unwrap_or(true);
            if due {
                last_power_try = Some(now);
                if let Some(old) = power.take() { drop(old); }
                match power::PowerWatcher::start() {
                    Ok(w) => { eprintln!("power watcher started: fd={}", w.fd()); power = Some(w); power_retry_wait = 5; }
                    Err(e) => {
                        eprintln!("power watcher unavailable: {} (retry in {}s)", e, power_retry_wait);
                        power_retry_wait = (power_retry_wait * 2).min(60);
                    }
                }
            }
        }
        // Web / SSH 服务空闲自动关闭（10 分钟无访问）
        app.web_idle_check();
        app.ssh_idle_check();
        // 休眠唤醒横幅清除：到点后对屏幕底部区域补一次 GC16 刷新
        if let Some(at) = banner_clear_at {
            if std::time::Instant::now() >= at {
                banner_clear_at = None;
                framebuffer.refresh_bottom_strip(&canvas.buf);
                eprintln!("power: hibernate banner cleared");
            }
        }
        // 唤醒后延迟恢复前置灯亮度/暖光（覆盖 framework 的恢复结果）
        if let Some(at) = frontlight_restore_at {
            if std::time::Instant::now() >= at {
                frontlight_restore_at = None;
                let (fl_b, fl_a) = app.frontlight_resume_state();
                let amber = if profile.natural_light { fl_a } else { None };
                crate::frontlight::restore_after_resume_async(fl_b, amber);
                eprintln!("power: frontlight restore brightness={:?} amber={:?}", fl_b, amber);
            }
        }
        // 休眠屏保/霍尔合盖期间暂停离线缓存、预取与封面抓取，减少无意义网络和唤醒
        if !screensaver_active && !cover_closed {
            // 离线缓存：按设定间隔到期且 worker 空闲时发出下一章请求
            app.drive_cache();
            // 在线书空闲期让 legado-engine 后台预取下一章（仅当无其它待处理任务时）
            app.maybe_request_prefetch();
            // 发现页封面：轮询后台抓取结果，有新封面时重绘
            app.maybe_request_explore_cover();
            app.maybe_request_bookorbit_cover();
            // 阅读记录自动备份：到期且数据有变化时在后台线程打包（WebDAV 上传也在同一线程）
            app.maybe_auto_backup_records();
        }
        app.poll_records_backup();
        app.tick_cover_flash();
        app.tick_update_progress();
        app.tick_load_modal();
        app.poll_font_previews();
        app.poll_device_status();
        app.tick_search_progress();
        app.stop_auto_turn_if_not_reader();
        app.tick_auto_turn_reminder();
        // 发布设备当前输入框快照，供 Web 端「在线输入」轮询自动跟随
        app.sync_remote_input_snapshot();
        // 阅读页显示时钟时，分钟跳变触发一次重绘，避免页眉时间停在翻页那一刻
        let unix_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let clock_min = unix_ms / 60_000;
        let reader_clock_shown = app.reader_clock_visible() && !screensaver_active && !cover_closed;
        if reader_clock_shown {
            if reader_clock_min != Some(clock_min) {
                reader_clock_min = Some(clock_min);
                app.flash = true;
            }
        } else {
            reader_clock_min = None;
        }
        if app.flash && !screensaver_active {
            let overlay = app.overlay_open();
            let t0 = std::time::Instant::now();
            app.render(&mut canvas);
            let t1 = std::time::Instant::now();
            framebuffer.partial_refresh = true;
            framebuffer.refresh_mode = app.effective_refresh_mode();
            framebuffer.present(&canvas.buf, false, false, overlay, 0);
            app.flash = false;
            let t2 = std::time::Instant::now();
            crate::trace_log!("bg redraw render={}ms present={}ms", (t1 - t0).as_millis(), (t2 - t1).as_millis());
        }

        let power_alive = power.as_ref().map(|p| p.is_alive()).unwrap_or(false);
        let power_fd = if power_alive { power.as_ref().map(|p| p.fd()).unwrap_or(-1) } else { -1 };
        let worker_pending = app.has_pending();
        let worker_fd = if worker_pending { app.client.as_ref().and_then(|c| c.fd()).unwrap_or(-1) } else { -1 };
        let web_fd = app.web_fd();
        let import_active = app.import_active();
        let image_job_active = app.image_job_active();
        let hall_fd = hall.fd();
        let key_fds = keys.fds();
        let mut fds = vec![
            libc::pollfd { fd: input.fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: power_fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: worker_fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: web_fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: hall_fd, events: libc::POLLIN, revents: 0 },
        ];
        for &fd in &key_fds {
            fds.push(libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        }
        // 翻页键热插拔（/dev/input inotify）与霍尔 sysfs 事件（inotify）：事件驱动，不再靠短间隔轮询
        let key_hot_fd = keys.hotplug_fd();
        let key_hot_idx = if key_hot_fd >= 0 {
            fds.push(libc::pollfd { fd: key_hot_fd, events: libc::POLLIN, revents: 0 });
            Some(fds.len() - 1)
        } else { None };
        let hall_notify_fd = hall.notify_fd();
        let hall_notify_idx = if hall_notify_fd >= 0 {
            fds.push(libc::pollfd { fd: hall_notify_fd, events: libc::POLLIN, revents: 0 });
            Some(fds.len() - 1)
        } else { None };
        // 后台线程任务完成通知（eventfd/pipe）：追加在末尾，不影响上面固定索引
        let notify_fd = crate::notify::poll_fd();
        let notify_idx = if notify_fd >= 0 {
            fds.push(libc::pollfd { fd: notify_fd, events: libc::POLLIN, revents: 0 });
            Some(fds.len() - 1)
        } else { None };
        // 事件驱动：统一合并所有定时唤醒截止时间取最早一个；没有异步任务时阻塞等待输入/电源事件。
        // 后台导入/图片/PDF 线程完成后经 notify fd 立即唤醒，1s 仅作通知关闭时的兜底轮询。
        let now = std::time::Instant::now();
        let mut next_wake: Option<std::time::Instant> = None;
        if worker_pending {
            // worker fd 已在 poll 集合中，结果到达会立即唤醒；有 fd 时直接睡到截止时间，没有 fd 才短轮询兜底
            let rem = app.client.as_ref().map(|c| c.remaining_ms()).unwrap_or(500).max(1);
            let ms = if worker_fd >= 0 { rem } else { rem.min(200) };
            merge_wake_ms(&mut next_wake, now, ms as i64);
        } else if image_job_active || import_active || app.cover_poll_needed() {
            merge_wake_ms(&mut next_wake, now, 1000);
        } else if let Some(c) = app.client.as_ref() {
            let ms = c.idle_remaining_ms(std::time::Duration::from_secs(crate::worker::WORKER_IDLE_SECS));
            if ms >= 0 { merge_wake_ms(&mut next_wake, now, ms.max(1) as i64); }
        }
        if let Some(ms) = app.next_cache_wake_ms() {
            merge_wake_ms(&mut next_wake, now, ms.clamp(1, 1000) as i64);
        }
        if let Some(ms) = app.web_idle_wake_ms() {
            merge_wake_ms(&mut next_wake, now, ms as i64);
        }
        if let Some(ms) = app.ssh_idle_wake_ms() {
            merge_wake_ms(&mut next_wake, now, ms as i64);
        }
        if let Some(ms) = app.cover_flash_wake_ms() {
            merge_wake_ms(&mut next_wake, now, ms as i64);
        }
        if app.update_downloading() {
            // 下载/安装更新期间定时读进度文件刷新百分比
            merge_wake_ms(&mut next_wake, now, 400);
        }
        if app.load_modal_active() {
            // 远程书籍加载弹窗：定时推进动画并读取下载进度文件
            merge_wake_ms(&mut next_wake, now, 300);
        }
        if app.font_preview_pending() {
            // 字体弹窗后台预览位图生成中：通知 fd 缺失时兜底轮询
            merge_wake_ms(&mut next_wake, now, 200);
        }
        if app.search_progress_active() {
            // 搜索页读取引擎写入的增量进度文件（每完成一个书源刷新一次结果）
            merge_wake_ms(&mut next_wake, now, 250);
        }
        if app.records_backup_pending() {
            merge_wake_ms(&mut next_wake, now, 400);
        }
        if power.as_ref().map(|p| !p.is_alive()).unwrap_or(true) {
            let wait_ms = last_power_try
                .map(|t| std::time::Duration::from_secs(power_retry_wait).saturating_sub(t.elapsed()).as_millis().min(i32::MAX as u128).max(1) as i64)
                .unwrap_or(1);
            merge_wake_ms(&mut next_wake, now, wait_ms);
        }
        if let Some(at) = banner_clear_at {
            merge_wake(&mut next_wake, at);
        }
        if let Some(at) = frontlight_restore_at {
            merge_wake(&mut next_wake, at);
        }
        if hall.sysfs_poll_needed() {
            merge_wake_ms(&mut next_wake, now, input::HALL_SYSFS_POLL_MS as i64);
        }
        if let Some(ms) = keys.next_scan_ms() {
            merge_wake_ms(&mut next_wake, now, ms as i64);
        }
        if reader_clock_shown {
            // 对齐下一分钟整点后 20ms 唤醒，刷新时钟
            let rem_ms = 60_000u64 - (unix_ms % 60_000) + 20;
            merge_wake_ms(&mut next_wake, now, rem_ms as i64);
        }
        let mut auto_active = app.auto_turn_bar_visible() && !screensaver_active && !cover_closed;
        let auto_interval = std::time::Duration::from_secs(app.config.auto_page_interval.max(1) as u64);
        let auto_iv_ms = auto_interval.as_millis().max(1) as u64;
        let auto_tick_ms = auto_turn_tick_ms(auto_iv_ms);
        // 自动翻页期间阻止设备休眠（提醒弹窗等待用户响应时也保持唤醒）
        let keep_awake = app.config.auto_page_turn && !screensaver_active && !cover_closed
            && (auto_active || app.auto_reminder_open());
        auto_awake.set(keep_awake);
        // 定时提醒：连续自动翻页到点后弹出“还再看吗？”
        if app.auto_reminder_open() {
            auto_reminder_due = None;
        } else if app.config.auto_page_turn && app.config.auto_page_reminder {
            if auto_active {
                let mins = app.config.auto_page_reminder_minutes.max(1) as u64;
                let rem_iv = std::time::Duration::from_secs(mins * 60);
                let now = std::time::Instant::now();
                let due = *auto_reminder_due.get_or_insert(now + rem_iv);
                if now >= due {
                    app.open_auto_turn_reminder();
                    auto_active = false;
                    auto_reminder_due = None;
                    merge_wake_ms(&mut next_wake, now, 1);
                } else {
                    let wait = due.saturating_duration_since(now).as_millis().min(i32::MAX as u128).max(1) as i64;
                    merge_wake_ms(&mut next_wake, now, wait);
                }
            } else {
                auto_reminder_due = None;
            }
        } else {
            auto_reminder_due = None;
        }
        if app.auto_reminder_open() {
            let rem = app.auto_reminder_remaining_ms().max(1).min(i32::MAX as u64) as i64;
            merge_wake_ms(&mut next_wake, now, rem);
        }
        if auto_active {
            let now = std::time::Instant::now();
            let due = *auto_turn_next.get_or_insert(now + auto_interval);
            let start = due.checked_sub(auto_interval).unwrap_or(now);
            let elapsed_ms = now.saturating_duration_since(start).as_millis() as u64;
            // 下一次唤醒：翻页到期 或 进度条下一格步进，两者取早
            let next_step_ms = ((elapsed_ms / auto_tick_ms) + 1).saturating_mul(auto_tick_ms).min(auto_iv_ms);
            let next_tick = start + std::time::Duration::from_millis(next_step_ms);
            let wake = if due <= now { now } else { due.min(next_tick) };
            merge_wake(&mut next_wake, wake);
        } else {
            auto_turn_next = None;
            app.auto_turn_progress = 0.0;
        }
        let timeout: i32 = match next_wake {
            Some(at) => {
                let now = std::time::Instant::now();
                if at <= now { 1 } else { at.duration_since(now).as_millis().min(i32::MAX as u128).max(1) as i32 }
            }
            None => -1,
        };
        let r = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if r < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted { continue; }
            eprintln!("poll failed: {}", e);
            continue;
        }
        if let Some(idx) = notify_idx {
            if idx < fds.len() && (fds[idx].revents & libc::POLLIN) != 0 {
                crate::notify::drain();
            }
        }

        // 电源监听管道挂断：丢弃旧 watcher，下一轮循环自动重启
        if power_fd >= 0 && (fds[1].revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0 {
            eprintln!("power watcher closed (revents=0x{:x}), restarting", fds[1].revents);
            if let Some(old) = power.take() { drop(old); }
            last_power_try = None;
            power_retry_wait = 5;
        }
        // 触摸设备异常（长休眠后驱动重置/设备重枚举）：重开输入设备恢复事件流
        if (fds[0].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            eprintln!("input device error revents=0x{:x}, reopening", fds[0].revents);
            input.reopen(&input_path);
        }
        let mut key_error = false;
        for idx in 0..key_fds.len() {
            let pidx = 5 + idx;
            if pidx < fds.len() && (fds[pidx].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                eprintln!("keys device error idx={} revents=0x{:x}, reopening", idx, fds[pidx].revents);
                key_error = true;
            }
        }
        if key_error { keys.reopen(); }
        let mut hotplug_changed = false;
        if let Some(idx) = key_hot_idx {
            if idx < fds.len() {
                let rev = fds[idx].revents;
                if (rev & libc::POLLIN) != 0 { hotplug_changed = keys.drain_hotplug(); }
                if (rev & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                    eprintln!("keys: hotplug watcher error revents=0x{:x}, fallback to periodic scan", rev);
                    keys.close_hotplug();
                }
            }
        }
        if let Some(idx) = hall_notify_idx {
            if idx < fds.len() {
                let rev = fds[idx].revents;
                if (rev & libc::POLLIN) != 0 { hall.drain_notify(); }
                if (rev & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                    eprintln!("hall: notify watcher error revents=0x{:x}, fallback to polling", rev);
                    hall.close_notify();
                }
            }
        }
        if hall_fd >= 0 && (fds[4].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            eprintln!("hall device error revents=0x{:x}, reopening", fds[4].revents);
            hall.reopen();
        }
        // 霍尔传感器事件：sysfs 轮询 + 输入设备（SW_LID）事件
        let mut hall_events: Vec<HallEvent> = Vec::new();
        if let Some(he) = hall.poll_sysfs() { hall_events.push(he); }
        if hall_fd >= 0 && (fds[4].revents & libc::POLLIN) != 0 {
            if let Some(he) = hall.read_event() { hall_events.push(he); }
        }

        // 后台任务完成 / 超时 / 进程退出
        if app.has_pending() {
            let mut done: Option<Result<serde_json::Value, String>> = None;
            if worker_fd >= 0 && (fds[2].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0 {
                done = app.client.as_mut().and_then(|c| c.poll_async_ready());
            }
            if done.is_none() {
                done = app.client.as_mut().and_then(|c| c.check_timeout());
            }
            if done.is_none() && worker_fd < 0 {
                done = Some(Err("后台进程不可用".to_string()));
            }
            if let Some(res) = done {
                let before_clean = app.clean_key();
                let before_menu = app.reader_menu_open();
                let before_page = app.page_key();
                app.on_worker_result(res);
                if app.quit { eprintln!("quit requested"); break; }
                let menu_after = app.reader_menu_open();
                let clean = before_clean != app.clean_key();
                let overlay = app.overlay_open();
                let menu_open = !before_menu && menu_after;
                let after_page = app.page_key();
                let page_dir = page_turn_dir(&before_page, &after_page);
                let page_turn = !clean && !menu_open && before_page != after_page;
                if screensaver_active {
                    // 休眠屏保期间只更新状态不重绘，唤醒时统一整屏重绘
                    app.flash = true;
                } else {
                let t1 = std::time::Instant::now();
                app.render(&mut canvas);
                let t2 = std::time::Instant::now();
                framebuffer.partial_refresh = true;
                framebuffer.refresh_mode = app.effective_refresh_mode();
                framebuffer.present(&canvas.buf, clean, page_turn, overlay, page_dir);
                app.flash = false;
                let t3 = std::time::Instant::now();
                crate::trace_log!("worker result render={}ms present={}ms", (t2 - t1).as_millis(), (t3 - t2).as_millis());
                }
            }
        } else if worker_fd >= 0 && (fds[2].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0 {
            // 理论上不会走到：没有 App 层 pending 时 client 不会处于 pending
            if let Some(c) = app.client.as_mut() { let _ = c.poll_async_ready(); }
        }
        if !app.has_pending() {
            if let Some(c) = app.client.as_mut() { c.maybe_stop_idle(std::time::Duration::from_secs(crate::worker::WORKER_IDLE_SECS)); }
        }
        if app.poll_import() && !screensaver_active {
            let overlay = app.overlay_open();
            let t0 = std::time::Instant::now();
            app.render(&mut canvas);
            let t1 = std::time::Instant::now();
            framebuffer.partial_refresh = true;
            framebuffer.refresh_mode = app.effective_refresh_mode();
            framebuffer.present(&canvas.buf, false, false, overlay, 0);
            app.flash = false;
            let t2 = std::time::Instant::now();
            crate::trace_log!("import update render={}ms present={}ms", (t1 - t0).as_millis(), (t2 - t1).as_millis());
        }
        // 自动翻页：进度条按步进填充；到点后走与实体翻页键相同的下一页逻辑（含翻页动画/进度保存）
        if auto_active {
            let now = std::time::Instant::now();
            if auto_turn_due(&mut auto_turn_next, now, auto_interval) {
                crate::trace_log!("auto page: next (interval={}s)", app.config.auto_page_interval);
                app.auto_turn_progress = 0.0;
                if apply_ui_event(&mut app, &mut canvas, &mut framebuffer, UiEvent::PageNext) {
                    eprintln!("quit requested");
                    break;
                }
            } else {
                let due = auto_turn_next.unwrap_or(now + auto_interval);
                let start = due.checked_sub(auto_interval).unwrap_or(now);
                let elapsed_ms = now.saturating_duration_since(start).as_millis() as u64;
                let frac = auto_turn_progress_fraction(elapsed_ms, auto_iv_ms);
                if (app.auto_turn_progress - frac).abs() > 0.0001 {
                    app.auto_turn_progress = frac;
                    app.render(&mut canvas);
                    framebuffer.partial_refresh = true;
                    framebuffer.refresh_mode = app.effective_refresh_mode();
                    // 进度条每次只新增一小段填充，异步局部刷新避免阻塞触摸响应
                    framebuffer.skip_wait = true;
                    framebuffer.present(&canvas.buf, false, false, false, 0);
                    app.flash = false;
                }
            }
        }
        if r == 0 && hall_events.is_empty() { continue; }

        if power_alive && (fds[1].revents & libc::POLLIN) != 0 {
            if let Some(w) = power.as_ref() {
                w.drain_pipe();
                while let Some(pev) = w.try_recv() {
                    match pev {
                        power::PowerEvent::GoingToSuspend => {
                            eprintln!("power: going to suspend, saving progress");
                            app.on_suspend();
                            suspend_started_at = Some(std::time::Instant::now());
                            banner_clear_at = None;
                            frontlight_restore_at = None;
                            // 进入休眠前显示开屏图作为休眠屏保；期间屏蔽后台重绘，唤醒时整屏 GC16 恢复
                            enter_sleep_screen(&mut app, &mut framebuffer, &mut splash_loaded, &mut splash_buf, &mut screensaver_active);
                        }
                        power::PowerEvent::ReadyToSuspend => {
                            // powerd 会在真正挂起前约 10s 发 readyToSuspend；把休眠计时起点更新到这里
                            if suspend_started_at.is_some() {
                                suspend_started_at = Some(std::time::Instant::now());
                            }
                            eprintln!("power: ready to suspend");
                        }
                        power::PowerEvent::OutOfSuspend | power::PowerEvent::WakeupFromSuspend => {
                            // outOfScreenSaver 与 wakeupFromSuspend 可能先后到达（相隔可达 1 秒），窗口内只重绘一次
                            resume_redraw(&mut app, &mut canvas, &mut framebuffer, &mut input, &mut keys, &mut hall, &input_path, &profile,
                                &mut screensaver_active, &mut last_resume_redraw, &mut suspend_started_at,
                                &mut frontlight_restore_at, &mut banner_clear_at, can_deep_sleep);
                        }
                        power::PowerEvent::Charging | power::PowerEvent::NotCharging => {
                            // 插拔电源：立即重绘状态栏，切换充电闪电/电量填充图标（休眠屏保期间不重绘）
                            app.invalidate_battery_cache();
                            if !screensaver_active {
                            let t0 = std::time::Instant::now();
                            app.render(&mut canvas);
                            let t1 = std::time::Instant::now();
                            framebuffer.partial_refresh = true;
                            framebuffer.refresh_mode = app.effective_refresh_mode();
                            let overlay = app.overlay_open();
                            framebuffer.present(&canvas.buf, false, false, overlay, 0);
                            app.flash = false;
                            let t2 = std::time::Instant::now();
                            crate::trace_log!("power: charging state changed, redraw render={}ms present={}ms", (t1 - t0).as_millis(), (t2 - t1).as_millis());
                            }
                        }
                    }
                }
            }
        }

        // Web 页面增删书籍/书源后，经自管道唤醒并刷新当前界面
        if web_fd >= 0 && (fds[3].revents & libc::POLLIN) != 0 {
            // 先处理 Web 发起的截图请求：主循环持有当前真实画面
            crate::feedback::process_capture_request(&app.store.root, &canvas);
            let before = app.clean_key();
            let input_applied = app.on_web_change();
            if (app.screen != Screen::Reader || input_applied) && !screensaver_active {
                let t0 = std::time::Instant::now();
                app.render(&mut canvas);
                let t1 = std::time::Instant::now();
                framebuffer.partial_refresh = true;
                framebuffer.refresh_mode = app.effective_refresh_mode();
                let clean = before != app.clean_key();
                let overlay = app.overlay_open();
                framebuffer.present(&canvas.buf, clean, false, overlay, 0);
                app.flash = false;
                let t2 = std::time::Instant::now();
                crate::trace_log!("web change redraw render={}ms present={}ms", (t1 - t0).as_millis(), (t2 - t1).as_millis());
            }
        }

        if (fds[0].revents & libc::POLLIN) != 0 {
            // 一次取干已排队的触摸事件，连续点击逐条生效后再统一刷新
            let events = input.drain_events();
            // 休眠屏保/合盖期间不操作界面；唤醒锁屏状态下首次触摸先解除锁屏
            if !events.is_empty() {
                if screensaver_active || cover_closed {
                    if screensaver_active && !cover_closed {
                        dismiss_splash(&mut app, &mut canvas, &mut framebuffer, &mut screensaver_active, &mut last_resume_redraw);
                    }
                } else {
                    auto_turn_next = None;
                    app.auto_turn_progress = 0.0;
                    if apply_ui_events(&mut app, &mut canvas, &mut framebuffer, &events) { eprintln!("quit requested"); break; }
                }
            }
        }

        // 实体翻页键与蓝牙翻页器（多设备）：按下即翻页，休眠/合盖期间忽略
        // 本轮刚发生设备热插拔时跳过读取，避免旧 fd 列表与新设备索引错位，下一轮 poll 再处理
        if !key_error && !hotplug_changed {
            let mut quit_from_key = false;
            for idx in 0..key_fds.len() {
                let pidx = 5 + idx;
                if pidx >= fds.len() { break; }
                if (fds[pidx].revents & libc::POLLIN) != 0 {
                    if let Some(ev) = keys.read_event_at(idx) {
                        if screensaver_active && !cover_closed {
                            dismiss_splash(&mut app, &mut canvas, &mut framebuffer, &mut screensaver_active, &mut last_resume_redraw);
                        } else if !(screensaver_active || cover_closed) {
                            auto_turn_next = None;
                            app.auto_turn_progress = 0.0;
                            if apply_ui_event(&mut app, &mut canvas, &mut framebuffer, ev) {
                                eprintln!("quit requested");
                                quit_from_key = true;
                                break;
                            }
                        }
                    }
                }
            }
            if quit_from_key { break; }
        }

        // 霍尔传感器合盖/开盖：与 powerd 休眠事件共用同一套屏保与唤醒重绘逻辑（幂等）
        for he in hall_events {
            match he {
                HallEvent::CoverClosed => {
                    cover_closed = true;
                    eprintln!("hall: cover closed");
                    app.on_suspend();
                    suspend_started_at = Some(std::time::Instant::now());
                    banner_clear_at = None;
                    frontlight_restore_at = None;
                    enter_sleep_screen(&mut app, &mut framebuffer, &mut splash_loaded, &mut splash_buf, &mut screensaver_active);
                }
                HallEvent::CoverOpened => {
                    cover_closed = false;
                    eprintln!("hall: cover opened");
                    if screensaver_active {
                        dismiss_splash(&mut app, &mut canvas, &mut framebuffer, &mut screensaver_active, &mut last_resume_redraw);
                    } else {
                        resume_redraw(&mut app, &mut canvas, &mut framebuffer, &mut input, &mut keys, &mut hall, &input_path, &profile,
                            &mut screensaver_active, &mut last_resume_redraw, &mut suspend_started_at,
                            &mut frontlight_restore_at, &mut banner_clear_at, can_deep_sleep);
                    }
                }
            }
        }
    }
    // 正常退出：若频率为「每次退出」则同步完成一次阅读记录备份
    app.auto_backup_on_exit();
}

#[cfg(test)]
mod tests {
    use super::{auto_turn_due, auto_turn_progress_fraction, auto_turn_tick_ms};

    #[test]
    fn auto_turn_due_resets_after_firing() {
        let now = std::time::Instant::now();
        let iv = std::time::Duration::from_secs(15);
        let mut due = None;
        assert!(!auto_turn_due(&mut due, now, iv));
        assert_eq!(due, Some(now + iv));
        assert!(!auto_turn_due(&mut due, now + std::time::Duration::from_secs(14), iv));
        assert!(auto_turn_due(&mut due, now + std::time::Duration::from_secs(15), iv));
        assert_eq!(due, Some(now + std::time::Duration::from_secs(30)));
        assert!(!auto_turn_due(&mut due, now + std::time::Duration::from_secs(29), iv));
    }

    #[test]
    fn auto_turn_tick_scales_with_interval() {
        assert_eq!(auto_turn_tick_ms(15000), 1875);
        assert_eq!(auto_turn_tick_ms(30000), 3750);
        assert_eq!(auto_turn_tick_ms(60000), 7500);
        assert_eq!(auto_turn_tick_ms(120000), 8000);
        assert_eq!(auto_turn_tick_ms(1000), 400);
    }

    #[test]
    fn auto_turn_progress_is_stepwise_and_reaches_full() {
        let iv = 15000u64;
        let tick = auto_turn_tick_ms(iv);
        assert_eq!(auto_turn_progress_fraction(0, iv), 0.0);
        assert_eq!(auto_turn_progress_fraction(tick / 2, iv), 0.0);
        assert!((auto_turn_progress_fraction(tick, iv) - tick as f32 / iv as f32).abs() < 1e-6);
        assert!((auto_turn_progress_fraction(iv, iv) - 1.0).abs() < 1e-4);
        // 单调递增
        let mut prev = 0.0f32;
        for ms in (0..=iv).step_by(250) {
            let p = auto_turn_progress_fraction(ms, iv);
            assert!(p + 1e-6 >= prev);
            prev = p;
        }
    }
}
