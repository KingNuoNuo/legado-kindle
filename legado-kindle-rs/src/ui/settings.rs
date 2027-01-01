use super::*;
use legado_ipc::WorkerRequest;

/// SSH 空闲自动关闭阈值：10 分钟无访问且没有已建立的连接时关闭 Dropbear。
pub const SSH_IDLE_CLOSE_MS: u64 = 10 * 60 * 1000;

// 无线 / 蓝牙状态由后台线程周期查询后写入这里：每次查询都要 fork lipc-get-prop（真机数十毫秒），
// 界面重绘（设置页、阅读菜单开关）只读缓存，绝不在渲染线程里同步等待进程退出。
static WIFI_STATE: std::sync::Mutex<Option<(bool, bool)>> = std::sync::Mutex::new(None);
static BT_STATE: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
static STATUS_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 查询系统无线总开关与连接状态（阻塞，仅后台线程或首次兜底调用）。
/// 系统无线总开关是 com.lab126.cmd wirelessEnable（0=关闭/飞行模式，1=开启），
/// 对应系统设置里的无线开关；com.lab126.wifid enable 只读恒为 1 且会被框架重新打开。
pub fn query_wifi_status() -> (bool, bool) {
    let on = match crate::frontlight::lipc_get_int("com.lab126.cmd", "wirelessEnable") {
        Some(v) => v != 0,
        None => {
            let st = crate::frontlight::lipc_get("com.lab126.wifid", "cmState").unwrap_or_default();
            let su = st.trim().to_ascii_uppercase();
            !(su.is_empty() || su == "NA" || su == "OFF" || su == "DISABLED")
        }
    };
    let conn = if on {
        crate::frontlight::lipc_get("com.lab126.wifid", "cmState").map(|s| s.trim().eq_ignore_ascii_case("CONNECTED")).unwrap_or(false)
    } else { false };
    (on, conn)
}

/// 查询蓝牙开关状态（阻塞，仅后台线程或首次兜底调用）。
pub fn query_bluetooth_status() -> bool {
    match crate::frontlight::lipc_get_int("com.lab126.btfd", "BTstate") {
        Some(v) => v != 0,
        None => super::rfkill_or_sysfs_bluetooth(),
    }
}

/// 写入状态缓存并递增版本号（界面据此在状态变化时刷新一次）。
pub fn publish_device_status(wifi: Option<(bool, bool)>, bt: Option<bool>) {
    let mut changed = false;
    if let Some(w) = wifi {
        if let Ok(mut g) = WIFI_STATE.lock() {
            if *g != Some(w) { *g = Some(w); changed = true; }
        }
    }
    if let Some(b) = bt {
        if let Ok(mut g) = BT_STATE.lock() {
            if *g != Some(b) { *g = Some(b); changed = true; }
        }
    }
    if changed { STATUS_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
}

pub fn device_status_version() -> u64 { STATUS_VERSION.load(std::sync::atomic::Ordering::Relaxed) }

/// 读取缓存的蓝牙状态（未查询过返回 None）。
pub(super) fn cached_bluetooth() -> Option<bool> {
    BT_STATE.lock().ok().and_then(|g| *g)
}

/// 读取 /proc/net/tcp*，判断指定端口是否存在 ESTABLISHED 连接（state=01）。
fn tcp_port_established(path: &str, port: u16) -> bool {
    let Ok(s) = fs::read_to_string(path) else { return false; };
    let needle = format!(":{:04X}", port);
    s.lines().skip(1).any(|line| {
        let mut it = line.split_whitespace();
        let _ = it.next();
        let Some(local) = it.next() else { return false; };
        let Some(state) = it.next() else { return false; };
        state == "01" && local.to_ascii_uppercase().ends_with(&needle)
    })
}

/// 读取字体 `name` 表并生成界面显示名：优先使用字体内部名称（中文名优先），
/// 解析失败时才回退到文件名。按路径与文件 mtime/size 缓存，避免每帧重读字体。
fn be_u16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2).map(|x| u16::from_be_bytes([x[0], x[1]]))
}

fn be_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

fn read_font_name_table(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head).ok()?;
    // TTC（字体集合）取第一个字体面，与 FontCtx::load 默认的 collection_index=0 一致
    let sfnt_off: u64 = if &head[0..4] == b"ttcf" { u64::from(be_u32(&head, 12)?) } else { 0 };
    // 非 TTC 也需回到 0：上面多读了 4 字节，避免错位越过首条表记录
    f.seek(SeekFrom::Start(sfnt_off)).ok()?;
    let mut dir = [0u8; 12];
    f.read_exact(&mut dir).ok()?;
    let num_tables = be_u16(&dir, 4)? as usize;
    if num_tables == 0 || num_tables > 4096 { return None; }
    let mut records = vec![0u8; num_tables * 16];
    f.read_exact(&mut records).ok()?;
    let mut name_off = 0u64;
    let mut name_len = 0u32;
    let mut found = false;
    for i in 0..num_tables {
        let p = i * 16;
        if &records[p..p + 4] == b"name" {
            name_off = u64::from(be_u32(&records, p + 8)?);
            name_len = be_u32(&records, p + 12)?;
            found = true;
            break;
        }
    }
    if !found || name_len < 6 || name_len > 16 * 1024 * 1024 { return None; }
    f.seek(SeekFrom::Start(name_off)).ok()?;
    let mut nt = vec![0u8; name_len as usize];
    f.read_exact(&mut nt).ok()?;
    Some(nt)
}

fn font_name_locale_score(platform: u16, lang: u16) -> i32 {
    let plat = match platform {
        0 | 3 => 30,
        1 => 10,
        _ => return -1,
    };
    let locale = match lang {
        0x0804 => 100, // 简体中文
        0x0404 | 0x0C04 | 0x1004 | 0x1404 => 90, // 繁体中文
        0x0409 => 70, // 英文
        0 => 20,
        _ => 30,
    };
    plat + locale
}

fn decode_font_name_raw(platform: u16, raw: &[u8]) -> Option<String> {
    match platform {
        0 | 3 => {
            if raw.len() < 2 { return None; }
            let units: Vec<u16> = raw.chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units).ok()
        }
        1 => Some(raw.iter().map(|&b| b as char).collect()),
        _ => None,
    }
}

fn update_font_name(best: &mut Option<(i32, String)>, score: i32, text: String) {
    let text = clean_font_name(&text);
    if text.is_empty() { return; }
    if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
        *best = Some((score, text));
    }
}

