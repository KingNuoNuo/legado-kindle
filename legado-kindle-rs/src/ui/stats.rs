use super::*;
use std::collections::HashMap;

/// V2 版式专用灰度（与设计稿保持一致）
const ST_SOFT: u8 = 122;
const ST_BAR: u8 = 90;

// ======================= 本地日期 / 时间工具 =======================

fn tm_of(ts: i64) -> libc::tm {
    let secs = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm); }
    tm
}

fn ymd_of(ts: i64) -> (i32, u32, u32) {
    let tm = tm_of(ts);
    (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32)
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((if m <= 2 { y + 1 } else { y }) as i32, m as u32, d as u32)
}

fn leap_year(y: i32) -> bool { (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 }

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if leap_year(y) { 29 } else { 28 },
        _ => 30,
    }
}

fn add_day(y: i32, m: u32, d: u32, delta: i64) -> (i32, u32, u32) {
    civil_from_days(days_from_civil(y, m, d) + delta)
}

/// 周一 = 0，周日 = 6
fn weekday_mon0(y: i32, m: u32, d: u32) -> u32 {
    ((days_from_civil(y, m, d) + 3).rem_euclid(7)) as u32
}

fn iso_week(y: i32, m: u32, d: u32) -> u32 {
    let days = days_from_civil(y, m, d);
    let wd = (days + 3).rem_euclid(7); // 周一=0
    let thursday = days - wd + 3;
    let (ty, _, _) = civil_from_days(thursday);
    let jan1 = days_from_civil(ty, 1, 1);
    (((thursday - jan1) / 7) + 1) as u32
}

fn day_start_ts(y: i32, m: u32, d: u32) -> i64 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = y - 1900;
    tm.tm_mon = (m as i32) - 1;
    tm.tm_mday = d as i32;
    tm.tm_hour = 0;
    tm.tm_min = 0;
    tm.tm_sec = 0;
    tm.tm_isdst = -1;
    unsafe { libc::mktime(&mut tm) as i64 }
}

// ======================= 聚合结构 =======================

#[derive(Clone, Default)]
struct BookStat {
    book_id: String,
    title: String,
    author: String,
    chapter: usize,
    secs: u64,
    chars: u64,
}

#[derive(Clone, Default)]
struct DayStat {
    secs: u64,
    chars: u64,
    sessions: u32,
    hours: [u64; 24],
    books: HashMap<String, BookStat>,
}

fn build_days(sessions: &[ReadSession]) -> HashMap<(i32, u32, u32), DayStat> {
    let mut days: HashMap<(i32, u32, u32), DayStat> = HashMap::new();
    for s in sessions {
        let secs = (s.end - s.start).max(0) as u64;
        if secs == 0 && s.chars == 0 { continue; }
        let (y, m, d) = ymd_of(s.start);
        let day = days.entry((y, m, d)).or_default();
        day.secs += secs;
        day.chars += s.chars as u64;
        day.sessions += 1;
        if secs > 0 {
            let mut t = s.start;
            let end = s.end;
            while t < end {
                let tm = tm_of(t);
                let hour = (tm.tm_hour as usize).min(23);
                let hour_start = t - (tm.tm_min as i64 * 60 + tm.tm_sec as i64);
                let seg_end = end.min(hour_start + 3600).max(t + 1);
                day.hours[hour] += (seg_end - t) as u64;
                t = seg_end;
            }
        }
        let b = day.books.entry(s.book_id.clone()).or_insert_with(|| BookStat {
            book_id: s.book_id.clone(), title: s.book_title.clone(), author: s.author.clone(), chapter: s.chapter, secs: 0, chars: 0,
        });
        if b.title.is_empty() && !s.book_title.is_empty() { b.title = s.book_title.clone(); }
        if b.author.is_empty() && !s.author.is_empty() { b.author = s.author.clone(); }
        if s.chapter > 0 { b.chapter = s.chapter; }
        b.secs += secs;
        b.chars += s.chars as u64;
    }
    days
}

/// V2 六级灰度：0 / <30 / <60 / <90 / <120 / >=120 分钟
fn level_fill(mins: u32) -> u8 {
    if mins == 0 { 255 }
    else if mins < 30 { 238 }
    else if mins < 60 { 214 }
    else if mins < 90 { 170 }
    else if mins < 120 { 100 }
    else { 34 }
}

fn fmt_duration(secs: u64) -> String {
    let mins = ((secs as f64) / 60.0).round() as u64;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 { format!("{} 小时 {} 分", h, m) } else { format!("{} 分", m) }
}

fn fmt_words(chars: u64) -> String {
    if chars >= 1000 { format!("{:.1} 万字", chars as f64 / 10000.0) } else { format!("{} 字", chars) }
}

fn page_chars(p: &Page) -> u32 {
    let mut n = 0usize;
    for line in &p.lines {
        if image::parse_marker(line).is_some() { continue; }
        n += line.chars().filter(|c| !c.is_whitespace()).count();
    }
    n as u32
}

fn dashed_hline(canvas: &mut Canvas, x0: i32, x1: i32, y: i32, h: i32, color: u8, dash: i32, gap: i32) {
    let mut x = x0;
    while x < x1 {
        let w = dash.min(x1 - x);
        canvas.fill_rect(x, y, w, h, color);
        x += dash + gap;
    }
}

// ======================= 会话记录与结算 =======================

impl App {
    fn current_reader_meta(&self) -> Option<(String, String, String, usize, String)> {
        let r = self.reader.as_ref()?;
        let author = self.books.iter().find(|b| b.id == r.book_id).map(|b| b.author.clone()).unwrap_or_default();
        let chapter_title = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
        Some((r.book_id.clone(), r.title.clone(), author, r.chapter, chapter_title))
    }

    /// 打开正文：建立本次阅读会话的结算锚点（时间从这里开始累计）
    pub(super) fn stats_enter_book(&mut self) {
        let now = now_ts();
        if let Some((book_id, book_title, author, chapter, chapter_title)) = self.current_reader_meta() {
            self.stats.active = Some(ActiveRead { book_id, book_title, author, chapter, chapter_title, last_ts: now });
        }
    }

