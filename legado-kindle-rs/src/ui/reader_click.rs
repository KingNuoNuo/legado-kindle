//! 阅读页「更多 → 点击区域设置」：九宫格动作映射（对齐 legado-eink）。
//!
//! 入口在「正文更多 → 操作」；设置页 3×3 九格，直接显示每格当前动作；
//! 轻点格子从底部弹出两列 13 项动作选择面板，选中即保存并返回。
//! 设计稿见 design/reader-click-region.html / .png。
use super::*;
use crate::icon::{draw as icon_draw, Icon};
use crate::model::CLICK_ACTIONS_DEFAULT;

/// 九宫格格子名称，下标顺序：左上、上中、右上、左中、正中、右中、左下、下中、右下
const ZONE_NAMES: [&str; 9] = ["左上", "上中", "右上", "左中", "正中", "右中", "左下", "下中", "右下"];

/// 动作定义：value 对齐 legado-eink，available=false 表示本机暂不支持（朗读）
struct ClickActionDef {
    value: i8,
    label: &'static str,
    available: bool,
}

const CLICK_ACTIONS: [ClickActionDef; 13] = [
    ClickActionDef { value: -1, label: "无操作", available: true },
    ClickActionDef { value: 0, label: "菜单", available: true },
    ClickActionDef { value: 1, label: "下一页", available: true },
    ClickActionDef { value: 2, label: "上一页", available: true },
    ClickActionDef { value: 3, label: "下一章", available: true },
    ClickActionDef { value: 4, label: "上一章", available: true },
    ClickActionDef { value: 5, label: "朗读上一段", available: false },
    ClickActionDef { value: 6, label: "朗读下一段", available: false },
    ClickActionDef { value: 7, label: "添加书签", available: true },
    ClickActionDef { value: 8, label: "编辑内容", available: true },
    ClickActionDef { value: 9, label: "替换(启用/禁用)", available: true },
    ClickActionDef { value: 10, label: "目录", available: true },
    ClickActionDef { value: 11, label: "全文搜索", available: true },
];

fn action_label(value: i8) -> &'static str {
    CLICK_ACTIONS.iter().find(|d| d.value == value).map(|d| d.label).unwrap_or("无操作")
}

/// 九宫格布局（与设计稿一致：56px 页边距、格间距 22px、372×424 卡片）
const GRID_X: i32 = 56;
const GRID_Y: i32 = 192;
const CELL_W: i32 = 372;
const CELL_H: i32 = 424;
const CELL_GAP: i32 = 22;

fn zone_cell_rect(zone: usize) -> (i32, i32, i32, i32) {
    let col = (zone % 3) as i32;
    let row = (zone / 3) as i32;
    (GRID_X + col * (CELL_W + CELL_GAP), GRID_Y + row * (CELL_H + CELL_GAP), CELL_W, CELL_H)
}

/// 动作选择底部面板几何（底部贴边 26px；无约束 830 高，唯一菜单约束带提示条 856 高）
const SHEET_W: i32 = 1160;
const SHEET_BOTTOM: i32 = 26;
const SHEET_PAD_X: i32 = 28;
const PICK_ITEM_W: i32 = 544;
const PICK_ITEM_H: i32 = 82;
const PICK_COL_GAP: i32 = 16;
const PICK_ROW_GAP: i32 = 10;

#[derive(Clone, Copy)]
struct PickerGeom {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rule_y: i32,
    banner: Option<(i32, i32, i32, i32)>,
    grid_y: i32,
    close: (i32, i32, i32, i32),
    footer_y: i32,
    has_footer: bool,
}


fn picker_item_rect(g: &PickerGeom, idx: usize) -> (i32, i32, i32, i32) {
    let row = (idx / 2) as i32;
    let col = (idx % 2) as i32;
    let x = g.x + SHEET_PAD_X + col * (PICK_ITEM_W + PICK_COL_GAP);
    let y = g.grid_y + row * (PICK_ITEM_H + PICK_ROW_GAP);
    (x, y, PICK_ITEM_W, PICK_ITEM_H)
}

/// 恢复默认确认框（880×470 居中）
fn reset_dialog_rect() -> (i32, i32, i32, i32) {
    let w = 880;
    let h = 470;
    ((sw() - w) / 2, (sh() - h) / 2, w, h)
}

fn reset_dialog_button_rects(x: i32, y: i32, w: i32, h: i32) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let bw = (w - 64 - 20) / 2;
    let bh = 88;
    let by = y + h - 28 - bh;
    ((x + 32, by, bw, bh), (x + 32 + bw + 20, by, bw, bh))
}

