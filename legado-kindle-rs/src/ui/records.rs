use super::*;
use super::notes::{format_ts_full, note_style_name};

/// 阅读记录统一条目（笔记/划线/书签/查词）
#[derive(Clone)]
pub(super) struct RecordItem {
    /// 0 想法 1 划线 2 书签 3 查词
    pub kind: u8,
    pub key: String,
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub char_offset: usize,
    pub len: usize,
    pub quote: String,
    pub note: String,
    pub style: u8,
    pub word: String,
    pub meaning: String,
    pub source: String,
    pub ts: i64,
}

enum RecRow { Header(String), Card(usize) }

struct RecPlaced { y: i32, h: i32, row: RecRow }

const REC_CONTENT_Y: i32 = 384;
const REC_CONTENT_BOTTOM: i32 = 1568;
const REC_GROUP_H: i32 = 52;
const REC_CARD_GAP: i32 = 18;

fn ymd_of_ts(ts: i64) -> (i32, u32, u32) {
    let secs = ts.max(0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32) } else { (1970, 1, 1) }
}

fn hm_of_ts(ts: i64) -> String {
    let secs = ts.max(0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok { format!("{:02}:{:02}", tm.tm_hour, tm.tm_min) } else { "--:--".to_string() }
}

fn same_day(a: (i32, u32, u32), b: (i32, u32, u32)) -> bool { a == b }

/// 日期分组标题：今天 · 12月25日 / 昨天 · 12月24日 / 12月23日 / 2025年12月23日
pub(super) fn fmt_date_group(ts: i64) -> String {
    let now = now_ts();
    let today = ymd_of_ts(now);
    let day = ymd_of_ts(ts);
    let (y, m, d) = day;
    if same_day(day, today) {
        format!("今天 · {}月{}日", m, d)
    } else if same_day(day, ymd_of_ts(now - 86400)) {
        format!("昨天 · {}月{}日", m, d)
    } else if y == today.0 {
        format!("{}月{}日", m, d)
    } else {
        format!("{}年{}月{}日", y, m, d)
    }
}

/// 卡片右上角时间：今天只显示 HH:MM，昨天带「昨天」，更早带月日
pub(super) fn fmt_rec_time(ts: i64) -> String {
    if ts <= 0 { return String::new(); }
    let now = now_ts();
    let today = ymd_of_ts(now);
    let (y, m, d) = ymd_of_ts(ts);
    let hm = hm_of_ts(ts);
    if same_day((y, m, d), today) { hm }
    else if same_day((y, m, d), ymd_of_ts(now - 86400)) { format!("昨天 {}", hm) }
    else if y == today.0 { format!("{:02}-{:02} {}", m, d, hm) }
    else { format!("{:04}-{:02}-{:02} {}", y, m, d, hm) }
}

/// 备份/状态条用：今天 10:20 / 昨天 22:05 / 12-23 08:10
pub(super) fn fmt_when(ts: i64) -> String {
    if ts <= 0 { return "—".to_string(); }
    let now = now_ts();
    let today = ymd_of_ts(now);
    let (y, m, d) = ymd_of_ts(ts);
    let hm = hm_of_ts(ts);
    if same_day((y, m, d), today) { format!("今天 {}", hm) }
    else if same_day((y, m, d), ymd_of_ts(now - 86400)) { format!("昨天 {}", hm) }
    else if y == today.0 { format!("{:02}-{:02} {}", m, d, hm) }
    else { format!("{:04}-{:02}-{:02} {}", y, m, d, hm) }
}

pub(super) fn format_size(bytes: u64) -> String {
    if bytes < 1024 { format!("{} B", bytes) }
    else if bytes < 1024 * 1024 { format!("{:.1} KB", bytes as f64 / 1024.0) }
    else { format!("{:.2} MB", bytes as f64 / 1048576.0) }
}

fn chapter_label(it: &RecordItem) -> String {
    if it.chapter_title.trim().is_empty() { format!("第 {} 章", it.chapter + 1) }
    else { it.chapter_title.clone() }
}

impl App {
    fn records_all_items(&self) -> Vec<RecordItem> {
        let mut out: Vec<RecordItem> = Vec::new();
        for n in &self.notes {
            let is_note = !n.note.trim().is_empty();
            out.push(RecordItem {
                kind: if is_note { 0 } else { 1 },
                key: format!("n|{}|{}|{}|{}", n.book_id, n.chapter, n.char_offset, n.len),
                book_id: n.book_id.clone(), book_title: n.book_title.clone(),
                chapter: n.chapter, chapter_title: n.chapter_title.clone(),
                char_offset: n.char_offset, len: n.len,
                quote: n.quote.clone(), note: n.note.clone(), style: n.style,
                word: String::new(), meaning: String::new(), source: String::new(), ts: n.created_at,
            });
        }
        for b in &self.books {
            for m in &b.bookmarks {
                out.push(RecordItem {
                    kind: 2, key: format!("b|{}|{}|{}", b.id, m.chapter, m.char_offset),
                    book_id: b.id.clone(), book_title: b.title.clone(),
                    chapter: m.chapter, chapter_title: String::new(),
                    char_offset: m.char_offset, len: 0,
                    quote: m.excerpt.clone(), note: String::new(), style: 0,
                    word: String::new(), meaning: String::new(), source: String::new(), ts: m.created_at,
                });
            }
        }
        for d in &self.dict_history {
            out.push(RecordItem {
                kind: 3, key: format!("d|{}|{}|{}|{}", d.book_id, d.chapter, d.created_at, d.word),
                book_id: d.book_id.clone(), book_title: d.book_title.clone(),
                chapter: d.chapter, chapter_title: d.chapter_title.clone(),
                char_offset: d.char_offset, len: d.len,
                quote: d.quote.clone(), note: String::new(), style: 0,
                word: d.word.clone(), meaning: d.meaning.clone(), source: d.source.clone(), ts: d.created_at,
            });
        }
        out
    }

    fn records_matches(it: &RecordItem, search: &str, book: Option<&str>) -> bool {
        if let Some(b) = book { if it.book_id != b { return false; } }
        let q = search.trim().to_lowercase();
        if q.is_empty() { return true; }
        let hay = [&it.book_title, &it.chapter_title, &it.quote, &it.note, &it.word, &it.meaning, &it.source];
        hay.iter().any(|s| s.to_lowercase().contains(&q))
    }

    /// 当前筛选条件下的记录（filter: 0 全部 1 想法 2 划线 3 书签 4 查词）
    fn records_items(&self, filter: u8) -> Vec<RecordItem> {
        let mut out: Vec<RecordItem> = self.records_all_items().into_iter()
            .filter(|it| Self::records_matches(it, &self.records_search, self.records_book.as_deref()))
            .filter(|it| filter == 0 || filter == it.kind + 1)
            .collect();
        out.sort_by(|a, b| b.ts.cmp(&a.ts));
        out
    }

    /// 各类型计数（受搜索词与书籍筛选影响，不受类型筛选影响）
    fn records_counts(&self) -> [usize; 4] {
        let mut c = [0usize; 4];
        for it in self.records_all_items() {
            if !Self::records_matches(&it, &self.records_search, self.records_book.as_deref()) { continue; }
            c[it.kind as usize] += 1;
        }
        c
    }

    fn rec_card_h(it: &RecordItem) -> i32 {
        match it.kind { 0 => 286, 1 => 204, 2 => 200, _ => 218 }
    }

    fn records_pages(&self, items: &[RecordItem]) -> Vec<Vec<RecPlaced>> {
        let mut pages: Vec<Vec<RecPlaced>> = Vec::new();
        let mut cur: Vec<RecPlaced> = Vec::new();
        let mut y = REC_CONTENT_Y;
        let mut page_group = String::new();
        for (idx, it) in items.iter().enumerate() {
            let g = fmt_date_group(it.ts);
            let h = Self::rec_card_h(it);
            let reserve = if page_group != g { REC_GROUP_H } else { 0 } + h;
            if !cur.is_empty() && y + reserve > REC_CONTENT_BOTTOM {
                pages.push(std::mem::take(&mut cur));
                y = REC_CONTENT_Y;
                page_group.clear();
            }
            if page_group != g {
                cur.push(RecPlaced { y, h: REC_GROUP_H, row: RecRow::Header(g.clone()) });
                y += REC_GROUP_H;
                page_group = g.clone();
            }
            cur.push(RecPlaced { y, h, row: RecRow::Card(idx) });
            y += h + REC_CARD_GAP;
        }
        if !cur.is_empty() || pages.is_empty() { pages.push(cur); }
        pages
    }

    fn draw_rec_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, on: bool) {
        let r = (h / 2).min(18);
        if on {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, G_INK);
        }
    }

    fn draw_record_style_tag(&mut self, canvas: &mut Canvas, x: i32, y: i32, style: u8) {
        let label = note_style_name(style);
        let w = 126i32;
        let h = 44i32;
        if style == 0 { canvas.fill_round_rect(x, y, w, h, 10, 208); }
        else { canvas.fill_round_rect(x, y, w, h, 10, 255); }
        canvas.stroke_round_rect(x, y, w, h, 10, 2.0, G_BORDER);
        let size = FS_CAPTION;
        let (_, tw, mn, mx) = self.ui_measure_ink(label, size);
        let tx = x + (w - tw) / 2;
        let ih = (mx - mn).max(1);
        let mid = y + h / 2 - 2;
        match style {
            0 => {
                self.ui_draw_text_ink(canvas, tx, mid, label, size, G_INK);
            }
            1 => {
                self.ui_draw_text_ink(canvas, tx, mid, label, size, G_INK);
                canvas.fill_rect(tx, mid + ih / 2 + 2, tw, 2, G_INK);
            }
            2 => {
                self.ui_draw_text_ink(canvas, tx, mid, label, size, G_INK);
                let wy = mid + ih / 2 + 3;
                let mut px = tx;
                while px + 8 <= tx + tw {
                    canvas.stroke_line(px as f32, wy as f32, (px + 4) as f32, (wy + 4) as f32, 2.0, G_INK);
                    canvas.stroke_line((px + 4) as f32, (wy + 4) as f32, (px + 8) as f32, wy as f32, 2.0, G_INK);
                    px += 8;
                }
            }
            _ => { self.ui_draw_text_ink(canvas, tx, mid, label, size, G_INK); }
        }
    }

    fn render_record_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, it: &RecordItem) {
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 2.0);
        let selected = self.records_selected.contains(&it.key);
        let mut right = x + w - 24;
        if self.records_select {
            let cx = right - 16;
            let cy = y + 30;
            if selected {
                canvas.fill_circle(cx as f32, cy as f32, 15.0, 0);
                canvas.stroke_line((cx - 7) as f32, cy as f32, (cx - 1) as f32, (cy + 6) as f32, 2.5, 255);
                canvas.stroke_line((cx - 1) as f32, (cy + 6) as f32, (cx + 8) as f32, (cy - 6) as f32, 2.5, 255);
            } else {
                canvas.stroke_round_rect(cx - 14, cy - 14, 28, 28, 14, 2.5, G_BORDER);
            }
            right = cx - 34;
        }
        match it.kind {
            0 | 1 => {
                let head = format!("《{}》 · {}", truncate(&clean_book_title(&it.book_title), 16), truncate(&chapter_label(it), 22));
                let hfit = self.ui_fit_text(&head, FS_BODY, (w - 320).max(280));
                self.ui_draw_text(canvas, x + 24, y + 16, &hfit, FS_SECONDARY, G_MUTED);
                let t = fmt_rec_time(it.ts);
                let tw = self.ui_text_width(&t, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, right - tw, y + 18, &t, FS_SECONDARY, G_MUTED_SOFT);
                let qlines = self.clamp_lines(&it.quote, FS_BODY, w - 96, 2);
                let qh = (qlines.len() as i32 * 40).clamp(40, 80);
                canvas.fill_rect(x + 28, y + 62, 6, qh, 0);
                for (i, line) in qlines.iter().enumerate() {
                    self.ui_draw_text(canvas, x + 48, y + 56 + i as i32 * 40, line, FS_BODY, G_INK);
                }
                if it.kind == 0 {
                    let py = y + 150;
                    canvas.fill_round_rect(x + 48, py, 88, 36, 18, 0);
                    self.ui_font.draw_text_box_centered(canvas, x + 48, py, 88, 36, "想法", FS_SECONDARY, 255);
                    let nlines = self.clamp_lines(&it.note, 25, w - 148 - 48, 2);
                    for (i, line) in nlines.iter().enumerate() {
                        self.ui_draw_text(canvas, x + 148, py - 2 + i as i32 * 38, line, FS_BODY, G_INK2);
                    }
                }
                self.draw_record_style_tag(canvas, x + 48, y + h - 62, it.style);
                let link = "定位原文 →";
                let lw = self.ui_text_width(link, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, x + w - 24 - lw, y + h - 50, link, FS_SECONDARY, G_MUTED);
            }
            2 => {
                let head = format!("《{}》 · {}", truncate(&clean_book_title(&it.book_title), 16), truncate(&chapter_label(it), 22));
                let hfit = self.ui_fit_text(&head, FS_BODY, (w - 320).max(280));
                self.ui_draw_text(canvas, x + 24, y + 16, &hfit, FS_SECONDARY, G_MUTED);
                let t = fmt_rec_time(it.ts);
                let tw = self.ui_text_width(&t, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, right - tw, y + 18, &t, FS_SECONDARY, G_MUTED_SOFT);
                let qlines = self.clamp_lines(&it.quote, FS_BODY, w - 96, 2);
                let qh = (qlines.len() as i32 * 40).clamp(40, 80);
                canvas.fill_rect(x + 28, y + 62, 6, qh, 0);
                for (i, line) in qlines.iter().enumerate() {
                    self.ui_draw_text(canvas, x + 48, y + 56 + i as i32 * 40, line, FS_BODY, G_INK);
                }
                let py = y + h - 60;
                canvas.stroke_round_rect(x + 48, py, 88, 36, 18, 2.0, G_BORDER);
                self.ui_font.draw_text_box_centered(canvas, x + 48, py, 88, 36, "书签", FS_SECONDARY, G_MUTED);
                let link = "定位原文 →";
                let lw = self.ui_text_width(link, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, x + w - 24 - lw, y + h - 50, link, FS_SECONDARY, G_MUTED);
            }
            _ => {
                canvas.fill_round_rect(x + 24, y + 16, 80, 36, 18, 255);
                canvas.stroke_round_rect(x + 24, y + 16, 80, 36, 18, 2.0, G_BORDER);
                self.ui_font.draw_text_box_centered(canvas, x + 24, y + 16, 80, 36, "查词", FS_SECONDARY, G_MUTED);
                let wfit = self.ui_fit_text(&it.word, FS_CONTROL, 520);
                self.ui_draw_text(canvas, x + 116, y + 15, &wfit, FS_ITEM_TITLE, G_INK);
                let meta = format!("{} · {}", if it.source.trim().is_empty() { "词典".to_string() } else { it.source.clone() }, fmt_rec_time(it.ts));
                let mw = self.ui_text_width(&meta, FS_SECONDARY ) as i32;
                let meta_inline = right - mw > x + 660;
                if meta_inline {
                    self.ui_font.draw_text(canvas, right - mw, y + 20, &meta, FS_SECONDARY, G_MUTED_SOFT);
                } else {
                    self.ui_font.draw_text(canvas, x + 24, y + 54, &meta, FS_SECONDARY, G_MUTED_SOFT);
                }
                let meaning = if it.meaning.trim().is_empty() { "（未查到释义）".to_string() } else { it.meaning.clone() };
                let mlines = self.clamp_lines(&meaning, 25, w - 96, 2);
                let my = if meta_inline { y + 74 } else { y + 86 };
                for (i, line) in mlines.iter().enumerate() {
                    self.ui_draw_text(canvas, x + 48, my + i as i32 * 38, line, FS_BODY, G_INK2);
                }
                self.ui_font.draw_text(canvas, x + 48, y + h - 44, "已存入查词记录", FS_SECONDARY, G_MUTED_SOFT);
                let link = "查看出处 →";
                let lw = self.ui_text_width(link, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, x + w - 24 - lw, y + h - 48, link, FS_SECONDARY, G_MUTED);
            }
        }
    }

    pub(super) fn render_records_page(&mut self, canvas: &mut Canvas) {
        let f = self.records_filter.min(4);
        let items = self.records_items(f);
        let counts = self.records_counts();
        let total_all: usize = counts.iter().sum();
        let pages = self.records_pages(&items);
        if self.records_page >= pages.len() { self.records_page = pages.len() - 1; }
        let books_n = items.iter().map(|i| i.book_id.as_str()).collect::<HashSet<_>>().len();
        let filtered = f != 0 || !self.records_search.trim().is_empty() || self.records_book.is_some();
        self.render_header(canvas, "阅读记录", &format!("{} 条 · {} 本", if filtered { items.len() } else { total_all }, books_n));
        // 计数筛选胶囊
        let chip_names = ["全部", "想法", "划线", "书签", "查词"];
        let chip_counts = [total_all, counts[0], counts[1], counts[2], counts[3]];
        for i in 0..5 {
            let cx = 56 + i as i32 * 176;
            let label = format!("{} {}", chip_names[i], chip_counts[i]);
            self.draw_rec_chip(canvas, cx, 112, 170, 64, &label, i == f as usize);
        }
        self.draw_rec_chip(canvas, 940, 112, 170, 64, "导出", false);
        self.draw_rec_chip(canvas, 1120, 112, 96, 64, if self.records_select { "完成" } else { "多选" }, self.records_select);
        // 自动备份状态条
        let bar_y = 196;
        canvas.fill_round_rect(56, bar_y, sw() - 112, 72, 14, 246);
        canvas.stroke_round_rect(56, bar_y, sw() - 112, 72, 14, 2.0, G_BORDER_SOFT);
        let bstate = if self.records_backup_rx.is_some() {
            "自动备份：正在备份…".to_string()
        } else if !self.config.auto_backup_records {
            "自动备份：已关闭 · 点此开启".to_string()
        } else if self.config.records_last_backup > 0 {
            let tail = if self.config.auto_backup_webdav && self.webdav_configured() { "（本机 + WebDAV）" } else { "" };
            format!("自动备份：已开启 · {} 已备份{}", fmt_when(self.config.records_last_backup), tail)
        } else {
            "自动备份：已开启 · 尚未备份".to_string()
        };
        let bfit = self.ui_fit_text(&bstate, FS_BODY, 760);
        self.ui_draw_text_ink(canvas, 78, bar_y + 36, &bfit, FS_BODY, G_INK2);
        let act = "立即备份   设置 ›";
        let aw = self.ui_text_width(act, FS_SECONDARY ) as i32;
        self.ui_font.draw_text(canvas, sw() - 56 - 22 - aw, bar_y + 24, act, FS_SECONDARY, G_MUTED);
        // 搜索与书籍筛选
        let sr_y = 284;
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::RecordsSearch;
        draw_ui_card(canvas, 56, sr_y, 760, 76, if editing { G_INK } else { G_BORDER }, if editing { 3.0 } else { 2.0 });
        let kw = if editing { self.ime.display() } else { self.records_search.clone() };
        if kw.trim().is_empty() && !editing {
            self.ui_draw_text_ink(canvas, 84, sr_y + 38, "搜索书名 / 引文 / 想法 / 词条", FS_SECONDARY, G_MUTED);
        } else if editing {
            let cur = self.ime.display_cursor();
            self.ui_draw_input_text(canvas, 84, sr_y + 38, &kw, cur, FS_CONTROL, 630, G_INK);
            let cw = self.ui_text_width("清除", FS_SECONDARY ) as i32;
            self.ui_draw_text_ink(canvas, 56 + 760 - 24 - cw, sr_y + 38, "清除", FS_SECONDARY, G_MUTED);
        } else {
            let shown = self.ui_fit_text(&kw, FS_BODY, 630);
            self.ui_draw_text_ink(canvas, 84, sr_y + 38, &shown, FS_BODY, G_INK);
            let cw = self.ui_text_width("清除", FS_SECONDARY ) as i32;
            self.ui_draw_text_ink(canvas, 56 + 760 - 24 - cw, sr_y + 38, "清除", FS_SECONDARY, G_MUTED);
        }
        let book_label = match &self.records_book {
            Some(id) => self.books.iter().find(|b| b.id == *id)
                .map(|b| format!("《{}》", truncate(&clean_book_title(&b.title), 12)))
                .unwrap_or_else(|| "全部书籍".to_string()),
            None => "全部书籍".to_string(),
        };
        draw_ui_card(canvas, 836, sr_y, 380, 76, G_BORDER, 2.0);
        let bl = self.ui_fit_text(&book_label, FS_BODY, 290);
        self.ui_draw_text_ink(canvas, 860, sr_y + 38, &bl, FS_BODY, G_INK);
        let cvx = sw() - 56 - 44;
        let cvy = sr_y + 38;
        canvas.stroke_line((cvx - 9) as f32, (cvy - 5) as f32, cvx as f32, (cvy + 5) as f32, 2.5, G_MUTED);
        canvas.stroke_line(cvx as f32, (cvy + 5) as f32, (cvx + 9) as f32, (cvy - 5) as f32, 2.5, G_MUTED);
        // 列表
        let page = self.records_page;
        if items.is_empty() {
            self.ui_draw_text_centered(canvas, 56, 460, sw() - 112, 300,
                if self.records_search.trim().is_empty() && self.records_book.is_none() { "还没有阅读记录" } else { "没有符合条件的记录" }, FS_BODY, G_MUTED);
        }
        if page < pages.len() {
            for pl in &pages[page] {
                match &pl.row {
                    RecRow::Header(text) => {
                        let t = self.ui_fit_text(text, FS_BODY, 700);
                        self.ui_font.draw_text(canvas, 56, pl.y + 12, &t, FS_SECONDARY, G_MUTED);
                    }
                    RecRow::Card(idx) => {
                        if let Some(it) = items.get(*idx) {
                            self.render_record_card(canvas, 56, pl.y, sw() - 112, pl.h, it);
                        }
                    }
                }
            }
        }
        if !self.message.is_empty() {
            let msg = self.message.clone();
            let m = self.ui_fit_text(&msg, FS_SECONDARY, sw() - 240);
            let mw = self.ui_text_width(&m, FS_SECONDARY ) as i32;
            let bx = (sw() - mw) / 2 - 18;
            canvas.fill_round_rect(bx, 1522, mw + 36, 44, 12, 255);
            canvas.stroke_round_rect(bx, 1522, mw + 36, 44, 12, 2.0, G_BORDER);
            self.ui_font.draw_text(canvas, (sw() - mw) / 2, 1530, &m, FS_SECONDARY, G_INK2);
        }
        // 底部
        let py = SUB_BOTTOM_Y80;
        if self.records_select {
            let sel_n = self.records_selected.len();
            if sel_n > 0 { self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, &format!("删除所选 {}", sel_n), FS_CONTROL, true); }
            else { self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "删除所选", FS_CONTROL, false); }
            self.draw_button(canvas, 336, py, 160, BOTTOM_ROW_H, "全选本页", FS_CONTROL, false);
        } else {
            self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
        }
        self.draw_button(canvas, sw() - 476, py, 200, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 256, py, 200, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页", self.records_page + 1, pages.len());
        self.draw_bottom_info(canvas, &info, FS_CAPTION, G_MUTED, if self.records_select { 496 } else { 336 }, sw() - 476, py, BOTTOM_ROW_H);
    }

    pub(super) fn tap_records_page(&mut self, x: i32, y: i32) {
        let f = self.records_filter.min(4);
        let items = self.records_items(f);
        let pages = self.records_pages(&items);
        if self.records_page >= pages.len() { self.records_page = pages.len() - 1; }
        // 底部
        let py = SUB_BOTTOM_Y80;
        if y >= py && y < py + BOTTOM_ROW_H {
            if self.records_select {
                if x >= 56 && x < 316 {
                    let keys: Vec<String> = self.records_selected.iter().cloned().collect();
                    if keys.is_empty() { self.message = "请先选择要删除的记录".to_string(); self.flash = true; return; }
                    self.dialog = Some(Dialog {
                        text: format!("删除所选 {} 条记录？", keys.len()),
                        detail: "笔记 / 划线 / 书签 / 查词记录将被永久移除".to_string(),
                        action: DialogAction::DeleteRecords(keys),
                    });
                    self.flash = true;
                    return;
                }
                if x >= 336 && x < 496 {
                    let page = self.records_page.min(pages.len() - 1);
                    let mut added = 0usize;
                    for pl in &pages[page] {
                        if let RecRow::Card(idx) = &pl.row {
                            if let Some(it) = items.get(*idx) {
                                if self.records_selected.insert(it.key.clone()) { added += 1; }
                            }
                        }
                    }
                    let all_sel = pages[page].iter().filter_map(|pl| match &pl.row { RecRow::Card(idx) => items.get(*idx), _ => None })
                        .all(|it| self.records_selected.contains(&it.key));
                    if added == 0 && all_sel {
                        for pl in &pages[page] {
                            if let RecRow::Card(idx) = &pl.row {
                                if let Some(it) = items.get(*idx) { self.records_selected.remove(&it.key); }
                            }
                        }
                    }
                    self.flash = true;
                    return;
                }
            } else {
                if x >= 56 && x < 316 {
                    self.screen = self.records_back;
                    self.records_select = false;
                    self.records_selected.clear();
                    self.message.clear();
                    self.flash = true;
                    return;
                }
            }
            if x >= sw() - 476 && x < sw() - 276 {
                if self.records_page > 0 { self.records_page -= 1; self.flash = true; }
                return;
            }
            if x >= sw() - 256 && x < sw() - 56 {
                if self.records_page + 1 < pages.len() { self.records_page += 1; self.flash = true; }
                return;
            }
            return;
        }
        // 筛选胶囊 / 导出 / 多选
        if y >= 112 && y < 112 + 64 {
            for i in 0..5i32 {
                let cx = 56 + i * 176;
                if x >= cx && x < cx + 170 {
                    self.records_filter = i as u8;
                    self.records_page = 0;
                    self.records_selected.clear();
                    self.flash = true;
                    return;
                }
            }
            if x >= 940 && x < 1110 { self.open_records_export(); return; }
            if x >= 1120 && x < 1216 {
                self.records_select = !self.records_select;
                self.records_selected.clear();
                self.flash = true;
                return;
            }
        }
        // 自动备份状态条
        if y >= 196 && y < 268 && x >= 56 && x < sw() - 56 {
            if x >= sw() - 56 - 300 && x < sw() - 56 - 170 {
                self.start_records_backup(true);
            } else {
                self.open_records_backup();
            }
            return;
        }
        // 搜索框
        if y >= 284 && y < 360 && x >= 56 && x < 816 {
            let has = !self.records_search.is_empty() || (self.keyboard.open && self.keyboard_target == KeyboardTarget::RecordsSearch && !self.ime.display().trim().is_empty());
            if has && x >= 816 - 24 - 80 {
                self.records_search.clear();
                self.ime.clear();
                self.records_page = 0;
                self.records_selected.clear();
                self.flash = true;
                return;
            }
            self.ime.clear();
            if !self.records_search.is_empty() { self.ime.set_text(self.records_search.clone()); }
            self.open_keyboard(KeyboardTarget::RecordsSearch);
            return;
        }
        // 书籍筛选
        if y >= 284 && y < 360 && x >= 836 && x < 1216 {
            self.records_book_picker = 1;
            self.records_book_page = 0;
            self.flash = true;
            return;
        }
        // 内容卡片
        let page = self.records_page;
        if page >= pages.len() { return; }
        for pl in &pages[page] {
            if y >= pl.y && y < pl.y + pl.h && x >= 56 && x < sw() - 56 {
                if let RecRow::Card(idx) = &pl.row {
                    let Some(it) = items.get(*idx) else { return };
                    if self.records_select {
                        if !self.records_selected.remove(&it.key) { self.records_selected.insert(it.key.clone()); }
                        self.flash = true;
                        return;
                    }
                    if it.kind == 3 {
                        let rec = DictRecord {
                            word: it.word.clone(), meaning: it.meaning.clone(), source: it.source.clone(),
                            book_id: it.book_id.clone(), book_title: it.book_title.clone(),
                            chapter: it.chapter, chapter_title: it.chapter_title.clone(),
                            quote: it.quote.clone(), char_offset: it.char_offset, len: it.len,
                            created_at: it.ts,
                        };
                        self.open_dict_history(&rec);
                    } else {
                        self.locate_record(&it.book_id, it.chapter, it.char_offset);
                    }
                }
                return;
            }
        }
    }

    /// 跳转原文到指定章节的精确字符位置
    pub(super) fn locate_record(&mut self, book_id: &str, chapter: usize, char_offset: usize) {
        let Some(b) = self.books.iter().find(|b| b.id == book_id).cloned() else {
            self.message = "这本书已不在书架".to_string();
            self.flash = true;
            return;
        };
        self.note_detail = None;
        self.dict_panel = None;
        self.records_select = false;
        self.records_selected.clear();
        self.open_book(&b.id);
        let ch = (chapter).min(self.reader.as_ref().map(|r| r.chapters.len().saturating_sub(1)).unwrap_or(0));
        if let Some(r) = self.reader.as_mut() { r.chapter = ch; }
        self.screen = Screen::Reader;
        self.reader_chrome = false;
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.load_chapter_at(ch, char_offset);
        self.flash = true;
    }

    fn records_book_entries(&self) -> Vec<(Option<String>, String, usize)> {
        let items = self.records_all_items();
        let total = items.len();
        let mut map: HashMap<String, (String, usize)> = HashMap::new();
        for it in &items {
            let e = map.entry(it.book_id.clone()).or_insert_with(|| (it.book_title.clone(), 0));
            e.1 += 1;
        }
        let mut v: Vec<(Option<String>, String, usize)> = vec![(None, "全部书籍".to_string(), total)];
        let mut books: Vec<(String, String, usize)> = map.into_iter().map(|(id, (t, c))| (id, t, c)).collect();
        books.sort_by(|a, b| clean_book_title(&a.1).cmp(&clean_book_title(&b.1)).then(a.0.cmp(&b.0)));
        for (id, t, c) in books { v.push((Some(id), format!("《{}》", clean_book_title(&t)), c)); }
        v
    }

    pub(super) fn render_records_book_picker(&mut self, canvas: &mut Canvas) {
        if self.records_book_picker == 0 { return; }
        canvas.fill_rect(0, 0, sw(), sh(), 255);
        let top = 180;
        let h = 1320;
        canvas.fill_rect(0, top, sw(), 3, 0);
        self.ui_font.draw_text(canvas, 56, top + 24, if self.records_book_picker == 2 { "选择导出书籍" } else { "按书籍筛选" }, FS_ITEM_TITLE, 0);
        self.ui_font.draw_text(canvas, sw() - 56 - 64, top + 32, "关闭", FS_CONTROL, G_MUTED);
        let entries = self.records_book_entries();
        const ROWS: usize = 9;
        let pages = ((entries.len() + ROWS - 1) / ROWS).max(1);
        if self.records_book_page >= pages { self.records_book_page = pages - 1; }
        let row_h = 104;
        let step = 112;
        let y0 = top + 88;
        for i in 0..ROWS {
            let idx = self.records_book_page * ROWS + i;
            let Some((id, title, count)) = entries.get(idx) else { break };
            let ry = y0 + i as i32 * step;
            let active = if self.records_book_picker == 2 {
                match id { None => self.records_export_book.is_none(), Some(bid) => self.records_export_book.as_deref() == Some(bid.as_str()) }
            } else {
                match id { None => self.records_book.is_none(), Some(bid) => self.records_book.as_deref() == Some(bid.as_str()) }
            };
            draw_ui_card(canvas, 56, ry, sw() - 112, row_h, if active { 0 } else { G_BORDER }, if active { 2.5 } else { 2.0 });
            let t = self.ui_fit_text(title, FS_BODY, 800);
            self.ui_draw_text(canvas, 84, ry + 26, &t, FS_BODY, G_INK);
            let cnt = format!("{} 条", count);
            let cw = self.ui_text_width(&cnt, FS_SECONDARY ) as i32;
            self.ui_font.draw_text(canvas, sw() - 56 - 28 - cw, ry + 32, &cnt, FS_SECONDARY, G_MUTED);
            if active {
                let tip = "当前";
                let tw = self.ui_text_width(tip, FS_SECONDARY ) as i32;
                self.ui_font.draw_text(canvas, sw() - 56 - 28 - cw - 24 - tw, ry + 34, tip, FS_SECONDARY, G_MUTED_SOFT);
            }
        }
        let py = top + h - 110;
        self.draw_button(canvas, 56, py, 200, 70, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 200, py, 200, 70, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页", self.records_book_page + 1, pages);
        self.draw_bottom_info(canvas, &info, FS_CAPTION, G_MUTED, 256, sw() - 256, py, 70);
    }

    pub(super) fn tap_records_book_picker(&mut self, x: i32, y: i32) {
        if self.records_book_picker == 0 { return; }
        let top = 180;
        let h = 1320;
        if y < top || y >= top + h || x < 56 || x > sw() - 56 {
            self.records_book_picker = 0;
            self.flash = true;
            return;
        }
        if y < top + 80 && x >= sw() - 56 - 100 {
            self.records_book_picker = 0;
            self.flash = true;
            return;
        }
        let entries = self.records_book_entries();
        const ROWS: usize = 9;
        let pages = ((entries.len() + ROWS - 1) / ROWS).max(1);
        let py = top + h - 110;
        if y >= py && y < py + 70 {
            if x >= 56 && x < 256 { if self.records_book_page > 0 { self.records_book_page -= 1; self.flash = true; } return; }
            if x >= sw() - 56 - 200 && x < sw() - 56 { if self.records_book_page + 1 < pages { self.records_book_page += 1; self.flash = true; } return; }
            return;
        }
        let y0 = top + 88;
        let step = 112;
        let row_h = 104;
        for i in 0..ROWS {
            let ry = y0 + i as i32 * step;
            if y >= ry && y < ry + row_h {
                let idx = self.records_book_page * ROWS + i;
                let Some((id, _, _)) = entries.get(idx).cloned() else { return };
                if self.records_book_picker == 2 {
                    self.records_export_book = id;
                    self.records_export_scope = 2;
                } else {
                    self.records_book = id;
                    self.records_page = 0;
                    self.records_selected.clear();
                }
                self.records_book_picker = 0;
                self.flash = true;
                return;
            }
        }
    }

    /// 多选删除（按记录 key）
    pub(super) fn delete_records_by_keys(&mut self, keys: &[String]) {
        let sel: HashSet<String> = keys.iter().cloned().collect();
        let before = self.notes.len() + self.dict_history.len();
        self.notes.retain(|n| !sel.contains(&format!("n|{}|{}|{}|{}", n.book_id, n.chapter, n.char_offset, n.len)));
        let notes_removed = before > 0 && self.notes.len() < before;
        let _ = notes_removed;
        let mut bm_changed = false;
        for b in self.books.iter_mut() {
            let bid = b.id.clone();
            let old = b.bookmarks.len();
            b.bookmarks.retain(|m| !sel.contains(&format!("b|{}|{}|{}", bid, m.chapter, m.char_offset)));
            if b.bookmarks.len() != old { bm_changed = true; }
        }
        self.dict_history.retain(|d| !sel.contains(&format!("d|{}|{}|{}|{}", d.book_id, d.chapter, d.created_at, d.word)));
        self.store.save_notes(&self.notes);
        if bm_changed { self.store.save_library(&self.books); }
        self.store.save_dict_history(&self.dict_history);
        self.records_selected.clear();
        if self.records_selected.is_empty() {
            let remain = self.records_items(self.records_filter.min(4)).len();
            if remain == 0 { self.records_page = 0; }
        }
        self.message = format!("已删除 {} 条记录", keys.len());
        self.flash = true;
    }

    // ======================= 导出 Markdown =======================

    /// 记录页搜索框提交（键盘「搜索」）
    pub(super) fn submit_records_search(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = if self.ime.split_prefix().0 == 0 { "请检查拼音，退格或切英文".to_string() } else { "请先选择候选字".to_string() };
            self.flash = true;
            return;
        }
        let key = self.ime.keyword();
        self.records_search = key.trim().to_string();
        self.records_page = 0;
        self.records_selected.clear();
        self.keyboard.close();
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn open_records_export(&mut self) {
        self.records_export_result = None;
        self.records_export_scope = 0;
        self.records_export_book = None;
        self.records_export_inc = [true, true, true, false];
        self.records_export_opts = 0b0111;
        self.message.clear();
        self.screen = Screen::RecordsExport;
        self.flash = true;
    }

    fn export_include(&self, it: &RecordItem) -> bool {
        if self.records_export_opts & 0b1000 != 0 && it.kind != 0 { return false; }
        self.records_export_inc.get(it.kind as usize).copied().unwrap_or(false)
    }

    fn export_scope_base(&self) -> Vec<RecordItem> {
        match self.records_export_scope {
            1 => self.records_items(self.records_filter.min(4)),
            2 => match &self.records_export_book {
                Some(b) => self.records_all_items().into_iter().filter(|it| it.book_id == *b).collect(),
                None => self.records_all_items(),
            },
            _ => self.records_all_items(),
        }
    }

    pub(super) fn export_items(&self) -> Vec<RecordItem> {
        let mut items: Vec<RecordItem> = self.export_scope_base().into_iter().filter(|it| self.export_include(it)).collect();
        if self.records_export_opts & 1 != 0 {
            items.sort_by(|a, b| a.book_title.cmp(&b.book_title).then(a.book_id.cmp(&b.book_id))
                .then(a.chapter.cmp(&b.chapter)).then(a.char_offset.cmp(&b.char_offset)).then(a.ts.cmp(&b.ts)));
        } else {
            items.sort_by(|a, b| b.ts.cmp(&a.ts));
        }
        items
    }

    pub(super) fn export_markdown(&self, items: &[RecordItem]) -> String {
        let (y, m, d) = ymd_of_ts(now_ts());
        let books: HashSet<&str> = items.iter().map(|i| i.book_id.as_str()).collect();
        let mut md = String::new();
        md.push_str("# 阅读记录

");
        md.push_str(&format!("> {}-{:02}-{:02} · 共 {} 条 · {} 本书

", y, m, d, items.len(), books.len()));
        let group_by_book = self.records_export_opts & 0b0001 != 0;
        let show_time = self.records_export_opts & 0b0010 != 0;
        let show_style = self.records_export_opts & 0b0100 != 0;
        let mut cur_book: Option<String> = None;
        for it in items {
            if group_by_book && cur_book.as_deref() != Some(it.book_id.as_str()) {
                md.push_str(&format!("## 《{}》

", it.book_title));
                cur_book = Some(it.book_id.clone());
            }
            match it.kind {
                0 | 1 => {
                    let chap = chapter_label(it);
                    if group_by_book {
                        md.push_str(&format!("### {}

", chap));
                    } else {
                        md.push_str(&format!("### 《{}》· {}

", it.book_title, chap));
                    }
                    for line in it.quote.lines() { md.push_str(&format!("> {}
", line)); }
                    md.push('\n');
                    if it.kind == 0 && !it.note.trim().is_empty() {
                        md.push_str(&format!("**想法**：{}

", it.note.trim()));
                    }
                    let mut meta: Vec<String> = vec![format!("类型：`{}`", if it.kind == 0 { "想法" } else { "划线" })];
                    if show_style { meta.push(format!("样式：`{}`", note_style_name(it.style))); }
                    if show_time { meta.push(format!("时间：{}", format_ts_full(it.ts))); }
                    md.push_str(&format!("- {}

", meta.join(" · ")));
                }
                2 => {
                    if group_by_book { md.push_str(&format!("### 书签 · 第 {} 章

", it.chapter + 1)); }
                    else { md.push_str(&format!("### 《{}》· 书签

", it.book_title)); }
                    for line in it.quote.lines() { md.push_str(&format!("> {}
", line)); }
                    md.push('\n');
                    let mut meta: Vec<String> = vec!["类型：`书签`".to_string()];
                    if show_time { meta.push(format!("时间：{}", format_ts_full(it.ts))); }
                    md.push_str(&format!("- {}

", meta.join(" · ")));
                }
                _ => {
                    if group_by_book { md.push_str(&format!("### 查词：{}

", it.word)); }
                    else { md.push_str(&format!("### 《{}》· 查词：{}

", it.book_title, it.word)); }
                    let meaning = if it.meaning.trim().is_empty() { "（未查到释义）".to_string() } else { it.meaning.trim().to_string() };
                    for line in meaning.lines() {
                        if line.trim().is_empty() { continue; }
                        md.push_str(line);
                        md.push_str("

");
                    }
                    let mut meta: Vec<String> = vec![format!("来源：`{}`", if it.source.is_empty() { "词典".to_string() } else { it.source.clone() })];
                    if show_time { meta.push(format!("时间：{}", format_ts_full(it.ts))); }
                    md.push_str(&format!("- {}

", meta.join(" · ")));
                }
            }
        }
        md
    }

    fn url_encode_component(s: &str) -> String {
        let mut out = String::new();
        for b in s.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') { out.push(*b as char); }
            else { out.push_str(&format!("%{:02X}", b)); }
        }
        out
    }

    pub(super) fn do_records_export(&mut self) {
        let items = self.export_items();
        if items.is_empty() { self.message = "没有可导出的记录，请调整范围或包含内容".to_string(); self.flash = true; return; }
        let md = self.export_markdown(&items);
        let dir = self.store.root.join("export");
        if let Err(e) = fs::create_dir_all(&dir) { self.message = format!("创建导出目录失败：{}", e); self.flash = true; return; }
        let (y, m, d) = ymd_of_ts(now_ts());
        let name = format!("阅读记录-{:04}-{:02}-{:02}.md", y, m, d);
        let path = dir.join(&name);
        if let Err(e) = fs::write(&path, md.as_bytes()) { self.message = format!("导出失败：{}", e); self.flash = true; return; }
        let mut counts = [0usize; 4];
        for it in &items { counts[it.kind as usize] += 1; }
        let url = if self.web.is_some() {
            match super::network::local_ipv4() {
                Some(ip) => format!("http://{}:{}/file/download?path={}", ip, self.config.web_port, Self::url_encode_component(&format!("export/{}", name))),
                None => String::new(),
            }
        } else { String::new() };
        self.records_export_result = Some(ExportResult {
            name, path: path.display().to_string(), size: md.len() as u64,
            count: items.len(), counts, ts: now_ts(), url,
        });
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn render_records_export(&mut self, canvas: &mut Canvas) {
        if let Some(res) = self.records_export_result.clone() {
            self.render_export_done(canvas, &res);
            return;
        }
        self.render_header(canvas, "导出阅读记录", "Markdown (.md)");
        self.ui_font.draw_text(canvas, 56, 118, "导出范围", FS_SECONDARY, G_MUTED);
        let all_total = self.records_all_items().len();
        let cur_count = self.records_items(self.records_filter.min(4)).len();
        let base = self.export_scope_base();
        let mut base_cnt = [0usize; 4];
        for it in &base { base_cnt[it.kind as usize] += 1; }
        let items = self.export_items();
        let books_n = items.iter().map(|i| i.book_id.as_str()).collect::<HashSet<_>>().len();
        let scope_chips: [(String, i32, i32); 3] = [
            (format!("全部记录 {}", all_total), 56, 240),
            (format!("当前筛选 {}", cur_count), 308, 220),
            ("选择书籍…".to_string(), 540, 220),
        ];
        for (i, (label, cx, cw)) in scope_chips.iter().enumerate() {
            self.draw_rec_chip(canvas, *cx, 154, *cw, 56, label, self.records_export_scope as usize == i);
        }
        if self.records_export_scope == 2 {
            let bt = self.records_export_book.as_ref().and_then(|id| self.books.iter().find(|b| b.id == *id))
                .map(|b| format!("《{}》", truncate(&clean_book_title(&b.title), 10)))
                .unwrap_or_else(|| "未选书籍".to_string());
            let bt = self.ui_fit_text(&bt, FS_SECONDARY, 250);
            self.ui_font.draw_text(canvas, 772, 128, &bt, FS_SECONDARY, G_MUTED);
        }
        let info = format!("已选 {} 条 · {} 本书", items.len(), books_n);
        let iw = self.ui_text_width(&info, FS_SECONDARY ) as i32;
        self.ui_font.draw_text(canvas, sw() - 56 - iw, 170, &info, FS_SECONDARY, G_MUTED);
        // 包含内容
        self.ui_font.draw_text(canvas, 56, 258, "包含内容", FS_SECONDARY, G_MUTED);
        let inc_names = ["想法", "划线", "书签", "查词"];
        for i in 0..4 {
            let cx = 56 + i as i32 * 212;
            let on = self.records_export_inc[i];
            let label = format!("{} {}", inc_names[i], base_cnt[i]);
            self.draw_rec_chip(canvas, cx, 294, 200, 56, &label, on);
        }
        // 选项卡
        let oy = 398;
        draw_ui_card(canvas, 56, oy, sw() - 112, 368, G_BORDER, 2.0);
        let opts: [(&str, &str); 4] = [
            ("按书籍分组", "每个书名下按章节顺序排列"),
            ("显示时间", "在每条记录末尾附日期时间"),
            ("显示样式标签", "标注 反白 / 下划线 / 波浪线"),
            ("仅导出有笔记的条目", "忽略纯划线、书签与查词"),
        ];
        for (i, (name, sub)) in opts.iter().enumerate() {
            let ry = oy + i as i32 * 92;
            if i > 0 { canvas.fill_rect(80, ry, sw() - 160, 1, 226); }
            self.ui_font.draw_text(canvas, 84, ry + 16, name, FS_BODY, G_INK);
            self.ui_font.draw_text(canvas, 84, ry + 52, sub, FS_SECONDARY, G_MUTED);
            let on = self.records_export_opts & (1 << i) != 0;
            self.draw_toggle_switch(canvas, sw() - 56 - 28 - 92, ry + 22, on);
        }
        // 文件名与保存位置
        let (y, m, d) = ymd_of_ts(now_ts());
        let fname = format!("阅读记录-{:04}-{:02}-{:02}.md", y, m, d);
        let fy = 790;
        draw_ui_card(canvas, 56, fy, sw() - 112, 154, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, fy + 20, "文件名", FS_SECONDARY, G_MUTED);
        let ffit = self.ui_fit_text(&fname, FS_BODY, 900);
        self.ui_draw_text(canvas, 180, fy + 18, &ffit, FS_BODY, G_INK);
        self.ui_font.draw_text(canvas, 84, fy + 82, "保存位置", FS_SECONDARY, G_MUTED);
        let loc = format!("{}/export/", self.store.root.display());
        let lfit = self.ui_fit_text(&loc, FS_BODY, 620);
        self.ui_draw_text(canvas, 180, fy + 82, &lfit, FS_BODY, G_INK2);
        // Markdown 预览
        let py = 968;
        draw_ui_card(canvas, 56, py, sw() - 112, 508, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, py + 18, "Markdown 预览", FS_SECONDARY, G_MUTED);
        let md = self.export_markdown(&items);
        let preview: String = md.chars().take(1600).collect();
        let mut lines: Vec<String> = Vec::new();
        for para in preview.split('\n') {
            if para.trim().is_empty() { if !lines.is_empty() && lines.last().map(|l| !l.is_empty()).unwrap_or(false) { lines.push(String::new()); } }
            else {
                for l in self.ui_wrap_text(para, FS_SECONDARY, (sw() - 112 - 56 - 8) as usize) { lines.push(l); if lines.len() >= 15 { break; } }
            }
            if lines.len() >= 15 { break; }
        }
        for (i, line) in lines.iter().take(15).enumerate() {
            if line.is_empty() { continue; }
            self.ui_draw_text(canvas, 84, py + 52 + i as i32 * 29, line, FS_SECONDARY, G_INK2);
        }
        if !self.message.is_empty() {
            let msg = self.message.clone();
            let m = self.ui_fit_text(&msg, FS_SECONDARY, sw() - 200);
            let mw = self.ui_text_width(&m, FS_SECONDARY ) as i32;
            self.ui_font.draw_text(canvas, (sw() - mw) / 2, 1490, &m, FS_SECONDARY, G_MUTED);
        }
        // 底部
        let by = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, by, 260, BOTTOM_ROW_H, "取消", FS_CONTROL, false);
        self.ui_font.draw_text(canvas, 356, by + 26, "UTF-8 编码 · 导出后可经 Web 服务下载", FS_SECONDARY, G_MUTED);
        self.draw_button(canvas, sw() - 56 - 260, by, 260, BOTTOM_ROW_H, "导出 Markdown", FS_CONTROL, true);
    }

    fn render_export_done(&mut self, canvas: &mut Canvas, res: &ExportResult) {
        self.ui_font.draw_text(canvas, 56, 22, "导出完成", FS_TITLE, G_INK);
        canvas.fill_rect(56, 94, sw() - 112, 2, G_SUNK);
        canvas.fill_circle(sw() as f32 / 2.0, 300.0, 70.0, 0);
        let cisz = 84i32;
        draw_icon(canvas, crate::icon::Icon::Check, sw() / 2 - cisz / 2, 300 - cisz / 2, cisz, 255);
        let title = format!("已导出 {} 条记录", res.count);
        let tw = self.ui_text_width(&title, FS_TITLE) as i32;
        self.ui_draw_text(canvas, (sw() - tw) / 2, 414, &title, FS_TITLE, G_INK);
        let sub = format!("包含 想法 {} · 划线 {} · 书签 {} · 查词 {}", res.counts[0], res.counts[1], res.counts[2], res.counts[3]);
        let sw_ = self.ui_text_width(&sub, FS_SECONDARY ) as i32;
        self.ui_font.draw_text(canvas, (sw() - sw_) / 2, 478, &sub, FS_SECONDARY, G_MUTED);
        let cx = 186;
        let cy = 552;
        draw_ui_card(canvas, cx, cy, 900, 360, G_BORDER, 2.0);
        let rows: [(&str, String); 5] = [
            ("文件名", res.name.clone()),
            ("保存位置", format!("{}/export/", self.store.root.display())),
            ("大小", format_size(res.size)),
            ("编码", "UTF-8".to_string()),
            ("导出时间", format_ts_full(res.ts)),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let ry = cy + 24 + i as i32 * 66;
            self.ui_font.draw_text(canvas, cx + 32, ry, k, FS_SECONDARY, G_MUTED);
            let vfit = self.ui_fit_text(v, FS_BODY, 600);
            self.ui_draw_text(canvas, cx + 190, ry, &vfit, FS_BODY, G_INK2);
        }
        if !res.url.is_empty() {
            let web = format!("Web 下载：{}", res.url);
            let wf = self.ui_fit_text(&web, FS_SECONDARY, sw() - 160);
            let ww = self.ui_text_width(&wf, FS_SECONDARY ) as i32;
            self.ui_font.draw_text(canvas, (sw() - ww) / 2, 962, &wf, FS_SECONDARY, G_MUTED);
        } else {
            let tip = "Web 服务未开启：可在文件管理中查看导出文件";
            let ww = self.ui_text_width(tip, FS_SECONDARY ) as i32;
            self.ui_font.draw_text(canvas, (sw() - ww) / 2, 962, tip, FS_SECONDARY, G_MUTED_SOFT);
        }
        let by = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, by, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
        self.draw_button(canvas, 336, by, 260, BOTTOM_ROW_H, "再次导出", FS_CONTROL, false);
        self.draw_button(canvas, sw() - 56 - 260, by, 260, BOTTOM_ROW_H, "查看文件", FS_CONTROL, true);
    }

    pub(super) fn tap_records_export(&mut self, x: i32, y: i32) {
        let by = SUB_BOTTOM_Y80;
        if let Some(res) = self.records_export_result.clone() {
            if y >= by && y < by + BOTTOM_ROW_H {
                if x >= 56 && x < 316 {
                    self.records_export_result = None;
                    self.screen = Screen::Records;
                    self.flash = true;
                    return;
                }
                if x >= 336 && x < 596 {
                    self.records_export_result = None;
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                if x >= sw() - 56 - 260 && x < sw() - 56 {
                    let _ = res;
                    let dir = self.store.root.join("export");
                    self.open_file_manage_at(Screen::RecordsExport, dir);
                    return;
                }
            }
            return;
        }
        if y >= by && y < by + BOTTOM_ROW_H {
            if x >= 56 && x < 316 { self.screen = Screen::Records; self.flash = true; return; }
            if x >= sw() - 56 - 260 && x < sw() - 56 { self.do_records_export(); return; }
            return;
        }
        if y >= 154 && y < 210 {
            let chips = [(56, 240), (308, 220), (540, 220)];
            for (i, (cx, cw)) in chips.iter().enumerate() {
                if x >= *cx && x < *cx + *cw {
                    if i == 2 {
                        self.records_book_picker = 2;
                        self.records_book_page = 0;
                    } else {
                        self.records_export_scope = i as u8;
                    }
                    self.flash = true;
                    return;
                }
            }
        }
        if y >= 294 && y < 350 {
            for i in 0..4i32 {
                let cx = 56 + i * 212;
                if x >= cx && x < cx + 200 {
                    self.records_export_inc[i as usize] = !self.records_export_inc[i as usize];
                    self.flash = true;
                    return;
                }
            }
        }
        if x >= 56 && x < sw() - 56 && y >= 398 && y < 398 + 368 {
            let idx = ((y - 398) / 92) as u8;
            if idx < 4 {
                self.records_export_opts ^= 1 << idx;
                self.flash = true;
            }
        }
    }

    // ======================= 阅读记录自动备份 =======================

    pub(super) fn open_records_backup(&mut self) {
        self.records_backup_msg.clear();
        self.message.clear();
        self.screen = Screen::RecordsBackup;
        self.flash = true;
    }

    fn rec_backup_files(&self) -> Vec<std::path::PathBuf> { crate::backup::list_records_backups(&self.store) }

    pub(super) fn render_records_backup(&mut self, canvas: &mut Canvas) {
        self.render_header(canvas, "阅读记录备份", "自动备份");
        let files = self.rec_backup_files();
        let running = self.records_backup_rx.is_some();
        // 上次备份卡
        let cy = 112;
        draw_ui_card(canvas, 56, cy, sw() - 112, 150, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, cy + 22, "上次备份", FS_SECONDARY, G_MUTED);
        let big = if running {
            "正在备份…".to_string()
        } else if self.config.records_last_backup > 0 {
            format!("{} · {}", fmt_when(self.config.records_last_backup), if self.records_backup_ok { "成功" } else { "失败" })
        } else { "尚未备份".to_string() };
        self.ui_draw_text(canvas, 84, cy + 50, &big, FS_ITEM_TITLE, G_INK);
        let sub = format!("本机 backup/records/ · 当前 {} 份", files.len());
        self.ui_font.draw_text(canvas, 84, cy + 104, &sub, FS_SECONDARY, G_MUTED);
        if running {
            self.draw_button(canvas, 912, cy + 42, 220, 56, "备份中…", FS_CONTROL, false);
        } else {
            self.draw_button(canvas, 912, cy + 42, 220, 56, "立即备份", FS_CONTROL, false);
        }
        // 自动备份开关
        self.draw_rec_toggle_row(canvas, 286, "自动备份", "有变更时按频率自动备份笔记、划线、书签与查词", self.config.auto_backup_records);
        // 备份频率
        let ry1 = 398;
        draw_ui_card(canvas, 56, ry1, sw() - 112, 100, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, ry1 + 32, "备份频率", FS_BODY, G_INK);
        let freqs: [(&str, i32, u8); 4] = [("每次退出", 140, 0), ("每天", 120, 1), ("每 3 天", 140, 2), ("每周", 120, 3)];
        let mut fx = 644;
        for (name, w, v) in freqs {
            self.draw_rec_small_chip(canvas, fx, ry1 + 22, w, 56, name, self.config.auto_backup_freq == v);
            fx += w + 8;
        }
        // 保留份数
        let ry2 = 510;
        draw_ui_card(canvas, 56, ry2, sw() - 112, 100, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, ry2 + 32, "保留份数", FS_BODY, G_INK);
        let keeps: [(&str, i32, u8); 4] = [("3", 110, 3), ("5", 110, 5), ("10", 110, 10), ("全部", 130, 0)];
        let mut kx = 712;
        for (name, w, v) in keeps {
            self.draw_rec_small_chip(canvas, kx, ry2 + 22, w, 56, name, self.config.auto_backup_keep == v);
            kx += w + 8;
        }
        // 同时上传 WebDAV
        self.draw_rec_toggle_row(canvas, 622, "同时上传 WebDAV", "使用 我的 → 备份与恢复 中的 WebDAV 配置", self.config.auto_backup_webdav);
        // 备份内容
        let ry4 = 734;
        draw_ui_card(canvas, 56, ry4, sw() - 112, 100, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, ry4 + 20, "备份内容", FS_BODY, G_INK);
        self.ui_font.draw_text(canvas, 84, ry4 + 62, "笔记与划线 · 查词记录 · 书签 · 阅读历史", FS_SECONDARY, G_MUTED_SOFT);
        let inc = "全部包含";
        let iw = self.ui_text_width(inc, FS_BODY ) as i32;
        self.ui_font.draw_text(canvas, sw() - 56 - 28 - iw, ry4 + 38, inc, FS_BODY, G_INK2);
        // 最近备份
        self.ui_font.draw_text(canvas, 56, 866, "最近备份", FS_SECONDARY, G_MUTED);
        let keep_tip = if self.config.auto_backup_keep == 0 { "全部保留".to_string() } else { format!("自动保留最近 {} 份", self.config.auto_backup_keep) };
        let kw = self.ui_text_width(&keep_tip, FS_SECONDARY ) as i32;
        self.ui_font.draw_text(canvas, sw() - 56 - kw, 870, &keep_tip, FS_SECONDARY, G_MUTED_SOFT);
        for i in 0..4usize {
            let Some(p) = files.get(i) else { break };
            let ry = 906 + i as i32 * 96;
            draw_ui_card(canvas, 56, ry, sw() - 112, 86, G_BORDER, 2.0);
            let meta = fs::metadata(p).ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let ts = meta.as_ref().and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64).unwrap_or(0);
            let title = format!("{} · {}", fmt_when(ts), format_size(size));
            self.ui_draw_text(canvas, 80, ry + 16, &title, FS_BODY, G_INK);
            self.ui_font.draw_text(canvas, 80, ry + 52, "本机", FS_CAPTION, G_MUTED_SOFT);
            self.draw_button(canvas, sw() - 56 - 20 - 150, ry + 15, 150, 56, "恢复", FS_CONTROL, false);
        }
        if files.is_empty() {
            self.ui_draw_text_centered(canvas, 56, 920, sw() - 112, 120, "还没有备份，点「立即备份」生成第一份", FS_SECONDARY, G_MUTED);
        }
        // 说明卡
        let iy = 1300;
        canvas.fill_round_rect(56, iy, sw() - 112, 160, 16, 248);
        let lines = [
            "· 自动备份包含 notes.json、dict_history.json、书签与阅读历史",
            "· 开启后立即备份一次；之后仅在内容有变化时写入新文件",
            "· 恢复会覆盖当前笔记与查词记录，操作前会二次确认",
        ];
        for (i, line) in lines.iter().enumerate() {
            self.ui_font.draw_text(canvas, 84, iy + 22 + i as i32 * 40, line, FS_SECONDARY, G_MUTED);
        }
        let msg = if !self.records_backup_msg.is_empty() { self.records_backup_msg.clone() } else { self.message.clone() };
        if !msg.is_empty() {
            let m = self.ui_fit_text(&msg, FS_SECONDARY, sw() - 200);
            let mw = self.ui_text_width(&m, FS_SECONDARY ) as i32;
            self.ui_font.draw_text(canvas, (sw() - mw) / 2, 1484, &m, FS_SECONDARY, if self.records_backup_ok { G_INK2 } else { G_MUTED });
        }
        let py = SUB_BOTTOM_Y80;
        self.draw_button(canvas, 56, py, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
        self.ui_font.draw_text(canvas, 356, py + 26, "设置修改后立即生效", FS_SECONDARY, G_MUTED);
    }

    fn draw_rec_toggle_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, sub: &str, on: bool) {
        const ROW_H: i32 = 100;
        draw_ui_card(canvas, 56, y, sw() - 112, ROW_H, G_BORDER, 2.0);
        let lb_l = self.ui_line_box(FS_BODY);
        let lb_s = self.ui_line_box(FS_SECONDARY);
        let gap = 2;
        let total = lb_l.height + gap + lb_s.height;
        let top = y + ((ROW_H - total) / 2).max(4);
        self.ui_draw_text_baseline(canvas, 84, top + lb_l.ascent, label, FS_BODY, G_INK);
        let sub_fit = self.ui_fit_text(sub, FS_SECONDARY, sw() - 56 - 28 - 120);
        self.ui_draw_text_baseline(canvas, 84, top + lb_l.height + gap + lb_s.ascent, &sub_fit, FS_SECONDARY, G_MUTED_SOFT);
        self.draw_toggle_switch(canvas, sw() - 56 - 28 - 92, y + (ROW_H - 48) / 2, on);
    }

    fn draw_rec_small_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, on: bool) {
        if on {
            canvas.fill_round_rect(x, y, w, h, 12, 0);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, 12, 255);
            canvas.stroke_round_rect(x, y, w, h, 12, 2.0, G_BORDER);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, label, FS_CONTROL, G_INK2);
        }
    }

    pub(super) fn tap_records_backup(&mut self, x: i32, y: i32) {
        let py = SUB_BOTTOM_Y80;
        if y >= py && y < py + BOTTOM_ROW_H && x >= 56 && x < 316 {
            self.screen = Screen::Records;
            self.message.clear();
            self.flash = true;
            return;
        }
        // 立即备份
        if x >= 912 && x < 1132 && y >= 154 && y < 210 {
            self.start_records_backup(true);
            return;
        }
        // 自动备份开关
        if y >= 286 && y < 386 && x >= 56 && x < sw() - 56 {
            self.config.auto_backup_records = !self.config.auto_backup_records;
            self.store.save_config(&self.config);
            let on = self.config.auto_backup_records;
            self.message = if on { "自动备份：开".to_string() } else { "自动备份：关".to_string() };
            if on && self.records_backup_rx.is_none() { self.start_records_backup(false); }
            self.flash = true;
            return;
        }
        // 备份频率
        if y >= 398 + 22 && y < 398 + 78 && x >= 644 {
            let freqs: [(&str, i32, u8); 4] = [("每次退出", 140, 0), ("每天", 120, 1), ("每 3 天", 140, 2), ("每周", 120, 3)];
            let mut fx = 644;
            for (_, w, v) in freqs {
                if x >= fx && x < fx + w {
                    self.config.auto_backup_freq = v;
                    self.store.save_config(&self.config);
                    let name = ["每次退出", "每天", "每 3 天", "每周"][v as usize];
                    self.message = format!("备份频率：{}", name);
                    self.flash = true;
                    return;
                }
                fx += w + 8;
            }
        }
        // 保留份数
        if y >= 510 + 22 && y < 510 + 78 && x >= 712 {
            let keeps: [(&str, i32, u8); 4] = [("3", 110, 3), ("5", 110, 5), ("10", 110, 10), ("全部", 130, 0)];
            let mut kx = 712;
            for (_, w, v) in keeps {
                if x >= kx && x < kx + w {
                    self.config.auto_backup_keep = v;
                    self.store.save_config(&self.config);
                    self.message = if v == 0 { "保留份数：全部".to_string() } else { format!("保留份数：{}", v) };
                    self.flash = true;
                    return;
                }
                kx += w + 8;
            }
        }
        // WebDAV 开关
        if y >= 622 && y < 722 && x >= 56 && x < sw() - 56 {
            self.config.auto_backup_webdav = !self.config.auto_backup_webdav;
            self.store.save_config(&self.config);
            self.message = if self.config.auto_backup_webdav {
                if self.webdav_configured() { "同时上传 WebDAV：开".to_string() } else { "同时上传 WebDAV：开（尚未配置账号）".to_string() }
            } else { "同时上传 WebDAV：关".to_string() };
            self.flash = true;
            return;
        }
        // 最近备份列表：恢复
        let files = self.rec_backup_files();
        for i in 0..4usize {
            let ry = 906 + i as i32 * 96;
            if y >= ry && y < ry + 86 && x >= 56 && x < sw() - 56 {
                let Some(p) = files.get(i) else { return };
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("records.zip").to_string();
                self.dialog = Some(Dialog {
                    text: format!("从备份恢复 {}？", truncate(&name, 18)),
                    detail: "将覆盖当前笔记、查词记录、书签与阅读历史".to_string(),
                    action: DialogAction::RestoreBackup(p.display().to_string()),
                });
                self.flash = true;
                return;
            }
        }
    }

    pub(super) fn start_records_backup(&mut self, manual: bool) {
        if self.records_backup_rx.is_some() {
            if manual {
                self.message = "正在备份中，请稍候…".to_string();
                self.flash = true;
            }
            return;
        }
        let webdav = if self.config.auto_backup_webdav && self.webdav_configured() {
            Some(crate::backup::WebdavUpload {
                root_url: self.webdav_root(),
                remote_name: crate::backup::webdav_records_name(&self.webdav_device()),
                account: self.config.webdav_account.clone(),
                password: self.config.webdav_password.clone(),
            })
        } else { None };
        let rx = crate::backup::spawn_records_backup(self.store.root.clone(), self.config.auto_backup_keep, webdav);
        self.records_backup_rx = Some(rx);
        self.records_backup_manual = manual;
        self.records_backup_msg.clear();
        if manual {
            self.message = "正在备份阅读记录…".to_string();
            self.flash = true;
        }
    }

    /// 主循环周期调用：按频率自动备份（仅在阅读记录数据有变化时）
    pub fn maybe_auto_backup_records(&mut self) {
        if !self.config.auto_backup_records { return; }
        let freq = self.config.auto_backup_freq.min(3);
        if freq == 0 { return; }
        if self.records_backup_rx.is_some() { return; }
        let interval: i64 = match freq { 1 => 86_400, 2 => 3 * 86_400, _ => 7 * 86_400 };
        let now = now_ts();
        if self.config.records_last_backup > 0 && now - self.config.records_last_backup < interval { return; }
        if !crate::backup::records_dirty_since(&self.store, self.config.records_last_backup) { return; }
        self.start_records_backup(false);
    }

    pub fn poll_records_backup(&mut self) {
        let Some(rx) = self.records_backup_rx.as_ref() else { return };
        let incoming = match rx.try_recv() {
            Ok(v) => Some(v),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(crate::backup::RecordsBackupResult {
                ok: false, name: String::new(), count: 0, size: 0, remote: String::new(), msg: "备份线程异常退出".to_string(),
            }),
        };
        let Some(res) = incoming else { return };
        self.records_backup_rx = None;
        let manual = self.records_backup_manual;
        self.records_backup_manual = false;
        if res.ok {
            self.config.records_last_backup = now_ts();
            self.store.save_config(&self.config);
        }
        self.records_backup_ok = res.ok;
        self.records_backup_msg = if res.ok && !res.name.is_empty() {
            format!("{} · {}（{}）", res.msg, res.name, format_size(res.size))
        } else { res.msg.clone() };
        let on_backup_screen = matches!(self.screen, Screen::Records | Screen::RecordsBackup);
        if manual || on_backup_screen {
            self.message = self.records_backup_msg.clone();
            self.flash = true;
        }
    }

    pub fn records_backup_pending(&self) -> bool { self.records_backup_rx.is_some() }

    /// 退出前执行「每次退出」频率的备份（同步完成）
    pub fn auto_backup_on_exit(&mut self) {
        if self.config.auto_backup_records && self.config.auto_backup_freq == 0 {
            if crate::backup::records_dirty_since(&self.store, self.config.records_last_backup) {
                match crate::backup::create_records_backup(&self.store, self.config.auto_backup_keep) {
                    Ok(_) => {
                        self.config.records_last_backup = now_ts();
                        self.store.save_config_now(&self.config);
                    }
                    Err(e) => eprintln!("auto backup on exit failed: {}", e),
                }
            }
        }
    }
}
