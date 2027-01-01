use super::*;
use std::path::{Path, PathBuf};

/// 文件选择器根目录：浏览范围限制在用户可见分区内
pub const PICK_ROOT: &str = "/mnt/us";
const PICK_PATH_Y: i32 = 104;
const PICK_PATH_H: i32 = 64;
const PICK_LIST_TOP: i32 = 188;
const PICK_ROW_STEP: i32 = 100;
const PICK_ROW_H: i32 = 88;
const PICK_ROWS: usize = 13;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    Replace,
    Highlight,
    Dict,
    LocalDict,
    TxtToc,
    Source,
    Book,
}

impl PickKind {
    /// 规则/词典导入只接受具体文件，不再整目录导入
    /// 书源与本地词典支持「导入当前目录」批量导入（Kindle 自带字典目录里常有多部词典）
    fn single_file_only(self) -> bool { !matches!(self, PickKind::Source | PickKind::LocalDict) }
}

impl PickKind {
    fn title(self) -> &'static str {
        match self {
            PickKind::Replace => "选择替换净化规则",
            PickKind::Highlight => "选择高亮规则",
            PickKind::Dict => "选择字典规则文件",
            PickKind::LocalDict => "选择本地词典文件",
            PickKind::TxtToc => "选择 TXT 目录规则文件",
            PickKind::Source => "选择书源文件",
            PickKind::Book => "选择要导入的书籍",
        }
    }

    fn exts(self) -> &'static [&'static str] {
        match self {
            PickKind::Source => &["json", "txt"],
            PickKind::LocalDict => &["mobi", "azw", "azw3", "prc", "json", "txt", "tsv"],
            PickKind::Book => &["txt", "epub", "html", "htm", "xhtml", "mobi", "azw", "azw3", "prc", "pdf"],
            _ => &["json"],
        }
    }

    fn hint(self) -> &'static str {
        match self {
            PickKind::Source => "支持扩展名：.json / .txt",
            PickKind::LocalDict => "支持 Kindle 自带/自制字典 .mobi / .azw / .azw3 / .prc（默认打开 /mnt/us/documents/dictionaries），以及 .json / .txt / .tsv 词表",
            PickKind::Book => "支持 TXT / EPUB / HTML / MOBI / AZW3 / PDF",
            _ => "支持扩展名：.json",
        }
    }

    fn default_dir(self) -> &'static str {
        match self {
            PickKind::Source => "/mnt/us/legado-kindle/import/booksources",
            PickKind::LocalDict => {
                // 优先 Kindle 自带字典目录（自带字典为 .azw/.mobi），没有该目录时退回导入目录
                if std::path::Path::new("/mnt/us/documents/dictionaries").is_dir() { "/mnt/us/documents/dictionaries" }
                else { "/mnt/us/legado-kindle/import/dicts" }
            }
            PickKind::Book => "/mnt/us",
            _ => "/mnt/us/legado-kindle/import/replaces",
        }
    }
}

#[derive(Clone)]
pub struct PickEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

pub struct FilePickerState {
    pub kind: PickKind,
    pub dir: PathBuf,
    pub entries: Vec<PickEntry>,
    pub page: usize,
    pub back: Screen,
    pub error: String,
}

impl App {
    pub(super) fn open_file_picker(&mut self, kind: PickKind, back: Screen) {
        let def = PathBuf::from(kind.default_dir());
        let root = PathBuf::from(PICK_ROOT);
        let dir = if def.is_dir() { def } else if root.is_dir() { root } else { def };
        self.file_picker = Some(FilePickerState {
            kind,
            dir,
            entries: Vec::new(),
            page: 0,
            back,
            error: String::new(),
        });
        self.reload_file_picker();
        self.screen = Screen::FilePicker;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn reload_file_picker(&mut self) {
        self.with_busy("正在读取目录", "请稍候…", |me| {
        let Some(st) = me.file_picker.as_mut() else { return };
        let exts = st.kind.exts();
        let mut dirs: Vec<PickEntry> = Vec::new();
        let mut files: Vec<PickEntry> = Vec::new();
        let mut err = String::new();
        match fs::read_dir(&st.dir) {
            Ok(rd) => {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') { continue; }
                    let path = ent.path();
                    let meta = match ent.metadata() { Ok(m) => m, Err(_) => continue };
                    if meta.is_dir() {
                        dirs.push(PickEntry { name, path, is_dir: true, size: 0 });
                    } else if meta.is_file() {
                        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                        if exts.iter().any(|e| *e == ext) {
                            files.push(PickEntry { name, path, is_dir: false, size: meta.len() });
                        }
                    }
                }
            }
            Err(e) => err = format!("无法读取目录：{}", e),
        }
        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        dirs.extend(files);
        st.entries = dirs;
        st.page = 0;
        st.error = err;
        });
    }

