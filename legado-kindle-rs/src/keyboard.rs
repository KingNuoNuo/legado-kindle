//! 可复用弹出式软键盘：默认收起，由宿主页面决定何时弹出与提交动作。
use crate::draw::{Canvas, FontCtx};
use crate::fb::{SCREEN_H, SCREEN_W};
use crate::ime::Ime;

pub const PANEL_TOP: i32 = 848;
const HEADER_Y: i32 = PANEL_TOP + 14;
const HEADER_H: i32 = 52;
const CLOSE_W: i32 = 140;
const CLOSE_X: i32 = SCREEN_W as i32 - 24 - CLOSE_W;
const CAND_Y: i32 = PANEL_TOP + 78;
const CAND_H: i32 = 86;
const CAND_COUNT: usize = 9;
const KEY_W: i32 = 116;
const KEY_GAP: i32 = 8;
const KEY_H: i32 = 150;
const ROW_Y: [i32; 4] = [PANEL_TOP + 178, PANEL_TOP + 338, PANEL_TOP + 498, PANEL_TOP + 658];
const KB_ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const NUM_ROWS: [&str; 3] = ["1234567890", "-/:;()$&@\"", ".,?!'\"#%+"];
const SYM_ROWS: [&str; 3] = ["@#$%&*()-_", "+=[]{}|/\\`", "~^;:'\"<>?"];
const BTN_MODE_X: i32 = 20;
const BTN_MODE_W: i32 = 196;
const BTN_PAGE_X: i32 = 224;
const BTN_PAGE_W: i32 = 196;
const BTN_SPACE_X: i32 = 428;
const BTN_SPACE_W: i32 = 436;
const BTN_CLEAR_X: i32 = 872;
const BTN_CLEAR_W: i32 = 128;
const BTN_PRIMARY_X: i32 = 1008;
const BTN_PRIMARY_W: i32 = 244;

const G_INK: u8 = 0;
const G_MUTED: u8 = 102;
const G_BORDER: u8 = 153;
const G_SHADOW: u8 = 204;
const G_SURFACE_ALT: u8 = 238;
const FS_LABEL: u32 = 32;
const FS_KEY: u32 = 40;
const FS_BODY: u32 = 28;
const FS_META: u32 = 24;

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
}

impl Default for PopupKeyboard {
    fn default() -> Self { Self::new() }
}

impl PopupKeyboard {
    pub fn new() -> Self { Self { open: false, page: KeyPage::Letters, digits_only: false } }
    pub fn open(&mut self) { self.open = true; self.page = KeyPage::Letters; self.digits_only = false; }
    pub fn open_digits(&mut self) { self.open = true; self.page = KeyPage::Numbers; self.digits_only = true; }
    pub fn close(&mut self) { self.open = false; }
    pub fn next_page(&mut self) {
        self.page = match self.page {
            KeyPage::Letters => KeyPage::Numbers,
            KeyPage::Numbers => KeyPage::Symbols,
            KeyPage::Symbols => KeyPage::Letters,
        };
    }
}

fn clip(s: &str, max_chars: usize) -> String {
    let mut it = s.chars();
    let head: String = it.by_ref().take(max_chars).collect();
    if it.next().is_some() { format!("{}…", head) } else { head }
}

fn draw_button(canvas: &mut Canvas, ui_font: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, active: bool) {
    if active {
        canvas.fill_rect(x, y, w, h, 0);
        ui_font.draw_text_box_centered(canvas, x, y, w, h, label, size, 255);
    } else {
        canvas.fill_rect(x, y, w, h, G_SURFACE_ALT);
        canvas.frame_rect(x, y, w, h, 2, G_BORDER);
        ui_font.draw_text_box_centered(canvas, x, y, w, h, label, size, G_INK);
    }
}

fn page_rows(page: KeyPage) -> Option<&'static [&'static str; 3]> {
    match page {
        KeyPage::Letters => None,
        KeyPage::Numbers => Some(&NUM_ROWS),
        KeyPage::Symbols => Some(&SYM_ROWS),
    }
}