fn hit_rect(x: i32, y: i32, r: (i32, i32, i32, i32)) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

/// 命中格判定：矩形定义与优先级对齐 legado-eink（右上从 36% 起但与上中重叠，上中先判）
fn click_zone_in(x: i32, y: i32, w: i32, h: i32) -> usize {
    let x33 = w * 33 / 100;
    let x36 = w * 36 / 100;
    let x66 = w * 66 / 100;
    let y33 = h * 33 / 100;
    let y66 = h * 66 / 100;
    let inside = |x0: i32, y0: i32, x1: i32, y1: i32| x >= x0 && x < x1 && y >= y0 && y < y1;
    if inside(x33, y33, x66, y66) { return 4; }
    if inside(x33, y66, x66, h) { return 7; }
    if inside(0, y66, x33, h) { return 6; }
    if inside(x66, y66, w, h) { return 8; }
    if inside(0, y33, x33, y66) { return 3; }
    if inside(x66, y33, w, y66) { return 5; }
    if inside(0, 0, x33, y33) { return 0; }
    if inside(x33, 0, x66, y33) { return 1; }
    if inside(x36, 0, w, y33) { return 2; }
    4
}

/// 压暗整屏缓冲，模拟遮罩（仅底部面板/确认框打开时执行）
fn dim_canvas(canvas: &mut Canvas, percent: u16) {
    for p in canvas.buf.iter_mut() {
        *p = (*p as u16 * percent / 100) as u8;
    }
}

fn draw_click_action_icon(canvas: &mut Canvas, action: i8, x: i32, y: i32, size: i32, color: u8) {
    match action {
        0 => icon_draw(canvas, Icon::Menu, x, y, size, color),
        1 => icon_draw(canvas, Icon::ChevronRight, x, y, size, color),
        2 => icon_draw(canvas, Icon::ChevronLeft, x, y, size, color),
        3 => {
            let s = (size * 7) / 10;
            icon_draw(canvas, Icon::ChevronRight, x, y, s, color);
            icon_draw(canvas, Icon::ChevronRight, x + size - s, y, s, color);
        }
        4 => {
            let s = (size * 7) / 10;
            icon_draw(canvas, Icon::ChevronLeft, x, y, s, color);
            icon_draw(canvas, Icon::ChevronLeft, x + size - s, y, s, color);
        }
        5 | 6 => icon_draw(canvas, Icon::Play, x, y, size, color),
        7 => icon_draw(canvas, Icon::Bookmark, x, y, size, color),
        8 => icon_draw(canvas, Icon::Edit, x, y, size, color),
        9 => icon_draw(canvas, Icon::Refresh, x, y, size, color),
        10 => icon_draw(canvas, Icon::List, x, y, size, color),
        11 => icon_draw(canvas, Icon::Search, x, y, size, color),
        _ => icon_draw(canvas, Icon::Close, x, y, size, color),
    }
}

impl App {
    /// 动作选择底部面板几何：头部高度按当前 UI 字号的实际行高计算，避免大字号时标题与副标题重叠
    fn picker_geom(&self, unique_menu: bool) -> PickerGeom {
        let w = SHEET_W;
        let x = (sw() - w) / 2;
        let title_lh = self.ui_line_box(FS_TITLE).height;
        let sub_lh = self.ui_line_box(22).height;
        let rule_off = 20 + title_lh + 10 + sub_lh + 10;
        let h = if unique_menu {
            rule_off + 90 + 634 + 24
        } else {
            rule_off + 22 + 634 + 16 + self.ui_line_box(20).height + 18
        };
        let y = sh() - SHEET_BOTTOM - h;
        let rule_y = y + rule_off;
        let close = (x + w - SHEET_PAD_X - 126, y + 20, 126, 64);
        if unique_menu {
            let banner = (x + SHEET_PAD_X, rule_y + 18, w - SHEET_PAD_X * 2, 56);
            let grid_y = banner.1 + banner.3 + 16;
            PickerGeom { x, y, w, h, rule_y, banner: Some(banner), grid_y, close, footer_y: 0, has_footer: false }
        } else {
            let grid_y = rule_y + 22;
            PickerGeom { x, y, w, h, rule_y, banner: None, grid_y, close, footer_y: grid_y + 634 + 16, has_footer: true }
        }
    }

    fn click_zone_at(&self, x: i32, y: i32) -> usize {
        click_zone_in(x, y, sw(), sh())
    }