    fn picker_goto(&mut self, dir: PathBuf) {
        if !dir.starts_with(PICK_ROOT) || !dir.is_dir() { return; }
        let Some(st) = self.file_picker.as_mut() else { return };
        st.dir = dir;
        st.error.clear();
        self.reload_file_picker();
        self.message.clear();
        self.flash = true;
    }

    fn picker_up(&mut self) {
        let Some(cur) = self.file_picker.as_ref().map(|st| st.dir.clone()) else { return };
        let Some(parent) = cur.parent() else { return };
        if !parent.starts_with(PICK_ROOT) { return; }
        let p = parent.to_path_buf();
        self.picker_goto(p);
    }

    fn picker_close(&mut self) {
        let Some(back) = self.file_picker.as_ref().map(|st| st.back) else { return };
        self.file_picker = None;
        self.screen = back;
        self.message.clear();
        self.flash = true;
    }

    /// 把选中的文件交给对应导入逻辑；书源成功解析后进入导入预览页
    fn picker_import(&mut self, files: Vec<PathBuf>) {
        let Some((kind, back)) = self.file_picker.as_ref().map(|st| (st.kind, st.back)) else { return };
        if files.is_empty() {
            self.message = "当前目录没有可导入的文件".to_string();
            if let Some(st) = self.file_picker.as_mut() { st.error = "当前目录没有可导入的文件".to_string(); }
            self.flash = true;
            return;
        }
        match kind {
            PickKind::Replace => self.with_busy("正在导入净化规则", "正在解析规则文件，请稍候…", |me| me.import_replace_files(&files)),
            PickKind::Highlight => self.with_busy("正在导入高亮规则", "正在解析规则文件，请稍候…", |me| me.import_highlight_files(&files)),
            PickKind::Dict => self.with_busy("正在导入字典规则", "正在解析规则文件，请稍候…", |me| me.import_dict_files(&files)),
            PickKind::LocalDict => self.with_busy("正在导入本地词典", "正在解析词典文件，请稍候…", |me| me.import_local_dict_files(&files)),
            PickKind::TxtToc => self.with_busy("正在导入目录规则", "正在解析规则文件，请稍候…", |me| me.import_txt_toc_files(&files)),
            PickKind::Source => {
                if self.import_source_files(&files) {
                    self.file_picker = None;
                    self.flash = true;
                }
                return;
            }
            PickKind::Book => {
                self.file_picker = None;
                self.screen = back;
                self.start_import_paths(files, false);
                self.flash = true;
                return;
            }
        }
        self.file_picker = None;
        self.screen = back;
        self.flash = true;
    }

