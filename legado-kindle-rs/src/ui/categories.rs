use super::*;

const CAT_ROWS: usize = 8;
const CAT_LIST_TOP: i32 = 184;
const CAT_ROW_STEP: i32 = 150;
const CAT_ROW_H: i32 = 138;
const CAT_RENAME_W: i32 = 140;
const CAT_DELETE_W: i32 = 128;
const CAT_BTN_H: i32 = 60;

/// 分类列表：配置中显式创建的分类（保持顺序） ∪ 书架上已有书籍的非空分类（按名称排序去重）。
fn merge_category_list(config_cats: &[String], book_cats: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in config_cats {
        let name = c.trim();
        if name.is_empty() { continue; }
        if !out.iter().any(|x| x == name) { out.push(name.to_string()); }
    }
    let mut extra: Vec<String> = Vec::new();
    for c in book_cats {
        let name = c.trim();
        if name.is_empty() { continue; }
        if out.iter().any(|x| x == name) || extra.iter().any(|x| x == name) { continue; }
        extra.push(name.to_string());
    }
    extra.sort();
    out.extend(extra);
    out
}

impl App {
    pub(super) fn category_list(&self) -> Vec<String> {
        let book_cats: Vec<String> = self.books.iter().map(|b| b.category.clone()).collect();
        merge_category_list(&self.config.lib_categories, &book_cats)
    }

    fn cat_hint_lines(&mut self) -> Vec<String> {
        let hint = "点分类行或「重命名」修改名称，点「删除」移除分类；删除后书籍归入未分类";
        let mut lines = self.ui_wrap_text(hint, FS_BODY, (sw() - 112) as usize);
        if lines.len() > 2 {
            lines.truncate(2);
            if let Some(last) = lines.last_mut() {
                *last = self.ui_fit_text(&format!("{}…", last), FS_BODY, sw() - 112);
            }
        }
        lines
    }

    fn cat_list_top(&mut self) -> i32 {
        let lb_body = self.ui_line_box(FS_BODY);
        let n = self.cat_hint_lines().len().max(1) as i32;
        112 + n * lb_body.height + 12
    }

    pub(super) fn category_manage_focus_last(&mut self) {
        let n = self.category_list().len();
        if n > 0 { self.cat_manage_page = (n - 1) / CAT_ROWS; }
    }

    pub(super) fn open_category_manage(&mut self) {
        self.shelf_sheet = None;
        self.cat_manage_page = 0;
        self.message.clear();
        self.screen = Screen::CategoryManage;
        self.flash = true;
    }

    pub(super) fn rename_category(&mut self, old: &str, new: &str) {
        let old = old.trim();
        let new = new.trim();
        if old.is_empty() || new.is_empty() || old == new {
            self.message.clear();
            self.flash = true;
            return;
        }
        if self.category_list().iter().any(|c| c == new) {
            self.message = format!("分类「{}」已存在", truncate(new, 12));
            self.flash = true;
            return;
        }
        let mut changed = false;
        for c in self.config.lib_categories.iter_mut() {
            if c == old { *c = new.to_string(); changed = true; }
        }
        if changed { self.store.save_config(&self.config); }
        let mut lib = self.store.load_library();
        let mut moved = 0usize;
        for b in lib.iter_mut() {
            if b.category == old {
                b.category = new.to_string();
                b.category_manual = true;
                moved += 1;
            }
        }
        if moved > 0 { self.store.save_library(&lib); self.books = lib; }
        if self.shelf_cat_kind == 3 && self.shelf_cat_name == old { self.shelf_cat_name = new.to_string(); }
        self.message = format!("已重命名分类 {} → {}", truncate(old, 10), truncate(new, 10));
        self.flash = true;
    }

    pub(super) fn delete_category(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() { return; }
        let before = self.config.lib_categories.len();
        self.config.lib_categories.retain(|c| c.trim() != name);
        if self.config.lib_categories.len() != before { self.store.save_config(&self.config); }
        let mut lib = self.store.load_library();
        let mut moved = 0usize;
        for b in lib.iter_mut() {
            if b.category.trim() == name {
                b.category.clear();
                b.category_manual = true;
                moved += 1;
            }
        }
        if moved > 0 { self.store.save_library(&lib); self.books = lib; }
        if self.shelf_cat_kind == 3 && self.shelf_cat_name.trim() == name {
            self.shelf_cat_kind = 0;
            self.shelf_cat_name.clear();
            self.shelf_page = 0;
        }
        let total = self.category_list().len();
        let pages = ((total + CAT_ROWS - 1) / CAT_ROWS).max(1);
        if self.cat_manage_page >= pages { self.cat_manage_page = pages - 1; }
        self.message = if moved > 0 {
            format!("已删除分类 {}，{} 本书归为未分类", truncate(name, 12), moved)
        } else {
            format!("已删除分类 {}", truncate(name, 12))
        };
        self.flash = true;
    }

