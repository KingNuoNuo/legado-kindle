use super::*;
use std::collections::HashMap;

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

fn level_fill(mins: u32) -> u8 {
    if mins == 0 { 255 }
    else if mins < 20 { 238 }
    else if mins < 40 { 221 }
    else if mins < 60 { 187 }
    else if mins < 90 { 153 }
    else if mins < 120 { 102 }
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
        // 年份切换
        if y >= 164 && y < 220 {
            if x >= 352 && x < 408 { self.stats_year_step(-1); return; }
            if x >= 424 && x < 480 { self.stats_year_step(1); return; }
        }
        // 月度柱：切换月份
        if y >= 300 && y < 566 && x >= 60 && x < 60 + 12 * 96 {
            let m = ((((x - 60) / 96) as u32) + 1).clamp(1, 12);
            if m != month {
                self.stats.month = m;
                self.stats.day = day.min(days_in_month(year, m)).max(1);
                self.flash = true;
            }
            return;
        }
        // 日历格：选中日期
        if x >= 48 && x < 48 + 7 * 84 && y >= 684 && y < 684 + 6 * 84 {
            let col = ((x - 48) / 84) as u32;
            let row = ((y - 684) / 84) as u32;
            let first = weekday_mon0(year, month, 1);
            let idx = row * 7 + col;
            if idx >= first {
                let d = idx - first + 1;
                if d <= days_in_month(year, month) && d != day {
                    self.stats.day = d;
                    self.flash = true;
                }
            }
            return;
        }
        // 当日书目：点击打开该书并定位到当日章节
        if x >= 676 && x <= 1224 && y >= 836 && y < 836 + 3 * 70 {
            let row = ((y - 836) / 70) as usize;
            let days = build_days(&self.read_sessions);
            if let Some(ds) = days.get(&(year, month, day)) {
                let mut books: Vec<BookStat> = ds.books.values().cloned().collect();
                books.sort_by(|a, b| b.secs.cmp(&a.secs).then_with(|| a.title.cmp(&b.title)));
                if let Some(b) = books.get(row) {
                    if let Some(book) = self.books.iter().find(|x| x.id == b.book_id).cloned() {
                        self.stats_end_session();
                        let chapter = b.chapter.min(book.chapter_count.saturating_sub(1));
                        if let Some(updated) = self.store.update_progress(&book.id, ReadingProgress { chapter, char_offset: 0 }) {
                            if let Some(x) = self.books.iter_mut().find(|x| x.id == updated.id) { *x = updated; }
                        }
                        self.open_book(&b.book_id);
                        return;
                    }
                }
            }
            return;
        }
        // 底栏按钮：返回 / 上一月 / 下一月 / 上一日 / 下一日（5 列等宽平均分布）
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            let i = ((x - 56) / 236).clamp(0, 4);
            let bx = 56 + i * 236;
            if x >= bx && x < bx + 216 {
                match i {
                    0 => { self.screen = Screen::Settings; self.flash = true; }
                    1 => self.stats_step_month(-1),
                    2 => self.stats_step_month(1),
                    3 => self.stats_step_day(-1),
                    _ => self.stats_step_day(1),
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

    fn st_tracked(&mut self, canvas: &mut Canvas, x: i32, y: i32, s: &str, size: u32, color: u8, track: i32) -> i32 {
        if s.is_empty() { return 0; }
        let ui_ok = self.ui_font.supports_all(s);
        let font: &mut FontCtx = if ui_ok { &mut self.ui_font } else { &mut self.font };
        let mut pen = x;
        for ch in s.chars() {
            let cs = ch.to_string();
            font.draw_text(canvas, pen, y, &cs, size, color);
            let adv = font.text_width(&cs, size) as i32;
            pen += adv.max(1) + track;
        }
        pen - x - track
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
                f.scale = crate::typography::scale();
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

    // ======================= 统计页渲染 =======================

    pub(super) fn render_stats(&mut self, canvas: &mut Canvas) {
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

        // ---------- 页头 ----------
        let info = format!("{} · 第 {} 周", year, week);
        self.render_header(canvas, "阅读统计", &info);

        // ---------- 年份带（年份与箭头按实际宽度/档位动态排布） ----------
        self.st_tracked(canvas, 48, 96, "YEAR IN REVIEW", FS_SECONDARY, G_MUTED, 5);
        let year_s = year.to_string();
        let hero_px = (FS_HERO as f32 * self.ui_font.scale).round() as i32;
        let year_y = (242 - hero_px).max(96);
        let yw = self.st_width(&year_s, FS_HERO);
        self.st_serif(canvas, 42, year_y, &year_s, FS_HERO, G_INK);
        let arrow_x = (42 + yw + 24).max(352);
        for (bx, icon) in [(arrow_x, Icon::ChevronLeft), (arrow_x + 72, Icon::ChevronRight)] {
            canvas.fill_round_rect(bx, 164, 56, 56, 8, 255);
            canvas.stroke_round_rect(bx, 164, 56, 56, 8, 2.0, G_BORDER);
            draw_icon(canvas, icon, bx + (56 - 28) / 2, 164 + (56 - 28) / 2, 28, G_INK);
        }
        self.st_tracked(canvas, arrow_x, 230, "切换年份", FS_SECONDARY, G_MUTED, 1);

        let cols = [
            (548i32, "阅读时长", fmt_duration(year_secs), format!("阅读日 {} 天", year_days)),
            (786, "阅读字数", fmt_words(year_chars), format!("日均 {}", fmt_words(daily_words))),
            (1018, "阅读速度", format!("{} 字/分", speed), format!("连续阅读 {} 天", streak)),
        ];
        for (x, label, val, sub) in cols.iter() {
            self.st_tracked(canvas, *x, 116, label, FS_SECONDARY, G_MUTED, 2);
            let v = self.st_fit(val, FS_ITEM_TITLE, 1224 - *x);
            self.st_text(canvas, *x, 148, &v, FS_ITEM_TITLE, G_INK);
            let s = self.st_fit(sub, FS_SECONDARY, 1224 - *x);
            self.st_text(canvas, *x, 206, &s, FS_SECONDARY, G_MUTED_SOFT);
        }
        canvas.fill_rect(772, 118, 2, 126, G_BORDER);
        canvas.fill_rect(1000, 118, 2, 126, G_BORDER);
        canvas.fill_rect(0, 254, SCREEN_W as i32, 3, G_INK2);
        canvas.fill_rect(0, 260, SCREEN_W as i32, 2, G_BORDER);

        // ---------- 月度节奏 ----------
        self.st_text(canvas, 48, 282, "月度节奏", FS_BODY, G_INK);
        self.st_tracked(canvas, 200, 290, "MONTHLY RHYTHM", FS_CAPTION, G_MUTED_SOFT, 3);
        let mut lx = 1224i32;
        let avg_label = format!("月均 {}", fmt_duration(year_secs / 12));
        let w = self.st_width(&avg_label, FS_SECONDARY );
        self.st_text(canvas, lx - w, 288, &avg_label, FS_SECONDARY, G_MUTED);
        dashed_hline(canvas, lx - w - 44, lx - w - 10, 300, 2, G_MUTED, 8, 4);
        lx -= w + 56;
        let w = self.st_width("字数", FS_SECONDARY );
        self.st_text(canvas, lx - w, 288, "字数", FS_SECONDARY, G_MUTED);
        canvas.fill_rect(lx - w - 28, 290, 16, 16, G_SHADOW);
        lx -= w + 40;
        let w = self.st_width("时长", FS_SECONDARY );
        self.st_text(canvas, lx - w, 288, "时长", FS_SECONDARY, G_MUTED);
        canvas.fill_rect(lx - w - 28, 290, 16, 16, G_INK2);

        let base = 512i32;
        let ch = 150i32;
        let max_secs = months_secs.iter().copied().max().unwrap_or(0);
        let max_chars = months_chars.iter().copied().max().unwrap_or(0);
        if max_secs > 0 && year_secs > 0 {
            let avg_y = base - ((year_secs as f64 / 12.0) / max_secs as f64 * ch as f64).round() as i32;
            if avg_y > base - ch && avg_y < base { dashed_hline(canvas, 60, 1212, avg_y, 2, G_MUTED, 10, 6); }
        }
        for i in 0..12usize {
            let x0 = 60 + i as i32 * 96;
            if max_secs > 0 && months_secs[i] > 0 {
                let h = ((months_secs[i] as f64 / max_secs as f64 * ch as f64).round() as i32).clamp(2, ch);
                canvas.fill_rect(x0 + 26, base - h, 16, h, G_INK2);
            }
            if max_chars > 0 && months_chars[i] > 0 {
                let h = ((months_chars[i] as f64 / max_chars as f64 * ch as f64).round() as i32).clamp(2, ch);
                canvas.fill_rect(x0 + 48, base - h, 16, h, G_SHADOW);
            }
            let selected = (i as u32 + 1) == month;
            let col = if selected { G_INK } else { G_MUTED };
            self.st_center(canvas, x0 + 45, 520, &(i + 1).to_string(), FS_SECONDARY, col);
            if selected { canvas.fill_rect(x0 + 32, 546, 28, 2, G_INK); }
        }
        canvas.fill_rect(60, base, 1212 - 60, 2, G_MUTED);
        canvas.fill_rect(48, 566, 1224 - 48, 2, G_BORDER);
        canvas.fill_rect(660, 580, 2, 1420 - 580, G_BORDER);

        // ---------- 左栏：月历热力图 ----------
        let ms = month.to_string();
        let mw = self.st_serif(canvas, 42, 568, &ms, FS_DISPLAY, G_INK);
        self.st_text(canvas, (42 + mw + 8).max(112), 592, "月", FS_BODY, G_INK);
        let mnames = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
        self.st_tracked(canvas, 152, 606, mnames[(month - 1) as usize], FS_CAPTION, G_MUTED_SOFT, 4);
        let sum = format!("{} 天 · {} · {}", month_read_days, fmt_duration(month_secs), fmt_words(month_chars));
        self.st_right(canvas, 640, 588, &sum, FS_SECONDARY, G_MUTED);

        for (c, wd) in ["一", "二", "三", "四", "五", "六", "日"].iter().enumerate() {
            self.st_center(canvas, 48 + c as i32 * 84 + 39, 654, wd, FS_SECONDARY, G_MUTED_SOFT);
        }
        let first = weekday_mon0(year, month, 1);
        let ndays = days_in_month(year, month);
        let is_current_month = year == today_y && month == today_m;
        for d in 1..=ndays {
            let idx = first + d - 1;
            let col = (idx % 7) as i32;
            let row = (idx / 7) as i32;
            let x = 48 + col * 84;
            let y = 684 + row * 84;
            let mins = ((days.get(&(year, month, d)).map(|s| s.secs).unwrap_or(0) as f64) / 60.0).round() as u32;
            let future = is_current_month && d > today_d;
            let tc;
            if mins == 0 {
                let (oc, c) = if future { (G_BORDER_SOFT, G_MUTED) } else { (G_BORDER, G_MUTED_SOFT) };
                canvas.fill_round_rect(x, y, 78, 78, 8, 255);
                canvas.stroke_round_rect(x, y, 78, 78, 8, 2.0, oc);
                tc = c;
            } else {
                let fill = level_fill(mins);
                canvas.fill_round_rect(x, y, 78, 78, 8, fill);
                tc = if fill <= 102 { 255 } else { G_INK };
            }
            self.st_serif(canvas, x + 10, y + 6, &d.to_string(), FS_BODY, tc);
            if d == day { canvas.stroke_round_rect(x - 3, y - 3, 84, 84, 10, 3.0, G_INK); }
        }

        // 热力图图例
        self.st_text(canvas, 48, 1122, "少", FS_SECONDARY, G_MUTED);
        let levels = [255u8, 238, 221, 187, 153, 102, 34];
        for (i, f) in levels.iter().enumerate() {
            let sx = 86 + i as i32 * 24;
            if *f == 255 {
                canvas.fill_rect(sx, 1126, 18, 18, 255);
                canvas.stroke_round_rect(sx, 1126, 18, 18, 2, 2.0, G_BORDER);
            } else {
                canvas.fill_rect(sx, 1126, 18, 18, *f);
            }
        }
        self.st_text(canvas, 86 + 7 * 24 + 4, 1122, "多", FS_SECONDARY, G_MUTED);
        self.st_right(canvas, 630, 1122, &format!("本月阅读 {} 天", month_read_days), FS_SECONDARY, G_MUTED_SOFT);

        // 本月之最
        self.st_tracked(canvas, 48, 1178, "MONTH HIGHLIGHTS", FS_CAPTION, G_MUTED, 3);
        let hl1 = best_day.map(|(d, s)| format!("{:02}/{:02} · {}", month, d, fmt_duration(s))).unwrap_or_else(|| "—".to_string());
        let hl2 = best_words.map(|(d, c)| format!("{:02}/{:02} · {}", month, d, fmt_words(c))).unwrap_or_else(|| "—".to_string());
        let hl3 = top_book.map(|(t, s)| {
            let t = t.trim();
            format!("{} · {}", if t.is_empty() { "未知书籍" } else { t }, fmt_duration(s))
        }).unwrap_or_else(|| "—".to_string());
        for (i, (lab, val)) in [("最长一日", hl1), ("最多字数", hl2), ("最常读", hl3)].iter().enumerate() {
            let ry = 1212 + i as i32 * 72;
            self.st_text(canvas, 48, ry, lab, FS_SECONDARY, G_MUTED);
            let shown = self.st_fit(val, FS_BODY, 420);
            self.st_text(canvas, 210, ry - 4, &shown, FS_BODY, G_INK);
            canvas.fill_rect(48, ry + 58, 630 - 48, 2, G_BORDER_SOFT);
        }

        // ---------- 右栏：当日明细 ----------
        self.st_serif(canvas, 676, 566, &day.to_string(), FS_DISPLAY, G_INK);
        self.st_text(canvas, 752, 590, &format!("{} 月 · {}", month, wd_names[dow]), FS_SECONDARY, G_MUTED);
        if year == today_y && month == today_m && day == today_d {
            self.st_right(canvas, 1224, 590, "今天", FS_SECONDARY, G_MUTED);
        }
        canvas.fill_rect(676, 648, 1224 - 676, 2, G_BORDER);

        self.st_tracked(canvas, 680, 664, "时长", FS_SECONDARY, G_MUTED, 2);
        let d_dur = self.st_fit(&fmt_duration(day_secs), FS_ITEM_TITLE, 944 - 680 - 8);
        self.st_text(canvas, 680, 688, &d_dur, FS_ITEM_TITLE, G_INK);
        canvas.fill_rect(944, 664, 2, 72, G_BORDER);
        self.st_tracked(canvas, 968, 664, "字数", FS_SECONDARY, G_MUTED, 2);
        let d_words = self.st_fit(&fmt_words(day_chars), FS_ITEM_TITLE, 1224 - 968);
        self.st_text(canvas, 968, 688, &d_words, FS_ITEM_TITLE, G_INK);
        let day_mins = day_secs / 60;
        let d_speed = if day_mins > 0 { day_chars / day_mins } else { 0 };
        let d_sub = format!("{} 次阅读 · {} 本书 · 约 {} 字/分", day_sessions, day_books.len(), d_speed);
        let d_sub = self.st_fit(&d_sub, FS_SECONDARY, 1224 - 680);
        self.st_text(canvas, 680, 742, &d_sub, FS_SECONDARY, G_MUTED_SOFT);

        self.st_tracked(canvas, 680, 800, "当日书目", FS_SECONDARY, G_MUTED, 2);
        self.st_right(canvas, 1224, 800, "按阅读时长", FS_CAPTION, G_MUTED_SOFT);
        let day_total_secs = day_secs.max(1);
        if day_books.is_empty() {
            self.st_text(canvas, 680, 848, "当日暂无阅读记录", FS_SECONDARY, G_MUTED_SOFT);
        }
        for i in 0..if day_books.is_empty() { 0 } else { 3 } {
            let ry = 836 + i as i32 * 70;
            if let Some(b) = day_books.get(i) {
                let title = clean_book_title(&b.title);
                let t_show = self.st_fit(&title, FS_BODY, 280);
                let tw = self.st_text(canvas, 680, ry, &t_show, FS_BODY, G_INK);
                let right = format!("{} · {}", fmt_duration(b.secs), fmt_words(b.chars));
                let rw = self.st_width(&right, FS_SECONDARY );
                let author = clean_book_author(&b.author);
                if author != "未知作者" || !b.author.trim().is_empty() {
                    let max_aw = (1224 - rw - 16) - (680 + tw + 12);
                    let aw = if max_aw > 0 { self.st_fit(&author, FS_SECONDARY, max_aw) } else { String::new() };
                    if !aw.is_empty() { self.st_text(canvas, 680 + tw + 12, ry + 8, &aw, FS_SECONDARY, G_MUTED_SOFT); }
                }
                self.st_right(canvas, 1224, ry + 4, &right, FS_SECONDARY, G_INK2);
                canvas.fill_rect(680, ry + 52, 544, 4, G_BORDER_SOFT);
                let bw = ((544.0 * b.secs as f64 / day_total_secs as f64).round() as i32).clamp(1, 544);
                canvas.fill_rect(680, ry + 52, bw, 4, G_INK2);
            }
            canvas.fill_rect(680, ry + 64, 544, 2, G_BORDER_SOFT);
        }

        // 时段分布
        self.st_tracked(canvas, 680, 1060, "时段分布", FS_SECONDARY, G_MUTED, 2);
        self.st_right(canvas, 1224, 1060, "0-24 时", FS_CAPTION, G_MUTED_SOFT);
        let hour_base = 1200i32;
        let peak = day_hours.iter().enumerate().max_by_key(|(_, v)| **v).filter(|(_, v)| **v > 0).map(|(i, _)| i);
        for h in 0..24usize {
            let hx = 680 + h as i32 * 22;
            if day_hours[h] > 0 {
                let mins = day_hours[h] as f64 / 60.0;
                let hh = ((mins / 40.0) * 80.0).round() as i32;
                let hh = hh.clamp(3, 80);
                canvas.fill_rect(hx, hour_base - hh, 18, hh, if Some(h) == peak { G_INK } else { G_INK2 });
            } else {
                canvas.fill_rect(hx, hour_base - 4, 18, 4, G_BORDER_SOFT);
            }
        }
        canvas.fill_rect(676, hour_base, 1224 - 676, 2, G_MUTED);
        for (h, x, anchor) in [(0i32, 680i32, 0i32), (6, 812 + 9, 1), (12, 944 + 9, 1), (18, 1076 + 9, 1), (24, 1224, 2)] {
            let s = h.to_string();
            let w = self.st_width(&s, FS_CAPTION );
            let tx = match anchor { 0 => x, 1 => x - w / 2, _ => x - w };
            self.st_text(canvas, tx, 1210, &s, FS_CAPTION, G_MUTED_SOFT);
        }

        // 连续阅读 + 近 14 天方格条
        self.st_tracked(canvas, 680, 1264, "连续阅读", FS_SECONDARY, G_MUTED, 2);
        self.st_text(canvas, 680, 1290, &format!("{} 天", streak), FS_ITEM_TITLE, G_INK);
        let (mut sy, mut sm, mut sd) = (year, month, day);
        for _ in 0..13 { let (py, pm, pd) = add_day(sy, sm, sd, -1); sy = py; sm = pm; sd = pd; }
        let (mut cy, mut cm, mut cd) = (sy, sm, sd);
        for i in 0..14i32 {
            let has = days.get(&(cy, cm, cd)).map(|d| d.secs > 0).unwrap_or(false);
            canvas.fill_rect(820 + i * 25, 1296, 20, 20, if has { G_INK2 } else { G_BORDER_SOFT });
            let (ny, nm, nd) = add_day(cy, cm, cd, 1);
            cy = ny; cm = nm; cd = nd;
        }
        self.st_text(canvas, 820, 1324, &format!("{:02}/{:02} - {:02}/{:02}", sm, sd, month, day), FS_CAPTION, G_MUTED_SOFT);

        // ---------- 底栏 ----------
        canvas.fill_rect(0, 1494, SCREEN_W as i32, 3, G_BORDER);
        let by = SUB_BOTTOM_Y80;
        // 底栏日期按档位缩放后底部对齐按钮上沿，避免与按钮重叠
        let date_px = (FS_DISPLAY as f32 * self.ui_font.scale).round() as i32;
        self.st_serif(canvas, 42, by - 10 - date_px, &format!("{:02}/{:02}", month, day), FS_DISPLAY, G_INK);
        // 同一行 5 个按钮等宽平均分布，左右靠边：返回 / 上一月 / 下一月 / 上一日 / 下一日
        let bh = BOTTOM_ROW_H;
        let labels: [(&str, Option<(Icon, bool)>); 5] = [
            ("返回", None),
            ("上一月", Some((Icon::ChevronLeft, false))),
            ("下一月", Some((Icon::ChevronRight, true))),
            ("上一日", Some((Icon::ChevronLeft, false))),
            ("下一日", Some((Icon::ChevronRight, true))),
        ];
        for (i, (label, icon)) in labels.iter().enumerate() {
            let bx = 56 + i as i32 * (216 + 20);
            let bw = 216;
            canvas.fill_round_rect(bx, by, bw, bh, 12, 255);
            canvas.stroke_round_rect(bx, by, bw, bh, 12, 2.0, G_MUTED);
            let tw = self.st_width(label, FS_BODY );
            if let Some((ic, after)) = icon {
                let isz = 24i32;
                let gap = 8i32;
                let total = isz + gap + tw;
                let x0 = bx + (bw - total) / 2;
                if *after {
                    self.st_text(canvas, x0, by + (bh - 28) / 2, label, FS_BODY, G_INK);
                    draw_icon(canvas, *ic, x0 + tw + gap, by + (bh - isz) / 2, isz, G_INK);
                } else {
                    draw_icon(canvas, *ic, x0, by + (bh - isz) / 2, isz, G_INK);
                    self.st_text(canvas, x0 + isz + gap, by + (bh - 28) / 2, label, FS_BODY, G_INK);
                }
            } else {
                self.st_text(canvas, bx + (bw - tw) / 2, by + (bh - 28) / 2, label, FS_BODY, G_INK);
            }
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
        assert_eq!(level_fill(19), 238);
        assert_eq!(level_fill(20), 221);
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
