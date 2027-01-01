use super::*;

/// 阅读页选区面板尺寸与命中布局（与 design/notes/toolbar-b 对齐）
const SEL_SHEET_H: i32 = 200;
const SEL_CHIPS: [(&str, i32, i32, u8); 4] = [
    ("反白", 180, 120, 0),
    ("下划线", 316, 140, 1),
    ("波浪线", 472, 140, 2),
    ("清除标记", 628, 160, 3),
];
const SEL_ACTIONS: [(&str, i32, i32, bool); 5] = [
    ("写想法", 56, 280, true),
    ("查词", 352, 200, false),
    ("复制", 568, 200, false),
    ("替换", 784, 200, false),
    ("取消", 1000, 216, false),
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
    max_w: i32,
    tops: Vec<i32>,
    bases: Vec<usize>,
    lines: Vec<String>,
    justifies: Vec<bool>,
    do_justify: bool,
    spacing_px: f32,
    punct_mode: u8,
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
            n.note = note_text.clone();
            n.quote = quote.clone();
            n.created_at = now_ts();
        } else {
            self.notes.push(BookNote {
                book_id: book_id.clone(), book_title, chapter, chapter_title,
                char_offset, len, quote: quote.clone(), style, note: note_text.clone(), created_at: now_ts(),
            });
        }
        self.store.save_notes(&self.notes);
        // 记住最近一次选择的笔记/划线样式，下次新建默认沿用
        if self.config.note_style_last != style {
            self.config.note_style_last = style;
            self.store.save_config(&self.config);
        }
        self.note_detail = None;
        self.sel = None;
        self.note_editor = None;
        self.message = "已保存笔记".to_string();
        self.flash = true;
    }

    /// 把一次样式选择记入配置（新建笔记默认沿用）
    fn remember_note_style(&mut self, style: u8) {
        if self.config.note_style_last != style {
            self.config.note_style_last = style;
            self.store.save_config(&self.config);
        }
    }

    /// 当前默认新建样式：配置里记住的最近选择（越界回退 0）
    fn default_note_style(&self) -> u8 { self.config.note_style_last.min(2) }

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
        self.note_detail = None;
        self.message = "已清除标记".to_string();
        self.flash = true;
    }

    fn sel_note_style(&self, sel: &SelState) -> Option<u8> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.as_str()).unwrap_or("");
        self.notes.iter()
            .find(|n| n.book_id == book_id && n.chapter == sel.chapter && n.char_offset == sel.char_offset && n.len == sel.len)
            .map(|n| n.style)
    }

    /// 当前页若是图文混排 display-list 页，返回其文本层（与当前书/章/页匹配）。
    fn doc_layer(&self) -> Option<super::docpage::DocTextLayer> {
        let r = self.reader.as_ref()?;
        let l = self.doc_text_layer.as_ref()?;
        if l.book_id == r.book_id && l.chapter == r.chapter && l.page == r.page { Some(l.clone()) } else { None }
    }

    /// 文本层落点命中的字符：(章节绝对字符偏移, run 下标, run 内字符下标)。
    fn doc_char_at(&mut self, layer: &super::docpage::DocTextLayer, x: i32, y: i32) -> Option<(usize, usize, usize)> {
        if layer.runs.is_empty() { return None; }
        let mut best: Option<(i32, usize)> = None;
        for (ri, run) in layer.runs.iter().enumerate() {
            let dy = if y < run.top { run.top - y } else if y > run.bottom { y - run.bottom } else { 0 };
            if best.map(|(bd, _)| dy < bd).unwrap_or(true) { best = Some((dy, ri)); }
        }
        let (_, ri) = best?;
        let run = &layer.runs[ri];
        if run.chars.is_empty() || run.cells.is_empty() { return None; }
        let mut ci = run.chars.len().saturating_sub(1);
        for (i, &(cx, cw)) in run.cells.iter().enumerate() {
            if x < cx + cw / 2 { ci = i; break; }
        }
        Some((run.cs + ci, ri, ci))
    }

    /// 文本层落点最近的字符边界（章节绝对偏移，允许取到 run 末尾之后）。
    fn doc_boundary_at(&mut self, layer: &super::docpage::DocTextLayer, x: i32, y: i32) -> Option<usize> {
        if layer.runs.is_empty() { return None; }
        let mut best: Option<(i32, usize)> = None;
        for (ri, run) in layer.runs.iter().enumerate() {
            let dy = if y < run.top { run.top - y } else if y > run.bottom { y - run.bottom } else { 0 };
            if best.map(|(bd, _)| dy < bd).unwrap_or(true) { best = Some((dy, ri)); }
        }
        let (_, ri) = best?;
        let run = &layer.runs[ri];
        if run.cells.is_empty() { return None; }
        let mut ci = 0usize;
        let mut best_d = (x - run.cells[0].0).abs();
        for (i, &(cx, cw)) in run.cells.iter().enumerate() {
            let d_end = (x - (cx + cw)).abs();
            if d_end < best_d { best_d = d_end; ci = i + 1; }
            if i + 1 < run.cells.len() {
                let d_next = (x - run.cells[i + 1].0).abs();
                if d_next < best_d { best_d = d_next; ci = i + 1; }
            }
        }
        Some(run.cs + ci.min(run.chars.len()))
    }

    fn doc_quote_range(layer: &super::docpage::DocTextLayer, start: usize, end: usize) -> String {
        let mut out = String::new();
        for run in &layer.runs {
            let rs = run.cs;
            let re = rs + run.chars.len();
            if re <= start || rs >= end { continue; }
            let s = start.saturating_sub(rs);
            let e = (end - rs).min(run.chars.len());
            if e > s { out.extend(run.chars[s..e].iter()); }
        }
        out
    }

    fn doc_handle_positions(&mut self, layer: &super::docpage::DocTextLayer, sel: &SelState) -> Option<(i32, i32, i32, i32)> {
        if sel.len == 0 || layer.runs.is_empty() { return None; }
        let start = sel.char_offset;
        let end = sel.char_offset + sel.len;
        let find = |off: usize, is_end: bool| -> Option<(i32, i32)> {
            for run in &layer.runs {
                if run.chars.is_empty() || run.cells.is_empty() { continue; }
                let rs = run.cs;
                let re = rs + run.chars.len();
                if off >= rs && off < re {
                    let ci = off - rs;
                    let (cx, cw) = run.cells[ci];
                    return Some((if is_end { cx + cw } else { cx }, run.bottom));
                }
            }
            None
        };
        let (sx, sy) = find(start, false)?;
        let (ex, ey) = find(end - 1, true)?;
        Some((sx, sy, ex, ey))
    }

    fn sel_page_geom(&mut self) -> Option<SelGeom> {
        let (chapter, page_idx, page_cnt, lines, jus, start_char) = match &self.reader {
            Some(r) => {
                let p = r.pages.get(r.page)?;
                (r.chapter, r.page, r.pages.len(), p.lines.clone(), p.justify.clone(), p.start_char)
            }
            None => return None,
        };
        if lines.is_empty() { return None; }
        let (size, line_h, _top, _) = reader_metrics(&self.config, false);
        let ml = self.config.pad_left() as i32;
        let mr = self.config.pad_right() as i32;
        let max_w = (sw() - ml - mr).max(100);
        let do_justify = self.config.text_justify;
        let spacing_px = self.config.letter_spacing * size as f32;
        let punct_mode = self.config.punct_mode();
        let (_, tops) = reader_page_layout(&self.config, page_idx, &lines, &jus, page_idx + 1 < page_cnt);
        let mut bases = Vec::with_capacity(lines.len());
        let mut base = start_char;
        for line in lines.iter() {
            bases.push(base);
            base += line.chars().count();
        }
        let _ = mr;
        Some(SelGeom { chapter, page_start: start_char, page_end: base, size, line_h, ml, max_w, tops, bases, lines, justifies: jus, do_justify, spacing_px, punct_mode })
    }

    fn sel_line_x(&mut self, g: &SelGeom, li: usize, ci: usize) -> i32 {
        let Some(line) = g.lines.get(li) else { return g.ml };
        let wrapped = g.justifies.get(li).copied().unwrap_or(false);
        let cells = self.font.reading_line_cells(line, g.ml, g.size, g.max_w, g.do_justify && wrapped, wrapped, g.spacing_px, g.punct_mode);
        if cells.is_empty() { return g.ml; }
        if ci < cells.len() { cells[ci].0 } else { let (x, w) = *cells.last().unwrap(); x + w }
    }

    /// 按落点 x 取本行被点中的字符下标（按字形中心判断，超出末尾取末字）。
    fn sel_char_at(&mut self, g: &SelGeom, li: usize, x: i32) -> usize {
        let Some(line) = g.lines.get(li) else { return 0; };
        if line.is_empty() { return 0; }
        let wrapped = g.justifies.get(li).copied().unwrap_or(false);
        let cells = self.font.reading_line_cells(line, g.ml, g.size, g.max_w, g.do_justify && wrapped, wrapped, g.spacing_px, g.punct_mode);
        if cells.is_empty() { return 0; }
        for (i, (cx, cw)) in cells.iter().enumerate() {
            if x < cx + cw / 2 { return i; }
        }
        cells.len() - 1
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
        let wrapped = g.justifies.get(li).copied().unwrap_or(false);
        let cells = self.font.reading_line_cells(&line, g.ml, g.size, g.max_w, g.do_justify && wrapped, wrapped, g.spacing_px, g.punct_mode);
        if cells.is_empty() { return g.bases[li].clamp(g.page_start, g.page_end); }
        let mut best = 0usize;
        let mut best_d = (x - cells[0].0).abs();
        for (i, (cx, cw)) in cells.iter().enumerate() {
            let d = (x - (cx + cw)).abs();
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
        if let Some(layer) = self.doc_layer() {
            if sel.chapter == layer.chapter { return self.doc_handle_positions(&layer, &sel); }
        }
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
        if let Some(layer) = self.doc_layer() {
            if sel.chapter != layer.chapter { return; }
            let k = (self.config.font_size / 40.0).clamp(0.75, 1.6);
            let ky = (SEL_KNOB_DY * k).round() as i32;
            let boundary = self.doc_boundary_at(&layer, x, y - ky).unwrap_or(sel.char_offset);
            let page_start = layer.min_char;
            let page_end = layer.max_char.max(page_start + 1);
            let (ns, ne) = if handle == 0 {
                let end = sel.char_offset + sel.len;
                let ns = boundary.min(end.saturating_sub(1)).max(page_start);
                (ns, end)
            } else {
                let start = sel.char_offset;
                let ne = boundary.max(start + 1).min(page_end);
                (start, ne)
            };
            if ne <= ns { return; }
            let quote = Self::doc_quote_range(&layer, ns, ne);
            if let Some(s) = self.sel.as_mut() {
                s.char_offset = ns;
                s.len = ne - ns;
                s.quote = quote;
            }
            self.flash = true;
            return;
        }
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
        if let Some(layer) = self.doc_layer() {
            let Some((off, _, _)) = self.doc_char_at(&layer, x, y) else { return false; };
            let Some(book_id) = self.reader.as_ref().map(|r| r.book_id.clone()) else { return false; };
            let found = self.notes.iter().find(|n| n.book_id == book_id && n.chapter == layer.chapter
                && off >= n.char_offset && off < n.char_offset + n.len).cloned();
            let Some(n) = found else { return false; };
            self.sel = None;
            self.note_editor = None;
            self.dict_panel = None;
            self.note_detail = Some(n);
            self.flash = true;
            return true;
        }
        let Some(g) = self.sel_page_geom() else { return false; };
        let last = g.tops.len() - 1;
        if y < g.tops[0] || y > g.tops[last] + g.line_h { return false; }
        let off = self.sel_boundary_at(&g, x, y);
        let off = off.min(g.page_end.saturating_sub(1));
        let Some(book_id) = self.reader.as_ref().map(|r| r.book_id.clone()) else { return false; };
        let found = self.notes.iter().find(|n| n.book_id == book_id && n.chapter == g.chapter
            && off >= n.char_offset && off < n.char_offset + n.len).cloned();
        let Some(n) = found else { return false; };
        // 点已有标记直接弹笔记详情（可改样式/写想法/删除），不再只弹选区样式条
        self.sel = None;
        self.note_editor = None;
        self.dict_panel = None;
        self.note_detail = Some(n);
        self.flash = true;
        true
    }

    /// 长按正文：先只选中手指点中的那个字，再用两端手柄左右拖动调整范围。
    pub(super) fn reader_select_at(&mut self, x: i32, y: i32) {
        if let Some(layer) = self.doc_layer() {
            let Some((off, ri, ci)) = self.doc_char_at(&layer, x, y) else { return; };
            let run = &layer.runs[ri];
            let mut ci = ci;
            if run.chars[ci].is_whitespace() {
                let fwd = (ci..run.chars.len()).find(|&i| !run.chars[i].is_whitespace());
                let back = (0..=ci).rev().find(|&i| !run.chars[i].is_whitespace());
                ci = match (fwd, back) {
                    (Some(f), Some(b)) => if f - ci <= ci - b { f } else { b },
                    (Some(f), None) => f,
                    (None, Some(b)) => b,
                    (None, None) => return,
                };
            }
            let _ = off;
            let ch = run.chars[ci];
            self.sel = Some(SelState { chapter: layer.chapter, char_offset: run.cs + ci, len: 1, quote: ch.to_string(), x: 0, y: 0 });
            self.flash = true;
            return;
        }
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
        // 第二行：写想法 / 查词 / 复制 / 替换 / 取消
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
                            let default_style = self.default_note_style();
                            self.note_editor = Some(NoteEditor { book_id, book_title, chapter: sel.chapter, chapter_title, char_offset: sel.char_offset, len: sel.len, quote: sel.quote.clone(), style: old.as_ref().map(|n| n.style).unwrap_or(default_style), text: old.map(|n| n.note).unwrap_or_default() });
                            self.sel = None;
                            self.flash = true;
                        }
                        "查词" => {
                            // 按词典规则真实查询，完成后写入查词记录（含释义与来源）
                            self.start_dict_lookup(&sel);
                        }
                        "复制" => { self.message = "已复制选中文本".to_string(); self.sel = None; self.flash = true; }
                        "替换" => self.open_replace_rule_from_selection(),
                        _ => { self.sel = None; self.flash = true; }
                    }
                    return;
                }
            }
            return;
        }
        // 面板内空白处不取消
    }

    /// 笔记编辑面板几何：随引文行数自适应（单行引文 104，两行引文 148）。
    /// 返回 (面板顶边, 引文卡 y, 引文卡高, 想法卡 y, 想法卡高, 样式行 y, 按钮 y)
    /// 笔记编辑面板几何：全部由字体行度量 + 明确 gap 推导，面板高度随内容撑开；
    /// 返回 (面板顶边, 引文卡 y, 引文卡高, 想法卡 y, 想法卡高, 样式标签 y, 样式卡 y, 样式卡高, 按钮 y)
    fn note_editor_geom(&mut self, quote: &str, note: &str) -> (i32, i32, i32, i32, i32, i32, i32, i32, i32) {
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_control = self.ui_line_box(FS_CONTROL);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        let header_row_h = lb_title.height.max(lb_control.height);
        let header_h = 28 + header_row_h + 14;

        let max_w = (sw() - 108 - 56 - 28).max(120);
        let qlines = self.clamp_lines(quote, FS_BODY, max_w, 2);
        let qlc = qlines.len().max(1) as i32;
        let q_lines_h = qlc * lb_body.height + (qlc - 1) * 2;
        let quote_h = (16 + q_lines_h + 8 + lb_sec.height + 12).max(if qlc <= 1 { 104 } else { 148 });

        let nlines = self.clamp_lines(note, FS_BODY, sw() - 200, 3);
        let nlc = nlines.len().max(1) as i32;
        let n_lines_h = nlc * lb_body.height + (nlc - 1) * 2;
        let note_h = (14 + lb_sec.height + 8 + n_lines_h + 10 + lb_sec.height + 12).max(196);

        let card_h = (lb_body.height + lb_sec.height + 24).max(88);
        let quote_y_rel = header_h;
        let note_y_rel = quote_y_rel + quote_h + 16;
        let style_y_rel = note_y_rel + note_h + 16;
        let card_y_rel = style_y_rel + lb_sec.height + 12;
        let btn_bottom = 20 + 80;
        let panel_h = (card_y_rel + card_h + 24 + btn_bottom).max(760);
        let top = sh() - panel_h;
        let btn_y = top + panel_h - btn_bottom;
        (top, top + quote_y_rel, quote_h, top + note_y_rel, note_h,
         top + style_y_rel, top + card_y_rel, card_h, btn_y)
    }

    /// 按最大行数折行，超出时末行截断加省略号。
    pub(super) fn clamp_lines(&mut self, text: &str, size: u32, max_w: i32, max_lines: usize) -> Vec<String> {
        let max_w = max_w.max(40) as usize;
        let mut all = self.ui_wrap_text(text, size, max_w);
        if all.is_empty() { all.push(String::new()); }
        let more = all.len() > max_lines;
        let mut out: Vec<String> = all.into_iter().take(max_lines).collect();
        if more {
            if let Some(last) = out.last_mut() {
                let t = format!("{}…", last.trim_end());
                *last = self.ui_fit_text(&t, size, max_w as i32);
            }
        }
        out
    }

    /// 按样式（反白/下划线/波浪线）在区域里居中画一段示例文字。
    fn draw_style_sample(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, size: u32, style: u8, color: u8) {
        let (_, tw, mn, mx) = self.ui_measure_ink(text, size);
        let tx = x + (w - tw) / 2;
        let ih = (mx - mn).max(1);
        let mid = y + h / 2;
        match style {
            0 => {
                canvas.fill_rect(tx - 8, mid - ih / 2 - 2, tw + 16, ih + 4, 208);
                self.ui_draw_text_ink(canvas, tx, mid, text, size, color);
            }
            1 => {
                self.ui_draw_text_ink(canvas, tx, mid, text, size, color);
                canvas.fill_rect(tx, mid + ih / 2 + 3, tw, 3, color);
            }
            2 => {
                self.ui_draw_text_ink(canvas, tx, mid, text, size, color);
                let wy = mid + ih / 2 + 4;
                let step = 8;
                let mut px = tx;
                while px + step <= tx + tw {
                    canvas.stroke_line(px as f32, wy as f32, (px + step / 2) as f32, (wy + 4) as f32, 2.5, color);
                    canvas.stroke_line((px + step / 2) as f32, (wy + 4) as f32, (px + step) as f32, wy as f32, 2.5, color);
                    px += step;
                }
            }
            _ => { self.ui_draw_text_ink(canvas, tx, mid, text, size, color); }
        }
    }

    pub(super) fn tap_note_editor(&mut self, x: i32, y: i32) {
        let Some(ed) = self.note_editor.clone() else { return };
        let (top, _qy, _qh, note_y, note_h, _style_y, card_y, card_h, btn_y) = self.note_editor_geom(&ed.quote, &ed.text);
        if y < top { self.note_editor = None; self.flash = true; return; }
        if y >= btn_y && y < btn_y + 80 {
            if x >= sw() - 56 - 260 && x < sw() - 56 { self.note_save_from_editor(ed.style, ed.text.clone()); return; }
            if x >= 56 && x < 316 { self.note_editor = None; self.flash = true; return; }
        }
        if y >= note_y && y < note_y + note_h {
            self.ime.clear();
            self.ime.set_text(ed.text.clone());
            self.open_keyboard(KeyboardTarget::NoteText);
            return;
        }
        let card_w = 352i32;
        let gap = 16i32;
        if y >= card_y && y < card_y + card_h {
            for (i, st) in [0u8, 1, 2].iter().enumerate() {
                let cx = 56 + i as i32 * (card_w + gap);
                if x >= cx && x < cx + card_w {
                    if let Some(e) = self.note_editor.as_mut() { e.style = *st; }
                    self.remember_note_style(*st);
                    self.flash = true;
                    return;
                }
            }
        }
        if y < top + 72 && x >= sw() - 180 { self.note_editor = None; self.flash = true; }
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
            self.draw_centered_text(canvas, x, y, w, h, label, FS_BODY, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, 14, 255);
            canvas.stroke_round_rect(x, y, w, h, 14, 2.0, G_BORDER);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_BODY, 0);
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
        // 第一行：标记样式（与右侧 chip 共用中线）
        let first_cy = top + 20 + 56 / 2;
        self.ui_draw_text_ink(canvas, 56, first_cy, "标记样式", FS_META, G_MUTED);
        let cur_style = self.sel_note_style(&sel);
        for (label, cx, cw, st) in SEL_CHIPS {
            let on = st < 3 && cur_style == Some(st);
            if on {
                canvas.fill_round_rect(cx, top + 20, cw, 56, 28, 0);
            } else {
                canvas.fill_round_rect(cx, top + 20, cw, 56, 28, 255);
                canvas.stroke_round_rect(cx, top + 20, cw, 56, 28, 2.0, G_BORDER);
            }
            self.ui_font.draw_text_box_centered(canvas, cx, top + 20, cw, 56, label, FS_CONTROL, if on { 255 } else if st == 3 { G_MUTED } else { G_INK });
        }
        let hint = format!("已选 {} 字 · 拖动两端调整范围", sel.len);
        let hint = self.ui_fit_text(&hint, FS_META, 380);
        self.ui_draw_text_ink_right(canvas, sw() - 56, first_cy, &hint, FS_META, G_MUTED_SOFT);
        // 第二行：写想法 / 查词 / 复制 / 替换 / 取消
        for (label, bx, bw, primary) in SEL_ACTIONS {
            self.draw_sel_sheet_btn(canvas, bx, top + 96, bw, 80, label, primary);
        }
    }

    pub(super) fn render_note_editor(&mut self, canvas: &mut Canvas) {
        let Some(ed) = self.note_editor.clone() else { return };
        let (top, quote_y, quote_h, note_y, note_h, style_y, card_y, card_h, btn_y) = self.note_editor_geom(&ed.quote, &ed.text);
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_control = self.ui_line_box(FS_CONTROL);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        canvas.fill_rect(0, top, sw(), sh() - top, 255);
        canvas.fill_rect(0, top, sw(), 3, 0);
        canvas.fill_round_rect(sw() / 2 - 44, top + 12, 88, 6, 3, G_BORDER);
        let editing = self.notes.iter().any(|n| n.book_id == ed.book_id && n.chapter == ed.chapter && n.char_offset == ed.char_offset && n.len == ed.len);
        let header_row_h = lb_title.height.max(lb_control.height);
        let header_cy = top + 28 + header_row_h / 2;
        self.ui_draw_text_ink(canvas, 56, header_cy, if editing { "编辑笔记" } else { "写笔记" }, FS_TITLE, 0);
        self.ui_draw_text_ink_right(canvas, sw() - 56, header_cy, "取消", FS_CONTROL, G_MUTED);

        // 引文卡片：高度按实际行数自适应
        draw_ui_card(canvas, 56, quote_y, sw() - 112, quote_h, G_BORDER, 2.0);
        let max_w = (sw() - 108 - 56 - 28).max(120);
        let qlines = self.clamp_lines(&ed.quote, FS_BODY, max_w, 2);
        let q_lines_h = qlines.len() as i32 * lb_body.height + (qlines.len() as i32 - 1).max(0) * 2;
        canvas.fill_rect(80, quote_y + 16, 6, (q_lines_h + 4).max(24), 0);
        for (i, line) in qlines.iter().enumerate() {
            let line_top = quote_y + 14 + i as i32 * (lb_body.height + 2);
            self.ui_draw_text_baseline(canvas, 108, line_top + lb_body.ascent, line, FS_BODY, G_INK);
        }
        let meta = format!("《{}》· {}", truncate(&clean_book_title(&ed.book_title), 16), truncate(&ed.chapter_title, 16));
        let mfit = self.ui_fit_text(&meta, FS_META, sw() - 220);
        let meta_cy = quote_y + quote_h - 12 - lb_sec.height / 2;
        self.ui_draw_text_ink_right(canvas, sw() - 56 - 24, meta_cy, &mfit, FS_META, G_MUTED);

        // 想法输入卡片
        draw_ui_card(canvas, 56, note_y, sw() - 112, note_h, 0, 2.0);
        let label_top = note_y + 14;
        self.ui_draw_text_baseline(canvas, 84, label_top + lb_sec.ascent, "想法", FS_META, G_MUTED);
        let text_top = label_top + lb_sec.height + 8;
        if ed.text.trim().is_empty() {
            self.ui_draw_text_baseline(canvas, 84, text_top + lb_body.ascent, "轻触输入想法…", FS_BODY, G_MUTED);
        } else {
            let lines = self.clamp_lines(&ed.text, FS_BODY, sw() - 200, 3);
            for (i, line) in lines.iter().enumerate() {
                let line_top = text_top + i as i32 * (lb_body.height + 2);
                self.ui_draw_text_baseline(canvas, 84, line_top + lb_body.ascent, line, FS_BODY, 0);
            }
        }
        let hint_top = note_y + note_h - 12 - lb_sec.height;
        self.ui_draw_text_baseline(canvas, 84, hint_top + lb_sec.ascent, "轻触输入 · 仅保存在本机", FS_META, G_MUTED_SOFT);

        // 标记样式：三张可视化预览卡
        let style_cy = style_y + lb_sec.height / 2;
        self.ui_draw_text_ink(canvas, 56, style_cy, "标记样式", FS_META, G_MUTED);
        let hint = format!("已选 {} 字 · 选中后正文按此样式显示", ed.len);
        let hint_max = (sw() - 56 - 56 - 110 - 24).max(160);
        let hfit = self.ui_fit_text(&hint, FS_META, hint_max);
        self.ui_draw_text_ink_right(canvas, sw() - 56, style_cy, &hfit, FS_META, G_MUTED_SOFT);
        let card_w = 352i32;
        let gap = 16i32;
        for (i, (name, st)) in [("反白", 0u8), ("下划线", 1u8), ("波浪线", 2u8)].iter().enumerate() {
            let cx = 56 + i as i32 * (card_w + gap);
            let on = ed.style == *st;
            draw_ui_card(canvas, cx, card_y, card_w, card_h, if on { 0 } else { G_BORDER }, if on { 3.0 } else { 2.0 });
            let sample_h = lb_body.height;
            self.draw_style_sample(canvas, cx + 24, card_y + 12, card_w - 48, sample_h, "示例文字", FS_BODY, *st, 0);
            let name_cy = card_y + card_h - 12 - lb_sec.height / 2;
            self.ui_draw_text_ink_center(canvas, cx + card_w / 2, name_cy, name, FS_META, if on { 0 } else { G_MUTED });
            if on {
                let cxm = cx + card_w - 22;
                let cym = card_y + 22;
                canvas.fill_circle(cxm as f32, cym as f32, 14.0, 0);
                let cisz = 22i32;
                draw_icon(canvas, crate::icon::Icon::Check, cxm - cisz / 2, cym - cisz / 2, cisz, 255);
            }
        }
        // 底部按钮
        self.draw_button(canvas, 56, btn_y, 260, 80, "取消", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 260, btn_y, 260, 80, "保存笔记", FS_CONTROL, true);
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
            let (kind, title, quote, note, _time, locate) = items[idx].clone();
            draw_ui_card(canvas, 56, y, sw() - 112, 270, G_BORDER, 2.0);
            let head = format!("《{}》 · {}", truncate(&clean_book_title(&title), 18), truncate(&locate.2, 20));
            self.ui_font.draw_text(canvas, 84, y + 22, &head, FS_META, G_MUTED);
            canvas.fill_rect(84, y + 70, 6, 92, 0);
            let qs = self.ui_fit_text(&quote, FS_BODY, sw() - 220);
            self.ui_draw_text(canvas, 112, y + 66, &qs, FS_BODY, 0);
            let ns = if note.trim().is_empty() { "仅划线，无笔记".to_string() } else { self.ui_fit_text(&note, FS_BODY, sw() - 220) };
            self.ui_draw_text(canvas, 112, y + 184, &ns, FS_META, if note.trim().is_empty() { G_MUTED } else { 0 });
            self.ui_font.draw_text(canvas, 84, y + 226, &kind, FS_META, G_MUTED);
            self.ui_font.draw_text(canvas, sw() - 220, y + 226, "定位原文 →", FS_META, G_MUTED);
        }
        if items.is_empty() { self.ui_font.draw_text_box_centered(canvas, 56, 240, sw() - 112, 400, "还没有笔记或划线", FS_BODY, G_MUTED); }
        let py = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 476, py, 200, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 256, py, 200, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页", self.notes_page + 1, pages);
        self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, 316, sw() - 476, py, BOTTOM_ROW_H);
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

    pub(super) fn tap_notes_page(&mut self, x: i32, y: i32) {
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 { self.screen = Screen::Settings; self.flash = true; return; }
            if x >= sw() - 476 && x < sw() - 276 { if self.notes_page > 0 { self.notes_page -= 1; self.flash = true; } return; }
            if x >= sw() - 256 && x < sw() - 56 { self.notes_page += 1; self.flash = true; return; }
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
                if let Some(it) = items.get(idx) { self.locate_record(&it.5.0, it.5.1, 0); }
                return;
            }
        }
    }

    // ======================= 笔记详情弹层 =======================

    /// 笔记详情弹层几何：按字体度量计算卡片高度与按钮位置（渲染与点击共用）
    fn note_detail_geom(&mut self, note: &BookNote) -> (i32, i32, i32, i32, i32, i32) {
        let lb_title = self.ui_line_box(FS_ITEM_TITLE);
        let lb_control = self.ui_line_box(FS_CONTROL);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        let header_row_h = lb_title.height.max(lb_control.height);
        let header_h = 28 + header_row_h + 14;
        let pw = self.ui_text_width(&note_style_name(note.style), FS_META) as i32 + 28;
        let max_w = (sw() - 112 - 44 - 24 - pw - 12).max(120);
        let qlines = self.clamp_lines(&note.quote, FS_BODY, max_w, 2);
        let qlc = qlines.len().max(1) as i32;
        let q_lines_h = qlc * lb_body.height + (qlc - 1) * 2;
        let quote_h = (16 + q_lines_h + 10 + lb_sec.height + 14).max(172);
        let nlines = self.clamp_lines(&note.note, FS_BODY, sw() - 200, 4);
        let nlc = nlines.len().max(1) as i32;
        let n_lines_h = nlc * lb_body.height + (nlc - 1) * 2;
        let note_h = (14 + lb_sec.height + 8 + n_lines_h + 14).max(224);
        let quote_y_rel = header_h;
        let note_y_rel = quote_y_rel + quote_h + 16;
        let panel_h = (note_y_rel + note_h + 24 + 80 + 20).max(720);
        let top = sh() - panel_h;
        let by = top + panel_h - 20 - 80;
        (top, top + quote_y_rel, quote_h, top + note_y_rel, note_h, by)
    }

    pub(super) fn render_note_detail(&mut self, canvas: &mut Canvas) {
        let Some(note) = self.note_detail.clone() else { return };
        let (top, quote_y, quote_h, note_y, note_h, by) = self.note_detail_geom(&note);
        let lb_title = self.ui_line_box(FS_ITEM_TITLE);
        let lb_control = self.ui_line_box(FS_CONTROL);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        canvas.fill_rect(0, 0, sw(), sh(), 255);
        canvas.fill_rect(0, top, sw(), sh() - top, 255);
        canvas.fill_rect(0, top, sw(), 3, 0);
        canvas.fill_round_rect(sw() / 2 - 44, top + 12, 88, 6, 3, G_BORDER);
        let header_row_h = lb_title.height.max(lb_control.height);
        let header_cy = top + 28 + header_row_h / 2;
        self.ui_draw_text_ink(canvas, 56, header_cy, "笔记", FS_ITEM_TITLE, 0);
        self.ui_draw_text_ink_right(canvas, sw() - 56, header_cy, "关闭", FS_CONTROL, G_MUTED);

        // 引文卡：按原样式预览
        draw_ui_card(canvas, 56, quote_y, sw() - 112, quote_h, G_BORDER, 2.0);
        let pill = note_style_name(note.style);
        let pw = self.ui_text_width(pill, FS_META) as i32 + 28;
        let pill_h = (lb_sec.height + 12).max(36);
        let px = sw() - 56 - 24 - pw;
        let py = quote_y + 14;
        canvas.fill_round_rect(px, py, pw, pill_h, pill_h / 2, 255);
        canvas.stroke_round_rect(px, py, pw, pill_h, pill_h / 2, 2.0, G_BORDER);
        self.draw_centered_text(canvas, px, py, pw, pill_h, pill, FS_META, G_INK2);
        let max_w = (sw() - 112 - 44 - 24 - pw - 12).max(120);
        let lines = self.clamp_lines(&note.quote, FS_BODY, max_w, 2);
        let q_line_top = quote_y + 16;
        for (i, line) in lines.iter().enumerate() {
            let cy = q_line_top + i as i32 * (lb_body.height + 2) + lb_body.height / 2;
            let (_, lw, mn, mx) = self.ui_measure_ink(line, FS_BODY);
            let ih = (mx - mn).max(1);
            match note.style {
                0 => { canvas.fill_rect(80, cy - ih / 2 - 3, lw + 12, ih + 6, 208); }
                1 => { canvas.fill_rect(84, cy + ih / 2 + 3, lw, 3, 0); }
                2 => {
                    let wy = cy + ih / 2 + 4;
                    let mut x = 84;
                    while x + 8 <= 84 + lw {
                        canvas.stroke_line(x as f32, wy as f32, (x + 4) as f32, (wy + 4) as f32, 2.5, 0);
                        canvas.stroke_line((x + 4) as f32, (wy + 4) as f32, (x + 8) as f32, wy as f32, 2.5, 0);
                        x += 8;
                    }
                }
                _ => {}
            }
            self.ui_draw_text_ink(canvas, 84, cy, line, FS_BODY, 0);
        }
        let meta = format!("《{}》 · {} · {}", truncate(&clean_book_title(&note.book_title), 16), truncate(&note.chapter_title, 16), format_ts_full(note.created_at));
        let mfit = self.ui_fit_text(&meta, FS_META, sw() - 200);
        let meta_cy = quote_y + quote_h - 12 - lb_sec.height / 2;
        self.ui_draw_text_ink(canvas, 84, meta_cy, &mfit, FS_META, G_MUTED);

        // 想法卡
        draw_ui_card(canvas, 56, note_y, sw() - 112, note_h, G_BORDER, 2.0);
        let label_top = note_y + 14;
        self.ui_draw_text_baseline(canvas, 84, label_top + lb_sec.ascent, "想法", FS_META, G_MUTED);
        let text_top = label_top + lb_sec.height + 8;
        if note.note.trim().is_empty() {
            self.ui_draw_text_baseline(canvas, 84, text_top + lb_sec.ascent, "仅划线，没有写想法", FS_META, G_MUTED);
        } else {
            let nlines = self.clamp_lines(&note.note, FS_BODY, sw() - 200, 4);
            for (i, line) in nlines.iter().enumerate() {
                let line_top = text_top + i as i32 * (lb_body.height + 2);
                self.ui_draw_text_baseline(canvas, 84, line_top + lb_body.ascent, line, FS_BODY, 0);
            }
        }
        // 按钮行
        self.draw_button(canvas, 56, by, 160, 80, "删除", FS_CONTROL, false);
        self.draw_button(canvas, 232, by, 160, 80, "复制", FS_CONTROL, false);
        self.draw_button(canvas, 408, by, 200, 80, "改样式", FS_CONTROL, false);
        let edit_label = if note.note.trim().is_empty() { "写想法" } else { "编辑笔记" };
        self.draw_button(canvas, sw() - 56 - 260, by, 260, 80, edit_label, FS_CONTROL, true);
    }

    pub(super) fn tap_note_detail(&mut self, x: i32, y: i32) {
        let Some(note) = self.note_detail.clone() else { return };
        let (top, _qy, _qh, _ny, _nh, by) = self.note_detail_geom(&note);
        if y < top { self.note_detail = None; self.flash = true; return; }
        if y < top + 90 {
            if x >= sw() - 56 - 96 { self.note_detail = None; self.flash = true; }
            return;
        }
        if y >= by && y < by + 80 {
            if x >= 56 && x < 216 {
                self.dialog = Some(Dialog {
                    text: "删除这条笔记？".to_string(),
                    detail: truncate(&note.quote, 28),
                    action: DialogAction::DeleteNote { book_id: note.book_id.clone(), chapter: note.chapter, char_offset: note.char_offset, len: note.len },
                });
                self.flash = true;
                return;
            }
            if x >= 232 && x < 392 { self.message = "已复制选中文本".to_string(); self.flash = true; return; }
            if x >= 408 && x < 608 {
                let next = (note.style + 1) % 3;
                if let Some(n) = self.notes.iter_mut().find(|n| n.book_id == note.book_id && n.chapter == note.chapter && n.char_offset == note.char_offset && n.len == note.len) {
                    n.style = next;
                }
                self.store.save_notes(&self.notes);
                self.remember_note_style(next);
                if let Some(d) = self.note_detail.as_mut() { d.style = next; }
                self.message = format!("样式：{}", note_style_name(next));
                self.flash = true;
                return;
            }
            if x >= sw() - 56 - 260 && x < sw() - 56 {
                self.note_editor = Some(NoteEditor {
                    book_id: note.book_id.clone(), book_title: note.book_title.clone(),
                    chapter: note.chapter, chapter_title: note.chapter_title.clone(),
                    char_offset: note.char_offset, len: note.len, quote: note.quote.clone(),
                    style: note.style, text: note.note.clone(),
                });
                self.note_detail = None;
                self.flash = true;
                return;
            }
        }
    }

    // ======================= 查词 =======================

    /// 选区「查词」：整理词条并开始按词典规则真实查询
    fn start_dict_lookup(&mut self, sel: &SelState) {
        let raw = sel.quote.clone();
        let cleaned: String = raw.chars().filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '-').collect();
        let total = cleaned.chars().count();
        let truncated = total > 8;
        let word: String = cleaned.chars().take(8).collect();
        if word.trim().is_empty() {
            self.message = "选中的内容里没有可查的词".to_string();
            self.flash = true;
            return;
        }
        let (book_id, book_title, chapter_title) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.get(sel.chapter).map(|c| c.title.clone()).unwrap_or_default()),
            None => return,
        };
        self.sel = None;
        self.note_detail = None;
        self.dict_panel_page = 0;
        let token = self.dict_token.wrapping_add(1);
        self.dict_token = token;
        let candidates = self.dict_candidates(&word);
        let source = candidates.first().and_then(|&i| self.dict_rules.get(i)).map(|r| r.name.clone()).unwrap_or_default();
        let mut panel = DictPanelState {
            word, quote: raw, book_id, book_title, chapter: sel.chapter, chapter_title,
            char_offset: sel.char_offset, len: sel.len,
            status: 0, meaning: String::new(), source, error: String::new(), detail: String::new(),
            candidates, pos: 0, cost_ms: 0, truncated, saved: false, from_history: false, token,
            started: std::time::Instant::now(),
        };
        if panel.candidates.is_empty() {
            panel.status = 2;
            panel.error = "词典规则未配置".to_string();
            panel.detail = "请在 设置 → 规则设置 → 字典规则 中导入本地词典（.mobi/.azw/.azw3/.prc 或 .json/.txt/.tsv）或启用网络词典".to_string();
            self.dict_panel = Some(panel);
            self.flash = true;
            return;
        }
        self.dict_panel = Some(panel);
        self.send_dict_request();
    }

    /// 可用网络词典规则，按词条语种排序（中文优先中文词典，英文优先英文词典）
    fn dict_candidates(&self, word: &str) -> Vec<usize> {
        let cjk = word.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        let score = |r: &DictRule| -> i32 {
            let n = r.name.to_lowercase();
            let u = r.url_rule.to_lowercase();
            let is_cn = n.contains('中') || n.contains('汉') || u.contains("hanyu") || u.contains("zh");
            let is_en = n.contains('英') || u.contains("apii") || u.contains("/en");
            if cjk { if is_cn { 0 } else if is_en { 2 } else { 1 } } else if is_en { 0 } else if is_cn { 2 } else { 1 }
        };
        // 本地词典（Kindle 字典 / 词表）优先：离线可用、响应快；其后按语种匹配排序网络词典
        let mut v: Vec<usize> = self.dict_rules.iter().enumerate()
            .filter(|(_, r)| r.enabled && (r.is_local() || !r.url_rule.trim().is_empty()))
            .map(|(i, _)| i)
            .collect();
        v.sort_by_key(|&i| {
            let r = &self.dict_rules[i];
            let local = r.is_local();
            (if local { -1 } else { score(r) }, if local { 0 } else { 1 }, r.sort_number)
        });
        v
    }

    /// 发起（或重试 / 换词典）一次查词请求
    pub(super) fn send_dict_request(&mut self) {
        let Some(panel) = self.dict_panel.as_ref() else { return };
        let token = panel.token;
        let word = panel.word.clone();
        let pos = panel.pos;
        let Some(&rule_idx) = panel.candidates.get(pos) else {
            if let Some(p) = self.dict_panel.as_mut() {
                p.status = 2;
                p.error = "没有更多可用词典".to_string();
                p.detail = "可在 设置 → 规则设置 → 字典规则 导入本地词典或启用更多网络词典".to_string();
            }
            self.flash = true;
            return;
        };
        let Some(rule) = self.dict_rules.get(rule_idx).cloned() else { return };
        let req = if rule.is_local() {
            WorkerRequest::DictLocal { path: rule.local_path.clone(), key: word }
        } else {
            WorkerRequest::DictLookup { url_rule: rule.url_rule.clone(), show_rule: rule.show_rule.clone(), key: word, timeout: 15 }
        };
        if let Some(p) = self.dict_panel.as_mut() {
            p.status = 0;
            p.error.clear();
            p.detail.clear();
            p.meaning.clear();
            p.source = rule.name.clone();
            p.started = std::time::Instant::now();
        }
        let sent = self.send_job(PendingJob::DictLookup { token, rule_idx }, req, Duration::from_secs(22));
        if !sent {
            let busy = if self.message.is_empty() { "后台任务正忙，请稍后重试".to_string() } else { self.message.clone() };
            if let Some(p) = self.dict_panel.as_mut() {
                if p.token == token { p.status = 2; p.error = "查询未发出".to_string(); p.detail = busy; }
            }
        }
        self.flash = true;
    }

    /// 查词回包：成功展示释义并写入查词记录；无结果/失败自动换下一个词典
    pub(super) fn finish_dict_lookup(&mut self, token: u64, rule_idx: usize, res: Result<serde_json::Value, String>) {
        let Some(panel) = self.dict_panel.clone() else { return };
        if panel.token != token { return; }
        let rule_name = self.dict_rules.get(rule_idx).map(|r| r.name.clone()).unwrap_or_default();
        let cost = panel.started.elapsed().as_millis() as u64;
        let (raw_text, err) = match res {
            Ok(v) => {
                let vals: Vec<String> = v.get("values").and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                (vals.join("\n"), None)
            }
            Err(e) => (String::new(), Some(e)),
        };
        let mut cleaned = clean_dict_meaning(&raw_text);
        let prefix = format!("{} ", panel.word);
        if let Some(rest) = cleaned.strip_prefix(&prefix) { cleaned = rest.trim_start().to_string(); }
        if !cleaned.is_empty() {
            if !panel.from_history {
                let record = DictRecord {
                    word: panel.word.clone(), meaning: cleaned.clone(), source: rule_name.clone(),
                    book_id: panel.book_id.clone(), book_title: panel.book_title.clone(),
                    chapter: panel.chapter, chapter_title: panel.chapter_title.clone(),
                    quote: panel.quote.clone(), char_offset: panel.char_offset, len: panel.len,
                    created_at: now_ts(),
                };
                self.dict_history.push(record);
                self.store.save_dict_history(&self.dict_history);
            }
            if let Some(p) = self.dict_panel.as_mut() {
                p.status = 1;
                p.meaning = cleaned;
                p.source = rule_name;
                p.cost_ms = cost;
                p.saved = true;
                p.error.clear();
                p.detail.clear();
            }
            self.dict_panel_page = 0;
            self.flash = true;
            return;
        }
        let next = panel.pos + 1;
        if next < panel.candidates.len() {
            if let Some(p) = self.dict_panel.as_mut() { p.pos = next; }
            self.send_dict_request();
            return;
        }
        if let Some(p) = self.dict_panel.as_mut() {
            p.status = 2;
            p.error = if panel.candidates.is_empty() { "词典规则未配置".to_string() } else { "没有查到结果".to_string() };
            p.detail = match err {
                Some(e) if !e.trim().is_empty() => truncate(&e, 70),
                _ => "可尝试换词典、缩短词条或稍后重试".to_string(),
            };
        }
        self.flash = true;
    }

    /// 打开历史查词记录（查看释义，不重复写入历史）
    pub(super) fn open_dict_history(&mut self, rec: &DictRecord) {
        let cands = self.dict_candidates(&rec.word);
        let has_meaning = !rec.meaning.trim().is_empty();
        let token = self.dict_token.wrapping_add(1);
        self.dict_token = token;
        self.dict_panel_page = 0;
        self.dict_panel = Some(DictPanelState {
            word: rec.word.clone(),
            quote: if rec.quote.trim().is_empty() { rec.word.clone() } else { rec.quote.clone() },
            book_id: rec.book_id.clone(), book_title: rec.book_title.clone(),
            chapter: rec.chapter, chapter_title: rec.chapter_title.clone(),
            char_offset: rec.char_offset,
            len: if rec.len > 0 { rec.len } else { rec.quote.chars().count().max(rec.word.chars().count()) },
            status: if has_meaning { 1 } else { 2 },
            meaning: rec.meaning.clone(), source: rec.source.clone(),
            error: if has_meaning { String::new() } else { "没有查到结果".to_string() },
            detail: if has_meaning { String::new() } else { "这条历史记录没有释义，可重试查询".to_string() },
            candidates: cands, pos: 0, cost_ms: 0, truncated: false, saved: true, from_history: true,
            token, started: std::time::Instant::now(),
        });
        self.flash = true;
    }

    fn edit_dict_word(&mut self) {
        let Some(p) = self.dict_panel.as_ref() else { return };
        let word = p.word.clone();
        self.ime.clear();
        self.ime.set_text(word);
        self.open_keyboard(KeyboardTarget::DictWord);
    }

    pub(super) fn submit_dict_word(&mut self) {
        let raw = self.ime.keyword();
        let word: String = raw.chars().filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '-').take(8).collect();
        self.keyboard.close();
        if word.is_empty() {
            self.message = "请输入要查询的词".to_string();
            self.flash = true;
            return;
        }
        let cands = self.dict_candidates(&word);
        let token = self.dict_token.wrapping_add(1);
        self.dict_token = token;
        let Some(p) = self.dict_panel.as_mut() else { return };
        p.word = word;
        p.status = if cands.is_empty() { 2 } else { 0 };
        p.meaning.clear();
        p.error.clear();
        p.detail.clear();
        p.candidates = cands;
        p.pos = 0;
        p.token = token;
        p.truncated = false;
        p.saved = false;
        p.started = std::time::Instant::now();
        if p.candidates.is_empty() {
            p.error = "词典规则未配置".to_string();
            p.detail = "请在 设置 → 规则设置 → 字典规则 启用网络词典".to_string();
        }
        self.dict_panel_page = 0;
        if self.dict_panel.as_ref().map(|x| x.status == 0).unwrap_or(false) {
            self.send_dict_request();
        }
        self.flash = true;
    }

    fn dict_meaning_lines(&mut self, text: &str) -> Vec<String> {
        let max_w = sw() - 112 - 56;
        let mut out: Vec<String> = Vec::new();
        for para in text.split('\n') {
            if para.trim().is_empty() { continue; }
            for line in self.ui_wrap_text(para, FS_BODY, max_w.max(120) as usize) { out.push(line); }
        }
        if out.is_empty() { out.push(String::new()); }
        out
    }

    fn open_dict_note_editor(&mut self, p: &DictPanelState) {
        let quote = if p.quote.trim().is_empty() { p.word.clone() } else { p.quote.clone() };
        let len = if p.len > 0 { p.len } else { quote.chars().count().max(1) };
        let old = self.notes.iter().find(|n| n.book_id == p.book_id && n.chapter == p.chapter && n.char_offset == p.char_offset && n.len == len).cloned();
        let default_style = self.default_note_style();
        // 从阅读记录等非阅读页进入时，先跳到原文位置，编辑器只在阅读页渲染
        if self.screen != Screen::Reader {
            self.locate_record(&p.book_id, p.chapter, p.char_offset);
            if self.screen != Screen::Reader || self.reader.is_none() {
                if self.message.trim().is_empty() { self.message = "正在打开原文，请稍后再试".to_string(); }
                self.dict_panel = None;
                self.flash = true;
                return;
            }
        }
        self.note_editor = Some(NoteEditor {
            book_id: p.book_id.clone(), book_title: p.book_title.clone(),
            chapter: p.chapter, chapter_title: p.chapter_title.clone(),
            char_offset: p.char_offset, len, quote,
            style: old.as_ref().map(|n| n.style).unwrap_or(default_style),
            text: old.map(|n| n.note).unwrap_or_default(),
        });
        self.dict_panel = None;
        self.flash = true;
    }

    fn dict_panel_per_page(&self) -> usize {
        let lb = self.ui_line_box(FS_BODY);
        let step = (lb.height + 2).max(1);
        ((372 - 56 - 34 - 8) / step).clamp(1, 7) as usize
    }

    pub(super) fn render_dict_panel(&mut self, canvas: &mut Canvas) {
        let Some(p) = self.dict_panel.clone() else { return };
        let top = sh() - 880;
        canvas.fill_rect(0, 0, sw(), sh(), 255);
        canvas.fill_rect(0, top, sw(), 880, 255);
        canvas.fill_rect(0, top, sw(), 3, 0);
        canvas.fill_round_rect(sw() / 2 - 44, top + 12, 88, 6, 3, G_BORDER);
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_control = self.ui_line_box(FS_CONTROL);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_META);
        let header_row_h = lb_title.height.max(lb_control.height);
        let header_cy = top + 24 + header_row_h / 2;
        let close_w = self.ui_ink_width("关闭", FS_CONTROL);
        let title = if p.status == 2 && p.meaning.is_empty() { "查词".to_string() } else { self.ui_fit_text(&p.word, FS_TITLE, 900) };
        self.ui_draw_text_ink(canvas, 56, header_cy, &title, FS_TITLE, 0);
        self.ui_draw_text_ink_right(canvas, sw() - 56, header_cy, "关闭", FS_CONTROL, G_MUTED);
        if p.status == 1 && !p.source.is_empty() {
            let src_max = (sw() - 56 - close_w - 24 - 56 - 320).max(120);
            let sf = self.ui_fit_text(&p.source, FS_META, src_max);
            self.ui_draw_text_ink_right(canvas, sw() - 56 - close_w - 24, header_cy, &sf, FS_META, G_MUTED);
        }
        // 查的词栏
        let bar_y = top + 104;
        canvas.fill_round_rect(56, bar_y, sw() - 112, 64, 14, 242);
        canvas.stroke_round_rect(56, bar_y, sw() - 112, 64, 14, 2.0, G_BORDER_SOFT);
        let bar_cy = bar_y + 32;
        let prefix = "查的词：";
        let prefix_w = self.ui_ink_width(prefix, FS_META);
        self.ui_draw_text_ink(canvas, 80, bar_cy, prefix, FS_META, G_MUTED);
        let edit_lbl = "改词";
        let edit_w = self.ui_ink_width(edit_lbl, FS_META);
        let edit_right = sw() - 56 - 24;
        let word_x = 80 + prefix_w + 10;
        let word_max = (edit_right - edit_w - 16 - word_x).max(80);
        let wfit = self.ui_fit_text(&p.word, FS_BODY, word_max);
        self.ui_draw_text_ink(canvas, word_x, bar_cy, &wfit, FS_BODY, G_INK);
        self.ui_draw_text_ink_right(canvas, edit_right, bar_cy, edit_lbl, FS_META, G_MUTED);
        if p.truncated {
            let hint_cy = bar_y + 64 + 4 + lb_sec.height / 2;
            self.ui_draw_text_ink(canvas, 56, hint_cy, "词条过长，已自动截取前 8 字", FS_META, G_MUTED_SOFT);
        }
        // 词典切换 chips
        let chips_y = top + 224;
        for (ci, &ri) in p.candidates.iter().enumerate().take(4) {
            let Some(rname) = self.dict_rules.get(ri).map(|r| r.name.clone()) else { continue };
            let cx = 56 + ci as i32 * 212;
            let cw = 200;
            let on = p.pos == ci && p.status != 2;
            if on { canvas.fill_round_rect(cx, chips_y, cw, 56, 28, 0); }
            else { canvas.fill_round_rect(cx, chips_y, cw, 56, 28, 255); canvas.stroke_round_rect(cx, chips_y, cw, 56, 28, 2.0, G_BORDER); }
            let name = self.ui_fit_text(&rname, FS_BODY, cw - 24);
            self.draw_centered_text(canvas, cx, chips_y, cw, 56, &name, FS_BODY, if on { 255 } else { G_INK2 });
        }
        // 释义卡
        let card_y = top + 300;
        let card_h = 372;
        draw_ui_card(canvas, 56, card_y, sw() - 112, card_h, G_BORDER, 2.0);
        if p.status == 0 {
            let cy_l = card_y + 16 + lb_sec.height / 2;
            self.ui_draw_text_ink(canvas, 84, cy_l, "查询中", FS_META, G_MUTED);
            let msg = format!("正在请求「{}」…", if p.source.is_empty() { "词典".to_string() } else { p.source.clone() });
            let msg = self.ui_fit_text(&msg, FS_BODY, sw() - 112 - 56);
            let cy_m = card_y + 64 + lb_body.height / 2;
            self.ui_draw_text_ink(canvas, 84, cy_m, &msg, FS_BODY, G_INK2);
            canvas.fill_round_rect(84, card_y + 150, 760, 16, 8, G_SUNK);
            canvas.fill_round_rect(84, card_y + 186, 520, 16, 8, 242);
        } else if p.status == 1 {
            let cy_l = card_y + 16 + lb_sec.height / 2;
            self.ui_draw_text_ink(canvas, 84, cy_l, "释义", FS_META, G_MUTED);
            let lines = self.dict_meaning_lines(&p.meaning);
            let per = self.dict_panel_per_page();
            let pages = ((lines.len() + per - 1) / per).max(1);
            if self.dict_panel_page >= pages { self.dict_panel_page = pages - 1; }
            let page = self.dict_panel_page;
            let text_start = card_y + 52;
            let step = lb_body.height + 2;
            for i in 0..per {
                let idx = page * per + i;
                let Some(line) = lines.get(idx) else { break };
                let line_top = text_start + i as i32 * step;
                self.ui_draw_text_baseline(canvas, 84, line_top + lb_body.ascent, line, FS_BODY, G_INK);
            }
            let bottom_cy = card_y + card_h - 16 - lb_sec.height / 2;
            let src = format!("来源：{}", if p.source.is_empty() { "词典".to_string() } else { p.source.clone() });
            let src_fit = self.ui_fit_text(&src, FS_META, sw() - 112 - 56 - 360);
            self.ui_draw_text_ink(canvas, 84, bottom_cy, &src_fit, FS_META, G_MUTED);
            if pages > 1 {
                let hint = self.ui_fit_text(&format!("第 {}/{} 页 · 点此翻页", page + 1, pages), FS_BODY, 344);
                self.ui_draw_text_ink_right(canvas, sw() - 56 - 24, bottom_cy, &hint, FS_BODY, G_MUTED);
            }
        } else {
            let lb_item = self.ui_line_box(FS_ITEM_TITLE);
            canvas.stroke_round_rect(sw() / 2 - 24, card_y + 42, 48, 48, 24, 3.0, G_MUTED);
            let t = self.ui_fit_text(if p.error.trim().is_empty() { "没有查到结果" } else { &p.error }, FS_ITEM_TITLE, sw() - 200);
            self.ui_draw_text_ink_center(canvas, sw() / 2, card_y + 112 + lb_item.height / 2, &t, FS_ITEM_TITLE, 0);
            let detail = if p.detail.trim().is_empty() { "可尝试重试、换词典或手动改词".to_string() } else { p.detail.clone() };
            let dlines = self.clamp_lines(&detail, FS_META, sw() - 280, 2);
            let dstep = lb_sec.height + 2;
            let dtop = card_y + 156;
            for (i, line) in dlines.iter().enumerate() {
                let cy = dtop + i as i32 * dstep + lb_sec.height / 2;
                self.ui_draw_text_ink_center(canvas, sw() / 2, cy, line, FS_META, G_INK2);
            }
            let btop = dtop + dlines.len() as i32 * dstep + 12;
            let b1 = "· 词典规则未配置，或当前词典暂不可用";
            let b2 = "· 网络不可用，或词条含生僻字";
            let bfit1 = self.ui_fit_text(b1, FS_META, sw() - 200);
            let bfit2 = self.ui_fit_text(b2, FS_META, sw() - 200);
            self.ui_draw_text_ink(canvas, 96, btop + lb_sec.height / 2, &bfit1, FS_META, G_MUTED_SOFT);
            self.ui_draw_text_ink(canvas, 96, btop + lb_sec.height + 4 + lb_sec.height / 2, &bfit2, FS_META, G_MUTED_SOFT);
        }
        // 状态行
        let status = if p.status == 1 {
            format!("查询成功 · {:.1}s · 已存入查词记录", p.cost_ms as f64 / 1000.0)
        } else if p.status == 0 { "正在查询…".to_string() } else { "查询未成功".to_string() };
        self.ui_draw_text_ink(canvas, 56, top + 698, &status, FS_META, G_MUTED);
        // 底部按钮
        let by = top + 776;
        match p.status {
            1 => {
                self.draw_button(canvas, 56, by, 160, 80, "复制", FS_CONTROL, false);
                self.draw_button(canvas, 232, by, 180, 80, "写想法", FS_CONTROL, false);
                self.draw_button(canvas, 428, by, 200, 80, "定位原文", FS_CONTROL, false);
                self.draw_button(canvas, sw() - 56 - 260, by, 260, 80, "关闭", FS_CONTROL, true);
            }
            2 => {
                self.draw_button(canvas, 56, by, 180, 80, "重试", FS_CONTROL, true);
                self.draw_button(canvas, 252, by, 180, 80, "换词典", FS_CONTROL, false);
                self.draw_button(canvas, 448, by, 180, 80, "改词", FS_CONTROL, false);
                self.draw_button(canvas, sw() - 56 - 260, by, 260, 80, "关闭", FS_CONTROL, false);
            }
            _ => {
                self.draw_button(canvas, sw() - 56 - 260, by, 260, 80, "取消", FS_CONTROL, false);
            }
        }
    }

    pub(super) fn tap_dict_panel(&mut self, x: i32, y: i32) {
        let Some(p) = self.dict_panel.clone() else { return };
        let top = sh() - 880;
        let by = top + 776;
        if y >= by && y < by + 80 {
            match p.status {
                1 => {
                    if x >= 56 && x < 216 { self.message = format!("已复制：{}", p.word); self.flash = true; return; }
                    if x >= 232 && x < 412 { self.open_dict_note_editor(&p); return; }
                    if x >= 428 && x < 628 {
                        self.dict_panel = None;
                        self.locate_record(&p.book_id, p.chapter, p.char_offset);
                        return;
                    }
                    if x >= sw() - 56 - 260 { self.dict_panel = None; self.flash = true; return; }
                    return;
                }
                2 => {
                    if x >= 56 && x < 236 {
                        let cands = if p.candidates.is_empty() { self.dict_candidates(&p.word) } else { p.candidates.clone() };
                        let token = self.dict_token.wrapping_add(1);
                        self.dict_token = token;
                        if let Some(ps) = self.dict_panel.as_mut() {
                            ps.candidates = cands; ps.pos = 0; ps.token = token;
                            ps.started = std::time::Instant::now();
                            ps.status = if ps.candidates.is_empty() { 2 } else { 0 };
                            ps.error.clear(); ps.detail.clear(); ps.meaning.clear();
                            if ps.candidates.is_empty() { ps.error = "词典规则未配置".to_string(); }
                        }
                        self.dict_panel_page = 0;
                        if self.dict_panel.as_ref().map(|x| x.status == 0).unwrap_or(false) { self.send_dict_request(); }
                        self.flash = true;
                        return;
                    }
                    if x >= 252 && x < 432 {
                        let n = p.candidates.len();
                        if n == 0 { self.message = "没有可用的网络词典".to_string(); self.flash = true; return; }
                        let token = self.dict_token.wrapping_add(1);
                        self.dict_token = token;
                        if let Some(ps) = self.dict_panel.as_mut() {
                            ps.pos = (ps.pos + 1) % n; ps.token = token;
                            ps.started = std::time::Instant::now();
                            ps.status = 0; ps.error.clear(); ps.detail.clear(); ps.meaning.clear();
                            ps.from_history = false;
                        }
                        self.dict_panel_page = 0;
                        self.send_dict_request();
                        return;
                    }
                    if x >= 448 && x < 628 { self.edit_dict_word(); return; }
                    if x >= sw() - 56 - 260 { self.dict_panel = None; self.flash = true; return; }
                    return;
                }
                _ => {
                    if x >= sw() - 56 - 260 { self.dict_panel = None; self.flash = true; }
                    return;
                }
            }
        }
        if y < top { self.dict_panel = None; self.flash = true; return; }
        if y < top + 72 && x >= sw() - 56 - 100 { self.dict_panel = None; self.flash = true; return; }
        let bar_y = top + 104;
        if y >= bar_y && y < bar_y + 64 && x >= sw() - 56 - 24 - 220 { self.edit_dict_word(); return; }
        let chips_y = top + 224;
        if y >= chips_y && y < chips_y + 56 {
            for (ci, &ri) in p.candidates.iter().enumerate().take(4) {
                let cx = 56 + ci as i32 * 212;
                if x >= cx && x < cx + 200 {
                    if ci != p.pos || p.status == 2 {
                        let _ = ri;
                        let cands = if p.candidates.is_empty() { self.dict_candidates(&p.word) } else { p.candidates.clone() };
                        let token = self.dict_token.wrapping_add(1);
                        self.dict_token = token;
                        if let Some(ps) = self.dict_panel.as_mut() {
                            ps.candidates = cands; ps.pos = ci; ps.token = token;
                            ps.started = std::time::Instant::now();
                            ps.status = 0; ps.error.clear(); ps.detail.clear(); ps.meaning.clear();
                            ps.from_history = false;
                        }
                        self.dict_panel_page = 0;
                        self.send_dict_request();
                    }
                    return;
                }
            }
        }
        let card_y = top + 300;
        if p.status == 1 && y >= card_y && y < card_y + 372 && x >= 56 && x < sw() - 56 {
            let lines = self.dict_meaning_lines(&p.meaning);
            let per = self.dict_panel_per_page();
            let pages = ((lines.len() + per - 1) / per).max(1);
            if pages > 1 {
                self.dict_panel_page = (self.dict_panel_page + 1) % pages;
                self.flash = true;
            }
            return;
        }
    }

}