fn page_label(page: KeyPage) -> &'static str {
    match page {
        KeyPage::Letters => "123",
        KeyPage::Numbers => "符号",
        KeyPage::Symbols => "字母",
    }
}

/// 绘制整个弹出面板（遮住下方页面与底部导航，直到宿主收起）。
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
) {
    if !kb.open { return; }
    let sw = SCREEN_W as i32;
    let sh = SCREEN_H as i32;
    // 面板阴影 + 面板底 + 顶部墨线
    canvas.fill_rect(0, PANEL_TOP - 6, sw, 6, G_SHADOW);
    canvas.fill_rect(0, PANEL_TOP, sw, sh - PANEL_TOP, 255);
    canvas.fill_rect(0, PANEL_TOP, sw, 2, G_BORDER);
    // 标题栏：左标题、中提示/状态、右“收起”
    ui_font.draw_text(canvas, 40, HEADER_Y + 10, title, FS_LABEL, G_INK);
    if !status.is_empty() {
        body_font.draw_text(canvas, 240, HEADER_Y + 14, &clip(status, 26), FS_META, G_MUTED);
    }
    draw_button(canvas, ui_font, CLOSE_X, HEADER_Y, CLOSE_W, HEADER_H, "收起", FS_BODY, false);
    // 候选栏；无候选时展示当前键页/模式提示
    let cands = ime.candidates();
    if !cands.is_empty() {
        let start = ime.cand_page * CAND_COUNT;
        for i in 0..CAND_COUNT {
            if let Some(ch) = cands.get(start + i) {
                let bx = 40 + i as i32 * (KEY_W + KEY_GAP);
                canvas.fill_rect(bx, CAND_Y, KEY_W, CAND_H, G_SURFACE_ALT);
                canvas.frame_rect(bx, CAND_Y, KEY_W, CAND_H, 2, G_BORDER);
                let s = ch.to_string();
                body_font.draw_text_box_centered(canvas, bx, CAND_Y, KEY_W, CAND_H, &s, FS_KEY, 0);
            }
        }
        let pages = (cands.len() + CAND_COUNT - 1) / CAND_COUNT;
        if pages > 1 {
            draw_button(canvas, ui_font, 1156, CAND_Y, 76, CAND_H, "更", FS_LABEL, false);
        }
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
        body_font.draw_text_box_centered(canvas, 40, CAND_Y, sw - 80, CAND_H, page_hint, FS_BODY, G_MUTED);
    }
    // 三行内容键
    if let Some(rows) = page_rows(kb.page) {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            let keys = rows[row];
            for (i, ch) in keys.chars().enumerate() {
                let bx = 20 + i as i32 * (KEY_W + KEY_GAP);
                let s = ch.to_string();
                draw_button(canvas, ui_font, bx, ry, KEY_W, KEY_H, &s, FS_KEY, false);
            }
            if row == 2 {
                draw_button(canvas, ui_font, 20 + 9 * (KEY_W + KEY_GAP), ry, KEY_W, KEY_H, "退格", FS_LABEL, false);
            }
        }
    } else {
        for row in 0..3usize {
            let ry = ROW_Y[row];
            let keys = KB_ROWS[row];
            let start = match row { 0 => 20, 1 => 82, _ => 42 };
            for (i, ch) in keys.chars().enumerate() {
                let bx = start + i as i32 * (KEY_W + KEY_GAP);
                let s = ch.to_string();
                draw_button(canvas, ui_font, bx, ry, KEY_W, KEY_H, &s, FS_KEY, false);
            }
            if row == 2 {
                draw_button(canvas, ui_font, 910, ry, 320, KEY_H, "退格", FS_LABEL, false);
            }
        }
    }
    // 底部功能行
    let dy = ROW_Y[3];
    let mode_label = if kb.digits_only { "数字" } else if ime.ascii { "英文" } else { "拼音" };
    draw_button(canvas, ui_font, BTN_MODE_X, dy, BTN_MODE_W, KEY_H, mode_label, FS_LABEL, ime.ascii && !kb.digits_only);
    let page_text = if kb.digits_only { "数字" } else { page_label(kb.page) };
    draw_button(canvas, ui_font, BTN_PAGE_X, dy, BTN_PAGE_W, KEY_H, page_text, FS_LABEL, false);
    draw_button(canvas, ui_font, BTN_SPACE_X, dy, BTN_SPACE_W, KEY_H, "空格", FS_LABEL, false);
    draw_button(canvas, ui_font, BTN_CLEAR_X, dy, BTN_CLEAR_W, KEY_H, "清空", FS_BODY, false);
    draw_button(canvas, ui_font, BTN_PRIMARY_X, dy, BTN_PRIMARY_W, KEY_H, primary_label, FS_LABEL, true);
}

