//! 可复用弹出式软键盘：默认收起，由宿主页面决定何时弹出与提交动作。
//! 方案 A（纸感键帽）：矮面板 + 输入弹窗在屏幕上半截；左上「中」/ 斜杠 / 右下「英」。
use crate::draw::{Canvas, FontCtx};
use crate::fb::{SCREEN_H, SCREEN_W};
use crate::ime::Ime;
use crate::typography::*;

/// 键盘面板顶部：1010..1696，仅 686 高（页面可见 1010px）。
pub const PANEL_TOP: i32 = 1010;
const HEADER_Y: i32 = PANEL_TOP + 16;
const HEADER_H: i32 = 56;
const CLOSE_W: i32 = 128;
const CLOSE_X: i32 = SCREEN_W as i32 - 20 - CLOSE_W;
const CUR_BTN_W: i32 = 76;
const CUR_BTN_GAP: i32 = 10;
const CUR_RIGHT_X: i32 = CLOSE_X - CUR_BTN_GAP - CUR_BTN_W;
const CUR_LEFT_X: i32 = CUR_RIGHT_X - CUR_BTN_GAP - CUR_BTN_W;
const ECHO_RIGHT_X: i32 = CUR_LEFT_X - 20;
const ECHO_CARET_W: i32 = 3;
const ECHO_CARET_H: i32 = 36;
const ECHO_CARET_GAP: i32 = 4;
const ECHO_MIN_W: i32 = 240;
const G_DIVIDER: u8 = 187;
const CAND_Y: i32 = PANEL_TOP + 88;
const CAND_H: i32 = 56;
const CAND_GAP: i32 = 4;
const ASSOC_Y: i32 = CAND_Y;
const CHAR_Y: i32 = CAND_Y + CAND_H + CAND_GAP;
const KEY_W: i32 = 116;
const KEY_GAP: i32 = 8;
const KEY_H: i32 = 108;
const ROW_Y: [i32; 4] = [PANEL_TOP + 208, PANEL_TOP + 324, PANEL_TOP + 440, PANEL_TOP + 556];
const SHIFT_X: i32 = 20;
const SHIFT_W: i32 = 180;
const BACK_X: i32 = 1092;
const BACK_W: i32 = 160;
const PAGE_BACK_X: i32 = 1136;
const PAGE_BACK_W: i32 = 116;
const BTN_SYM_X: i32 = 20;
const BTN_SYM_W: i32 = 160;
const BTN_LANG_X: i32 = 192;
const BTN_LANG_W: i32 = 150;
const BTN_COMMA_X: i32 = 354;
const BTN_COMMA_W: i32 = 100;
const BTN_SPACE_X: i32 = 466;
const BTN_SPACE_W: i32 = 380;
const BTN_DOT_X: i32 = 858;
const BTN_DOT_W: i32 = 100;
const BTN_NUM_X: i32 = 970;
const BTN_NUM_W: i32 = 120;
const BTN_PRIMARY_X: i32 = 1102;
const BTN_PRIMARY_W: i32 = 150;

/// 上半屏输入弹窗（用于没有常驻输入框的输入目标）。
pub const DIALOG_X: i32 = 156;
pub const DIALOG_Y: i32 = 300;
pub const DIALOG_W: i32 = 960;
pub const DIALOG_H: i32 = 228;
const DLG_CLOSE_W: i32 = 96;
const DLG_CLEAR_W: i32 = 88;
const DLG_CLOSE_X: i32 = DIALOG_X + DIALOG_W - 24 - DLG_CLOSE_W;
const DLG_CLEAR_X: i32 = DLG_CLOSE_X - 12 - DLG_CLEAR_W;

const KB_ROWS: [&str; 3] = ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];
const KB_HINTS: [&[&str]; 3] = [
    &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    &["-", "/", ":", ";", "(", ")", "~", "“", "”"],
    &["@", ".", "#", "`", "?", "!", "…"],
];
const NUM_ROWS: [&str; 3] = ["1234567890", "-/:;()$&@\"", ".,?!'\"#%+"];
const SYM_ROWS: [&str; 3] = ["@#$%&*()-_", "+=[]{}|/\\`", "~^;:'\"<>?"];

const G_INK: u8 = 0;
const G_MUTED: u8 = 102;
const G_KEY_BORDER: u8 = 198;
const G_KEY_DEPTH: u8 = 188;
const G_FN_FILL: u8 = 200;
const G_FN_BORDER: u8 = 180;
const G_FN_DEPTH: u8 = 169;
const G_HINT: u8 = 138;
const G_SLASH: u8 = 136;
const G_DISABLED: u8 = 170;
const G_PANEL: u8 = 231;
const G_PANEL_LINE: u8 = 208;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardAction {
    None,
    /// 点“收起”或关闭按钮
    Close,
    /// 点右下角主操作键（搜索/完成/确定，由宿主决定含义）
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPage {
    Letters,
    Numbers,
    Symbols,
}

/// 弹出键盘的开关与当前键页；不绑定具体页面或输入框，可被任意屏幕复用。
pub struct PopupKeyboard {
    pub open: bool,
    pub page: KeyPage,
    /// 纯数字输入模式（章节号等）：固定在数字页，禁用模式/翻页/空格键
    pub digits_only: bool,
    /// 英文模式大写锁定（Shift 键）
    pub caps: bool,
}

impl Default for PopupKeyboard {
    fn default() -> Self { Self::new() }
}

impl PopupKeyboard {
    pub fn new() -> Self { Self { open: false, page: KeyPage::Letters, digits_only: false, caps: false } }
    pub fn open(&mut self) { self.open = true; self.page = KeyPage::Letters; self.digits_only = false; self.caps = false; }
    pub fn open_digits(&mut self) { self.open = true; self.page = KeyPage::Numbers; self.digits_only = true; self.caps = false; }
    pub fn close(&mut self) { self.open = false; }
}

fn clip(s: &str, max_chars: usize) -> String {
    let mut it = s.chars();
    let head: String = it.by_ref().take(max_chars).collect();
    if it.next().is_some() { format!("{}…", head) } else { head }
}

fn page_rows(page: KeyPage) -> Option<&'static [&'static str; 3]> {
    match page {
        KeyPage::Letters => None,
        KeyPage::Numbers => Some(&NUM_ROWS),
        KeyPage::Symbols => Some(&SYM_ROWS),
    }
}