pub(super) fn note_style_name(style: u8) -> &'static str {
    match style { 0 => "反白", 1 => "下划线", _ => "波浪线" }
}

/// 把词典规则抓到的 HTML / 文本清洗成便于阅读的纯文本释义
fn clean_dict_meaning(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() { return String::new(); }
    let text = if s.contains('<') && s.contains('>') {
        legado_ipc::html::html_to_text(s)
    } else { s.to_string() };
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let t = t.trim();
        if t.is_empty() { continue; }
        if t == "收藏 | 分享到：" || t == "《海词汉语词典》 编者的话" || t == "海词 权威词典 翻译 英 汉" { continue; }
        lines.push(t.to_string());
    }
    let mut out = lines.join("\n");
    // 旧版整页规则（tag.body@all）会带上站点头尾：尽量截到词条内容位置
    if let Some(pos) = out.find("鼠标划词 开启 关闭 X ") {
        out = out[pos + "鼠标划词 开启 关闭 X ".len()..].to_string();
    } else if let Some(pos) = out.find("关闭 X ") {
        if pos < 260 { out = out[pos + "关闭 X ".len()..].to_string(); }
    }
    if let Some(pos) = out.find(" 收藏 | 分享到：") {
        out.truncate(pos);
    }
    let out = out.trim().to_string();
    if out.chars().count() > 1400 {
        format!("{}…", out.chars().take(1400).collect::<String>())
    } else { out }
}