/// 命中测试与输入法状态更新；坐标不在面板内时返回 None。
pub fn tap(x: i32, y: i32, kb: &mut PopupKeyboard, ime: &mut Ime) -> KeyboardAction {
    if !kb.open || y < PANEL_TOP || y >= SCREEN_H as i32 { return KeyboardAction::None; }
    // 标题栏 / 收起
    if y >= HEADER_Y && y < HEADER_Y + HEADER_H {
        if x >= CLOSE_X && x < CLOSE_X + CLOSE_W {
            kb.open = false;
            return KeyboardAction::Close;
        }
        return KeyboardAction::None;
    }
    // 候选栏
    if y >= CAND_Y && y < CAND_Y + CAND_H {
        let cands = ime.candidates();
        if !cands.is_empty() {
            if x >= 1156 && x <= 1232 {
                let pages = (cands.len() + CAND_COUNT - 1) / CAND_COUNT;
                if pages > 1 { ime.cand_page = (ime.cand_page + 1) % pages; }
                return KeyboardAction::None;
            }
            for i in 0..CAND_COUNT {
                let bx = 40 + i as i32 * (KEY_W + KEY_GAP);
                if x >= bx && x < bx + KEY_W {
                    let idx = ime.cand_page * CAND_COUNT + i;
                    if let Some(ch) = cands.get(idx).copied() { ime.commit(ch); }
                    return KeyboardAction::None;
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
                if row == 2 && x >= 20 + 9 * (KEY_W + KEY_GAP) {
                    ime.backspace();
                    return KeyboardAction::None;
                }
                let keys = rows[row];
                let start = 20;
                if x < start { return KeyboardAction::None; }
                let col = ((x - start) / (KEY_W + KEY_GAP)) as usize;
                let bx = start + col as i32 * (KEY_W + KEY_GAP);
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
                if row == 2 && x >= 910 {
                    ime.backspace();
                    return KeyboardAction::None;
                }
                let keys = KB_ROWS[row];
                let start = match row { 0 => 20, 1 => 82, _ => 42 };
                if x < start { return KeyboardAction::None; }
                let col = ((x - start) / (KEY_W + KEY_GAP)) as usize;
                let bx = start + col as i32 * (KEY_W + KEY_GAP);
                if col < keys.len() && x < bx + KEY_W {
                    if let Some(ch) = keys.chars().nth(col) { ime.push_letter(ch); }
                }
                return KeyboardAction::None;
            }
        }
    }
    // 底部功能行
    let dy = ROW_Y[3];
    if y >= dy && y < dy + KEY_H {
        if x >= BTN_MODE_X && x < BTN_MODE_X + BTN_MODE_W {
            if !kb.digits_only {
                ime.toggle_mode();
                kb.page = KeyPage::Letters;
            }
        } else if x >= BTN_PAGE_X && x < BTN_PAGE_X + BTN_PAGE_W {
            if !kb.digits_only { kb.next_page(); }
        } else if x >= BTN_SPACE_X && x < BTN_SPACE_X + BTN_SPACE_W {
            if !kb.digits_only { ime.push_space(); }
        } else if x >= BTN_CLEAR_X && x < BTN_CLEAR_X + BTN_CLEAR_W {
            ime.clear();
        } else if x >= BTN_PRIMARY_X && x <= BTN_PRIMARY_X + BTN_PRIMARY_W {
            return KeyboardAction::Submit;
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
        // 数字页第 0 行第 0 列 = '1'，第 9 列 = '0'
        tap(20 + 10, ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(20 + 9 * (KEY_W + KEY_GAP) + 10, ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10");
        assert_eq!(kb.page, KeyPage::Numbers);
        // 模式/翻页/空格在数字模式下无效
        tap(BTN_MODE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        tap(BTN_PAGE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        tap(BTN_SPACE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10");
        assert!(kb.digits_only);
        assert_eq!(kb.page, KeyPage::Numbers);
        // 退格与主操作键
        tap(20 + 9 * (KEY_W + KEY_GAP) + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "1");
        assert_eq!(tap(BTN_PRIMARY_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime), KeyboardAction::Submit);
    }

    #[test]
    fn qwerty_candidate_flow_works_inside_panel() {
        let (mut kb, mut ime) = open_kb();
        // x (row2 col1), i (row0 col7), u (row0 col6)
        tap(224, ROW_Y[2] + 10, &mut kb, &mut ime);
        tap(946, ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(822, ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.pinyin, "xiu");
        // 第 2 个候选“修”
        tap(222, CAND_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "修");
        assert!(ime.pinyin.is_empty());
    }

    #[test]
    fn candidate_paging_and_mode_buttons_work() {
        let (mut kb, mut ime) = open_kb();
        // yi: y (row0 col5), i (row0 col7)
        tap(698, ROW_Y[0] + 10, &mut kb, &mut ime);
        tap(946, ROW_Y[0] + 10, &mut kb, &mut ime);
        assert_eq!(ime.cand_page, 0);
        tap(1194, CAND_Y + 10, &mut kb, &mut ime);
        assert_eq!(ime.cand_page, 1, "候选应翻到下一页");
        // 清空 + 英文模式
        tap(BTN_CLEAR_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(ime.pinyin, "");
        tap(BTN_MODE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert!(ime.ascii);
    }

    #[test]
    fn numbers_and_symbols_pages_type_ascii_and_page_cycle() {
        let (mut kb, mut ime) = open_kb();
        // 数字页
        tap(BTN_PAGE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(kb.page, KeyPage::Numbers);
        tap(20 + 0 * (KEY_W + KEY_GAP) + 10, ROW_Y[0] + 10, &mut kb, &mut ime); // 1
        tap(20 + 9 * (KEY_W + KEY_GAP) + 10, ROW_Y[0] + 10, &mut kb, &mut ime); // 0
        tap(20 + 1 * (KEY_W + KEY_GAP) + 10, ROW_Y[1] + 10, &mut kb, &mut ime); // /
        tap(20 + 2 * (KEY_W + KEY_GAP) + 10, ROW_Y[2] + 10, &mut kb, &mut ime); // ?
        assert_eq!(ime.text, "10/?");
        // 退格
        tap(20 + 9 * (KEY_W + KEY_GAP) + 10, ROW_Y[2] + 10, &mut kb, &mut ime);
        assert_eq!(ime.text, "10/");
        // 符号页
        tap(BTN_PAGE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
        assert_eq!(kb.page, KeyPage::Symbols);
        tap(20 + 0 * (KEY_W + KEY_GAP) + 10, ROW_Y[0] + 10, &mut kb, &mut ime); // @
        tap(20 + 9 * (KEY_W + KEY_GAP) + 10, ROW_Y[0] + 10, &mut kb, &mut ime); // _
        assert_eq!(ime.text, "10/@_");
        // 回到字母页
        tap(BTN_PAGE_X + 10, ROW_Y[3] + 10, &mut kb, &mut ime);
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
}