fn key_face(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, face: u8, border: u8, depth: u8, radius: i32) {
    if depth > 0 {
        canvas.fill_round_rect(x, y + 4, w, h, radius, depth);
    }
    canvas.fill_round_rect(x, y, w, h, radius, face);
    if border > 0 {
        canvas.stroke_round_rect(x, y, w, h, radius, 2.0, border);
    }
}

/// 字母键键帽文字：默认小写，按大写键（Shift / Caps）后切为大写。
fn letter_key_label(ch: char, caps: bool) -> String {
    if caps { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() }.to_string()
}

fn draw_letter_key(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, hint: &str, ch: &str) {
    key_face(canvas, x, y, w, h, 255, G_KEY_BORDER, G_KEY_DEPTH, 14);
    if hint.is_empty() {
        ui_font.draw_text_box_centered(canvas, x, y, w, h, ch, FS_TITLE, G_INK);
    } else {
        ui_font.draw_text_box_centered(canvas, x, y + 12, w, 26, hint, FS_SECONDARY, G_HINT);
        ui_font.draw_text_box_centered(canvas, x, y + 42, w, h - 42, ch, FS_TITLE, G_INK);
    }
}

fn draw_fn_key(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, active: bool, disabled: bool) {
    if active {
        key_face(canvas, x, y, w, h, 0, 0, 68, 14);
        ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, 255);
    } else if disabled {
        key_face(canvas, x, y, w, h, 240, 222, 0, 14);
        ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, G_DISABLED);
    } else {
        key_face(canvas, x, y, w, h, G_FN_FILL, G_FN_BORDER, G_FN_DEPTH, 14);
        ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, G_INK);
    }
}

fn draw_line_quad(canvas: &mut Canvas, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, gray: u8) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len * width / 2.0;
    let ny = dx / len * width / 2.0;
    canvas.fill_polygon(&[
        (x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny),
    ], gray);
}

fn draw_shift_icon(canvas: &mut Canvas, cx: i32, cy: i32, color: u8) {
    canvas.fill_polygon(&[
        (cx as f32, (cy - 20) as f32),
        ((cx + 22) as f32, (cy + 2) as f32),
        ((cx + 9) as f32, (cy + 2) as f32),
        ((cx + 9) as f32, (cy + 20) as f32),
        ((cx - 9) as f32, (cy + 20) as f32),
        ((cx - 9) as f32, (cy + 2) as f32),
        ((cx - 22) as f32, (cy + 2) as f32),
    ], color);
}

fn draw_back_icon(canvas: &mut Canvas, cx: i32, cy: i32, color: u8, bg: u8) {
    canvas.fill_polygon(&[
        ((cx - 20) as f32, cy as f32),
        ((cx - 6) as f32, (cy - 15) as f32),
        ((cx + 20) as f32, (cy - 15) as f32),
        ((cx + 20) as f32, (cy + 15) as f32),
        ((cx - 6) as f32, (cy + 15) as f32),
    ], color);
    draw_line_quad(canvas, (cx - 1) as f32, (cy - 6) as f32, (cx + 9) as f32, (cy + 6) as f32, 3.0, bg);
    draw_line_quad(canvas, (cx + 9) as f32, (cy - 6) as f32, (cx - 1) as f32, (cy + 6) as f32, 3.0, bg);
}

/// 中 / 英切换键：左上「中」、中间「/」、右下「英」；当前模式字大，英文态整键反黑。
fn draw_lang_key(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, en_on: bool, disabled: bool) {
    if en_on && !disabled {
        key_face(canvas, x, y, w, h, 0, 0, 68, 14);
        ui_font.draw_text(canvas, x + 48, y + 30, "中", FS_SECONDARY, 189);
        ui_font.draw_text(canvas, x + 66, y + 40, "/", FS_SECONDARY, 189);
        ui_font.draw_text(canvas, x + 72, y + 62, "英", FS_ITEM_TITLE, 255);
    } else if disabled {
        key_face(canvas, x, y, w, h, 240, 222, 0, 14);
        ui_font.draw_text(canvas, x + 42, y + 26, "中", FS_ITEM_TITLE, G_DISABLED);
        ui_font.draw_text(canvas, x + 72, y + 50, "/", FS_SECONDARY, G_DISABLED);
        ui_font.draw_text(canvas, x + 86, y + 70, "英", FS_SECONDARY, G_DISABLED);
    } else {
        key_face(canvas, x, y, w, h, G_FN_FILL, G_FN_BORDER, G_FN_DEPTH, 14);
        ui_font.draw_text(canvas, x + 42, y + 26, "中", FS_ITEM_TITLE, G_INK);
        ui_font.draw_text(canvas, x + 72, y + 50, "/", FS_SECONDARY, G_SLASH);
        ui_font.draw_text(canvas, x + 86, y + 70, "英", FS_SECONDARY, 119);
    }
}

fn draw_primary_key(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str) {
    key_face(canvas, x, y, w, h, 0, 0, 68, 14);
    ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, 255);
}

fn draw_small_btn(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str) {
    canvas.fill_round_rect(x, y, w, h, 8, 240);
    canvas.stroke_round_rect(x, y, w, h, 8, 2.0, G_KEY_BORDER);
    ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_SECONDARY, G_INK);
}

/// 键盘顶栏大按钮（方案 A）：白底圆角键帽 + 4px 键深，收起为灰底。
fn draw_header_btn(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, gray: bool) {
    if gray {
        key_face(canvas, x, y, w, h, 216, 182, 176, 12);
    } else {
        key_face(canvas, x, y, w, h, 248, G_KEY_BORDER, 196, 12);
    }
    ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, G_INK);
}

fn draw_chevron_icon(canvas: &mut Canvas, cx: i32, cy: i32, left: bool, color: u8) {
    let d = if left { -1 } else { 1 };
    let x1 = cx as f32 - d as f32 * 5.0;
    let x2 = cx as f32 + d as f32 * 8.0;
    draw_line_quad(canvas, x1, (cy - 13) as f32, x2, cy as f32, 4.2, color);
    draw_line_quad(canvas, x2, cy as f32, x1, (cy + 13) as f32, 4.2, color);
}