/// 时间戳 → 本地 YYYY-MM-DD HH:MM
pub(super) fn format_ts_full(ts: i64) -> String {
    if ts <= 0 { return String::new(); }
    let secs = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min) } else { String::new() }
}

impl App {
    /// 把本章笔记/划线映射为当前页每行的 HlSpan，叠加到原有高亮规则之上。
    /// 当前页无笔记/选区时直接返回空表，避免每帧分配整页行数 * 空 Vec。
    pub(super) fn note_spans_for_page(&self, chapter: usize, page_idx: usize, lines: &[String]) -> Vec<Vec<HlSpan>> {
        let Some(r) = self.reader.as_ref() else { return Vec::new() };
        let cur_book_id = r.book_id.as_str();
        let has_notes = self.notes.iter().any(|n| n.book_id == cur_book_id && n.chapter == chapter && n.len > 0);
        let has_sel = self.sel.as_ref().map(|s| s.chapter == chapter && s.len > 0).unwrap_or(false);
        if !has_notes && !has_sel { return Vec::new(); }
        let mut out = vec![Vec::new(); lines.len()];
        let page_start = r.pages.get(page_idx).map(|p| p.start_char).unwrap_or(0);
        let mut starts = Vec::with_capacity(lines.len());
        let mut line_lens = Vec::with_capacity(lines.len());
        let mut acc = page_start;
        for l in lines {
            let len = l.chars().count();
            starts.push(acc);
            line_lens.push(len);
            acc += len;
        }
        let push = |offset: usize, len: usize, style: crate::model::HighlightStyle, out: &mut Vec<Vec<HlSpan>>| {
            if len == 0 { return; }
            let end = offset + len;
            for i in 0..lines.len() {
                let ls = starts[i];
                let le = ls + line_lens[i];
                if end <= ls || offset >= le { continue; }
                let s = offset.saturating_sub(ls);
                let e = (end - ls).min(line_lens[i]);
                if e > s { out[i].push(HlSpan { start: s, end: e, style: style.clone() }); }
            }
        };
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
