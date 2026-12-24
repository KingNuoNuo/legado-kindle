use super::*;

/// 阅读页选区面板尺寸与命中布局（与 design/notes/toolbar-b 对齐）
const SEL_SHEET_H: i32 = 200;
const SEL_CHIPS: [(&str, i32, i32, u8); 4] = [
    ("反白", 180, 120, 0),
    ("下划线", 316, 140, 1),
    ("波浪线", 472, 140, 2),
    ("清除标记", 628, 160, 3),
];
const SEL_ACTIONS: [(&str, i32, i32, bool); 4] = [
    ("写想法", 56, 320, true),
    ("查词", 392, 260, false),
    ("复制", 668, 260, false),
    ("取消", 944, 260, false),
];

/// 选区手柄（图钉）下方圆点的垂直偏移与半径（按字号缩放）
const SEL_KNOB_DY: f32 = 20.0;
const SEL_KNOB_R: f32 = 14.0;

/// 当前页排版几何：每行顶边 y、章节绝对字符起点与文本（与 render_reader 行布局一致）。
struct SelGeom {
    chapter: usize,
    page_start: usize,
    page_end: usize,
    size: u32,
    line_h: i32,
    ml: i32,
    tops: Vec<i32>,
    bases: Vec<usize>,
    lines: Vec<String>,
}

impl App {
    fn notes_for_book(&self, book_id: &str) -> Vec<BookNote> {
        let mut v: Vec<BookNote> = self.notes.iter().filter(|n| n.book_id == book_id).cloned().collect();
        v.sort_by_key(|n| (n.chapter, n.char_offset));
        v
    }