fn draw_cursor_btn(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, left: bool, enabled: bool) {
    if enabled {
        key_face(canvas, x, y, w, h, 248, G_KEY_BORDER, 196, 12);
        draw_chevron_icon(canvas, x + w / 2, y + h / 2, left, G_INK);
    } else {
        key_face(canvas, x, y, w, h, 248, 222, 196, 12);
        draw_chevron_icon(canvas, x + w / 2, y + h / 2, left, G_DISABLED);
    }
}

/// 候选格宽度：按当前字号档位下的候选字号估算实际文字宽度，至少保留基础格宽；
/// 大字号档位下自动加宽候选格，避免通过缩小字号或省略号强行塞入。
fn cand_slot_width(text: &str) -> i32 {
    let n = text.chars().count().max(1);
    let base = if text.is_ascii() {
        match n {
            0..=4 => KEY_W,
            5..=7 => KEY_W * 2 + KEY_GAP,
            _ => KEY_W * 3 + KEY_GAP * 2,
        }
    } else {
        match n {
            0..=2 => KEY_W,
            3..=4 => KEY_W * 2 + KEY_GAP,
            _ => KEY_W * 3 + KEY_GAP * 2,
        }
    };
    let fs = cand_font_size(text) as f32 * crate::typography::scale();
    let est = if text.is_ascii() { fs * 0.62 * n as f32 } else { fs * n as f32 };
    base.max(est.ceil() as i32 + 24)
}

fn cand_font_size(text: &str) -> u32 {
    match text.chars().count() {
        0..=2 => FS_TITLE,
        3..=4 => FS_ITEM_TITLE,
        5..=6 => FS_BODY,
        _ => FS_SECONDARY,
    }
}

/// 把候选按宽度分页（内容区 20..1128，右侧 1140..1216 留给「更」）。
fn cand_pages(cands: &[String]) -> Vec<Vec<(usize, i32, i32)>> {
    let mut pages = Vec::new();
    let mut start = 0usize;
    while start < cands.len() {
        let mut items = Vec::new();
        let mut x = 20i32;
        let mut idx = start;
        while idx < cands.len() {
            let w = cand_slot_width(&cands[idx]);
            if x + w > 1128 { break; }
            items.push((idx, x, w));
            x += w + KEY_GAP;
            idx += 1;
        }
        if items.is_empty() {
            items.push((start, 20, cand_slot_width(&cands[start])));
            idx = start + 1;
        }
        pages.push(items);
        start = idx;
    }
    pages
}

fn fit_text_w(font: &mut FontCtx, text: &str, size: u32, max_w: i32) -> String {
    if max_w <= 0 { return String::new(); }
    if font.text_width(text, size) <= max_w as usize { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        n -= 1;
        let mut s: String = chars[..n].iter().collect();
        s.push('…');
        if n == 0 || font.text_width(&s, size) <= max_w as usize { return s; }
    }
    String::new()
}

fn draw_cand_row(canvas: &mut Canvas, ui_font: &mut FontCtx, body_font: &mut FontCtx, cands: &[String], page_raw: usize, y: i32) {
    if cands.is_empty() { return; }
    let pages = cand_pages(cands);
    let page = if page_raw < pages.len() { page_raw } else { 0 };
    if let Some(items) = pages.get(page) {
        for &(idx, bx, bw) in items {
            if let Some(text) = cands.get(idx) {
                canvas.fill_round_rect(bx, y, bw, CAND_H, 10, 255);
                canvas.stroke_round_rect(bx, y, bw, CAND_H, 10, 2.0, G_KEY_BORDER);
                let size = cand_font_size(text);
                let shown = fit_text_w(body_font, text, size, bw - 16);
                body_font.draw_text_box_centered(canvas, bx, y, bw, CAND_H, &shown, size, G_INK);
            }
        }
    }
    if pages.len() > 1 {
        draw_fn_key(canvas, ui_font, 1140, y, 76, CAND_H, "更", false, false);
    }
}

/// 绘制上半屏输入弹窗（标题 + 清空/收起 + 输入框 + 提示）；光标按 ime.cursor 绘制并自动滚动。
pub fn render_input_dialog(canvas: &mut Canvas, ui_font: &mut FontCtx, body_font: &mut FontCtx, label: &str, ime: &Ime, placeholder: &str, hint: &str) {
    canvas.fill_round_rect(DIALOG_X + 10, DIALOG_Y + 10, DIALOG_W, DIALOG_H, 16, 216);
    canvas.fill_round_rect(DIALOG_X, DIALOG_Y, DIALOG_W, DIALOG_H, 16, 255);
    canvas.stroke_round_rect(DIALOG_X, DIALOG_Y, DIALOG_W, DIALOG_H, 16, 3.0, 0);
    let title = if label.trim().is_empty() { "输入" } else { label };
    ui_font.draw_text(canvas, DIALOG_X + 36, DIALOG_Y + 20, title, FS_TITLE, G_INK);
    draw_small_btn(canvas, ui_font, DLG_CLEAR_X, DIALOG_Y + 20, DLG_CLEAR_W, 44, "清空");
    draw_small_btn(canvas, ui_font, DLG_CLOSE_X, DIALOG_Y + 20, DLG_CLOSE_W, 44, "收起");
    let fx = DIALOG_X + 36;
    let fy = DIALOG_Y + 80;
    let fw = DIALOG_W - 72;
    let fh = 84;
    canvas.fill_round_rect(fx, fy, fw, fh, 12, 255);
    canvas.stroke_round_rect(fx, fy, fw, fh, 12, 2.5, 0);
    let tx = fx + 24;
    let cy = fy + fh / 2;
    let display = ime.display();
    let cursor = ime.display_cursor();
    if display.is_empty() {
        body_font.draw_text_ink_left_center_y(canvas, tx, cy, placeholder, FS_BODY, G_SLASH);
        canvas.fill_rect(tx + 2, cy - 18, 3, 36, G_INK);
    } else {
        let win = body_font.cursor_window(&display, cursor, FS_TITLE, fw - 48 - 12);
        body_font.draw_text_left_center_y(canvas, tx, cy, &win.shown, FS_TITLE, G_INK);
        let prefix: String = win.shown.chars().take(win.caret_chars).collect();
        let pw = body_font.text_width(&prefix, FS_TITLE ) as i32;
        canvas.fill_rect(tx + pw + 2, cy - 18, 3, 36, G_INK);
    }
    if !hint.is_empty() {
        body_font.draw_text(canvas, DIALOG_X + 38, DIALOG_Y + 182, &clip(hint, 44), FS_SECONDARY, G_MUTED);
    }
}