    /// 翻页时调用：结算墙钟时长；向前翻页同时累计当前页字符数（回翻不扣减）
    pub(super) fn stats_on_page_turn(&mut self, forward: bool) {
        let chars = if forward {
            self.reader.as_ref().and_then(|r| r.pages.get(r.page)).map(page_chars).unwrap_or(0)
        } else { 0 };
        self.stats_settle(now_ts(), chars);
    }

    /// 把「上次结算时刻 → now」的墙钟时长（单次上限 300 秒）累加进会话；跨天在 0 点拆分。
    pub(super) fn stats_settle(&mut self, now: i64, add_chars: u32) {
        let Some((book_id, book_title, author, chapter, chapter_title)) = self.current_reader_meta() else { return };
        let Some(active) = self.stats.active.as_mut() else {
            self.stats.active = Some(ActiveRead { book_id, book_title, author, chapter, chapter_title, last_ts: now });
            return;
        };
        if active.book_id != book_id {
            self.stats.active = Some(ActiveRead { book_id, book_title, author, chapter, chapter_title, last_ts: now });
            return;
        }
        let start = active.last_ts;
        let elapsed = (now - start).clamp(0, 300);
        let end = start + elapsed;
        active.last_ts = now;
        active.chapter = chapter;
        active.chapter_title = chapter_title.clone();
        active.book_title = book_title.clone();
        if !author.is_empty() { active.author = author.clone(); }
        if elapsed <= 0 && add_chars == 0 { return; }
        if end <= start {
            if add_chars > 0 {
                self.push_session(ReadSession {
                    start, end: start, book_id, book_title, author, chapter, chapter_title, chars: add_chars,
                });
            }
        } else {
            let mut seg_start = start;
            let mut seg_chars = add_chars;
            while seg_start < end {
                let (y, m, d) = ymd_of(seg_start);
                let (ny, nm, nd) = add_day(y, m, d, 1);
                let next_day = day_start_ts(ny, nm, nd).max(seg_start + 1);
                let seg_end = end.min(next_day);
                let last_seg = seg_end >= end;
                let chars = if last_seg { seg_chars } else { 0 };
                self.push_session(ReadSession {
                    start: seg_start, end: seg_end, book_id: book_id.clone(), book_title: book_title.clone(),
                    author: author.clone(), chapter, chapter_title: chapter_title.clone(), chars,
                });
                seg_start = seg_end;
                seg_chars = 0;
            }
        }
        self.stats_save_if_due();
    }

    /// 同一本书 + 相邻结算间隔 < 5 分钟 + 同一天：合并为同一会话；否则追加新会话
    fn push_session(&mut self, s: ReadSession) {
        if let Some(last) = self.read_sessions.last_mut() {
            let gap = s.start - last.end;
            let same_day = ymd_of(last.start) == ymd_of(s.start);
            if last.book_id == s.book_id && same_day && gap >= 0 && gap < 300 {
                last.end = last.end.max(s.end);
                last.chars = last.chars.saturating_add(s.chars);
                last.chapter = s.chapter;
                last.chapter_title = s.chapter_title;
                if !s.book_title.is_empty() { last.book_title = s.book_title; }
                if !s.author.is_empty() { last.author = s.author; }
                self.stats.dirty = true;
                return;
            }
        }
        self.read_sessions.push(s);
        self.stats.dirty = true;
    }

    fn stats_save(&mut self) {
        if !self.stats.dirty { return; }
        self.store.save_read_sessions(&self.read_sessions);
        self.stats.dirty = false;
        self.stats.last_save = now_ts();
    }

    fn stats_save_if_due(&mut self) {
        let now = now_ts();
        if self.stats.dirty && now - self.stats.last_save >= 60 { self.stats_save(); }
    }

    /// 结算当前会话并落盘（休眠 / 退出）
    pub(super) fn stats_flush(&mut self) {
        self.stats_settle(now_ts(), 0);
        self.stats_save();
    }

    /// 结束当前阅读会话（返回书架）
    pub(super) fn stats_end_session(&mut self) {
        self.stats_flush();
        self.stats.active = None;
    }

    // ======================= 统计页打开与交互 =======================

    pub(super) fn open_stats_screen(&mut self) {
        self.stats_flush();
        let (y, m, d) = ymd_of(now_ts());
        self.stats.year = y;
        self.stats.month = m;
        self.stats.day = d;
        self.message.clear();
        self.screen = Screen::Stats;
        self.flash = true;
    }

    fn stats_years(&self) -> Vec<i32> {
        let (ty, _, _) = ymd_of(now_ts());
        let mut ys: Vec<i32> = self.read_sessions.iter().map(|s| ymd_of(s.start).0).collect();
        ys.push(ty);
        if self.stats.year > 0 { ys.push(self.stats.year); }
        ys.sort_unstable();
        ys.dedup();
        ys
    }

    fn stats_year_step(&mut self, dir: i32) {
        let ys = self.stats_years();
        let (ty, _, _) = ymd_of(now_ts());
        let cur = if self.stats.year > 0 { self.stats.year } else { ty };
        let Some(pos) = ys.iter().position(|&y| y == cur) else { return };
        let next = pos as i32 + dir;
        if next < 0 || next as usize >= ys.len() { return; }
        let y = ys[next as usize];
        self.stats.year = y;
        self.stats.month = self.stats.month.clamp(1, 12);
        self.stats.day = self.stats.day.min(days_in_month(y, self.stats.month)).max(1);
        self.flash = true;
    }

    /// 按月切换：自动跨年，日期收敛到目标月合法范围
    pub(super) fn stats_step_month(&mut self, delta: i32) {
        let (ty, tm, td) = ymd_of(now_ts());
        let year = if self.stats.year > 0 { self.stats.year } else { ty };
        let month = if self.stats.month == 0 { tm } else { self.stats.month.clamp(1, 12) };
        let day = if self.stats.day == 0 { td } else { self.stats.day };
        let total = year * 12 + (month as i32 - 1) + delta;
        let ny = total.div_euclid(12);
        let nm = (total.rem_euclid(12) + 1) as u32;
        self.stats.year = ny;
        self.stats.month = nm;
        self.stats.day = day.min(days_in_month(ny, nm)).max(1);
        self.flash = true;
    }