    fn note_upsert(&mut self, book_id: String, book_title: String, chapter: usize, chapter_title: String,
                   char_offset: usize, len: usize, quote: String, style: u8, note_text: String) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.book_id == book_id && n.chapter == chapter && n.char_offset == char_offset && n.len == len) {
            n.style = style;
            n.note = note_text;
            n.quote = quote;
            n.created_at = now_ts();
        } else {
            self.notes.push(BookNote {
                book_id, book_title, chapter, chapter_title,
                char_offset, len, quote, style, note: note_text, created_at: now_ts(),
            });
        }
        self.store.save_notes(&self.notes);
        self.sel = None;
        self.note_editor = None;
        self.message = "已保存笔记".to_string();
        self.flash = true;
    }

    fn note_save(&mut self, style: u8, note_text: String) {
        let Some(sel) = self.sel.clone() else { return };
        let (book_id, book_title, chapter_title) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.get(sel.chapter).map(|c| c.title.clone()).unwrap_or_default()),
            None => return,
        };
        self.note_upsert(book_id, book_title, sel.chapter, chapter_title, sel.char_offset, sel.len, sel.quote.clone(), style, note_text);
    }

    /// 保存笔记编辑面板里的内容（面板打开时 self.sel 已清空，不能用选区上下文）。
    fn note_save_from_editor(&mut self, style: u8, note_text: String) {
        let Some(ed) = self.note_editor.clone() else { return };
        self.note_upsert(ed.book_id, ed.book_title, ed.chapter, ed.chapter_title, ed.char_offset, ed.len, ed.quote, style, note_text);
    }

    /// 清除当前选区覆盖的标记（同一本书同一章有重叠的笔记/划线）。
    fn note_clear_selection(&mut self) {
        let Some(sel) = self.sel.clone() else { return };
        let Some(book_id) = self.reader.as_ref().map(|r| r.book_id.clone()) else { return };
        let start = sel.char_offset;
        let end = start + sel.len.max(1);
        let before = self.notes.len();
        self.notes.retain(|n| !(n.book_id == book_id && n.chapter == sel.chapter
            && n.char_offset < end && start < n.char_offset + n.len));
        if self.notes.len() != before { self.store.save_notes(&self.notes); }
        self.sel = None;
        self.message = "已清除标记".to_string();
        self.flash = true;
    }

    fn sel_note_style(&self, sel: &SelState) -> Option<u8> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.as_str()).unwrap_or("");
        self.notes.iter()
            .find(|n| n.book_id == book_id && n.chapter == sel.chapter && n.char_offset == sel.char_offset && n.len == sel.len)
            .map(|n| n.style)
    }

    fn sel_page_geom(&mut self) -> Option<SelGeom> {
        let (chapter, page_idx, lines, jus, start_char) = match &self.reader {
            Some(r) => {
                let p = r.pages.get(r.page)?;
                (r.chapter, r.page, p.lines.clone(), p.justify.clone(), p.start_char)
            }
            None => return None,
        };
        if lines.is_empty() { return None; }
        let (size, line_h, top, _) = reader_metrics(&self.config, false);
        let ml = self.config.pad_left() as i32;
        let mr = self.config.pad_right() as i32;
        let title_h = if page_idx == 0 { title_block_height(&self.config, size, line_h) } else { 0 };
        let para_gap_px = (size as f32 * self.config.paragraph_spacing.max(0.0)).round() as i32;
        let mut tops = Vec::with_capacity(lines.len());
        let mut bases = Vec::with_capacity(lines.len());
        let mut y = top + title_h;
        let mut base = start_char;
        for (i, line) in lines.iter().enumerate() {
            tops.push(y);
            bases.push(base);
            base += line.chars().count();
            let is_img = image::parse_marker(line).is_some();
            let wrapped = jus.get(i).copied().unwrap_or(false);
            if is_img || line.is_empty() {
                y += line_h;
            } else {
                y += line_h;
                if !wrapped { y += para_gap_px; }
            }
        }
        let _ = mr;
        Some(SelGeom { chapter, page_start: start_char, page_end: base, size, line_h, ml, tops, bases, lines })
    }

    fn sel_line_x(&mut self, g: &SelGeom, li: usize, ci: usize) -> i32 {
        let Some(line) = g.lines.get(li) else { return g.ml };
        let spacing = self.config.letter_spacing * g.size as f32;
        let mut pen = g.ml as f32;
        for (i, ch) in line.chars().enumerate() {
            if i >= ci { break; }
            let mut a = self.font.advance(ch, g.size);
            if ch != ' ' && ch != '\u{3000}' { a += spacing; }
            pen += a;
        }
        pen.round() as i32
    }

    /// 按落点 x 取本行被点中的字符下标（按字形中心判断，超出末尾取末字）。
    fn sel_char_at(&mut self, g: &SelGeom, li: usize, x: i32) -> usize {
        let Some(line) = g.lines.get(li) else { return 0; };
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() { return 0; }
        let spacing = self.config.letter_spacing * g.size as f32;
        let target = (x - g.ml) as f32;
        let mut pen = 0f32;
        for (i, ch) in chars.iter().enumerate() {
            let mut a = self.font.advance(*ch, g.size);
            if *ch != ' ' && *ch != '\u{3000}' { a += spacing; }
            if target < pen + a * 0.5 { return i; }
            pen += a;
        }
        chars.len() - 1
    }

    /// 当前页面上按落点取最近的字符边界（绝对章节偏移，范围限制在 page_start..=page_end）。
    fn sel_boundary_at(&mut self, g: &SelGeom, x: i32, y: i32) -> usize {
        let n = g.tops.len();
        if n == 0 { return g.page_start; }
        let mut li = 0usize;
        for i in 0..n { if y >= g.tops[i] { li = i; } }
        let line = g.lines[li].clone();
        if line.is_empty() || image::parse_marker(&line).is_some() {
            return g.bases[li].clamp(g.page_start, g.page_end);
        }
        let spacing = self.config.letter_spacing * g.size as f32;
        let target = (x - g.ml) as f32;
        let mut pen = 0f32;
        let mut best = 0usize;
        let mut best_d = target.abs();
        for (i, ch) in line.chars().enumerate() {
            let mut a = self.font.advance(ch, g.size);
            if ch != ' ' && ch != '\u{3000}' { a += spacing; }
            pen += a;
            let d = (target - pen).abs();
            if d < best_d { best_d = d; best = i + 1; }
        }
        (g.bases[li] + best).clamp(g.page_start, g.page_end)
    }

    fn sel_quote_range(&self, g: &SelGeom, start: usize, end: usize) -> String {
        let mut out = String::new();
        for (i, line) in g.lines.iter().enumerate() {
            let b = g.bases[i];
            let len = line.chars().count();
            let e = b + len;
            if e <= start || b >= end { continue; }
            let s0 = start.saturating_sub(b);
            let s1 = (end - b).min(len);
            if s1 > s0 {
                out.extend(line.chars().skip(s0).take(s1 - s0));
            }
        }
        out
    }

    /// 选区开头/结尾手柄位置：(起 x, 起行底 y, 止 x, 止行底 y)。
    fn sel_handle_positions(&mut self) -> Option<(i32, i32, i32, i32)> {
        let sel = self.sel.clone()?;
        if sel.len == 0 { return None; }
        let g = self.sel_page_geom()?;
        if sel.chapter != g.chapter { return None; }
        let start = sel.char_offset;
        let end = sel.char_offset + sel.len;
        if start < g.page_start || end > g.page_end { return None; }
        let mut s_li: Option<usize> = None;
        let mut e_li: Option<usize> = None;
        let mut e_ci = 0usize;
        for i in 0..g.lines.len() {
            let b = g.bases[i];
            let len = g.lines[i].chars().count();
            if s_li.is_none() && start >= b && start < b + len { s_li = Some(i); }
            if end - 1 >= b && end - 1 < b + len {
                e_li = Some(i);
                e_ci = end - 1 - b + 1;
            }
        }
        let (s_li, e_li) = (s_li?, e_li?);
        let s_ci = start - g.bases[s_li];
        let sx = self.sel_line_x(&g, s_li, s_ci);
        let ex = self.sel_line_x(&g, e_li, e_ci);
        Some((sx, g.tops[s_li] + g.line_h, ex, g.tops[e_li] + g.line_h))
    }

    pub(super) fn sel_handle_at(&mut self, x: i32, y: i32) -> Option<u8> {
        let (sx, sy, ex, ey) = self.sel_handle_positions()?;
        let k = (self.config.font_size / 40.0).clamp(0.75, 1.6);
        let ky = (SEL_KNOB_DY * k).round() as i32;
        let reach = ((SEL_KNOB_R * k).max(10.0) + 36.0).round() as i32;
        let dist = |hx: i32, hy: i32| -> i32 {
            let dx = (x - hx).abs();
            let dy = (y - (hy + ky)).abs();
            if dx <= reach && dy <= 56 { dx + dy } else { 9999 }
        };
        let d0 = dist(sx, sy);
        let d1 = dist(ex, ey);
        if d0 <= d1 && d0 < 9999 { Some(0) } else if d1 < 9999 { Some(1) } else { None }
    }

    pub(super) fn sel_drag_to(&mut self, x: i32, y: i32) {
        let Some(handle) = self.drag_handle else { return; };
        let Some(sel) = self.sel.clone() else { return; };
        let Some(g) = self.sel_page_geom() else { return; };
        if sel.chapter != g.chapter { return; }
        // 手柄圆点悬在行底下方，把落点换算回文字行中部，避免圆点被当成下一行的文字
        let k = (self.config.font_size / 40.0).clamp(0.75, 1.6);
        let ky = (SEL_KNOB_DY * k).round() as i32;
        let y_text = y - ky - g.line_h / 2;
        let boundary = self.sel_boundary_at(&g, x, y_text);
        let (ns, ne) = if handle == 0 {
            let end = sel.char_offset + sel.len;
            let ns = boundary.min(end.saturating_sub(1)).max(g.page_start);
            (ns, end)
        } else {
            let start = sel.char_offset;
            let ne = boundary.max(start + 1).min(g.page_end);
            (start, ne)
        };
        if ne <= ns { return; }
        let quote = self.sel_quote_range(&g, ns, ne);
        if let Some(s) = self.sel.as_mut() {
            s.char_offset = ns;
            s.len = ne - ns;
            s.quote = quote;
        }
        self.flash = true;
    }

    pub(super) fn draw_selection_handles(&mut self, canvas: &mut Canvas) {
        let Some((sx, sy, ex, ey)) = self.sel_handle_positions() else { return; };
        let k = (self.config.font_size / 40.0).clamp(0.75, 1.6);
        self.draw_sel_handle(canvas, sx, sy, k);
        self.draw_sel_handle(canvas, ex, ey, k);
    }

    /// 选区手柄（图钉）：细杆连到选区边界，下方实心圆点便于看清和按住拖动。
    fn draw_sel_handle(&self, canvas: &mut Canvas, hx: i32, sy: i32, k: f32) {
        let px = |v: f32| -> i32 { (v * k).round() as i32 };
        let sw = px(4.0).max(3);
        canvas.fill_round_rect(hx - sw / 2, sy - px(12.0), sw, px(26.0), sw / 2, 0);
        let cy = (sy + px(SEL_KNOB_DY)) as f32;
        let r = (SEL_KNOB_R * k).max(10.0);
        canvas.fill_circle(hx as f32, cy, r, 0);
    }

    /// 点击正文已有标记（反白/下划线）时打开该标记的样式选择面板。
    pub(super) fn tap_note_open(&mut self, x: i32, y: i32) -> bool {
        let Some(g) = self.sel_page_geom() else { return false; };
        let last = g.tops.len() - 1;
        if y < g.tops[0] || y > g.tops[last] + g.line_h { return false; }
        let off = self.sel_boundary_at(&g, x, y);
        let off = off.min(g.page_end.saturating_sub(1));
        let Some(book_id) = self.reader.as_ref().map(|r| r.book_id.clone()) else { return false; };
        let found = self.notes.iter().find(|n| n.book_id == book_id && n.chapter == g.chapter
            && off >= n.char_offset && off < n.char_offset + n.len).cloned();
        let Some(n) = found else { return false; };
        self.sel = Some(SelState { chapter: n.chapter, char_offset: n.char_offset, len: n.len, quote: n.quote, x: 0, y: 0 });
        self.flash = true;
        true
    }

    /// 长按正文：先只选中手指点中的那个字，再用两端手柄左右拖动调整范围。
    pub(super) fn reader_select_at(&mut self, x: i32, y: i32) {
        let Some(g) = self.sel_page_geom() else { return; };
        let last = g.tops.len() - 1;
        if y < g.tops[0] || y > g.tops[last] + g.line_h { return; }
        let mut li = 0usize;
        for i in 0..g.tops.len() { if y >= g.tops[i] { li = i; } }
        let line = g.lines[li].clone();
        if line.is_empty() || image::parse_marker(&line).is_some() { return; }
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() { return; }
        let mut ci = self.sel_char_at(&g, li, x);
        // 落在空白字符上时就近取本行可见字符，避免选中空格没有高亮
        if chars[ci].is_whitespace() {
            let fwd = (ci..chars.len()).find(|&i| !chars[i].is_whitespace());
            let back = (0..=ci).rev().find(|&i| !chars[i].is_whitespace());
            ci = match (fwd, back) {
                (Some(f), Some(b)) => if f - ci <= ci - b { f } else { b },
                (Some(f), None) => f,
                (None, Some(b)) => b,
                (None, None) => return,
            };
        }
        let quote: String = chars[ci].to_string();
        self.sel = Some(SelState { chapter: g.chapter, char_offset: g.bases[li] + ci, len: 1, quote, x: 0, y: 0 });
        self.flash = true;
    }

    /// 选区面板位置：选区或圆点会落进底部面板区域时翻到顶部，否则仍在底部。
    fn sel_panel_top(&mut self) -> i32 {
        let bottom_top = sh() - SEL_SHEET_H;
        let k = (self.config.font_size / 40.0).clamp(0.75, 1.6);
        let knob_h = ((SEL_KNOB_DY + SEL_KNOB_R) * k).round() as i32;
        if let Some((_, sy, _, ey)) = self.sel_handle_positions() {
            if sy.max(ey) + knob_h + 12 > bottom_top {
                return 0;
            }
        }
        bottom_top
    }

    pub(super) fn tap_selection_toolbar(&mut self, x: i32, y: i32) {
        let Some(sel) = self.sel.clone() else { return };
        let top = self.sel_panel_top();
        if y < top || y >= top + SEL_SHEET_H {
            // 选区激活时正文区域锁定：点面板外不响应（退出用「取消」或样式按钮）
            return;
        }
        // 第一行：标记样式 反白 / 下划线 / 波浪线 / 清除标记
        if y >= top + 20 && y < top + 76 {
            for (_, cx, cw, st) in SEL_CHIPS {
                if x >= cx && x < cx + cw {
                    match st {
                        0 | 1 | 2 => {
                            let text = self.notes.iter()
                                .find(|n| Some(n.style) == self.sel_note_style(&sel) && n.chapter == sel.chapter && n.char_offset == sel.char_offset && n.len == sel.len)
                                .map(|n| n.note.clone()).unwrap_or_default();
                            self.note_save(st, text);
                        }
                        3 => self.note_clear_selection(),
                        _ => {}
                    }
                    return;
                }
            }
            return;
        }
        // 第二行：写想法 / 查词 / 复制 / 取消
        if y >= top + 96 && y < top + 176 {
            for (label, bx, bw, _) in SEL_ACTIONS {
                if x >= bx && x < bx + bw {
                    match label {
                        "写想法" => {
                            let (book_id, book_title, chapter_title) = match &self.reader {
                                Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.get(sel.chapter).map(|c| c.title.clone()).unwrap_or_default()),
                                None => return,
                            };
                            let old = self.reader.as_ref().and_then(|r| self.notes.iter().find(|n| n.book_id == r.book_id && n.chapter == sel.chapter && n.char_offset == sel.char_offset && n.len == sel.len).cloned());
                            self.note_editor = Some(NoteEditor { book_id, book_title, chapter: sel.chapter, chapter_title, char_offset: sel.char_offset, len: sel.len, quote: sel.quote.clone(), style: old.as_ref().map(|n| n.style).unwrap_or(0), text: old.map(|n| n.note).unwrap_or_default() });
                            self.sel = None;
                            self.flash = true;
                        }
                        "查词" => {
                            let word: String = sel.quote.chars().filter(|c| c.is_alphanumeric()).take(8).collect();
                            let (book_id, book_title, chapter_title) = match &self.reader {
                                Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.get(sel.chapter).map(|c| c.title.clone()).unwrap_or_default()),
                                None => return,
                            };
                            self.dict_history.push(DictRecord { word: word.clone(), meaning: String::new(), book_id, book_title, chapter: sel.chapter, chapter_title, created_at: now_ts() });
                            self.store.save_dict_history(&self.dict_history);
                            self.message = format!("查词：{}", word);
                            self.sel = None;
                            self.flash = true;
                        }
                        "复制" => { self.message = "已复制选中文本".to_string(); self.sel = None; self.flash = true; }
                        _ => { self.sel = None; self.flash = true; }
                    }
                    return;
                }
            }
            return;
        }
        // 面板内空白处不取消
    }

    pub(super) fn tap_note_editor(&mut self, x: i32, y: i32) {
        let Some(ed) = self.note_editor.clone() else { return };
        let top = sh() - 700;
        if y < top { self.note_editor = None; self.flash = true; return; }
        if y >= sh() - 118 && y < sh() - 38 {
            if x >= 976 && x < 1216 { self.note_save_from_editor(ed.style, ed.text.clone()); return; }
            if x >= 800 && x < 960 { self.note_editor = None; self.flash = true; return; }
        }
        if y >= top + 266 && y < top + 480 {
            self.ime.clear();
            self.ime.set_text(ed.text.clone());
            self.open_keyboard(KeyboardTarget::NoteText);
            return;
        }
        if y >= top + 502 && y < top + 558 {
            let styles = [("反白", 0u8), ("下划线", 1u8), ("波浪线", 2u8)];
            for (i, (_, st)) in styles.iter().enumerate() {
                let sx = 220 + i as i32 * 158;
                if x >= sx && x < sx + 140 {
                    if let Some(e) = self.note_editor.as_mut() { e.style = *st; }
                    self.flash = true;
                    return;
                }
            }
        }
    }

    pub(super) fn submit_note_text(&mut self) {
        let text = self.ime.keyword();
        if let Some(ed) = self.note_editor.as_mut() { ed.text = text; }
        self.keyboard.close();
        self.flash = true;
    }

    fn draw_sel_sheet_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, primary: bool) {
        if primary {
            canvas.fill_round_rect(x, y, w, h, 14, 0);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, 28, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, 14, 255);
            canvas.stroke_round_rect(x, y, w, h, 14, 2.0, G_BORDER);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, 28, 0);
        }
    }

    pub(super) fn render_selection_toolbar(&mut self, canvas: &mut Canvas) {
        let Some(sel) = self.sel.clone() else { return };
        let top = self.sel_panel_top();
        canvas.fill_rect(0, top, sw(), SEL_SHEET_H, 255);
        if top == 0 {
            canvas.fill_rect(0, top + SEL_SHEET_H - 3, sw(), 3, G_BORDER);
        } else {
            canvas.fill_rect(0, top, sw(), 3, G_BORDER);
        }
        // 第一行：标记样式
        self.ui_font.draw_text(canvas, 56, top + 32, "标记样式", 22, G_MUTED);
        let cur_style = self.sel_note_style(&sel);
        for (label, cx, cw, st) in SEL_CHIPS {
            let on = st < 3 && cur_style == Some(st);
            if on {
                canvas.fill_round_rect(cx, top + 20, cw, 56, 28, 0);
            } else {
                canvas.fill_round_rect(cx, top + 20, cw, 56, 28, 255);
                canvas.stroke_round_rect(cx, top + 20, cw, 56, 28, 2.0, G_BORDER);
            }
            self.ui_font.draw_text_box_centered(canvas, cx, top + 20, cw, 56, label, 24, if on { 255 } else if st == 3 { G_MUTED } else { G_INK });
        }
        let hint = format!("已选 {} 字 · 拖动两端调整范围", sel.len);
        let hw = self.ui_font.text_width(&hint, 19) as i32;
        let hx = (sw() - 56 - hw).max(820);
        self.ui_font.draw_text(canvas, hx, top + 34, &hint, 19, G_MUTED_SOFT);
        // 第二行：写想法 / 查词 / 复制 / 取消
        for (label, bx, bw, primary) in SEL_ACTIONS {
            self.draw_sel_sheet_btn(canvas, bx, top + 96, bw, 80, label, primary);
        }
    }

    pub(super) fn render_note_editor(&mut self, canvas: &mut Canvas) {
        let Some(ed) = self.note_editor.clone() else { return };
        let top = sh() - 700;
        canvas.fill_rect(0, top, sw(), 700, 255);
        canvas.fill_rect(0, top, sw(), 3, 0);
        self.ui_font.draw_text(canvas, 56, top + 26, "写笔记", 34, 0);
        self.ui_font.draw_text(canvas, sw() - 120, top + 32, "取消", 24, G_MUTED);
        draw_ui_card(canvas, 56, top + 104, sw() - 112, 140, G_BORDER, 2.0);
        canvas.fill_rect(80, top + 122, 6, 72, 0);
        let q = self.ui_fit_text(&ed.quote, 24, sw() - 260);
        self.ui_draw_text(canvas, 108, top + 118, &q, 24, G_INK);
        self.ui_font.draw_text(canvas, 108, top + 196, &format!("第 {} 章 · {}", ed.chapter + 1, truncate(&ed.chapter_title, 18)), 18, G_MUTED);
        draw_ui_card(canvas, 56, top + 266, sw() - 112, 214, 0, 2.0);
        self.ui_font.draw_text(canvas, 84, top + 284, "想法", 20, G_MUTED);
        let shown = if ed.text.trim().is_empty() { "轻触输入想法…".to_string() } else { self.ui_fit_text(&ed.text, 28, sw() - 200) };
        self.ui_draw_text(canvas, 84, top + 330, &shown, 28, if ed.text.trim().is_empty() { G_MUTED } else { 0 });
        self.ui_font.draw_text(canvas, 84, top + 424, "笔记仅保存在本机 · 可在「我的笔记」中查看", 18, G_MUTED_SOFT);
        self.ui_font.draw_text(canvas, 56, top + 516, "标记样式", 24, G_MUTED);
        for (i, (name, st)) in [("反白", 0u8), ("下划线", 1u8), ("波浪线", 2u8)].iter().enumerate() {
            let x = 220 + i as i32 * 158;
            let on = ed.style == *st;
            if on { canvas.fill_round_rect(x, top + 502, 140, 56, 14, 0); }
            else { canvas.fill_round_rect(x, top + 502, 140, 56, 14, 255); canvas.stroke_round_rect(x, top + 502, 140, 56, 14, 2.0, G_BORDER); }
            let tw = self.ui_font.text_width(name, 24) as i32;
            self.ui_font.draw_text(canvas, x + (140 - tw) / 2, top + 516, name, 24, if on { 255 } else { 0 });
        }
        self.draw_button(canvas, 800, top + 582, 160, 80, "取消", 28, false);
        self.draw_button(canvas, 976, top + 582, 240, 80, "保存笔记", 28, true);
    }

    pub(super) fn render_notes_page(&mut self, canvas: &mut Canvas) {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let f = self.notes_filter.min(4);
        let items = self.notes_and_marks(f, &book_id);
        let rows = 4usize;
        let pages = ((items.len() + rows - 1) / rows).max(1);
        if self.notes_page >= pages { self.notes_page = pages - 1; }
        self.render_header(canvas, "我的笔记", &format!("共 {} 条", items.len()));
        let chips = ["全部", "本书", "想法", "划线", "书签"];
        for (i, name) in chips.iter().enumerate() {
            let x = 56 + i as i32 * (TAB_BTN_W + TAB_BTN_GAP);
            self.draw_button(canvas, x, 112, TAB_BTN_W, TAB_BTN_H, name, TAB_BTN_FONT, i == f as usize);
        }
        self.draw_button(canvas, sw() - 56 - TAB_BTN_W, 112, TAB_BTN_W, TAB_BTN_H, "导出", TAB_BTN_FONT, false);
        for i in 0..rows {
            let idx = self.notes_page * rows + i;
            if idx >= items.len() { break; }
            let y = 196 + i as i32 * 300;
            let (kind, title, quote, note, time, locate) = items[idx].clone();
            draw_ui_card(canvas, 56, y, sw() - 112, 270, G_BORDER, 2.0);
            let head = format!("《{}》 · {}", truncate(&clean_book_title(&title), 18), truncate(&locate.2, 20));
            self.ui_font.draw_text(canvas, 84, y + 22, &head, 22, G_MUTED);
            canvas.fill_rect(84, y + 70, 6, 92, 0);
            let qs = self.ui_fit_text(&quote, 24, sw() - 220);
            self.ui_draw_text(canvas, 112, y + 66, &qs, 24, 0);
            let ns = if note.trim().is_empty() { "仅划线，无笔记".to_string() } else { self.ui_fit_text(&note, 24, sw() - 220) };
            self.ui_draw_text(canvas, 112, y + 184, &ns, 24, if note.trim().is_empty() { G_MUTED } else { 0 });
            self.ui_font.draw_text(canvas, 84, y + 226, &kind, 20, G_MUTED);
            self.ui_font.draw_text(canvas, sw() - 220, y + 226, "定位原文 →", 20, G_MUTED);
        }
        if items.is_empty() { self.ui_font.draw_text_box_centered(canvas, 56, 240, sw() - 112, 400, "还没有笔记或划线", 30, G_MUTED); }
        let py = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "返回", FS_BODY, false);
        self.draw_button(canvas, sw() - 416, py, 200, BOTTOM_ROW_H, "上一页", FS_BODY, false);
        self.draw_button(canvas, sw() - 200, py, 200, BOTTOM_ROW_H, "下一页", FS_BODY, false);
        let info = format!("第 {} / {} 页", self.notes_page + 1, pages);
        self.draw_bottom_info(canvas, &info, 24, G_MUTED, 316, sw() - 416, py, BOTTOM_ROW_H);
    }

    pub(super) fn render_records_page(&mut self, canvas: &mut Canvas) {
        let f = self.records_filter.min(4);
        let items = self.records_items(f);
        let rows = 3usize;
        let pages = ((items.len() + rows - 1) / rows).max(1);
        if self.records_page >= pages { self.records_page = pages - 1; }
        self.render_header(canvas, "阅读记录", &format!("共 {} 条", items.len()));
        let chips = ["全部", "想法", "划线", "书签", "查词"];
        for (i, name) in chips.iter().enumerate() {
            let x = 56 + i as i32 * (TAB_BTN_W + TAB_BTN_GAP);
            self.draw_button(canvas, x, 112, TAB_BTN_W, TAB_BTN_H, name, TAB_BTN_FONT, i == f as usize);
        }
        for i in 0..rows {
            let idx = self.records_page * rows + i;
            if idx >= items.len() { break; }
            let y = 196 + i as i32 * 290;
            let (kind, title, quote, note, _time, locate) = items[idx].clone();
            draw_ui_card(canvas, 56, y, sw() - 112, 260, G_BORDER, 2.0);
            self.ui_font.draw_text(canvas, 84, y + 20, &kind, 20, G_MUTED);
            self.ui_font.draw_text(canvas, 160, y + 20, &format!("《{}》 · {}", truncate(&clean_book_title(&title), 16), truncate(&locate.2, 16)), 22, G_MUTED);
            canvas.fill_rect(84, y + 70, 6, 84, 0);
            let qs = self.ui_fit_text(&quote, 24, sw() - 220);
            self.ui_draw_text(canvas, 112, y + 66, &qs, 24, 0);
            if !note.trim().is_empty() {
                let ns = self.ui_fit_text(&note, 24, sw() - 220);
                self.ui_draw_text(canvas, 112, y + 164, &ns, 24, G_INK2);
            }
            self.ui_font.draw_text(canvas, sw() - 220, y + 208, "定位原文 →", 20, G_MUTED);
        }
        if items.is_empty() { self.ui_font.draw_text_box_centered(canvas, 56, 240, sw() - 112, 400, "还没有阅读记录", 30, G_MUTED); }
        let py = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "返回", FS_BODY, false);
        self.draw_button(canvas, sw() - 416, py, 200, BOTTOM_ROW_H, "上一页", FS_BODY, false);
        self.draw_button(canvas, sw() - 200, py, 200, BOTTOM_ROW_H, "下一页", FS_BODY, false);
        let info = format!("第 {} / {} 页", self.records_page + 1, pages);
        self.draw_bottom_info(canvas, &info, 24, G_MUTED, 316, sw() - 416, py, BOTTOM_ROW_H);
    }

    fn notes_and_marks(&self, filter: u8, book_id: &str) -> Vec<(String, String, String, String, i64, (String, usize, String))> {
        let mut out = Vec::new();
        for n in &self.notes {
            if filter == 1 && n.book_id != book_id { continue; }
            if filter == 2 && n.note.trim().is_empty() { continue; }
            if filter == 3 && !n.note.trim().is_empty() { continue; }
            if filter == 4 { continue; }
            let kind = if n.note.trim().is_empty() { "划线" } else { "想法" };
            out.push((kind.to_string(), n.book_title.clone(), n.quote.clone(), n.note.clone(), n.created_at, (n.book_id.clone(), n.chapter, n.chapter_title.clone())));
        }
        if filter != 2 && filter != 3 {
            for b in &self.books {
                if filter == 1 && b.id != book_id { continue; }
                for m in &b.bookmarks {
                    let ct = b.title.clone();
                    out.push(("书签".to_string(), b.title.clone(), truncate(&m.excerpt, 40), String::new(), m.created_at, (b.id.clone(), m.chapter, ct)));
                }
            }
        }
        out.sort_by(|a, b| b.4.cmp(&a.4));
        out
    }

    fn records_items(&self, filter: u8) -> Vec<(String, String, String, String, i64, (String, usize, String))> {
        let mut out = Vec::new();
        for n in &self.notes {
            let is_note = !n.note.trim().is_empty();
            if filter == 1 && !is_note { continue; }
            if filter == 2 && is_note { continue; }
            if filter >= 3 { continue; }
            out.push((if is_note { "想法" } else { "划线" }.to_string(), n.book_title.clone(), n.quote.clone(), n.note.clone(), n.created_at, (n.book_id.clone(), n.chapter, n.chapter_title.clone())));
        }
        if filter == 0 || filter == 3 {
            for b in &self.books {
                for m in &b.bookmarks {
                    out.push(("书签".to_string(), b.title.clone(), truncate(&m.excerpt, 40), String::new(), m.created_at, (b.id.clone(), m.chapter, b.title.clone())));
                }
            }
        }
        if filter == 0 || filter == 4 {
            for d in &self.dict_history {
                out.push(("查词".to_string(), d.book_title.clone(), d.word.clone(), d.meaning.clone(), d.created_at, (d.book_id.clone(), d.chapter, d.chapter_title.clone())));
            }
        }
        out.sort_by(|a, b| b.4.cmp(&a.4));
        out
    }

    pub(super) fn tap_notes_page(&mut self, x: i32, y: i32) {
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 { self.screen = Screen::Settings; self.flash = true; return; }
            if x >= sw() - 416 && x < sw() - 216 { if self.notes_page > 0 { self.notes_page -= 1; self.flash = true; } return; }
            if x >= sw() - 200 { self.notes_page += 1; self.flash = true; return; }
        }
        if y >= 112 && y < 112 + TAB_BTN_H {
            for i in 0..5i32 {
                let bx = 56 + i * (TAB_BTN_W + TAB_BTN_GAP);
                if x >= bx && x < bx + TAB_BTN_W { self.notes_filter = i as u8; self.notes_page = 0; self.flash = true; return; }
            }
        }
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let items = self.notes_and_marks(self.notes_filter, &book_id);
        for i in 0..4usize {
            let y0 = 196 + i as i32 * 300;
            if y >= y0 && y < y0 + 270 && x >= 56 && x < sw() - 56 {
                let idx = self.notes_page * 4 + i;
                if let Some(it) = items.get(idx) { self.open_record_locate(&it.5); }
                return;
            }
        }
    }

    pub(super) fn tap_records_page(&mut self, x: i32, y: i32) {
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 {
                // 从正文工具栏进入时返回正文；从「我的」进入时返回「我的」
                self.screen = self.records_back;
                self.flash = true;
                return;
            }
            if x >= sw() - 416 && x < sw() - 216 { if self.records_page > 0 { self.records_page -= 1; self.flash = true; } return; }
            if x >= sw() - 200 { self.records_page += 1; self.flash = true; return; }
        }
        if y >= 112 && y < 112 + TAB_BTN_H {
            for i in 0..5i32 {
                let bx = 56 + i * (TAB_BTN_W + TAB_BTN_GAP);
                if x >= bx && x < bx + TAB_BTN_W { self.records_filter = i as u8; self.records_page = 0; self.flash = true; return; }
            }
        }
        let items = self.records_items(self.records_filter);
        for i in 0..3usize {
            let y0 = 196 + i as i32 * 290;
            if y >= y0 && y < y0 + 260 && x >= 56 && x < sw() - 56 {
                let idx = self.records_page * 3 + i;
                if let Some(it) = items.get(idx) { self.open_record_locate(&it.5); }
                return;
            }
        }
    }

    fn open_record_locate(&mut self, loc: &(String, usize, String)) {
        let (book_id, chapter, _) = loc;
        if let Some(b) = self.books.iter().find(|b| b.id == *book_id).cloned() {
            self.open_book(&b.id);
            if let Some(r) = self.reader.as_mut() { r.chapter = (*chapter).min(r.chapters.len().saturating_sub(1)); }
            self.load_chapter_pages((*chapter).min(self.reader.as_ref().map(|r| r.chapters.len().saturating_sub(1)).unwrap_or(0)), 0);
        }
        self.flash = true;
    }
}