/// 上半屏弹窗内的命中：收起 / 清空 / 点击输入框定位光标。
pub fn dialog_tap(x: i32, y: i32, kb: &mut PopupKeyboard, ime: &mut Ime, body_font: &mut FontCtx) -> KeyboardAction {
    if !kb.open || y < DIALOG_Y || y >= DIALOG_Y + DIALOG_H { return KeyboardAction::None; }
    if y >= DIALOG_Y + 20 && y < DIALOG_Y + 64 {
        if x >= DLG_CLOSE_X && x < DLG_CLOSE_X + DLG_CLOSE_W {
            kb.open = false;
            return KeyboardAction::Close;
        }
        if x >= DLG_CLEAR_X && x < DLG_CLEAR_X + DLG_CLEAR_W {
            ime.clear();
        }
        return KeyboardAction::None;
    }
    let fx = DIALOG_X + 36;
    let fy = DIALOG_Y + 80;
    let fw = DIALOG_W - 72;
    let fh = 84;
    if x >= fx && x < fx + fw && y >= fy && y < fy + fh {
        let display = ime.display();
        let cursor = ime.display_cursor();
        let win = body_font.cursor_window(&display, cursor, FS_TITLE, fw - 48 - 12);
        let chars: Vec<char> = win.shown.chars().collect();
        let tx = fx + 24;
        let dx = (x - tx).max(0) as usize;
        let mut best_b = 0usize;
        let mut best_d = usize::MAX;
        for b in 0..=chars.len() {
            let prefix: String = chars[..b].iter().collect();
            let w = body_font.text_width(&prefix, FS_TITLE );
            let d = w.abs_diff(dx);
            if d < best_d { best_d = d; best_b = b; }
        }
        ime.set_cursor(win.orig_index(best_b));
    }
    KeyboardAction::None
}

/// 标题栏回显区：与输入框同步显示 ime.display()（已上屏黑字 + 未上屏拼音灰字下划线 + 光标）；
/// 空输入时显示占位（缺省回退 hint）；超宽用 cursor_window 围绕光标开窗，两侧显示「…」。
fn draw_header_echo(
    canvas: &mut Canvas,
    body_font: &mut FontCtx,
    ime: &Ime,
    x0: i32,
    x_right: i32,
    mid_y: i32,
    placeholder: &str,
    hint: &str,
) {
    let w = x_right - x0;
    if w <= 0 { return; }
    let display = ime.display();
    if display.is_empty() {
        let caret_x = x0 + ECHO_CARET_GAP;
        canvas.fill_rect(caret_x, mid_y - ECHO_CARET_H / 2, ECHO_CARET_W, ECHO_CARET_H, G_INK);
        let ph = if !placeholder.is_empty() { placeholder } else { hint };
        let ph_x = caret_x + ECHO_CARET_W + 6;
        let avail = x_right - ph_x;
        if !ph.is_empty() && avail > 20 {
            let shown = fit_text_w(body_font, ph, FS_BODY, avail);
            if !shown.is_empty() {
                body_font.draw_text_ink_left_center_y(canvas, ph_x, mid_y, &shown, FS_SECONDARY, G_HINT);
            }
        }
        return;
    }
    let display_cursor = ime.display_cursor();
    let max_text_w = (w - ECHO_CARET_W - ECHO_CARET_GAP * 2).max(0);
    let win = body_font.cursor_window(&display, display_cursor, FS_CONTROL, max_text_w);
    let dchars: Vec<char> = display.chars().collect();
    let text_len = ime.text.chars().count();
    let pre_len = ime.pinyin.chars().count();
    let cursor = ime.cursor.min(text_len);
    let start = win.start.min(dchars.len());
    let end = win.end.min(dchars.len());
    let mut x = x0;
    if win.left_mark {
        body_font.draw_text_left_center_y(canvas, x, mid_y, "…", FS_CONTROL, G_MUTED);
        x += body_font.text_width("…", FS_CONTROL) as i32;
    }
    // 已上屏文字（光标之前）
    let before_end = end.min(cursor);
    if start < before_end {
        let seg: String = dchars[start..before_end].iter().collect();
        body_font.draw_text_left_center_y(canvas, x, mid_y, &seg, FS_CONTROL, G_INK);
        x += body_font.text_width(&seg, FS_CONTROL) as i32;
    }
    // 未上屏拼音：灰字 + 2px 黑下划线（距 30px 字盒底 6px）
    let pre_start = start.max(cursor);
    let pre_end = end.min(cursor + pre_len);
    if pre_start < pre_end {
        let seg: String = dchars[pre_start..pre_end].iter().collect();
        body_font.draw_text_left_center_y(canvas, x, mid_y, &seg, FS_CONTROL, G_MUTED);
        let seg_w = body_font.text_width(&seg, FS_CONTROL) as i32;
        canvas.fill_rect(x, mid_y + 15 + 6, seg_w.max(1), 2, G_INK);
        x += seg_w;
    }
    // 光标：位于 display_cursor（拼音之后、右侧文字之前）
    if display_cursor >= start && display_cursor <= end {
        let caret_x = x + ECHO_CARET_GAP;
        canvas.fill_rect(caret_x, mid_y - ECHO_CARET_H / 2, ECHO_CARET_W, ECHO_CARET_H, G_INK);
        x = caret_x + ECHO_CARET_W + ECHO_CARET_GAP;
    }
    // 已上屏文字（光标之后）
    let after_begin = start.max(cursor + pre_len);
    if after_begin < end {
        let seg: String = dchars[after_begin..end].iter().collect();
        body_font.draw_text_left_center_y(canvas, x, mid_y, &seg, FS_CONTROL, G_INK);
        x += body_font.text_width(&seg, FS_CONTROL) as i32;
    }
    if win.right_mark {
        body_font.draw_text_left_center_y(canvas, x, mid_y, "…", FS_CONTROL, G_MUTED);
    }
}