    fn is_unique_menu_zone(&self, zone: usize) -> bool {
        self.config.click_actions.get(zone).copied() == Some(0) && self.config.click_menu_count() == 1
    }

    // ===== 入口与状态 =====

    pub(super) fn open_reader_click_region(&mut self) {
        self.reader_click_pick = None;
        self.reader_click_reset_confirm = false;
        self.message.clear();
        self.screen = Screen::ReaderClickRegion;
        self.flash = true;
    }

    // ===== 阅读页点击分发 =====

    pub(super) fn reader_click_tap(&mut self, x: i32, y: i32) {
        let zone = self.click_zone_at(x, y);
        let action = self.config.click_actions.get(zone).copied().unwrap_or(0);
        self.reader_click_run(action);
    }

    fn reader_click_prepare_subpage(&mut self) {
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.sim_panel = false;
    }

    fn reader_click_run(&mut self, action: i8) {
        match action {
            -1 => {}
            0 => {
                if self.reader_chrome { self.set_reader_chrome(false); } else { self.set_reader_chrome(true); }
                self.flash = true;
            }
            1 => self.next_page(),
            2 => self.prev_page(),
            3 => self.reader_click_change_chapter(true),
            4 => self.reader_click_change_chapter(false),
            5 | 6 => { /* 朗读暂未支持 */ }
            7 => self.toggle_bookmark(),
            8 => {
                self.reader_click_prepare_subpage();
                self.open_reader_edit();
            }
            9 => self.reader_click_toggle_replace(),
            10 => self.reader_click_open_toc(),
            11 => {
                self.reader_click_prepare_subpage();
                self.open_reader_search();
            }
            _ => {}
        }
    }

    fn reader_click_change_chapter(&mut self, next: bool) {
        let (chapter, count) = match &self.reader {
            Some(r) => (r.chapter, r.chapters.len()),
            None => return,
        };
        if next {
            if chapter + 1 < count {
                self.ensure_chapter(chapter + 1, ChapterLoad::Pages { page: 0 });
                self.flash = true;
            } else {
                self.message = "已经是最后一章".to_string();
                self.flash = true;
            }
        } else if chapter > 0 {
            self.ensure_chapter(chapter - 1, ChapterLoad::Pages { page: 0 });
            self.flash = true;
        } else {
            self.message = "已经是第一章".to_string();
            self.flash = true;
        }
    }

    fn reader_click_toggle_replace(&mut self) {
        self.config.replace_enabled = !self.config.replace_enabled;
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.message = if self.config.replace_enabled { "替换净化：开".to_string() } else { "替换净化：关".to_string() };
        self.flash = true;
    }

    fn reader_click_open_toc(&mut self) {
        if let Some(r) = self.reader.as_mut() {
            r.menu = false;
            r.toc_page = r.chapter / TOC_ROWS;
        }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.set_reader_chrome(false);
        self.screen = Screen::Toc;
        self.flash = true;
    }

    // ===== 设置页渲染 =====

    pub(super) fn render_reader_click(&mut self, canvas: &mut Canvas) {
        self.render_click_base(canvas);
        if let Some(zone) = self.reader_click_pick {
            self.render_click_picker(canvas, zone);
        } else if self.reader_click_reset_confirm {
            self.render_click_reset_dialog(canvas);
        }
    }

