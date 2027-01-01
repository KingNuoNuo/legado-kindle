use super::*;
use std::path::{Path, PathBuf};

pub const FM_ROOT: &str = "/mnt/us";
const FM_SIDE_X: i32 = 56;
const FM_SIDE_W: i32 = 300;
const FM_MAIN_X: i32 = 384;
const FM_RIGHT: i32 = 1216;
const FM_MAIN_W: i32 = 832;
const FM_ROWS: usize = 10;
const FM_LINE_Y: i32 = 1554;
const FM_BTN_Y: i32 = SUB_BOTTOM_Y80;
const FM_BTN_H: i32 = 80;
const BOOK_EXTS: [&str; 7] = ["txt", "epub", "html", "htm", "mobi", "azw3", "pdf"];
const FM_LOCS: [(&str, &str); 7] = [
    ("书库", "/mnt/us/books"),
    ("字体", "/mnt/us/fonts"),
    ("应用数据", "/mnt/us/legado-kindle"),
    ("导入", "/mnt/us/legado-kindle/import"),
    ("备份", "/mnt/us/legado-kindle/backup"),
    ("缓存", "/mnt/us/legado-kindle/cache"),
    ("存储根目录", "/mnt/us"),
];
const FM_ALIASES: [(&str, &str); 10] = [
    ("books", "书库"), ("documents", "文档"), ("fonts", "字体"), ("legado-kindle", "应用数据"),
    ("downloads", "下载"), ("images", "图片"), ("audible", "有声书"), ("music", "音乐"),
    ("screenshots", "截图"), ("system", "系统目录"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum FmSort { Name, Time, Size }

#[derive(Clone)]
pub struct FmEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    pub ext: String,
    pub is_book: bool,
    pub imported: bool,
    pub count: usize,
    pub readonly: bool,
}

pub struct FileManageState {
    pub dir: PathBuf,
    pub entries: Vec<FmEntry>,
    pub page: usize,
    pub sort: FmSort,
    pub asc: bool,
    pub manage: bool,
    pub selected: HashSet<String>,
    pub error: String,
    pub confirm_delete: Option<Vec<String>>,
    pub move_mode: bool,
    pub move_copy: bool,
    pub move_src: Vec<String>,
    pub move_dest: PathBuf,
    pub move_entries: Vec<FmEntry>,
    pub move_page: usize,
    pub total: u64,
    pub used: u64,
    pub avail: u64,
    pub cats: [u64; 5],
    pub loc_counts: [String; 7],
}

impl FileManageState {
    fn new(dir: PathBuf) -> Self {
        FileManageState {
            dir, entries: Vec::new(), page: 0, sort: FmSort::Name, asc: true,
            manage: false, selected: HashSet::new(), error: String::new(),
            confirm_delete: None, move_mode: false, move_copy: false, move_src: Vec::new(),
            move_dest: PathBuf::from(FM_ROOT), move_entries: Vec::new(), move_page: 0,
            total: 0, used: 0, avail: 0, cats: [0; 5], loc_counts: Default::default(),
        }
    }
}

pub(super) fn fm_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 { format!("{:.1} GB", bytes as f64 / 1073741824.0) }
    else if bytes == 0 { "0 B".to_string() } else { human_size(bytes) }
}

fn fmt_mtime(ts: i64) -> String {
    if ts <= 0 { return String::new(); }
    let secs = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm); }
    format!("{:02}/{:02} {:02}:{:02}", tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

pub(super) fn stat_us() -> (u64, u64, u64) {
    let c = std::ffi::CString::new(FM_ROOT).unwrap();
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 { return (0, 0, 0); }
    let fr = if st.f_frsize > 0 { st.f_frsize as u64 } else { st.f_bsize as u64 };
    let total = st.f_blocks as u64 * fr;
    let avail = st.f_bavail as u64 * fr;
    let used = total.saturating_sub(st.f_bfree as u64 * fr);
    (total, used, avail)
}

fn dir_size_bounded(path: &Path, budget: &mut usize) -> u64 {
    if *budget == 0 { return 0; }
    let Ok(rd) = fs::read_dir(path) else { return 0 };
    let mut total = 0u64;
    for ent in rd.flatten() {
        if *budget == 0 { break; }
        *budget -= 1;
        let Ok(meta) = ent.metadata() else { continue };
        if meta.is_dir() { total += dir_size_bounded(&ent.path(), budget); }
        else if meta.is_file() { total += meta.len(); }
    }
    total
}

/// 目录大小缓存：复制/移动目标页每一行每帧都要算目录体积，vfat 上逐项 stat 很慢，
/// 结果按 (路径, 预算) 缓存 30 秒，进入文件管理或操作后清空。
fn dir_size_cache() -> &'static std::sync::Mutex<std::collections::HashMap<(String, usize), (std::time::Instant, u64)>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<(String, usize), (std::time::Instant, u64)>>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn fm_dir_cache_clear() {
    if let Ok(mut m) = dir_size_cache().lock() { m.clear(); }
}

fn dir_size_cached(path: &Path, budget: usize) -> u64 {
    let key = (path.to_string_lossy().to_string(), budget);
    let now = std::time::Instant::now();
    if let Ok(m) = dir_size_cache().lock() {
        if let Some((t, v)) = m.get(&key) {
            if now.duration_since(*t).as_secs() < 30 { return *v; }
        }
    }
    let mut b = budget;
    let v = dir_size_bounded(path, &mut b);
    if let Ok(mut m) = dir_size_cache().lock() {
        if m.len() > 512 { m.clear(); }
        m.insert(key, (now, v));
    }
    v
}

fn count_dir(path: &str) -> usize {
    fs::read_dir(path).map(|r| r.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count()).unwrap_or(0)
}

fn load_entries(dir: &Path, sort: FmSort, asc: bool, imported: &HashSet<String>, dirs_only: bool) -> (Vec<FmEntry>, String) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut err = String::new();
    match fs::read_dir(dir) {
        Ok(rd) => {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with('.') { continue; }
                if dir.as_os_str() == FM_ROOT && name == "lost+found" { continue; }
                let path = ent.path();
                let meta = match ent.metadata() { Ok(m) => m, Err(_) => continue };
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
                if meta.is_dir() {
                    let count = fs::read_dir(&path).map(|r| r.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count()).unwrap_or(0);
                    let readonly = path.to_string_lossy().starts_with("/mnt/us/system");
                    dirs.push(FmEntry { name, path, is_dir: true, size: 0, mtime, ext: String::new(), is_book: false, imported: false, count, readonly });
                } else if meta.is_file() && !dirs_only {
                    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    let is_book = BOOK_EXTS.contains(&ext.as_str());
                    let imported = imported.contains(&path.to_string_lossy().to_string());
                    files.push(FmEntry { name, path, is_dir: false, size: meta.len(), mtime, ext, is_book, imported, count: 0, readonly: false });
                }
            }
        }
        Err(e) => err = format!("无法读取目录：{}", e),
    }
    let cmp = |a: &FmEntry, b: &FmEntry| -> std::cmp::Ordering {
        let o = match sort {
            FmSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            FmSort::Time => a.mtime.cmp(&b.mtime),
            FmSort::Size => a.size.cmp(&b.size),
        };
        if asc { o } else { o.reverse() }
    };
    dirs.sort_by(cmp);
    files.sort_by(cmp);
    dirs.extend(files);
    (dirs, err)
}

fn compute_storage(state: &mut FileManageState) {
    fm_dir_cache_clear();
    let (total, used, avail) = stat_us();
    state.total = total;
    state.used = used;
    state.avail = avail;
    let mut budget = 1200usize;
    let books = dir_size_bounded(Path::new("/mnt/us/books"), &mut budget);
    let fonts = dir_size_bounded(Path::new("/mnt/us/fonts"), &mut budget);
    let data = dir_size_bounded(Path::new("/mnt/us/legado-kindle/data"), &mut budget);
    let cache = dir_size_bounded(Path::new("/mnt/us/legado-kindle/cache"), &mut budget);
    let other = used.saturating_sub(books + fonts + data + cache);
    state.cats = [books, fonts, data, cache, other];
    state.loc_counts[0] = format!("{} 项", count_dir("/mnt/us/books"));
    state.loc_counts[1] = format!("{} 个", count_dir("/mnt/us/fonts"));
    state.loc_counts[2] = fm_size(dir_size_bounded(Path::new("/mnt/us/legado-kindle"), &mut budget));
    state.loc_counts[3] = format!("{} 个", count_dir("/mnt/us/legado-kindle/import"));
    state.loc_counts[4] = format!("{} 个", count_dir("/mnt/us/legado-kindle/backup"));
    state.loc_counts[5] = fm_size(cache);
    state.loc_counts[6] = "/".to_string();
}

fn alias_of(name: &str) -> &'static str {
    FM_ALIASES.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or("")
}