    pub(super) fn stats_step_day(&mut self, delta: i64) {
        let (ty, _, _) = ymd_of(now_ts());
        let year = if self.stats.year > 0 { self.stats.year } else { ty };
        let month = self.stats.month.clamp(1, 12);
        let day = self.stats.day.clamp(1, days_in_month(year, month));
        let (ny, nm, nd) = add_day(year, month, day, delta);
        self.stats.year = ny;
        self.stats.month = nm;
        self.stats.day = nd.min(days_in_month(ny, nm)).max(1);
        self.flash = true;
    }

    pub(super) fn tap_stats(&mut self, x: i32, y: i32) {
        let (today_y, _, _) = ymd_of(now_ts());
        let year = if self.stats.year > 0 { self.stats.year } else { today_y };
        let month = self.stats.month.clamp(1, 12);
        let day = self.stats.day.clamp(1, days_in_month(year, month));

        if self.stats.view == 0 {
            // 顶栏返回
            if x >= 30 && x < 104 && y >= 18 && y < 102 {
                self.screen = self.stats_back;
                self.flash = true;
                return;
            }
            // 年份切换
            if y >= 32 && y < 92 {
                if x >= 926 && x < 990 { self.stats_year_step(-1); return; }
                if x >= 1160 && x < 1224 { self.stats_year_step(1); return; }
            }
            // 月度节奏：时长 / 字数
            if y >= 326 && y < 392 && x >= 992 && x <= 1224 {
                let m = if x < 1108 { 0u8 } else { 1u8 };
                if self.stats.metric != m { self.stats.metric = m; self.flash = true; }
                return;
            }
            // 月度柱：点月份切换（日历联动到该月）
            if y >= 420 && y < 736 && x >= 48 && x < 48 + 12 * 98 {
                let m = (((x - 48) / 98) as u32 + 1).clamp(1, 12);
                if m != month {
                    self.stats.month = m;
                    self.stats.day = day.min(days_in_month(year, m)).max(1);
                    self.flash = true;
                }
                return;
            }
            // 日历格：选中日期并进入当日明细
            let first = weekday_mon0(year, month, 1);
            let ndays = days_in_month(year, month);
            let rows = ((first + ndays + 6) / 7) as i32;
            let (cell_h, gap_y) = if rows >= 6 { (76i32, 8i32) } else { (88i32, 12i32) };
            let cal_h = rows * cell_h + (rows - 1) * gap_y;
            if x >= 48 && x < 48 + 7 * 108 - 12 && y >= 882 && y < 882 + cal_h {
                let col = ((x - 48) / 108) as u32;
                let row = ((y - 882) / (cell_h + gap_y)) as u32;
                let idx = row * 7 + col;
                if idx >= first {
                    let d = idx - first + 1;
                    if d <= ndays {
                        self.stats.day = d;
                        self.stats.view = 1;
                        self.flash = true;
                    }
                }
                return;
            }
            // 查看 N 日详情
            if x >= 844 && x <= 1224 && y >= 1286 && y <= 1382 {
                self.stats.view = 1;
                self.flash = true;
                return;
            }
            // 底栏返回
            if x >= 48 && x <= 236 && y >= 1560 && y <= 1640 {
                self.screen = self.stats_back;
                self.flash = true;
                return;
            }
            return;
        }

        // ---------- 当日明细 ----------
        if (x >= 30 && x < 104 && y >= 18 && y < 102) || (x >= 1044 && x <= 1224 && y >= 1560 && y <= 1644) {
            self.stats.view = 0;
            self.flash = true;
            return;
        }
        if y >= 1560 && y <= 1644 {
            if x >= 48 && x <= 348 { self.stats_step_day(-1); return; }
            if x >= 364 && x <= 664 { self.stats_step_day(1); return; }
        }
        // 当日书目：点击打开该书并定位到当日章节
        if x >= 48 && x <= 1224 && y >= 972 && y < 972 + 3 * 146 {
            let row = ((y - 972) / 146) as usize;
            let days = build_days(&self.read_sessions);
            if let Some(ds) = days.get(&(year, month, day)) {
                let mut books: Vec<BookStat> = ds.books.values().cloned().collect();
                books.sort_by(|a, b| b.secs.cmp(&a.secs).then_with(|| a.title.cmp(&b.title)));
                if let Some(b) = books.get(row) {
                    if let Some(book) = self.books.iter().find(|x| x.id == b.book_id).cloned() {
                        self.stats_end_session();
                        let chapter = b.chapter.min(book.chapter_count.saturating_sub(1));
                        let pct = ((chapter as f32 / book.chapter_count.max(1) as f32) * 100.0).floor().clamp(0.0, 99.0) as u8;
                        if let Some(updated) = self.store.update_progress(&book.id, ReadingProgress { chapter, char_offset: 0, percent: pct }) {
                            if let Some(x) = self.books.iter_mut().find(|x| x.id == updated.id) { *x = updated; }
                        }
                        self.open_book(&b.book_id);
                        return;
                    }
                }
            }
            return;
        }
    }

    // ======================= 统计页绘制辅助 =======================