impl App {
    /// 把本章笔记/划线映射为当前页每行的 HlSpan，叠加到原有高亮规则之上
    pub(super) fn note_spans_for_page(&self, chapter: usize, page_idx: usize, lines: &[String]) -> Vec<Vec<HlSpan>> {
        let mut out = vec![Vec::new(); lines.len()];
        let Some(r) = self.reader.as_ref() else { return out };
        let page_start = r.pages.get(page_idx).map(|p| p.start_char).unwrap_or(0);
        let mut starts = Vec::with_capacity(lines.len());
        let mut acc = page_start;
        for l in lines {
            starts.push(acc);
            acc += l.chars().count();
        }
        let mut push = |offset: usize, len: usize, style: crate::model::HighlightStyle, out: &mut Vec<Vec<HlSpan>>| {
            let end = offset + len;
            for (i, l) in lines.iter().enumerate() {
                let ls = starts[i];
                let le = ls + l.chars().count();
                if end <= ls || offset >= le { continue; }
                let s = offset.saturating_sub(ls);
                let e = (end - ls).min(l.chars().count());
                if e > s { out[i].push(HlSpan { start: s, end: e, style: style.clone() }); }
            }
        };
        let cur_book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        for n in self.notes.iter().filter(|n| n.book_id == cur_book_id && n.chapter == chapter) {
            let st = if n.style == 0 {
                crate::model::HighlightStyle { fill: 0xFFD0D0D0, ..Default::default() }
            } else {
                crate::model::HighlightStyle {
                    underline: Some(crate::model::HighlightUnderline { kind: Some(if n.style == 2 { "WAVY" } else { "SOLID" }.to_string()), color: 0, width: 1.5, distance: 2.0 }),
                    ..Default::default()
                }
            };
            push(n.char_offset, n.len, st, &mut out);
        }
        if let Some(sel) = &self.sel {
            if sel.chapter == chapter {
                push(sel.char_offset, sel.len, crate::model::HighlightStyle { fill: 0xFFB0B0B0, ..Default::default() }, &mut out);
            }
        }
        out
    }
}
