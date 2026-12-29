use super::*;
use std::path::PathBuf;

const LIB_HERO_Y: i32 = 118;
const LIB_HERO_H: i32 = 272;
const LIB_QUICK_Y: i32 = 414;
const LIB_QUICK_W: i32 = 376;
const LIB_QUICK_H: i32 = 168;
const LIB_QUICK_X: [i32; 3] = [56, 448, 840];
const LIB_SEC_Y: i32 = 604;
const LIB_CARD_Y: i32 = 1144;
const LIB_CARD_H: i32 = 300;
const LIB_NOTE_Y: i32 = 1474;
const LIB_FOOTER_RULE_Y: i32 = 1568;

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
        let start = self.lib_page * LIB_ROWS;
        let paths: Vec<String> = pending.iter().skip(start).take(LIB_ROWS).map(|p| p.display().to_string()).collect();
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
        let stale: Vec<String> = self.books.iter().filter(|b| !b.is_online && b.source_path.starts_with("/mnt/us/books/") && !std::path::Path::new(&b.source_path).is_file()).map(|b| b.id.clone()).collect();
        if stale.is_empty() {
            self.message = "没有失效的书架记录".to_string();
            self.flash = true;
        } else {
            self.dialog = Some(Dialog {
                text: format!("清理失效书架 {} 本？", stale.len()),
                detail: "原文件已不在 /mnt/us/books，仅移出书架".to_string(),
                action: DialogAction::RemoveBooks(stale),
            });
            self.flash = false;
        }
    }

    pub(super) fn library_longpress(&mut self, x: i32, y: i32) {
        if x < 56 || x > sw() - 56 || y < LIB_LIST_TOP || y >= LIB_LIST_TOP + LIB_ROWS as i32 * LIB_ROW_STEP { return; }
        let row = ((y - LIB_LIST_TOP) / LIB_ROW_STEP) as usize;
        let ry = LIB_LIST_TOP + row as i32 * LIB_ROW_STEP;
        if row >= LIB_ROWS || y >= ry + LIB_ROW_H { return; }
        if self.import_job.is_some() {
            self.message = "正在后台导入中，暂不可删除文件".to_string();
            self.flash = true;
            return;
        }
        let pending = self.library_pending_files();
        let idx = self.lib_page * LIB_ROWS + row;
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

    fn draw_lib_quick_card(&mut self, canvas: &mut Canvas, x: i32, icon: Icon, title: &str, sub: &str, hint: &str) {
        draw_ui_card(canvas, x, LIB_QUICK_Y, LIB_QUICK_W, LIB_QUICK_H, G_BORDER, 2.0);
        canvas.fill_round_rect(x + 24, LIB_QUICK_Y + 22, 50, 50, 10, G_SURFACE_ALT);
        canvas.stroke_round_rect(x + 24, LIB_QUICK_Y + 22, 50, 50, 10, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, icon, x + 24 + 13, LIB_QUICK_Y + 22 + 13, 24, G_INK);
        let tfit = self.ui_fit_text(title, FS_BODY, LIB_QUICK_W - 88 - 24);
        self.ui_draw_text_ink(canvas, x + 88, LIB_QUICK_Y + 47, &tfit, FS_BODY, G_INK);
        let sfit = self.ui_fit_text(sub, FS_SECONDARY, LIB_QUICK_W - 48);
        self.ui_draw_text_ink(canvas, x + 24, LIB_QUICK_Y + 96, &sfit, FS_SECONDARY, G_MUTED);
        let hfit = self.ui_fit_text(hint, FS_CAPTION, LIB_QUICK_W - 48);
        self.ui_draw_text_ink(canvas, x + 24, LIB_QUICK_Y + 135, &hfit, FS_CAPTION, G_MUTED_SOFT);
    }

    pub(super) fn render_library_page(&mut self, canvas: &mut Canvas) {
        let (pending, _total_files, imported_count) = self.library_counts();
        let pending_n = pending.len();
        let pages = ((pending_n + LIB_ROWS - 1) / LIB_ROWS).max(1);
        if self.lib_page >= pages { self.lib_page = pages - 1; }
        let page = self.lib_page;

        // ===== 顶栏：返回箭头 + 标题 + 在架/已导入 + 管理 =====
        draw_icon(canvas, Icon::Back, 48, 32, 34, G_INK);
        self.ui_font.draw_text(canvas, 100, 22, "书库", FS_TITLE, G_INK);
        let manage_x = sw() - 56 - 160;
        let meta = format!("{} 本在架 · {} 本已导入", self.books.len(), imported_count);
        let meta_fit = self.ui_fit_text(&meta, FS_BODY, (manage_x - 24 - 100 - 90).max(120));
        let mw = self.ui_text_width(&meta_fit, FS_SECONDARY) as i32;
        self.ui_draw_text(canvas, manage_x - 24 - mw, 32, &meta_fit, FS_SECONDARY, G_MUTED);
        let manage_label = if self.lib_manage { "完成" } else { "管理" };
        self.draw_button(canvas, manage_x, 16, 160, 64, manage_label, FS_CONTROL, self.lib_manage);
        canvas.fill_rect(56, 94, sw() - 112, 2, G_BORDER_SOFT);

        // ===== 顶部统计卡 =====
        let hx = 56i32;
        let hw = sw() - 112;
        draw_ui_card(canvas, hx, LIB_HERO_Y, hw, LIB_HERO_H, G_BORDER, 2.0);
        let cnt_s = pending_n.to_string();
        self.ui_font.draw_text(canvas, hx + 36, LIB_HERO_Y + 22, &cnt_s, FS_DISPLAY, G_INK);
        let cnt_w = self.ui_font.text_width(&cnt_s, 80) as i32;
        self.ui_draw_text(canvas, hx + 36 + cnt_w + 14, LIB_HERO_Y + 66, "本新书待导入", FS_BODY, G_INK);
        let scan = if self.lib_scan_ts > 0 { format!(" · 上次扫描 {}", format_mmdd_hhmm(self.lib_scan_ts)) } else { String::new() };
        let line1 = format!("扫描目录 /mnt/us/books{}", scan);
        let line1_fit = self.ui_fit_text(&line1, FS_SECONDARY, 728);
        self.ui_draw_text(canvas, hx + 36, LIB_HERO_Y + 164, &line1_fit, FS_SECONDARY, G_MUTED);
        let line2 = "TXT / EPUB / HTML / MOBI / AZW3 / PDF · 自动跳过已导入";
        let line2_fit = self.ui_fit_text(line2, FS_SECONDARY, 728);
        self.ui_draw_text(canvas, hx + 36, LIB_HERO_Y + 208, &line2_fit, FS_SECONDARY, G_MUTED_SOFT);
        let bx = hx + hw - 32 - 340;
        let importing = self.import_job.is_some();
        let primary_label = if importing { "正在导入…" } else { "一键导入新书" };
        self.draw_lib_primary_btn(canvas, bx, LIB_HERO_Y + 42, 340, 88, primary_label, pending_n > 0 && !importing);
        self.draw_button(canvas, bx, LIB_HERO_Y + 150, 340, 68, "重新扫描目录", FS_CONTROL, false);

        // ===== 三个快捷入口 =====
        self.draw_lib_quick_card(canvas, LIB_QUICK_X[0], Icon::Plus, "选择文件导入", "从 /mnt/us 选择文件", "TXT · EPUB · HTML · MOBI · AZW3 · PDF");

        // Web 传书：开关卡，开启时同框下方显示地址
        let wx = LIB_QUICK_X[1];
        draw_ui_card(canvas, wx, LIB_QUICK_Y, LIB_QUICK_W, LIB_QUICK_H, G_BORDER, 2.0);
        canvas.fill_round_rect(wx + 24, LIB_QUICK_Y + 22, 50, 50, 10, G_SURFACE_ALT);
        canvas.stroke_round_rect(wx + 24, LIB_QUICK_Y + 22, 50, 50, 10, 2.0, G_BORDER_SOFT);
        let web_on = self.web.is_some();
        draw_icon(canvas, if web_on { Icon::WifiOn } else { Icon::WifiOff }, wx + 24 + 13, LIB_QUICK_Y + 22 + 13, 24, G_INK);
        let sw_x = wx + LIB_QUICK_W - 24 - 92;
        let title_fit = self.ui_fit_text("Web 传书", FS_BODY, (sw_x - 12 - (wx + 88)).max(80));
        self.ui_draw_text_ink(canvas, wx + 88, LIB_QUICK_Y + 47, &title_fit, FS_BODY, G_INK);
        self.draw_toggle_switch(canvas, sw_x, LIB_QUICK_Y + 23, web_on);
        if web_on {
            let ax = wx + 24; let ay = LIB_QUICK_Y + 84; let aw = LIB_QUICK_W - 48; let ah = 46;
            canvas.fill_round_rect(ax, ay, aw, ah, 10, G_SURFACE_ALT);
            canvas.stroke_round_rect(ax, ay, aw, ah, 10, 2.0, G_BORDER_SOFT);
            let addr = self.library_web_address();
            let addr_fit = self.ui_fit_text(&addr, FS_SECONDARY, aw - 24);
            self.ui_draw_text_ink(canvas, ax + 14, ay + ah / 2, &addr_fit, FS_SECONDARY, G_INK);
            let hint = self.ui_fit_text("浏览器访问此地址即可传书", FS_SECONDARY, aw);
            self.ui_draw_text_ink(canvas, wx + 24, LIB_QUICK_Y + 149, &hint, FS_SECONDARY, G_MUTED);
        } else {
            let h1 = self.ui_fit_text("点击开关开启 Web 传书", FS_SECONDARY, LIB_QUICK_W - 48);
            self.ui_draw_text_ink(canvas, wx + 24, LIB_QUICK_Y + 105, &h1, FS_SECONDARY, G_MUTED);
            let h2 = self.ui_fit_text("浏览器访问设备地址即可传书", FS_SECONDARY, LIB_QUICK_W - 48);
            self.ui_draw_text_ink(canvas, wx + 24, LIB_QUICK_Y + 139, &h2, FS_SECONDARY, G_MUTED_SOFT);
        }

        self.draw_lib_quick_card(canvas, LIB_QUICK_X[2], Icon::List, "文件管理", "整理与删除文件", "浏览 /mnt/us 目录");

        // ===== 待导入文件标题与分页 =====
        self.ui_font.draw_text(canvas, 56, LIB_SEC_Y, "待导入文件", FS_ITEM_TITLE, G_INK);
        let tw = self.ui_font.text_width("待导入文件", FS_ITEM_TITLE) as i32;
        self.ui_draw_text(canvas, 56 + tw + 14, LIB_SEC_Y + 10, &format!("{} 本", pending_n), FS_SECONDARY, G_MUTED);
        if pages > 1 {
            let nx = sw() - 56 - 120;
            let px = nx - 12 - 120;
            let by = 598;
            let bh = 52;
            let pager = format!("第 {}/{} 页", page + 1, pages);
            let pw = self.ui_text_width(&pager, FS_SECONDARY) as i32;
            self.ui_draw_text_ink(canvas, px - 16 - pw, by + bh / 2, &pager, FS_SECONDARY, G_MUTED);
            self.draw_lib_small_btn(canvas, px, by, 120, bh, "上一页", page > 0);
            self.draw_lib_small_btn(canvas, nx, by, 120, bh, "下一页", page + 1 < pages);
        } else {
            let hint = if self.lib_manage { "点文件勾选" } else { "长按文件可删除" };
            let hw_ = self.ui_text_width(hint, FS_SECONDARY) as i32;
            self.ui_draw_text(canvas, sw() - 56 - hw_, LIB_SEC_Y + 8, hint, FS_SECONDARY, G_MUTED);
        }

        // ===== 待导入列表 =====
        if pending_n == 0 {
            let area_h = (LIB_CARD_Y - 20 - LIB_LIST_TOP).max(120);
            self.draw_empty_state(canvas, 56, LIB_LIST_TOP, sw() - 112, area_h, "没有待导入的新书",
                "把 TXT / EPUB / HTML / MOBI / AZW3 / PDF 放到 /mnt/us/books\n或点上方「选择文件导入」", G_MUTED, G_MUTED_SOFT);
        } else {
            let current_import = self.import_current_path();
            for i in 0..LIB_ROWS {
                let idx = page * LIB_ROWS + i;
                if idx >= pending.len() { break; }
                let p = pending[idx].clone();
                let ps = p.display().to_string();
                let y = LIB_LIST_TOP + i as i32 * LIB_ROW_STEP;
                draw_ui_card(canvas, 56, y, sw() - 112, LIB_ROW_H, G_BORDER, 2.0);
                let selected = self.lib_selected.contains(&ps);
                let mut tx = 56 + 24;
                if self.lib_manage {
                    let cbx = tx;
                    let cby = y + (LIB_ROW_H - 40) / 2;
                    if selected {
                        canvas.fill_round_rect(cbx, cby, 40, 40, 8, 0);
                        draw_icon(canvas, Icon::Check, cbx + 6, cby + 6, 28, 255);
                    } else {
                        canvas.stroke_round_rect(cbx, cby, 40, 40, 8, 2.5, G_BORDER);
                    }
                    tx += 40 + 14;
                }
                let fx = tx;
                let fy = y + (LIB_ROW_H - 58) / 2;
                canvas.fill_round_rect(fx, fy, 58, 58, 10, G_SURFACE_ALT);
                canvas.stroke_round_rect(fx, fy, 58, 58, 10, 2.0, G_BORDER_SOFT);
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_uppercase();
                let ext_fit = self.ui_fit_text(&ext, FS_CAPTION, 48);
                let ew = self.ui_text_width(&ext_fit, FS_CAPTION ) as i32;
                self.ui_draw_text_ink(canvas, fx + (58 - ew) / 2, fy + 29, &ext_fit, FS_CAPTION, G_INK2);
                tx = fx + 58 + 20;
                let right_w = if self.lib_manage { 24 } else { 24 + 116 + 12 + 92 + 16 };
                let max_w = (sw() - 56 - right_w - tx).max(160);
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                let shown = self.ui_fit_text(name, FS_ITEM_TITLE, max_w);
                let name_col = if self.lib_manage && !selected { G_MUTED } else { G_INK };
                self.ui_draw_text(canvas, tx, y + 28, &shown, FS_ITEM_TITLE, name_col);
                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                let mtime = p.metadata().and_then(|m| m.modified()).ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64).unwrap_or(0);
                let tstr = format_mmdd_hhmm(mtime);
                let meta = if tstr.is_empty() { format!("{} · {}", ext, human_size(size)) } else { format!("{} · {} · {}", ext, human_size(size), tstr) };
                let meta_fit = self.ui_fit_text(&meta, FS_BODY, max_w);
                self.ui_draw_text(canvas, tx, y + 84, &meta_fit, FS_SECONDARY, G_MUTED);
                if !self.lib_manage {
                    let importing_this = self.import_job.is_some() && current_import == ps;
                    let btn_w = 116i32;
                    let btn_h = 52i32;
                    let bx = sw() - 56 - 24 - btn_w;
                    let by = y + (LIB_ROW_H - btn_h) / 2;
                    let tag_w = 92i32;
                    let tag_x = bx - 12 - tag_w;
                    let tag_y = y + (LIB_ROW_H - 40) / 2;
                    canvas.fill_round_rect(tag_x, tag_y, tag_w, 40, 20, 255);
                    canvas.stroke_round_rect(tag_x, tag_y, tag_w, 40, 20, 2.0, G_BORDER_SOFT);
                    let tl = "待导入";
                    let tlw = self.ui_text_width(tl, FS_SECONDARY) as i32;
                    self.ui_draw_text_ink(canvas, tag_x + (tag_w - tlw) / 2, tag_y + 20, tl, FS_SECONDARY, G_MUTED);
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
            self.ui_draw_text(canvas, 86, LIB_CARD_Y + 28, "批量管理", FS_BODY, G_INK);
            self.ui_draw_text(canvas, 86, LIB_CARD_Y + 76, "勾选要删除的待导入文件，删除后不可恢复", FS_CONTROL, G_MUTED);
            self.ui_draw_text(canvas, 86, LIB_CARD_Y + 134, &format!("已选 {} 个文件", n), FS_ITEM_TITLE, G_INK);
            let start = page * LIB_ROWS;
            let page_paths: Vec<String> = pending.iter().skip(start).take(LIB_ROWS).map(|p| p.display().to_string()).collect();
            let all_sel = !page_paths.is_empty() && page_paths.iter().all(|p| self.lib_selected.contains(p));
            let btn_y = LIB_CARD_Y + 196;
            self.draw_button(canvas, 730, btn_y, 220, 66, if all_sel { "取消全选" } else { "全选本页" }, FS_CONTROL, false);
            if n > 0 {
                self.draw_button(canvas, 966, btn_y, 220, 66, "删除所选", FS_CONTROL, true);
            } else {
                canvas.fill_round_rect(966, btn_y, 220, 66, Canvas::ui_radius(220, 66), G_SURFACE_ALT);
                canvas.stroke_round_rect(966, btn_y, 220, 66, Canvas::ui_radius(220, 66), 2.0, G_BORDER_SOFT);
                self.draw_centered_text(canvas, 966, btn_y, 220, 66, "删除所选", FS_CONTROL, G_BORDER);
            }
        } else {
            self.ui_draw_text(canvas, 86, LIB_CARD_Y + 28, "书架与整理", FS_BODY, G_INK);
            let cy1 = LIB_CARD_Y + 102;
            self.ui_draw_text_ink(canvas, 86, cy1, &format!("已导入 {} 本", imported_count), FS_CONTROL, G_INK);
            self.ui_draw_text_ink(canvas, 86, cy1 + 34, "在书架「书库」中查看或管理", FS_SECONDARY, G_MUTED);
            self.draw_button(canvas, 962, LIB_CARD_Y + 69, 224, 66, "查看已导入", FS_CONTROL, false);
            canvas.fill_rect(86, LIB_CARD_Y + 170, sw() - 112 - 60, 2, G_SURFACE_ALT);
            let cy2 = LIB_CARD_Y + 214;
            self.ui_draw_text_ink(canvas, 86, cy2, "清理失效书架", FS_BODY, G_INK);
            self.ui_draw_text_ink(canvas, 86, cy2 + 34, "原文件已不在 /mnt/us/books 的记录", FS_SECONDARY, G_MUTED);
            self.draw_button(canvas, 1022, LIB_CARD_Y + 181, 164, 66, "清理", FS_CONTROL, false);
        }

        // ===== 状态/提示行 =====
        let import_lbl = self.import_label();
        let (note, note_col) = if let Some(lbl) = import_lbl {
            (lbl, G_INK2)
        } else if !self.message.is_empty() {
            (self.message.clone(), G_INK2)
        } else {
            ("导入后自动加入书架「书库」· 原文件保留在 /mnt/us/books".to_string(), G_MUTED)
        };
        let note_fit = self.ui_fit_text(&note, FS_SECONDARY, sw() - 112);
        self.ui_draw_text(canvas, 56, LIB_NOTE_Y, &note_fit, FS_SECONDARY, note_col);

        // ===== 底栏：返回书库 + 目录说明 =====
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
        let foot = "扫描目录 /mnt/us/books · 支持 TXT / EPUB / HTML / MOBI / AZW3 / PDF";
        let foot_fit = self.ui_fit_text(foot, FS_SECONDARY, sw() - 56 - (56 + 260 + 32) - 56);
        let fw = self.ui_text_width(&foot_fit, FS_SECONDARY) as i32;
        self.ui_draw_text_ink(canvas, sw() - 56 - fw, fy + fh / 2, &foot_fit, FS_SECONDARY, G_MUTED);
    }

    pub(super) fn tap_library_page(&mut self, x: i32, y: i32) {
        // 顶栏：返回箭头 / 管理
        if y < 96 {
            if x >= 32 && x < 100 {
                self.library_go_back();
                return;
            }
            let manage_x = sw() - 56 - 160;
            if x >= manage_x && x <= sw() - 56 && y >= 12 && y <= 84 {
                self.library_toggle_manage();
                return;
            }
            return;
        }
        // 顶部统计卡按钮
        if x >= 844 && x < 1184 {
            if y >= 160 && y < 248 { self.library_import_all(); return; }
            if y >= 268 && y < 336 { self.library_rescan(); return; }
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
        // 待导入列表分页
        let pending = self.library_pending_files();
        let pages = ((pending.len() + LIB_ROWS - 1) / LIB_ROWS).max(1);
        if pages > 1 && y >= 594 && y < 650 {
            let nx = sw() - 56 - 120;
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
        // 待导入行
        if y >= LIB_LIST_TOP && y < LIB_LIST_TOP + LIB_ROWS as i32 * LIB_ROW_STEP && x >= 56 && x <= sw() - 56 {
            let row = ((y - LIB_LIST_TOP) / LIB_ROW_STEP) as usize;
            let ry = LIB_LIST_TOP + row as i32 * LIB_ROW_STEP;
            if row < LIB_ROWS && y < ry + LIB_ROW_H {
                let idx = self.lib_page * LIB_ROWS + row;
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
                let btn_y = LIB_CARD_Y + 196;
                if y >= btn_y && y < btn_y + 66 {
                    if x >= 730 && x < 950 { self.library_select_page_all(); return; }
                    if x >= 966 && x < 1186 { self.library_delete_selected(); return; }
                }
            } else {
                if y >= LIB_CARD_Y + 69 && y < LIB_CARD_Y + 69 + 66 && x >= 962 && x < 962 + 224 {
                    self.library_view_imported();
                    return;
                }
                if y >= LIB_CARD_Y + 181 && y < LIB_CARD_Y + 181 + 66 && x >= 1022 && x < 1022 + 164 {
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