/// 绘制整个弹出面板（方案 A：浅灰底、白色圆角键帽、中/英反色切换）。
pub fn render(
    canvas: &mut Canvas,
    ui_font: &mut FontCtx,
    body_font: &mut FontCtx,
    kb: &PopupKeyboard,
    ime: &Ime,
    title: &str,
    primary_label: &str,
    status: &str,
    hint: &str,
    placeholder: &str,
) {
    if !kb.open { return; }
    let sw = SCREEN_W as i32;
    let sh = SCREEN_H as i32;
    // 面板顶线与浅灰底
    canvas.fill_rect(0, PANEL_TOP - 6, sw, 6, G_PANEL_LINE);
    canvas.fill_rect(0, PANEL_TOP, sw, sh - PANEL_TOP, G_PANEL);
    // 标题栏（56 高）：标题 20px 灰字 + 2px 竖分隔线 + 与输入框同步的回显区；右端状态右对齐；右侧光标键与收起键不变
    let hdr_mid = HEADER_Y + HEADER_H / 2;
    let mut echo_x0 = 24;
    if !title.is_empty() {
        let max_title_w = (ECHO_RIGHT_X - 24 - 30 - ECHO_MIN_W).max(0);
        let max_title_chars = (max_title_w / FS_SECONDARY as i32).max(1) as usize;
        let title_shown = clip(title, max_title_chars);
        let tw = ui_font.text_width(&title_shown, FS_SECONDARY) as i32;
        ui_font.draw_text_ink_left_center_y(canvas, 24, hdr_mid, &title_shown, FS_SECONDARY, G_MUTED);
        let div_x = 24 + tw + 14;
        canvas.fill_rect(div_x, hdr_mid - 12, 2, 24, G_DIVIDER);
        echo_x0 = div_x + 2 + 14;
    }
    let mut echo_right = ECHO_RIGHT_X;
    if !status.is_empty() {
        let max_status_w = ECHO_RIGHT_X - 16 - echo_x0 - ECHO_MIN_W;
        if max_status_w >= 60 {
            let status_clipped = clip(status, 14);
            let shown = fit_text_w(body_font, &status_clipped, FS_SECONDARY, max_status_w);
            if !shown.is_empty() {
                let sw = body_font.text_width(&shown, FS_SECONDARY) as i32;
                body_font.draw_text_ink_left_center_y(canvas, ECHO_RIGHT_X - sw, hdr_mid, &shown, FS_SECONDARY, G_MUTED);
                echo_right = ECHO_RIGHT_X - sw - 16;
            }
        }
    }
    draw_header_echo(canvas, body_font, ime, echo_x0, echo_right, hdr_mid, placeholder, hint);
    draw_cursor_btn(canvas, CUR_LEFT_X, HEADER_Y, CUR_BTN_W, HEADER_H, true, ime.can_cursor_left());
    draw_cursor_btn(canvas, CUR_RIGHT_X, HEADER_Y, CUR_BTN_W, HEADER_H, false, ime.can_cursor_right());
    draw_header_btn(canvas, ui_font, CLOSE_X, HEADER_Y, CLOSE_W, HEADER_H, "收起", true);
    // 候选栏：第一行联想推荐（书名/分类），第二行单字候选；都为空时展示键页提示
    let assoc = ime.assoc_candidates();
    let chars = ime.char_candidates();
    if !assoc.is_empty() || !chars.is_empty() {
        draw_cand_row(canvas, ui_font, body_font, &assoc, ime.assoc_page, ASSOC_Y);
        draw_cand_row(canvas, ui_font, body_font, &chars, ime.cand_page, CHAR_Y);
    } else {
        let page_hint = if kb.digits_only {
            "输入数字"
        } else {
            match kb.page {
                KeyPage::Letters => hint,
                KeyPage::Numbers => "数字输入",
                KeyPage::Symbols => "特殊符号",
            }
        };
        body_font.draw_text_box_centered(canvas, 20, CAND_Y, sw - 40, CAND_H * 2 + CAND_GAP, page_hint, FS_SECONDARY, G_MUTED);
    }
    // 三行内容键
    if let Some(rows) = page_rows(kb.page) {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            let keys = rows[row];
            for (i, ch) in keys.chars().enumerate() {
                let bx = 20 + i as i32 * (KEY_W + KEY_GAP);
                draw_letter_key(canvas, ui_font, bx, ry, KEY_W, KEY_H, "", &ch.to_string());
            }
            if row == 2 {
                key_face(canvas, PAGE_BACK_X, ry, PAGE_BACK_W, KEY_H, G_FN_FILL, G_FN_BORDER, G_FN_DEPTH, 14);
                draw_back_icon(canvas, PAGE_BACK_X + PAGE_BACK_W / 2, ry + KEY_H / 2, G_INK, G_FN_FILL);
            }
        }
    } else {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            let keys = KB_ROWS[row];
            if row == 2 {
                if kb.caps {
                    key_face(canvas, SHIFT_X, ry, SHIFT_W, KEY_H, 0, 0, 68, 14);
                    draw_shift_icon(canvas, SHIFT_X + SHIFT_W / 2, ry + KEY_H / 2, 255);
                } else {
                    key_face(canvas, SHIFT_X, ry, SHIFT_W, KEY_H, G_FN_FILL, G_FN_BORDER, G_FN_DEPTH, 14);
                    draw_shift_icon(canvas, SHIFT_X + SHIFT_W / 2, ry + KEY_H / 2, G_INK);
                }
            }
            let start = match row { 0 => 20, 1 => 82, _ => 216 };
            for (i, ch) in keys.chars().enumerate() {
                let bx = start + i as i32 * (KEY_W + KEY_GAP);
                let hint = KB_HINTS[row].get(i).copied().unwrap_or("");
                let label = letter_key_label(ch, kb.caps);
                draw_letter_key(canvas, ui_font, bx, ry, KEY_W, KEY_H, hint, &label);
            }
            if row == 2 {
                key_face(canvas, BACK_X, ry, BACK_W, KEY_H, G_FN_FILL, G_FN_BORDER, G_FN_DEPTH, 14);
                draw_back_icon(canvas, BACK_X + BACK_W / 2, ry + KEY_H / 2, G_INK, G_FN_FILL);
            }
        }
    }
    // 底部功能行
    let dy = ROW_Y[3];
    let sym_active = kb.page == KeyPage::Symbols && !kb.digits_only;
    draw_fn_key(canvas, ui_font, BTN_SYM_X, dy, BTN_SYM_W, KEY_H, "符号", sym_active, kb.digits_only);
    draw_lang_key(canvas, ui_font, BTN_LANG_X, dy, BTN_LANG_W, KEY_H, ime.ascii, kb.digits_only);
    draw_letter_key(canvas, ui_font, BTN_COMMA_X, dy, BTN_COMMA_W, KEY_H, "", "，");
    if kb.digits_only {
        key_face(canvas, BTN_SPACE_X, dy, BTN_SPACE_W, KEY_H, 240, 222, 0, 14);
        ui_font.draw_text_box_centered(canvas, BTN_SPACE_X, dy, BTN_SPACE_W, KEY_H, "空格", FS_CONTROL, G_DISABLED);
    } else {
        key_face(canvas, BTN_SPACE_X, dy, BTN_SPACE_W, KEY_H, 255, G_KEY_BORDER, G_KEY_DEPTH, 14);
        ui_font.draw_text_box_centered(canvas, BTN_SPACE_X, dy, BTN_SPACE_W, KEY_H, "空格", FS_CONTROL, G_INK);
    }
    draw_letter_key(canvas, ui_font, BTN_DOT_X, dy, BTN_DOT_W, KEY_H, "", "。");
    let num_active = kb.page == KeyPage::Numbers;
    draw_fn_key(canvas, ui_font, BTN_NUM_X, dy, BTN_NUM_W, KEY_H, "123", num_active, kb.digits_only);
    draw_primary_key(canvas, ui_font, BTN_PRIMARY_X, dy, BTN_PRIMARY_W, KEY_H, primary_label);
}