    fn render_click_base(&mut self, canvas: &mut Canvas) {
        let custom = self.config.click_customized_count();
        self.ui_font.draw_text(canvas, 56, 22, "点击区域设置", FS_TITLE, G_INK);
        let meta = if custom > 0 { format!("已自定义 · {} 处", custom) } else { "默认配置".to_string() };
        let mw = self.ui_text_width(&meta, FS_META) as i32;
        self.ui_draw_text(canvas, sw() - 56 - mw, 32, &meta, FS_META, if custom > 0 { G_INK } else { G_MUTED });
        canvas.fill_rect(56, 94, sw() - 112, 2, G_SUNK);

        self.ui_draw_text_ink(canvas, 56, 138, "将阅读页等分为 3×3 区域，轻点格子修改动作", 24, G_MUTED);
        let aside = "至少保留 1 个「菜单」";
        let aw = self.ui_text_width(aside, 22) as i32;
        self.ui_draw_text_ink(canvas, sw() - 56 - aw, 138, aside, 22, G_MUTED);

        for zone in 0..9 {
            let (x, y, w, h) = zone_cell_rect(zone);
            canvas.fill_round_rect(x, y, w, h, 18, 255);
            canvas.stroke_round_rect(x, y, w, h, 18, 2.0, G_BORDER_SOFT);
            self.ui_draw_text(canvas, x + 26, y + 22, ZONE_NAMES[zone], 24, G_MUTED);

            let action = self.config.click_actions.get(zone).copied().unwrap_or(-1);
            if action != CLICK_ACTIONS_DEFAULT[zone] {
                let badge = "已修改";
                let tw = self.ui_text_width(badge, 18) as i32;
                let bw = tw + 24;
                let bx = x + w - 24 - bw;
                let by = y + 22;
                canvas.fill_round_rect(bx, by, bw, 30, 15, G_INK);
                self.ui_draw_text_centered(canvas, bx, by, bw, 30, badge, 18, 255);
            }

            let icon_size = 60;
            draw_click_action_icon(canvas, action, x + (w - icon_size) / 2, y + 146, icon_size, 0);
            let label = action_label(action);
            let mut ls = 40u32;
            if self.ui_text_width(label, ls) as i32 > w - 52 { ls = 28; }
            self.ui_draw_text_centered(canvas, x + 16, y + 218, w - 32, 50, label, ls, G_INK);
            icon_draw(canvas, Icon::ChevronRight, x + w - 46, y + h - 46, 24, G_MUTED_SOFT);
        }

        self.ui_draw_text_centered(canvas, 56, 1528, sw() - 112, 36, "修改立即保存并生效", 22, G_MUTED);
        self.draw_bottom_back(canvas);

        let bx = sw() - 56 - 260;
        let by = BACK_BTN_Y;
        if custom > 0 {
            self.draw_button(canvas, bx, by, 260, 80, "恢复默认", FS_BODY, false);
        } else {
            let r = Canvas::ui_radius(260, 80);
            canvas.fill_round_rect(bx, by, 260, 80, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(bx, by, 260, 80, r, 2.0, G_BORDER_SOFT);
            self.ui_draw_text_centered(canvas, bx, by, 260, 80, "恢复默认", FS_BODY, G_BORDER);
        }
    }

    fn render_click_picker(&mut self, canvas: &mut Canvas, zone: u8) {
        let zone = zone as usize;
        if zone >= 9 { return; }
        let unique = self.is_unique_menu_zone(zone);
        let g = self.picker_geom(unique);
        dim_canvas(canvas, 55);

        canvas.fill_round_rect(g.x + 6, g.y + 8, g.w, g.h, 20, 80);
        canvas.fill_round_rect(g.x, g.y, g.w, g.h, 20, 255);
        canvas.stroke_round_rect(g.x, g.y, g.w, g.h, 20, 2.0, G_BORDER);

        let cur_action = self.config.click_actions.get(zone).copied().unwrap_or(-1);
        let title_lh = self.ui_line_box(FS_TITLE).height;
        self.ui_draw_text(canvas, g.x + SHEET_PAD_X, g.y + 20, "选择操作", FS_TITLE, G_INK);
        let sub = format!("点击「{}」格子 · 当前：{}", ZONE_NAMES[zone], action_label(cur_action));
        self.ui_draw_text(canvas, g.x + SHEET_PAD_X, g.y + 20 + title_lh + 10, &sub, 22, G_MUTED);
        self.draw_button(canvas, g.close.0, g.close.1, g.close.2, g.close.3, "关闭", 24, false);
        canvas.fill_rect(g.x + SHEET_PAD_X, g.rule_y, g.w - SHEET_PAD_X * 2, 2, G_SUNK);

        if let Some((bx, by, bw, bh)) = g.banner {
            canvas.fill_round_rect(bx, by, bw, bh, 12, 242);
            canvas.stroke_round_rect(bx, by, bw, bh, 12, 2.0, G_INK);
            let icx = bx + 20 + 14;
            let icy = by + bh / 2;
            canvas.fill_circle(icx as f32, icy as f32, 14.0, 0);
            self.ui_draw_text_centered(canvas, icx - 14, icy - 14, 28, 28, "!", 20, 255);
            self.ui_draw_text_ink(canvas, icx + 28, icy, "至少保留 1 个「菜单」：先在别的格子设置「菜单」，再修改这里", 22, G_INK);
        }

        for (i, def) in CLICK_ACTIONS.iter().enumerate() {
            let (ix, iy, iw, ih) = picker_item_rect(&g, i);
            let is_current = def.value == cur_action;
            let dim = unique && def.value != 0;
            if is_current {
                canvas.fill_round_rect(ix, iy, iw, ih, 12, 0);
                canvas.stroke_round_rect(ix, iy, iw, ih, 12, 2.0, 0);
                let tag = if unique { "当前 · 唯一" } else { "当前" };
                draw_click_action_icon(canvas, def.value, ix + 22, iy + (ih - 30) / 2, 30, 255);
                self.ui_draw_text_ink(canvas, ix + 66, iy + ih / 2, def.label, 28, 255);
                let tw = self.ui_text_width(tag, 20) as i32;
                self.ui_draw_text_ink(canvas, ix + iw - 22 - tw, iy + ih / 2, tag, 20, 255);
            } else {
                let disabled = !def.available || dim;
                let fill = if disabled { 245 } else { 255 };
                let border = if disabled { G_SURFACE_ALT } else { G_BORDER_SOFT };
                let fg = if disabled { G_BORDER } else { G_INK };
                let icon_color = if disabled { G_BORDER } else { G_INK2 };
                canvas.fill_round_rect(ix, iy, iw, ih, 12, fill);
                canvas.stroke_round_rect(ix, iy, iw, ih, 12, 2.0, border);
                draw_click_action_icon(canvas, def.value, ix + 22, iy + (ih - 30) / 2, 30, icon_color);
                self.ui_draw_text_ink(canvas, ix + 66, iy + ih / 2, def.label, 28, fg);
                if !def.available {
                    let tag = "暂未支持";
                    let tw = self.ui_text_width(tag, 20) as i32;
                    self.ui_draw_text_ink(canvas, ix + iw - 22 - tw, iy + ih / 2, tag, 20, G_BORDER);
                }
            }
        }

        // 第 14 格提示卡，与 13 项动作凑满两列 7 行
        let (tx, ty, tw, th) = picker_item_rect(&g, CLICK_ACTIONS.len());
        canvas.fill_round_rect(tx, ty, tw, th, 12, 245);
        canvas.stroke_round_rect(tx, ty, tw, th, 12, 1.5, G_SUNK);
        let (line1, line2) = if unique {
            (format!("想让「{}」改成其他动作？", ZONE_NAMES[zone]), "先关闭，把任一其他格设为「菜单」".to_string())
        } else {
            ("至少保留 1 个「菜单」".to_string(), "选中后立即保存并返回九宫格".to_string())
        };
        let (cy1, cy2) = self.ui_pair_centers(ty, th, &line1, 20, &line2, 19);
        let cx = tx + tw / 2;
        self.ui_draw_text_ink_center(canvas, cx, cy1, &line1, 20, G_INK2);
        self.ui_draw_text_ink_center(canvas, cx, cy2, &line2, 19, G_MUTED);

        if g.has_footer {
            let fy = g.footer_y;
            self.ui_draw_text(canvas, g.x + SHEET_PAD_X, fy, "改动立即生效，无需再点保存", 20, G_MUTED);
            let right = "共 13 项动作 · 11 项可用";
            let rw = self.ui_text_width(right, 20) as i32;
            self.ui_draw_text(canvas, g.x + g.w - SHEET_PAD_X - rw, fy, right, 20, G_MUTED);
        }
    }

    fn render_click_reset_dialog(&mut self, canvas: &mut Canvas) {
        dim_canvas(canvas, 55);
        let (x, y, w, h) = reset_dialog_rect();
        canvas.fill_round_rect(x + 8, y + 10, w, h, 20, 80);
        canvas.fill_round_rect(x, y, w, h, 20, 255);
        canvas.stroke_round_rect(x, y, w, h, 20, 2.0, G_BORDER);
        let title_lh = self.ui_line_box(FS_TITLE).height;
        self.ui_draw_text(canvas, x + 32, y + 28, "恢复默认点击区域？", FS_TITLE, G_INK);
        let n = self.config.click_customized_count();
        let body = format!("将恢复 legado 默认的九宫格映射，并清除全部 {} 处自定义修改。", n);
        let body_lh = self.ui_line_box(FS_BODY).height;
        let body_lines = self.ui_wrap_text(&body, FS_BODY, (w - 64) as usize);
        let mut by = y + 28 + title_lh + 12;
        let mut body_bottom = by;
        for line in &body_lines {
            self.ui_draw_text(canvas, x + 32, by, line, FS_BODY, G_INK2);
            body_bottom = by + body_lh;
            by += body_lh;
        }

        let sx = x + 32;
        let sy = body_bottom + 16;
        let sw_ = w - 64;
        let sh_ = 82;
        canvas.fill_round_rect(sx, sy, sw_, sh_, 12, 242);
        let l1 = "左上 / 上中 / 左中 / 左下 → 上一页";
        let l2 = "右上 / 右中 / 下中 / 右下 → 下一页 · 正中 → 菜单";
        let (cy1, cy2) = self.ui_pair_centers(sy, sh_, l1, 22, l2, 22);
        self.ui_draw_text_ink(canvas, sx + 22, cy1, l1, 22, G_INK2);
        self.ui_draw_text_ink(canvas, sx + 22, cy2, l2, 22, G_INK2);

        let (lb, rb) = reset_dialog_button_rects(x, y, w, h);
        self.draw_button(canvas, lb.0, lb.1, lb.2, lb.3, "取消", FS_BODY, false);
        self.draw_button(canvas, rb.0, rb.1, rb.2, rb.3, "恢复默认", FS_BODY, true);
    }

    // ===== 设置页点击 =====

    pub(super) fn tap_reader_click(&mut self, x: i32, y: i32) {
        if self.reader_click_reset_confirm {
            self.tap_click_reset_dialog(x, y);
            return;
        }
        if let Some(zone) = self.reader_click_pick {
            self.tap_click_picker(zone, x, y);
            return;
        }
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.message.clear();
            self.flash = true;
            return;
        }
        let custom = self.config.click_customized_count();
        let restore_rect = (sw() - 56 - 260, BACK_BTN_Y, 260, 80);
        if custom > 0 && hit_rect(x, y, restore_rect) {
            self.reader_click_reset_confirm = true;
            self.flash = true;
            return;
        }
        for zone in 0..9 {
            if hit_rect(x, y, zone_cell_rect(zone)) {
                self.reader_click_pick = Some(zone as u8);
                self.flash = true;
                return;
            }
        }
    }