fn split_ext(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(pos) if pos > 0 => (name[..pos].to_string(), name[pos + 1..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

fn unique_dest(dest_dir: &Path, name: &str) -> PathBuf {
    let mut p = dest_dir.join(name);
    if !p.exists() { return p; }
    let (stem, ext) = split_ext(name);
    for i in 1..1000 {
        let cand = if ext.is_empty() { format!("{} ({})", stem, i) } else { format!("{} ({}).{}", stem, i, ext) };
        p = dest_dir.join(cand);
        if !p.exists() { return p; }
    }
    dest_dir.join(format!("{}_{}", stem, now_ts()))
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for ent in fs::read_dir(src)? {
        let ent = ent?;
        let sp = ent.path();
        let dp = dst.join(ent.file_name());
        if ent.metadata()?.is_dir() { copy_dir_all(&sp, &dp)?; } else { fs::copy(&sp, &dp)?; }
    }
    Ok(())
}

fn valid_file_name(name: &str) -> bool {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." { return false; }
    if n.len() > 180 { return false; }
    !n.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

#[derive(Clone, Debug, Default)]
struct FmSidebarLayout {
    label_cy: i32,
    used_two_line: bool,
    prefix_cy: i32,
    value_cy: i32,
    value_x: i32,
    value: String,
    subtitle_lines: Vec<String>,
    subtitle_top: i32,
    bar_y: i32,
    pct_cy: i32,
    divider_y: i32,
    loc_label_cy: i32,
    loc_top: i32,
    loc_row_h: i32,
    loc_step: i32,
    loc_divider_y: i32,
    mobile_sep_y: i32,
    mobile_title_cy: i32,
    mobile_desc_lines: Vec<String>,
    mobile_desc_top: i32,
    mobile_addr_cy: i32,
}

#[derive(Clone, Debug, Default)]
struct FmConfirmLayout {
    x: i32, y: i32, w: i32, h: i32, pad: i32,
    title_base: i32,
    subtitle_base: i32,
    div1_y: i32,
    item_top: i32,
    item_step: i32,
    more_base: Option<i32>,
    div2_y: i32,
    note_top: i32,
    note_lines: Vec<String>,
    note_step: i32,
    btn_y: i32,
    btn_h: i32,
    cancel_x: i32,
    delete_x: i32,
}

impl App {
    // ======================= 统一排版 / 对齐辅助 =======================

    /// 左侧栏布局：全部由当前字体行度量与明确 gap 推导，渲染与点击共用。
    fn fm_sidebar_layout(&mut self, total: u64, used: u64, avail: u64) -> FmSidebarLayout {
        let sx = FM_SIDE_X + 24;
        let sw = FM_SIDE_W - 48;
        let lb_sec = self.ui_line_box(FS_META);
        let lb_title = self.ui_line_box(FS_TITLE);
        let top = 140i32;
        let label_cy = top + lb_sec.height / 2;
        let mut y = top + lb_sec.height + 4;

        let value = fm_size(used);
        let prefix_ink_w = self.ui_ink_width("已用", FS_META);
        let value_ink_w = self.ui_ink_width(&value, FS_TITLE);
        let gap_prefix = 10;
        let used_two_line = prefix_ink_w + gap_prefix + value_ink_w > sw;
        let (prefix_cy, value_cy, value_x, used_h) = if used_two_line {
            let pc = y + lb_sec.height / 2;
            let vy = y + lb_sec.height + 2 + lb_title.height / 2;
            (pc, vy, sx, lb_sec.height + 2 + lb_title.height)
        } else {
            let row_h = lb_title.height.max(lb_sec.height);
            let cy = y + row_h / 2;
            (cy, cy, sx + prefix_ink_w + gap_prefix, row_h)
        };
        y += used_h + 6;

        let sub_text = format!("共 {} · 可用 {}", fm_size(total), fm_size(avail));
        let subtitle_lines = self.ui_wrap_text(&sub_text, FS_META, sw as usize);
        let subtitle_top = y;
        let subtitle_h = subtitle_lines.len() as i32 * lb_sec.height + (subtitle_lines.len() as i32 - 1).max(0) * 2;
        y += subtitle_h + 12;

        let bar_y = y;
        y += 14 + 10;
        let pct_cy = y + lb_sec.height / 2;
        y += lb_sec.height + 14;
        let divider_y = y.max(316);

        let loc_label_top = divider_y + 16;
        let loc_label_cy = loc_label_top + lb_sec.height / 2;
        let loc_top = loc_label_top + lb_sec.height + 14;
        let loc_row_h = 68i32;
        let loc_step = 74i32;
        let loc_divider_y = (loc_top + 6 * loc_step + loc_row_h + 16).max(900);

        let mobile_sep_y = 1360i32;
        let mtop = mobile_sep_y + 18;
        let mobile_title_cy = mtop + lb_sec.height / 2;
        let mut y2 = mtop + lb_sec.height + 4;
        let mut mobile_desc_lines = self.ui_wrap_text("同一 WiFi · 浏览器打开", FS_META, sw as usize);
        if mobile_desc_lines.len() > 2 {
            mobile_desc_lines.truncate(2);
            if let Some(last) = mobile_desc_lines.last_mut() {
                let t = format!("{}…", last.trim_end());
                *last = self.ui_fit_text(&t, FS_META, sw);
            }
        }
        let mobile_desc_top = y2;
        y2 += mobile_desc_lines.len() as i32 * lb_sec.height + (mobile_desc_lines.len() as i32 - 1).max(0) * 2 + 6;
        let mobile_addr_cy = y2 + lb_sec.height / 2;

        FmSidebarLayout {
            label_cy, used_two_line, prefix_cy, value_cy, value_x, value,
            subtitle_lines, subtitle_top, bar_y, pct_cy, divider_y,
            loc_label_cy, loc_top, loc_row_h, loc_step, loc_divider_y,
            mobile_sep_y, mobile_title_cy, mobile_desc_lines, mobile_desc_top, mobile_addr_cy,
        }
    }

    /// 列表行两行文字：按实测墨迹高度 + 固定 gap 垂直居中，左右不越界；返回首行墨迹中心与宽度。
    fn fm_draw_row_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, row_h: i32, max_w: i32,
                        name: &str, name_size: u32, name_color: u8,
                        meta: &str, meta_size: u32, meta_color: u8) -> (i32, i32) {
        let mw = max_w.max(20);
        let name_fit = self.ui_fit_text(name, name_size, mw);
        let (_, nw, nmn, nmx) = self.ui_measure_ink(&name_fit, name_size);
        let nh = (nmx - nmn).max(1);
        let meta_fit = if meta.is_empty() { String::new() } else { self.ui_fit_text(meta, meta_size, mw) };
        let mh = if meta_fit.is_empty() { 0 } else {
            let (_, _, mmn, mmx) = self.ui_measure_ink(&meta_fit, meta_size);
            (mmx - mmn).max(1)
        };
        let gap = if mh > 0 { Self::UI_TEXT_PAIR_GAP } else { 0 };
        let total = nh + gap + mh;
        let top = y + ((row_h - total) / 2).max(0);
        let name_cy = top + nh / 2;
        self.ui_draw_text_ink(canvas, x, name_cy, &name_fit, name_size, name_color);
        if mh > 0 {
            self.ui_draw_text_ink(canvas, x, top + nh + gap + mh / 2, &meta_fit, meta_size, meta_color);
        }
        (name_cy, nw)
    }

    /// 文本胶囊：按行度量确定高度，文字用盒内墨迹居中（支持缺字回退与换行/省略）。
    fn fm_draw_tag(&mut self, canvas: &mut Canvas, right_x: i32, cy: i32, label: &str, size: u32, color: u8, border: u8) {
        let tw = self.ui_text_width(label, size) as i32;
        let h = (self.ui_line_box(size).height + 8).max(38);
        let w = (tw + 28).max(64);
        let x = right_x - w;
        let y = cy - h / 2;
        canvas.fill_round_rect(x, y, w, h, h / 2, 255);
        canvas.stroke_round_rect(x, y, w, h, h / 2, 2.0, border);
        self.draw_centered_text(canvas, x, y, w, h, label, size, color);
    }

    /// 删除确认弹窗：按当前档位字体度量计算高度与内容位置（渲染与点击共用）。
    fn fm_confirm_layout(&mut self, n_paths: usize) -> FmConfirmLayout {
        let w = 880i32;
        let x = (sw() - w) / 2;
        let pad = 44i32;
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        let notes = ["已导入书架的书仍保留在书架，仅移除原文件。", "若需连书架一起移除，请先在书库页「移出书架」。"];
        let mut note_lines: Vec<String> = Vec::new();
        for n in notes {
            note_lines.extend(self.ui_wrap_text(n, FS_META, (w - pad * 2) as usize));
        }
        let mut y = pad;
        let title_base = y + lb_title.ascent; y += lb_title.height + 8;
        let subtitle_base = y + lb_sec.ascent; y += lb_sec.height + 14;
        let div1_y = y; y += 2 + 16;
        let item_top = y;
        let item_count = n_paths.min(3) as i32;
        let item_step = lb_body.height + 4;
        y += item_count * item_step;
        let more_base = if n_paths > 3 { let b = y + lb_sec.ascent; y += lb_sec.height + 4; Some(b) } else { None };
        y += 12;
        let div2_y = y; y += 2 + 16;
        let note_top = y;
        let note_step = lb_sec.height + 4;
        y += note_lines.len() as i32 * note_step;
        y += 24;
        let btn_y_rel = y;
        y += 76 + pad;
        let h = y;
        let top = ((sh() - h) / 2).max(40);
        let cancel_x = x + w - pad - 20 - 220 - 220;
        let delete_x = cancel_x + 220 + 20;
        FmConfirmLayout {
            x, y: top, w, h, pad,
            title_base: top + title_base,
            subtitle_base: top + subtitle_base,
            div1_y: top + div1_y,
            item_top: top + item_top,
            item_step,
            more_base: more_base.map(|b| top + b),
            div2_y: top + div2_y,
            note_top: top + note_top,
            note_lines,
            note_step,
            btn_y: top + btn_y_rel,
            btn_h: 76,
            cancel_x,
            delete_x,
        }
    }

    fn fm_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8) -> i32 {
        if s.is_empty() { return 0; }
        if self.ui_font.supports_all(s) {
            self.ui_font.draw_text(canvas, x, y, s, size, color);
            self.ui_font.text_width(s, size) as i32
        } else {
            self.ui_draw_text(canvas, x, y, s, size, color);
            self.ui_text_width(s, size) as i32
        }
    }

    fn fm_text_w(&mut self, s: &str, size: u32) -> i32 {
        if self.ui_font.supports_all(s) {
            self.ui_font.text_width(s, size) as i32
        } else {
            self.ui_text_width(s, size) as i32
        }
    }

    fn fm_text_right(&mut self, canvas: &mut Canvas, x_right: i32, y: i32, s: &str, size: u32, color: u8) {
        let w = self.fm_text_w(s, size);
        self.fm_text(canvas, x_right - w, y, s, size, color);
    }

    fn fm_text_center(&mut self, canvas: &mut Canvas, cx: i32, y: i32, s: &str, size: u32, color: u8) {
        let w = self.fm_text_w(s, size);
        self.fm_text(canvas, cx - w / 2, y, s, size, color);
    }

    fn fm_name(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8) -> i32 {
        self.ui_draw_text(canvas, x, y, s, size, color);
        self.ui_text_width(s, size) as i32
    }

    fn fm_fit(&mut self, s: &str, size: u32, max_w: i32) -> String {
        if max_w <= 0 { return String::new(); }
        let w = self.fm_name_width(s, size);
        if w <= max_w { return s.to_string(); }
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            n -= 1;
            let mut t: String = chars[..n].iter().collect();
            t.push('…');
            if n == 0 || self.fm_name_width(&t, size) <= max_w { return t; }
        }
        String::new()
    }

    fn fm_name_width(&mut self, s: &str, size: u32) -> i32 {
        self.ui_text_width(s, size) as i32
    }

    // ======================= 状态操作 =======================

    pub(super) fn open_file_manage(&mut self, back: Screen) {
        self.open_file_manage_at(back, PathBuf::from("/mnt/us/books"));
    }

    pub(super) fn open_file_manage_at(&mut self, back: Screen, dir: PathBuf) {
        self.with_busy("正在打开文件管理", "正在读取存储与目录，请稍候…", |me| {
            me.file_manage_back = back;
            let mut st = FileManageState::new(if dir.is_dir() { dir } else { PathBuf::from(FM_ROOT) });
            compute_storage(&mut st);
            me.file_manage = Some(st);
            me.reload_file_manage();
            me.message.clear();
            me.screen = Screen::FileManage;
            me.flash = true;
        });
    }

    pub(super) fn reload_file_manage(&mut self) {
        let imported: HashSet<String> = self.books.iter().map(|b| b.source_path.clone()).collect();
        let Some((dir, sort, asc)) = self.file_manage.as_ref().map(|st| (st.dir.clone(), st.sort, st.asc)) else { return };
        let (entries, err) = self.with_busy("正在读取目录", "请稍候…", |_| load_entries(&dir, sort, asc, &imported, false));
        let Some(st) = self.file_manage.as_mut() else { return };
        st.entries = entries;
        st.error = err;
        let pages = ((st.entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        if st.page >= pages { st.page = pages - 1; }
    }

    fn fm_goto(&mut self, dir: PathBuf) {
        if !dir.starts_with(FM_ROOT) || !dir.is_dir() { return; }
        if let Some(st) = self.file_manage.as_mut() {
            st.dir = dir;
            st.page = 0;
            st.selected.clear();
            st.error.clear();
        }
        self.reload_file_manage();
        self.message.clear();
        self.flash = true;
    }

    fn fm_up(&mut self) {
        let Some(cur) = self.file_manage.as_ref().map(|s| s.dir.clone()) else { return };
        if cur.as_path() == Path::new(FM_ROOT) {
            self.message = "已是存储根目录".to_string();
            self.flash = true;
            return;
        }
        if let Some(parent) = cur.parent() {
            let p = parent.to_path_buf();
            if p.starts_with(FM_ROOT) { self.fm_goto(p); }
        }
    }

    fn fm_refresh(&mut self) {
        self.with_busy("正在刷新存储", "正在统计空间与目录，请稍候…", |me| {
            if let Some(st) = me.file_manage.as_mut() { compute_storage(st); }
            me.reload_file_manage();
            me.flash = true;
        });
    }

    fn fm_toggle_sort(&mut self) {
        let Some(st) = self.file_manage.as_mut() else { return };
        let next = match st.sort { FmSort::Name => FmSort::Time, FmSort::Time => FmSort::Size, FmSort::Size => FmSort::Name };
        if next == st.sort { st.asc = !st.asc; } else { st.sort = next; st.asc = true; }
        self.reload_file_manage();
        self.flash = true;
    }

    pub(super) fn fm_change_page(&mut self, delta: i32) {
        let Some(st) = self.file_manage.as_mut() else { return };
        if st.move_mode {
            let pages = ((st.move_entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
            let cur = st.move_page as i32 + delta;
            st.move_page = cur.clamp(0, pages.saturating_sub(1) as i32) as usize;
        } else {
            let pages = ((st.entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
            let cur = st.page as i32 + delta;
            st.page = cur.clamp(0, pages.saturating_sub(1) as i32) as usize;
        }
        self.flash = true;
    }

    fn fm_enter_manage(&mut self, select: Option<String>) {
        if let Some(st) = self.file_manage.as_mut() {
            st.manage = true;
            st.selected.clear();
            if let Some(p) = select { st.selected.insert(p); }

        }
        self.flash = true;
    }

    fn fm_exit_manage(&mut self) {
        if let Some(st) = self.file_manage.as_mut() {
            st.manage = false;
            st.selected.clear();
            st.confirm_delete = None;
        }
        self.flash = true;
    }

    fn fm_open_entry(&mut self, e: FmEntry) {
        if e.is_dir {
            self.fm_goto(e.path);
            return;
        }
        if e.is_book {
            let ps = e.path.to_string_lossy().to_string();
            if let Some(book) = self.books.iter().find(|b| b.source_path == ps).cloned() {
                self.open_book(&book.id);
                return;
            }
            self.start_import_paths(vec![e.path.clone()], false);
            self.message = format!("已开始导入：{}", truncate(&e.name, 22));
            self.flash = true;
            return;
        }
        self.message = format!("{} · {} · {}", truncate(&e.name, 24), e.path.display(), fmt_mtime(e.mtime));
        self.flash = true;
    }

    fn fm_begin_transfer(&mut self, copy: bool) {
        let Some(st) = self.file_manage.as_ref() else { return };
        if st.selected.is_empty() { return; }
        let src: Vec<String> = st.selected.iter().cloned().collect();
        let dest = st.dir.clone();
        let imported: HashSet<String> = self.books.iter().map(|b| b.source_path.clone()).collect();
        let (dirs, _) = load_entries(&dest, FmSort::Name, true, &imported, true);
        let dirs: Vec<FmEntry> = dirs.into_iter().filter(|e| e.is_dir).collect();
        if let Some(st) = self.file_manage.as_mut() {
            st.move_mode = true;
            st.move_copy = copy;
            st.move_src = src;
            st.move_dest = dest;
            st.move_entries = dirs;
            st.move_page = 0;
            st.confirm_delete = None;
        }
        self.flash = true;
    }

    fn fm_move_reload(&mut self) {
        let imported: HashSet<String> = self.books.iter().map(|b| b.source_path.clone()).collect();
        let Some(st) = self.file_manage.as_mut() else { return };
        let dest = st.move_dest.clone();
        let (dirs, _) = load_entries(&dest, FmSort::Name, true, &imported, true);
        st.move_entries = dirs.into_iter().filter(|e| e.is_dir).collect();
        let pages = ((st.move_entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        if st.move_page >= pages { st.move_page = pages - 1; }
    }

    fn fm_execute_transfer(&mut self) {
        let Some(st) = self.file_manage.as_ref() else { return };
        if !st.move_mode { return; }
        let src = st.move_src.clone();
        let dest = st.move_dest.clone();
        let copy = st.move_copy;
        if dest.to_string_lossy().starts_with("/mnt/us/system") {
            self.message = "失败：系统目录只读".to_string();
            self.flash = true;
            return;
        }
        let (ok, fail) = self.with_busy(if copy { "正在复制文件" } else { "正在移动文件" }, "请稍候…", |me| {
            let mut ok = 0usize;
            let mut fail = 0usize;
            for ps in src.iter() {
                let sp = PathBuf::from(ps);
                if !sp.exists() { fail += 1; continue; }
                if sp.parent() == Some(dest.as_path()) { ok += 1; continue; }
                if sp.is_dir() && dest.starts_with(&sp) { fail += 1; continue; }
                let name = sp.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
                let dp = unique_dest(&dest, &name);
                let res = if copy {
                    if sp.is_dir() { copy_dir_all(&sp, &dp) } else { fs::copy(&sp, &dp).map(|_| ()) }
                } else if fs::rename(&sp, &dp).is_ok() {
                    Ok(())
                } else if sp.is_dir() {
                    copy_dir_all(&sp, &dp).and_then(|_| fs::remove_dir_all(&sp))
                } else {
                    fs::copy(&sp, &dp).and_then(|_| fs::remove_file(&sp)).map(|_| ())
                };
                if res.is_ok() { ok += 1; } else { fail += 1; }
            }
            if let Some(st) = me.file_manage.as_mut() {
                st.move_mode = false;
                st.manage = false;
                st.selected.clear();
                st.move_src.clear();
            }
            compute_storage(me.file_manage.as_mut().unwrap());
            me.reload_file_manage();
            (ok, fail)
        });
        self.message = if fail == 0 {
            format!("完成：已{} {} 项", if copy { "复制" } else { "移动" }, ok)
        } else {
            format!("完成：成功 {} 项，失败 {} 项", ok, fail)
        };
        self.flash = true;
    }

    fn fm_request_delete(&mut self) {
        let Some(st) = self.file_manage.as_ref() else { return };
        if st.selected.is_empty() { return; }
        let mut paths: Vec<String> = st.selected.iter().cloned().collect();
        paths.sort();
        if let Some(st) = self.file_manage.as_mut() { st.confirm_delete = Some(paths); }
        self.flash = true;
    }

    fn fm_execute_delete(&mut self) {
        self.with_busy("正在删除文件", "正在删除所选项目，请稍候…", |me| {
            let Some(st) = me.file_manage.as_mut() else { return };
            let Some(paths) = st.confirm_delete.take() else { return };
            let mut ok = 0usize;
            let mut fail = 0usize;
            for ps in paths.iter() {
                if ps == FM_ROOT || ps.starts_with("/mnt/us/system") { fail += 1; continue; }
                let p = Path::new(ps);
                let res = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
                if res.is_ok() { ok += 1; } else { fail += 1; }
            }
            // 同步清理书架中指向已删除文件的记录
            let removed: HashSet<String> = paths.iter().cloned().collect();
            let before = me.books.len();
            me.books.retain(|b| !removed.contains(&b.source_path));
            if me.books.len() != before { me.store.save_library(&me.books); }
            if let Some(st) = me.file_manage.as_mut() {
                st.manage = false;
                st.selected.clear();
            }
            if let Some(st) = me.file_manage.as_mut() { compute_storage(st); }
            me.reload_file_manage();
            me.message = if fail == 0 { format!("完成：已删除 {} 项", ok) } else { format!("完成：删除 {} 项，失败 {} 项", ok, fail) };
            me.flash = true;
        });
    }

    fn fm_begin_rename(&mut self) {
        let Some(st) = self.file_manage.as_ref() else { return };
        if st.selected.len() != 1 { return; }
        let Some(ps) = st.selected.iter().next().cloned() else { return };
        let name = Path::new(&ps).file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        self.ime.clear();
        self.ime.set_text(name);
        self.ime.ascii = false;
        self.open_keyboard(KeyboardTarget::FileRename);
    }

    fn fm_begin_new_folder(&mut self) {
        self.ime.clear();
        self.ime.set_text("新建文件夹");
        self.ime.ascii = false;
        self.open_keyboard(KeyboardTarget::FileNewFolder);
    }

    pub(super) fn submit_file_name(&mut self) {
        let name = self.ime.keyword().trim().to_string();
        if !valid_file_name(&name) {
            self.message = "名称无效：不能为空或包含 / \\ : * ? \" < > |".to_string();
            self.flash = true;
            return;
        }
        let target = self.keyboard_target;
        let Some(st) = self.file_manage.as_ref() else { self.close_keyboard(); return };
        let dir = st.dir.clone();
        if target == KeyboardTarget::FileRename {
            let Some(ps) = st.selected.iter().next().cloned() else { self.close_keyboard(); return };
            let src = PathBuf::from(&ps);
            let dst = dir.join(&name);
            if src == dst { self.close_keyboard(); return; }
            if dst.exists() && src.file_name().and_then(|s| s.to_str()) != Some(name.as_str()) {
                self.message = format!("失败：{} 已存在", truncate(&name, 18));
                self.flash = true;
                return;
            }
            match fs::rename(&src, &dst) {
                Ok(_) => {
                    // 同步书架里的 source_path
                    let old = ps.clone();
                    let newp = dst.to_string_lossy().to_string();
                    let mut changed = false;
                    for b in self.books.iter_mut() {
                        if b.source_path == old { b.source_path = newp.clone(); changed = true; }
                    }
                    if changed { self.store.save_library(&self.books); }
                    if let Some(st) = self.file_manage.as_mut() { st.selected.clear(); }
                    self.message = format!("已重命名：{}", truncate(&name, 22));
                }
                Err(e) => { self.message = format!("重命名失败：{}", truncate(&e.to_string(), 26)); }
            }
        } else {
            let dst = dir.join(&name);
            if dst.exists() {
                self.message = format!("失败：{} 已存在", truncate(&name, 18));
                self.flash = true;
                return;
            }
            match fs::create_dir(&dst) {
                Ok(_) => {
                    let pages = self.file_manage.as_ref().map(|s| ((s.entries.len() + FM_ROWS - 1) / FM_ROWS).max(1)).unwrap_or(1);
                    let _ = pages;
                    self.message = format!("已新建文件夹：{}", truncate(&name, 20));
                }
                Err(e) => { self.message = format!("新建失败：{}", truncate(&e.to_string(), 26)); }
            }
        }
        self.ime.clear();
        self.close_keyboard();
        self.reload_file_manage();
        self.flash = true;
    }

    // ======================= 点击 / 长按 =======================

    pub(super) fn longpress_file_manage(&mut self, x: i32, y: i32) {
        let Some(st) = self.file_manage.as_ref() else { return };
        if st.confirm_delete.is_some() || st.move_mode { return; }
        if st.manage { return; }
        let top = 244i32; let step = 132i32; let row_h = 122i32;
        if x < FM_MAIN_X || x > FM_RIGHT || y < top || y >= top + FM_ROWS as i32 * step { return; }
        let row = ((y - top) / step) as usize;
        let ry = top + row as i32 * step;
        if row >= FM_ROWS || y >= ry + row_h { return; }
        let idx = st.page * FM_ROWS + row;
        if let Some(e) = st.entries.get(idx) {
            let ps = e.path.to_string_lossy().to_string();
            self.fm_enter_manage(Some(ps));
        }
    }

    pub(super) fn tap_file_manage(&mut self, x: i32, y: i32) {
        let Some(st) = self.file_manage.as_ref() else { return };
        // 删除确认弹窗
        if let Some(paths) = st.confirm_delete.clone() {
            let lbl = self.fm_confirm_layout(paths.len());
            if y >= lbl.btn_y && y < lbl.btn_y + lbl.btn_h {
                if x >= lbl.cancel_x && x < lbl.cancel_x + 220 { self.fm_exit_confirm(); return; }
                if x >= lbl.delete_x && x < lbl.delete_x + 220 {
                    let _ = paths;
                    self.fm_execute_delete();
                    return;
                }
            }
            return;
        }
        let manage = st.manage;
        let move_mode = st.move_mode;
        let entries = st.entries.clone();
        let move_entries = st.move_entries.clone();
        let page = if move_mode { st.move_page } else { st.page };
        let selected = st.selected.clone();
        let move_src_n = st.move_src.len();
        let fm_total = st.total;
        let fm_used = st.used;
        let fm_avail = st.avail;
        // 底部返回（移动态取消移动 / 管理态退出管理 / 浏览态回设置）
        if self.bottom_back_hit(x, y) {
            if move_mode {
                self.fm_cancel_move();
            } else if manage {
                self.fm_exit_manage();
            } else {
                let back = self.file_manage_back;
                self.screen = back;
                if back == Screen::Library {
                    self.lib_files = Some(self.with_busy("正在扫描书库", "正在读取书籍目录…", |me| me.store.scan_books_dir()));
                    self.lib_scan_ts = now_ts();
                    self.lib_page = 0;
                    self.lib_manage = false;
                    self.lib_selected.clear();
                }
                self.message.clear();
                self.flash = true;
            }
            return;
        }
        // 顶栏右侧按钮
        if y < 96 {
            if x >= 1088 && x <= 1216 && y >= 16 && y < 78 {
                if move_mode { self.fm_cancel_move(); } else if manage { self.fm_exit_manage(); }
            }
            return;
        }
        // 浏览/管理态左侧栏（位置列表随当前档位字体度量动态下移，与渲染共用布局）
        if !move_mode && !manage {
            let lay = self.fm_sidebar_layout(fm_total, fm_used, fm_avail);
            if x >= FM_SIDE_X && x <= FM_SIDE_X + FM_SIDE_W && y >= lay.loc_top && y < lay.loc_top + 7 * lay.loc_step {
                let i = ((y - lay.loc_top) / lay.loc_step) as usize;
                let ry = lay.loc_top + i as i32 * lay.loc_step;
                if i < 7 && y < ry + lay.loc_row_h {
                    let p = PathBuf::from(FM_LOCS[i].1);
                    if p.is_dir() { self.fm_goto(p); } else { self.message = format!("目录不存在：{}", FM_LOCS[i].1); self.flash = true; }
                    return;
                }
            }
        }
        // 路径栏
        let (bar_x, bar_y) = if manage || move_mode { (56i32, 108i32) } else { (FM_MAIN_X, 112i32) };
        let bar_h = if manage || move_mode { 60 } else { 64 };
        if y >= bar_y && y < bar_y + bar_h {
            if x >= bar_x && x < bar_x + 128 {
                if move_mode { self.fm_move_up(); } else { self.fm_up(); }
                return;
            }
            if x >= 1116 && x < 1216 {
                if move_mode { self.fm_move_reload(); self.flash = true; } else { self.fm_refresh(); }
                return;
            }
        }
        // 管理态快捷位置胶囊
        if manage && y >= 180 && y < 240 {
            let mut px = 56i32;
            for (i, (label, path)) in FM_LOCS.iter().enumerate() {
                let w = self.fm_text_w(label, FS_BODY ) + 44;
                if x >= px && x < px + w {
                    let p = PathBuf::from(*path);
                    if p.is_dir() { self.fm_goto(p); } else { self.message = format!("目录不存在：{}", path); self.flash = true; }
                    let _ = i;
                    return;
                }
                px += w + 14;
            }
        }
        if move_mode {
            // 摘要行无操作；列表：只列文件夹
            let top = 244i32; let step = 132i32; let row_h = 122i32;
            if x >= FM_MAIN_X && x <= FM_RIGHT && y >= top && y < top + FM_ROWS as i32 * step {
                let row = ((y - top) / step) as usize;
                let ry = top + row as i32 * step;
                if row < FM_ROWS && y < ry + row_h {
                    let idx = page * FM_ROWS + row;
                    if let Some(e) = move_entries.get(idx) {
                        if e.readonly { self.message = "系统目录只读，不可进入".to_string(); self.flash = true; }
                        else if e.is_dir { self.fm_move_enter(e.path.clone()); }
                    }
                    return;
                }
            }
            // 底栏：移到此处（取消由底部「返回」承担）
            if y >= FM_BTN_Y && y < FM_BTN_Y + FM_BTN_H {
                if x >= 976 && x < 1216 {
                    if move_src_n == 0 { self.fm_cancel_move(); } else { self.fm_execute_transfer(); }
                    return;
                }
            }
            return;
        }
        if manage {
            // 清空 / 全选本页
            if y >= 250 && y < 312 {
                if x >= 860 && x < 980 { if let Some(st) = self.file_manage.as_mut() { st.selected.clear(); } self.flash = true; return; }
                if x >= 996 && x < 1166 {
                    let page_paths: Vec<String> = entries.iter().skip(page * FM_ROWS).take(FM_ROWS).map(|e| e.path.to_string_lossy().to_string()).collect();
                    if let Some(st) = self.file_manage.as_mut() {
                        let all = !page_paths.is_empty() && page_paths.iter().all(|p| st.selected.contains(p));
                        if all { for p in page_paths { st.selected.remove(&p); } } else { for p in page_paths { st.selected.insert(p); } }
                    }
                    self.flash = true;
                    return;
                }
            }
            // 列表：切换选择
            let top = 316i32; let step = 124i32; let row_h = 114i32;
            if x >= 56 && x <= FM_RIGHT && y >= top && y < top + FM_ROWS as i32 * step {
                let row = ((y - top) / step) as usize;
                let ry = top + row as i32 * step;
                if row < FM_ROWS && y < ry + row_h {
                    let idx = page * FM_ROWS + row;
                    if let Some(e) = entries.get(idx) {
                        let ps = e.path.to_string_lossy().to_string();
                        if let Some(st) = self.file_manage.as_mut() {
                            if !st.selected.remove(&ps) { st.selected.insert(ps); }
                        }
                        self.flash = true;
                    }
                    return;
                }
            }
            // 底栏：移动 / 复制 / 重命名 / 删除
            if y >= FM_BTN_Y && y < FM_BTN_Y + FM_BTN_H {
                let n = selected.len();
                if x >= 456 && x < 626 { if n > 0 { self.fm_begin_transfer(false); } return; }
                if x >= 636 && x < 806 { if n > 0 { self.fm_begin_transfer(true); } return; }
                if x >= 816 && x < 986 { if n == 1 { self.fm_begin_rename(); } return; }
                if x >= 996 && x < 1216 { if n > 0 { self.fm_request_delete(); } return; }
            }
            return;
        }
        // ---------- 浏览态 ----------
        // 排序
        if x >= 960 && x <= FM_RIGHT && y >= 180 && y < 240 { self.fm_toggle_sort(); return; }
        // 空态按钮
        if entries.is_empty() && !self.file_manage.as_ref().map(|s| s.error.is_empty()).unwrap_or(true) {
            // 错误态：刷新 / 上级目录
            if y >= 780 && y < 860 {
                if x >= 590 && x < 810 { self.fm_refresh(); return; }
                if x >= 830 && x < 1050 { self.fm_up(); return; }
            }
        }
        if entries.is_empty() {
            if y >= 780 && y < 860 {
                if x >= 590 && x < 810 { self.fm_refresh(); return; }
                if x >= 830 && x < 1050 { self.fm_up(); return; }
            }
            if y >= FM_BTN_Y && y < FM_BTN_Y + FM_BTN_H && x >= 976 && x < 1216 {
                self.fm_begin_new_folder();
                return;
            }
        }
        // 列表行
        let top = 244i32; let step = 132i32; let row_h = 122i32;
        if x >= FM_MAIN_X && x <= FM_RIGHT && y >= top && y < top + FM_ROWS as i32 * step {
            let row = ((y - top) / step) as usize;
            let ry = top + row as i32 * step;
            if row < FM_ROWS && y < ry + row_h {
                let idx = page * FM_ROWS + row;
                if let Some(e) = entries.get(idx) {
                    if e.readonly { self.message = "系统目录只读".to_string(); self.flash = true; return; }
                    let e = e.clone();
                    self.fm_open_entry(e);
                }
                return;
            }
        }
        // 底栏：上一页 / 下一页 / 管理
        if y >= FM_BTN_Y && y < FM_BTN_Y + FM_BTN_H {
            if x >= 736 && x < 876 { self.fm_change_page(-1); return; }
            if x >= 896 && x < 1036 { self.fm_change_page(1); return; }
            if x >= 1056 && x < 1216 { self.fm_enter_manage(None); return; }
        }
    }

    fn fm_exit_confirm(&mut self) {
        if let Some(st) = self.file_manage.as_mut() { st.confirm_delete = None; }
        self.flash = true;
    }

    fn fm_cancel_move(&mut self) {
        if let Some(st) = self.file_manage.as_mut() {
            st.move_mode = false;
            st.move_src.clear();
        }
        self.flash = true;
    }

    fn fm_move_up(&mut self) {
        let Some(st) = self.file_manage.as_mut() else { return };
        if st.move_dest.as_path() == Path::new(FM_ROOT) { self.message = "已是存储根目录".to_string(); self.flash = true; return; }
        if let Some(parent) = st.move_dest.parent() {
            let p = parent.to_path_buf();
            if p.starts_with(FM_ROOT) { st.move_dest = p; st.move_page = 0; }
        }
        self.fm_move_reload();
        self.flash = true;
    }

    fn fm_move_enter(&mut self, dir: PathBuf) {
        if !dir.starts_with(FM_ROOT) || !dir.is_dir() { return; }
        if let Some(st) = self.file_manage.as_mut() { st.move_dest = dir; st.move_page = 0; }
        self.fm_move_reload();
        self.flash = true;
    }

    // ======================= 渲染 =======================

    fn fm_draw_glyph(canvas: &mut Canvas, x: i32, y: i32, is_dir: bool) {
        if is_dir {
            canvas.fill_round_rect(x, y + 2, 22, 12, 4, G_MUTED);
            canvas.fill_round_rect(x, y + 10, 46, 34, 6, G_INK);
            canvas.fill_rect(x + 6, y + 20, 34, 3, 255);
        } else {
            canvas.stroke_round_rect(x + 4, y, 38, 48, 5, 3.0, G_INK);
            canvas.fill_rect(x + 12, y + 13, 22, 3, G_MUTED);
            canvas.fill_rect(x + 12, y + 23, 22, 3, G_MUTED);
            canvas.fill_rect(x + 12, y + 33, 14, 3, G_MUTED);
        }
    }

    fn fm_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, primary: bool, disabled: bool) {
        let r = 12;
        if primary && !disabled {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, if disabled { G_SURFACE_ALT } else { G_BORDER });
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, if disabled { G_BORDER_SOFT } else { G_INK });
        }
    }

    pub(super) fn render_file_manage(&mut self, canvas: &mut Canvas) {
        let Some(st) = self.file_manage.as_ref() else { return };
        let dir = st.dir.clone();
        let entries = st.entries.clone();
        let page = st.page;
        let sort = st.sort;
        let asc = st.asc;
        let manage = st.manage;
        let selected = st.selected.clone();
        let confirm = st.confirm_delete.clone();
        let move_mode = st.move_mode;
        let move_copy = st.move_copy;
        let move_dest = st.move_dest.clone();
        let move_entries = st.move_entries.clone();
        let move_page = st.move_page;
        let move_src = st.move_src.clone();
        let total = st.total;
        let used = st.used;
        let avail = st.avail;
        let loc_counts = st.loc_counts.clone();
        let error = st.error.clone();
        let port = std::env::var("LEGADO_WEB_PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(self.config.web_port);
        let ip = super::network::local_ipv4();

        // ---------- 顶栏（返回统一在底部） ----------
        let title = if move_mode { if move_copy { "复制到..." } else { "移动到..." } } else if manage { "选择文件" } else { "文件管理" };
        let header_cy = 16 + 60 / 2; // 与右侧按钮同中线
        self.ui_draw_text_ink(canvas, 56, header_cy, title, FS_ITEM_TITLE, G_INK);
        if move_mode {
            self.fm_btn(canvas, 1096, 16, 120, 60, "取消", false, false);
        } else if manage {
            self.fm_btn(canvas, 1096, 16, 120, 60, "完成", true, false);
        } else {
            let avail_s = format!("可用 {}", fm_size(avail));
            self.ui_draw_text_ink_right(canvas, FM_RIGHT, header_cy, &avail_s, FS_META, G_MUTED);
        }
        canvas.fill_rect(0, 94, SCREEN_W as i32, 2, G_SUNK);

        if move_mode {
            self.render_fm_move(canvas, &move_dest, &move_entries, move_page, move_src.len(), move_copy, &ip, port);
            return;
        }

        if manage {
            self.render_fm_manage(canvas, &dir, &entries, page, &selected);
        } else {
            self.render_fm_browse(canvas, &dir, &entries, page, sort, asc, &selected, &error, total, used, avail, &loc_counts, &ip, port);
        }

        // 删除确认弹窗
        if let Some(paths) = confirm {
            self.render_fm_confirm(canvas, &paths);
        }
    }

    fn render_fm_path_bar(&mut self, canvas: &mut Canvas, x0: i32, y: i32, h: i32, dir: &Path) {
        let cy = y + h / 2;
        // 上级按钮
        self.fm_btn(canvas, x0, y, 128, h, "上级", false, false);
        // 路径：长路径按字符截取尾部并 fit，垂直与按钮同中线
        let full = dir.display().to_string();
        let shown = if full.chars().count() > 38 {
            let tail: String = full.chars().rev().take(35).collect::<Vec<_>>().into_iter().rev().collect();
            format!("...{}", tail)
        } else { full };
        let max_w = (1116 - (x0 + 144) - 12).max(80);
        let ps = self.ui_fit_text(&shown, FS_BODY, max_w);
        self.ui_draw_text_ink(canvas, x0 + 144, cy, &ps, FS_BODY, G_INK);
        self.fm_btn(canvas, 1116, y, 100, h, "刷新", false, false);
    }

    fn render_fm_browse(&mut self, canvas: &mut Canvas, dir: &Path, entries: &[FmEntry], page: usize, sort: FmSort, asc: bool,
                        _selected: &HashSet<String>, error: &str, total: u64, used: u64, avail: u64, loc_counts: &[String; 7], ip: &Option<String>, port: u16) {
        // ---------- 左栏：所有纵向位置按字体行度量 + 明确 gap 推导 ----------
        let layout = self.fm_sidebar_layout(total, used, avail);
        canvas.fill_round_rect(FM_SIDE_X, 112, FM_SIDE_W, 1448, 16, G_SURFACE_ALT);
        let sx = FM_SIDE_X + 24;
        let sw = FM_SIDE_W - 48;
        self.ui_draw_text_ink(canvas, sx, layout.label_cy, "存储空间", FS_META, G_MUTED);

        // 主数值行：前缀「已用」与数值同行时共用墨迹中心线；宽度不足时折为两行，绝不溢出卡片
        self.ui_draw_text_ink(canvas, sx, layout.prefix_cy, "已用", FS_META, G_MUTED);
        let val_max = if layout.used_two_line { sw } else { (sx + sw - layout.value_x).max(20) };
        let val_shown = if self.ui_ink_width(&layout.value, FS_TITLE) <= val_max {
            layout.value.clone()
        } else {
            self.ui_fit_text(&layout.value, FS_TITLE, val_max)
        };
        self.ui_draw_text_ink(canvas, layout.value_x, layout.value_cy, &val_shown, FS_TITLE, G_INK);

        // 容量说明：按可用宽度换行（行距=字体行盒 + 2），多行不重叠
        let lb_sec = self.ui_line_box(FS_META);
        for (i, line) in layout.subtitle_lines.iter().enumerate() {
            let cy = layout.subtitle_top + i as i32 * (lb_sec.height + 2) + lb_sec.height / 2;
            self.ui_draw_text_ink(canvas, sx, cy, line, FS_META, G_MUTED);
        }

        // 进度条与百分比：留出明确上下间距
        canvas.fill_round_rect(sx, layout.bar_y, sw, 14, 7, G_SUNK);
        let pct = if total > 0 { (used as f64 / total as f64 * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
        let fw = ((sw as f64 * used as f64 / total.max(1) as f64).round() as i32).clamp(0, sw);
        if fw > 0 { canvas.fill_round_rect(sx, layout.bar_y, fw, 14, 7, G_INK); }
        let pct_text = format!("已用 {}%", pct);
        self.ui_draw_text_ink_right(canvas, sx + sw, layout.pct_cy, &pct_text, FS_META, G_MUTED);

        canvas.fill_rect(sx, layout.divider_y, sw, 2, G_SHADOW);
        self.ui_draw_text_ink(canvas, sx, layout.loc_label_cy, "位置", FS_META, G_MUTED);
        for (i, (label, path)) in FM_LOCS.iter().enumerate() {
            let y = layout.loc_top + i as i32 * layout.loc_step;
            let on = dir.as_os_str() == *path;
            let cy = y + layout.loc_row_h / 2;
            if on { canvas.fill_round_rect(sx, y, sw, layout.loc_row_h, 12, 0); }
            let (lcol, ccol) = if on { (255, 207) } else { (G_INK, 119) };
            self.draw_pair_row(canvas, sx + 16, sx + sw - 16, cy, label, FS_BODY, lcol,
                               &loc_counts[i], FS_META, ccol, 8);
        }
        canvas.fill_rect(sx, layout.loc_divider_y, sw, 2, G_SHADOW);

        // 手机传书（底部固定区）：说明自动换行，地址 fit
        canvas.fill_rect(sx, layout.mobile_sep_y, sw, 2, G_SHADOW);
        self.ui_draw_text_ink(canvas, sx, layout.mobile_title_cy, "手机传书", FS_META, G_INK);
        for (i, line) in layout.mobile_desc_lines.iter().enumerate() {
            let cy = layout.mobile_desc_top + i as i32 * (lb_sec.height + 2) + lb_sec.height / 2;
            self.ui_draw_text_ink(canvas, sx, cy, line, FS_META, G_MUTED);
        }
        let addr = if let Some(a) = ip { format!("{}:{}", a, port) } else { "请先在设置中连接 WiFi".to_string() };
        let addr_fit = self.ui_fit_text(&addr, FS_META, sw);
        self.ui_draw_text_ink(canvas, sx, layout.mobile_addr_cy, &addr_fit, FS_META, if ip.is_some() { G_INK } else { G_MUTED });

        // ---------- 右栏 ----------
        self.render_fm_path_bar(canvas, FM_MAIN_X, 112, 64, dir);
        let n_dirs = entries.iter().filter(|e| e.is_dir).count();
        let n_files = entries.len().saturating_sub(n_dirs);
        let info_cy = 194 + lb_sec.height / 2;
        let count_text = format!("{} 项 · {} 文件夹 · {} 文件", entries.len(), n_dirs, n_files);
        let sort_name = match sort { FmSort::Name => "名称", FmSort::Time => "时间", FmSort::Size => "大小" };
        let sort_label = format!("{} {}", sort_name, if asc { "↑" } else { "↓" });
        self.draw_pair_row(canvas, FM_MAIN_X, FM_RIGHT, info_cy, &count_text, FS_META, G_MUTED,
                           &sort_label, FS_META, G_MUTED, 16);

        // 空态 / 错误态
        if entries.is_empty() {
            let cx = FM_MAIN_X + FM_MAIN_W / 2;
            let (t, sub1, sub2) = if !error.is_empty() {
                ("无法打开该目录", error.to_string(), String::new())
            } else {
                ("这个文件夹是空的", format!("把文件复制到 {} 后点「刷新」，", dir.display()), format!("或用手机浏览器打开 http://{}:{} 传书", ip.clone().unwrap_or_else(|| "<设备IP>".to_string()), port))
            };
            // 文件夹图标
            canvas.fill_round_rect(cx - 60, 380, 120, 120, 20, 255);
            canvas.stroke_round_rect(cx - 60, 380, 120, 120, 20, 2.0, G_BORDER_SOFT);
            Self::fm_draw_glyph(canvas, cx - 25, 404, true);
            let tfit = self.ui_fit_text(t, FS_TITLE, FM_MAIN_W - 120);
            self.ui_draw_text_ink_center(canvas, cx, 566, &tfit, FS_TITLE, G_INK);
            // 说明行：按宽度换行，最多 3 行，按实际行高堆叠
            let mut sub_lines: Vec<String> = Vec::new();
            for para in [sub1, sub2] {
                if para.trim().is_empty() { continue; }
                sub_lines.extend(self.ui_wrap_text(&para, FS_META, (FM_MAIN_W - 96).max(120) as usize));
            }
            if sub_lines.len() > 3 {
                sub_lines.truncate(3);
                if let Some(last) = sub_lines.last_mut() {
                    let t = format!("{}…", last.trim_end());
                    *last = self.ui_fit_text(&t, FS_META, FM_MAIN_W - 96);
                }
            }
            let sub_step = lb_sec.height + 4;
            let sub_top = 620i32;
            for (i, line) in sub_lines.iter().enumerate() {
                let cy = sub_top + i as i32 * sub_step + lb_sec.height / 2;
                self.ui_draw_text_ink_center(canvas, cx, cy, line, FS_META, G_MUTED);
            }
            self.fm_btn(canvas, cx - 210, 780, 220, 80, "刷新", false, false);
            self.fm_btn(canvas, cx + 30, 780, 220, 80, "上级目录", false, false);
        } else {
            let top = 244i32; let step = 132i32; let row_h = 122i32;
            for i in 0..FM_ROWS {
                let idx = page * FM_ROWS + i;
                if idx >= entries.len() { break; }
                let e = &entries[idx];
                let y = top + i as i32 * step;
                let cy = y + row_h / 2;
                canvas.fill_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 255);
                canvas.stroke_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 2.0, G_BORDER_SOFT);
                let ibx = FM_MAIN_X + 20;
                canvas.fill_round_rect(ibx, cy - 24, 48, 48, 10, if e.is_dir { G_SURFACE_ALT } else { 255 });
                canvas.stroke_round_rect(ibx, cy - 24, 48, 48, 10, 2.0, G_BORDER);
                Self::fm_draw_glyph(canvas, ibx + 4, cy - 24 + 2, e.is_dir);
                let tx = ibx + 48 + 20;
                let right_reserve = 190i32;
                let max_w = (FM_RIGHT - 24 - right_reserve - tx).max(120);
                let meta = if e.is_dir {
                    if e.readonly { "只读 · 不可修改".to_string() }
                    else { format!("文件夹 · {} 项 · {}", e.count, fmt_mtime(e.mtime)) }
                } else {
                    format!("{} · {} · {}", e.ext.to_uppercase(), fm_size(e.size), fmt_mtime(e.mtime))
                };
                let name_color = if e.readonly { G_MUTED } else { G_INK };
                self.fm_draw_row_text(canvas, tx, y, row_h, max_w, &e.name, FS_BODY, name_color,
                                      &meta, FS_META, G_MUTED);
                if e.is_dir {
                    let right = if e.readonly { "只读".to_string() } else { format!("{} 项", e.count) };
                    self.ui_draw_text_ink_right(canvas, FM_RIGHT - 52, cy, &right, FS_META, G_MUTED);
                } else if e.is_book {
                    let tag = if e.imported { "已导入" } else { "未导入" };
                    self.fm_draw_tag(canvas, FM_RIGHT - 52, cy, tag, FS_META, G_INK2, G_BORDER_SOFT);
                }
                draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, cy - 14, 28, G_MUTED);
            }
        }

        // 底栏
        canvas.fill_rect(FM_MAIN_X, FM_LINE_Y, FM_MAIN_W, 2, G_SHADOW);
        let pages = ((entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        let info = format!("第 {} / {} 页 · 共 {} 项", page + 1, pages, entries.len());
        self.draw_bottom_back(canvas);
        let right_start = if entries.is_empty() { 976 } else { 736 };
        let info_fit = self.ui_fit_text(&info, FS_BODY, (right_start - 16 - 316).max(80));
        let iw = self.ui_ink_width(&info_fit, FS_BODY);
        let cx = (316 + right_start) / 2;
        self.ui_draw_text_ink(canvas, cx - iw / 2, FM_BTN_Y + FM_BTN_H / 2, &info_fit, FS_BODY, G_MUTED);
        if entries.is_empty() {
            self.fm_btn(canvas, 976, FM_BTN_Y, 240, FM_BTN_H, "新建文件夹", true, false);
        } else {
            self.fm_btn(canvas, 736, FM_BTN_Y, 140, FM_BTN_H, "上一页", false, page == 0);
            self.fm_btn(canvas, 896, FM_BTN_Y, 140, FM_BTN_H, "下一页", false, page + 1 >= pages);
            self.fm_btn(canvas, 1056, FM_BTN_Y, 160, FM_BTN_H, "管理", true, false);
        }
    }

    fn render_fm_manage(&mut self, canvas: &mut Canvas, dir: &Path, entries: &[FmEntry], page: usize, selected: &HashSet<String>) {
        self.render_fm_path_bar(canvas, 56, 108, 60, dir);
        // 快捷位置胶囊
        let mut px = 56i32;
        for (label, path) in FM_LOCS.iter() {
            let w = self.fm_text_w(label, FS_BODY) + 44;
            let on = dir.as_os_str() == *path;
            if on {
                canvas.fill_round_rect(px, 180, w, 60, 30, 0);
                self.draw_centered_text(canvas, px, 180, w, 60, label, FS_CONTROL, 255);
            } else {
                canvas.fill_round_rect(px, 180, w, 60, 30, 255);
                canvas.stroke_round_rect(px, 180, w, 60, 30, 2.0, G_BORDER);
                self.draw_centered_text(canvas, px, 180, w, 60, label, FS_CONTROL, G_INK);
            }
            px += w + 14;
        }
        // 已选摘要 + 页码：同一行墨迹中心线对齐
        let sel_size: u64 = entries.iter().filter(|e| selected.contains(&e.path.to_string_lossy().to_string())).map(|e| e.size).sum();
        let pages = ((entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        let summary = format!("已选 {} 项 · {}", selected.len(), fm_size(sel_size));
        let info = format!("第 {} / {} 页 · 共 {} 项", page + 1, pages, entries.len());
        let sum_cy = 256 + 52 / 2;
        self.draw_pair_row(canvas, 56, 860 - 20, sum_cy, &summary, FS_BODY, G_INK,
                           &info, FS_BODY, G_MUTED, 16);
        self.fm_btn(canvas, 860, 256, 120, 52, "清空", false, selected.is_empty());
        self.fm_btn(canvas, 996, 256, 170, 52, "全选", false, false);

        // 列表
        let top = 316i32; let step = 124i32; let row_h = 114i32;
        for i in 0..FM_ROWS {
            let idx = page * FM_ROWS + i;
            if idx >= entries.len() { break; }
            let e = &entries[idx];
            let y = top + i as i32 * step;
            let cy = y + row_h / 2;
            let ps = e.path.to_string_lossy().to_string();
            let sel = selected.contains(&ps);
            if sel {
                canvas.fill_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 238);
                canvas.stroke_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 2.0, G_BORDER);
            } else {
                canvas.fill_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 255);
                canvas.stroke_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 2.0, G_BORDER_SOFT);
            }
            let bx = 80i32;
            if sel {
                canvas.fill_round_rect(bx, cy - 20, 40, 40, 8, 0);
                draw_icon(canvas, Icon::Check, bx + 6, cy - 14, 28, 255);
            } else {
                canvas.fill_round_rect(bx, cy - 20, 40, 40, 8, 255);
                canvas.stroke_round_rect(bx, cy - 20, 40, 40, 8, 2.5, G_BORDER);
            }
            let ibx = 136i32;
            canvas.fill_round_rect(ibx, cy - 24, 48, 48, 10, if e.is_dir { G_SURFACE_ALT } else { 255 });
            canvas.stroke_round_rect(ibx, cy - 24, 48, 48, 10, 2.0, G_BORDER);
            Self::fm_draw_glyph(canvas, ibx + 4, cy - 24 + 2, e.is_dir);
            let tx = ibx + 48 + 20;
            let max_w = (FM_RIGHT - 24 - 170 - tx).max(120);
            let meta = if e.is_dir {
                format!("文件夹 · {} 项 · {}", e.count, fmt_mtime(e.mtime))
            } else {
                format!("{} · {} · {}", e.ext.to_uppercase(), fm_size(e.size), fmt_mtime(e.mtime))
            };
            self.fm_draw_row_text(canvas, tx, y, row_h, max_w, &e.name, FS_BODY, G_INK,
                                  &meta, FS_META, G_MUTED);
            if e.is_dir {
                let right = format!("{} 项", e.count);
                self.ui_draw_text_ink_right(canvas, FM_RIGHT - 52, cy, &right, FS_META, G_MUTED);
            } else if e.is_book {
                let tag = if e.imported { "已导入" } else { "未导入" };
                self.fm_draw_tag(canvas, FM_RIGHT - 52, cy, tag, FS_META, G_INK2, G_BORDER_SOFT);
            }
            draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, cy - 14, 28, G_MUTED);
        }
        // 底栏
        canvas.fill_rect(56, FM_LINE_Y, FM_RIGHT - 56, 2, G_SHADOW);
        self.draw_bottom_back(canvas);
        let n = selected.len();
        self.fm_btn(canvas, 456, FM_BTN_Y, 170, FM_BTN_H, "移动", false, n == 0);
        self.fm_btn(canvas, 636, FM_BTN_Y, 170, FM_BTN_H, "复制", false, n == 0);
        self.fm_btn(canvas, 816, FM_BTN_Y, 170, FM_BTN_H, "重命名", false, n != 1);
        self.fm_btn(canvas, 996, FM_BTN_Y, 220, FM_BTN_H, &format!("删除 ({})", n), true, n == 0);
    }

    fn render_fm_move(&mut self, canvas: &mut Canvas, dest: &Path, dirs: &[FmEntry], page: usize, n_src: usize, copy: bool, _ip: &Option<String>, _port: u16) {
        self.render_fm_path_bar(canvas, 56, 108, 60, dest);
        let Some(st) = self.file_manage.as_ref() else { return };
        let sel_size: u64 = st.move_src.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| if m.is_dir() { 0 } else { m.len() }).sum();
        let lb_sec = self.ui_line_box(FS_META);
        let cy = 190 + lb_sec.height / 2;
        let left = format!("已选 {} 项 · {} · 目标目录 {}", n_src, fm_size(sel_size), dest.display());
        let right = format!("点文件夹进入，底部「{}」确认", if copy { "复制到此" } else { "移到此处" });
        self.draw_pair_row(canvas, 56, FM_RIGHT, cy, &left, FS_META, G_MUTED,
                           &right, FS_META, G_MUTED_SOFT, 16);
        let top = 244i32; let step = 132i32; let row_h = 122i32;
        for i in 0..FM_ROWS {
            let idx = page * FM_ROWS + i;
            if idx >= dirs.len() { break; }
            let e = &dirs[idx];
            let y = top + i as i32 * step;
            let row_cy = y + row_h / 2;
            canvas.fill_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 255);
            canvas.stroke_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 2.0, G_BORDER_SOFT);
            let ibx = FM_MAIN_X + 20;
            canvas.fill_round_rect(ibx, row_cy - 24, 48, 48, 10, G_SURFACE_ALT);
            canvas.stroke_round_rect(ibx, row_cy - 24, 48, 48, 10, 2.0, G_BORDER);
            Self::fm_draw_glyph(canvas, ibx + 4, row_cy - 24 + 2, true);
            let tx = ibx + 48 + 20;
            let max_w = (FM_RIGHT - 24 - 130 - tx).max(120);
            let meta = if e.readonly { "只读 · 不可修改".to_string() } else { format!("{} 项 · {}", e.count, fm_size(dir_size_cached(&e.path, 200))) };
            let (name_cy, nw) = self.fm_draw_row_text(canvas, tx, y, row_h, max_w, &e.name, FS_BODY,
                                                      if e.readonly { G_MUTED } else { G_INK },
                                                      &meta, FS_META, G_MUTED);
            let alias = alias_of(&e.name);
            if !alias.is_empty() {
                let alias_max = (FM_RIGHT - 24 - 130 - (tx + nw + 12)).max(0);
                if alias_max > 32 {
                    let afit = self.ui_fit_text(alias, FS_META, alias_max);
                    self.ui_draw_text_ink(canvas, tx + nw + 12, name_cy, &afit, FS_META, G_MUTED);
                }
            }
            if e.readonly {
                self.fm_draw_tag(canvas, FM_RIGHT - 24, row_cy, "只读", FS_META, G_MUTED, G_BORDER_SOFT);
            } else {
                draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, row_cy - 14, 28, G_MUTED);
            }
        }
        canvas.fill_rect(56, FM_LINE_Y, FM_RIGHT - 56, 2, G_SHADOW);
        let pages = ((dirs.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        let _ = pages;
        let dest_text = format!("目标：{} · 将{} {} 项", dest.display(), if copy { "复制" } else { "移动" }, n_src);
        let dest_fit = self.ui_fit_text(&dest_text, FS_META, FM_RIGHT - 56);
        self.ui_draw_text_ink(canvas, 56, FM_LINE_Y - 18 - lb_sec.height / 2, &dest_fit, FS_META, G_MUTED);
        self.draw_bottom_back(canvas);
        self.fm_btn(canvas, 976, FM_BTN_Y, 240, FM_BTN_H, if copy { "复制到此" } else { "移到此处" }, true, false);
    }

    fn render_fm_confirm(&mut self, canvas: &mut Canvas, paths: &[String]) {
        let lbl = self.fm_confirm_layout(paths.len());
        canvas.fill_round_rect(lbl.x + 8, lbl.y + 8, lbl.w, lbl.h, 16, G_SHADOW);
        canvas.fill_round_rect(lbl.x, lbl.y, lbl.w, lbl.h, 16, 255);
        canvas.stroke_round_rect(lbl.x, lbl.y, lbl.w, lbl.h, 16, 3.0, G_INK);
        let mut total_size = 0u64;
        for p in paths {
            if let Ok(m) = fs::metadata(p) {
                if m.is_dir() { total_size += dir_size_cached(Path::new(p), 400); } else { total_size += m.len(); }
            }
        }
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        let _ = lb_title;
        self.ui_draw_text_baseline(canvas, lbl.x + lbl.pad, lbl.title_base, &format!("删除 {} 个文件？", paths.len()), FS_TITLE, G_INK);
        self.ui_draw_text_baseline(canvas, lbl.x + lbl.pad, lbl.subtitle_base, &format!("共 {} · 删除后无法恢复", fm_size(total_size)), FS_META, G_MUTED);
        canvas.fill_rect(lbl.x + lbl.pad, lbl.div1_y, lbl.w - lbl.pad * 2, 2, G_SUNK);
        for (i, p) in paths.iter().take(3).enumerate() {
            let name = Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or(p);
            let ns = self.ui_fit_text(name, FS_BODY, lbl.w - lbl.pad * 2);
            let base = lbl.item_top + i as i32 * lbl.item_step + lb_body.ascent;
            self.ui_draw_text_baseline(canvas, lbl.x + lbl.pad, base, &ns, FS_BODY, G_INK);
        }
        if let Some(base) = lbl.more_base {
            self.ui_draw_text_baseline(canvas, lbl.x + lbl.pad, base, &format!("等 {} 项", paths.len()), FS_META, G_MUTED);
        }
        canvas.fill_rect(lbl.x + lbl.pad, lbl.div2_y, lbl.w - lbl.pad * 2, 2, G_SUNK);
        for (i, line) in lbl.note_lines.iter().enumerate() {
            let base = lbl.note_top + i as i32 * lbl.note_step + lb_sec.ascent;
            self.ui_draw_text_baseline(canvas, lbl.x + lbl.pad, base, line, FS_META, G_MUTED_SOFT);
        }
        self.fm_btn(canvas, lbl.cancel_x, lbl.btn_y, 220, lbl.btn_h, "取消", false, false);
        self.fm_btn(canvas, lbl.delete_x, lbl.btn_y, 220, lbl.btn_h, "删除", true, false);
    }
}
