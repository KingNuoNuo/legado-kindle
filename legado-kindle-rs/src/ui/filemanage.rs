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

fn fm_size(bytes: u64) -> String {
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

fn stat_us() -> (u64, u64, u64) {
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

impl App {
    fn fm_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8) -> i32 {
        if s.is_empty() { return 0; }
        if self.ui_font.supports_all(s) {
            let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_font.draw_text(canvas, x, y, s, raw, color);
            self.ui_font.text_width(s, raw) as i32
        } else {
            let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_draw_text(canvas, x, y, s, raw, color);
            self.ui_text_width(s, raw) as i32
        }
    }

    fn fm_text_w(&mut self, s: &str, size: u32) -> i32 {
        if self.ui_font.supports_all(s) {
            let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_font.text_width(s, raw) as i32
        } else {
            let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_text_width(s, raw) as i32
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
        let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
        self.ui_draw_text(canvas, x, y, s, raw, color);
        self.ui_text_width(s, raw) as i32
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
        let raw = ((size as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
        self.ui_text_width(s, raw) as i32
    }

    // ======================= 状态操作 =======================

    pub(super) fn open_file_manage(&mut self, back: Screen) {
        self.open_file_manage_at(back, PathBuf::from("/mnt/us/books"));
    }

    pub(super) fn open_file_manage_at(&mut self, back: Screen, dir: PathBuf) {
        self.file_manage_back = back;
        let mut st = FileManageState::new(if dir.is_dir() { dir } else { PathBuf::from(FM_ROOT) });
        compute_storage(&mut st);
        self.file_manage = Some(st);
        self.reload_file_manage();
        self.message.clear();
        self.screen = Screen::FileManage;
        self.flash = true;
    }

    pub(super) fn reload_file_manage(&mut self) {
        let imported: HashSet<String> = self.books.iter().map(|b| b.source_path.clone()).collect();
        let Some(st) = self.file_manage.as_mut() else { return };
        let (entries, err) = load_entries(&st.dir, st.sort, st.asc, &imported, false);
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
        if let Some(st) = self.file_manage.as_mut() { compute_storage(st); }
        self.reload_file_manage();
        self.flash = true;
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
            st.page = st.page;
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
        if let Some(st) = self.file_manage.as_mut() {
            st.move_mode = false;
            st.manage = false;
            st.selected.clear();
            st.move_src.clear();
        }
        compute_storage(self.file_manage.as_mut().unwrap());
        self.reload_file_manage();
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
        let Some(st) = self.file_manage.as_mut() else { return };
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
        let before = self.books.len();
        self.books.retain(|b| !removed.contains(&b.source_path));
        if self.books.len() != before { self.store.save_library(&self.books); }
        if let Some(st) = self.file_manage.as_mut() {
            st.manage = false;
            st.selected.clear();
        }
        if let Some(st) = self.file_manage.as_mut() { compute_storage(st); }
        self.reload_file_manage();
        self.message = if fail == 0 { format!("完成：已删除 {} 项", ok) } else { format!("完成：删除 {} 项，失败 {} 项", ok, fail) };
        self.flash = true;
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
            if y >= 1008 && y < 1084 {
                if x >= 572 && x < 792 { self.fm_exit_confirm(); return; }
                if x >= 812 && x < 1032 {
                    let _ = paths;
                    self.fm_execute_delete();
                    return;
                }
            }
            return;
        }
        let manage = st.manage;
        let move_mode = st.move_mode;
        let dir = st.dir.clone();
        let move_dest = st.move_dest.clone();
        let entries = st.entries.clone();
        let move_entries = st.move_entries.clone();
        let page = if move_mode { st.move_page } else { st.page };
        let selected = st.selected.clone();
        let move_copy = st.move_copy;
        let move_src_n = st.move_src.len();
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
                    self.lib_files = Some(self.store.scan_books_dir());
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
        // 浏览/管理态左侧栏
        if !move_mode && !manage {
            if x >= FM_SIDE_X && x <= FM_SIDE_X + FM_SIDE_W && y >= 372 && y < 372 + 7 * 74 {
                let i = ((y - 372) / 74) as usize;
                let ry = 372 + i as i32 * 74;
                if i < 7 && y < ry + 68 {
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
                let w = self.fm_text_w(label, FS_MENU ) + 44;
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
            let raw = ((FS_MENU as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, raw, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, if disabled { G_SURFACE_ALT } else { G_BORDER });
            let raw = ((FS_MENU as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, raw, if disabled { G_BORDER_SOFT } else { G_INK });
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
        self.ui_font.draw_text(canvas, 56, 20, title, FS_ITEM, G_INK);
        if move_mode {
            self.fm_btn(canvas, 1096, 16, 120, 60, "取消", false, false);
        } else if manage {
            self.fm_btn(canvas, 1096, 16, 120, 60, "完成", true, false);
        } else {
            self.fm_text_right(canvas, FM_RIGHT, 26, &format!("可用 {}", fm_size(avail)), FS_MENU, G_MUTED);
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
        // 上级按钮
        self.fm_btn(canvas, x0, y, 128, h, "上级", false, false);
        // 路径
        let full = dir.display().to_string();
        let shown = if full.len() > 38 { format!("...{}", &full[full.len() - 35..]) } else { full };
        let ps = self.fm_fit(&shown, FS_MENU, 1116 - (x0 + 144) - 12);
        self.fm_name(canvas, x0 + 144, y + (h - 28) / 2, &ps, FS_MENU, G_INK);
        self.fm_btn(canvas, 1116, y, 100, h, "刷新", false, false);
    }

    fn render_fm_browse(&mut self, canvas: &mut Canvas, dir: &Path, entries: &[FmEntry], page: usize, sort: FmSort, asc: bool,
                        selected: &HashSet<String>, error: &str, total: u64, used: u64, avail: u64, loc_counts: &[String; 7], ip: &Option<String>, port: u16) {
        // ---------- 左栏 ----------
        canvas.fill_round_rect(FM_SIDE_X, 112, FM_SIDE_W, 1448, 16, G_SURFACE_ALT);
        let sx = FM_SIDE_X + 24;
        let sw = FM_SIDE_W - 48;
        self.fm_text(canvas, sx, 140, "存储空间", FS_AUX, G_MUTED);
        self.fm_text(canvas, sx, 172, &format!("已用 {}", fm_size(used)), FS_DIALOG, G_INK);
        self.fm_text(canvas, sx, 224, &format!("共 {} · 可用 {}", fm_size(total), fm_size(avail)), FS_AUX, G_MUTED);
        canvas.fill_round_rect(sx, 258, sw, 14, 7, G_SUNK);
        let pct = if total > 0 { (used as f64 / total as f64 * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
        let fw = ((sw as f64 * used as f64 / total.max(1) as f64).round() as i32).clamp(0, sw);
        if fw > 0 { canvas.fill_round_rect(sx, 258, fw, 14, 7, G_INK); }
        self.fm_text_right(canvas, FM_SIDE_X + FM_SIDE_W - 24, 282, &format!("已用 {}%", pct), FS_AUX, G_MUTED);
        canvas.fill_rect(sx, 316, sw, 2, G_SHADOW);
        self.fm_text(canvas, sx, 338, "位置", FS_AUX, G_MUTED);
        for (i, (label, path)) in FM_LOCS.iter().enumerate() {
            let y = 372 + i as i32 * 74;
            let on = dir.as_os_str() == *path;
            if on {
                canvas.fill_round_rect(sx, y, sw, 68, 12, 0);
                self.fm_text(canvas, sx + 18, y + 22, label, FS_MENU, 255);
                self.fm_text_right(canvas, sx + sw - 18, y + 24, &loc_counts[i], FS_AUX, 207);
            } else {
                self.fm_text(canvas, sx + 18, y + 22, label, FS_MENU, G_INK);
                self.fm_text_right(canvas, sx + sw - 18, y + 24, &loc_counts[i], FS_AUX, 119);
            }
        }
        canvas.fill_rect(sx, 900, sw, 2, G_SHADOW);
        // 手机传书（贴近左栏底部）
        let py = 1360i32;
        canvas.fill_rect(sx, py, sw, 2, G_SHADOW);
        self.fm_text(canvas, sx, py + 20, "手机传书", FS_AUX, G_INK);
        self.fm_text(canvas, sx, py + 52, "同一 WiFi · 浏览器打开", FS_AUX, G_MUTED);
        if let Some(addr) = ip {
            self.fm_name(canvas, sx, py + 84, &format!("{}:{}", addr, port), FS_AUX, G_INK);
        } else {
            self.fm_text(canvas, sx, py + 84, "请先在设置中连接 WiFi", FS_AUX, G_MUTED);
        }

        // ---------- 右栏 ----------
        self.render_fm_path_bar(canvas, FM_MAIN_X, 112, 64, dir);
        let n_dirs = entries.iter().filter(|e| e.is_dir).count();
        let n_files = entries.len().saturating_sub(n_dirs);
        self.fm_text(canvas, FM_MAIN_X, 194, &format!("{} 项 · {} 文件夹 · {} 文件", entries.len(), n_dirs, n_files), FS_AUX, G_MUTED);
        let sort_name = match sort { FmSort::Name => "名称", FmSort::Time => "时间", FmSort::Size => "大小" };
        let sort_label = format!("{} {}", sort_name, if asc { "↑" } else { "↓" });
        self.fm_text_right(canvas, FM_RIGHT, 194, &sort_label, FS_AUX, G_MUTED);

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
            self.fm_text_center(canvas, cx, 560, t, FS_HERO, G_INK);
            if !sub1.is_empty() { self.fm_text_center(canvas, cx, 646, &sub1, FS_MENU, G_MUTED); }
            if !sub2.is_empty() { self.fm_text_center(canvas, cx, 686, &sub2, FS_MENU, G_MUTED); }
            self.fm_btn(canvas, cx - 210, 780, 220, 80, "刷新", false, false);
            self.fm_btn(canvas, cx + 30, 780, 220, 80, "上级目录", false, false);
        } else {
            let top = 244i32; let step = 132i32; let row_h = 122i32;
            for i in 0..FM_ROWS {
                let idx = page * FM_ROWS + i;
                if idx >= entries.len() { break; }
                let e = &entries[idx];
                let y = top + i as i32 * step;
                canvas.fill_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 255);
                canvas.stroke_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 2.0, G_BORDER_SOFT);
                let ibx = FM_MAIN_X + 20;
                canvas.fill_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, if e.is_dir { G_SURFACE_ALT } else { 255 });
                canvas.stroke_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, 2.0, G_BORDER);
                Self::fm_draw_glyph(canvas, ibx + 4, y + (row_h - 48) / 2 + 2, e.is_dir);
                let tx = ibx + 48 + 20;
                let right_reserve = 190i32;
                let max_w = FM_RIGHT - 24 - right_reserve - tx;
                let name = self.fm_fit(&e.name, FS_MENU, max_w);
                self.fm_name(canvas, tx, y + 24, &name, FS_MENU, if e.readonly { G_MUTED } else { G_INK });
                let meta = if e.is_dir {
                    if e.readonly { "只读 · 不可修改".to_string() }
                    else { format!("文件夹 · {} 项 · {}", e.count, fmt_mtime(e.mtime)) }
                } else {
                    format!("{} · {} · {}", e.ext.to_uppercase(), fm_size(e.size), fmt_mtime(e.mtime))
                };
                let meta_s = self.fm_fit(&meta, FS_AUX, FM_RIGHT - 24 - right_reserve - tx);
                self.fm_name(canvas, tx, y + 72, &meta_s, FS_AUX, G_MUTED);
                if e.is_dir {
                    let right = if e.readonly { "只读".to_string() } else { format!("{} 项", e.count) };
                    self.fm_text_right(canvas, FM_RIGHT - 52, y + 44, &right, FS_AUX, G_MUTED);
                } else if e.is_book {
                    let tag = if e.imported { "已导入" } else { "未导入" };
                    let tw = self.fm_text_w(tag, FS_MICRO ) + 28;
                    let bx = FM_RIGHT - 52 - tw;
                    canvas.fill_round_rect(bx, y + 40, tw, 38, 19, 255);
                    canvas.stroke_round_rect(bx, y + 40, tw, 38, 19, 2.0, G_BORDER_SOFT);
                    self.fm_text_center(canvas, bx + tw / 2, y + 51, tag, FS_MICRO, G_INK2);
                }
                draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, y + (row_h - 28) / 2, 28, G_MUTED);
            }
        }
        let _ = selected;

        // 底栏
        canvas.fill_rect(FM_MAIN_X, FM_LINE_Y, FM_MAIN_W, 2, G_SHADOW);
        let pages = ((entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        let info = format!("第 {} / {} 页 · 共 {} 项", page + 1, pages, entries.len());
        self.draw_bottom_back(canvas);
        // 页码放到「返回」与右侧按钮之间的空白区，避免压到列表最后一行
        let right_start = if entries.is_empty() { 976 } else { 736 };
        let iw = self.fm_text_w(&info, FS_MENU );
        let cx = (316 + right_start) / 2;
        self.fm_text(canvas, cx - iw / 2, FM_BTN_Y + (FM_BTN_H - 24) / 2, &info, FS_MENU, G_MUTED);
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
            let w = self.fm_text_w(label, FS_MENU ) + 44;
            let on = dir.as_os_str() == *path;
            if on {
                canvas.fill_round_rect(px, 180, w, 60, 30, 0);
                let raw = ((FS_MENU as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
                self.ui_font.draw_text_box_centered(canvas, px, 180, w, 60, label, raw, 255);
            } else {
                canvas.fill_round_rect(px, 180, w, 60, 30, 255);
                canvas.stroke_round_rect(px, 180, w, 60, 30, 2.0, G_BORDER);
                let raw = ((FS_MENU as f32) / crate::typography::STANDARD_SCALE).round().max(1.0) as u32;
                self.ui_font.draw_text_box_centered(canvas, px, 180, w, 60, label, raw, G_INK);
            }
            px += w + 14;
        }
        // 已选摘要
        let sel_size: u64 = entries.iter().filter(|e| selected.contains(&e.path.to_string_lossy().to_string())).map(|e| e.size).sum();
        self.fm_text(canvas, 56, 262, &format!("已选 {} 项 · {}", selected.len(), fm_size(sel_size)), FS_MENU, G_INK);
        self.fm_btn(canvas, 860, 256, 120, 52, "清空", false, selected.is_empty());
        self.fm_btn(canvas, 996, 256, 170, 52, "全选本页", false, false);

        // 列表
        let top = 316i32; let step = 124i32; let row_h = 114i32;
        for i in 0..FM_ROWS {
            let idx = page * FM_ROWS + i;
            if idx >= entries.len() { break; }
            let e = &entries[idx];
            let y = top + i as i32 * step;
            let ps = e.path.to_string_lossy().to_string();
            let sel = selected.contains(&ps);
            if sel {
                canvas.fill_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 238);
                canvas.stroke_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 2.0, G_BORDER);
            } else {
                canvas.fill_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 255);
                canvas.stroke_round_rect(56, y, FM_RIGHT - 56, row_h, 12, 2.0, G_BORDER_SOFT);
            }
            let bx = 80i32; let by = y + (row_h - 40) / 2;
            if sel {
                canvas.fill_round_rect(bx, by, 40, 40, 8, 0);
                draw_icon(canvas, Icon::Check, bx + 6, by + 6, 28, 255);
            } else {
                canvas.fill_round_rect(bx, by, 40, 40, 8, 255);
                canvas.stroke_round_rect(bx, by, 40, 40, 8, 2.5, G_BORDER);
            }
            let ibx = 136i32;
            canvas.fill_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, if e.is_dir { G_SURFACE_ALT } else { 255 });
            canvas.stroke_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, 2.0, G_BORDER);
            Self::fm_draw_glyph(canvas, ibx + 4, y + (row_h - 48) / 2 + 2, e.is_dir);
            let tx = ibx + 48 + 20;
            let max_w = FM_RIGHT - 24 - 170 - tx;
            let name_s = self.fm_fit(&e.name, FS_MENU, max_w);
            self.fm_name(canvas, tx, y + 20, &name_s, FS_MENU, G_INK);
            let meta = if e.is_dir {
                format!("文件夹 · {} 项 · {}", e.count, fmt_mtime(e.mtime))
            } else {
                format!("{} · {} · {}", e.ext.to_uppercase(), fm_size(e.size), fmt_mtime(e.mtime))
            };
            let meta_s = self.fm_fit(&meta, FS_AUX, max_w);
            self.fm_name(canvas, tx, y + 66, &meta_s, FS_AUX, G_MUTED);
            if e.is_dir {
                self.fm_text_right(canvas, FM_RIGHT - 52, y + 40, &format!("{} 项", e.count), FS_AUX, G_MUTED);
            } else if e.is_book {
                let tag = if e.imported { "已导入" } else { "未导入" };
                let tw = self.fm_text_w(tag, FS_MICRO ) + 28;
                let tbx = FM_RIGHT - 52 - tw;
                canvas.fill_round_rect(tbx, y + 38, tw, 38, 19, 255);
                canvas.stroke_round_rect(tbx, y + 38, tw, 38, 19, 2.0, G_BORDER_SOFT);
                self.fm_text_center(canvas, tbx + tw / 2, y + 49, tag, FS_MICRO, G_INK2);
            }
            draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, y + (row_h - 28) / 2, 28, G_MUTED);
        }
        // 底栏
        canvas.fill_rect(56, FM_LINE_Y, FM_RIGHT - 56, 2, G_SHADOW);
        let pages = ((entries.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        // 页码放到已选摘要行右侧（清空按钮左边），避免压到列表最后一行
        let info = format!("第 {} / {} 页 · 共 {} 项", page + 1, pages, entries.len());
        let iw = self.fm_text_w(&info, FS_AUX );
        self.fm_text(canvas, 860 - 20 - iw, 268, &info, FS_AUX, G_MUTED);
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
        self.fm_text(canvas, 56, 190, &format!("已选 {} 项 · {} · 目标目录 {}", n_src, fm_size(sel_size), dest.display()), FS_AUX, G_MUTED);
        self.fm_text_right(canvas, FM_RIGHT, 190, &format!("点文件夹进入，底部「{}」确认", if copy { "复制到此" } else { "移到此处" }), FS_AUX, G_MUTED_SOFT);
        let top = 244i32; let step = 132i32; let row_h = 122i32;
        for i in 0..FM_ROWS {
            let idx = page * FM_ROWS + i;
            if idx >= dirs.len() { break; }
            let e = &dirs[idx];
            let y = top + i as i32 * step;
            canvas.fill_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 255);
            canvas.stroke_round_rect(FM_MAIN_X, y, FM_MAIN_W, row_h, 12, 2.0, G_BORDER_SOFT);
            let ibx = FM_MAIN_X + 20;
            canvas.fill_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, G_SURFACE_ALT);
            canvas.stroke_round_rect(ibx, y + (row_h - 48) / 2, 48, 48, 10, 2.0, G_BORDER);
            Self::fm_draw_glyph(canvas, ibx + 4, y + (row_h - 48) / 2 + 2, true);
            let tx = ibx + 48 + 20;
            let name = self.fm_fit(&e.name, FS_MENU, 380);
            let nw = self.fm_name(canvas, tx, y + 24, &name, FS_MENU, if e.readonly { G_MUTED } else { G_INK });
            let alias = alias_of(&e.name);
            if !alias.is_empty() {
                self.fm_text(canvas, tx + nw + 14, y + 30, alias, FS_AUX, G_MUTED);
            }
            let meta = if e.readonly { "只读 · 不可修改".to_string() } else { format!("{} 项 · {}", e.count, fm_size(dir_size_bounded(&e.path, &mut 200usize))) };
            let meta_s = self.fm_fit(&meta, FS_AUX, FM_RIGHT - 24 - 130 - tx);
            self.fm_name(canvas, tx, y + 72, &meta_s, FS_AUX, G_MUTED);
            if e.readonly {
                let tw = self.fm_text_w("只读", FS_MICRO ) + 24;
                let bx = FM_RIGHT - 24 - tw;
                canvas.fill_round_rect(bx, y + 42, tw, 34, 17, 255);
                canvas.stroke_round_rect(bx, y + 42, tw, 34, 17, 2.0, G_BORDER_SOFT);
                self.fm_text_center(canvas, bx + tw / 2, y + 51, "只读", FS_MICRO, G_MUTED);
            } else {
                draw_icon(canvas, Icon::ChevronRight, FM_RIGHT - 40, y + (row_h - 28) / 2, 28, G_MUTED);
            }
        }
        canvas.fill_rect(56, FM_LINE_Y, FM_RIGHT - 56, 2, G_SHADOW);
        let pages = ((dirs.len() + FM_ROWS - 1) / FM_ROWS).max(1);
        self.fm_text(canvas, 56, FM_LINE_Y - 34, &format!("目标：{} · 将{} {} 项", dest.display(), if copy { "复制" } else { "移动" }, n_src), FS_MENU, G_MUTED);
        let _ = pages;
        self.draw_bottom_back(canvas);
        self.fm_btn(canvas, 976, FM_BTN_Y, 240, FM_BTN_H, if copy { "复制到此" } else { "移到此处" }, true, false);
    }

    fn render_fm_confirm(&mut self, canvas: &mut Canvas, paths: &[String]) {
        let x = 196; let y = 568; let w = 880; let h = 560;
        canvas.fill_round_rect(x + 8, y + 8, w, h, 16, G_SHADOW);
        canvas.fill_round_rect(x, y, w, h, 16, 255);
        canvas.stroke_round_rect(x, y, w, h, 16, 3.0, G_INK);
        let mut total_size = 0u64;
        for p in paths {
            if let Ok(m) = fs::metadata(p) {
                if m.is_dir() { total_size += dir_size_bounded(Path::new(p), &mut 400usize); } else { total_size += m.len(); }
            }
        }
        self.fm_text(canvas, x + 44, y + 36, &format!("删除 {} 个文件？", paths.len()), FS_SECTION, G_INK);
        self.fm_text(canvas, x + 44, y + 104, &format!("共 {} · 删除后无法恢复", fm_size(total_size)), FS_AUX, G_MUTED);
        canvas.fill_rect(x + 44, y + 152, w - 88, 2, G_SUNK);
        for (i, p) in paths.iter().take(3).enumerate() {
            let name = Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or(p);
            let ns = self.fm_fit(name, FS_MENU, w - 88);
            self.fm_name(canvas, x + 44, y + 180 + i as i32 * 38, &ns, FS_MENU, G_INK);
        }
        if paths.len() > 3 {
            self.fm_text(canvas, x + 44, y + 180 + 3 * 38, &format!("等 {} 项", paths.len()), FS_AUX, G_MUTED);
        }
        canvas.fill_rect(x + 44, y + 330, w - 88, 2, G_SUNK);
        self.fm_text(canvas, x + 44, y + 352, "已导入书架的书仍保留在书架，仅移除原文件。", FS_AUX, G_MUTED_SOFT);
        self.fm_text(canvas, x + 44, y + 388, "若需连书架一起移除，请先在书库页「移出书架」。", FS_AUX, G_MUTED_SOFT);
        self.fm_btn(canvas, 572, 1008, 220, 76, "取消", false, false);
        self.fm_btn(canvas, 812, 1008, 220, 76, "删除", true, false);
    }
}