    fn tap_click_picker(&mut self, zone: u8, x: i32, y: i32) {
        let z = zone as usize;
        if z >= 9 {
            self.reader_click_pick = None;
            self.flash = true;
            return;
        }
        let unique = self.is_unique_menu_zone(z);
        let g = self.picker_geom(unique);
        if hit_rect(x, y, g.close) || !hit_rect(x, y, (g.x, g.y, g.w, g.h)) {
            self.reader_click_pick = None;
            self.flash = true;
            return;
        }
        for (i, def) in CLICK_ACTIONS.iter().enumerate() {
            let rect = picker_item_rect(&g, i);
            if hit_rect(x, y, rect) {
                let allowed = def.available && (!unique || def.value == 0);
                if allowed {
                    self.config.click_actions[z] = def.value;
                    self.config.sanitize_click_actions();
                    self.store.save_config(&self.config);
                    self.reader_click_pick = None;
                    self.flash = true;
                }
                return;
            }
        }
    }

    fn tap_click_reset_dialog(&mut self, x: i32, y: i32) {
        let (dx, dy, dw, dh) = reset_dialog_rect();
        let (lb, rb) = reset_dialog_button_rects(dx, dy, dw, dh);
        if hit_rect(x, y, lb) {
            self.reader_click_reset_confirm = false;
            self.flash = true;
            return;
        }
        if hit_rect(x, y, rb) {
            self.config.click_actions = CLICK_ACTIONS_DEFAULT;
            self.store.save_config(&self.config);
            self.reader_click_reset_confirm = false;
            self.flash = true;
            return;
        }
        if !hit_rect(x, y, (dx, dy, dw, dh)) {
            self.reader_click_reset_confirm = false;
            self.flash = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_mapping_matches_thirds_and_center() {
        let (w, h) = (1272, 1696);
        assert_eq!(click_zone_in(10, 10, w, h), 0);
        assert_eq!(click_zone_in(600, 10, w, h), 1);
        assert_eq!(click_zone_in(1200, 10, w, h), 2);
        assert_eq!(click_zone_in(10, 800, w, h), 3);
        assert_eq!(click_zone_in(600, 800, w, h), 4);
        assert_eq!(click_zone_in(1200, 800, w, h), 5);
        assert_eq!(click_zone_in(10, 1600, w, h), 6);
        assert_eq!(click_zone_in(600, 1600, w, h), 7);
        assert_eq!(click_zone_in(1200, 1600, w, h), 8);
        // 33%..36% 与 36%..66% 的上中重叠区由 TC 优先命中
        assert_eq!(click_zone_in(450, 10, w, h), 1);
        assert_eq!(click_zone_in(800, 10, w, h), 1);
    }
}