    fn st_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8) -> i32 {
        if s.is_empty() { return 0; }
        if self.ui_font.supports_all(s) {
            self.ui_font.draw_text(canvas, x, y, s, size, color);
            self.ui_font.text_width(s, size) as i32
        } else {
            self.font.draw_text(canvas, x, y, s, size, color);
            self.font.text_width(s, size) as i32
        }
    }

    fn st_width(&mut self, s: &str, size: u32) -> i32 {
        if s.is_empty() { return 0; }
        if self.ui_font.supports_all(s) {
            self.ui_font.text_width(s, size) as i32
        } else {
            self.font.text_width(s, size) as i32
        }
    }

    fn st_center(&mut self, canvas: &mut Canvas, cx: i32, y: i32, s: &str, size: u32, color: u8) {
        let w = self.st_width(s, size);
        self.st_text(canvas, cx - w / 2, y, s, size, color);
    }

    fn st_right(&mut self, canvas: &mut Canvas, x_right: i32, y: i32, s: &str, size: u32, color: u8) {
        let w = self.st_width(s, size);
        self.st_text(canvas, x_right - w, y, s, size, color);
    }


    fn st_fit(&mut self, s: &str, size: u32, max_w: i32) -> String {
        if max_w <= 0 { return String::new(); }
        if self.st_width(s, size) <= max_w { return s.to_string(); }
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            n -= 1;
            let mut t: String = chars[..n].iter().collect();
            t.push('…');
            if n == 0 || self.st_width(&t, size) <= max_w { return t; }
        }
        String::new()
    }

    fn ensure_serif(&mut self) {
        if self.stats_serif.is_some() { return; }
        let p = "/usr/java/lib/fonts/STSongMedium.ttf";
        if std::path::Path::new(p).is_file() {
            if let Ok(mut f) = FontCtx::load(p) {
                // 统计页版式固定：衬线字体始终按标准尺寸渲染，不随字号档位缩放，但不低于最小字号标准
                f.scale = 1.0;
                f.min_eff_px = crate::draw::MIN_UI_EFF_PX;
                f.eff_boost_px = 0;
                self.stats_serif = Some(f);
            }
        }
    }

    fn st_serif(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8) -> i32 {
        if s.is_empty() { return 0; }
        self.ensure_serif();
        if self.stats_serif.is_some() {
            let f = self.stats_serif.as_mut().unwrap();
            f.draw_text(canvas, x, y, s, size, color);
            f.text_width(s, size) as i32
        } else {
            self.st_text(canvas, x, y, s, size, color)
        }
    }

    fn st_serif_width(&mut self, s: &str, size: u32) -> i32 {
        if s.is_empty() { return 0; }
        self.ensure_serif();
        if let Some(f) = self.stats_serif.as_mut() {
            f.text_width(s, size) as i32
        } else {
            self.st_width(s, size)
        }
    }

    /// 在矩形内按字形墨迹做水平+垂直居中（按钮/胶囊文字用）
    fn st_box_centered(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, s: &str, size: u32, color: u8) {
        if s.is_empty() { return; }
        if self.ui_font.supports_all(s) {
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, s, size, color);
        } else {
            self.font.draw_text_box_centered(canvas, x, y, w, h, s, size, color);
        }
    }

    fn st_button(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32) {
        canvas.fill_round_rect(x, y, w, h, 14, 255);
        canvas.stroke_round_rect(x, y, w, h, 14, 2.0, G_BORDER);
        self.st_box_centered(canvas, x, y, w, h, label, size, G_INK);
    }

    /// 可爱风在读版式三列小卡所需数据：(今日阅读秒数, 连续阅读天数, 本周阅读天数, 本周阅读秒数, 累计阅读天数)
    pub(super) fn shelf_reading_stats(&self) -> (u64, u32, u32, u64, u32) {
        let now = now_ts();
        let (ty, tm, td) = ymd_of(now);
        let days = build_days(&self.read_sessions);
        let today_secs = days.get(&(ty, tm, td)).map(|d| d.secs).unwrap_or(0);
        let mut streak = 0u32;
        let (mut cy, mut cm, mut cd) = (ty, tm, td);
        let has_today = days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false);
        if !has_today {
            let (py, pm, pd) = add_day(cy, cm, cd, -1);
            cy = py; cm = pm; cd = pd;
        }
        for _ in 0..(366 * 5) {
            if days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false) {
                streak += 1;
                let (py, pm, pd) = add_day(cy, cm, cd, -1);
                cy = py; cm = pm; cd = pd;
            } else { break; }
        }
        // 本周（周一为起点）有阅读记录的天数与阅读秒数
        let wd = weekday_mon0(ty, tm, td) as i64;
        let mut week_days = 0u32;
        let mut week_secs = 0u64;
        for k in 0..7i64 {
            let (py, pm, pd) = add_day(ty, tm, td, k - wd);
            if let Some(d) = days.get(&(py, pm, pd)) {
                if d.secs > 0 { week_days += 1; }
                week_secs += d.secs;
            }
        }
        let total_days = days.values().filter(|d| d.secs > 0).count() as u32;
        (today_secs, streak, week_days, week_secs, total_days)
    }

    // ======================= 统计页渲染 =======================

    pub(super) fn render_stats(&mut self, canvas: &mut Canvas) {
        // 统计页版式固定（绝对坐标设计稿），不随界面字号档位缩放：
        // 渲染期间临时把 UI/正文/衬线字体恢复为标准比例，并保持全局最小字号下限（30px）
        let (saved_ui_scale, saved_ui_min, saved_ui_boost) = (self.ui_font.scale, self.ui_font.min_eff_px, self.ui_font.eff_boost_px);
        let (saved_font_scale, saved_font_min, saved_font_boost) = (self.font.scale, self.font.min_eff_px, self.font.eff_boost_px);
        let saved_serif = self.stats_serif.as_ref().map(|f| (f.scale, f.min_eff_px, f.eff_boost_px));
        let floor = crate::draw::MIN_UI_EFF_PX;
        self.ui_font.scale = 1.0; self.ui_font.min_eff_px = floor; self.ui_font.eff_boost_px = 0;
        self.font.scale = 1.0; self.font.min_eff_px = floor; self.font.eff_boost_px = 0;
        if let Some(f) = self.stats_serif.as_mut() { f.scale = 1.0; f.min_eff_px = floor; f.eff_boost_px = 0; }
        let days = build_days(&self.read_sessions);
        let (today_y, today_m, today_d) = ymd_of(now_ts());
        let year = if self.stats.year > 0 { self.stats.year } else { today_y };
        let month = self.stats.month.clamp(1, 12);
        let day = self.stats.day.clamp(1, days_in_month(year, month));

        // ---------- 年 / 月聚合 ----------
        let mut year_secs = 0u64;
        let mut year_chars = 0u64;
        let mut year_days = 0u32;
        let mut months_secs = [0u64; 12];
        let mut months_chars = [0u64; 12];
        for (&(y, m, _), ds) in days.iter() {
            if y == year {
                year_secs += ds.secs;
                year_chars += ds.chars;
                if ds.secs > 0 { year_days += 1; }
                let mi = (m.saturating_sub(1) as usize).min(11);
                months_secs[mi] += ds.secs;
                months_chars[mi] += ds.chars;
            }
        }
        // 连续阅读：截至选中日连续有记录的天数；今天还没读时从昨天往前数
        let mut streak = 0u32;
        {
            let (mut cy, mut cm, mut cd) = (year, month, day);
            let has_today = days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false);
            if !has_today && cy == today_y && cm == today_m && cd == today_d {
                let (py, pm, pd) = add_day(cy, cm, cd, -1);
                cy = py; cm = pm; cd = pd;
            }
            for _ in 0..(366 * 5) {
                if days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false) {
                    streak += 1;
                    let (py, pm, pd) = add_day(cy, cm, cd, -1);
                    cy = py; cm = pm; cd = pd;
                } else { break; }
            }
        }
        let year_mins = year_secs / 60;
        let speed = if year_mins > 0 { year_chars / year_mins } else { 0 };
        let daily_words = if year_days > 0 { year_chars / year_days as u64 } else { 0 };

        let month_secs = months_secs[(month - 1) as usize];
        let month_chars = months_chars[(month - 1) as usize];
        let mut month_read_days = 0u32;
        let mut best_day: Option<(u32, u64)> = None;
        let mut best_words: Option<(u32, u64)> = None;
        let mut month_books: HashMap<String, (String, u64)> = HashMap::new();
        for (&(y, m, d), ds) in days.iter() {
            if y != year || m != month { continue; }
            if ds.secs > 0 {
                month_read_days += 1;
                if best_day.map(|(_, s)| ds.secs > s).unwrap_or(true) { best_day = Some((d, ds.secs)); }
            }
            if ds.chars > 0 && best_words.map(|(_, c)| ds.chars > c).unwrap_or(true) { best_words = Some((d, ds.chars)); }
            for (bid, b) in ds.books.iter() {
                let e = month_books.entry(bid.clone()).or_insert_with(|| (b.title.clone(), 0));
                e.1 += b.secs;
                if e.0.is_empty() && !b.title.is_empty() { e.0 = b.title.clone(); }
            }
        }
        let mut top_book: Option<(String, u64)> = None;
        for (_, (t, s)) in month_books.iter() {
            if *s > 0 && top_book.as_ref().map(|(_, bs)| *s > *bs).unwrap_or(true) {
                top_book = Some((t.clone(), *s));
            }
        }

        let day_stat = days.get(&(year, month, day));
        let day_secs = day_stat.map(|d| d.secs).unwrap_or(0);
        let day_chars = day_stat.map(|d| d.chars).unwrap_or(0);
        let day_sessions = day_stat.map(|d| d.sessions).unwrap_or(0);
        let mut day_books: Vec<BookStat> = day_stat.map(|d| d.books.values().cloned().collect()).unwrap_or_default();
        day_books.sort_by(|a, b| b.secs.cmp(&a.secs).then_with(|| a.title.cmp(&b.title)));
        let day_hours: [u64; 24] = day_stat.map(|d| d.hours).unwrap_or([0; 24]);

        let week = iso_week(year, month, day);
        let wd_names = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
        let dow = weekday_mon0(year, month, day) as usize;

        // ================= V2：年度总览 / 当日明细 =================
        let screen_w = SCREEN_W as i32;
        draw_icon(canvas, Icon::ChevronLeft, 48, 34, 38, G_INK);
        self.st_text(canvas, 106, 26, "阅读统计", 48, G_INK);

        if self.stats.view == 0 {
            // ---------- 页头：年份切换 ----------
            let ys = year.to_string();
            let yw = self.st_serif_width(&ys, 52);
            self.st_serif(canvas, 1075 - yw / 2, 28, &ys, 52, G_INK);
            for (bx, icon) in [(926i32, Icon::ChevronLeft), (1160i32, Icon::ChevronRight)] {
                canvas.fill_round_rect(bx, 32, 64, 60, 14, 255);
                canvas.stroke_round_rect(bx, 32, 64, 60, 14, 2.0, G_BORDER_SOFT);
                draw_icon(canvas, icon, bx + 16, 32 + 14, 32, G_INK);
            }
            canvas.fill_rect(0, 110, screen_w, 3, G_BORDER_SOFT);

            // ---------- 年度三指标 ----------
            canvas.fill_rect(420, 142, 1, 162, G_SUNK);
            canvas.fill_rect(812, 142, 1, 162, G_SUNK);
            let kpis = [
                (48i32, 360i32, "阅读时长", fmt_duration(year_secs), format!("阅读日 {} 天", year_days)),
                (440, 360, "阅读字数", fmt_words(year_chars), format!("日均 {}", fmt_words(daily_words))),
                (832, 380, "阅读速度", format!("{} 字/分", speed), format!("连续阅读 {} 天", streak)),
            ];
            for (x, maxw, label, val, sub) in kpis.iter() {
                self.st_text(canvas, *x, 142, label, 32, G_MUTED);
                let v = self.st_fit(val, 52, *maxw);
                self.st_text(canvas, *x, 190, &v, 52, G_INK);
                let s = self.st_fit(sub, 32, *maxw);
                self.st_text(canvas, *x, 261, &s, 32, ST_SOFT);
            }
            canvas.fill_rect(48, 316, 1224 - 48, 1, G_SUNK);

            // ---------- 月度节奏（单指标柱图 + 时长/字数切换） ----------
            self.st_text(canvas, 48, 338, "月度节奏", 34, G_INK);
            canvas.fill_round_rect(992, 326, 232, 62, 31, 255);
            canvas.stroke_round_rect(992, 326, 232, 62, 31, 2.0, G_BORDER_SOFT);
            if self.stats.metric == 0 {
                canvas.fill_round_rect(996, 330, 110, 54, 27, G_INK);
            } else {
                canvas.fill_round_rect(1110, 330, 110, 54, 27, G_INK);
            }
            self.st_box_centered(canvas, 996, 330, 110, 54, "时长", 32, if self.stats.metric == 0 { 255 } else { G_MUTED });
            self.st_box_centered(canvas, 1110, 330, 110, 54, "字数", 32, if self.stats.metric == 1 { 255 } else { G_MUTED });
            let avg_label = if self.stats.metric == 0 {
                format!("月均 {}", fmt_duration(year_secs / 12))
            } else {
                format!("月均 {}", fmt_words(year_chars / 12))
            };
            self.st_right(canvas, 1224, 398, &avg_label, 32, G_MUTED);

            let base_y = 656i32;
            let max_h = 176i32;
            let vals: Vec<u64> = if self.stats.metric == 0 { months_secs.to_vec() } else { months_chars.to_vec() };
            let mx = vals.iter().copied().max().unwrap_or(0);
            if mx > 0 {
                let sum: u64 = vals.iter().sum();
                let avg_y = base_y - ((sum as f64 / 12.0) / mx as f64 * max_h as f64).round() as i32;
                if avg_y > base_y - max_h && avg_y < base_y {
                    dashed_hline(canvas, 48, 1224, avg_y, 2, G_BORDER_SOFT, 10, 8);
                }
            }
            for i in 0..12usize {
                let cx = 48 + i as i32 * 98 + 49;
                let selected = (i as u32 + 1) == month;
                if mx > 0 && vals[i] > 0 {
                    let h = ((vals[i] as f64 / mx as f64 * max_h as f64).round() as i32).clamp(4, max_h);
                    canvas.fill_rect(cx - 18, base_y - h, 36, h, if selected { G_INK } else { ST_BAR });
                }
                self.st_center(canvas, cx, 668, &(i + 1).to_string(), 32, if selected { G_INK } else { G_MUTED });
                if selected { canvas.fill_rect(cx - 20, 710, 40, 3, G_INK); }
            }
            canvas.fill_rect(48, base_y, 1224 - 48, 2, G_BORDER);
            if mx == 0 {
                self.st_center(canvas, 636, 556, "今年暂无阅读记录", 32, G_MUTED);
            }
            canvas.fill_rect(48, 736, 1224 - 48, 1, G_SUNK);

            // ---------- 左栏：月历热力图 ----------
            let ms = month.to_string();
            let mw = self.st_serif(canvas, 48, 752, &ms, 64, G_INK);
            let m_after = (48 + mw + 10).max(132);
            self.st_text(canvas, m_after, 780, "月", 36, G_INK);
            let sum = format!("{} 天 · {} · {}", month_read_days, fmt_duration(month_secs), fmt_words(month_chars));
            let sum_max = (800 - (m_after + 36 + 16)).max(200);
            let sum = self.st_fit(&sum, 32, sum_max);
            self.st_right(canvas, 800, 784, &sum, 32, G_MUTED);

            for (c, wd) in ["一", "二", "三", "四", "五", "六", "日"].iter().enumerate() {
                self.st_center(canvas, 48 + c as i32 * 108 + 48, 834, wd, 32, G_MUTED);
            }
            let first = weekday_mon0(year, month, 1);
            let ndays = days_in_month(year, month);
            let rows = ((first + ndays + 6) / 7) as i32;
            let (cell_h, gap_y) = if rows >= 6 { (76i32, 8i32) } else { (88i32, 12i32) };
            let is_current_month = year == today_y && month == today_m;
            for d in 1..=ndays {
                let idx = first + d - 1;
                let col = (idx % 7) as i32;
                let row = (idx / 7) as i32;
                let x = 48 + col * 108;
                let y = 882 + row * (cell_h + gap_y);
                let mins = ((days.get(&(year, month, d)).map(|s| s.secs).unwrap_or(0) as f64) / 60.0).round() as u32;
                let future = is_current_month && d > today_d;
                let tc;
                if mins == 0 {
                    let (oc, c) = if future { (232u8, G_BORDER_SOFT) } else { (G_SUNK, G_MUTED) };
                    canvas.fill_round_rect(x, y, 96, cell_h, 12, 255);
                    canvas.stroke_round_rect(x, y, 96, cell_h, 12, 2.0, oc);
                    tc = c;
                } else {
                    let fill = level_fill(mins);
                    canvas.fill_round_rect(x, y, 96, cell_h, 12, fill);
                    tc = if fill <= 102 { 255 } else { G_INK };
                }
                let ty = y + if cell_h <= 76 { 8 } else { 12 };
                self.st_serif(canvas, x + 14, ty, &d.to_string(), 32, tc);
                if d == day {
                    canvas.stroke_round_rect(x - 5, y - 5, 96 + 10, cell_h + 10, 16, 4.0, G_INK);
                }
            }

            // 图例 + 提示
            self.st_text(canvas, 48, 1394, "少", 32, G_MUTED);
            let levels = [255u8, 238, 214, 170, 100, 34];
            for (i, f) in levels.iter().enumerate() {
                let lx = 96 + i as i32 * 38;
                if *f == 255 {
                    canvas.fill_round_rect(lx, 1399, 28, 28, 6, 255);
                    canvas.stroke_round_rect(lx, 1399, 28, 28, 6, 2.0, G_SUNK);
                } else {
                    canvas.fill_round_rect(lx, 1399, 28, 28, 6, *f);
                }
            }
            self.st_text(canvas, 96 + 6 * 38 + 4, 1394, "多", 32, G_MUTED);
            self.st_right(canvas, 800, 1394, "点日期查看当日详情", 32, ST_SOFT);

            // ---------- 右栏：本月之最 ----------
            let rx = 844i32;
            self.st_text(canvas, rx, 752, "本月之最", 34, G_INK);
            let hl1_val = best_day.map(|(_, s)| fmt_duration(s)).unwrap_or_else(|| "—".to_string());
            let hl1_meta = best_day.map(|(d, _)| {
                let sess = days.get(&(year, month, d)).map(|x| x.sessions).unwrap_or(0);
                if sess > 0 { format!("{} 月 {} 日 · {} 次阅读", month, d, sess) } else { format!("{} 月 {} 日", month, d) }
            }).unwrap_or_else(|| "本月暂无记录".to_string());
            let hl2_val = best_words.map(|(_, c)| fmt_words(c)).unwrap_or_else(|| "—".to_string());
            let hl2_meta = best_words.map(|(d, _)| format!("{} 月 {} 日", month, d)).unwrap_or_else(|| "本月暂无记录".to_string());
            let hl3_val = top_book.as_ref().map(|(t, _)| {
                let t = clean_book_title(t);
                if t.trim().is_empty() { "未知书籍".to_string() } else { t }
            }).unwrap_or_else(|| "—".to_string());
            let hl3_meta = top_book.as_ref().map(|(t, s)| {
                let author = self.books.iter()
                    .find(|b| b.title == *t || clean_book_title(&b.title) == clean_book_title(t))
                    .map(|b| clean_book_author(&b.author)).unwrap_or_default();
                if author.is_empty() || author == "未知作者" {
                    fmt_duration(*s)
                } else {
                    format!("{} · {}", fmt_duration(*s), author)
                }
            }).unwrap_or_else(|| "本月暂无记录".to_string());
            let items = [
                ("最长一日", hl1_val, hl1_meta),
                ("最多字数", hl2_val, hl2_meta),
                ("最常读", hl3_val, hl3_meta),
            ];
            let mut hy = 812i32;
            for (i, (label, val, meta)) in items.iter().enumerate() {
                self.st_text(canvas, rx, hy, label, 32, G_MUTED);
                let v = self.st_fit(val, 40, 380);
                self.st_text(canvas, rx, hy + 48, &v, 40, G_INK);
                let m = self.st_fit(meta, 32, 380);
                self.st_text(canvas, rx, hy + 105, &m, 32, ST_SOFT);
                if i < 2 { canvas.fill_rect(rx, hy + 153, 1224 - rx, 1, G_SUNK); }
                hy += 163;
            }
            let btn_label = format!("查看 {} 日详情 ›", day);
            self.st_button(canvas, 844, 1292, 380, 84, &btn_label, 32);

            // ---------- 总览底栏 ----------
            canvas.fill_rect(0, 1516, screen_w, 1, G_SUNK);
            self.st_button(canvas, 48, 1560, 188, 80, "返回", 32);
            let foot = format!("{} · 共 {} 个阅读日", year, year_days);
            self.st_right(canvas, 1224, 1580, &foot, 32, G_MUTED);
        } else {
            // ================= 当日明细 =================
            let info = format!("{} · 第 {} 周", year, week);
            self.st_right(canvas, 1224, 36, &info, 32, ST_SOFT);
            canvas.fill_rect(0, 110, screen_w, 3, G_BORDER_SOFT);

            // 日期主视觉
            let dw = self.st_serif(canvas, 48, 128, &day.to_string(), 110, G_INK);
            let side_x = (48 + dw + 28).max(238);
            self.st_text(canvas, side_x, 148, &format!("{} 月 · {}", month, wd_names[dow]), 40, G_INK);
            self.st_text(canvas, side_x, 208, &format!("{} 年 · 第 {} 周", year, week), 32, G_MUTED);
            if year == today_y && month == today_m && day == today_d {
                self.st_right(canvas, 1224, 166, "今天", 32, G_MUTED);
            }
            canvas.fill_rect(48, 304, 1224 - 48, 1, G_SUNK);

            // 当日两指标
            canvas.fill_rect(636, 336, 1, 166, G_SUNK);
            self.st_text(canvas, 48, 336, "阅读时长", 32, G_MUTED);
            let d_dur = self.st_fit(&fmt_duration(day_secs), 60, 570);
            self.st_text(canvas, 48, 384, &d_dur, 60, G_INK);
            self.st_text(canvas, 48, 464, &format!("{} 次阅读", day_sessions), 32, ST_SOFT);
            self.st_text(canvas, 672, 336, "阅读字数", 32, G_MUTED);
            let d_words = self.st_fit(&fmt_words(day_chars), 60, 552);
            self.st_text(canvas, 672, 384, &d_words, 60, G_INK);
            let day_mins = day_secs / 60;
            let d_speed = if day_mins > 0 { day_chars / day_mins } else { 0 };
            self.st_text(canvas, 672, 464, &format!("约 {} 字/分", d_speed), 32, ST_SOFT);
            canvas.fill_rect(48, 548, 1224 - 48, 1, G_SUNK);

            // 时段分布
            self.st_text(canvas, 48, 586, "时段分布", 34, G_INK);
            self.st_right(canvas, 1224, 588, "0-24 时", 32, G_MUTED);
            let hr_base = 812i32;
            let hr_max = 150i32;
            let peak = day_hours.iter().enumerate().max_by_key(|(_, v)| **v).filter(|(_, v)| **v > 0).map(|(i, _)| i);
            for h in 0..24usize {
                let cx = 48 + h as i32 * 49 + 24;
                if day_hours[h] > 0 {
                    let mins = day_hours[h] as f64 / 60.0;
                    let hh = ((mins / 40.0) * hr_max as f64).round() as i32;
                    let hh = hh.clamp(6, hr_max);
                    canvas.fill_rect(cx - 12, hr_base - hh, 24, hh, if Some(h) == peak { G_INK } else { ST_BAR });
                } else {
                    canvas.fill_rect(cx - 12, hr_base - 4, 24, 4, G_SURFACE_ALT);
                }
            }
            canvas.fill_rect(48, hr_base, 1224 - 48, 2, G_BORDER);
            for h in [0i32, 6, 12, 18] {
                self.st_center(canvas, 48 + h * 49 + 24, 826, &h.to_string(), 32, ST_SOFT);
            }
            self.st_right(canvas, 1224, 826, "24", 32, ST_SOFT);
            canvas.fill_rect(48, 872, 1224 - 48, 1, G_SUNK);

            // 当日书目
            self.st_text(canvas, 48, 908, "当日书目", 34, G_INK);
            self.st_right(canvas, 1224, 910, "按阅读时长", 32, ST_SOFT);
            if day_books.is_empty() {
                self.st_text(canvas, 48, 1000, "当日暂无阅读记录", 32, G_MUTED);
            }
            let day_total_secs = day_secs.max(1);
            for i in 0..day_books.len().min(3) {
                let ry = 972 + i as i32 * 146;
                let b = &day_books[i];
                let right = format!("{} · {}", fmt_duration(b.secs), fmt_words(b.chars));
                let rw = self.st_width(&right, 34);
                let limit = 1224 - rw - 24;
                let author = clean_book_author(&b.author);
                let has_author = author != "未知作者" || !b.author.trim().is_empty();
                let title = clean_book_title(&b.title);
                let author_max = if has_author { 260.min(self.st_width(&author, 32)) } else { 0 };
                let tmax = (limit - 48 - if has_author { 18 + author_max } else { 0 }).max(160);
                let t_show = self.st_fit(&title, 36, tmax);
                let tw = self.st_text(canvas, 48, ry, &t_show, 36, G_INK);
                if has_author {
                    let aw = limit - (48 + tw + 18);
                    if aw > 0 {
                        let a_show = self.st_fit(&author, 32, aw);
                        if !a_show.is_empty() {
                            self.st_text(canvas, 48 + tw + 18, ry + 4, &a_show, 32, ST_SOFT);
                        }
                    }
                }
                self.st_right(canvas, 1224, ry + 2, &right, 34, G_INK2);
                canvas.fill_round_rect(48, ry + 70, 1176, 8, 4, G_SUNK);
                let bw = ((1176.0 * b.secs as f64 / day_total_secs as f64).round() as i32).clamp(8, 1176);
                canvas.fill_round_rect(48, ry + 70, bw, 8, 4, ST_BAR);
                if i < 2 { canvas.fill_rect(48, ry + 112, 1224 - 48, 1, G_SUNK); }
            }

            // 连续阅读
            self.st_text(canvas, 48, 1420, "连续阅读", 32, G_MUTED);
            self.st_text(canvas, 186, 1404, &format!("{} 天", streak), 48, G_INK);
            let (mut sy, mut sm, mut sd) = (year, month, day);
            for _ in 0..13 { let (py, pm, pd) = add_day(sy, sm, sd, -1); sy = py; sm = pm; sd = pd; }
            let (mut cy, mut cm, mut cd) = (sy, sm, sd);
            let strip_x = 1224 - (14 * 28 + 13 * 10);
            for i in 0..14i32 {
                let has = days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false);
                canvas.fill_round_rect(strip_x + i * 38, 1406, 28, 28, 5, if has { G_INK2 } else { G_SURFACE_ALT });
                let (ny, nm, nd) = add_day(cy, cm, cd, 1);
                cy = ny; cm = nm; cd = nd;
            }
            self.st_right(canvas, 1224, 1450, &format!("{:02}/{:02} - {:02}/{:02}", sm, sd, month, day), 32, ST_SOFT);

            // 明细底栏
            canvas.fill_rect(0, 1516, screen_w, 1, G_SUNK);
            self.st_button(canvas, 48, 1560, 300, 84, "‹ 上一日", 32);
            self.st_button(canvas, 364, 1560, 300, 84, "下一日 ›", 32);
            self.st_center(canvas, 854, 1584, &format!("{:02}/{:02} · {}", month, day, wd_names[dow]), 32, G_MUTED);
            self.st_button(canvas, 1044, 1560, 180, 84, "返回", 32);
        }
        self.ui_font.scale = saved_ui_scale; self.ui_font.min_eff_px = saved_ui_min; self.ui_font.eff_boost_px = saved_ui_boost;
        self.font.scale = saved_font_scale; self.font.min_eff_px = saved_font_min; self.font.eff_boost_px = saved_font_boost;
        if let (Some(f), Some((s, m, b))) = (self.stats_serif.as_mut(), saved_serif) {
            f.scale = s; f.min_eff_px = m; f.eff_boost_px = b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip_and_weekday() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2026-12-18 是周五（周一=0 → 4）
        assert_eq!(weekday_mon0(2026, 12, 18), 4);
        assert_eq!(iso_week(2026, 12, 18), 51);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(add_day(2026, 12, 31, 1), (2027, 1, 1));
        assert_eq!(add_day(2026, 1, 1, -1), (2025, 12, 31));
    }

    #[test]
    fn formatting_and_levels() {
        assert_eq!(fmt_duration(75 * 3600 + 22 * 60), "75 小时 22 分");
        assert_eq!(fmt_duration(34 * 60), "34 分");
        assert_eq!(fmt_words(1_864_000), "186.4 万字");
        assert_eq!(fmt_words(29_000), "2.9 万字");
        assert_eq!(fmt_words(800), "800 字");
        assert_eq!(fmt_words(8000), "0.8 万字");
        assert_eq!(level_fill(0), 255);
        assert_eq!(level_fill(1), 238);
        assert_eq!(level_fill(30), 214);
        assert_eq!(level_fill(60), 170);
        assert_eq!(level_fill(90), 100);
        assert_eq!(level_fill(120), 34);
    }

    #[test]
    fn aggregate_days_and_hours() {
        let s = ReadSession {
            start: 1797928894, end: 1797928894 + 1500, book_id: "b1".into(), book_title: "测试书".into(),
            author: "作者".into(), chapter: 2, chapter_title: "第二章".into(), chars: 1200,
        };
        let days = build_days(&[s]);
        let (y, m, d) = ymd_of(1797928894);
        let ds = days.get(&(y, m, d)).expect("day stat");
        assert_eq!(ds.secs, 1500);
        assert_eq!(ds.chars, 1200);
        assert_eq!(ds.sessions, 1);
        assert_eq!(ds.hours.iter().sum::<u64>(), 1500);
        assert_eq!(ds.books.get("b1").unwrap().title, "测试书");
    }
}
