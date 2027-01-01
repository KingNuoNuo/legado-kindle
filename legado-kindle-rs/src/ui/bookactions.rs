//! 书架长按书籍弹窗（方案 D：左右分栏「书籍操作台」）与更换封面弹窗。
//!
//! - 主视图：左侧封面/元数据/进度/书籍详情入口；右侧 继续阅读 / 更换封面 / 编辑信息 /
//!   喜爱 / 收藏夹 / 分类 / 标记已读(未读) / 清理本书缓存 / 移出书架 / 删除书籍；
//! - 更换封面弹窗：候选封面预览网格（自动搜索 Google Books / 豆瓣读书 / 起点中文网 / 番茄小说 /
//!   Open Library 与本地图片 `{root}/import/covers`、`/mnt/us/covers`），每页 6 张可翻页，点击即应用；
//!   另有提取原封面（本地 EPUB）与恢复默认封面；
//! - 编辑信息子视图：修改书名 / 作者（复用弹出键盘）。

use super::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

// 以下坐标均以 1272×1696 设计尺寸为基准，实际渲染/命中时按屏幕尺寸居中平移
const PANEL_X: i32 = 56;
const PANEL_Y: i32 = 140;
const PANEL_W: i32 = 1160;
const PANEL_H: i32 = 960;
const BTN_BACK: (i32, i32, i32, i32) = (1040, 168, 140, 62);

// 更换封面弹窗（候选预览网格）
const POP_X: i32 = 120;
const POP_Y: i32 = 130;
const POP_W: i32 = 1032;
/// 1026 → 1052：底部按钮下方还要放一行「本地图片目录」提示，原高度会把提示压到按钮和卡片底边上
const POP_H: i32 = 1052;

/// 主面板相对基准坐标的平移量（水平和垂直都居中于当前屏幕）；h 为面板实际高度
/// （右栏内容随字号档位变高时面板会相应加高，保证最后一行与面板底边留出内边距）
fn panel_shift(h: i32) -> (i32, i32) {
    (((sw() - PANEL_W) / 2) - PANEL_X, ((sh() - h) / 2) - PANEL_Y)
}

/// 面板底部留白：最后一行卡片下沿到面板底边的距离
const PANEL_BOTTOM_PAD: i32 = 28;

/// 更换封面弹窗相对基准坐标的平移量
fn popup_shift() -> (i32, i32) {
    (((sw() - POP_W) / 2) - POP_X, ((sh() - POP_H) / 2) - POP_Y)
}
const POP_REFRESH: (i32, i32, i32, i32) = (828, 164, 130, 56);
const POP_CLOSE: (i32, i32, i32, i32) = (972, 164, 140, 56);
const GRID_X: i32 = 160;
const GRID_Y: i32 = 316;
const CELL_W: i32 = 304;
const CELL_H: i32 = 352;
const CELL_COLS: usize = 3;
const CELL_PAGE: usize = 6;
const THUMB_W: i32 = 210;
const THUMB_H: i32 = 290;
// 弹窗底部操作行（与「恢复默认封面」同高 78px）：非 EPUB 三按钮 300 宽，EPUB 四按钮 226 宽
const COVER_FOOTER_Y: i32 = 1040;
const COVER_FOOTER_H: i32 = 78;
// 弹窗内书名行与右侧「修改书名」主按钮（整行加高，便于点击和阅读）
const POP_TITLE_Y: i32 = POP_Y + 98;
const POP_TITLE_H: i32 = 76;
const POP_EDIT_BTN: (i32, i32, i32, i32) = (GRID_X + 952 - 210, POP_TITLE_Y + 10, 194, 56);

#[derive(Clone)]
pub(super) struct CoverCandidate {
    /// 0 网络 / 1 本地图片
    pub kind: u8,
    pub hash: String,
    pub source: String,
    pub label: String,
    pub url: String,
    pub referer: String,
    pub path: String,
    pub reverse_proxy: bool,
}

#[derive(Clone, Copy)]
struct BookActionsLayout {
    label1_cy: i32,
    continue_rect: (i32, i32, i32, i32),
    row_cover: (i32, i32, i32, i32),
    row_edit: (i32, i32, i32, i32),
    label2_cy: i32,
    tiles1_y: i32,
    tiles2_y: i32,
    tile_h: i32,
    label3_cy: i32,
    row_remove: (i32, i32, i32, i32),
    row_delete: (i32, i32, i32, i32),
}

#[derive(Clone)]
pub(super) struct BookActionsState {
    pub book_id: String,
    /// 0 主视图 / 1 更换封面弹窗 / 2 编辑信息
    pub view: u8,
    pub cover_candidates: Vec<CoverCandidate>,
    pub cover_loading: bool,
    pub cover_error: String,
    pub cover_page: usize,
}