    fn draw_pick_glyph(canvas: &mut Canvas, x: i32, y: i32, is_dir: bool) {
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

    pub(super) fn render_file_picker(&mut self, canvas: &mut Canvas) {
        let (kind, dir, entries, page, error) = match self.file_picker.as_ref() {
            Some(st) => (st.kind, st.dir.clone(), st.entries.clone(), st.page, st.error.clone()),
            None => return,
        };
        let total = entries.len();
        let pages = ((total + PICK_ROWS - 1) / PICK_ROWS).max(1);
        let page = page.min(pages - 1);
        let info = format!("第 {} / {} 页 · {} 项", page + 1, pages, total);
        self.render_header_with_info_size(canvas, kind.title(), &info, FS_BODY);
        // 路径栏 + 根目录 / 上级
        canvas.fill_rect(56, PICK_PATH_Y, SCREEN_W as i32 - 112, PICK_PATH_H, G_SURFACE_ALT);
        canvas.frame_rect(56, PICK_PATH_Y, SCREEN_W as i32 - 112, PICK_PATH_H, 2, G_BORDER_SOFT);
        let path_str = dir.display().to_string();
        let path_fit = self.ui_fit_text(&path_str, FS_BODY, 776);
        self.ui_draw_text_ink(canvas, 80, PICK_PATH_Y + PICK_PATH_H / 2, &path_fit, FS_BODY, G_INK);
        self.draw_button(canvas, 880, PICK_PATH_Y, 160, PICK_PATH_H, "根目录", FS_CONTROL, false);
        let at_root = dir.as_path() == Path::new(PICK_ROOT);
        self.draw_button(canvas, 1056, PICK_PATH_Y, 160, PICK_PATH_H, "上级", FS_CONTROL, at_root);
        // 文件/目录列表
        if total == 0 {
            let (title, sub) = if error.is_empty() {
                ("此目录没有可导入的文件".to_string(), format!("点「上级」或「根目录」切换目录\n{}", kind.hint()))
            } else {
                ("无法读取目录".to_string(), error.clone())
            };
            self.draw_empty_state(canvas, 56, 204, SCREEN_W as i32 - 112, 1240, &title, &sub, G_MUTED, G_MUTED_SOFT);
        } else {
            for i in 0..PICK_ROWS {
                let idx = page * PICK_ROWS + i;
                if idx >= total { break; }
                let e = &entries[idx];
                let y = PICK_LIST_TOP + i as i32 * PICK_ROW_STEP;
                draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, PICK_ROW_H, G_BORDER_SOFT, 2.0);
                Self::draw_pick_glyph(canvas, 84, y + 20, e.is_dir);
                let name_max = (SCREEN_W as i32 - 56 - 28 - 152 - 180).max(120);
                let name_fit = self.ui_fit_text(&e.name, FS_ITEM_TITLE, name_max);
                self.ui_draw_text_ink(canvas, 152, y + PICK_ROW_H / 2, &name_fit, FS_ITEM_TITLE, G_INK);
                let meta = if e.is_dir { "目录".to_string() } else { human_size(e.size) };
                let mw = self.ui_text_width(&meta, FS_META) as i32;
                self.ui_draw_text_ink(canvas, SCREEN_W as i32 - 56 - 28 - mw, y + PICK_ROW_H / 2, &meta, FS_META, G_MUTED);
            }
        }
        let nfiles = entries.iter().filter(|e| !e.is_dir).count();
        if !self.message.is_empty() {
            let m = truncate(&self.message, 54);
            self.ui_draw_text_centered(canvas, 56, 1520, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        } else if nfiles > 0 {
            let hint = if kind == PickKind::Book {
                format!("当前目录有 {} 个可导入书籍，点击具体文件导入", nfiles)
            } else if kind.single_file_only() {
                format!("当前目录有 {} 个文件，点击具体的规则/词典文件导入", nfiles)
            } else {
                format!("当前目录有 {} 个可导入文件，点文件单独导入或导入全部", nfiles)
            };
            self.ui_draw_text_centered(canvas, 56, 1520, SCREEN_W as i32 - 112, 40, &hint, FS_META, G_MUTED);
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        self.draw_button(canvas, 56, py, 260, bh, "返回", FS_CONTROL, false);
        if !kind.single_file_only() {
            let imp_label = if nfiles > 0 { format!("导入当前目录 ({})", nfiles) } else { "导入当前目录".to_string() };
            self.draw_button(canvas, 380, py, 336, bh, &imp_label, FS_CONTROL, nfiles > 0);
        }
        // 上一页 / 下一页靠右（与规则/替换页底部栏一致）
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_CONTROL, false);
    }

    pub(super) fn tap_file_picker(&mut self, x: i32, y: i32) {
        let Some((entries, page)) = self.file_picker.as_ref().map(|st| (st.entries.clone(), st.page)) else { return };
        // 路径栏按钮
        if y >= PICK_PATH_Y && y < PICK_PATH_Y + PICK_PATH_H {
            if x >= 880 && x < 1040 { self.picker_goto(PathBuf::from(PICK_ROOT)); }
            else if x >= 1056 && x < 1216 { self.picker_up(); }
            return;
        }
        let total = entries.len();
        let pages = ((total + PICK_ROWS - 1) / PICK_ROWS).max(1);
        let page = page.min(pages - 1);
        // 列表项：点目录进入，点文件导入
        if y >= PICK_LIST_TOP && y < PICK_LIST_TOP + PICK_ROWS as i32 * PICK_ROW_STEP && x >= 56 && x < SCREEN_W as i32 - 56 {
            let i = ((y - PICK_LIST_TOP) / PICK_ROW_STEP) as usize;
            let ry = PICK_LIST_TOP + i as i32 * PICK_ROW_STEP;
            if i < PICK_ROWS && y < ry + PICK_ROW_H {
                let idx = page * PICK_ROWS + i;
                if let Some(e) = entries.get(idx) {
                    if e.is_dir { self.picker_goto(e.path.clone()); }
                    else { self.picker_import(vec![e.path.clone()]); }
                }
            }
            return;
        }
        // 底部操作栏
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 {
                self.picker_close();
            } else if x >= 380 && x < 716 {
                let single_only = self.file_picker.as_ref().map(|st| st.kind.single_file_only()).unwrap_or(false);
                if !single_only {
                    let files: Vec<PathBuf> = entries.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
                    self.picker_import(files);
                }
            } else if x >= 800 && x < 1000 {
                if page > 0 {
                    if let Some(st) = self.file_picker.as_mut() { st.page = page - 1; }
                    self.flash = true;
                }
            } else if x >= 1016 && x < 1216 {
                if page + 1 < pages {
                    if let Some(st) = self.file_picker.as_mut() { st.page = page + 1; }
                    self.flash = true;
                }
            }
        }
    }
}