/// 命中测试与输入法状态更新；坐标不在面板内时返回 None。
pub fn tap(x: i32, y: i32, kb: &mut PopupKeyboard, ime: &mut Ime) -> KeyboardAction {
    if !kb.open || y < PANEL_TOP || y >= SCREEN_H as i32 { return KeyboardAction::None; }
    // 顶部提示行 / 收起
    if y >= HEADER_Y && y < HEADER_Y + HEADER_H {
        if x >= CLOSE_X && x < CLOSE_X + CLOSE_W {
            kb.open = false;
            return KeyboardAction::Close;
        }
        if x >= CUR_LEFT_X && x < CUR_LEFT_X + CUR_BTN_W {
            ime.cursor_left();
            return KeyboardAction::None;
        }
        if x >= CUR_RIGHT_X && x < CUR_RIGHT_X + CUR_BTN_W {
            ime.cursor_right();
            return KeyboardAction::None;
        }
        return KeyboardAction::None;
    }
    // 候选栏：按上下两行分别命中与翻页
    if y >= ASSOC_Y && y < CHAR_Y + CAND_H {
        let is_assoc = y < CHAR_Y;
        let cands = if is_assoc { ime.assoc_candidates() } else { ime.char_candidates() };
        if !cands.is_empty() {
            let pages = cand_pages(&cands);
            if x >= 1140 && x < 1216 {
                if pages.len() > 1 {
                    if is_assoc { ime.assoc_page = (ime.assoc_page + 1) % pages.len(); }
                    else { ime.cand_page = (ime.cand_page + 1) % pages.len(); }
                }
                return KeyboardAction::None;
            }
            let raw_page = if is_assoc { ime.assoc_page } else { ime.cand_page };
            let page = if raw_page < pages.len() { raw_page } else { 0 };
            if let Some(items) = pages.get(page) {
                for &(idx, bx, bw) in items {
                    if x >= bx && x < bx + bw {
                        if let Some(text) = cands.get(idx) { ime.commit(text.as_str()); }
                        return KeyboardAction::None;
                    }
                }
            }
        }
        return KeyboardAction::None;
    }
    // 三行内容键
    if let Some(rows) = page_rows(kb.page) {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            if y >= ry && y < ry + KEY_H {
                if row == 2 && x >= PAGE_BACK_X && x < PAGE_BACK_X + PAGE_BACK_W {
                    ime.backspace();
                    return KeyboardAction::None;
                }
                let keys = rows[row];
                if x < 20 { return KeyboardAction::None; }
                let col = ((x - 20) / (KEY_W + KEY_GAP)) as usize;
                let bx = 20 + col as i32 * (KEY_W + KEY_GAP);
                if col < keys.chars().count() && x < bx + KEY_W {
                    if let Some(ch) = keys.chars().nth(col) { ime.push_char(ch); }
                }
                return KeyboardAction::None;
            }
        }
    } else {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            if y >= ry && y < ry + KEY_H {
                if row == 2 {
                    if x >= SHIFT_X && x < SHIFT_X + SHIFT_W {
                        kb.caps = !kb.caps;
                        return KeyboardAction::None;
                    }
                    if x >= BACK_X && x < BACK_X + BACK_W {
                        ime.backspace();
                        return KeyboardAction::None;
                    }
                }
                let keys = KB_ROWS[row];
                let start = match row { 0 => 20, 1 => 82, _ => 216 };
                if x < start { return KeyboardAction::None; }
                let col = ((x - start) / (KEY_W + KEY_GAP)) as usize;
                let bx = start + col as i32 * (KEY_W + KEY_GAP);
                if col < keys.len() && x < bx + KEY_W {
                    if let Some(ch) = keys.chars().nth(col) {
                        let c = if ime.ascii && kb.caps { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() };
                        ime.push_letter(c);
                    }
                }
                return KeyboardAction::None;
            }
        }
    }
    // 底部功能行
    let dy = ROW_Y[3];
    if y >= dy && y < dy + KEY_H {
        if x >= BTN_SYM_X && x < BTN_SYM_X + BTN_SYM_W {
            if !kb.digits_only {
                kb.page = if kb.page == KeyPage::Symbols { KeyPage::Letters } else { KeyPage::Symbols };
            }
        } else if x >= BTN_LANG_X && x < BTN_LANG_X + BTN_LANG_W {
            if !kb.digits_only {
                ime.toggle_mode();
                kb.page = KeyPage::Letters;
            }
        } else if x >= BTN_COMMA_X && x < BTN_COMMA_X + BTN_COMMA_W {
            if !kb.digits_only { ime.push_char('，'); }
        } else if x >= BTN_SPACE_X && x < BTN_SPACE_X + BTN_SPACE_W {
            if !kb.digits_only { ime.push_space(); }
        } else if x >= BTN_DOT_X && x < BTN_DOT_X + BTN_DOT_W {
            if !kb.digits_only { ime.push_char('。'); }
        } else if x >= BTN_NUM_X && x < BTN_NUM_X + BTN_NUM_W {
            if !kb.digits_only {
                kb.page = if kb.page == KeyPage::Numbers { KeyPage::Letters } else { KeyPage::Numbers };
            }
        } else if x >= BTN_PRIMARY_X && x < BTN_PRIMARY_X + BTN_PRIMARY_W {
            return KeyboardAction::Submit;
        }
    }
    KeyboardAction::None
}