fn clean_font_name(s: &str) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for ch in s.chars() {
        if ch == '\0' || ch.is_control() || ch.is_whitespace() {
            if !out.is_empty() && !prev_space { out.push(' '); prev_space = true; }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn is_regular_style(s: &str) -> bool {
    let t = s.trim().to_ascii_lowercase();
    matches!(t.as_str(), "" | "regular" | "normal" | "roman" | "常规" | "普通" | "标准")
}

/// 解析 OpenType `name` 表：优先 Typographic Family(16)/Family(1) + Subfamily(17/2)，
/// 缺失时退回 Full Name(4)。同一 nameID 有多语言记录时中文优先。
fn parse_font_name_table(nt: &[u8]) -> Option<String> {
    if nt.len() < 6 { return None; }
    let count = be_u16(nt, 2)? as usize;
    let str_off = be_u16(nt, 4)? as usize;
    let rec_end = 6usize.checked_add(count.checked_mul(12)?)?;
    if rec_end > nt.len() { return None; }
    let (mut fam16, mut fam1, mut sub17, mut sub2, mut full4) = (None, None, None, None, None);
    for i in 0..count {
        let p = 6 + i * 12;
        let platform = be_u16(nt, p)?;
        let lang = be_u16(nt, p + 4)?;
        let name_id = be_u16(nt, p + 6)?;
        if !matches!(name_id, 1 | 2 | 4 | 16 | 17) { continue; }
        let len = be_u16(nt, p + 8)? as usize;
        let off = be_u16(nt, p + 10)? as usize;
        let start = str_off.checked_add(off)?;
        let end = start.checked_add(len)?;
        if end > nt.len() { continue; }
        let Some(text) = decode_font_name_raw(platform, &nt[start..end]) else { continue; };
        let score = font_name_locale_score(platform, lang);
        if score < 0 { continue; }
        match name_id {
            16 => update_font_name(&mut fam16, score, text),
            1 => update_font_name(&mut fam1, score, text),
            17 => update_font_name(&mut sub17, score, text),
            2 => update_font_name(&mut sub2, score, text),
            4 => update_font_name(&mut full4, score, text),
            _ => {}
        }
    }
    let (mut name, has_family) = if let Some((_, s)) = fam16 {
        (s, true)
    } else if let Some((_, s)) = fam1 {
        (s, true)
    } else if let Some((_, s)) = full4 {
        (s, false)
    } else {
        return None;
    };
    let sub = sub17.or(sub2).map(|(_, s)| s).unwrap_or_default();
    if has_family && !is_regular_style(&sub) && !sub.is_empty() {
        if !name.to_lowercase().ends_with(&sub.to_lowercase()) {
            name.push(' ');
            name.push_str(&sub);
        }
    }
    let name = clean_font_name(&name);
    if name.is_empty() { None } else { Some(name) }
}

pub(super) fn font_display_name(path: &std::path::Path) -> String {
    type FontCache = std::collections::HashMap<String, (u64, u64, String)>;
    static CACHE: std::sync::LazyLock<std::sync::Mutex<FontCache>> =
        std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let key = path.display().to_string();
    let meta = std::fs::metadata(path).ok();
    let mtime = meta.as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    if let Ok(map) = CACHE.lock() {
        if let Some((mt, ln, name)) = map.get(&key) {
            if *mt == mtime && *ln == len { return name.clone(); }
        }
    }
    let name = read_font_name_table(path)
        .and_then(|nt| parse_font_name_table(&nt))
        .unwrap_or_else(|| {
            path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()).unwrap_or_else(|| "自定义".to_string())
        });
    if let Ok(mut map) = CACHE.lock() {
        map.insert(key, (mtime, len, name.clone()));
    }
    name
}

/// 用字体自身字形把显示名渲染成小位图（后台线程执行；字体文件读完即释放）。
fn render_font_preview_bitmap(path: &str, name: &str, ui_scale: f32, canvas_scale: f32, max_w: i32) -> Option<FontPreview> {
    let mut f = FontCtx::load(path).ok()?;
    f.scale = ui_scale;
    // 预览只用字体自身字形：缺字时不加载系统回退字体（省一次整字体解析），改由列表用界面字体显示名称
    let shown = super::fit_text(&mut f, name, FS_ITEM_TITLE, max_w);
    if shown.is_empty() || !f.supports_all(&shown) { return None; }
    let lb = f.line_box(FS_ITEM_TITLE);
    let logical_h = lb.height.max(FS_ITEM_TITLE as i32).max(1);
    let text_w = f.text_width(&shown, FS_ITEM_TITLE).max(1) as i32;
    let logical_w = text_w.min(max_w.max(1)) + 2;
    let mut c = Canvas::new_scaled(logical_w as usize, logical_h as usize, canvas_scale);
    c.clear(255);
    f.draw_text(&mut c, 0, 0, &shown, FS_ITEM_TITLE, 0);
    let alpha: Vec<u8> = c.buf.iter().map(|&v| 255u8.saturating_sub(v)).collect();
    Some(FontPreview { w: c.phys_w, h: c.phys_h, scale: canvas_scale, alpha })
}

/// 设置页行槽位（y 为行顶部，h 为根据字体度量算出的行高）
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SettingsRowSlot {
    pub y: i32,
    pub h: i32,
}

/// 设置页两栏的响应式布局：由 Typography 档位与字体行度量推导，渲染与点击共用同一份坐标。
#[derive(Clone, Debug, Default)]
pub(super) struct SettingsLayout {
    pub row_h: i32,
    pub row_gap: i32,
    pub header_display_y: i32,
    pub header_content_y: i32,
    pub header_system_y: i32,
    pub display: [SettingsRowSlot; 3],
    pub content: [SettingsRowSlot; 5],
    /// 系统分组：网络设置 / 问题反馈 / 关于 / 界面字号
    pub system: [SettingsRowSlot; 4],
}

impl App {
    /// 计算设置页行高：按当前 UI 档位下「主文字 + 次要文字」的实际行度量（ascent/descent/line_gap）得出；
    /// 默认不小于 104（保持既有视觉密度），字体度量变大时自动增高。
    pub(super) fn settings_row_want_height(&self) -> i32 {
        let lb_label = self.ui_font.line_box(FS_BODY);
        let lb_value = self.ui_font.line_box(FS_META);
        (lb_label.height + 2 + lb_value.height + 14).max(104)
    }

    /// 生成设置页两栏统一布局：空间不足时先压缩行间距（6→4→2），再按需压缩行高（不低于 84），
    /// 保证所有行 + 分组标题都落在底部导航栏上方。
    pub(super) fn settings_layout(&self) -> SettingsLayout {
        use crate::typography::SPACE_MIN;
        // 分组标题按当前档位实际字号预留：字上 8px、字高、字下 8px，避免大字号时压到卡片框
        let meta_eff = self.ui_font.effective_px(FS_META) as i32;
        let header_band = meta_eff + 2 * SPACE_MIN;
        let top = 138i32.max(94 + header_band);
        let bottom_limit = NAV_Y - 8;
        let header_span = 2 * header_band; // 两个分组标题额外占用的纵向高度
        let group_gaps = 2 + 4 + 3; // 3/5/4 行分组内部行间距数量
        let mut h = self.settings_row_want_height();
        let mut gap = 6i32;
        loop {
            let total = 12 * h + group_gaps * gap + header_span;
            if top + total <= bottom_limit { break; }
            if gap > 2 {
                gap -= 2;
                continue;
            }
            if h > 84 {
                h -= 1;
                continue;
            }
            break;
        }
        let slot = |y: i32| SettingsRowSlot { y, h };
        let g1 = top;
        let display = [slot(g1), slot(g1 + h + gap), slot(g1 + 2 * (h + gap))];
        let g1_end = g1 + 3 * h + 2 * gap;
        let header_content_y = g1_end + SPACE_MIN;
        let g2 = header_content_y + meta_eff + SPACE_MIN;
        let content = [
            slot(g2), slot(g2 + h + gap), slot(g2 + 2 * (h + gap)),
            slot(g2 + 3 * (h + gap)), slot(g2 + 4 * (h + gap)),
        ];
        let g2_end = g2 + 5 * h + 4 * gap;
        let header_system_y = g2_end + SPACE_MIN;
        let g3 = header_system_y + meta_eff + SPACE_MIN;
        let system = [
            slot(g3), slot(g3 + h + gap), slot(g3 + 2 * (h + gap)), slot(g3 + 3 * (h + gap)),
        ];
        SettingsLayout {
            row_h: h, row_gap: gap,
            header_display_y: g1 - SPACE_MIN - meta_eff, header_content_y, header_system_y,
            display, content, system,
        }
    }

    /// 「界面字号」行内 5 个档位 chip 的命中/绘制矩形：按文案实测宽度布局，右对齐；
    /// 空间不足时压缩内边距而不是缩小字号。
    pub(super) fn settings_tier_chips(&mut self, rx: i32, rw: i32, y: i32, h: i32) -> Vec<(crate::typography::FontTier, i32, i32, i32, i32)> {
        let tiers = crate::typography::FontTier::ALL;
        let right = rx + rw - 24;
        let left = rx + 102;
        let label_w = self.ui_text_width("界面字号", FS_BODY) as i32;
        let avail_left = left + label_w + 16;
        let gap = crate::typography::SPACE_MIN;
        let mut pad = 14i32;
        let mut widths: Vec<i32> = Vec::new();
        loop {
            widths.clear();
            for t in tiers.iter() {
                let tw = self.ui_text_width(t.label(), FS_BODY) as i32;
                widths.push((tw + pad * 2).max(56));
            }
            let total: i32 = widths.iter().sum::<i32>() + gap * (tiers.len() as i32 - 1);
            if avail_left + total <= right || pad <= crate::typography::SPACE_PAD_X { break; }
            pad -= 2;
        }
        let total: i32 = widths.iter().sum::<i32>() + gap * (tiers.len() as i32 - 1);
        let mut x = (right - total).max(avail_left);
        let ch = (h - 32).clamp(48, 64);
        let cy = y + (h - ch) / 2;
        let mut out = Vec::new();
        for (i, t) in tiers.iter().enumerate() {
            out.push((*t, x, cy, widths[i], ch));
            x += widths[i] + gap;
        }
        out
    }

    pub fn ssh_running() -> bool {
        if let Ok(s) = fs::read_to_string("/tmp/legado-dropbear.pid") {
            if let Ok(pid) = s.trim().parse::<i32>() {
                return unsafe { libc::kill(pid, 0) == 0 };
            }
        }
        false
    }

    pub(super) fn toggle_ssh(&mut self, on: bool) {
        let cmd = if on { "/bin/sh /mnt/us/legado-kindle/ssh/ssh.sh on" } else { "/bin/sh /mnt/us/legado-kindle/ssh/ssh.sh off" };
        let c = std::ffi::CString::new(cmd).unwrap();
        let ok = unsafe { libc::system(c.as_ptr()) } == 0;
        self.ssh_idle_since = if ok && on { Some(std::time::Instant::now()) } else { None };
        self.message = if ok {
            if on { "SSH 已开启（端口 2222）".to_string() } else { "SSH 已关闭".to_string() }
        } else { "SSH 切换失败".to_string() };
        self.flash = false;
    }

    /// 是否有已建立的 SSH 连接（防止空闲关闭打断正在使用的会话）。
    pub fn ssh_connected() -> bool {
        tcp_port_established("/proc/net/tcp", 2222) || tcp_port_established("/proc/net/tcp6", 2222)
    }

    /// SSH 空闲自动关闭：无已建立连接且超过阈值时停止 Dropbear。
    pub fn ssh_idle_check(&mut self) -> bool {
        if !Self::ssh_running() {
            self.ssh_idle_since = None;
            return false;
        }
        if Self::ssh_connected() {
            self.ssh_idle_since = Some(std::time::Instant::now());
            return false;
        }
        let since = *self.ssh_idle_since.get_or_insert_with(std::time::Instant::now);
        if (since.elapsed().as_millis() as u64) < SSH_IDLE_CLOSE_MS { return false; }
        self.toggle_ssh(false);
        self.ssh_idle_since = None;
        self.message = "SSH 空闲已自动关闭".to_string();
        if matches!(self.screen, Screen::Library | Screen::FeedbackHint | Screen::FeedbackList | Screen::FeedbackDetail | Screen::Settings) { self.flash = true; }
        eprintln!("ssh: idle timeout, service stopped");
        true
    }

    /// 距离 SSH 空闲自动关闭的唤醒毫秒数（供主循环 poll 超时）；有连接时每 5 秒采样一次。
    pub fn ssh_idle_wake_ms(&mut self) -> Option<i32> {
        if !Self::ssh_running() {
            self.ssh_idle_since = None;
            return None;
        }
        if Self::ssh_connected() {
            self.ssh_idle_since = Some(std::time::Instant::now());
            return Some(5000);
        }
        let since = *self.ssh_idle_since.get_or_insert_with(std::time::Instant::now);
        let remain = SSH_IDLE_CLOSE_MS.saturating_sub(since.elapsed().as_millis() as u64);
        Some(remain.min(5000).max(1) as i32)
    }

    pub(super) fn current_font_name(&self) -> String {
        let p = self.config.font_path.as_str();
        for fam in 0..4u8 {
            if font_path_for(fam) == p { return font_family_name(fam).to_string(); }
        }
        if p.starts_with("/usr/java/lib/fonts/") && self.config.font_family < 4 {
            return font_family_name(self.config.font_family).to_string();
        }
        font_display_name(std::path::Path::new(p))
    }

    pub(super) fn scan_font_items(&self) -> Vec<FontItem> {
        let mut items: Vec<FontItem> = Vec::new();
        for fam in 0..4u8 {
            items.push(FontItem { path: font_path_for(fam), name: font_family_name(fam).to_string(), builtin: true });
        }
        let mut custom: Vec<FontItem> = Vec::new();
        if let Ok(rd) = fs::read_dir("/mnt/us/fonts") {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_file() { continue; }
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if fname.starts_with('.') { continue; }
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                if ext != "ttf" && ext != "otf" && ext != "ttc" { continue; }
                let name = font_display_name(&p);
                custom.push(FontItem { path: p.display().to_string(), name, builtin: false });
            }
        }
        custom.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        items.extend(custom);
        items
    }

    pub(super) fn open_font_picker(&mut self) {
        // 只读目录与 name 表（已缓存），不做同步字体解析；预览位图由后台线程异步填充
        self.font_items = self.scan_font_items();
        self.font_page = 0;
        if let Some(pos) = self.font_items.iter().position(|it| it.path == self.config.font_path) {
            self.font_page = pos / FONT_ROWS;
        }
        self.font_picker = true;
        self.message.clear();
        self.flash = false;
    }

    /// 选中字体 / 关闭弹窗时停止后台预览任务（保留已生成的位图缓存），
    /// 避免后台线程继续读取其它 10MB 级字体文件与主线程切换字体抢 I/O。
    pub fn cancel_font_previews(&mut self) {
        self.font_preview_queue.clear();
        self.font_preview_requested.clear();
        self.font_preview_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.font_preview_dirty = false;
    }

    pub(super) fn select_font_path(&mut self, path: &str) {
        self.cancel_font_previews();
        self.with_busy("正在切换字体", "正在加载字体文件，请稍候…", |me| {
            match FontCtx::load(path) {
                Ok(mut f) => {
                    f.scale = me.ui_font.scale;
                    f.attach_system_fallback(path);
                    me.font = f;
                    me.config.reader_style = 0;
                    me.config.font_path = path.to_string();
                    for fam in 0..4u8 {
                        if font_path_for(fam).as_str() == path { me.config.font_family = fam; break; }
                    }
                    me.store.save_config_now(&me.config);
                    if me.reader.is_some() { me.layout_keep_offset(None); }
                    let name = me.current_font_name();
                    me.message = format!("字体：{}", truncate(&name, 18));
                    me.font_picker = false;
                    me.flash = false;
                }
                Err(e) => {
                    me.message = format!("字体加载失败: {}", truncate(&e, 34));
                    me.font_picker = true;
                    me.flash = false;
                }
            }
        });
    }

    pub(super) fn tap_font_picker(&mut self, x: i32, y: i32) {
        if x < FONT_PICKER_X || x > FONT_PICKER_X + FONT_PICKER_W || y < FONT_PICKER_Y || y > FONT_PICKER_Y + FONT_PICKER_H {
            self.font_picker = false;
            self.cancel_font_previews();
            self.flash = false;
            return;
        }
        // 顶部：刷新 / 关闭
        if y >= FONT_PICKER_Y + 32 && y < FONT_PICKER_Y + 104 {
            if x >= 760 && x < 940 {
                self.clear_font_preview_cache();
                self.font_items = self.scan_font_items();
                self.font_page = 0;
                self.message.clear();
                self.flash = false;
                return;
            }
            if x >= 956 && x < 1136 {
                self.font_picker = false;
                self.cancel_font_previews();
                self.flash = false;
                return;
            }
        }
        // 字体列表
        if y >= FONT_ROW_TOP && y < FONT_ROW_TOP + FONT_ROWS as i32 * FONT_ROW_STEP && x >= 128 && x < 1144 {
            let row = ((y - FONT_ROW_TOP) / FONT_ROW_STEP) as usize;
            let ry = FONT_ROW_TOP + row as i32 * FONT_ROW_STEP;
            if row < FONT_ROWS && y < ry + FONT_ROW_H {
                let idx = self.font_page * FONT_ROWS + row;
                if let Some(item) = self.font_items.get(idx).cloned() {
                    self.select_font_path(&item.path);
                }
            }
            return;
        }
        // 翻页
        if y >= FONT_PAGER_Y && y < FONT_PAGER_Y + 88 {
            let pages = ((self.font_items.len() + FONT_ROWS - 1) / FONT_ROWS).max(1);
            if x >= 524 && x < 824 {
                if self.font_page > 0 { self.font_page -= 1; self.flash = false; }
                return;
            }
            if x >= 844 && x < 1144 {
                if self.font_page + 1 < pages { self.font_page += 1; self.flash = false; }
                return;
            }
        }
    }

    fn queue_font_previews(&mut self, items: &[(String, String)], canvas_scale: f32) {
        for (path, name) in items {
            if self.font_previews.contains_key(path) || self.font_preview_requested.contains(path) { continue; }
            self.font_preview_requested.insert(path.clone());
            self.font_preview_queue.push_back((path.clone(), name.clone()));
        }
        self.pump_font_previews(canvas_scale);
    }

    fn pump_font_previews(&mut self, canvas_scale: f32) {
        if self.font_preview_busy || self.font_preview_queue.is_empty() { return; }
        let n = self.font_preview_queue.len().min(16);
        let batch: Vec<(String, String)> = self.font_preview_queue.drain(..n).collect();
        self.font_preview_busy = true;
        let tx = self.font_preview_tx.clone();
        let gen = self.font_preview_gen.load(std::sync::atomic::Ordering::Relaxed);
        let gen_shared = self.font_preview_gen.clone();
        let ui_scale = self.ui_font.scale;
        let max_w = FONT_PREVIEW_MAX_W;
        std::thread::spawn(move || {
            for (path, name) in batch {
                // 用户已选中字体 / 关闭弹窗 / 刷新列表：立即停止后续字体加载，避免与主线程抢 I/O
                if gen_shared.load(std::sync::atomic::Ordering::Relaxed) != gen { break; }
                let res = render_font_preview_bitmap(&path, &name, ui_scale, canvas_scale, max_w);
                if gen_shared.load(std::sync::atomic::Ordering::Relaxed) != gen { break; }
                let _ = tx.send((gen, path, res, false));
                crate::notify::notify();
            }
            let _ = tx.send((gen, String::new(), None, true));
            crate::notify::notify();
        });
    }

    /// 主循环每轮调用：接收后台字体预览位图，有新结果时刷新字体弹窗。
    pub fn poll_font_previews(&mut self) {
        let mut changed = false;
        let mut finished = false;
        loop {
            match self.font_preview_rx.try_recv() {
                Ok((gen, path, res, done)) => {
                    if done { finished = true; continue; }
                    if gen != self.font_preview_gen.load(std::sync::atomic::Ordering::Relaxed) { continue; }
                    self.font_preview_requested.remove(&path);
                    self.font_previews.insert(path, res);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        if finished {
            self.font_preview_busy = false;
            let cs = if self.device_scale > 0.001 { self.device_scale } else { 1.0 };
            self.pump_font_previews(cs);
        }
        if changed { self.font_preview_dirty = true; }
        if !self.font_picker || !self.font_preview_dirty { return; }
        // 流式到达时限频合并重绘：首张立即刷新，其后至少间隔 500ms，批次结束补一次
        let now = std::time::Instant::now();
        let due = self.font_preview_flush_at
            .map(|t| now.duration_since(t).as_millis() >= 500)
            .unwrap_or(true);
        if due || finished {
            self.font_preview_dirty = false;
            self.font_preview_flush_at = Some(now);
            self.flash = true;
        }
    }

    pub fn font_preview_pending(&self) -> bool {
        self.font_preview_busy || !self.font_preview_queue.is_empty() || self.font_preview_dirty
    }

    pub(super) fn render_font_picker(&mut self, canvas: &mut Canvas) {
        draw_ui_card(canvas, FONT_PICKER_X, FONT_PICKER_Y, FONT_PICKER_W, FONT_PICKER_H, G_BORDER, 2.0);
        let x0 = FONT_PICKER_X + 40;
        self.ui_font.draw_text(canvas, x0, FONT_PICKER_Y + 38, "正文字体", FS_TITLE, 0);
        let total = self.font_items.len();
        let custom_n = self.font_items.iter().filter(|it| !it.builtin).count();
        let sub = format!("共 {} 个 · 自定义 {} 个", total, custom_n);
        self.ui_font.draw_text(canvas, x0, FONT_PICKER_Y + 100, &sub, FS_META, G_MUTED);
        self.draw_button(canvas, 760, FONT_PICKER_Y + 36, 180, 64, "刷新", FS_CONTROL, false);
        self.draw_button(canvas, 956, FONT_PICKER_Y + 36, 180, 64, "关闭", FS_CONTROL, false);
        canvas.fill_rect(x0, FONT_PICKER_Y + 146, FONT_PICKER_W - 80, 2, G_BORDER_SOFT);
        let pages = ((total + FONT_ROWS - 1) / FONT_ROWS).max(1);
        if self.font_page >= pages { self.font_page = pages - 1; }
        let page_items: Vec<FontItem> = (0..FONT_ROWS)
            .filter_map(|i| {
                let idx = self.font_page * FONT_ROWS + i;
                self.font_items.get(idx).cloned()
            })
            .collect();
        let mut need: Vec<(String, String)> = Vec::new();
        for (i, item) in page_items.iter().enumerate() {
            if !self.font_previews.contains_key(&item.path) && !self.font_preview_requested.contains(&item.path) {
                need.push((item.path.clone(), item.name.clone()));
            }
            let y = FONT_ROW_TOP + i as i32 * FONT_ROW_STEP;
            let current = item.path == self.config.font_path;
            let r = Canvas::ui_radius(1016, FONT_ROW_H);
            if current {
                canvas.fill_round_rect(128, y, 1016, FONT_ROW_H, r, 0);
            } else {
                canvas.fill_round_rect(128, y, 1016, FONT_ROW_H, r, G_SURFACE_ALT);
                canvas.stroke_round_rect(128, y, 1016, FONT_ROW_H, r, 2.0, G_BORDER_SOFT);
            }
            let name_color = if current { 255 } else { 0 };
            let mut drew = false;
            if let Some(Some(pv)) = self.font_previews.get(&item.path) {
                if (pv.scale - canvas.scale).abs() < 0.01 {
                    let logical_h = pv.h as f32 / canvas.scale.max(0.01);
                    let top = y as f32 + (FONT_ROW_H as f32 - logical_h) / 2.0;
                    let px = canvas.px(160.0).round() as i32;
                    let py = canvas.py(top).round() as i32;
                    canvas.blit_alpha_phys(px, py, pv.w, pv.h, &pv.alpha, name_color);
                    drew = true;
                }
            }
            if !drew {
                let shown = self.ui_fit_text(&item.name, FS_ITEM_TITLE, FONT_PREVIEW_MAX_W);
                self.ui_draw_text_ink(canvas, 160, y + FONT_ROW_H / 2, &shown, FS_ITEM_TITLE, name_color);
            }
            if current {
                self.ui_draw_text_ink_right(canvas, 1144 - 24, y + FONT_ROW_H / 2, "使用中", FS_META, 255);
            }
        }
        if !need.is_empty() { self.queue_font_previews(&need, canvas.scale); }
        self.draw_button(canvas, 524, FONT_PAGER_Y, 300, 80, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 844, FONT_PAGER_Y, 300, 80, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页", self.font_page + 1, pages);
        let info_fit = self.ui_fit_text(&info, FS_BODY, 360);
        self.ui_draw_text_ink(canvas, 136, FONT_PAGER_Y + 40, &info_fit, FS_BODY, G_MUTED);
        if !self.message.is_empty() {
            let m = truncate(&self.message, 46);
            self.ui_draw_text(canvas, 136, FONT_PICKER_Y + FONT_PICKER_H - 76, &m, FS_BODY, 0);
        } else {
            self.ui_font.draw_text(canvas, 136, FONT_PICKER_Y + FONT_PICKER_H - 76, "字体放到 /mnt/us/fonts，点「刷新」更新", FS_META, G_MUTED);
        }
    }

    pub(super) fn tap_settings(&mut self, x: i32, y: i32) {
        // 右上角「退出软件」
        if x >= sw() - 40 - 148 && x <= sw() - 40 && y >= 16 && y <= 72 {
            self.dialog = Some(Dialog { text: "退出阅读？".to_string(), detail: "退出后会回到系统界面，阅读进度已自动保存".to_string(), action: DialogAction::Exit });
            self.flash = false;
            return;
        }
        let layout = self.settings_layout();
        let lx = 40i32; let lw = 364i32;
        // 左栏（方案 B）：快捷开关是无边框列表行，整行只切换开关
        for i in 0..5usize {
            let slot = layout.content[i];
            if x >= lx && x <= lx + lw && y >= slot.y && y < slot.y + slot.h {
                match i {
                    0 => {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.store.save_config(&self.config);
                        self.flash = false;
                    }
                    1 => { self.toggle_wifi(); }
                    2 => { self.toggle_bt(); }
                    3 => { let on = !Self::ssh_running(); self.toggle_ssh(on); }
                    _ => { self.toggle_web_service(); }
                }
                return;
            }
        }
        // 左栏服务卡片：开关区只切换启用；点卡片其余区域进入配置子页（开关列与上方对齐）
        for i in 0..3usize {
            let slot = layout.system[i];
            if x >= lx && x <= lx + lw && y >= slot.y && y < slot.y + slot.h {
                let tx = lx + lw - 14 - 92;
                let ty = slot.y + (slot.h - 48) / 2;
                let on_toggle = x >= tx && x <= tx + 92 && y >= ty && y <= ty + 48;
                if i == 0 {
                    if on_toggle { self.toggle_fnreader_enabled(); } else { self.open_fnreader_settings(); }
                } else if i == 1 {
                    if on_toggle { self.toggle_opds_enabled(); } else { self.open_opds_settings(); }
                } else if on_toggle {
                    self.toggle_bookorbit_enabled();
                } else {
                    self.open_bookorbit_settings();
                }
                return;
            }
        }
        // 右栏设置行
        let rx = 420i32;
        let rw = SCREEN_W as i32 - 40 - rx;
        if x < rx || x > rx + rw { return; }
        let right = rx + rw - 24;
        // 阅读与显示：屏幕亮度 / 暖光调节（一键开关 + 减 / 加）
        for (i, slot) in layout.display[..2].iter().enumerate() {
            if y >= slot.y && y < slot.y + slot.h {
                let sw_x = right - 212 - 16 - 92;
                let minus_x = right - 212;
                let plus_x = right - 100;
                let bh = 64i32;
                let bby = slot.y + (slot.h - bh) / 2;
                let swy = slot.y + (slot.h - 48) / 2;
                if x >= sw_x && x <= sw_x + 92 && y >= swy && y <= swy + 48 {
                    if i == 0 { self.toggle_brightness_quick(); } else { self.toggle_amber_quick(); }
                } else if x >= minus_x && x < minus_x + 100 && y >= bby && y < bby + bh {
                    if i == 0 { self.adjust_brightness(-1); } else { self.adjust_amber(-1); }
                } else if x >= plus_x && x < plus_x + 100 && y >= bby && y < bby + bh {
                    if i == 0 { self.adjust_brightness(1); } else { self.adjust_amber(1); }
                }
                return;
            }
        }
        // 刷新模式
        {
            let slot = layout.display[2];
            if y >= slot.y && y < slot.y + slot.h {
                let minus = x >= right - 212 && x < right - 112;
                let plus = x >= right - 100 && x <= right;
                if minus || plus {
                    self.config.refresh_mode = (self.config.refresh_mode + if plus { 1 } else { 3 }) % 4;
                    self.store.save_config(&self.config);
                    self.message = format!("刷新模式：{}", refresh_mode_name(self.config.refresh_mode));
                    self.flash = false;
                }
                return;
            }
        }
        // 内容与资源：书源管理 / 规则设置 / 文件管理 / 备份与恢复 / 阅读统计（飞牛/OPDS 配置入口在左栏服务卡片）
        for (i, slot) in layout.content.iter().enumerate() {
            if y >= slot.y && y < slot.y + slot.h {
                match i {
                    0 => { self.open_sources_screen(); }
                    1 => { self.open_replace_screen(0, Screen::Settings); }
                    2 => { self.open_file_manage(Screen::Settings); }
                    3 => { self.open_backup_restore(); }
                    _ => { self.stats_back = Screen::Settings; self.open_stats_screen(); }
                }
                return;
            }
        }
        // 系统：网络设置 / 问题反馈 / 关于 / 界面字号
        for (i, slot) in layout.system.iter().enumerate() {
            if y >= slot.y && y < slot.y + slot.h {
                match i {
                    0 => self.open_network_settings(),
                    1 => { self.open_feedback_list(); }
                    2 => { self.settings_panel = Some(2); self.flash = true; }
                    _ => {
                        let chips = self.settings_tier_chips(rx, rw, slot.y, slot.h);
                        for (tier, cx, cy, cw, ch) in chips {
                            if x >= cx && x < cx + cw && y >= cy && y < cy + ch {
                                self.apply_ui_font_tier(tier, true);
                                return;
                            }
                        }
                    }
                }
                return;
            }
        }
    }

    /// 主循环每轮调用：后台线程刷新了无线/蓝牙状态且设置页正在显示时重绘一次。
    pub fn poll_device_status(&mut self) {
        let v = device_status_version();
        if v != self.device_status_seen {
            self.device_status_seen = v;
            if self.screen == Screen::Settings { self.flash = true; }
        }
    }

    /// 读后台线程缓存的无线状态；首次尚未查询时同步兜底一次（只发生在启动最初几秒）。
    pub(super) fn wifi_status_cached(&mut self) -> (bool, bool) {
        if let Ok(g) = WIFI_STATE.lock() {
            if let Some(v) = *g { return v; }
        }
        let v = query_wifi_status();
        publish_device_status(Some(v), None);
        v
    }

    pub(super) fn wifi_on(&mut self) -> bool { self.wifi_status_cached().0 }

    pub(super) fn wifi_link_up_cached(&mut self) -> bool {
        let now = std::time::Instant::now();
        if let (Some(v), Some(t)) = (self.wifi_link_cached, self.wifi_link_checked) {
            if now.duration_since(t).as_millis() < 10000 { return v; }
        }
        let v = wifi_enabled();
        self.wifi_link_cached = Some(v);
        self.wifi_link_checked = Some(now);
        v
    }

    /// 状态栏电量/充电状态：sysfs 读取带 5 秒缓存
    pub(super) fn battery_status_cached(&mut self) -> (Option<u32>, bool) {
        let now = std::time::Instant::now();
        if let (Some(p), Some(c), Some(t)) = (self.batt_percent_cached, self.batt_charging_cached, self.batt_checked) {
            if now.duration_since(t).as_millis() < 30000 { return (p, c); }
        }
        let p = battery_percent();
        let c = battery_charging();
        self.batt_percent_cached = Some(p);
        self.batt_charging_cached = Some(c);
        self.batt_checked = Some(now);
        (p, c)
    }

    pub fn invalidate_battery_cache(&mut self) {
        self.batt_checked = None;
    }

    /// 低电量省电策略：电量 ≤20% 且未在充电（读不到电量时视为正常，不干预）。
    pub fn battery_low(&mut self) -> bool {
        let (p, c) = self.battery_status_cached();
        !c && p.map(|v| v <= 20).unwrap_or(false)
    }

    /// 实际生效的刷新档位：低电量时「清晰」自动降到「均衡」，减少 GC16 整屏刷新次数。
    pub fn effective_refresh_mode(&mut self) -> u8 {
        if self.screen == Screen::Reader && self.reader_book_is_pdf() && self.pdf_cfg.full_refresh { return 3; }
        if self.config.refresh_mode == 0 && self.battery_low() { 1 } else { self.config.refresh_mode }
    }

    /// 实际生效的翻页动画：夜间模式或低电量时自动失效，省掉多步波形动画。
    /// PDF 使用按书籍保存的翻页动效档位。
    pub fn effective_page_anim(&mut self) -> bool {
        let on = if self.screen == Screen::Reader && self.reader_book_is_pdf() {
            self.pdf_cfg.page_anim > 0 && !self.config.dark_mode && !self.pdf_cfg.night_invert
        } else {
            self.config.page_anim && !self.config.dark_mode
        };
        on && !self.battery_low()
    }

    pub(super) fn toggle_wifi(&mut self) {
        let next = if self.wifi_on() { 0 } else { 1 };
        // 优先用框架无线总开关 com.lab126.cmd wirelessEnable；老固件没有该属性时回退 wifid enable
        let mut res = crate::frontlight::lipc_set_int("com.lab126.cmd", "wirelessEnable", next);
        if res.is_err() {
            res = crate::frontlight::lipc_set_int("com.lab126.wifid", "enable", next);
        }
        match res {
            Ok(_) => {
                // 乐观更新开关显示，随后由后台线程重新校准（避免等连接完成才刷新界面）
                publish_device_status(Some((next == 1, false)), None);
                self.wifi_link_checked = None;
                self.message = if next == 1 { "无线网络已开启".to_string() } else { "无线网络已关闭".to_string() };
            }
            Err(e) => { self.message = format!("无线网络切换失败: {}", truncate(&e, 16)); }
        }
        self.flash = false;
    }

    pub(super) fn toggle_bt(&mut self) {
        let next = if self.bluetooth_enabled() { "0" } else { "1" };
        match crate::frontlight::lipc_set("com.lab126.btfd", "BTenable", next) {
            Ok(_) => {
                publish_device_status(None, Some(next == "1"));
                self.message = if next == "1" { "蓝牙已开启".to_string() } else { "蓝牙已关闭".to_string() };
            }
            Err(e) => { self.message = format!("蓝牙切换失败: {}", truncate(&e, 16)); }
        }
        self.flash = false;
    }

    pub(super) fn webdav_root(&self) -> String {
        let mut url = self.config.webdav_url.trim().to_string();
        if url.is_empty() { url = "https://dav.jianguoyun.com/dav/".to_string(); }
        if !url.ends_with('/') { url.push('/'); }
        let dir = self.config.webdav_dir.trim().trim_matches('/');
        if !dir.is_empty() { url.push_str(dir); url.push('/'); }
        url
    }

    pub(super) fn webdav_device(&self) -> String {
        let d = self.config.webdav_device_name.trim();
        if d.is_empty() { "Kindle".to_string() } else { d.to_string() }
    }

    pub(super) fn webdav_configured(&self) -> bool {
        !self.config.webdav_account.trim().is_empty() && !self.config.webdav_password.is_empty()
    }

    pub(super) fn webdav_call(&mut self, action: &str, url: &str, file: Option<&str>, timeout: u64) -> Result<serde_json::Value, String> {
        let account = self.config.webdav_account.clone();
        let password = self.config.webdav_password.clone();
        let req = WorkerRequest::Webdav {
            action: action.to_string(), url: url.to_string(), account, password,
            file: file.unwrap_or("").to_string(), timeout,
        };
        match self.client.as_mut() {
            Some(c) => c.request_sync(req, Duration::from_secs(timeout + 8)).map_err(|e| e.to_string()),
            None => Err("网络模块未初始化".to_string()),
        }
    }

    pub(super) fn webdav_list_backups(&mut self) -> Result<Vec<(String, u64)>, String> {
        let root = self.webdav_root();
        let v = self.webdav_call("list", &root, None, 20)?;
        let arr = v.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
        let mut out: Vec<(String, u64)> = Vec::new();
        for e in arr {
            let name = e.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let is_dir = e.get("is_dir").and_then(|x| x.as_bool()).unwrap_or(false);
            let size = e.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
            if !is_dir && name.starts_with("backup") && name.to_ascii_lowercase().ends_with(".zip") { out.push((name, size)); }
        }
        out.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(out)
    }

    /// 上传本地备份 zip 到 WebDAV（对齐 legado-eink backUpWebDav），成功后按保留份数清理旧备份。
    pub(super) fn webdav_upload_backup(&mut self, local_path: &std::path::Path, remote_name: &str) -> Result<(), String> {
        let root = self.webdav_root();
        let _ = self.webdav_call("mkdir", &root, None, 15);
        let url = format!("{}{}", root, remote_name);
        self.webdav_call("upload", &url, Some(&local_path.display().to_string()), 30).map(|_| ())?;
        let keep = self.config.webdav_keep_count;
        if keep > 0 {
            if let Ok(all) = self.webdav_list_backups() {
                let others: Vec<(String, u64)> = all.into_iter().filter(|(n, _)| n != remote_name).collect();
                let drop_n = (keep - 1).max(0) as usize;
                for (n, _) in others.into_iter().skip(drop_n) {
                    let u = format!("{}{}", root, n);
                    let _ = self.webdav_call("delete", &u, None, 15);
                }
            }
        }
        Ok(())
    }

    pub(super) fn webdav_test(&mut self) {
        if !self.webdav_configured() { self.message = "请先填写 WebDAV 账号和密码".to_string(); self.flash = true; return; }
        let (root, res) = self.with_busy("正在测试 WebDAV", "正在连接服务器，请稍候…", |me| {
            let root = me.webdav_root();
            let res = match me.webdav_call("list", &root, None, 15) {
                Ok(_) => Ok(()),
                Err(_) => match me.webdav_call("mkdir", &root, None, 15) {
                    Ok(_) => me.webdav_call("list", &root, None, 15).map(|_| ()),
                    Err(e) => Err(e),
                },
            };
            (root, res)
        });
        self.message = match res {
            Ok(_) => format!("WebDAV 连接成功：{}", truncate(&root, 26)),
            Err(e) => format!("WebDAV 连接失败：{}", truncate(&e, 24)),
        };
        self.flash = true;
    }

    pub(super) fn submit_webdav_field(&mut self) {
        let text = self.webdav_ime.text.trim().to_string();
        match self.webdav_field {
            0 => self.config.webdav_url = if text.is_empty() { "https://dav.jianguoyun.com/dav/".to_string() } else { text },
            1 => self.config.webdav_account = text,
            2 => self.config.webdav_password = text,
            3 => self.config.webdav_dir = text,
            4 => self.config.webdav_device_name = text,
            _ => {}
        }
        self.store.save_config(&self.config);
        self.keyboard.close();
        self.flash = true;
    }

    /// 立即备份：把书架/书源/规则/配置打成 zip（对齐 legado-eink 备份逻辑）；开启 WebDAV 开关时同时上传。
    pub(super) fn settings_do_backup(&mut self) {
        self.store.save_config_now(&self.config);
        let (name, count) = match self.with_busy("正在备份", "正在打包数据，请稍候…", |me| crate::backup::create_backup(&me.store, me.config.backup_only_latest)) {
            Ok(v) => v,
            Err(e) => { self.message = format!("备份失败：{}", truncate(&e, 30)); self.flash = true; return; }
        };
        let mut msg = format!("已备份：{}（{} 项）", name, count);
        if self.config.webdav_backup_enabled {
            if !self.webdav_configured() {
                msg.push_str("；WebDAV 未配置账号/密码");
            } else {
                let local = crate::backup::backup_dir(&self.store).join(&name);
                let remote = crate::backup::webdav_backup_name(&self.webdav_device());
                match self.with_busy("正在上传备份", "正在上传到 WebDAV，请稍候…", |me| me.webdav_upload_backup(&local, &remote)) {
                    Ok(_) => msg.push_str(&format!("；已上传 WebDAV：{}", truncate(&remote, 20))),
                    Err(e) => msg.push_str(&format!("；WebDAV 上传失败：{}", truncate(&e, 18))),
                }
            }
        }
        self.message = msg;
        self.flash = true;
    }

    /// 从备份 zip 恢复；按忽略项保留本机部分配置。
    pub(super) fn settings_do_restore(&mut self, zip_path: &std::path::Path) {
        let ignore = crate::backup::RestoreIgnore {
            read: self.config.restore_ignore_read,
            shelf: self.config.restore_ignore_shelf,
            display: self.config.restore_ignore_display,
        };
        let res = self.with_busy("正在恢复备份", "正在解压并覆盖数据，请稍候…", |me| crate::backup::restore_backup(&me.store, zip_path, &ignore));
        match res {
            Ok(items) => {
                self.config = self.store.load_config();
                self.books = self.store.load_library();
                self.sources = self.store.load_sources();
                self.replace_rules = self.store.load_replace_rules();
                self.highlight_rules = self.store.load_highlight_rules();
                self.cache_records = self.store.load_cache_records();
                self.notes = self.store.load_notes();
                self.dict_history = self.store.load_dict_history();
                self.dict_rules = self.store.load_dict_rules();
                self.txt_toc_rules = self.store.load_txt_toc_rules();
                self.note_detail = None;
                self.dict_panel = None;
                self.cover_cache_clear();
                self.chapter_images.clear();
                self.scaled_images.clear();
                self.chapter_image_lru.clear();
                self.scaled_image_lru.clear();
                self.message = format!("已从备份恢复（{} 项）", items.len());
            }
            Err(e) => { self.message = format!("恢复失败：{}", truncate(&e, 30)); }
        }
        self.flash = true;
    }

    pub(super) fn settings_clear_cache(&mut self) {
        self.with_busy("正在清理缓存", "正在删除缓存文件，请稍候…", |me| {
            let _ = fs::remove_dir_all(me.store.explore_covers_dir());
            let _ = fs::remove_file(me.store.cache_stats_path());
            me.cache_records.clear();
            for b in &me.books {
                let _ = fs::remove_dir_all(me.store.cache_books_dir().join(&b.id).join("prefetch"));
            }
            me.cover_cache_clear();
            me.chapter_images.clear();
            me.scaled_images.clear();
            me.chapter_image_lru.clear();
            me.scaled_image_lru.clear();
            me.message = "缓存已清理".to_string();
            me.flash = true;
        });
    }

    pub(super) fn render_settings_panel(&mut self, canvas: &mut Canvas) {
        // 仅「关于」保留底部面板（备份与恢复已改为整屏页 Screen::BackupRestore）
        let Some(_panel) = self.settings_panel else { return; };
        let L = self.about_panel_layout();
        let top = L.panel_top;
        canvas.fill_rect(0, top, SCREEN_W as i32, NAV_Y - top, 255);
        canvas.fill_rect(0, top, SCREEN_W as i32, 3, 170);
        self.ui_draw_text_ink(canvas, 56, L.title_cy, "关于", FS_TITLE, G_INK);
        let (cx, cy, cw, ch) = L.close;
        self.draw_button(canvas, cx, cy, cw, ch, "关闭", FS_CONTROL, false);
        canvas.fill_rect(56, L.rule1_y, sw() - 112, 2, G_SUNK);

        // 应用信息：名称与版本同一行按墨迹中心线对齐
        self.ui_draw_text_ink(canvas, 56, L.app_cy, "一隅阅读", FS_TITLE, G_INK);
        self.ui_draw_text_ink(canvas, L.version_x, L.app_cy, &format!("v{}", APP_VERSION), FS_META, G_MUTED);
        self.ui_draw_text_baseline(canvas, 56, L.subtitle_base, "Rust 原生版 · 墨水屏直绘", FS_META, G_MUTED);
        self.ui_draw_text_baseline(canvas, 56, L.dev_base, "开发者：KingNuoNuo（小红书同名 ID）", FS_BODY, G_INK);
        canvas.fill_rect(56, L.rule2_y, sw() - 112, 1, G_SUNK);

        // 软件更新（update.rs：几何由 about_panel_layout 统一提供）
        self.render_update_section(canvas);

        // 感谢名单
        canvas.fill_rect(56, L.thanks_rule_y, sw() - 112, 1, G_SUNK);
        let _ = self.draw_pair_row(canvas, 56, sw() - 56, L.thanks_title_cy, "感谢名单", FS_BODY, G_INK, "排名不分先后", FS_META, G_MUTED_SOFT, 24);
        let entries: [(&str, &str); 5] = [
            ("开源阅读", "github.com/gedoor/legado"),
            ("OPDS书库项目", "github.com/opds-community/specs"),
            ("飞牛书库", "github.com/TZYLXS/FnReader"),
            ("BookOrbit", "github.com/bookorbit/bookorbit"),
            ("KOReader", "github.com/koreader/koreader"),
        ];
        let card_y = L.thanks_card_y;
        let row_h = L.thanks_row_h;
        let right = sw() - 56 - 28;
        draw_ui_card(canvas, 56, card_y, sw() - 112, row_h * entries.len() as i32, G_BORDER, 2.0);
        for (i, (name, url)) in entries.iter().enumerate() {
            let row_y = card_y + i as i32 * row_h;
            let cy = row_y + row_h / 2;
            self.ui_draw_text_ink(canvas, 84, cy, name, FS_BODY, G_INK);
            let name_w = self.ui_ink_width(name, FS_BODY);
            let max_url_w = (right - 84 - name_w - 24).max(120);
            let url_fit = self.ui_fit_text(url, FS_META, max_url_w);
            self.ui_draw_text_ink_right(canvas, right, cy, &url_fit, FS_META, G_MUTED);
            if i + 1 < entries.len() {
                canvas.fill_rect(84, row_y + row_h - 1, sw() - 168, 1, G_SUNK);
            }
        }
        let footer = self.ui_fit_text("感谢以上项目及其作者的开源贡献", FS_META, sw() - 112);
        self.ui_draw_text_ink(canvas, 56, L.footer_cy, &footer, FS_META, G_MUTED_SOFT);
    }

    pub(super) fn tap_settings_panel(&mut self, x: i32, y: i32) {
        let Some(_panel) = self.settings_panel else { return; };
        let L = self.about_panel_layout();
        let top = L.panel_top;
        let (cx, cy, cw, ch) = L.close;
        if y < top || (x >= cx && x < cx + cw && y >= cy && y < cy + ch) {
            self.settings_panel = None;
            self.flash = true;
            return;
        }
        let (bx, by, bw, bh) = L.btn;
        if x >= bx && x < bx + bw && y >= by && y < by + bh {
            self.tap_update_button();
            return;
        }
        let chips = self.update_accel_chip_rects();
        for (id, label, cx, cy, cw, ch) in chips {
            if x >= cx && x < cx + cw && y >= cy && y < cy + ch {
                self.select_update_accel(id, label);
                return;
            }
        }
    }

    // ======================= 备份与恢复（整屏页） =======================

    pub(super) fn open_backup_restore(&mut self) {
        self.backup_view = 1;
        self.backup_page = 0;
        self.message.clear();
        self.screen = Screen::BackupRestore;
        self.flash = true;
    }

    fn br_row_h(&self) -> i32 {
        let lb_l = self.ui_line_box(FS_BODY);
        let lb_s = self.ui_line_box(FS_META);
        (lb_l.height + 2 + lb_s.height + 20).max(100)
    }

    fn br_step(&self) -> i32 { self.br_row_h() + 8 }

    fn draw_br_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, value: &str, sub: &str) {
        const BR_X: i32 = 56;
        let br_w = SCREEN_W as i32 - 112;
        let row_h = self.br_row_h();
        draw_ui_card(canvas, BR_X, y, br_w, row_h, G_BORDER, 2.0);
        let label_fit = self.ui_fit_text(label, FS_BODY, 500);
        let lw = self.ui_ink_width(&label_fit, FS_BODY);
        let maxw = if value.is_empty() { 0 } else { (br_w - 28 - 28 - lw - 24).max(120) };
        let val = if value.is_empty() { String::new() } else { self.ui_fit_text(value, FS_BODY, maxw) };
        let s = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_META, br_w - 56) };
        let mut h1 = self.ui_ink_height(&label_fit, FS_BODY);
        if !val.is_empty() { h1 = h1.max(self.ui_ink_height(&val, FS_BODY)); }
        let (cy, sub_cy) = self.ui_pair_centers_first_h(y, row_h, h1, &s, FS_META);
        self.ui_draw_text_ink(canvas, BR_X + 28, cy, &label_fit, FS_BODY, G_INK);
        if !val.is_empty() {
            self.ui_draw_text_ink_right(canvas, BR_X + br_w - 28, cy, &val, FS_BODY, G_INK2);
        }
        if !s.is_empty() {
            self.ui_draw_text_ink(canvas, BR_X + 28, sub_cy, &s, FS_META, G_MUTED_SOFT);
        }
    }

    fn draw_br_toggle_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, sub: &str, on: bool) {
        const BR_X: i32 = 56;
        let br_w = SCREEN_W as i32 - 112;
        let row_h = self.br_row_h();
        draw_ui_card(canvas, BR_X, y, br_w, row_h, G_BORDER, 2.0);
        let label_fit = self.ui_fit_text(label, FS_BODY, br_w - 56 - 120);
        let s = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_META, br_w - 56 - 120) };
        let (cy1, cy2) = self.ui_pair_centers(y, row_h, &label_fit, FS_BODY, &s, FS_META);
        self.ui_draw_text_ink(canvas, BR_X + 28, cy1, &label_fit, FS_BODY, G_INK);
        if !s.is_empty() {
            self.ui_draw_text_ink(canvas, BR_X + 28, cy2, &s, FS_META, G_MUTED_SOFT);
        }
        self.draw_toggle_switch(canvas, BR_X + br_w - 28 - 92, y + (row_h - 48) / 2, on);
    }

    pub(super) fn render_backup_restore(&mut self, canvas: &mut Canvas) {
        const BR_X: i32 = 56;
        let br_w = SCREEN_W as i32 - 112;
        let br_y0: i32 = 124;
        let step = self.br_step();
        let lb_sec = self.ui_line_box(FS_META);
        let backups = crate::backup::list_backups(&self.store);
        let wd_state = if self.webdav_configured() { "已配置" } else { "未配置" };
        let title = match self.backup_view { 3 => "从备份恢复", 4 => "WebDAV 设置", _ => "备份与恢复" };
        let meta = format!("本地 {} 份 · WebDAV {}", backups.len(), wd_state);
        self.render_header(canvas, title, &meta);

        if self.backup_view == 3 {
            let remotes = self.webdav_backups.clone();
            let locals = crate::backup::list_backups(&self.store);
            const PER: usize = 10;
            let total = remotes.len() + locals.len();
            let pages = ((total + PER - 1) / PER).max(1);
            if self.backup_page >= pages { self.backup_page = pages - 1; }
            if total == 0 {
                self.ui_draw_text_centered(canvas, BR_X, br_y0, br_w, 260, "还没有备份文件，先点「立即备份」", FS_BODY, G_MUTED);
            }
            for i in 0..PER {
                let idx = self.backup_page * PER + i;
                if idx >= total { break; }
                let y = br_y0 + i as i32 * step;
                if idx < remotes.len() {
                    let (name, size) = &remotes[idx];
                    let meta = format!("WebDAV · {} KB", (size / 1024).max(1));
                    self.draw_br_row(canvas, y, &truncate(name, 34), &meta, "");
                } else {
                    let p = &locals[idx - remotes.len()];
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("backup.zip");
                    let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                    let meta = format!("本地 · {} KB", (size / 1024).max(1));
                    self.draw_br_row(canvas, y, &truncate(name, 34), &meta, "");
                }
            }
            if pages > 1 {
                let py = (br_y0 + PER as i32 * step + 8).min(BACK_BTN_Y - 84);
                self.draw_button(canvas, BR_X + br_w - 620, py, 300, 76, "上一页", FS_CONTROL, false);
                self.draw_button(canvas, BR_X + br_w - 300, py, 300, 76, "下一页", FS_CONTROL, false);
                let info = format!("第 {} / {} 页 · 共 {} 份", self.backup_page + 1, pages, total);
                let info_fit = self.ui_fit_text(&info, FS_BODY, (br_w - 620 - 24).max(120));
                self.ui_draw_text_ink(canvas, BR_X, py + 38, &info_fit, FS_BODY, G_MUTED);
            }
        } else if self.backup_view == 4 {
            let fields: [(&str, String); 5] = [
                ("服务器地址", self.config.webdav_url.clone()),
                ("账号", self.config.webdav_account.clone()),
                ("密码", if self.config.webdav_password.is_empty() { "未设置".to_string() } else { "******".to_string() }),
                ("目录", self.config.webdav_dir.clone()),
                ("设备名", self.webdav_device()),
            ];
            for (i, (lab, val)) in fields.iter().enumerate() {
                let y = br_y0 + i as i32 * step;
                self.draw_br_row(canvas, y, lab, &truncate(val, 26), "");
            }
            let y5 = br_y0 + 5 * step;
            self.draw_br_row(canvas, y5, "测试连接", "", "点击测试 WebDAV 连接是否可用");
            let info_y = y5 + step + 4;
            let lines = [
                "点上面各行可编辑（英文/符号键盘）；默认地址为坚果云 WebDAV",
                "「备份到 WebDAV」打开后，立即备份会同时上传到该目录",
                "也可在网页端「在线资源 → WebDAV」填写（需开启 Web 服务）",
            ];
            let lstep = lb_sec.height + 4;
            for (i, line) in lines.iter().enumerate() {
                let t = self.ui_fit_text(line, FS_META, br_w - 16);
                self.ui_draw_text_baseline(canvas, BR_X + 8, info_y + i as i32 * lstep + lb_sec.ascent, &t, FS_META, G_MUTED_SOFT);
            }
        } else {
            let latest = backups.first().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or("暂无").to_string();
            let ry = |i: i32| br_y0 + i * step;
            self.draw_br_row(canvas, ry(0), "立即备份", &truncate(&latest, 24), "打包书架、书源、规则与配置到本地备份目录");
            self.draw_br_row(canvas, ry(1), "从备份恢复…", &format!("{} 份", backups.len()), "选择一份本地或 WebDAV 备份覆盖恢复");
            self.draw_br_toggle_row(canvas, ry(2), "只保留最新备份", "开启后新备份会删除旧备份", self.config.backup_only_latest);
            self.draw_br_toggle_row(canvas, ry(3), "备份到 WebDAV", "开启后立即备份同时上传到 WebDAV", self.config.webdav_backup_enabled);
            self.draw_br_row(canvas, ry(4), "WebDAV 设置…", if self.webdav_configured() { "已配置" } else { "未配置" }, "服务器地址 / 账号 / 密码 / 目录 / 设备名");
            self.draw_br_toggle_row(canvas, ry(5), "恢复忽略阅读配置", "恢复时保留本机阅读进度与阅读设置", self.config.restore_ignore_read);
            self.draw_br_toggle_row(canvas, ry(6), "恢复忽略书架布局", "恢复时保留本机书架布局与筛选", self.config.restore_ignore_shelf);
            self.draw_br_toggle_row(canvas, ry(7), "恢复忽略显示设置", "恢复时保留本机亮度、字体、刷新等显示设置", self.config.restore_ignore_display);
            let info_y = ry(8) + 4;
            let lines = [
                format!("备份目录：{}", crate::backup::backup_dir(&self.store).display()),
                "备份内容：书架与进度、书源、规则设置（净化/高亮/字典/TXT目录）、朗读引擎、配置".to_string(),
                "WebDAV：开启后立即备份会同时上传 backup日期-设备名.zip，恢复列表会列出云端备份".to_string(),
            ];
            let lstep = lb_sec.height + 4;
            for (i, line) in lines.iter().enumerate() {
                let t = self.ui_fit_text(line, FS_META, br_w - 16);
                self.ui_draw_text_baseline(canvas, BR_X + 8, info_y + i as i32 * lstep + lb_sec.ascent, &t, FS_META, G_MUTED_SOFT);
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 56);
            self.ui_draw_text_centered(canvas, 56, 1528, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        let hint = if self.backup_view == 1 { "备份保存在本机 · 开启 WebDAV 可同时上传" } else { "点任意一项查看或操作" };
        self.ui_draw_text_ink(canvas, 336, BACK_BTN_Y + 40, hint, FS_META, G_MUTED);
    }

    pub(super) fn tap_backup_restore(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            if self.backup_view != 1 {
                self.backup_view = 1;
                self.backup_page = 0;
            } else {
                self.screen = Screen::Settings;
            }
            self.message.clear();
            self.flash = true;
            return;
        }
        const BR_X: i32 = 56;
        let br_w = SCREEN_W as i32 - 112;
        let br_step = self.br_step();
        let br_row_h = self.br_row_h();
        const BR_Y0: i32 = 124;
        if x < BR_X || x > BR_X + br_w || y < BR_Y0 { return; }
        let row = ((y - BR_Y0) / br_step) as usize;
        let ry = BR_Y0 + row as i32 * br_step;
        if y > ry + br_row_h { return; }
        if self.backup_view == 3 {
            let remotes = self.webdav_backups.clone();
            let locals = crate::backup::list_backups(&self.store);
            const PER: usize = 10;
            let total = remotes.len() + locals.len();
            let pages = ((total + PER - 1) / PER).max(1);
            let pager_y = (BR_Y0 + 10 * br_step + 8).min(BACK_BTN_Y - 84);
            if pages > 1 && y >= pager_y && y <= pager_y + 76 {
                if x >= BR_X + br_w - 620 && x <= BR_X + br_w - 320 {
                    if self.backup_page > 0 { self.backup_page -= 1; self.flash = true; }
                    return;
                }
                if x >= BR_X + br_w - 300 && x <= BR_X + br_w {
                    if self.backup_page + 1 < pages { self.backup_page += 1; self.flash = true; }
                    return;
                }
            }
            if row < PER {
                let idx = self.backup_page * PER + row;
                if idx < remotes.len() {
                    let name = remotes[idx].0.clone();
                    self.dialog = Some(Dialog {
                        text: format!("从 WebDAV 恢复 {}？", truncate(&name, 14)),
                        detail: "将下载备份并覆盖当前书架、书源、规则与配置".to_string(),
                        action: DialogAction::RestoreWebDav(name),
                    });
                    self.flash = true;
                } else if let Some(p) = locals.get(idx - remotes.len()) {
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("backup.zip");
                    self.dialog = Some(Dialog {
                        text: format!("从备份恢复 {}？", truncate(name, 16)),
                        detail: "将覆盖当前书架、书源、规则与配置（忽略项生效）".to_string(),
                        action: DialogAction::RestoreBackup(p.display().to_string()),
                    });
                    self.flash = true;
                }
            }
            return;
        }
        if self.backup_view == 4 {
            if row < 5 {
                let cur = match row {
                    0 => self.config.webdav_url.clone(),
                    1 => self.config.webdav_account.clone(),
                    2 => self.config.webdav_password.clone(),
                    3 => self.config.webdav_dir.clone(),
                    _ => self.config.webdav_device_name.clone(),
                };
                self.webdav_field = row as u8;
                self.webdav_ime.clear();
                self.webdav_ime.ascii = true;
                self.webdav_ime.set_text(cur);
                self.open_keyboard(KeyboardTarget::WebDav);
            } else if row == 5 {
                self.webdav_test();
            }
            return;
        }
        match row {
            0 => { self.settings_do_backup(); }
            1 => {
                self.backup_page = 0;
                self.webdav_backups.clear();
                if self.config.webdav_backup_enabled && self.webdav_configured() {
                    match self.with_busy("正在读取 WebDAV 备份", "正在获取备份列表，请稍候…", |me| me.webdav_list_backups()) {
                        Ok(list) => { self.webdav_backups = list; }
                        Err(e) => { self.message = format!("WebDAV 列表失败：{}", truncate(&e, 22)); }
                    }
                }
                self.backup_view = 3;
                self.flash = true;
            }
            2 => {
                self.config.backup_only_latest = !self.config.backup_only_latest;
                self.store.save_config(&self.config);
                self.message = if self.config.backup_only_latest { "只保留最新备份：开".to_string() } else { "只保留最新备份：关".to_string() };
                self.flash = true;
            }
            3 => {
                self.config.webdav_backup_enabled = !self.config.webdav_backup_enabled;
                self.store.save_config(&self.config);
                self.message = if self.config.webdav_backup_enabled { "备份到 WebDAV：开".to_string() } else { "备份到 WebDAV：关".to_string() };
                self.flash = true;
            }
            4 => { self.backup_view = 4; self.flash = true; }
            5 => {
                self.config.restore_ignore_read = !self.config.restore_ignore_read;
                self.store.save_config(&self.config);
                self.message = if self.config.restore_ignore_read { "恢复时忽略阅读配置：开".to_string() } else { "恢复时忽略阅读配置：关".to_string() };
                self.flash = true;
            }
            6 => {
                self.config.restore_ignore_shelf = !self.config.restore_ignore_shelf;
                self.store.save_config(&self.config);
                self.message = if self.config.restore_ignore_shelf { "恢复时忽略书架布局：开".to_string() } else { "恢复时忽略书架布局：关".to_string() };
                self.flash = true;
            }
            7 => {
                self.config.restore_ignore_display = !self.config.restore_ignore_display;
                self.store.save_config(&self.config);
                self.message = if self.config.restore_ignore_display { "恢复时忽略显示设置：开".to_string() } else { "恢复时忽略显示设置：关".to_string() };
                self.flash = true;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16be(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
    }

    fn build_name_table(records: &[(u16, u16, u16, u16, Vec<u8>)]) -> Vec<u8> {
        let count = records.len() as u16;
        let str_off = 6usize + records.len() * 12;
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&(str_off as u16).to_be_bytes());
        let mut storage = Vec::new();
        for (platform, lang, nid, _, raw) in records {
            out.extend_from_slice(&platform.to_be_bytes());
            out.extend_from_slice(&1u16.to_be_bytes());
            out.extend_from_slice(&lang.to_be_bytes());
            out.extend_from_slice(&nid.to_be_bytes());
            out.extend_from_slice(&(raw.len() as u16).to_be_bytes());
            out.extend_from_slice(&(storage.len() as u16).to_be_bytes());
            storage.extend_from_slice(raw);
        }
        out.extend_from_slice(&storage);
        out
    }

    #[test]
    fn font_name_prefers_localized_family_and_skips_regular() {
        let nt = build_name_table(&[
            (3, 0x0409, 1, 0, utf16be("LXGW WenKai")),
            (3, 0x0804, 1, 0, utf16be("霞鹜文楷")),
            (3, 0x0804, 2, 0, utf16be("Regular")),
            (3, 0x0409, 4, 0, utf16be("LXGW WenKai")),
        ]);
        assert_eq!(parse_font_name_table(&nt).as_deref(), Some("霞鹜文楷"));
    }

    #[test]
    fn font_name_combines_typographic_family_and_subfamily() {
        let nt = build_name_table(&[
            (3, 0x0804, 16, 0, utf16be("阿里巴巴普惠体 3.0")),
            (3, 0x0804, 17, 0, utf16be("55 Regular")),
            (3, 0x0409, 4, 0, utf16be("Alibaba PuHuiTi 3 55 Regular")),
        ]);
        assert_eq!(parse_font_name_table(&nt).as_deref(), Some("阿里巴巴普惠体 3.0 55 Regular"));
    }

    #[test]
    fn font_display_name_reads_sfnt_and_falls_back_to_stem() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("legado-font-name-{}.ttf", std::process::id()));
        let nt = build_name_table(&[
            (3, 0x0804, 1, 0, utf16be("仓耳今楷01-9128")),
            (3, 0x0804, 2, 0, utf16be("W03")),
        ]);
        let mut sfnt = Vec::new();
        sfnt.extend_from_slice(&[0, 1, 0, 0]);
        sfnt.extend_from_slice(&1u16.to_be_bytes());
        sfnt.extend_from_slice(&[0; 6]);
        sfnt.extend_from_slice(b"name");
        sfnt.extend_from_slice(&[0; 4]);
        sfnt.extend_from_slice(&28u32.to_be_bytes());
        sfnt.extend_from_slice(&(nt.len() as u32).to_be_bytes());
        sfnt.extend_from_slice(&nt);
        std::fs::write(&path, &sfnt).unwrap();
        assert_eq!(font_display_name(&path), "仓耳今楷01-9128 W03");
        let bad = dir.join(format!("legado-font-name-bad-{}.ttf", std::process::id()));
        std::fs::write(&bad, b"not a font").unwrap();
        assert_eq!(font_display_name(&bad), format!("legado-font-name-bad-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&bad);
    }
}