    pub(super) fn render_category_manage(&mut self, canvas: &mut Canvas) {
        let cats = self.category_list();
        let total = cats.len();
        let pages = ((total + CAT_ROWS - 1) / CAT_ROWS).max(1);
        if self.cat_manage_page >= pages { self.cat_manage_page = pages - 1; }
        let page = self.cat_manage_page;
        self.render_header(canvas, "分类管理", &format!("{} 个分类", total));
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let hint_lines = self.cat_hint_lines();
        for (i, line) in hint_lines.iter().enumerate() {
            self.ui_draw_text_baseline(canvas, 56, 112 + i as i32 * lb_body.height + lb_body.ascent, line, FS_BODY, G_MUTED);
        }
        let list_top = self.cat_list_top();
        if total == 0 {
            let area_h = (SUB_BOTTOM_Y80 - list_top - 24).max(200);
            self.draw_empty_state(canvas, 56, list_top, sw() - 112, area_h, "暂无分类", "点下方「新建分类」添加；创建后可在书库中给书籍设置分类", 85, 85);
        } else {
            let btn_h = (lb_item.height + 16).max(60).max(self.ui_line_box(FS_CONTROL).height + 16);
            for i in 0..CAT_ROWS {
                let idx = page * CAT_ROWS + i;
                if idx >= cats.len() { break; }
                let name = cats[idx].clone();
                let n = self.books.iter().filter(|b| b.category == name).count();
                let y = list_top + i as i32 * CAT_ROW_STEP;
                draw_ui_card(canvas, 56, y, sw() - 112, CAT_ROW_H, G_BORDER, 2.0);
                let del_x = sw() - 56 - 24 - CAT_DELETE_W;
                let ren_x = del_x - 12 - CAT_RENAME_W;
                let max_w = (ren_x - 24 - 84).max(160);
                let shown = self.ui_fit_text(&name, FS_ITEM_TITLE, max_w);
                let meta = self.ui_fit_text(&format!("{} 本书", n), FS_SECONDARY, max_w);
                self.ui_draw_pair_lines(canvas, 84, y, CAT_ROW_H, &shown, FS_ITEM_TITLE, G_INK, &meta, FS_SECONDARY, G_MUTED);
                let by = y + (CAT_ROW_H - btn_h) / 2;
                self.draw_button(canvas, ren_x, by, CAT_RENAME_W, btn_h, "重命名", FS_CONTROL, false);
                self.draw_button(canvas, del_x, by, CAT_DELETE_W, btn_h, "删除", FS_CONTROL, false);
            }
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        self.draw_button(canvas, 56, py, 260, bh, "返回", FS_CONTROL, false);
        self.draw_button(canvas, 340, py, 260, bh, "新建分类", FS_CONTROL, true);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_CONTROL, false);
        let pinfo = format!("第 {}/{} 页", page + 1, pages);
        self.draw_bottom_info(canvas, &pinfo, FS_CAPTION, G_MUTED, 600, 800, py, bh);
        if !self.message.is_empty() {
            let m = truncate(&self.message, 52);
            self.ui_draw_text_centered(canvas, 56, 1524, sw() - 112, 40, &m, FS_SECONDARY, G_MUTED);
        }
    }

    pub(super) fn tap_category_manage(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Shelf;
            self.shelf_filter = 0;
            self.message.clear();
            self.flash = true;
            return;
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 340 && x < 600 {
                self.shelf_new_kind = 3;
                self.shelf_new_book.clear();
                self.ime.clear();
                self.open_keyboard(KeyboardTarget::ShelfNewCat);
            } else if x >= 800 && x < 1000 {
                if self.cat_manage_page > 0 { self.cat_manage_page -= 1; self.flash = true; }
            } else if x >= 1016 && x < 1216 {
                let pages = ((self.category_list().len() + CAT_ROWS - 1) / CAT_ROWS).max(1);
                if self.cat_manage_page + 1 < pages { self.cat_manage_page += 1; self.flash = true; }
            }
            return;
        }
        let list_top = self.cat_list_top();
        let btn_h = (self.ui_line_box(FS_ITEM_TITLE).height + 16).max(60).max(self.ui_line_box(FS_CONTROL).height + 16);
        if x >= 56 && x < sw() - 56 && y >= list_top && y < list_top + CAT_ROWS as i32 * CAT_ROW_STEP {
            let i = ((y - list_top) / CAT_ROW_STEP) as usize;
            let ry = list_top + i as i32 * CAT_ROW_STEP;
            if i < CAT_ROWS && y < ry + CAT_ROW_H {
                let cats = self.category_list();
                let idx = self.cat_manage_page * CAT_ROWS + i;
                let Some(name) = cats.get(idx).cloned() else { return };
                let del_x = sw() - 56 - 24 - CAT_DELETE_W;
                let by = ry + (CAT_ROW_H - btn_h) / 2;
                if y >= by && y < by + btn_h && x >= del_x && x < del_x + CAT_DELETE_W {
                    let n = self.books.iter().filter(|b| b.category == name).count();
                    let detail = if n > 0 { format!("删除后 {} 本书将归为未分类", n) } else { "删除后不可恢复".to_string() };
                    self.dialog = Some(Dialog {
                        text: format!("删除分类「{}」？", truncate(&name, 14)),
                        detail,
                        action: DialogAction::DeleteCategory(name),
                    });
                    self.flash = false;
                    return;
                }
                self.shelf_new_kind = 5;
                self.shelf_new_book = name.clone();
                self.ime.clear();
                self.ime.set_text(name);
                self.ime.ascii = false;
                self.open_keyboard(KeyboardTarget::ShelfNewCat);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::merge_category_list;

    #[test]
    fn merged_categories_keep_config_order_then_sorted_book_categories() {
        let cfg = vec!["历史".to_string(), " 科幻 ".to_string(), "历史".to_string(), "".to_string()];
        let books = vec!["历史".to_string(), "悬疑".to_string(), "传记".to_string(), "科幻".to_string(), "悬疑".to_string(), "".to_string()];
        assert_eq!(merge_category_list(&cfg, &books), vec!["历史", "科幻", "传记", "悬疑"]);
        assert!(merge_category_list(&[], &[]).is_empty());
    }
}