/// 长按字母键：直接输出键帽上方的小号提示字符（数字 / 符号）；其它键无动作。
pub fn long_press(x: i32, y: i32, kb: &mut PopupKeyboard, ime: &mut Ime) -> KeyboardAction {
    if !kb.open || kb.page != KeyPage::Letters || y < PANEL_TOP || y >= SCREEN_H as i32 {
        return KeyboardAction::None;
    }
    let mut hit: Option<&str> = None;
    for row in 0..3usize {
        let ry = ROW_Y[row];
        if y < ry || y >= ry + KEY_H { continue; }
        let (start, count) = match row { 0 => (20, 10), 1 => (82, 9), _ => (216, 7) };
        if x < start { return KeyboardAction::None; }
        let col = ((x - start) / (KEY_W + KEY_GAP)) as usize;
        let bx = start + col as i32 * (KEY_W + KEY_GAP);
        if col < count && x < bx + KEY_W {
            hit = KB_HINTS[row].get(col).copied();
        }
        break;
    }
    if let Some(h) = hit {
        if let Some(ch) = h.chars().next() {
            if !ime.pinyin.is_empty() { ime.flush_pinyin(); }
            ime.push_char(ch);
        }
    }
    KeyboardAction::None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_kb() -> (PopupKeyboard, Ime) {
        let mut kb = PopupKeyboard::new();
        kb.open();
        (kb, Ime::new())
    }
    fn test_font() -> FontCtx {
        let mut cands: Vec<String> = Vec::new();
        if let Ok(p) = std::env::var("LEGADO_TEST_FONT") {
            if !p.trim().is_empty() { cands.push(p); }
        }
        cands.push("/usr/java/lib/fonts/STHeitiMedium.ttf".to_string());
        cands.push(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/test-font.ttf").to_string());
        for p in cands {
            if let Ok(f) = FontCtx::load(&p) { return f; }
        }
        panic!("load test font failed: set LEGADO_TEST_FONT or provide assets/test-font.ttf");
    }
    fn r0(i: i32) -> i32 { 20 + i * (KEY_W + KEY_GAP) + 10 }
    fn r1(i: i32) -> i32 { 82 + i * (KEY_W + KEY_GAP) + 10 }
    fn r2(i: i32) -> i32 { 216 + i * (KEY_W + KEY_GAP) + 10 }
    fn cand(i: i32) -> i32 { 20 + i * (KEY_W + KEY_GAP) + 10 }

    #[test]
    fn tap_close_button_collapses_popup() {
        let (mut kb, mut ime) = open_kb();
        assert_eq!(tap(CLOSE_X + 10, HEADER_Y + 10, &mut kb, &mut ime), KeyboardAction::Close);
        assert!(!kb.open);
    }

    #[test]
    fn tap_primary_returns_submit() {
        let (mut kb, mut ime) = open_kb();
        assert_eq!(tap(BTN_PRIMARY_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime), KeyboardAction::Submit);
        assert!(kb.open);
    }

    #[test]
    fn digits_only_accepts_numbers_and_ignores_mode_keys() {
        let mut kb = PopupKeyboard::new();
        let mut ime = Ime::new();
        kb.open_digits();
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(r0(9), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10");
        assert_eq!(kb.page, KeyPage::Numbers);
        tap(BTN_LANG_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        tap(BTN_SYM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        tap(BTN_SPACE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        tap(BTN_NUM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10");
        assert!(kb.digits_only);
        assert_eq!(kb.page, KeyPage::Numbers);
        tap(PAGE_BACK_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "1");
        assert_eq!(tap(BTN_PRIMARY_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime), KeyboardAction::Submit);
    }

    #[test]
    fn qwerty_candidate_flow_works_inside_panel() {
        let (mut kb, mut ime) = open_kb();
        // x (row2 col1), i (row0 col7), u (row0 col6)
        tap(r2(1), ROW_Y[2] + 10, &mut kb, &mut ime);
        tap(r0(7), ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(r0(6), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.pinyin, "xiu");
        let cc = ime.char_candidates();
        assert!(!cc.is_empty());
        // 点选第二行的第 1 个单字候选
        tap(cand(0), CHAR_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, cc[0]);
        assert_eq!(ime.text.chars().count(), 1);
        assert!(ime.pinyin.is_empty());
    }

    #[test]
    fn candidate_paging_and_lang_button_work() {
        let (mut kb, mut ime) = open_kb();
        // yi: y (row0 col5), i (row0 col7)
        tap(r0(5), ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(r0(7), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.cand_page, 0);
        tap(1140 + 10, CHAR_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.cand_page, 1, "候选应翻到下一页");
        // 清空（上半屏弹窗按钮）+ 中/英切换
        let mut font = test_font();
        assert_eq!(dialog_tap(DLG_CLEAR_X + 10, DIALOG_Y + 30, &mut kb, &mut ime, &mut font), KeyboardAction::None);
        assert_eq!(ime.pinyin, "");
        tap(BTN_LANG_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert!(ime.ascii);
        // 英文大写：Shift + 字母
        tap(SHIFT_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert!(kb.caps);
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "Q");
        // 方案 A 大按钮：光标左键 76×56 命中
        tap(CUR_LEFT_X + 10, HEADER_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.cursor, 0);
    }

    #[test]
    fn numbers_and_symbols_pages_type_ascii_and_page_cycle() {
        let (mut kb, mut ime) = open_kb();
        tap(BTN_NUM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(kb.page, KeyPage::Numbers);
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime); // 1
        tap(r0(9), ROW_Y[0] + 10, &mut kb, &mut ime); // 0
        tap(r1(1), ROW_Y[1] + 10, &mut kb, &mut ime); // /
        tap(r0(2), ROW_Y[2] + 10, &mut kb, &mut ime); // ?
        assert_eq!(ime.text, "10/?");
        tap(PAGE_BACK_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10/");
        tap(BTN_SYM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(kb.page, KeyPage::Symbols);
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime); // @
        tap(r0(9), ROW_Y[0] + 10, &mut kb, &mut ime); // _
        assert_eq!(ime.text, "10/@_");
        tap(BTN_SYM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(kb.page, KeyPage::Letters);
    }

    #[test]
    fn symbol_page_rows_fit_ten_or_nine_columns() {
        for (row, s) in NUM_ROWS.iter().enumerate() {
            let n = s.chars().count();
            assert!(n == 10 || (row == 2 && n == 9), "NUM_ROWS[{row}] len={n}");
        }
        for (row, s) in SYM_ROWS.iter().enumerate() {
            let n = s.chars().count();
            assert!(n == 10 || (row == 2 && n == 9), "SYM_ROWS[{row}] len={n}");
        }
    }

    #[test]
    fn long_press_outputs_secondary_hint_symbols() {
        let (mut kb, mut ime) = open_kb();
        long_press(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime); // Q 上方 1
        long_press(r1(0), ROW_Y[1] + 10, &mut kb, &mut ime); // A 上方 -
        long_press(r2(0), ROW_Y[2] + 10, &mut kb, &mut ime); // Z 上方 @
        assert_eq!(ime.text, "1-@");
        // 没有提示的键（Shift / 退格 / 空格）长按不输出
        long_press(SHIFT_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        long_press(BACK_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        long_press(BTN_SPACE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "1-@");
        // 数字页没有提示字符，长按无动作
        tap(BTN_NUM_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        long_press(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "1-@");
    }

    #[test]
    fn dialog_buttons_close_and_clear() {
        let (mut kb, mut ime) = open_kb();
        ime.set_text("abc");
        let mut font = test_font();
        assert_eq!(dialog_tap(DLG_CLOSE_X + 10, DIALOG_Y + 30, &mut kb, &mut ime, &mut font), KeyboardAction::Close);
        assert!(!kb.open);
        let (mut kb2, mut ime2) = open_kb();
        ime2.set_text("abc");
        dialog_tap(DLG_CLEAR_X + 10, DIALOG_Y + 30, &mut kb2, &mut ime2, &mut font);
        assert_eq!(ime2.text, "");
        assert!(kb2.open);
    }

    #[test]
    fn header_cursor_buttons_move_and_edit_in_middle() {
        let (mut kb, mut ime) = open_kb();
        ime.set_text("abcd");
        ime.ascii = true;
        tap(CUR_LEFT_X + 10, HEADER_Y + 10, &mut kb, &mut ime);
        tap(CUR_LEFT_X + 10, HEADER_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.cursor, 2);
        // row2 col1 = X -> 英文小写 x，插到光标处
        tap(r2(1), ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "abxcd");
        assert_eq!(ime.cursor, 3);
        // 退格删除光标前字符
        tap(BACK_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "abcd");
        assert_eq!(ime.cursor, 2);
        tap(CUR_RIGHT_X + 10, HEADER_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.cursor, 3);
    }

    #[test]
    fn dialog_field_click_moves_cursor() {
        let (mut kb, mut ime) = open_kb();
        ime.set_text("abcd");
        let mut font = test_font();
        let fx = DIALOG_X + 36;
        let fy = DIALOG_Y + 80;
        let fw = DIALOG_W - 72;
        dialog_tap(fx + 24, fy + 40, &mut kb, &mut ime, &mut font);
        assert_eq!(ime.cursor, 0);
        dialog_tap(fx + fw - 30, fy + 40, &mut kb, &mut ime, &mut font);
        assert_eq!(ime.cursor, 4);
    }

    #[test]
    fn assoc_and_char_candidates_use_two_rows() {
        let (mut kb, mut ime) = open_kb();
        for ch in "santi".chars() { ime.push_letter(ch); }
        let assoc = ime.assoc_candidates();
        assert_eq!(assoc.first().map(|s| s.as_str()), Some("三体"), "assoc={:?}", assoc);
        assert!(ime.char_candidates().iter().all(|s| s.chars().count() == 1));
        // 第一行点选联想书名
        tap(20 + 10, ASSOC_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "三体");
        assert!(ime.pinyin.is_empty());
    }

    #[test]
    fn header_echo_fits_between_title_and_cursor_buttons() {
        assert_eq!(ECHO_RIGHT_X, CUR_LEFT_X - 20);
        assert_eq!(ECHO_RIGHT_X, 932);
        assert!(ECHO_RIGHT_X > 24 + 80 + 30, "标题「搜索输入」后回显仍应足够宽");
        assert!(HEADER_Y + HEADER_H <= ASSOC_Y, "标题栏不能压到候选栏");
    }

    #[test]
    fn letter_keycaps_are_lowercase_until_shift_locks() {
        for ch in KB_ROWS.iter().flat_map(|row| row.chars()) {
            assert_eq!(letter_key_label(ch, false), ch.to_ascii_lowercase().to_string());
            assert_eq!(letter_key_label(ch, true), ch.to_ascii_uppercase().to_string());
        }
        let (mut kb, mut ime) = open_kb();
        assert!(!kb.caps);
        // 默认小写：英文模式直接输入小写
        tap(BTN_LANG_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert!(ime.ascii);
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "q");
        // 按大写键后才切大写
        tap(SHIFT_X + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert!(kb.caps);
        tap(r0(0), ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "qQ");
    }

    #[test]
    fn candidate_text_and_rows_are_enlarged_without_overlap() {
        assert!(CAND_H >= 56, "候选行高应增大");
        assert_eq!(cand_font_size("好"), FS_TITLE, "短候选使用 Title 角色");
        assert_eq!(cand_font_size("你好"), FS_TITLE);
        assert_eq!(cand_font_size("诡秘之主"), FS_ITEM_TITLE);
        assert_eq!(cand_font_size("异常生物见闻"), FS_BODY);
        assert_eq!(cand_font_size("异常生物见闻录"), FS_SECONDARY);
        assert_eq!(cand_font_size("hello"), FS_BODY);
        assert!(CHAR_Y + CAND_H <= ROW_Y[0], "候选栏不能与键区重叠");
        assert!(ROW_Y[3] + KEY_H <= crate::fb::SCREEN_H as i32, "键区不能超出屏幕");
    }
}
