use super::*;
use std::path::PathBuf;

const LIB_HERO_Y: i32 = 110;
const LIB_HERO_H: i32 = 184;
const LIB_QUICK_Y: i32 = 310;
const LIB_QUICK_W: i32 = 376;
const LIB_QUICK_H: i32 = 116;
const LIB_QUICK_X: [i32; 3] = [56, 448, 840];
const LIB_SEC_Y: i32 = 446;
const LIB_PAGE_LIST_TOP: i32 = 496;
const LIB_PAGE_ROW_STEP: i32 = 106;
const LIB_PAGE_ROW_H: i32 = 100;
const LIB_PAGE_ROWS: usize = 8;
const LIB_CARD_Y: i32 = 1356;
const LIB_CARD_H: i32 = 184;
const LIB_FOOTER_RULE_Y: i32 = 1568;
/// 「导入到分类」分类选择弹层：与书架分类弹层同款底部面板
const LIB_CAT_TOP: i32 = 400;

impl App {
    fn library_counts(&mut self) -> (Vec<PathBuf>, usize, usize) {
        let files = self.lib_files_cached();
        let total = files.len();
        let mut imported = 0usize;
        let mut pending: Vec<(i64, PathBuf)> = Vec::new();
        for p in files {
            let ps = p.display().to_string();
            if self.books.iter().any(|b| b.source_path == ps) {
                imported += 1;
                continue;
            }
            let mtime = p.metadata().and_then(|m| m.modified()).ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64).unwrap_or(0);
            pending.push((mtime, p));
        }
        pending.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        (pending.into_iter().map(|(_, p)| p).collect(), total, imported)
    }

    fn library_pending_files(&mut self) -> Vec<PathBuf> {
        self.library_counts().0
    }

    fn library_web_address(&self) -> String {
        let ip = super::network::local_ipv4().unwrap_or_else(|| "无 IP".to_string());
        format!("http://{}:{}", ip, self.web_port())
    }

    fn library_go_back(&mut self) {
        let back = self.library_back;
        self.lib_import_picker = false;
        self.lib_manage = false;
        self.lib_selected.clear();
        self.message.clear();
        self.screen = back;
        if back == Screen::Shelf {
            self.shelf_filter = 0;
            self.shelf_page = 0;
        }
        self.flash = true;
    }

    fn library_rescan(&mut self) {
        self.lib_files = Some(self.store.scan_books_dir());
        self.lib_scan_ts = now_ts();
        self.lib_page = 0;
        self.lib_selected.clear();
        let (pending, total, _) = self.library_counts();
        self.message = format!("已重新扫描书库目录：共 {} 个文件，{} 本待导入", total, pending.len());
        self.flash = true;
    }

    fn library_import_all(&mut self) {
        if self.import_job.is_some() {
            self.message = "正在导入中，请稍候…".to_string();
            self.flash = true;
            return;
        }
        let pending = self.library_pending_files();
        if pending.is_empty() {
            self.message = "没有待导入的新书".to_string();
            self.flash = true;
            return;
        }
        self.start_import_paths(pending, false);
        self.flash = true;
    }

    fn library_import_selected(&mut self) {
        if self.import_job.is_some() {
            self.message = "正在导入中，请稍候…".to_string();
            self.flash = true;
            return;
        }
        let pending = self.library_pending_files();
        let selected: Vec<PathBuf> = pending.into_iter()
            .filter(|p| self.lib_selected.contains(&p.display().to_string()))
            .collect();
        if selected.is_empty() {
            self.message = "请先勾选要导入的文件".to_string();
            self.flash = true;
            return;
        }
        self.lib_selected.clear();
        self.lib_manage = false;
        self.start_import_paths(selected, false);
        self.flash = true;
    }

    /// 导入到指定分类：None=按子目录自动归类；Some("")=未分类；Some(name)=归入该分类。
    /// 有待导入文件已勾选时只导入所选；未勾选时导入全部待导入文件。
    pub(super) fn library_import_into(&mut self, category: Option<String>) {
        if self.import_job.is_some() {
            self.message = "正在导入中，请稍候…".to_string();
            self.flash = true;
            return;
        }
        let pending = self.library_pending_files();
        let has_sel = !self.lib_selected.is_empty();
        let paths: Vec<PathBuf> = if has_sel {
            pending.into_iter().filter(|p| self.lib_selected.contains(&p.display().to_string())).collect()
        } else {
            pending
        };
        if paths.is_empty() {
            self.message = if has_sel { "请先勾选要导入的文件".to_string() } else { "没有待导入的新书".to_string() };
            self.flash = true;
            return;
        }
        self.lib_selected.clear();
        self.lib_manage = false;
        self.start_import_paths_into(paths, false, category);
        self.flash = true;
    }

    fn library_toggle_web(&mut self) {
        let was_on = self.web.is_some();
        self.toggle_web_service();
        if self.web.is_some() {
            let addr = self.library_web_address();
            self.message = format!("Web 传书已开启：{}", addr);
        } else if was_on {
            self.message = "Web 传书已关闭".to_string();
        }
        self.flash = true;
    }

    fn library_toggle_manage(&mut self) {
        self.lib_manage = !self.lib_manage;
        if !self.lib_manage { self.lib_selected.clear(); }
        self.message.clear();
        self.flash = true;
    }

    fn library_select_page_all(&mut self) {
        let pending = self.library_pending_files();
        let start = self.lib_page * LIB_PAGE_ROWS;
        let paths: Vec<String> = pending.iter().skip(start).take(LIB_PAGE_ROWS).map(|p| p.display().to_string()).collect();
        let all_sel = !paths.is_empty() && paths.iter().all(|p| self.lib_selected.contains(p));
        if all_sel {
            for p in paths { self.lib_selected.remove(&p); }
        } else {
            for p in paths { self.lib_selected.insert(p); }
        }
        self.message.clear();
        self.flash = true;
    }

    fn library_delete_selected(&mut self) {
        let paths: Vec<String> = self.lib_selected.iter().cloned().collect();
        if paths.is_empty() {
            self.message = "请先勾选要删除的文件".to_string();
            self.flash = true;
            return;
        }
        self.dialog = Some(Dialog {
            text: format!("删除所选 {} 个文件？", paths.len()),
            detail: "删除后不可恢复".to_string(),
            action: DialogAction::DeleteFiles(paths),
        });
        self.flash = false;
    }

    fn library_view_imported(&mut self) {
        self.screen = Screen::Shelf;
        self.shelf_filter = 0;
        self.shelf_cat_kind = 0;
        self.shelf_cat_name.clear();
        self.shelf_page = 0;
        self.shelf_manage = false;
        self.shelf_selected.clear();
        self.message.clear();
        self.flash = true;
    }

    fn library_clean_stale(&mut self) {
        let stale: Vec<String> = self.books.iter().filter(|b| !b.is_online && is_library_book_path(&b.source_path) && !std::path::Path::new(&b.source_path).is_file()).map(|b| b.id.clone()).collect();
        if stale.is_empty() {
            self.message = "没有失效的书架记录".to_string();
            self.flash = true;
        } else {
            self.dialog = Some(Dialog {
                text: format!("清理失效书架 {} 本？", stale.len()),
                detail: "原文件已不在 /mnt/us/books 或 /mnt/us/documents，仅移出书架".to_string(),
                action: DialogAction::RemoveBooks(stale),
            });
            self.flash = false;
        }
    }

    pub(super) fn library_longpress(&mut self, x: i32, y: i32) {
        if x < 56 || x > sw() - 56 || y < LIB_PAGE_LIST_TOP || y >= LIB_PAGE_LIST_TOP + LIB_PAGE_ROWS as i32 * LIB_PAGE_ROW_STEP { return; }
        let row = ((y - LIB_PAGE_LIST_TOP) / LIB_PAGE_ROW_STEP) as usize;
        let ry = LIB_PAGE_LIST_TOP + row as i32 * LIB_PAGE_ROW_STEP;
        if row >= LIB_PAGE_ROWS || y >= ry + LIB_PAGE_ROW_H { return; }
        if self.import_job.is_some() {
            self.message = "正在后台导入中，暂不可删除文件".to_string();
            self.flash = true;
            return;
        }
        let pending = self.library_pending_files();
        let idx = self.lib_page * LIB_PAGE_ROWS + row;
        if let Some(p) = pending.get(idx).cloned() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            self.dialog = Some(Dialog {
                text: format!("删除文件 {}？", truncate(&name, 18)),
                detail: "删除后不可恢复".to_string(),
                action: DialogAction::DeleteFile(p.display().to_string()),
            });
            self.flash = true;
        }
    }

    fn draw_lib_small_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) {
        if enabled {
            self.draw_button(canvas, x, y, w, h, label, FS_CONTROL, false);
        } else {
            canvas.fill_round_rect(x, y, w, h, Canvas::ui_radius(w, h), G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, Canvas::ui_radius(w, h), 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, G_BORDER);
        }
    }

    fn draw_lib_primary_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, active: bool) {
        let r = Canvas::ui_radius(w, h);
        if active {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            let icon_sz = 32i32;
            let tw = self.ui_text_width(label, FS_CONTROL) as i32;
            let total = icon_sz + 12 + tw;
            let start = x + (w - total) / 2;
            draw_icon(canvas, Icon::Download, start, y + (h - icon_sz) / 2, icon_sz, 255);
            self.ui_draw_text_ink(canvas, start + icon_sz + 12, y + h / 2, label, FS_CONTROL, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            let tw = self.ui_text_width(label, FS_CONTROL) as i32;
            self.ui_draw_text_ink(canvas, x + (w - tw) / 2, y + h / 2, label, FS_CONTROL, G_MUTED);
        }
    }

    fn draw_lib_quick_card(&mut self, canvas: &mut Canvas, x: i32, icon: Icon, title: &str) {
        draw_ui_card(canvas, x, LIB_QUICK_Y, LIB_QUICK_W, LIB_QUICK_H, G_BORDER, 2.0);
        let cy = LIB_QUICK_Y + LIB_QUICK_H / 2;
        canvas.fill_round_rect(x + 24, cy - 23, 46, 46, 10, G_SURFACE_ALT);
        canvas.stroke_round_rect(x + 24, cy - 23, 46, 46, 10, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, icon, x + 24 + 12, cy - 23 + 12, 22, G_INK);
        let tfit = self.ui_fit_text(title, FS_BODY, LIB_QUICK_W - 80 - 24);
        self.ui_draw_text_ink(canvas, x + 80, cy, &tfit, FS_BODY, G_INK);
    }

    pub(super) fn render_library_page(&mut self, canvas: &mut Canvas) {
        let (pending, _total_files, imported_count) = self.library_counts();
        let pending_n = pending.len();
        let pages = ((pending_n + LIB_PAGE_ROWS - 1) / LIB_PAGE_ROWS).max(1);
        if self.lib_page >= pages { self.lib_page = pages - 1; }
        let page = self.lib_page;

        // ===== 顶栏：返回箭头 + 标题 + 管理 =====
        draw_icon(canvas, Icon::Back, 48, 32, 34, G_INK);
        self.ui_font.draw_text(canvas, 100, 22, "书库", FS_TITLE, G_INK);
        self.draw_button(canvas, sw() - 56 - 240, 20, 240, 56, "导入到分类", FS_CONTROL, false);
        canvas.fill_rect(56, 94, sw() - 112, 2, G_BORDER_SOFT);

        // ===== 顶部统计卡：待导入数量 + 操作 =====
        let hx = 56i32;
        let hw = sw() - 112;
        draw_ui_card(canvas, hx, LIB_HERO_Y, hw, LIB_HERO_H, G_BORDER, 2.0);
        let cnt_s = pending_n.to_string();
        let cnt_w = self.ui_text_width(&cnt_s, FS_DISPLAY) as i32;
        let cnt_label = "本新书待导入";
        let num_h = self.ui_ink_height(&cnt_s, FS_DISPLAY);
        let label_h = self.ui_ink_height(cnt_label, FS_BODY);
        let cy = LIB_HERO_Y + LIB_HERO_H / 2;
        self.ui_draw_text_ink(canvas, hx + 36, cy, &cnt_s, FS_DISPLAY, G_INK);
        self.ui_draw_text_ink(canvas, hx + 36 + cnt_w + 18, cy + (num_h - label_h) / 2, cnt_label, FS_BODY, G_INK);
        let bx = hx + hw - 32 - 340;
        let importing = self.import_job.is_some();
        let primary_label = if importing { "正在导入…" } else { "一键导入新书" };
        self.draw_lib_primary_btn(canvas, bx, LIB_HERO_Y + 16, 340, 80, primary_label, pending_n > 0 && !importing);
        self.draw_button(canvas, bx, LIB_HERO_Y + 108, 340, 60, "重新扫描目录", FS_CONTROL, false);

        // ===== 三个快捷入口 =====
        self.draw_lib_quick_card(canvas, LIB_QUICK_X[0], Icon::Plus, "选择文件导入");

        // Web 传书：开关卡，开启时同框下方显示地址
        let wx = LIB_QUICK_X[1];
        draw_ui_card(canvas, wx, LIB_QUICK_Y, LIB_QUICK_W, LIB_QUICK_H, G_BORDER, 2.0);
        let web_on = self.web.is_some();
        let row_cy = if web_on { LIB_QUICK_Y + 33 } else { LIB_QUICK_Y + 58 };
        let icon_y = row_cy - 23;
        canvas.fill_round_rect(wx + 24, icon_y, 46, 46, 10, G_SURFACE_ALT);
        canvas.stroke_round_rect(wx + 24, icon_y, 46, 46, 10, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, if web_on { Icon::WifiOn } else { Icon::WifiOff }, wx + 24 + 12, icon_y + 12, 22, G_INK);
        let sw_x = wx + LIB_QUICK_W - 24 - 92;
        let title_fit = self.ui_fit_text("Web 传书", FS_BODY, (sw_x - 8 - (wx + 80)).max(80));
        self.ui_draw_text_ink(canvas, wx + 80, row_cy, &title_fit, FS_BODY, G_INK);
        self.draw_toggle_switch(canvas, sw_x, row_cy - 24, web_on);
        if web_on {
            let ax = wx + 24; let ay = LIB_QUICK_Y + 64; let aw = LIB_QUICK_W - 48; let ah = 42;
            canvas.fill_round_rect(ax, ay, aw, ah, 10, G_SURFACE_ALT);
            canvas.stroke_round_rect(ax, ay, aw, ah, 10, 2.0, G_BORDER_SOFT);
            let addr = self.library_web_address();
            let addr_fit = self.ui_fit_text(&addr, FS_SECONDARY, aw - 24);
            self.ui_draw_text_ink(canvas, ax + 14, ay + ah / 2, &addr_fit, FS_SECONDARY, G_INK);
        }
        self.draw_lib_quick_card(canvas, LIB_QUICK_X[2], Icon::List, "文件管理");

        // ===== 待导入文件标题与分页（按实际墨迹与「管理」按钮共用中线，避免大字号压到列表） =====
        let manage_x = sw() - 56 - 112;
        let manage_label = if self.lib_manage { "完成" } else { "管理" };
        let sec_btn_y = LIB_SEC_Y - 6;
        let sec_cy = sec_btn_y + 24;
        let sec_title = "待导入文件";
        let tw = self.ui_ink_width(sec_title, FS_ITEM_TITLE);
        self.ui_draw_text_ink(canvas, 56, sec_cy, sec_title, FS_ITEM_TITLE, G_INK);
        let cnt_label = format!("{} 本", pending_n);
        let cnt_w = self.ui_ink_width(&cnt_label, FS_SECONDARY);
        self.ui_draw_text_ink(canvas, 56 + tw + 14, sec_cy, &cnt_label, FS_SECONDARY, G_MUTED);
        self.draw_button(canvas, manage_x, sec_btn_y, 112, 48, manage_label, FS_CONTROL, self.lib_manage);
        if pages > 1 {
            let nx = manage_x - 12 - 120;
            let px = nx - 12 - 120;
            let bh = 48;
            let pager = format!("第 {}/{} 页", page + 1, pages);
            let pager_max = (px - 16 - (56 + tw + 14 + cnt_w) - 16).max(80);
            let pager_fit = self.ui_fit_text(&pager, FS_BODY, pager_max);
            let pw = self.ui_ink_width(&pager_fit, FS_BODY);
            self.ui_draw_text_ink(canvas, px - 16 - pw, sec_cy, &pager_fit, FS_BODY, G_MUTED);
            self.draw_lib_small_btn(canvas, px, sec_btn_y, 120, bh, "上一页", page > 0);
            self.draw_lib_small_btn(canvas, nx, sec_btn_y, 120, bh, "下一页", page + 1 < pages);
        } else {
            let hint = if self.lib_manage { "点文件勾选" } else { "长按文件可删除" };
            self.ui_draw_text_ink_right(canvas, manage_x - 16, sec_cy, hint, FS_SECONDARY, G_MUTED);
        }

        // ===== 待导入列表 =====
        if pending_n == 0 {
            let area_h = (LIB_CARD_Y - 16 - LIB_PAGE_LIST_TOP).max(120);
            self.draw_empty_state(canvas, 56, LIB_PAGE_LIST_TOP, sw() - 112, area_h, "没有待导入的新书",
                "把书放到 /mnt/us/books 或 /mnt/us/documents\n或点上方「选择文件导入」", G_MUTED, G_MUTED_SOFT);
        } else {
            let current_import = self.import_current_path();
            for i in 0..LIB_PAGE_ROWS {
                let idx = page * LIB_PAGE_ROWS + i;
                if idx >= pending.len() { break; }
                let p = pending[idx].clone();
                let ps = p.display().to_string();
                let y = LIB_PAGE_LIST_TOP + i as i32 * LIB_PAGE_ROW_STEP;
                draw_ui_card(canvas, 56, y, sw() - 112, LIB_PAGE_ROW_H, G_BORDER, 2.0);
                let selected = self.lib_selected.contains(&ps);
                let mut tx = 56 + 24;
                if self.lib_manage {
                    let cbx = tx;
                    let cby = y + (LIB_PAGE_ROW_H - 36) / 2;
                    if selected {
                        canvas.fill_round_rect(cbx, cby, 36, 36, 7, 0);
                        draw_icon(canvas, Icon::Check, cbx + 6, cby + 6, 24, 255);
                    } else {
                        canvas.stroke_round_rect(cbx, cby, 36, 36, 7, 2.5, G_BORDER);
                    }
                    tx += 36 + 12;
                }
                let fx = tx;
                let fy = y + (LIB_PAGE_ROW_H - 52) / 2;
                canvas.fill_round_rect(fx, fy, 52, 52, 10, G_SURFACE_ALT);
                canvas.stroke_round_rect(fx, fy, 52, 52, 10, 2.0, G_BORDER_SOFT);
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_uppercase();
                // 格式磁贴内 4 字符扩展名（如 AZW3）按宽度适度缩小字号，避免截成「A…」
                let mut ext_size = FS_CAPTION;
                while ext_size > 10 && self.ui_text_width(&ext, ext_size) as i32 > 42 { ext_size -= 1; }
                let ext_fit = self.ui_fit_text(&ext, ext_size, 44);
                self.ui_draw_text_ink_center(canvas, fx + 26, fy + 26, &ext_fit, ext_size, G_INK2);
                tx = fx + 52 + 16;
                let tag_label = "待导入";
                let tag_w = self.ui_text_width(tag_label, FS_SECONDARY) as i32 + 24;
                let tag_h = (self.ui_ink_height(tag_label, FS_SECONDARY) + 12).max(36);
                let right_w = if self.lib_manage { 20 } else { 20 + 108 + 10 + tag_w + 12 };
                let max_w = (sw() - 56 - right_w - tx).max(160);
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                let shown = self.ui_fit_text(name, FS_ITEM_TITLE, max_w);
                let name_col = if self.lib_manage && !selected { G_MUTED } else { G_INK };
                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                let mtime = p.metadata().and_then(|m| m.modified()).ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64).unwrap_or(0);
                let tstr = format_mmdd_hhmm(mtime);
                let meta = if tstr.is_empty() { format!("{} · {}", ext, human_size(size)) } else { format!("{} · {} · {}", ext, human_size(size), tstr) };
                let meta_fit = self.ui_fit_text(&meta, FS_SECONDARY, max_w);
                // 书名 + 副信息按实际墨迹高度整体居中，固定 10px 视觉间距
                let (name_cy, meta_cy) = self.ui_pair_centers(y, LIB_PAGE_ROW_H, &shown, FS_ITEM_TITLE, &meta_fit, FS_SECONDARY);
                self.ui_draw_text_ink(canvas, tx, name_cy, &shown, FS_ITEM_TITLE, name_col);
                self.ui_draw_text_ink(canvas, tx, meta_cy, &meta_fit, FS_SECONDARY, G_MUTED);
                if !self.lib_manage {
                    let importing_this = self.import_job.is_some() && current_import == ps;
                    let btn_w = 108i32;
                    let btn_h = 48i32;
                    let bx = sw() - 56 - 20 - btn_w;
                    let by = y + (LIB_PAGE_ROW_H - btn_h) / 2;
                    let tag_x = bx - 10 - tag_w;
                    let tag_y = y + (LIB_PAGE_ROW_H - tag_h) / 2;
                    canvas.fill_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 255);
                    canvas.stroke_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 2.0, G_BORDER_SOFT);
                    self.ui_draw_text_ink_center(canvas, tag_x + tag_w / 2, tag_y + tag_h / 2, tag_label, FS_SECONDARY, G_MUTED);
                    let label = if importing_this { "导入中" } else { "导入" };
                    if importing_this {
                        canvas.fill_round_rect(bx, by, btn_w, btn_h, Canvas::ui_radius(btn_w, btn_h), G_SURFACE_ALT);
                        canvas.stroke_round_rect(bx, by, btn_w, btn_h, Canvas::ui_radius(btn_w, btn_h), 2.0, G_BORDER_SOFT);
                        self.draw_centered_text(canvas, bx, by, btn_w, btn_h, label, FS_CONTROL, G_MUTED);
                    } else {
                        canvas.fill_round_rect(bx, by, btn_w, btn_h, Canvas::ui_radius(btn_w, btn_h), 0);
                        self.draw_centered_text(canvas, bx, by, btn_w, btn_h, label, FS_CONTROL, 255);
                    }
                }
            }
        }

        // ===== 书架与整理 / 批量管理 =====
        draw_ui_card(canvas, 56, LIB_CARD_Y, sw() - 112, LIB_CARD_H, G_BORDER, 2.0);
        if self.lib_manage {
            let n = self.lib_selected.len();
            self.ui_draw_text(canvas, 86, LIB_CARD_Y + 12, "批量管理", FS_BODY, G_INK);
            let row_cy = LIB_CARD_Y + 112;
            let start = page * LIB_PAGE_ROWS;
            let page_paths: Vec<String> = pending.iter().skip(start).take(LIB_PAGE_ROWS).map(|p| p.display().to_string()).collect();
            let all_sel = !page_paths.is_empty() && page_paths.iter().all(|p| self.lib_selected.contains(p));
            let btn_y = row_cy - 27;
            // 全选固定在最左边，其后为删除所选 / 导入所选，已选数量靠右
            self.draw_button(canvas, 86, btn_y, 220, 54, if all_sel { "取消全选" } else { "全选" }, FS_CONTROL, false);
            if n > 0 {
                self.draw_button(canvas, 322, btn_y, 220, 54, "删除所选", FS_CONTROL, false);
                self.draw_button(canvas, 558, btn_y, 220, 54, "导入所选", FS_CONTROL, true);
            } else {
                for (bx, label) in [(322, "删除所选"), (558, "导入所选")] {
                    canvas.fill_round_rect(bx, btn_y, 220, 54, Canvas::ui_radius(220, 54), G_SURFACE_ALT);
                    canvas.stroke_round_rect(bx, btn_y, 220, 54, Canvas::ui_radius(220, 54), 2.0, G_BORDER_SOFT);
                    self.draw_centered_text(canvas, bx, btn_y, 220, 54, label, FS_CONTROL, G_BORDER);
                }
            }
            let sel_txt = format!("已选 {} 个文件", n);
            let sel_fit = self.ui_fit_text(&sel_txt, FS_ITEM_TITLE, (sw() - 86 - 778 - 24).max(120));
            self.ui_draw_text_ink_right(canvas, sw() - 86, row_cy, &sel_fit, FS_ITEM_TITLE, G_INK);
        } else {
            let head = "书架与整理";
            let head_h = self.ui_ink_height(head, FS_BODY).max(1);
            let head_top = LIB_CARD_Y + 10;
            self.ui_draw_text_ink(canvas, 86, head_top + head_h / 2, head, FS_BODY, G_INK);
            let imp_txt = format!("已导入 {} 本", imported_count);
            let imp_h = self.ui_ink_height(&imp_txt, FS_CONTROL).max(1);
            let cy1 = (LIB_CARD_Y + 73).max(head_top + head_h + 10 + imp_h / 2);
            let btn_y = (cy1 - 27).min(LIB_CARD_Y + 108 - 54 - 4);
            self.ui_draw_text_ink(canvas, 86, cy1, &imp_txt, FS_CONTROL, G_INK);
            self.draw_button(canvas, 962, btn_y, 224, 54, "查看已导入", FS_CONTROL, false);
            canvas.fill_rect(86, LIB_CARD_Y + 108, sw() - 112 - 60, 2, G_SURFACE_ALT);
            let cy2 = LIB_CARD_Y + 143;
            self.ui_draw_text_ink(canvas, 86, cy2, "清理失效书架", FS_BODY, G_INK);
            self.draw_button(canvas, 1022, LIB_CARD_Y + 116, 164, 54, "清理", FS_CONTROL, false);
        }

        // ===== 底栏：返回书库 + 状态/提示 =====
        canvas.fill_rect(56, LIB_FOOTER_RULE_Y, sw() - 112, 2, G_SURFACE_ALT);
        let fy = SUB_BOTTOM_Y80;
        let fh = BOTTOM_ROW_H;
        canvas.fill_round_rect(56, fy, 260, fh, Canvas::ui_radius(260, fh), G_SURFACE_ALT);
        canvas.stroke_round_rect(56, fy, 260, fh, Canvas::ui_radius(260, fh), 2.0, G_BORDER);
        let back_label = "返回书库";
        let tw_ = self.ui_text_width(back_label, FS_BODY) as i32;
        let total = 26 + 8 + tw_;
        let start = 56 + (260 - total) / 2;
        draw_icon(canvas, Icon::Back, start, fy + (fh - 26) / 2, 26, G_INK);
        self.ui_draw_text_ink(canvas, start + 26 + 8, fy + fh / 2, back_label, FS_BODY, G_INK);
        let note = self.import_label().or_else(|| if self.message.is_empty() { None } else { Some(self.message.clone()) });
        if let Some(note) = note {
            let max_w = (sw() - 56 - (56 + 260 + 32) - 56).max(120);
            let note_fit = self.ui_fit_text(&note, FS_SECONDARY, max_w);
            let nw = self.ui_text_width(&note_fit, FS_SECONDARY) as i32;
            self.ui_draw_text_ink(canvas, sw() - 56 - nw, fy + fh / 2, &note_fit, FS_SECONDARY, G_INK2);
        }
        if self.lib_import_picker { self.render_library_cat_picker(canvas); }
    }

    /// 书库页「导入到分类」分类选择弹层
    fn render_library_cat_picker(&mut self, canvas: &mut Canvas) {
        const TOP: i32 = LIB_CAT_TOP;
        const ROW_STEP: i32 = 96;
        const MAX_ROWS: usize = 10;
        canvas.fill_rect(0, TOP, sw(), sh() - TOP, 255);
        canvas.fill_rect(0, TOP, sw(), 3, 170);
        self.ui_draw_text(canvas, 56, TOP + 18, "导入到分类", FS_TITLE, G_INK);
        self.draw_button(canvas, sw() - 56 - 160, TOP + 18, 160, 60, "取消", FS_CONTROL, false);
        let hint = if self.lib_selected.is_empty() {
            "未勾选文件时导入全部待导入文件".to_string()
        } else {
            format!("仅导入已勾选的 {} 个文件", self.lib_selected.len())
        };
        self.ui_draw_text_ink(canvas, 56, TOP + 84, &hint, FS_SECONDARY, G_MUTED);
        let cats = self.category_list();
        let shown_cats = cats.len().min(MAX_ROWS - 3);
        let mut items: Vec<String> = Vec::new();
        items.push("按子目录自动归类".to_string());
        items.push("未分类".to_string());
        items.extend(cats.into_iter().take(shown_cats));
        items.push("＋ 新建分类…".to_string());
        let rows_y = TOP + 104;
        for (i, label) in items.iter().enumerate() {
            self.draw_sheet_row(canvas, 56, rows_y + i as i32 * ROW_STEP, sw() - 112, 88, label, false);
        }
    }

    fn tap_library_cat_picker(&mut self, x: i32, y: i32) {
        const TOP: i32 = LIB_CAT_TOP;
        if y < TOP {
            self.lib_import_picker = false;
            self.flash = true;
            return;
        }
        if y >= TOP + 18 && y <= TOP + 78 && x >= sw() - 56 - 160 && x <= sw() - 56 {
            self.lib_import_picker = false;
            self.flash = true;
            return;
        }
        let rows_y = TOP + 104;
        if y < rows_y { return; }
        let row = ((y - rows_y) / 96) as usize;
        let ry = rows_y + row as i32 * 96;
        if y >= ry + 88 { return; }
        let cats = self.category_list();
        let shown_cats = cats.len().min(7);
        if row == 0 {
            self.lib_import_picker = false;
            self.library_import_into(None);
        } else if row == 1 {
            self.lib_import_picker = false;
            self.library_import_into(Some(String::new()));
        } else if row < 2 + shown_cats {
            let c = cats[row - 2].clone();
            self.lib_import_picker = false;
            self.library_import_into(Some(c));
        } else if row == 2 + shown_cats {
            self.lib_import_picker = false;
            self.shelf_new_kind = 4;
            self.shelf_new_book.clear();
            self.ime.clear();
            self.open_keyboard(KeyboardTarget::ShelfNewCat);
            self.flash = true;
        }
    }

    pub(super) fn tap_library_page(&mut self, x: i32, y: i32) {
        if self.lib_import_picker {
            self.tap_library_cat_picker(x, y);
            return;
        }
        // 顶栏：返回箭头 / 导入到分类
        if y < 96 {
            if x >= 32 && x < 100 {
                self.library_go_back();
                return;
            }
            if x >= sw() - 56 - 240 && x < sw() - 56 && y >= 20 && y < 76 {
                if self.import_job.is_some() {
                    self.message = "正在导入中，请稍候…".to_string();
                    self.flash = true;
                } else if self.library_pending_files().is_empty() {
                    self.message = "没有待导入的新书".to_string();
                    self.flash = true;
                } else {
                    self.lib_import_picker = true;
                    self.flash = true;
                }
                return;
            }
            return;
        }
        // 顶部统计卡按钮
        if x >= 844 && x < 1184 {
            if y >= LIB_HERO_Y + 16 && y < LIB_HERO_Y + 16 + 80 { self.library_import_all(); return; }
            if y >= LIB_HERO_Y + 108 && y < LIB_HERO_Y + 108 + 60 { self.library_rescan(); return; }
        }
        // 快捷入口三卡
        if y >= LIB_QUICK_Y && y < LIB_QUICK_Y + LIB_QUICK_H {
            if x >= LIB_QUICK_X[0] && x < LIB_QUICK_X[0] + LIB_QUICK_W {
                self.open_file_picker(PickKind::Book, Screen::Library);
                return;
            }
            if x >= LIB_QUICK_X[1] && x < LIB_QUICK_X[1] + LIB_QUICK_W {
                self.library_toggle_web();
                return;
            }
            if x >= LIB_QUICK_X[2] && x < LIB_QUICK_X[2] + LIB_QUICK_W {
                self.open_file_manage(Screen::Library);
                return;
            }
        }
        // 待导入列表：管理开关 + 分页
        let pending = self.library_pending_files();
        let pages = ((pending.len() + LIB_PAGE_ROWS - 1) / LIB_PAGE_ROWS).max(1);
        if y >= LIB_SEC_Y - 12 && y < LIB_SEC_Y + 48 {
            let manage_x = sw() - 56 - 112;
            if x >= manage_x && x < manage_x + 112 {
                self.library_toggle_manage();
                return;
            }
            if pages > 1 {
                let nx = manage_x - 12 - 120;
                let px = nx - 12 - 120;
                if x >= px && x < px + 120 {
                    if self.lib_page > 0 { self.lib_page -= 1; self.message.clear(); self.flash = true; }
                    return;
                }
                if x >= nx && x < nx + 120 {
                    if self.lib_page + 1 < pages { self.lib_page += 1; self.message.clear(); self.flash = true; }
                    return;
                }
            }
        }
        // 待导入行
        if y >= LIB_PAGE_LIST_TOP && y < LIB_PAGE_LIST_TOP + LIB_PAGE_ROWS as i32 * LIB_PAGE_ROW_STEP && x >= 56 && x <= sw() - 56 {
            let row = ((y - LIB_PAGE_LIST_TOP) / LIB_PAGE_ROW_STEP) as usize;
            let ry = LIB_PAGE_LIST_TOP + row as i32 * LIB_PAGE_ROW_STEP;
            if row < LIB_PAGE_ROWS && y < ry + LIB_PAGE_ROW_H {
                let idx = self.lib_page * LIB_PAGE_ROWS + row;
                let Some(p) = pending.get(idx).cloned() else { return; };
                let ps = p.display().to_string();
                if self.lib_manage {
                    if self.lib_selected.contains(&ps) { self.lib_selected.remove(&ps); } else { self.lib_selected.insert(ps); }
                    self.message.clear();
                    self.flash = true;
                } else if self.import_job.is_some() {
                    self.message = "正在后台导入中，请稍候…".to_string();
                    self.flash = true;
                } else {
                    self.start_import_paths(vec![p], false);
                    self.flash = true;
                }
                return;
            }
        }
        // 书架与整理 / 批量管理卡片按钮
        if y >= LIB_CARD_Y && y < LIB_CARD_Y + LIB_CARD_H && x >= 56 && x <= sw() - 56 {
            if self.lib_manage {
                let btn_y = LIB_CARD_Y + 112 - 27;
                if y >= btn_y && y < btn_y + 54 {
                    if x >= 86 && x < 306 { self.library_select_page_all(); return; }
                    if x >= 322 && x < 542 { self.library_delete_selected(); return; }
                    if x >= 558 && x < 778 { self.library_import_selected(); return; }
                }
            } else {
                if y >= LIB_CARD_Y + 46 && y < LIB_CARD_Y + 46 + 54 && x >= 962 && x < 962 + 224 {
                    self.library_view_imported();
                    return;
                }
                if y >= LIB_CARD_Y + 116 && y < LIB_CARD_Y + 116 + 54 && x >= 1022 && x < 1022 + 164 {
                    self.library_clean_stale();
                    return;
                }
            }
        }
        // 底栏返回书库
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H && x >= 56 && x < 316 {
            self.library_go_back();
        }
    }
}