fn hit(r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

type Rect = (i32, i32, i32, i32);

/// 封面弹窗底部按钮布局：返回（提取原封面，恢复默认封面，上一页，下一页）。
/// 提取/恢复/翻页按钮等高 78，同行水平对齐并铺满版心；无翻页时恢复默认保持 300 宽。
fn cover_footer_rects(can_extract: bool, pages: usize) -> (Option<Rect>, Rect, Option<Rect>, Option<Rect>) {
    let by = COVER_FOOTER_Y;
    let h = COVER_FOOTER_H;
    if can_extract {
        if pages > 1 {
            let w = 226;
            let gap = 16;
            let x0 = GRID_X;
            let x1 = x0 + w + gap;
            let x2 = x1 + w + gap;
            let x3 = x2 + w + gap;
            (Some((x0, by, w, h)), (x1, by, w, h), Some((x2, by, w, h)), Some((x3, by, w, h)))
        } else {
            (Some((160, by, 300, h)), (476, by, 300, h), None, None)
        }
    } else if pages > 1 {
        let w = 300;
        let gap = 26;
        let x0 = GRID_X;
        let x1 = x0 + w + gap;
        let x2 = x1 + w + gap;
        (None, (x0, by, w, h), Some((x1, by, w, h)), Some((x2, by, w, h)))
    } else {
        (None, (160, by, 300, h), None, None)
    }
}

impl App {
    /// 长按书籍打开操作台。
    pub(super) fn open_book_actions(&mut self, id: &str) {
        self.shelf_sheet = None;
        self.shelf_menu = false;
        self.message.clear();
        self.book_actions = Some(BookActionsState {
            book_id: id.to_string(),
            view: 0,
            cover_candidates: Vec::new(),
            cover_loading: false,
            cover_error: String::new(),
            cover_page: 0,
        });
        self.flash = true;
    }

    fn cover_dirs(&self) -> Vec<PathBuf> {
        vec![self.store.root.join("import").join("covers"), PathBuf::from("/mnt/us/covers")]
    }

    fn is_cover_image(p: &Path) -> bool {
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif")
    }

    fn scan_cover_images(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in self.cover_dirs() {
            let _ = fs::create_dir_all(&dir);
            let Ok(rd) = fs::read_dir(&dir) else { continue; };
            let mut items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && Self::is_cover_image(p)).collect();
            items.sort();
            for p in items { if !out.contains(&p) { out.push(p); } }
        }
        out
    }

    /// 更换封面/提取原封面 结果：清内存封面缓存并提示。
    pub(super) fn finish_cover_change(&mut self, book_id: &str, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) if v.as_bool().unwrap_or(false) => {
                self.cover_cache_remove(book_id);
                self.message = format!("封面已更换（{} ms）", ms);
            }
            Ok(_) => { self.message = "封面更换失败：不支持的图片格式".to_string(); }
            Err(e) => { self.message = format!("封面更换失败：{}", truncate(&e, 28)); }
        }
        self.flash = true;
    }

    pub(super) fn finish_cover_extract(&mut self, book_id: &str, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) if v.as_bool().unwrap_or(false) => {
                self.cover_cache_remove(book_id);
                self.message = format!("已提取原封面（{} ms）", ms);
            }
            Ok(_) => { self.message = "未在原文件中找到封面图片".to_string(); }
            Err(e) => { self.message = format!("提取原封面失败：{}", truncate(&e, 28)); }
        }
        self.flash = true;
    }

    fn start_cover_from_file(&mut self, b: &Book, path: &Path) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let req = WorkerRequest::CoverFromFile {
            book_id: b.id.clone(),
            path: path.display().to_string(),
        };
        let started = Instant::now();
        self.message = "正在更换封面…".to_string();
        self.flash = true;
        let ok = self.send_job(
            PendingJob::CoverChange { book_id: b.id.clone(), started },
            req,
            Duration::from_secs(30),
        );
        if !ok {
            self.message = "封面更换失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    /// 从网络 URL 应用所选候选封面（写入 cover.bin）。
    fn start_cover_from_url(&mut self, b: &Book, url: &str, referer: &str, reverse_proxy: bool) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let req = WorkerRequest::CoverFromUrl {
            book_id: b.id.clone(),
            url: url.to_string(),
            referer: referer.to_string(),
            timeout: 20,
            reverse_proxy,
        };
        let started = Instant::now();
        self.message = "正在更换封面…".to_string();
        self.flash = true;
        let ok = self.send_job(
            PendingJob::CoverChange { book_id: b.id.clone(), started },
            req,
            Duration::from_secs(30),
        );
        if !ok {
            self.message = "封面更换失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    /// 收集候选封面（本地图片 + 网络自动搜索），生成预览图后显示在更换封面弹窗中。
    fn start_cover_candidates(&mut self, b: &Book) {
        if self.pending.is_some() {
            if let Some(st) = self.book_actions.as_mut() {
                if st.book_id == b.id && st.view == 1 {
                    st.cover_loading = false;
                    st.cover_error = "正在处理其他任务，请稍候…".to_string();
                }
            }
            self.flash = true;
            return;
        }
        let paths: Vec<String> = self.scan_cover_images().into_iter().take(8).map(|p| p.display().to_string()).collect();
        let cover_url = if b.is_online && (b.cover_url.starts_with("http://") || b.cover_url.starts_with("https://")) {
            b.cover_url.trim().to_string()
        } else {
            String::new()
        };
        let cover_referer = if !b.source_url.trim().is_empty() { b.source_url.trim().to_string() } else { b.book_url.trim().to_string() };
        let cover_reverse_proxy = !cover_url.is_empty() && self.source_reverse_proxy(&b.source_url);
        let req = WorkerRequest::CoverCandidates {
            title: b.title.clone(),
            author: b.author.clone(),
            paths,
            cover_url,
            cover_referer,
            cover_reverse_proxy,
            timeout: 8,
        };
        let started = Instant::now();
        let ok = self.send_job(PendingJob::CoverCandidates { started }, req, Duration::from_secs(50));
        if !ok {
            if let Some(st) = self.book_actions.as_mut() {
                if st.book_id == b.id && st.view == 1 {
                    st.cover_loading = false;
                    st.cover_error = "后台任务启动失败，请重试".to_string();
                }
            }
            self.flash = true;
        }
    }

    pub(super) fn finish_cover_candidates(&mut self, started: Instant, res: Result<Value, String>) {
        let ms = started.elapsed().as_millis();
        let mut cands: Vec<CoverCandidate> = Vec::new();
        let mut err = String::new();
        match res {
            Ok(v) => {
                if let Some(arr) = v.get("candidates").and_then(Value::as_array) {
                    for item in arr {
                        let kind = if item.get("kind").and_then(Value::as_str) == Some("local") { 1 } else { 0 };
                        let hash = item.get("hash").and_then(Value::as_str).unwrap_or("").to_string();
                        if hash.is_empty() { continue; }
                        cands.push(CoverCandidate {
                            kind,
                            hash,
                            source: item.get("source").and_then(Value::as_str).unwrap_or("").to_string(),
                            label: item.get("label").and_then(Value::as_str).unwrap_or("").to_string(),
                            url: item.get("url").and_then(Value::as_str).unwrap_or("").to_string(),
                            referer: item.get("referer").and_then(Value::as_str).unwrap_or("").to_string(),
                            path: item.get("path").and_then(Value::as_str).unwrap_or("").to_string(),
                            reverse_proxy: item.get("reverse_proxy").and_then(Value::as_bool).unwrap_or(false),
                        });
                    }
                }
            }
            Err(e) => { err = format!("候选封面获取失败：{}", truncate(&e, 30)); }
        }
        if let Some(st) = self.book_actions.as_mut() {
            if st.view == 1 {
                st.cover_candidates = cands;
                st.cover_loading = false;
                st.cover_error = err;
                st.cover_page = 0;
            }
        }
        eprintln!("cover_candidates done in {} ms", ms);
        self.flash = true;
    }

    fn start_cover_extract(&mut self, b: &Book) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let req = WorkerRequest::ExtractEpubCover {
            path: b.source_path.clone(),
            book_id: b.id.clone(),
        };
        let started = Instant::now();
        self.message = "正在提取原封面…".to_string();
        self.flash = true;
        let ok = self.send_job(
            PendingJob::CoverExtract { book_id: b.id.clone(), started },
            req,
            Duration::from_secs(30),
        );
        if !ok {
            self.message = "提取原封面失败：后台任务启动失败".to_string();
            self.flash = true;
        }
    }

    /// 恢复默认封面：删除自定义 cover.bin/cover.v2；本地 EPUB 重新提取原封面，其余回退占位封面。
    fn restore_default_cover(&mut self, b: &Book) {
        let dir = self.store.cache_books_dir().join(&b.id);
        let _ = fs::remove_file(dir.join("cover.bin"));
        let _ = fs::remove_file(dir.join("cover.v2"));
        self.cover_cache_remove(&b.id);
        let can_extract = !b.is_online && b.format.eq_ignore_ascii_case("epub")
            && !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file();
        if can_extract {
            self.local_cover_tried.insert(b.id.clone());
            self.start_cover_extract(b);
        } else {
            self.message = "已恢复默认封面".to_string();
            self.flash = true;
        }
    }

    fn clear_book_cache(&mut self, b: &Book) {
        self.with_busy("正在清理缓存", "正在删除本书缓存，请稍候…", |me| {
            let dir = me.store.cache_books_dir().join(&b.id);
            let _ = fs::remove_dir_all(dir.join("pages"));
            let _ = fs::remove_dir_all(dir.join("prefetch"));
            if !b.book_url.trim().is_empty() {
                me.store.remove_cache_record(&b.book_url);
                me.cache_records.remove(&b.book_url);
            }
            me.message = format!("已清理《{}》缓存", truncate(&clean_book_title(&b.title), 12));
            me.flash = true;
        });
    }

    fn toggle_mark_read(&mut self, b: &Book) {
        if b.chapter_count == 0 {
            self.message = "尚未获取章节信息，暂不能标记".to_string();
            self.flash = true;
            return;
        }
        let pct = self.book_percent(b);
        let (prog, msg) = if pct >= 100 {
            (ReadingProgress { chapter: 0, char_offset: 0, percent: 0 }, "已标记为未读")
        } else {
            (ReadingProgress { chapter: b.chapter_count.saturating_sub(1), char_offset: 0, percent: 100 }, "已标记为已读")
        };
        if let Some(updated) = self.store.update_progress(&b.id, prog) {
            if let Some(x) = self.books.iter_mut().find(|x| x.id == updated.id) { *x = updated; }
        }
        self.message = msg.to_string();
        self.flash = true;
    }

    pub(super) fn submit_book_title_or_author(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let val = self.ime.keyword().trim().to_string();
        let Some(st) = self.book_actions.clone() else { self.close_keyboard(); return; };
        let id = st.book_id.clone();
        match self.keyboard_target {
            KeyboardTarget::BookTitle => {
                if val.is_empty() {
                    self.message = "书名不能为空".to_string();
                    self.flash = true;
                    return;
                }
                self.update_book(&id, |b| b.title = val.clone());
                if st.view == 1 {
                    self.message = "书名已修改，正在重新搜索封面…".to_string();
                    if let Some(b) = self.books.iter().find(|b| b.id == id).cloned() {
                        if let Some(s) = self.book_actions.as_mut() {
                            s.cover_candidates.clear();
                            s.cover_loading = true;
                            s.cover_error.clear();
                            s.cover_page = 0;
                        }
                        self.start_cover_candidates(&b);
                    }
                } else {
                    self.message = "书名已修改".to_string();
                }
            }
            KeyboardTarget::BookAuthor => {
                self.update_book(&id, |b| b.author = val.clone());
                self.message = "作者已修改".to_string();
            }
            _ => {}
        }
        self.ime.clear();
        self.close_keyboard();
        self.flash = true;
    }

    // ===== 渲染 =====

    fn draw_action_row(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, sub: &str, danger: bool) {
        if danger {
            canvas.fill_round_rect(x, y, w, h, 16, 255);
            canvas.stroke_round_rect(x, y, w, h, 16, 2.0, G_INK);
        } else {
            canvas.fill_round_rect(x, y, w, h, 16, 250);
            canvas.stroke_round_rect(x, y, w, h, 16, 2.0, G_BORDER);
        }
        // 按字形墨迹高度垂直堆叠并居中：大字号时标题与副标题不会互相压叠；
        // 横向空间不足时先省略尾部（标题/副标题均在右侧箭头前结束），不强行缩小字号。
        let (_, chev_w, _, _) = self.ui_measure_ink("›", FS_CONTROL);
        let max_w = (w - 18 - 16 - chev_w - 12).max(40);
        let title_fit = self.ui_fit_text(title, FS_BODY, max_w);
        let sub_fit = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_META, max_w) };
        let (_, _, tmn, tmx) = self.ui_measure_ink(&title_fit, FS_BODY);
        let th = (tmx - tmn).max(1);
        let sh = if sub_fit.is_empty() { 0 } else {
            let (_, _, smn, smx) = self.ui_measure_ink(&sub_fit, FS_META);
            (smx - smn).max(1)
        };
        let gap = if sh > 0 { crate::typography::SPACE_PAIR } else { 0 };
        let total = th + gap + sh;
        let top = y + ((h - total).max(0)) / 2;
        self.ui_draw_text_ink(canvas, x + 18, top + th / 2, &title_fit, FS_BODY, G_INK);
        if sh > 0 {
            self.ui_draw_text_ink(canvas, x + 18, top + th + gap + sh / 2, &sub_fit, FS_META, G_MUTED);
        }
        self.ui_draw_text_ink(canvas, x + w - 16 - chev_w, y + h / 2, "›", FS_CONTROL, G_INK);
    }

    fn draw_tile(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str) {
        canvas.fill_round_rect(x, y, w, h, 16, 250);
        canvas.stroke_round_rect(x, y, w, h, 16, 2.0, G_BORDER);
        self.ui_draw_text_centered(canvas, x, y, w, h, label, FS_CONTROL, G_INK);
    }

    /// 右栏操作区动态布局：按当前字号档位计算每组标题与卡片高度，保证字-字、字-框间距不低于全局最小值
    fn book_actions_layout(&mut self) -> BookActionsLayout {
        use crate::typography::{SPACE_MIN, SPACE_PAIR, SPACE_PAD_Y, SPACE_SECTION};
        let rx = 534i32;
        let rw = 646i32;
        let ink_h = |app: &mut Self, s: &str, sz: u32| -> i32 {
            let (_, _, mn, mx) = app.ui_measure_ink(s, sz);
            (mx - mn).max(1)
        };
        let label_h = ink_h(self, "阅读", FS_META)
            .max(ink_h(self, "整理与缓存", FS_META))
            .max(ink_h(self, "书架与文件", FS_META));
        let mut row_h = |app: &mut Self, t: &str, sub: &str| -> i32 {
            let th = ink_h(app, t, FS_BODY);
            let sh = ink_h(app, sub, FS_META);
            (th + SPACE_PAIR + sh + 2 * SPACE_PAD_Y).max(84)
        };
        let h_cover = row_h(self, "更换封面", "网络封面 · 本地图片 · 恢复默认");
        let h_edit = row_h(self, "编辑信息", "修改书名与作者");
        let h_remove = row_h(self, "移出书架", "仅移除书架记录，保留原文件");
        let h_delete = row_h(self, "! 删除书籍", "删除本地文件与缓存，不可恢复");
        let tile_h = (ink_h(self, "清理本书缓存", FS_CONTROL) + 2 * SPACE_PAD_Y).max(78);
        // 继续阅读保持固定 280/92（设计基准），其上的分组标题按字底距框 8px 倒推
        let cont_y = 280i32;
        let cont_h = 92i32;
        let label1_cy = cont_y - SPACE_MIN - label_h / 2;
        let mut y = cont_y + cont_h + 12;
        let row_cover = (rx, y, rw, h_cover); y += h_cover + 12;
        let row_edit = (rx, y, rw, h_edit); y += h_edit + SPACE_SECTION;
        let label2_cy = y + label_h / 2; y += label_h + SPACE_MIN;
        let tiles1_y = y; y += tile_h + 12;
        let tiles2_y = y; y += tile_h + SPACE_SECTION;
        let label3_cy = y + label_h / 2; y += label_h + SPACE_MIN;
        let row_remove = (rx, y, rw, h_remove); y += h_remove + 12;
        let row_delete = (rx, y, rw, h_delete);
        BookActionsLayout {
            label1_cy, continue_rect: (rx, cont_y, rw, cont_h),
            row_cover, row_edit, label2_cy,
            tiles1_y, tiles2_y, tile_h,
            label3_cy, row_remove, row_delete,
        }
    }

    /// 主面板实际高度：基准 960，右栏内容（随字号档位变化）超出时按内容加高
    fn book_actions_panel_h(&mut self) -> i32 {
        let lay = self.book_actions_layout();
        // 面板从 PANEL_Y 起画，高度需扣掉顶部偏移，保证最后一行下沿距面板底边 PANEL_BOTTOM_PAD
        (lay.row_delete.1 + lay.row_delete.3 + PANEL_BOTTOM_PAD - PANEL_Y).max(PANEL_H)
    }

    pub(super) fn render_book_actions(&mut self, canvas: &mut Canvas) {
        let Some(st) = self.book_actions.clone() else { return };
        let Some(b) = self.books.iter().find(|b| b.id == st.book_id).cloned() else {
            self.book_actions = None;
            return;
        };
        let panel_h = self.book_actions_panel_h();
        let (dx, dy) = if st.view == 1 { popup_shift() } else { panel_shift(panel_h) };
        let (ox, oy) = (canvas.ox, canvas.oy);
        if dx != 0 || dy != 0 {
            canvas.ox = ox + dx as f32 * canvas.scale;
            canvas.oy = oy + dy as f32 * canvas.scale;
        }
        match st.view {
            1 => self.render_cover_picker(canvas, &b, &st),
            2 => {
                draw_ui_card(canvas, PANEL_X, PANEL_Y, PANEL_W, panel_h, G_INK, 3.0);
                self.render_book_edit(canvas, &b);
            }
            _ => {
                draw_ui_card(canvas, PANEL_X, PANEL_Y, PANEL_W, panel_h, G_INK, 3.0);
                self.render_book_actions_main(canvas, &b);
            }
        }
        canvas.ox = ox;
        canvas.oy = oy;
    }

    fn render_book_actions_main(&mut self, canvas: &mut Canvas, b: &Book) {
        let pct = self.book_percent(b);
        let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
        self.ui_draw_text(canvas, 92, 168, "书籍操作", FS_TITLE, G_INK);
        self.draw_button(canvas, BTN_BACK.0, BTN_BACK.1, BTN_BACK.2, BTN_BACK.3, "取消", FS_CONTROL, false);

        // 左栏：封面按可用空间动态放大，底部按钮贴近卡片下沿，减少底部留白
        canvas.fill_round_rect(92, 252, 410, 780, 20, 248);
        canvas.stroke_round_rect(92, 252, 410, 780, 20, 2.0, G_BORDER);
        let title_lines = self.ui_wrap_title_2(&clean_book_title(&b.title), FS_ITEM_TITLE, 370);
        let mut title_shown: Vec<String> = Vec::new();
        let mut title_hs: Vec<i32> = Vec::new();
        for line in title_lines.iter() {
            if line.trim().is_empty() { continue; }
            let (_, _, mn, mx) = self.ui_measure_ink(line, FS_ITEM_TITLE);
            title_shown.push(line.clone());
            title_hs.push((mx - mn).max(1));
        }
        let ntl = title_hs.len() as i32;
        let title_total: i32 = title_hs.iter().sum::<i32>() + crate::typography::SPACE_MIN * (ntl - 1).max(0);
        let author_text = truncate(&clean_book_author(&b.author), 18);
        let author = self.ui_fit_text(&author_text, FS_META, 370);
        let (_, _, amn, amx) = self.ui_measure_ink(&author, FS_META);
        let ah = (amx - amn).max(1);
        let fmt = book_type_label(b).to_uppercase();
        let line_fmt = if b.chapter_count > 0 { format!("{} · {} 章", if fmt.is_empty() { "BOOK" } else { &fmt }, b.chapter_count) } else { format!("{} · 章节未获取", if fmt.is_empty() { "BOOK" } else { &fmt }) };
        let line_prog = format!("第{}章 · 已读{}%", chap + 1, pct);
        let source = if self.is_fnreader_book(b) {
            "飞牛书库".to_string()
        } else if self.is_opds_book(b) {
            "OPDS书库".to_string()
        } else if self.is_bookorbit_book(b) {
            "BookOrbit".to_string()
        } else if b.is_online {
            "在线书源".to_string()
        } else if !b.source_path.trim().is_empty() {
            let stem = Path::new(&b.source_path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if stem.is_empty() { "本地文件".to_string() } else { stem.to_string() }
        } else {
            "未知来源".to_string()
        };
        let cache_rec = self.cache_records.get(&b.book_url).map(|r| r.success).unwrap_or(0);
        let line_cache = if cache_rec > 0 { format!("已缓存 {} 章", cache_rec) } else { "未缓存".to_string() };
        let meta: [(&str, String); 4] = [("格式", line_fmt), ("进度", line_prog), ("来源", source), ("缓存", line_cache)];
        let mut label_w = 0i32;
        for (k, _) in meta.iter() {
            let (_, kw, _, _) = self.ui_measure_ink(k, FS_META);
            label_w = label_w.max(kw);
        }
        let value_x = 116 + label_w + 12;
        let value_max_w = (478 - value_x).max(120);
        let meta_gap = 12i32;
        let bar_h = 8i32;
        let bar_gap = 10i32;
        let mut meta_total = 0i32;
        for (i, (k, v)) in meta.iter().enumerate() {
            let val = self.ui_fit_text(v, FS_META, value_max_w);
            let (_, _, kmn, kmx) = self.ui_measure_ink(k, FS_META);
            let (_, _, vmn, vmx) = self.ui_measure_ink(&val, FS_META);
            let row_h = ((kmx - kmn).max(1)).max((vmx - vmn).max(1));
            meta_total += row_h;
            if i == 1 { meta_total += bar_gap + bar_h + bar_gap; }
            else if i < meta.len() - 1 { meta_total += meta_gap; }
        }
        // 按钮贴近卡片下沿（16px 内边距），剩余高度全部让给封面
        let btn_y = 940i32;
        let cover_top = 272i32;
        let text_total = title_total + crate::typography::SPACE_MIN + ah + 16 + meta_total;
        let avail_ch = btn_y - 16 - text_total - 16 - cover_top;
        let cover_h = avail_ch.clamp(160, 420);
        let cover_w = ((cover_h as f32) * 190.0 / 260.0).round() as i32;
        let cover_x = 92 + (410 - cover_w) / 2;
        self.draw_cover_box(canvas, cover_x, cover_top, cover_w, cover_h, b);
        let title_top = cover_top + cover_h + 16;
        let mut ty = title_top;
        for (i, line) in title_shown.iter().enumerate() {
            let lh = title_hs[i];
            let iw = self.ui_ink_width(line, FS_ITEM_TITLE);
            self.ui_draw_text_ink(canvas, 92 + (410 - iw) / 2, ty + lh / 2, line, FS_ITEM_TITLE, G_INK);
            if i + 1 < title_shown.len() { ty += lh + crate::typography::SPACE_MIN; }
        }
        let author_top = title_top + title_total + crate::typography::SPACE_MIN;
        if !author.trim().is_empty() {
            let (_, aw, _, _) = self.ui_measure_ink(&author, FS_META);
            self.ui_draw_text_ink(canvas, 92 + (410 - aw) / 2, author_top + ah / 2, &author, FS_META, G_MUTED);
        }
        // 元数据行按实际字形墨迹高度堆叠、标签与值按实测宽度对齐，进度条与「进度」行保留墨迹间距
        let meta_start = author_top + ah + 16;
        let mut cy = meta_start;
        for (i, (k, v)) in meta.iter().enumerate() {
            let val = self.ui_fit_text(v, FS_META, value_max_w);
            let (_, _, kmn, kmx) = self.ui_measure_ink(k, FS_META);
            let (_, _, vmn, vmx) = self.ui_measure_ink(&val, FS_META);
            let row_h = ((kmx - kmn).max(1)).max((vmx - vmn).max(1));
            let center = cy + row_h / 2;
            self.ui_draw_text_ink(canvas, 116, center, k, FS_META, G_MUTED);
            self.ui_draw_text_ink(canvas, value_x, center, &val, FS_META, G_INK);
            cy += row_h;
            if i == 1 {
                cy += bar_gap;
                canvas.fill_rect(116, cy, 362, bar_h, G_SUNK);
                canvas.fill_rect(116, cy, (362.0 * pct as f32 / 100.0).round() as i32, bar_h, G_INK);
                cy += bar_h + bar_gap;
            } else if i < meta.len() - 1 {
                cy += meta_gap;
            }
        }
        self.draw_button(canvas, 116, btn_y, 362, 76, "书籍详情 ›", FS_CONTROL, false);

        // 右栏：分组操作（按当前档位动态计算高度与间距）
        let lay = self.book_actions_layout();
        let rx = 534i32;
        let rw = 646i32;
        self.ui_draw_text_ink(canvas, rx, lay.label1_cy, "阅读", FS_META, G_MUTED);
        let c = lay.continue_rect;
        self.draw_button(canvas, c.0, c.1, c.2, c.3, "继续阅读", FS_CONTROL, true);
        let r = lay.row_cover;
        self.draw_action_row(canvas, r.0, r.1, r.2, r.3, "更换封面", "网络封面 · 本地图片 · 恢复默认", false);
        let r = lay.row_edit;
        self.draw_action_row(canvas, r.0, r.1, r.2, r.3, "编辑信息", "修改书名与作者", false);
        self.ui_draw_text_ink(canvas, rx, lay.label2_cy, "整理与缓存", FS_META, G_MUTED);
        let fav = b.favorite;
        let tw = (rw - 24) / 3;
        let t1 = [if fav { "取消喜爱" } else { "喜爱" }, "收藏夹", "分类"];
        for (i, label) in t1.iter().enumerate() {
            self.draw_tile(canvas, rx + i as i32 * (tw + 12), lay.tiles1_y, tw, lay.tile_h, label);
        }
        let tw2 = (rw - 12) / 2;
        let read_label = if pct >= 100 { "标记未读" } else { "标记已读" };
        self.draw_tile(canvas, rx, lay.tiles2_y, tw2, lay.tile_h, read_label);
        self.draw_tile(canvas, rx + tw2 + 12, lay.tiles2_y, tw2, lay.tile_h, "清理本书缓存");
        self.ui_draw_text_ink(canvas, rx, lay.label3_cy, "书架与文件", FS_META, G_MUTED);
        let r = lay.row_remove;
        self.draw_action_row(canvas, r.0, r.1, r.2, r.3, "移出书架", "仅移除书架记录，保留原文件", false);
        let r = lay.row_delete;
        self.draw_action_row(canvas, r.0, r.1, r.2, r.3, "! 删除书籍", "删除本地文件与缓存，不可恢复", true);
    }

    fn render_cover_picker(&mut self, canvas: &mut Canvas, b: &Book, st: &BookActionsState) {
        draw_ui_card(canvas, POP_X, POP_Y, POP_W, POP_H, G_INK, 3.0);
        self.ui_draw_text(canvas, POP_X + 40, POP_Y + 36, "选择封面", FS_TITLE, G_INK);
        self.draw_button(canvas, POP_REFRESH.0, POP_REFRESH.1, POP_REFRESH.2, POP_REFRESH.3, "刷新", FS_CONTROL, false);
        self.draw_button(canvas, POP_CLOSE.0, POP_CLOSE.1, POP_CLOSE.2, POP_CLOSE.3, "关闭", FS_CONTROL, false);
        // 可点击修改书名：确认后保存书名并用新书名重新并发搜索
        let field_y = POP_TITLE_Y;
        draw_ui_card(canvas, GRID_X, field_y, 952, POP_TITLE_H, G_BORDER, 2.0);
        self.ui_draw_text(canvas, GRID_X + 20, field_y + 29, "书名", FS_META, G_MUTED);
        let title_val = self.ui_fit_text(&b.title, FS_BODY, 580);
        self.ui_draw_text(canvas, GRID_X + 84, field_y + 23, &title_val, FS_BODY, G_INK);
        self.draw_button(canvas, POP_EDIT_BTN.0, POP_EDIT_BTN.1, POP_EDIT_BTN.2, POP_EDIT_BTN.3, "修改书名", FS_CONTROL, true);

        let total = st.cover_candidates.len();
        let pages = ((total + CELL_PAGE - 1) / CELL_PAGE).max(1);
        let page = st.cover_page.min(pages - 1);
        if st.cover_loading {
            self.ui_draw_text_centered(canvas, GRID_X, GRID_Y + 160, 952, 60, "正在搜索封面…", FS_BODY, G_MUTED);
        } else if total == 0 {
            self.ui_draw_text_centered(canvas, GRID_X, GRID_Y + 130, 952, 60, "没有找到候选封面", FS_BODY, G_MUTED);
            let sub = if st.cover_error.is_empty() {
                "可点上方书名修改后重新搜索".to_string()
            } else {
                st.cover_error.clone()
            };
            let sub = self.ui_fit_text(&sub, FS_META, 900);
            self.ui_draw_text_centered(canvas, GRID_X, GRID_Y + 210, 952, 44, &sub, FS_META, G_MUTED);
        } else {
            for i in 0..CELL_PAGE {
                let idx = page * CELL_PAGE + i;
                if idx >= total { break; }
                let cand = &st.cover_candidates[idx];
                let col = (i % CELL_COLS) as i32;
                let row = (i / CELL_COLS) as i32;
                let x = GRID_X + col * (CELL_W + 20);
                let y = GRID_Y + row * CELL_H;
                let tx = x + (CELL_W - THUMB_W) / 2;
                canvas.fill_round_rect(tx, y, THUMB_W, THUMB_H, 10, G_SUNK);
                match self.store.load_explore_cover(&cand.hash) {
                    Some(img) => {
                        image::blit_fill(canvas, &img, tx, y, THUMB_W, THUMB_H, 10, self.config.dark_mode);
                    }
                    None => {
                        self.ui_draw_text_centered(canvas, tx, y, THUMB_W, THUMB_H, "无预览", FS_META, G_MUTED);
                    }
                }
                canvas.stroke_round_rect(tx, y, THUMB_W, THUMB_H, 10, 2.0, G_BORDER);
            }
        }
        let can_extract = !b.is_online && b.format.eq_ignore_ascii_case("epub")
            && !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file();
        let (extract_r, restore_r, prev_r, next_r) = cover_footer_rects(can_extract, pages);
        if pages > 1 {
            let info = format!("{} / {}", page + 1, pages);
            self.ui_draw_text_ink_center(canvas, GRID_X + 476, 999, &info, FS_BODY, G_MUTED);
        }
        if let Some(r) = extract_r {
            self.draw_button(canvas, r.0, r.1, r.2, r.3, "提取原封面", FS_CONTROL, false);
        }
        self.draw_button(canvas, restore_r.0, restore_r.1, restore_r.2, restore_r.3, "恢复默认封面", FS_CONTROL, false);
        if let Some(r) = prev_r {
            self.draw_button(canvas, r.0, r.1, r.2, r.3, "上一页", FS_CONTROL, false);
        }
        if let Some(r) = next_r {
            self.draw_button(canvas, r.0, r.1, r.2, r.3, "下一页", FS_CONTROL, false);
        }
        let note = self.ui_fit_text("本地图片目录：import/covers · /mnt/us/covers", FS_META, 952);
        self.ui_draw_text_ink_center(canvas, GRID_X + 476, 1146, &note, FS_META, G_MUTED);
    }

    fn render_book_edit(&mut self, canvas: &mut Canvas, b: &Book) {
        self.ui_draw_text(canvas, 92, 168, "编辑信息", FS_TITLE, G_INK);
        self.draw_button(canvas, BTN_BACK.0, BTN_BACK.1, BTN_BACK.2, BTN_BACK.3, "返回", FS_CONTROL, false);
        self.ui_draw_text(canvas, 92, 246, "点击书名或作者修改；保存后立即写回本机书架。", FS_META, G_MUTED);
        let rows: [(&str, String, &str); 2] = [
            ("书名", b.title.clone(), "点击修改书名"),
            ("作者", b.author.clone(), "点击修改作者"),
        ];
        for (i, (label, value, sub)) in rows.iter().enumerate() {
            let y = 300 + i as i32 * 120;
            draw_ui_card(canvas, 92, y, 1088, 104, G_BORDER, 2.0);
            self.ui_draw_text(canvas, 116, y + 18, label, FS_BODY, G_INK);
            self.ui_draw_text(canvas, 116, y + 60, sub, FS_META, G_MUTED);
            let val = self.ui_fit_text(value, FS_BODY, 640);
            let vw = self.ui_text_width(&val, FS_BODY) as i32;
            self.ui_draw_text(canvas, 92 + 1088 - 42 - vw, y + 18, &val, FS_BODY, G_INK2);
            let cw = self.ui_text_width("›", FS_CONTROL ) as i32;
            self.ui_draw_text_ink(canvas, 92 + 1088 - 20 - cw, y + 52, "›", FS_CONTROL, G_MUTED);
        }
    }

    // ===== 点击 =====

    pub(super) fn tap_book_actions(&mut self, x: i32, y: i32) {
        let Some(st) = self.book_actions.clone() else { return };
        let Some(b) = self.books.iter().find(|b| b.id == st.book_id).cloned() else {
            self.book_actions = None;
            return;
        };
        match st.view {
            1 => {
                let (dx, dy) = popup_shift();
                let (px, py) = (POP_X + dx, POP_Y + dy);
                let inside = x >= px && x < px + POP_W && y >= py && y < py + POP_H;
                if !inside {
                    if let Some(s) = self.book_actions.as_mut() { s.view = 0; }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                self.tap_cover_picker(x - dx, y - dy, &b, &st);
            }
            2 => {
                let ph = self.book_actions_panel_h();
                let (dx, dy) = panel_shift(ph);
                let (px, py) = (PANEL_X + dx, PANEL_Y + dy);
                let inside = x >= px && x < px + PANEL_W && y >= py && y < py + ph;
                if !inside {
                    self.book_actions = None;
                    self.flash = true;
                    return;
                }
                self.tap_book_edit(x - dx, y - dy, &b);
            }
            _ => {
                let ph = self.book_actions_panel_h();
                let (dx, dy) = panel_shift(ph);
                let (px, py) = (PANEL_X + dx, PANEL_Y + dy);
                let (bx, by) = (x - dx, y - dy);
                let inside = x >= px && x < px + PANEL_W && y >= py && y < py + ph;
                if !inside && !hit(BTN_BACK, bx, by) {
                    self.book_actions = None;
                    self.flash = true;
                    return;
                }
                self.tap_book_actions_main(bx, by, &b);
            }
        }
    }

    fn tap_book_actions_main(&mut self, x: i32, y: i32, b: &Book) {
        if hit(BTN_BACK, x, y) {
            self.book_actions = None;
            self.flash = true;
            return;
        }
        let lay = self.book_actions_layout();
        // 左栏详情按钮 / 右栏继续阅读
        if hit((116, 940, 362, 76), x, y) || hit(lay.continue_rect, x, y) {
            let id = b.id.clone();
            self.book_actions = None;
            if hit((116, 940, 362, 76), x, y) {
                self.open_detail_for_book(&id, Screen::Shelf);
                self.flash = true;
            } else {
                self.open_book(&id);
            }
            return;
        }
        let rx = 534i32;
        let rw = 646i32;
        if hit(lay.row_cover, x, y) {
            // 更换封面：打开候选网格弹窗并自动搜索
            if self.pending.is_some() {
                self.message = "正在处理中，请稍候...".to_string();
                self.flash = true;
                return;
            }
            if let Some(st) = self.book_actions.as_mut() {
                st.view = 1;
                st.cover_candidates.clear();
                st.cover_loading = true;
                st.cover_error.clear();
                st.cover_page = 0;
            }
            self.message.clear();
            let b2 = b.clone();
            self.start_cover_candidates(&b2);
            self.flash = true;
            return;
        }
        if hit(lay.row_edit, x, y) {
            if let Some(st) = self.book_actions.as_mut() { st.view = 2; }
            self.message.clear();
            self.flash = true;
            return;
        }
        // 整理与缓存
        let tw = (rw - 24) / 3;
        if y >= lay.tiles1_y && y < lay.tiles1_y + lay.tile_h {
            for i in 0..3 {
                if hit((rx + i * (tw + 12), lay.tiles1_y, tw, lay.tile_h), x, y) {
                    let id = b.id.clone();
                    match i {
                        0 => {
                            self.toggle_favorite(&id);
                            self.flash = true;
                        }
                        1 => {
                            // 始终打开收藏夹选择弹层：没有收藏夹时可直接「＋ 新建收藏夹…」
                            self.book_actions = None;
                            self.shelf_sheet = Some(ShelfSheet::Collection(id));
                            self.flash = true;
                        }
                        _ => {
                            self.book_actions = None;
                            self.shelf_sheet = Some(ShelfSheet::Category(id));
                            self.flash = true;
                        }
                    }
                    return;
                }
            }
        }
        let tw2 = (rw - 12) / 2;
        if y >= lay.tiles2_y && y < lay.tiles2_y + lay.tile_h {
            if hit((rx, lay.tiles2_y, tw2, lay.tile_h), x, y) {
                let b2 = b.clone();
                self.toggle_mark_read(&b2);
                return;
            }
            if hit((rx + tw2 + 12, lay.tiles2_y, tw2, lay.tile_h), x, y) {
                let b2 = b.clone();
                self.clear_book_cache(&b2);
                return;
            }
        }
        // 移出书架 / 删除书籍
        if hit(lay.row_remove, x, y) {
            self.book_actions = None;
            self.dialog = Some(Dialog {
                text: format!("移出书架《{}》？", truncate(&clean_book_title(&b.title), 16)),
                detail: "仅从书架移除记录，保留原文件".to_string(),
                action: DialogAction::DeleteBook(b.id.clone()),
            });
            self.flash = false;
            return;
        }
        if hit(lay.row_delete, x, y) {
            self.book_actions = None;
            let local_file = !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file();
            let detail = if local_file {
                "将删除本地文件与缓存，不可恢复".to_string()
            } else {
                "将移除书目并清理缓存，不影响远端书架".to_string()
            };
            self.dialog = Some(Dialog {
                text: format!("删除《{}》？", truncate(&clean_book_title(&b.title), 16)),
                detail,
                action: DialogAction::DeleteBookDeep(b.id.clone()),
            });
            self.flash = false;
        }
    }

    fn tap_cover_picker(&mut self, x: i32, y: i32, b: &Book, st: &BookActionsState) {
        if hit(POP_CLOSE, x, y) {
            self.book_actions = None;
            self.message.clear();
            self.flash = true;
            return;
        }
        if hit((GRID_X, POP_TITLE_Y, 952, POP_TITLE_H), x, y) {
            if self.pending.is_some() {
                self.message = "正在处理中，请稍候...".to_string();
                self.flash = true;
                return;
            }
            self.ime.clear();
            self.ime.set_text(b.title.clone());
            self.ime.ascii = false;
            self.open_keyboard(KeyboardTarget::BookTitle);
            return;
        }
        if hit(POP_REFRESH, x, y) {
            if self.pending.is_some() {
                self.message = "正在处理中，请稍候...".to_string();
                self.flash = true;
                return;
            }
            if let Some(s) = self.book_actions.as_mut() {
                s.cover_candidates.clear();
                s.cover_loading = true;
                s.cover_error.clear();
                s.cover_page = 0;
            }
            self.message.clear();
            let b2 = b.clone();
            self.start_cover_candidates(&b2);
            self.flash = true;
            return;
        }
        let total = st.cover_candidates.len();
        let pages = ((total + CELL_PAGE - 1) / CELL_PAGE).max(1);
        let page = st.cover_page.min(pages - 1);
        let can_extract = !b.is_online && b.format.eq_ignore_ascii_case("epub")
            && !b.source_path.trim().is_empty() && Path::new(&b.source_path).is_file();
        let (extract_r, restore_r, prev_r, next_r) = cover_footer_rects(can_extract, pages);
        if let Some(r) = extract_r {
            if hit(r, x, y) {
                let b2 = b.clone();
                self.book_actions = None;
                self.start_cover_extract(&b2);
                return;
            }
        }
        if hit(restore_r, x, y) {
            let b2 = b.clone();
            self.book_actions = None;
            self.restore_default_cover(&b2);
            return;
        }
        if pages > 1 {
            if let Some(r) = prev_r {
                if hit(r, x, y) {
                    if page > 0 {
                        if let Some(s) = self.book_actions.as_mut() { s.cover_page = page - 1; }
                        self.flash = true;
                    }
                    return;
                }
            }
            if let Some(r) = next_r {
                if hit(r, x, y) {
                    if page + 1 < pages {
                        if let Some(s) = self.book_actions.as_mut() { s.cover_page = page + 1; }
                        self.flash = true;
                    }
                    return;
                }
            }
        }
        if st.cover_loading { return; }
        for i in 0..CELL_PAGE {
            let idx = page * CELL_PAGE + i;
            if idx >= total { break; }
            let col = (i % CELL_COLS) as i32;
            let row = (i / CELL_COLS) as i32;
            let cx = GRID_X + col * (CELL_W + 20);
            let cy = GRID_Y + row * CELL_H;
            if hit((cx, cy, CELL_W, 330), x, y) {
                let cand = st.cover_candidates[idx].clone();
                let b2 = b.clone();
                self.book_actions = None;
                if cand.kind == 1 {
                    self.start_cover_from_file(&b2, Path::new(&cand.path));
                } else {
                    self.start_cover_from_url(&b2, &cand.url, &cand.referer, cand.reverse_proxy);
                }
                return;
            }
        }
    }

    fn tap_book_edit(&mut self, x: i32, y: i32, b: &Book) {
        if hit(BTN_BACK, x, y) {
            if let Some(s) = self.book_actions.as_mut() { s.view = 0; }
            self.message.clear();
            self.flash = true;
            return;
        }
        if hit((92, 300, 1088, 104), x, y) {
            self.ime.clear();
            self.ime.set_text(b.title.clone());
            self.ime.ascii = false;
            self.open_keyboard(KeyboardTarget::BookTitle);
            return;
        }
        if hit((92, 420, 1088, 104), x, y) {
            self.ime.clear();
            self.ime.set_text(b.author.clone());
            self.ime.ascii = false;
            self.open_keyboard(KeyboardTarget::BookAuthor);
        }
    }
}
