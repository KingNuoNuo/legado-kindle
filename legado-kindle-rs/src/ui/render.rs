use super::*;
use crate::model::LayoutTemplate;

/// 阅读页图片内存缓存容量：按条数做 LRU，避免整表清空导致多图章节反复重读和缩放
const CHAPTER_IMAGE_CACHE_CAP: usize = 20;
const SCALED_IMAGE_CACHE_CAP: usize = 12;

/// 书架卡片文字区布局：标题/作者/百分比/进度条的纵向墨迹区间（相对卡片顶边）。
pub(crate) struct ShelfCardText {
    pub title_lines: Vec<String>,
    pub title_bands: Vec<(i32, i32)>,
    pub author: String,
    pub author_band: (i32, i32),
    pub pct_text: String,
    pub bar_y: i32,
}

fn lru_touch(order: &mut VecDeque<String>, key: &str) {
    if let Some(pos) = order.iter().position(|k| k == key) {
        order.remove(pos);
    }
    order.push_back(key.to_string());
}

fn lru_insert<T>(map: &mut HashMap<String, T>, order: &mut VecDeque<String>, key: String, val: T, cap: usize) {
    while map.len() >= cap {
        let Some(old) = order.pop_front() else { break; };
        map.remove(&old);
    }
    map.insert(key.clone(), val);
    order.push_back(key);
}

/// 绘制自动翻页底部细进度条：浅灰轨道 + 按进度从左向右填充的黑色段。
pub(super) fn draw_auto_turn_bar(canvas: &mut Canvas, x: i32, y: i32, w: i32, frac: f32) {
    let w = w.max(1);
    canvas.fill_round_rect(x, y, w, AUTO_BAR_H, AUTO_BAR_H / 2, G_SUNK);
    let fw = (w as f32 * frac.clamp(0.0, 1.0)).round() as i32;
    if fw > 0 {
        let fw = fw.clamp(AUTO_BAR_H, w);
        canvas.fill_round_rect(x, y, fw, AUTO_BAR_H, AUTO_BAR_H / 2, G_INK);
    }
}

/// 根据点击横坐标，把输入法光标定位到最近的字符边界（与单行输入绘制使用同一裁剪窗口）。
pub(super) fn set_ime_cursor_from_x(ui_font: &mut FontCtx, body_font: &mut FontCtx, ime: &mut Ime, x: i32, x0: i32, max_w: i32, size: u32) {
    let display = ime.display();
    let cursor = ime.display_cursor();
    let use_ui = ui_font.supports_all(&display);
    let font = if use_ui { ui_font } else { body_font };
    let win = font.cursor_window(&display, cursor, size, (max_w - 10).max(20));
    let chars: Vec<char> = win.shown.chars().collect();
    let dx = (x - x0).max(0) as usize;
    let mut best_b = 0usize;
    let mut best_d = usize::MAX;
    for b in 0..=chars.len() {
        let prefix: String = chars[..b].iter().collect();
        let w = font.text_width(&prefix, size);
        let d = w.abs_diff(dx);
        if d < best_d { best_d = d; best_b = b; }
    }
    let idx = win.orig_index(best_b);
    ime.set_cursor(idx);
}

/// 固件文案精简：/etc/version.txt 首行可能形如「System Software Version: 5.20.2.0.1 …」或带构建号，
/// 优先取出形如 5.20.2.0.1 的版本段；取不到时去掉 `System Software Version:` 前缀保留原文。
fn firmware_display(raw: &str) -> String {
    let t = raw.trim();
    let t = t.strip_prefix("System Software Version:").map(str::trim).unwrap_or(t);
    let bytes = t.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut j = i;
            let mut dots = 0usize;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                if bytes[j] == b'.' { dots += 1; }
                j += 1;
            }
            if dots >= 1 {
                let tok = t[start..j].trim_end_matches('.');
                if tok.chars().any(|c| c.is_ascii_digit()) { return tok.to_string(); }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if t.is_empty() || t.eq_ignore_ascii_case("unknown") { "未知".to_string() } else { t.to_string() }
}
/// 零分配的 FNV-1a 写入器：供缓存键边格式化边累加哈希，避免拼接大字符串。
struct FnvWriter { hash: u64 }

impl FnvWriter {
    fn new() -> Self { Self { hash: 0xcbf29ce484222325 } }
    fn push_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.hash ^= b as u64;
            self.hash = self.hash.wrapping_mul(0x100000001b3);
        }
    }
    fn push_str(&mut self, s: &str) { self.push_bytes(s.as_bytes()); }
    fn push_char(&mut self, ch: char) {
        let mut buf = [0u8; 4];
        self.push_str(ch.encode_utf8(&mut buf));
    }
    fn finish(&self) -> u64 { self.hash }
}

impl std::fmt::Write for FnvWriter {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.push_str(s);
        Ok(())
    }
}

impl App {
    pub fn render(&mut self, canvas: &mut Canvas) {
        let mut orient = if self.screen == Screen::Reader { self.config.screen_orientation.min(2) } else { 0 };
        // PDF 横屏方向（左横/右横）优先于全局屏幕朝向，保证 PDF 横屏方向设置生效
        if orient != 0 && self.screen == Screen::Reader && self.reader_book_is_pdf() {
            orient = if self.pdf_cfg.landscape_dir == 0 { 1 } else { 2 };
        }
        set_orientation(orient);
        canvas.set_landscape(orient != 0);
        crate::draw::set_text_darken(self.config.text_darken);
        // 阅读页正文绘制会整屏写入 canvas（缓存拷贝或临时缓冲拷贝），无需先清屏
        let reader_fills_canvas = self.screen == Screen::Reader && self.reader.is_some();
        if !reader_fills_canvas { canvas.clear(255); }
        match self.screen {
            Screen::Shelf => self.render_shelf(canvas),
            Screen::Discover => self.render_discover(canvas),
            Screen::Search => self.render_search(canvas),
            Screen::Library => self.render_library_page(canvas),
            Screen::Sources => self.render_sources(canvas),
            Screen::Settings => self.render_settings(canvas),
            Screen::Reader => self.render_reader(canvas),
            Screen::Toc => self.render_toc(canvas),
            Screen::Bookmarks => self.render_bookmarks(canvas),
            Screen::ReaderSearch => self.render_reader_search(canvas),
            Screen::Explore => self.render_explore(canvas),
            Screen::BookDetail => self.render_book_detail(canvas),
            Screen::Replace => self.render_replace(canvas),
            Screen::RuleEdit => self.render_rule_edit(canvas),
            Screen::Cache => self.render_cache(canvas),
            Screen::SourceEdit => self.render_source_edit(canvas),
            Screen::SourceGroups => self.render_source_groups(canvas),
            Screen::SourceImport => self.render_source_import(canvas),
            Screen::SourceDebug => self.render_source_debug(canvas),
            Screen::SourceLogin => self.render_source_login(canvas),
            Screen::NetworkSettings => self.render_network_settings(canvas),
            Screen::ProxySettings => self.render_proxy_settings(canvas),
            Screen::FnReaderSettings => self.render_fnreader_settings(canvas),
            Screen::OpdsSettings => self.render_opds_settings(canvas),
            Screen::BookOrbitSettings => self.render_bookorbit_settings(canvas),
            Screen::Stats => self.render_stats(canvas),
            Screen::FilePicker => self.render_file_picker(canvas),
            Screen::FileManage => self.render_file_manage(canvas),
            Screen::Notes => self.render_notes_page(canvas),
            Screen::Records => self.render_records_page(canvas),
            Screen::RecordsExport => self.render_records_export(canvas),
            Screen::RecordsBackup => self.render_records_backup(canvas),
            Screen::FeedbackHint => self.render_feedback_hint(canvas),
            Screen::FeedbackList => self.render_feedback_list(canvas),
            Screen::FeedbackDetail => self.render_feedback_detail(canvas),
            Screen::CategoryManage => self.render_category_manage(canvas),
            Screen::BackupRestore => self.render_backup_restore(canvas),
            Screen::ReaderEdit => self.render_reader_edit(canvas),
            Screen::ReaderCharset => self.render_reader_charset(canvas),
            Screen::ReaderClickRegion => self.render_reader_click(canvas),
            Screen::ReaderEffectiveReplace => self.render_reader_effective_replace(canvas),
            Screen::ReaderLog => self.render_reader_log(canvas),
        }
        if self.shelf_sheet.is_some() && self.screen == Screen::Shelf { self.render_shelf_sheet(canvas); }
        if self.settings_panel.is_some() && self.screen == Screen::Settings { self.render_settings_panel(canvas); }
        if self.shelf_menu && self.screen == Screen::Shelf { self.render_shelf_menu(canvas); }
        if self.book_actions.is_some() && self.screen == Screen::Shelf { self.render_book_actions(canvas); }
        if self.dict_panel.is_some() && self.screen != Screen::Reader { self.render_dict_panel(canvas); }
        if self.records_book_picker != 0 && matches!(self.screen, Screen::Records | Screen::RecordsExport) { self.render_records_book_picker(canvas); }
        if self.dialog.is_some() { self.render_dialog(canvas); }
        if self.auto_turn_panel { self.render_auto_turn_panel(canvas); }
        if self.auto_reminder_open() { self.render_auto_turn_reminder(canvas); }
        if self.load_modal.is_some() { self.render_load_modal(canvas); }
        if self.keyboard.open { self.render_keyboard(canvas); }
        if self.config.dark_mode {
            for b in canvas.buf.iter_mut() { *b = 255 - *b; }
        }
        // 留边用内容边缘颜色延展，避免底部导航栏下方出现异色条
        canvas.extend_edges();
    }

    pub(crate) fn draw_centered_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, size: u32, color: u8) {
        if self.ui_font.supports_all(text) {
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, text, size, color);
        } else {
            self.font.draw_text_box_centered(canvas, x, y, w, h, text, size, color);
        }
    }

    /// 远端书库连接状态图标（方案 D「书 + 信号」）：开本书 + 两道信号波。
    /// 在线 = 信号波、圆点与书全部实心绘制；不在线 = 中灰（选中深底行保持 color），并在信号波上划斜线。
    /// 全部坐标按 24×24 网格缩放（含描边外扩），墨迹纵向范围约 2.95..21.1，中心落在 12 上，
    /// 与「飞牛书库」等标题的墨迹中线对齐（卡片里以 cy - size/2 传入）。
    pub(crate) fn draw_conn_icon(&self, canvas: &mut Canvas, x: i32, y: i32, size: i32, connected: bool, color: u8, _check_color: u8) {
        let s = size as f32 / 24.0;
        let p = |vx: f32, vy: f32| (x as f32 + vx * s, y as f32 + vy * s);
        let off_color = if color == G_INK { G_MUTED } else { color };
        let ink = if connected { color } else { off_color };
        let sw_arc = (1.9 * s).max(1.5);
        let sw_book = (1.8 * s).max(1.4);
        // 圆点 + 两道信号波（开口向下，从 225° 经顶部 270° 到 315°）
        let dot = p(12.0, 10.1);
        canvas.fill_circle(dot.0, dot.1, (1.4 * s).max(1.0), ink);
        canvas.stroke_arc(dot.0, dot.1, 3.4 * s, 225.0, 315.0, sw_arc, ink);
        canvas.stroke_arc(dot.0, dot.1, 6.2 * s, 225.0, 315.0, sw_arc, ink);
        // 开本书：左右页用三次贝塞尔采样成折线，闭合成页形
        let cubic = |p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p3: (f32, f32)| -> Vec<(f32, f32)> {
            (1..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    let u = 1.0 - t;
                    (
                        u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p3.0,
                        u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p3.1,
                    )
                })
                .collect()
        };
        let mut page = |start: (f32, f32), top_c1: (f32, f32), top_c2: (f32, f32), top_end: (f32, f32),
                        bottom_c1: (f32, f32), bottom_c2: (f32, f32), bottom_end: (f32, f32)| {
            let mut pts: Vec<(f32, f32)> = vec![p(start.0, start.1)];
            for (vx, vy) in cubic(start, top_c1, top_c2, top_end) { pts.push(p(vx, vy)); }
            pts.push(p(top_end.0, 19.0));
            for (vx, vy) in cubic((top_end.0, 19.0), bottom_c1, bottom_c2, bottom_end) { pts.push(p(vx, vy)); }
            canvas.stroke_polyline(&pts, sw_book, ink, true);
        };
        page((11.0, 14.0), (9.2, 12.8), (6.9, 12.4), (4.2, 12.7), (6.9, 18.7), (9.2, 19.1), (11.0, 20.2));
        page((13.0, 14.0), (14.8, 12.8), (17.1, 12.4), (19.8, 12.7), (17.1, 18.7), (14.8, 19.1), (13.0, 20.2));
        if !connected {
            let a = p(7.4, 9.2);
            let b = p(16.6, 3.4);
            canvas.stroke_line(a.0, a.1, b.0, b.1, (2.0 * s).max(1.6), ink);
        }
    }

    /// 界面文字统一使用 UI 字体；仅当 UI 字体缺字（生僻字 / 动态书名等）时回退正文字体。
    pub(crate) fn ui_draw_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, size: u32, color: u8) {
        if self.ui_font.supports_all(text) { self.ui_font.draw_text(canvas, x, y, text, size, color); }
        else { self.font.draw_text(canvas, x, y, text, size, color); }
    }

    /// 以逻辑基线绘制 UI 文字（自动处理 UI 字体缺字回退）
    pub(crate) fn ui_draw_text_baseline(&mut self, canvas: &mut Canvas, x: i32, baseline_y: i32, text: &str, size: u32, color: u8) {
        if self.ui_font.supports_all(text) { self.ui_font.draw_text_baseline(canvas, x, baseline_y, text, size, color); }
        else { self.font.draw_text_baseline(canvas, x, baseline_y, text, size, color); }
    }

    /// 当前 UI 字体在给定基础字号下的行度量（已按档位缩放）
    pub(crate) fn ui_line_box(&self, size: u32) -> crate::draw::LineBox {
        self.ui_font.line_box(size)
    }

    pub(crate) fn ui_draw_text_ink(&mut self, canvas: &mut Canvas, x: i32, cy: i32, text: &str, size: u32, color: u8) {
        if self.ui_font.supports_all(text) { self.ui_font.draw_text_ink_left_center_y(canvas, x, cy, text, size, color); }
        else { self.font.draw_text_ink_left_center_y(canvas, x, cy, text, size, color); }
    }

    /// 按实际墨迹宽度返回文字宽度（用于严格对齐与防重叠布局）
    pub(crate) fn ui_ink_width(&mut self, text: &str, size: u32) -> i32 {
        if text.is_empty() { return 0; }
        self.ui_measure_ink(text, size).1
    }

    /// 按墨迹右边缘右对齐，并以墨迹垂直中心 cy 居中（用于同一行混排的小字/数值）
    pub(crate) fn ui_draw_text_ink_right(&mut self, canvas: &mut Canvas, right_x: i32, cy: i32, text: &str, size: u32, color: u8) {
        if text.is_empty() { return; }
        let w = self.ui_ink_width(text, size);
        self.ui_draw_text_ink(canvas, right_x - w, cy, text, size, color);
    }

    /// 按墨迹水平中心 cx 与垂直中心 cy 居中绘制
    pub(crate) fn ui_draw_text_ink_center(&mut self, canvas: &mut Canvas, cx: i32, cy: i32, text: &str, size: u32, color: u8) {
        if text.is_empty() { return; }
        let w = self.ui_ink_width(text, size);
        self.ui_draw_text_ink(canvas, cx - w / 2, cy, text, size, color);
    }

    /// 同一行左右混排：左、右文字均按墨迹中心线 cy 对齐；右侧按墨迹右缘对齐。
    /// 左侧自动按剩余宽度省略，绝不与右侧重叠；返回实际绘制的左侧文本。
    pub(crate) fn draw_pair_row(&mut self, canvas: &mut Canvas, left_x: i32, right_x: i32, cy: i32, left: &str, left_size: u32, left_color: u8, right: &str, right_size: u32, right_color: u8, min_gap: i32) -> String {
        let right_w = self.ui_ink_width(right, right_size);
        let max_left = (right_x - left_x - right_w - min_gap).max(0);
        let left_fit = self.ui_fit_text(left, left_size, max_left);
        self.ui_draw_text_ink(canvas, left_x, cy, &left_fit, left_size, left_color);
        if !right.is_empty() {
            self.ui_draw_text_ink_right(canvas, right_x, cy, right, right_size, right_color);
        }
        left_fit
    }

    /// 卡片内“大字 + 小字”两行文字的统一视觉间距（主文字墨迹底边到副文字墨迹顶边）
    pub(crate) const UI_TEXT_PAIR_GAP: i32 = crate::typography::SPACE_PAIR;

    /// 文字实际墨迹高度（用于卡片内两行文字精确垂直居中）
    pub(crate) fn ui_ink_height(&mut self, text: &str, size: u32) -> i32 {
        if text.trim().is_empty() { return 0; }
        let (_, _, mn, mx) = self.ui_measure_ink(text, size);
        (mx - mn).max(1)
    }

    /// 按实际墨迹高度 + 统一间距计算两行文字在 [y, y+h] 内的垂直中心线。
    /// 返回 (第一行中心, 第二行中心)；第二行为空时返回同一中心。
    pub(crate) fn ui_pair_centers(&mut self, y: i32, h: i32, line1: &str, size1: u32, line2: &str, size2: u32) -> (i32, i32) {
        let h1 = self.ui_ink_height(line1, size1);
        let h2 = self.ui_ink_height(line2, size2);
        let (mut a, mut b) = (h1, h2);
        let _ = (&mut a, &mut b);
        if h2 == 0 {
            let cy = y + h / 2;
            return (cy, cy);
        }
        let total = h1 + Self::UI_TEXT_PAIR_GAP + h2;
        let top = y + (h - total) / 2;
        (top + h1 / 2, top + h1 + Self::UI_TEXT_PAIR_GAP + h2 / 2)
    }

    /// 第一行由多段（如左侧标题 + 右侧值）组成时：用第一行最大墨迹高度参与整体居中。
    pub(crate) fn ui_pair_centers_first_h(&mut self, y: i32, h: i32, h1: i32, line2: &str, size2: u32) -> (i32, i32) {
        let h2 = self.ui_ink_height(line2, size2);
        if h2 == 0 {
            let cy = y + h / 2;
            return (cy, cy);
        }
        let total = h1.max(1) + Self::UI_TEXT_PAIR_GAP + h2;
        let top = y + (h - total) / 2;
        (top + h1.max(1) / 2, top + h1.max(1) + Self::UI_TEXT_PAIR_GAP + h2 / 2)
    }

    /// 统一绘制卡片内两行文字：按实际墨迹整体垂直居中，行间距固定为 UI_TEXT_PAIR_GAP。
    pub(crate) fn ui_draw_pair_lines(&mut self, canvas: &mut Canvas, x: i32, y: i32, h: i32,
                                     line1: &str, size1: u32, color1: u8,
                                     line2: &str, size2: u32, color2: u8) {
        let (cy1, cy2) = self.ui_pair_centers(y, h, line1, size1, line2, size2);
        self.ui_draw_text_ink(canvas, x, cy1, line1, size1, color1);
        if !line2.is_empty() { self.ui_draw_text_ink(canvas, x, cy2, line2, size2, color2); }
    }

    /// 绘制正在编辑的单行输入文本：围绕光标裁剪，并在光标位置画竖线。
    pub(crate) fn ui_draw_input_text(&mut self, canvas: &mut Canvas, x: i32, cy: i32, text: &str, cursor: usize, size: u32, max_w: i32, color: u8) {
        let use_ui = self.ui_font.supports_all(text);
        let font = if use_ui { &mut self.ui_font } else { &mut self.font };
        // 输入光标按实际字体度量（ascender + descender）计算高度，随字号档位缩放，避免大字号时上下被截
        let lb = font.line_box(size);
        let ch = (lb.ascent + lb.descent).max(1);
        if text.is_empty() {
            canvas.fill_rect(x + 2, cy - ch / 2, 3, ch, color);
            return;
        }
        let win = font.cursor_window(text, cursor, size, (max_w - 10).max(20));
        font.draw_text_left_center_y(canvas, x, cy, &win.shown, size, color);
        let prefix: String = win.shown.chars().take(win.caret_chars).collect();
        let pw = font.text_width(&prefix, size) as i32;
        canvas.fill_rect(x + pw + 2, cy - ch / 2, 3, ch, color);
    }

    pub(crate) fn ui_draw_text_centered(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, size: u32, color: u8) {
        if self.ui_font.supports_all(text) { self.ui_font.draw_text_box_centered(canvas, x, y, w, h, text, size, color); }
        else { self.font.draw_text_box_centered(canvas, x, y, w, h, text, size, color); }
    }

    pub(crate) fn ui_text_width(&mut self, text: &str, size: u32) -> usize {
        if self.ui_font.supports_all(text) { self.ui_font.text_width(text, size) } else { self.font.text_width(text, size) }
    }

    pub(crate) fn ui_measure_ink(&mut self, text: &str, size: u32) -> (i32, i32, i32, i32) {
        if self.ui_font.supports_all(text) { self.ui_font.measure_ink(text, size) } else { self.font.measure_ink(text, size) }
    }

    pub(crate) fn ui_fit_text(&mut self, text: &str, size: u32, max_w: i32) -> String {
        if self.ui_font.supports_all(text) { fit_text(&mut self.ui_font, text, size, max_w) } else { fit_text(&mut self.font, text, size, max_w) }
    }

    pub(crate) fn ui_wrap_text(&mut self, text: &str, size: u32, max_w: usize) -> Vec<String> {
        if self.ui_font.supports_all(text) { self.ui_font.wrap_text(text, size, max_w) } else { self.font.wrap_text(text, size, max_w) }
    }

    pub(crate) fn ui_wrap_title_2(&mut self, text: &str, size: u32, max_w: i32) -> Vec<String> {
        if self.ui_font.supports_all(text) { wrap_title_2(&mut self.ui_font, text, size, max_w) } else { wrap_title_2(&mut self.font, text, size, max_w) }
    }

    pub(crate) fn ui_ellipsize_lines(&mut self, lines: &mut Vec<String>, max_lines: usize, size: u32, max_w: i32) {
        let all_ok = lines.iter().all(|l| self.ui_font.supports_all(l));
        if all_ok { Self::ellipsize_lines(&mut self.ui_font, lines, max_lines, size, max_w); }
        else { Self::ellipsize_lines(&mut self.font, lines, max_lines, size, max_w); }
    }

    /// 空状态提示：标题 + 说明在指定内容区域内整体水平、垂直居中
    pub(super) fn draw_empty_state(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, sub: &str, title_color: u8, sub_color: u8) {
        let mut title_h = 0i32;
        if !title.trim().is_empty() {
            let (_, _, mn, mx) = self.ui_measure_ink(title, FS_TITLE);
            title_h = (mx - mn).max(1);
        }
        let mut lines: Vec<String> = Vec::new();
        if !sub.trim().is_empty() {
            let max_w = (w - 96).max(120) as usize;
            for para in sub.split('\n') {
                let p = para.trim();
                if p.is_empty() { continue; }
                lines.extend(self.ui_wrap_text(p, FS_BODY, max_w).into_iter().take(4));
            }
        }
        let line_gap = crate::typography::SPACE_SECTION;
        let title_gap = if title_h > 0 && !lines.is_empty() { 26 } else { 0 };
        let mut line_hs: Vec<i32> = Vec::new();
        for l in &lines {
            let (_, _, mn, mx) = self.ui_measure_ink(l, FS_BODY);
            line_hs.push((mx - mn).max(1));
        }
        let sub_total: i32 = line_hs.iter().sum::<i32>() + line_gap * (lines.len() as i32 - 1).max(0);
        let total = title_h + title_gap + sub_total;
        let mut cy = y + (h - total) / 2;
        if title_h > 0 {
            self.ui_draw_text_centered(canvas, x, cy, w, title_h, title, FS_TITLE, title_color);
            cy += title_h + title_gap;
        }
        for (i, l) in lines.iter().enumerate() {
            let lh = line_hs[i];
            self.ui_draw_text_centered(canvas, x, cy, w, lh, l, FS_BODY, sub_color);
            cy += lh + line_gap;
        }
    }

    /// 确保封面缓存已加载；返回该书是否存在真实封面（供可爱风动态封面判断）
    pub(super) fn cover_has_image(&mut self, book: &Book) -> bool {
        if !self.covers.contains_key(&book.id) {
            let img = self.store.load_cover(&book.id);
            if !book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (img.is_none() || !self.store.cover_is_current(&book.id)) {
                self.maybe_request_local_cover(book);
            }
            self.cover_cache_put(book.id.clone(), img);
            let prefix = format!("{}:", book.id);
            self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
            self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
        } else {
            self.cover_cache_touch(&book.id);
        }
        matches!(self.covers.get(&book.id), Some(Some(_)))
    }

    pub(crate) fn draw_cover_box(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        if !self.covers.contains_key(&book.id) {
            let img = self.store.load_cover(&book.id);
            // 旧版导入的 EPUB 没有 cover.bin 或缓存版本较旧（透明底曾发黑）：交给 worker 异步提取
            if !book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (img.is_none() || !self.store.cover_is_current(&book.id)) {
                self.maybe_request_local_cover(book);
            }
            self.cover_cache_put(book.id.clone(), img);
            let prefix = format!("{}:", book.id);
            self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
            self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
        } else {
            self.cover_cache_touch(&book.id);
        }
        let has_cover = matches!(self.covers.get(&book.id), Some(Some(_)));
        if has_cover {
            let radius = Canvas::ui_radius(w, h);
            let bkey = format!("{}:{}x{}:{}:{:.3}", book.id, w, h, radius, canvas.scale);
            if !self.cover_blits.contains_key(&bkey) {
                let built = if let Some(Some(img)) = self.covers.get(&book.id) {
                    let (tw, th) = (w.max(1) as usize, h.max(1) as usize);
                    let mut tmp = Canvas::new_scaled(tw, th, canvas.scale);
                    image::blit_fill(&mut tmp, img, 0, 0, w, h, radius, false);
                    Some(tmp.buf)
                } else { None };
                if let Some(buf) = built {
                    self.cover_blit_put(bkey.clone(), buf);
                }
            } else {
                self.cover_blit_touch(&bkey);
            }
            if let Some(buf) = self.cover_blits.get(&bkey) {
                Self::blit_buffer_inv(canvas, x, y, w.max(1) as usize, h.max(1) as usize, buf, self.config.dark_mode);
            }
        } else {
            // 无封面资源的 TXT/在线书：「墨字」占位封面
            self.draw_plain_cover(canvas, x, y, w, h, book);
        }
        // 封面描边保证浅色封面与页面白底有清晰边界
        canvas.frame_rect(x, y, w, h, 2, 153);
        // 所有封面（真实封面与占位封面）统一右下角白色格式磁贴
        self.draw_format_tile(canvas, x, y, w, h, book);
    }

    /// 只绘制封面/占位图（可选描边），不画左下角格式胶囊；用于书架卡片封面框与续读卡小封面。
    pub(super) fn draw_cover_image(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book, border: Option<u8>) {
        if !self.covers.contains_key(&book.id) {
            let img = self.store.load_cover(&book.id);
            if !book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (img.is_none() || !self.store.cover_is_current(&book.id)) {
                self.maybe_request_local_cover(book);
            }
            self.cover_cache_put(book.id.clone(), img);
            let prefix = format!("{}:", book.id);
            self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
            self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
        } else {
            self.cover_cache_touch(&book.id);
        }
        let has_cover = matches!(self.covers.get(&book.id), Some(Some(_)));
        if has_cover {
            let radius = Canvas::ui_radius(w, h);
            let bkey = format!("{}:{}x{}:{}:{:.3}", book.id, w, h, radius, canvas.scale);
            if !self.cover_blits.contains_key(&bkey) {
                let built = if let Some(Some(img)) = self.covers.get(&book.id) {
                    let (tw, th) = (w.max(1) as usize, h.max(1) as usize);
                    let mut tmp = Canvas::new_scaled(tw, th, canvas.scale);
                    image::blit_fill(&mut tmp, img, 0, 0, w, h, radius, false);
                    Some(tmp.buf)
                } else { None };
                if let Some(buf) = built {
                    self.cover_blit_put(bkey.clone(), buf);
                }
            } else {
                self.cover_blit_touch(&bkey);
            }
            if let Some(buf) = self.cover_blits.get(&bkey) {
                Self::blit_buffer_inv(canvas, x, y, w.max(1) as usize, h.max(1) as usize, buf, self.config.dark_mode);
            }
        } else {
            self.draw_plain_cover(canvas, x, y, w, h, book);
        }
        if let Some(g) = border {
            canvas.stroke_round_rect(x, y, w, h, Canvas::ui_radius(w, h), 2.0, g);
        }
    }

    /// 书架卡片文字区内容驱动布局：按当前档位的实际字形墨迹高度堆叠两行书名、作者/百分比与进度条；
    /// 空间不足时先压缩行间距（不缩小字号），返回的坐标均相对卡片顶边，供渲染与自动化测试共用。
    pub(crate) fn shelf_card_text_layout(&mut self, title: &str, author: &str, pct: i32) -> ShelfCardText {
        let max_w = 240i32;
        let lines = self.ui_wrap_title_2(title, FS_BODY, max_w);
        let mut title_lines: Vec<String> = Vec::with_capacity(lines.len());
        let mut line_hs: Vec<i32> = Vec::with_capacity(lines.len());
        for line in lines {
            let h = if line.trim().is_empty() {
                self.ui_line_box(FS_BODY).height
            } else {
                let (_, _, mn, mx) = self.ui_measure_ink(&line, FS_BODY);
                (mx - mn).max(1)
            };
            title_lines.push(line);
            line_hs.push(h);
        }
        if title_lines.is_empty() {
            let h = self.ui_line_box(FS_BODY).height;
            title_lines.push(String::new());
            line_hs.push(h);
        }
        let pct_text = format!("{}%", pct);
        let pw = self.ui_text_width(&pct_text, FS_META) as i32;
        let author_fit = self.ui_fit_text(author, FS_META, (max_w - pw - 8).max(40));
        let pct_h = {
            let (_, _, mn, mx) = self.ui_measure_ink(&pct_text, FS_META);
            (mx - mn).max(1)
        };
        let author_h = if author_fit.trim().is_empty() {
            self.ui_line_box(FS_META).height
        } else {
            let (_, _, mn, mx) = self.ui_measure_ink(&author_fit, FS_META);
            (mx - mn).max(1)
        };
        let row_h = author_h.max(pct_h);
        let bar_h = 4i32;
        // 作者行与进度条固定在卡片底部对齐，保证同一排卡片/不同书名行数的进度条齐平；
        // 标题从封面下方开始按墨迹堆叠，间距逐级压缩（不缩小字号）。
        let bar_y = SHELF_CARD_H - 16;
        let top_limit = 415i32;
        let title_total = |hs: &[i32], gap: i32| hs.iter().sum::<i32>() + gap * (hs.len() as i32 - 1).max(0);
        let mut chosen: Option<(i32, i32, i32, i32)> = None;
        'outer: for gl in [2i32, 1, 0] {
            for gab in [6i32, 4, 2, 0] {
                let tt = title_total(&line_hs, gl);
                let author_top = bar_y - gab - row_h;
                if author_top - 2 - tt >= top_limit {
                    chosen = Some((gl, gab, author_top, tt));
                    break 'outer;
                }
            }
        }
        let (gl, gab, author_top, tt) = chosen.unwrap_or_else(|| {
            let tt = title_total(&line_hs, 0);
            (0i32, 0i32, bar_y - row_h, tt)
        });
        let start_y = ((author_top - 6 - tt).min(421)).max(top_limit);
        let mut bands = Vec::with_capacity(title_lines.len());
        let mut cy = start_y;
        for (i, h) in line_hs.iter().enumerate() {
            bands.push((cy, *h));
            cy += *h + if i + 1 < line_hs.len() { gl } else { 0 };
        }
        let author_band = (author_top, row_h);
        ShelfCardText { title_lines, title_bands: bands, author: author_fit, author_band, pct_text, bar_y }
    }

    /// 卡片式书架单张卡片：浅灰圆角卡片（170 灰 3px 描边）+ 白色内嵌封面衬底 252×407（封面 244×399）+ 封面右下角格式徽标 + 两行书名 + 作者/百分比 + 底部细进度条。
    fn render_shelf_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, b: &Book) {
        let (cw, ch) = (SHELF_COVER_W, SHELF_CARD_H);
        canvas.fill_round_rect(x, y, cw, ch, 18, G_SURFACE_ALT);
        canvas.stroke_round_rect(x, y, cw, ch, 18, 3.0, 170);
        // 白色封面衬底 252×407，内嵌封面 244×399
        canvas.fill_round_rect(x + 10, y + 10, 252, 407, 14, 255);
        let (cx, cy, cwd, chd) = (x + 14, y + 14, 244, 399);
        self.draw_cover_image(canvas, cx, cy, cwd, chd, b, None);
        // 右下角格式磁贴：真实封面与占位封面统一
        self.draw_format_tile(canvas, cx, cy, cwd, chd, b);
        // 两行书名 + 作者/百分比 + 进度条：按实际字形墨迹高度排版，避免大字号重叠/裁切
        let title_clean = clean_book_title(&b.title);
        let author = clean_book_author(&b.author);
        let pct = self.book_percent(b);
        let lay = self.shelf_card_text_layout(&title_clean, &author, pct);
        for (line, (band_top, band_h)) in lay.title_lines.iter().zip(lay.title_bands.iter()) {
            if line.trim().is_empty() { continue; }
            self.ui_draw_text_ink(canvas, x + 16, y + *band_top + *band_h / 2, line, FS_BODY, 0);
        }
        let (ab_top, ab_h) = lay.author_band;
        let row_cy = y + ab_top + ab_h / 2;
        self.ui_draw_text_ink(canvas, x + 16, row_cy, &lay.author, FS_META, G_MUTED);
        let (_, pct_ink_w, _, _) = self.ui_measure_ink(&lay.pct_text, FS_META);
        self.ui_draw_text_ink(canvas, x + cw - 16 - pct_ink_w, row_cy, &lay.pct_text, FS_META, 0);
        let bar_y = y + lay.bar_y;
        canvas.fill_rect(x + 16, bar_y, 240, 4, G_SUNK);
        let fw = (240.0 * pct as f32 / 100.0).round() as i32;
        if fw > 0 { canvas.fill_rect(x + 21, bar_y, fw, 4, 0); }
    }

    /// 统一封面格式磁贴（白色圆角 + 深色文字 + 描边）：放在封面右下角，按封面宽度自适应字号。
    pub(super) fn draw_format_tile(&mut self, canvas: &mut Canvas, cx: i32, cy: i32, cw: i32, ch: i32, book: &Book) {
        let label = book_type_label(book).trim().to_uppercase();
        if label.is_empty() || cw < 24 || ch < 24 { return; }
        use crate::typography::cover as cv;
        let (fs, pad_x, min_w, margin, th, radius) = if cw >= 220 {
            (cv::TILE_LARGE, 10i32, 50i32, 10i32, 32i32, 7i32)
        } else if cw >= 150 {
            (cv::TILE_MEDIUM, 9i32, 46i32, 8i32, 29i32, 7i32)
        } else if cw >= 100 {
            (cv::TILE_MEDIUM, 8i32, 42i32, 7i32, 26i32, 6i32)
        } else {
            (cv::TILE_SMALL, 6i32, 30i32, 5i32, 20i32, 5i32)
        };
        let fs = self.cover_size(fs);
        let use_ui = self.cover_font_for(&label);
        let (_, ink_w, _, _) = self.cover_without_min(use_ui, |f| f.measure_ink(&label, fs));
        let tw = (ink_w + pad_x * 2).max(min_w).min((cw - margin * 2).max(20));
        let bx = cx + cw - margin - tw;
        let by = cy + ch - margin - th;
        canvas.fill_round_rect(bx, by, tw, th, radius, 255);
        canvas.stroke_round_rect(bx, by, tw, th, radius, 2.0, G_BORDER);
        self.cover_without_min(use_ui, |f| f.draw_text_ink_left_center_y(canvas, bx + (tw - ink_w) / 2, by + th / 2, &label, fs, 0));
    }

    /// 无封面占位「墨字」：浅灰底 + 书名首字大号浅灰水印 + 左对齐宋体书名/作者 + 右下角格式缩写。
    /// 书架网格（272×420）与继续阅读小封面（118×166）保留完整结构；列表缩略图（宽 <110）只放水印与书名。
    /// 旧版封面宋体字体加载（保留给 LEGADO_COVER_FONT 自定义场景，占位封面默认已改用普惠体 UI 字体）。
    #[allow(dead_code)]
    fn cover_font_mut(&mut self) -> &mut FontCtx {
        if self.cover_font.is_none() {
            let path = self.cover_font_path.clone();
            let loaded = match FontCtx::load(&path) {
                Ok(f) => { eprintln!("cover font loaded (lazy): {}", path); Some(f) }
                Err(e) => { eprintln!("cover font load failed ({}): {}", path, e); None }
            };
            let f = loaded.unwrap_or_else(|| {
                let fallback = self.config.font_path.clone();
                FontCtx::load(&fallback).unwrap_or_else(|e2| {
                    eprintln!("fallback cover font load failed ({}): {}", fallback, e2);
                    FontCtx::load("/usr/java/lib/fonts/STHeitiMedium.ttf").unwrap_or_else(|e3| {
                        eprintln!("device font load failed: {}", e3);
                        std::process::exit(1);
                    })
                })
            });
            self.cover_font = Some(f);
        }
        self.cover_font.as_mut().unwrap()
    }

    /// 封面占位统一使用普惠体 UI 字体；遇到子集外生僻字回退正文字体。
    fn cover_font_for(&mut self, text: &str) -> bool {
        self.ui_font.supports_all(text)
    }

    /// 封面内部排版固定按标准档物理尺寸渲染：切换 UI 字号档位时不放大封面内文字，
    /// 避免占位封面的水印/书名/作者与格式磁贴、封面边界重叠。
    pub(crate) fn cover_size(&self, size: u32) -> u32 {
        let s = self.ui_font.scale;
        if (s - crate::typography::STANDARD_SCALE).abs() < 0.001 { size }
        else { ((size as f32) * crate::typography::STANDARD_SCALE / s).round().max(1.0) as u32 }
    }

    /// 封面文字属于固定美术尺寸，临时关闭 UI 最小字号下限，避免小封面字号被抬到 30。
    fn cover_without_min<R>(&mut self, use_ui: bool, f: impl FnOnce(&mut FontCtx) -> R) -> R {
        let font = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let r = f(font);
        font.min_eff_px = saved;
        r
    }

    fn cover_text_width(&mut self, text: &str, size: u32) -> i32 {
        let size = self.cover_size(size);
        let use_ui = self.cover_font_for(text);
        self.cover_without_min(use_ui, |f| f.text_width(text, size) as i32)
    }

    fn cover_draw_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, size: u32, color: u8) {
        let size = self.cover_size(size);
        let use_ui = self.cover_font_for(text);
        self.cover_without_min(use_ui, |f| f.draw_text(canvas, x, y, text, size, color));
    }

    fn cover_wrap(&mut self, text: &str, size: u32, max_w: i32) -> (Vec<String>, bool) {
        let size = self.cover_size(size);
        let use_ui = self.cover_font_for(text);
        let lines = self.cover_without_min(use_ui, |f| f.wrap_text(text, size, max_w as usize));
        (lines, use_ui)
    }

    fn cover_ellipsize(&mut self, lines: &mut Vec<String>, use_ui: bool, max_lines: usize, size: u32, max_w: i32) {
        let size = self.cover_size(size);
        self.cover_without_min(use_ui, |f| Self::ellipsize_lines(f, lines, max_lines, size, max_w));
    }

    fn cover_fit(&mut self, text: &str, size: u32, max_w: i32) -> String {
        let size = self.cover_size(size);
        let use_ui = self.cover_font_for(text);
        self.cover_without_min(use_ui, |f| fit_text(f, text, size, max_w))
    }

    /// 封面文字当前档位下的实际逻辑像素字号（cover_size 抵消 UI 档位后，再乘当前缩放）
    fn cover_eff_px(&self, size: u32) -> i32 {
        (self.cover_size(size) as f32 * self.ui_font.scale).round().max(1.0) as i32
    }

    fn cover_measure_ink(&mut self, text: &str, size: u32) -> (i32, i32, i32, i32) {
        let size = self.cover_size(size);
        let use_ui = self.cover_font_for(text);
        self.cover_without_min(use_ui, |f| f.measure_ink(text, size))
    }

    /// 无封面占位水印：按实际墨迹尺寸缩放并锚定在封面内（右上或右下），任何封面尺寸/字号下都不溢出。
    #[allow(clippy::too_many_arguments)]
    fn cover_draw_watermark(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, desired_size: u32, color: u8, pad_x: i32, pad_y: i32, anchor_bottom: bool) {
        if text.is_empty() { return; }
        let pad_x = pad_x.max(1);
        let pad_y = pad_y.max(1);
        if w <= pad_x * 2 || h <= pad_y * 2 { return; }
        let box_w = (w - pad_x * 2).max(1);
        let box_h = (h - pad_y * 2).max(1);
        let mut size = desired_size.max(8);
        for _ in 0..16 {
            let (ink_left, ink_w, min_y, max_y) = self.cover_measure_ink(text, size);
            let ink_h = (max_y - min_y).max(1);
            if ink_w > 0 && ink_h > 0 && ink_w <= box_w && ink_h <= box_h {
                let ink_x = x + w - pad_x - ink_w;
                let ink_y = if anchor_bottom { y + h - pad_y - ink_h } else { y + pad_y };
                let pen_x = ink_x - ink_left;
                let baseline_y = ink_y - min_y;
                let line_top = baseline_y - self.cover_eff_px(size);
                self.cover_draw_text(canvas, pen_x, line_top, text, size, color);
                return;
            }
            let fw = if ink_w > 0 { box_w as f32 / ink_w as f32 } else { 1.0 };
            let fh = if ink_h > 0 { box_h as f32 / ink_h as f32 } else { 1.0 };
            let factor = fw.min(fh).min(0.94);
            let next = ((size as f32) * factor).floor().max(1.0) as u32;
            if next >= size || next <= 4 { break; }
            size = next;
        }
    }

    fn draw_plain_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        canvas.fill_rect(x, y, w, h, G_SURFACE_ALT);
        let title_clean = clean_book_title(&book.title);
        let title = title_clean.as_str();
        // 取书名第一个有意义的字做水印（跳过书名号/引号等标点）
        let wm_ch = title.chars().find(|c| c.is_alphanumeric())
            .or_else(|| title.chars().next()).unwrap_or('书');
        let wm_up: String = wm_ch.to_uppercase().collect();
        let wm = if wm_up.is_empty() { wm_ch.to_string() } else { wm_up };
        let micro = w < 110;
        let large = w >= 200;
        let margin = if large { 24 } else if micro { 8 } else { 10 };

        use crate::typography::cover as cv;
        if micro {
            let wm_size = cv::WATERMARK_MICRO;
            self.cover_draw_watermark(canvas, x, y, w, h, &wm, wm_size, 204, 4, 3, false);
            let max_w = (w - margin * 2).max(24);
            let title_size = cv::TITLE_MICRO;
            let line_h = 20i32;
            let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
            if lines.is_empty() { lines.push("无题".to_string()); }
            self.cover_ellipsize(&mut lines, use_ui, 3, title_size, max_w);
            let mut ty = y + 36;
            for line in lines.iter() {
                self.cover_draw_text(canvas, x + margin, ty, line, title_size, G_INK);
                ty += line_h;
            }
            return;
        }

        let (wm_size, wm_top, wm_right, title_size, line_h, title_top, max_lines) = if large {
            (cv::WATERMARK_LARGE, 2i32, 6i32, cv::TITLE_LARGE, 46i32, 190i32, 3usize)
        } else {
            (cv::WATERMARK_SMALL, 2i32, 4i32, cv::TITLE_SMALL, 22i32, 78i32, 2usize)
        };
        self.cover_draw_watermark(canvas, x, y, w, h, &wm, wm_size, 204, wm_right, wm_top, false);

        let max_w = (w - margin * 2).max(24);
        let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
        if lines.is_empty() { lines.push("无题".to_string()); }
        self.cover_ellipsize(&mut lines, use_ui, max_lines, title_size, max_w);
        let mut ty = y + title_top;
        for line in lines.iter() {
            self.cover_draw_text(canvas, x + margin, ty, line, title_size, G_INK);
            ty += line_h;
        }
        // 书名下方短横线 + 作者（灰色小字）
        let last_top = ty - line_h;
        let rule_y = last_top + title_size as i32 + if large { 14 } else { 8 };
        let rule_w = if large { 28 } else { 14 };
        let rule_h = if large { 2 } else { 1 };
        canvas.fill_rect(x + margin, rule_y, rule_w, rule_h, G_MUTED);
        let author_clean = clean_book_author(&book.author);
        let author_size = if large { cv::AUTHOR_LARGE } else { cv::AUTHOR_SMALL };
        let author = self.cover_fit(&author_clean, author_size, max_w);
        let author_y = rule_y + rule_h + if large { 12 } else { 6 };
        self.cover_draw_text(canvas, x + margin, author_y, &author, author_size, G_MUTED);
        // 格式由统一的 draw_format_tile 在封面右下角绘制
    }

    /// 只保留前 max_lines 行；被截断时给最后一行加省略号并裁到 max_w 内。
    fn ellipsize_lines(font: &mut FontCtx, lines: &mut Vec<String>, max_lines: usize, size: u32, max_w: i32) {
        if lines.len() <= max_lines { return; }
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let mut chars: Vec<char> = last.chars().collect();
            loop {
                let mut candidate: String = chars.iter().collect();
                candidate.push('…');
                if chars.is_empty() || font.text_width(&candidate, size) <= max_w.max(1) as usize {
                    *last = candidate;
                    break;
                }
                chars.pop();
            }
        }
    }

    /// 按当前适配方式绘制 PDF 整页图到指定视口，并在适合宽度/原始尺寸时应用平移偏移。
    #[allow(clippy::too_many_arguments)]
    fn draw_pdf_page_clipped(&mut self, canvas: &mut Canvas, book_id: &str, marker: &(String, usize, usize), vx: i32, vy: i32, vw: i32, vh: i32) -> bool {
        let (hash, marker_w, marker_h) = marker;
        let (src_w, src_h) = self.store.image_dimensions(book_id, hash).unwrap_or((*marker_w, *marker_h));
        let iw = src_w.max(1) as f32;
        let ih = src_h.max(1) as f32;
        let (dw, dh) = Self::pdf_fit_dims(iw, ih, vw, vh, self.pdf_cfg.fit_mode);
        // 目标渲染尺寸按物理屏幕像素计算（逻辑画布经 canvas.scale 缩放）；原始尺寸模式不做自动重渲染
        if self.pdf_cfg.fit_mode != 2 {
            let tw = (dw as f32 * canvas.scale).round() as i32;
            let th = (dh as f32 * canvas.scale).round() as i32;
            self.maybe_request_pdf_rerender(book_id, hash, tw, th, iw, ih, false);
        }
        let (min_x, max_x) = if dw > vw { (vw - dw, 0) } else { (0, 0) };
        let (min_y, max_y) = if dh > vh { (vh - dh, 0) } else { (0, 0) };
        let base_x = if dw <= vw { vx + (vw - dw) / 2 } else { vx };
        let base_y = if dh <= vh { vy + (vh - dh) / 2 } else { vy };
        let px = base_x + self.pdf_pan_x.clamp(min_x, max_x);
        let py = base_y + self.pdf_pan_y.clamp(min_y, max_y);
        self.draw_chapter_image_clipped(canvas, book_id, hash, px, py, dw, dh, Some((vx, vy, vw, vh)))
    }

    /// 懒加载并绘制章节内嵌图片；按目标尺寸缓存缩放结果，避免每次渲染重复双线性缩放。
    /// 返回 true 表示真实图片已绘制，false 表示图片缺失/尺寸无效而绘制了占位。
    fn draw_chapter_image(&mut self, canvas: &mut Canvas, book_id: &str, hash: &str, x: i32, y: i32, dw: i32, dh: i32) -> bool {
        self.draw_chapter_image_clipped(canvas, book_id, hash, x, y, dw, dh, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_chapter_image_clipped(&mut self, canvas: &mut Canvas, book_id: &str, hash: &str, x: i32, y: i32, dw: i32, dh: i32, clip: Option<(i32, i32, i32, i32)>) -> bool {
        if dw <= 0 || dh <= 0 { return false; }
        let key = format!("{}/{}", book_id, hash);
        // 直接缩放到物理像素目标（物理屏小于 1272 逻辑宽时避免逻辑像素缩放后再被 canvas 二次重采样）
        let (_, _, pw_t, ph_t) = canvas.phys_rect(x, y, dw, dh);
        let (tw, th) = (pw_t.max(1) as usize, ph_t.max(1) as usize);
        let skey = format!("{}/{}/{}x{}", book_id, hash, tw, th);
        if self.scaled_images.contains_key(&skey) {
            lru_touch(&mut self.scaled_image_lru, &skey);
        } else {
            if self.chapter_images.contains_key(&key) {
                lru_touch(&mut self.chapter_image_lru, &key);
            } else {
                let img = self.store.load_chapter_image(book_id, hash);
                lru_insert(&mut self.chapter_images, &mut self.chapter_image_lru, key.clone(), img, CHAPTER_IMAGE_CACHE_CAP);
            }
            let scaled = self.chapter_images.get(&key).and_then(|o| o.as_ref()).map(|img| img.resize_bilinear(tw, th));
            if let Some(s) = scaled {
                lru_insert(&mut self.scaled_images, &mut self.scaled_image_lru, skey.clone(), s, SCALED_IMAGE_CACHE_CAP);
            }
        }
        let invert = self.config.dark_mode;
        if let Some(simg) = self.scaled_images.get(&skey) {
            // 正文图片直接融入纸面，不加边框轮廓；simg 已按目标物理像素缩放，
            // 这里按逻辑矩形调用 blit_scaled（内部同尺寸走 1:1 拷贝，避免再次被 canvas.scale 缩小）
            if let Some(c) = clip {
                image::blit_scaled_clip(canvas, simg, x, y, dw, dh, invert, c);
            } else {
                image::blit_scaled(canvas, simg, x, y, dw, dh, invert);
            }
            true
        } else {
            let (px, py, pw, ph) = match clip {
                Some((cx, cy, cw, ch)) => {
                    let x0 = x.max(cx);
                    let y0 = y.max(cy);
                    let x1 = (x + dw).min(cx + cw);
                    let y1 = (y + dh).min(cy + ch);
                    if x1 <= x0 || y1 <= y0 { return false; }
                    (x0, y0, x1 - x0, y1 - y0)
                }
                None => (x, y, dw, dh),
            };
            canvas.fill_round_rect(px, py, pw, ph, 10, G_SURFACE_ALT);
            let msg = if self.reader_book_is_pdf() {
                let page_no = self.reader.as_ref().map(|r| r.chapter + 1).unwrap_or(1);
                format!("正在渲染第 {} 页…", page_no)
            } else {
                "[图片]".to_string()
            };
            let sz = FS_BODY;
            let tw = self.ui_text_width(&msg, sz) as i32;
            if pw >= tw + 8 && ph >= sz as i32 {
                self.ui_draw_text(canvas, px + (pw - tw) / 2, py + (ph - sz as i32) / 2, &msg, sz, G_MUTED);
            }
            false
        }
    }

    pub(crate) fn draw_button(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, active: bool) {
        if active {
            canvas.fill_rect(x, y, w, h, 0);
            self.draw_centered_text(canvas, x, y, w, h, label, size, 255);
        } else {
            canvas.fill_rect(x, y, w, h, G_SURFACE_ALT);
            canvas.frame_rect(x, y, w, h, 2, G_BORDER);
            self.draw_centered_text(canvas, x, y, w, h, label, size, G_INK);
        }
    }


    /// 二级页面统一底部「返回」按钮（左下角 260×80）
    pub(crate) fn draw_bottom_back(&mut self, canvas: &mut Canvas) {
        self.draw_button(canvas, BACK_BTN_X, BACK_BTN_Y, BACK_BTN_W, BACK_BTN_H, "返回", FS_CONTROL, false);
    }

    pub(crate) fn bottom_back_hit(&self, x: i32, y: i32) -> bool {
        x >= BACK_BTN_X && x < BACK_BTN_X + BACK_BTN_W && y >= BACK_BTN_Y && y < BACK_BTN_Y + BACK_BTN_H
    }

    /// 底部行信息（页码等）：优先在左右按钮之间的空白区域水平居中；超宽时按空白宽度省略，避免与按钮重叠。
    pub(crate) fn draw_bottom_info(&mut self, canvas: &mut Canvas, text: &str, size: u32, color: u8, left_end: i32, right_start: i32, row_y: i32, row_h: i32) {
        if text.is_empty() { return; }
        let cy = row_y + row_h / 2;
        let l = left_end.max(56);
        let r = right_start.min(sw() - 56);
        let gap = (r - l).max(0);
        // 左侧没有按钮/内容时靠最左边
        if left_end <= 56 {
            let shown = self.ui_fit_text(text, size, (sw() - 112).max(80));
            self.ui_draw_text_ink(canvas, 56, cy, &shown, size, color);
            return;
        }
        let max_w = (gap - 16).max(80);
        let shown = self.ui_fit_text(text, size, max_w);
        let w = self.ui_ink_width(&shown, size);
        let cx = if gap >= w + 16 { (l + r) / 2 } else { sw() / 2 };
        self.ui_draw_text_ink(canvas, cx - w / 2, cy, &shown, size, color);
    }

    pub(crate) fn render_header(&mut self, canvas: &mut Canvas, title: &str, info: &str) {
        self.render_header_ex(canvas, title, info, FS_META);
    }

    /// 带页码等关键信息的页头：右侧信息使用更大字号，仍按剩余宽度省略避免挤压标题。
    pub(crate) fn render_header_with_info_size(&mut self, canvas: &mut Canvas, title: &str, info: &str, info_size: u32) {
        self.render_header_ex(canvas, title, info, info_size);
    }

    /// 顶层页面（发现 / 搜索 / 我的）左上角品牌头：直接复用底部导航栏同款图标（指南针 / 放大镜 / 人像），
    /// 放大到 68×68 纯墨线落在白底上，无文字、无黑色底框（V6 方案）；在 96px 页眉内垂直居中。
    fn draw_brand_header(&mut self, canvas: &mut Canvas, icon: Icon) {
        draw_icon(canvas, icon, 46, 14, 68, 0);
    }

    fn render_brand_header(&mut self, canvas: &mut Canvas, icon: Icon, info: &str) {
        self.draw_brand_header(canvas, icon);
        if !info.is_empty() {
            // 图标与右侧信息同处页头中线，保证不同字号下视觉中心一致
            self.ui_draw_text_ink_right(canvas, sw() - 48, HEADER_H / 2, info, FS_META, G_MUTED_SOFT);
        }
        canvas.fill_rect(0, HEADER_H - 3, sw(), 3, G_BORDER_SOFT);
    }

    fn render_header_ex(&mut self, canvas: &mut Canvas, title: &str, info: &str, info_size: u32) {
        let tx = 48;
        let cy = HEADER_H / 2;
        // 标题可能带书源名/书名/搜索词等动态内容：UI 子集字体缺字时回退正文字体
        let title_w = if self.ui_font.supports_all(title) { self.ui_font.text_width(title, FS_TITLE) as i32 } else { self.ui_text_width(title, FS_TITLE) as i32 };
        // 标题与右侧信息统一按墨迹中心线对齐，避免大小字号混排高低错位
        self.ui_draw_text_ink(canvas, tx, cy, title, FS_TITLE, G_INK);
        if !info.is_empty() {
            // 右侧统计/总数文案超长时按剩余宽度截断，避免与左侧标题挤压
            let max_info_w = (sw() - 48 - 48 - title_w - 24).max(120);
            let info_show = self.ui_fit_text(info, info_size, max_info_w);
            self.ui_draw_text_ink_right(canvas, sw() - 48, cy, &info_show, info_size, G_MUTED_SOFT);
        }
        canvas.fill_rect(0, HEADER_H - 3, sw(), 3, G_BORDER_SOFT);
    }

    fn render_nav(&mut self, canvas: &mut Canvas, active: usize) {
        // 导航栏整体为浅灰次级面，选中项浮起白色胶囊
        canvas.fill_rect(0, NAV_Y + 3, sw(), NAV_H - 3, G_SURFACE_ALT);
        canvas.fill_rect(0, NAV_Y, sw(), 3, 170);
        let w = sw() / 4;
        // 以导航栏浅灰区域（不含顶线）的几何中心为基准
        let center_y = NAV_Y + 3 + (NAV_H - 3) / 2;
        let pill_w = 160i32; let pill_h = 112i32;
        let pill_y = center_y - pill_h / 2;
        let icon_size = 46i32;
        let label_size = FS_BODY;
        // 图标与文字按实际墨迹高度 + 随档位放大的间距整体居中，避免大字号时贴得过近
        let label_ink_h = NAV_LABELS.iter().map(|l| {
            let (_, _, mn, mx) = self.ui_font.measure_ink(l, label_size);
            (mx - mn).max(1)
        }).max().unwrap_or(1);
        let gap = (10.0 * self.ui_font.scale).round().max(8.0) as i32;
        let content_h = icon_size + gap + label_ink_h;
        let icon_top = center_y - content_h / 2;
        let label_center_y = icon_top + icon_size + gap + label_ink_h / 2;
        for i in 0..4 {
            let x = i as i32 * w;
            let cw = if i == 3 { sw() - x } else { w };
            let on = i == active;
            let color = if on { G_INK } else { G_MUTED };
            let pill_x = x + (cw - pill_w) / 2;
            if on {
                canvas.fill_round_rect(pill_x, pill_y + 3, pill_w, pill_h, 20, G_SHADOW);
                canvas.fill_round_rect(pill_x, pill_y, pill_w, pill_h, 20, 255);
                canvas.stroke_round_rect(pill_x, pill_y, pill_w, pill_h, 20, 3.0, 170);
                canvas.fill_rect(x + cw / 2 - 38, NAV_Y, 76, 6, 0);
            }
            draw_icon(canvas, NAV_ICONS[i], x + (cw - icon_size) / 2, icon_top, icon_size, color);
            let (_, ink_w, _, _) = self.ui_font.measure_ink(NAV_LABELS[i], label_size);
            self.ui_font.draw_text_ink_left_center_y(canvas, x + (cw - ink_w) / 2, label_center_y, NAV_LABELS[i], label_size, color);
        }
    }

    pub(crate) fn draw_star_icon(&self, canvas: &mut Canvas, cx: i32, cy: i32, r: i32, filled: bool) {
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(10);
        for i in 0..10 {
            let ang = -std::f32::consts::PI / 2.0 + i as f32 * std::f32::consts::PI / 5.0;
            let rad = if i % 2 == 0 { r as f32 } else { r as f32 * 0.45 };
            pts.push((cx as f32 + rad * ang.cos(), cy as f32 + rad * ang.sin()));
        }
        if filled {
            canvas.fill_polygon(&pts, G_INK);
        } else {
            canvas.fill_polygon(&pts, 150);
            let mut inner: Vec<(f32, f32)> = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::PI / 2.0 + i as f32 * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { r as f32 * 0.55 } else { r as f32 * 0.24 };
                inner.push((cx as f32 + rad * ang.cos(), cy as f32 + rad * ang.sin()));
            }
            canvas.fill_polygon(&inner, 255);
        }
    }

    pub(crate) fn draw_sheet_row(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, selected: bool) {
        if selected {
            canvas.fill_round_rect(x, y, w, h, 14, 0);
            self.ui_draw_text_ink(canvas, x + 24, y + h / 2, label, FS_BODY, 255);
        } else {
            self.ui_draw_text_ink(canvas, x + 24, y + h / 2, label, FS_BODY, G_INK);
        }
        canvas.fill_rect(x + 16, y + h - 2, w - 32, 2, G_BORDER_SOFT);
    }

    /// 首页「书库」模式（样式 C）：左侧分类/收藏夹栏 + 右侧搜索/排序/筛选 + 紧凑列表
    fn render_shelf_lib(&mut self, canvas: &mut Canvas) {
        let base = self.shelf_lib_base();
        let books = self.shelf_lib_books();
        let pages = ((books.len() + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1);
        if self.shelf_page >= pages { self.shelf_page = pages - 1; }
        // 左侧分类栏
        canvas.fill_rect(0, 110, SHELF_CAT_W, NAV_Y - 110, 244);
        canvas.fill_rect(SHELF_CAT_W - 2, 110, 2, NAV_Y - 110, G_BORDER_SOFT);
        let items = self.shelf_sidebar_items(&base);
        // 二级分类左侧细引导线（本机分类 1..5 / BookOrbit 分类 20..24）
        let sub_first = items.iter().filter(|(_, _, k, _, _, _)| (1..=5).contains(k) || (20..=24).contains(k)).map(|it| it.0).min();
        let sub_last = items.iter().filter(|(_, _, k, _, _, _)| (1..=5).contains(k) || (20..=24).contains(k)).map(|it| it.0 + it.1).max();
        if let (Some(a), Some(b)) = (sub_first, sub_last) {
            if b > a + 24 { canvas.fill_rect(20, a + 8, 2, b - a - 16, G_BORDER_SOFT); }
        }
        for (iy, ih, kind, name, label, n) in items {
            if kind == 255 {
                canvas.fill_rect(20, iy + ih / 2, SHELF_CAT_W - 40, 2, G_BORDER_SOFT);
                continue;
            }
            if kind == 254 {
                self.ui_draw_text_ink(canvas, 22, iy + ih / 2, &label, FS_META, G_MUTED);
                if n > 0 {
                    let txt = format!("{} 本", n);
                    let w = self.ui_text_width(&txt, FS_META ) as i32;
                    self.ui_draw_text_ink(canvas, SHELF_CAT_W - 22 - w, iy + ih / 2, &txt, FS_META, G_MUTED_SOFT);
                }
                continue;
            }
            let is_sub = (1..=5).contains(&kind) || (20..=24).contains(&kind);
            let x = if is_sub { 24 } else { 8 };
            let w = if is_sub { SHELF_CAT_W - 38 } else { SHELF_CAT_W - 16 };
            let h = ih - 8;
            let ty = iy + 4;
            let selected = match kind {
                0 => self.shelf_cat_kind == 0,
                9 => self.shelf_cat_kind == 9,
                6 | 7 | 8 => self.shelf_cat_kind == kind,
                1..=4 => self.shelf_cat_kind == 9 && self.shelf_local_cat == kind && (kind != 3 || self.shelf_cat_name == name),
                20 => matches!(self.shelf_cat_kind, 6 | 7 | 8) && self.shelf_remote_kind == 0,
                21 => self.shelf_cat_kind == 8 && self.shelf_remote_kind == 1 && self.shelf_remote_id.to_string() == name.split('|').next().unwrap_or(""),
                22 => self.shelf_cat_kind == 8 && self.shelf_remote_kind == 2 && self.shelf_remote_name == name,
                23 => self.shelf_cat_kind == 8 && self.shelf_remote_kind == 3 && self.shelf_remote_name == name,
                24 => self.shelf_cat_kind == 8 && self.shelf_remote_kind == 4 && self.shelf_remote_name == name,
                _ => false,
            };
            if selected {
                canvas.fill_round_rect(x, ty, w, h, 12, 0);
            }
            let tx = x + if is_sub { 14 } else { 16 };
            let fs: u32 = if is_sub { FS_BODY } else { FS_ITEM_TITLE };
            let label_col = if selected { 255 } else if kind == 5 { G_MUTED } else if is_sub { G_INK2 } else { G_INK };
            let has_icon = kind == 6 || kind == 7 || kind == 8;
            let count_fs: u32 = FS_META;
            let icon_size = 38i32;
            let connected = if has_icon {
                match kind {
                    6 => self.fnreader_configured() && self.fnreader.status != 2,
                    7 => self.opds_configured() && self.opds.status != 2,
                    _ => self.bookorbit_configured() && self.bookorbit.status != 2,
                }
            } else { false };
            // 在线源行不再显示数量文字，只保留最右的连接状态图标；其余行仍显示计数。
            let (count_txt, cw) = if has_icon {
                (None, 0)
            } else if kind != 5 {
                let ct = n.to_string();
                let cw = self.ui_text_width(&ct, count_fs) as i32;
                (Some(ct), cw)
            } else {
                (None, 0)
            };
            // 右侧布局：在线源行仅有最右图标；其余行 [计数] 靠右。
            let label_max = if has_icon {
                w - 12 - icon_size - (tx - x) - 8
            } else if count_txt.is_some() {
                w - 16 - cw - (tx - x) - 12
            } else {
                w - 16 - (tx - x)
            };
            let label_fit = self.ui_fit_text(&label, fs, label_max.max(60));
            self.ui_draw_text_ink(canvas, tx, ty + h / 2, &label_fit, fs, label_col);
            if has_icon {
                let right = x + w - 12;
                let icon_x = right - icon_size;
                let icon_y = ty + (h - icon_size) / 2;
                if selected {
                    self.draw_conn_icon(canvas, icon_x, icon_y, icon_size, connected, 255, 0);
                } else {
                    self.draw_conn_icon(canvas, icon_x, icon_y, icon_size, connected, G_INK, 255);
                }
            } else if let Some(ct) = count_txt {
                self.ui_draw_text_ink(canvas, x + w - 16 - cw, ty + h / 2, &ct, count_fs, if selected { 225 } else { G_MUTED });
            }
        }
        // 飞牛书库未配置：主区显示未连接引导页（第 ④ 步）
        if self.shelf_cat_kind == 6 && !self.fnreader_configured() {
            self.render_fnreader_guide(canvas);
            return;
        }
        // 飞牛书库（已配置）：状态行 + 列表 + 底部「同步书架」栏（第 ⑤ 步）
        if self.shelf_cat_kind == 6 {
            self.render_fnreader_lib(canvas);
            return;
        }
        // OPDS书库：未配置引导页 / 已配置列表
        if self.shelf_cat_kind == 7 && !self.opds_configured() {
            self.render_opds_guide(canvas);
            return;
        }
        if self.shelf_cat_kind == 7 {
            self.render_opds_lib(canvas);
            return;
        }
        // BookOrbit 书库：未配置引导页 / 已配置列表
        if self.shelf_cat_kind == 8 && !self.bookorbit_configured() {
            self.render_bookorbit_guide(canvas);
            return;
        }
        if self.shelf_cat_kind == 8 {
            self.render_bookorbit_lib(canvas);
            return;
        }
        // 搜索框
        canvas.fill_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 246);
        canvas.stroke_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, Icon::Search, SHELF_MAIN_X + 18, 140, 36, G_MUTED);
        let editing_shelf_search = self.keyboard.open && self.keyboard_target == KeyboardTarget::ShelfSearch;
        let q0 = if editing_shelf_search { self.ime.display() } else { self.shelf_search.clone() };
        if editing_shelf_search {
            canvas.stroke_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 2.0, G_INK);
        }
        let max_w = (SHELF_MAIN_R - SHELF_MAIN_X) - 64 - 100;
        if q0.trim().is_empty() {
            self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, "搜索书名 / 作者 / 文件名", FS_BODY, G_MUTED);
            if editing_shelf_search {
                self.ui_draw_input_text(canvas, SHELF_MAIN_X + 64, 158, "", 0, FS_CONTROL, max_w.max(80), G_INK);
            }
        } else {
            if editing_shelf_search {
                let cur = self.ime.display_cursor();
                self.ui_draw_input_text(canvas, SHELF_MAIN_X + 64, 158, &q0, cur, FS_CONTROL, max_w.max(80), G_INK);
            } else {
                let shown = self.ui_fit_text(&q0, FS_BODY, max_w.max(80));
                self.ui_draw_text_ink(canvas, SHELF_MAIN_X + 64, 158, &shown, FS_BODY, G_INK);
            }
            let cw = self.ui_text_width("清空", FS_CONTROL ) as i32;
            self.ui_draw_text_ink(canvas, SHELF_MAIN_R - 20 - cw, 158, "清空", FS_CONTROL, G_MUTED);
        }
        // 排序 / 筛选 / 管理
        let sort_idx = (self.shelf_sort as usize).min(SHELF_SORTS.len() - 1);
        let sort_label = format!("排序 · {}", SHELF_SORTS[sort_idx]);
        self.draw_button(canvas, SHELF_MAIN_X, 208, 360, 64, &sort_label, FS_CONTROL, false);
        let flt_label = if self.shelf_status == 0 && self.shelf_fmt == 0 {
            "筛选 · 全部".to_string()
        } else if self.shelf_status != 0 {
            format!("筛选 · {}", SHELF_STATUS_OPTS[(self.shelf_status as usize).min(SHELF_STATUS_OPTS.len() - 1)])
        } else {
            format!("筛选 · {}", SHELF_FMT_OPTS[(self.shelf_fmt as usize).min(SHELF_FMT_OPTS.len() - 1)])
        };
        self.draw_button(canvas, SHELF_MAIN_X + 376, 208, 320, 64, &flt_label, FS_CONTROL, false);
        let manage_label = if self.shelf_manage { "完成" } else { "管理" };
        self.draw_button(canvas, SHELF_MAIN_R - 160, 208, 160, 64, manage_label, FS_CONTROL, self.shelf_manage);
        // 列表
        if books.is_empty() {
            let msg = if !self.shelf_search.trim().is_empty() { "没有找到匹配的书籍" } else { "这个分类下没有书" };
            let area_h = (BOTTOM_ROW_Y - 16 - 280).max(80);
            self.ui_draw_text_centered(canvas, SHELF_MAIN_X, 280, SHELF_MAIN_R - SHELF_MAIN_X, area_h, msg, FS_TITLE, 85);
        } else {
            for i in 0..SHELF_LIB_ROWS {
                let idx = self.shelf_page * SHELF_LIB_ROWS + i;
                if idx >= books.len() { break; }
                let b = books[idx].clone();
                let manage = self.shelf_manage;
                let selected = manage && self.shelf_selected.contains(&b.id);
                let y = SHELF_LIB_Y0 + i as i32 * SHELF_LIB_STEP;
                draw_ui_card(canvas, SHELF_MAIN_X, y, SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H, G_BORDER, 2.0);
                if selected {
                    canvas.stroke_round_rect(SHELF_MAIN_X, y, SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H, Canvas::ui_radius(SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H), 3.0, G_INK);
                }
                let pct = self.book_percent(&b);
                let shift = if manage { 54 } else { 0 };
                if manage {
                    let bx = SHELF_MAIN_X + 20;
                    let by = y + (SHELF_LIB_ROW_H - 40) / 2;
                    if selected {
                        canvas.fill_round_rect(bx, by, 40, 40, 8, 0);
                        draw_icon(canvas, Icon::Check, bx + 6, by + 6, 28, 255);
                    } else {
                        canvas.stroke_round_rect(bx, by, 40, 40, 8, 2.5, G_BORDER);
                    }
                }
                self.draw_cover_box(canvas, SHELF_MAIN_X + SHELF_LIB_COVER_X + shift, y + SHELF_LIB_COVER_Y, SHELF_LIB_COVER_W, SHELF_LIB_COVER_H, &b);
                let tx = SHELF_MAIN_X + SHELF_LIB_TEXT_DX + shift;
                let text_max = if manage { SHELF_LIB_TEXT_MAX_MANAGE } else { SHELF_LIB_TEXT_MAX };
                let fnr_b = self.is_fnreader_book(&b);
                let opds_b = self.is_opds_book(&b);
                let bo_b = self.is_bookorbit_book(&b);
                let is_remote = fnr_b || opds_b || bo_b;
                let downloaded = !b.source_path.trim().is_empty() && std::path::Path::new(&b.source_path).is_file();
                let badge = if self.shelf_cat_kind == 0 {
                    let (badge, filled) = if fnr_b { ("飞牛书库", false) } else if opds_b { ("OPDS书库", false) } else if bo_b { ("BookOrbit", false) } else { ("本机", true) };
                    let bw = self.ui_ink_width(badge, FS_META) + 26;
                    Some((badge, filled, bw))
                } else { None };
                let bt = clean_book_title(&b.title);
                let title = self.ui_fit_text(&bt, FS_ITEM_TITLE, text_max);
                let title_col = if manage && !selected { G_MUTED } else { G_INK };
                // 右侧文字按封面纵向范围统一排布：书名独占第一行，来源标签移到副信息行首，底部进度行与阅读按钮对齐
                let title_h = self.ui_ink_height(&title, FS_ITEM_TITLE).max(1);
                let top_cy = y + 18 + title_h / 2;
                let bottom_cy = y + 173;
                self.ui_draw_text_ink(canvas, tx, top_cy, &title, FS_ITEM_TITLE, title_col);
                let cat_s = if is_remote { String::new() } else if b.category.trim().is_empty() { "未分类".to_string() } else { truncate(b.category.trim(), 12) };
                let author = format!("{} · ", truncate(&clean_book_author(&b.author), 14));
                let tail = if (opds_b || bo_b) && !downloaded {
                    "需下载".to_string()
                } else if b.chapter_count > 0 {
                    format!("{} 章", b.chapter_count)
                } else {
                    "未解析".to_string()
                };
                let meta_raw = if cat_s.is_empty() {
                    format!("{}{}", author, tail)
                } else {
                    format!("{}{} · {}", author, cat_s, tail)
                };
                // 来源标签靠右并与底部「阅读」按钮右边缘对齐；副信息从左起排并避让标签
                let badge_w = badge.map(|(_, _, bw)| bw).unwrap_or(0);
                let right_edge = if manage { tx + text_max } else { 1064 + 132 };
                let meta_max = if badge_w > 0 { (right_edge - tx - badge_w - 12).max(120) } else { text_max };
                let meta = self.ui_fit_text(&meta_raw, FS_META, meta_max);
                let row1_bottom = top_cy + title_h / 2;
                let bottom_top = bottom_cy - 25;
                let meta_cy = (row1_bottom + bottom_top) / 2;
                self.ui_draw_text_ink(canvas, tx, meta_cy, &meta, FS_META, G_MUTED);
                if let Some((bd, filled, bw)) = badge {
                    let meta_h = self.ui_ink_height(&meta, FS_META).max(1);
                    let badge_h = (meta_h + 10).max(self.ui_ink_height(bd, FS_META) + 14).max(32);
                    let bx = right_edge - bw;
                    let by = meta_cy - badge_h / 2;
                    let rad = badge_h / 2;
                    if filled {
                        canvas.fill_round_rect(bx, by, bw, badge_h, rad, 0);
                        self.ui_draw_text_ink(canvas, bx + 13, meta_cy, bd, FS_META, 255);
                    } else {
                        canvas.fill_round_rect(bx, by, bw, badge_h, rad, 255);
                        canvas.stroke_round_rect(bx, by, bw, badge_h, rad, 2.0, G_INK2);
                        self.ui_draw_text_ink(canvas, bx + 13, meta_cy, bd, FS_META, G_INK);
                    }
                }
                let bar_w = 210i32;
                let bar_y = bottom_cy - 4;
                canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
                canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
                let plabel = if pct >= 100 { "已读完".to_string() } else if pct > 0 { format!("已读 {}%", pct) } else { "未读".to_string() };
                let btn_x = 1064;
                let pill_w = 150i32;
                let has_pill = !manage && !b.collection.trim().is_empty();
                let pill_x = btn_x - 16 - pill_w;
                let label_x = tx + bar_w + 14;
                let label_max = if manage {
                    (tx + text_max - label_x).max(60)
                } else if has_pill {
                    (pill_x - 16 - label_x).max(60)
                } else {
                    (btn_x - 16 - label_x).max(60)
                };
                let plabel_fit = self.ui_fit_text(&plabel, FS_META, label_max);
                self.ui_draw_text_ink(canvas, label_x, bottom_cy, &plabel_fit, FS_META, G_MUTED);
                if !manage {
                    if has_pill {
                        canvas.fill_round_rect(pill_x, bottom_cy - 20, pill_w, 40, 20, 255);
                        canvas.stroke_round_rect(pill_x, bottom_cy - 20, pill_w, 40, 20, 2.0, G_BORDER_SOFT);
                        let raw = format!("收藏夹：{}", b.collection.trim());
                        let lbl = self.ui_fit_text(&raw, FS_META, pill_w - 20);
                        self.ui_draw_text_ink(canvas, pill_x + 12, bottom_cy, &lbl, FS_META, G_MUTED);
                    }
                    self.draw_star_icon(canvas, 1172, top_cy, 22, b.favorite);
                    let need_dl = (opds_b || bo_b) && !downloaded;
                    self.draw_button(canvas, btn_x, y + 148, 132, 50, if need_dl { "下载" } else { "阅读" }, FS_CONTROL, true);
                }
            }
        }
        // 底部操作栏：普通模式为导入书籍；管理模式为全选 / 移出书架 / 删除文件
        let next_x = SHELF_MAIN_R - 184;
        let prev_x = next_x - 16 - 184;
        if self.shelf_manage {
            let sel_n = self.shelf_selected.len();
            let bw = 132i32;
            let bgap = 8i32;
            let page_books: Vec<&Book> = books.iter().skip(self.shelf_page * SHELF_LIB_ROWS).take(SHELF_LIB_ROWS).collect();
            let all_sel = !page_books.is_empty() && page_books.iter().all(|b| self.shelf_selected.contains(&b.id));
            let all_label = if all_sel { "取消全选" } else { "全选" };
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, bw, BOTTOM_ROW_H, all_label, FS_CONTROL, false);
            self.draw_button(canvas, SHELF_MAIN_X + bw + bgap, BOTTOM_ROW_Y, bw, BOTTOM_ROW_H, &format!("移出 {}", sel_n), FS_CONTROL, sel_n > 0);
            self.draw_button(canvas, SHELF_MAIN_X + (bw + bgap) * 2, BOTTOM_ROW_Y, bw, BOTTOM_ROW_H, &format!("删除 {}", sel_n), FS_CONTROL, sel_n > 0);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("{}/{}", self.shelf_page + 1, pages);
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + (bw + bgap) * 3 - bgap, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        } else {
            self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, 216, BOTTOM_ROW_H, "导入书籍", FS_CONTROL, false);
            self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页", self.shelf_page + 1, pages);
            // 在「导入书籍」与「上一页」之间的空白区域居中
            self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, SHELF_MAIN_X + 216, prev_x, BOTTOM_ROW_Y, BOTTOM_ROW_H);
        }
    }

    pub(crate) fn tap_shelf_lib(&mut self, x: i32, y: i32) {
        // 飞牛书库主区：搜索框 / 状态行 / 列表 / 底部栏统一交给 tap_fnreader_lib，
        // 避免状态行「同步」(x 700..820, y 208..272) 先命中通用「排序/筛选/管理」按钮区而弹出筛选面板。
        if (self.shelf_cat_kind == 6 || self.shelf_cat_kind == 7 || self.shelf_cat_kind == 8) && x >= SHELF_CAT_W {
            match self.shelf_cat_kind {
                6 => {
                    if self.fnreader_configured() { self.tap_fnreader_lib(x, y); }
                    else if x >= 566 && x <= 974 && y >= 630 && y <= 714 { self.open_fnreader_settings(); }
                }
                7 => {
                    if self.opds_configured() { self.tap_opds_lib(x, y); }
                    else if x >= 566 && x <= 974 && y >= 630 && y <= 714 { self.open_opds_settings(); }
                }
                _ => {
                    if self.bookorbit_configured() { self.tap_bookorbit_lib(x, y); }
                    else if x >= 566 && x <= 974 && y >= 630 && y <= 714 { self.open_bookorbit_settings(); }
                }
            }
            return;
        }
        // 搜索框 / 清空
        if y >= 122 && y <= 194 && x >= SHELF_MAIN_X && x <= SHELF_MAIN_R {
            if !self.shelf_search.trim().is_empty() && x >= SHELF_MAIN_R - 110 {
                self.shelf_search.clear();
                self.shelf_page = 0;
                self.flash = true;
                return;
            }
            self.ime.clear();
            self.open_keyboard(KeyboardTarget::ShelfSearch);
            return;
        }
        // 排序 / 筛选 / 管理
        if y >= 208 && y <= 272 {
            if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 360 {
                self.shelf_sheet = Some(ShelfSheet::Sort);
                self.flash = true;
                return;
            }
            if x >= SHELF_MAIN_X + 376 && x < SHELF_MAIN_X + 696 {
                self.shelf_sheet = Some(ShelfSheet::Filter);
                self.flash = true;
                return;
            }
            if x >= SHELF_MAIN_R - 160 && x <= SHELF_MAIN_R {
                self.shelf_manage = !self.shelf_manage;
                if !self.shelf_manage { self.shelf_selected.clear(); }
                self.shelf_sheet = None;
                self.message.clear();
                self.flash = true;
                return;
            }
        }
        // 左侧来源/分类栏
        if x < SHELF_CAT_W {
            if y < 124 { return; }
            let base = self.shelf_lib_base();
            let items = self.shelf_sidebar_items(&base);
            for (iy, ih, kind, name, _label, _n) in items {
                if y >= iy && y < iy + ih {
                    match kind {
                        0 => {
                            self.shelf_cat_kind = 0;
                            self.shelf_local_cat = 0;
                            self.shelf_cat_name.clear();
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.message.clear();
                            self.flash = true;
                        }
                        9 => {
                            self.shelf_cat_kind = 9;
                            self.shelf_local_cat = 0;
                            self.shelf_cat_name.clear();
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.message.clear();
                            self.flash = true;
                        }
                        1 | 2 | 3 | 4 => {
                            self.shelf_cat_kind = 9;
                            self.shelf_local_cat = kind;
                            self.shelf_cat_name = if kind == 3 { name } else { String::new() };
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.message.clear();
                            self.flash = true;
                        }
                        5 => {
                            self.open_category_manage();
                        }
                        6 => {
                            self.shelf_cat_kind = 6;
                            self.shelf_cat_name.clear();
                            self.shelf_local_cat = 0;
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.shelf_manage = false;
                            self.shelf_selected.clear();
                            self.message.clear();
                            self.flash = true;
                            if self.fnreader_configured()
                                && self.pending.is_none()
                                && !self.fnreader.loading
                                && (self.fnreader_book_count() == 0 || self.fnreader.config.last_sync == 0)
                            {
                                self.start_fnreader_sync();
                            }
                        }
                        7 => {
                            self.shelf_cat_kind = 7;
                            self.shelf_cat_name.clear();
                            self.shelf_local_cat = 0;
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.shelf_manage = false;
                            self.shelf_selected.clear();
                            self.message.clear();
                            self.flash = true;
                            if self.opds_configured()
                                && self.pending.is_none()
                                && !self.opds.loading
                                && (self.opds_book_count() == 0 || self.opds.config.last_sync == 0)
                            {
                                self.start_opds_sync();
                            }
                        }
                        8 => {
                            self.shelf_cat_kind = 8;
                            self.shelf_cat_name.clear();
                            self.shelf_local_cat = 0;
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.shelf_manage = false;
                            self.shelf_selected.clear();
                            self.message.clear();
                            self.flash = true;
                            if self.bookorbit_configured()
                                && self.pending.is_none()
                                && !self.bookorbit.loading
                                && (self.bookorbit_book_count() == 0 || self.bookorbit.config.last_sync == 0)
                            {
                                self.start_bookorbit_sync();
                            }
                        }
                        20 => {
                            self.shelf_remote_kind = 0;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name.clear();
                            self.shelf_page = 0;
                            self.message.clear();
                            self.flash = true;
                        }
                        21 => {
                            self.shelf_remote_kind = 1;
                            let mut sp = name.splitn(2, '|');
                            self.shelf_remote_id = sp.next().unwrap_or("").parse().unwrap_or(0);
                            self.shelf_remote_name = sp.next().unwrap_or("").to_string();
                            self.shelf_page = 0;
                            self.message.clear();
                            self.flash = true;
                        }
                        22 | 23 | 24 => {
                            self.shelf_remote_kind = kind - 20;
                            self.shelf_remote_id = 0;
                            self.shelf_remote_name = name;
                            self.shelf_page = 0;
                            self.message.clear();
                            self.flash = true;
                        }
                        _ => {}
                    }
                    return;
                }
            }
            return;
        }
        // 底部操作栏：管理模式为全选 / 移出书架 / 删除文件；普通模式为导入书籍
        let next_x = SHELF_MAIN_R - 184;
        let prev_x = next_x - 16 - 184;
        if y >= BOTTOM_ROW_Y && y < BOTTOM_ROW_Y + BOTTOM_ROW_H {
            if self.shelf_manage {
                let bw = 132i32;
                let bgap = 8i32;
                if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + bw {
                    let books = self.shelf_lib_books();
                    let ids: Vec<String> = books.iter().skip(self.shelf_page * SHELF_LIB_ROWS).take(SHELF_LIB_ROWS).map(|b| b.id.clone()).collect();
                    let all_sel = !ids.is_empty() && ids.iter().all(|id| self.shelf_selected.contains(id));
                    if all_sel {
                        for id in &ids { self.shelf_selected.remove(id); }
                    } else {
                        for id in ids { self.shelf_selected.insert(id); }
                    }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                if x >= SHELF_MAIN_X + bw + bgap && x < SHELF_MAIN_X + bw + bgap + bw {
                    let ids: Vec<String> = self.books.iter().filter(|b| self.shelf_selected.contains(&b.id)).map(|b| b.id.clone()).collect();
                    if ids.is_empty() {
                        self.message = "请先勾选要移出的书籍".to_string();
                        self.flash = true;
                    } else {
                        self.dialog = Some(Dialog {
                            text: format!("移出书架所选 {} 本？", ids.len()),
                            detail: "仅从书架移除，不会删除原文件".to_string(),
                            action: DialogAction::RemoveBooks(ids),
                        });
                        self.flash = false;
                    }
                    return;
                }
                if x >= SHELF_MAIN_X + (bw + bgap) * 2 && x < SHELF_MAIN_X + (bw + bgap) * 2 + bw {
                    let chosen: Vec<Book> = self.books.iter().filter(|b| self.shelf_selected.contains(&b.id)).cloned().collect();
                    if chosen.is_empty() {
                        self.message = "请先勾选要删除的书籍".to_string();
                        self.flash = true;
                    } else {
                        let ids: Vec<String> = chosen.iter().map(|b| b.id.clone()).collect();
                        let paths: Vec<String> = chosen.iter().filter(|b| !b.is_online && is_library_book_path(&b.source_path)).map(|b| b.source_path.clone()).collect();
                        let detail = if paths.is_empty() {
                            "在线书籍将移出书架，不删除本地文件".to_string()
                        } else if paths.len() == ids.len() {
                            "将删除本地文件并移出书架，删除后不可恢复".to_string()
                        } else {
                            format!("删除 {} 个本地文件并移出全部 {} 本，不可恢复", paths.len(), ids.len())
                        };
                        self.dialog = Some(Dialog {
                            text: format!("删除所选 {} 本？", ids.len()),
                            detail,
                            action: DialogAction::DeleteShelfSelected { ids, paths },
                        });
                        self.flash = false;
                    }
                    return;
                }
            } else if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 216 {
                self.open_library();
                return;
            }
            if x >= prev_x && x < prev_x + 184 {
                if self.shelf_page > 0 {
                    self.shelf_page -= 1;
                    self.flash = true;
                }
                return;
            }
            if x >= next_x && x < next_x + 184 {
                let pages = self.shelf_lib_page_count();
                if self.shelf_page + 1 < pages {
                    self.shelf_page += 1;
                    self.flash = true;
                }
                return;
            }
            if self.shelf_manage { return; }
        }
        // 列表行
        if let Some(row) = self.shelf_lib_row_at(x, y) {
            let books = self.shelf_lib_books();
            let idx = self.shelf_page * SHELF_LIB_ROWS + row;
            if let Some(b) = books.get(idx).cloned() {
                if self.shelf_manage {
                    if self.shelf_selected.contains(&b.id) { self.shelf_selected.remove(&b.id); } else { self.shelf_selected.insert(b.id); }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                let top = SHELF_LIB_Y0 + row as i32 * SHELF_LIB_STEP;
                if x >= 1136 && x < 1208 && y >= top + 20 && y < top + 84 {
                    self.toggle_favorite(&b.id);
                    return;
                }
                if self.is_opds_book(&b) { self.open_opds_book(&b); }
                else if self.is_bookorbit_book(&b) { self.open_bookorbit_book(&b); }
                else { self.open_book(&b.id); }
            }
        }
    }

    fn render_shelf_sheet(&mut self, canvas: &mut Canvas) {
        let Some(sheet) = self.shelf_sheet.clone() else { return; };
        canvas.fill_rect(0, SHELF_SHEET_TOP, sw(), NAV_Y - SHELF_SHEET_TOP, 255);
        canvas.fill_rect(0, SHELF_SHEET_TOP, sw(), 3, 170);
        let mut title = match &sheet {
            ShelfSheet::Sort => "排序".to_string(),
            ShelfSheet::Filter => "筛选".to_string(),
            ShelfSheet::Style => "书架样式".to_string(),
            ShelfSheet::Actions(_) => "管理书籍".to_string(),
            ShelfSheet::Collection(_) => "选择收藏夹".to_string(),
            ShelfSheet::Category(_) => "选择分类".to_string(),
        };
        if let ShelfSheet::Actions(id) = &sheet {
            if let Some(b) = self.books.iter().find(|b| &b.id == id) {
                title = format!("《{}》", truncate(&clean_book_title(&b.title), 16));
            }
        }
        let t = title.clone();
        self.ui_draw_text(canvas, 56, SHELF_SHEET_TOP + 26, &t, FS_TITLE, G_INK);
        self.draw_button(canvas, sw() - 56 - 160, SHELF_SHEET_TOP + 18, 160, 60, "取消", FS_CONTROL, false);
        let rows_y = SHELF_SHEET_TOP + SHELF_SHEET_HEAD;
        match sheet {
            ShelfSheet::Sort => {
                for (i, opt) in SHELF_SORTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, sw() - 112, 88, opt, i as u8 == self.shelf_sort);
                }
            }
            ShelfSheet::Style => {
                for (i, (name, id)) in super::shelf_styles::SHELF_STYLES.iter().enumerate() {
                    let (cx, cy, cw, ch) = super::shelf_styles::shelf_style_card_rect(i);
                    let cur = *id == self.config.shelf_style;
                    canvas.fill_round_rect(cx, cy, cw, ch, 18, if cur { G_SURFACE_ALT } else { 255 });
                    canvas.stroke_round_rect(cx, cy, cw, ch, 18, if cur { 3.0 } else { 2.0 }, if cur { G_INK } else { G_BORDER_SOFT });
                    let (px, py, pw, ph) = (cx + 12, cy + 12, cw - 24, ch - 12 - 64);
                    canvas.fill_round_rect(px, py, pw, ph, 12, 255);
                    canvas.stroke_round_rect(px, py, pw, ph, 12, 1.5, G_BORDER_SOFT);
                    super::shelf_styles::draw_style_preview(canvas, *id, px, py, pw, ph);
                    let name_cy = cy + ch - 12 - 26;
                    self.ui_draw_text_ink(canvas, cx + 18, name_cy, name, FS_BODY, G_INK);
                    if cur {
                        let tag = "当前";
                        let tw = self.ui_ink_width(tag, FS_META);
                        self.ui_draw_text_ink(canvas, cx + cw - 18 - tw, name_cy, tag, FS_META, G_MUTED);
                    }
                }
            }
            ShelfSheet::Filter => {
                let colw = 560;
                for (i, opt) in SHELF_STATUS_OPTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, colw, 88, opt, i as u8 == self.shelf_status);
                }
                for (i, opt) in SHELF_FMT_OPTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 660, rows_y + i as i32 * SHELF_SHEET_ROW, colw, 88, opt, i as u8 == self.shelf_fmt);
                }
            }
            ShelfSheet::Actions(id) => {
                let fav = self.books.iter().find(|b| b.id == id).map(|b| b.favorite).unwrap_or(false);
                let items: Vec<&str> = vec![if fav { "取消喜爱" } else { "喜爱" }, "书籍详情", "收藏夹…", "分类…", "移出书架"];
                for (i, lab) in items.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, sw() - 112, 88, lab, false);
                }
            }
            ShelfSheet::Collection(id) => {
                let cur = self.books.iter().find(|b| b.id == id).map(|b| b.collection.clone()).unwrap_or_default();
                let mut items: Vec<(String, bool)> = vec![("不收藏".to_string(), cur.trim().is_empty())];
                for c in self.config.lib_collections.clone() {
                    items.push((c.clone(), cur == c));
                }
                items.push(("＋ 新建收藏夹…".to_string(), false));
                for (i, (lab, sel)) in items.iter().enumerate() {
                    if i >= 10 { break; }
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, sw() - 112, 88, lab, *sel);
                }
            }
            ShelfSheet::Category(id) => {
                let cur = self.books.iter().find(|b| b.id == id).map(|b| b.category.clone()).unwrap_or_default();
                let mut items: Vec<(String, bool)> = vec![("未分类".to_string(), cur.trim().is_empty())];
                for c in self.category_list() {
                    items.push((c.clone(), cur == c));
                }
                items.push(("＋ 新建分类…".to_string(), false));
                for (i, (lab, sel)) in items.iter().enumerate() {
                    if i >= 10 { break; }
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, sw() - 112, 88, lab, *sel);
                }
            }
        }
    }

    pub(crate) fn tap_shelf_sheet(&mut self, x: i32, y: i32) {
        let Some(sheet) = self.shelf_sheet.clone() else { return; };
        if y < SHELF_SHEET_TOP {
            self.shelf_sheet = None;
            self.flash = true;
            return;
        }
        if y >= SHELF_SHEET_TOP + 18 && y <= SHELF_SHEET_TOP + 78 && x >= sw() - 56 - 160 && x <= sw() - 56 {
            self.shelf_sheet = None;
            self.flash = true;
            return;
        }
        let rows_y = SHELF_SHEET_TOP + SHELF_SHEET_HEAD;
        if y < rows_y { return; }
        let row = ((y - rows_y) / SHELF_SHEET_ROW) as usize;
        match sheet {
            ShelfSheet::Sort => {
                if row < SHELF_SORTS.len() {
                    self.shelf_sort = row as u8;
                    self.shelf_page = 0;
                    self.shelf_sheet = None;
                    self.flash = true;
                }
            }
            ShelfSheet::Style => {
                if let Some(idx) = super::shelf_styles::shelf_style_card_at(x, y) {
                    if let Some((_, id)) = super::shelf_styles::SHELF_STYLES.get(idx) {
                        self.config.shelf_style = *id;
                        self.store.save_config(&self.config);
                        self.shelf_page = 0;
                        self.shelf_sheet = None;
                        self.message.clear();
                        self.flash = true;
                    }
                }
            }
            ShelfSheet::Filter => {
                if x < 640 {
                    if row < SHELF_STATUS_OPTS.len() { self.shelf_status = row as u8; }
                } else if row < SHELF_FMT_OPTS.len() {
                    self.shelf_fmt = row as u8;
                }
                self.shelf_page = 0;
                self.shelf_sheet = None;
                self.flash = true;
            }
            ShelfSheet::Actions(id) => {
                let fav = self.books.iter().find(|b| b.id == id).map(|b| b.favorite).unwrap_or(false);
                let items: Vec<&str> = vec![if fav { "取消喜爱" } else { "喜爱" }, "书籍详情", "收藏夹…", "分类…", "移出书架"];
                match items.get(row).copied() {
                    Some("喜爱") | Some("取消喜爱") => { self.toggle_favorite(&id); self.shelf_sheet = None; }
                    Some("书籍详情") => {
                        self.shelf_sheet = None;
                        self.open_detail_for_book(&id, Screen::Shelf);
                        self.flash = true;
                    }
                    Some("收藏夹…") => { self.shelf_sheet = Some(ShelfSheet::Collection(id)); }
                    Some("分类…") => { self.shelf_sheet = Some(ShelfSheet::Category(id)); }
                    Some("移出书架") => {
                        let title = self.books.iter().find(|b| b.id == id).map(|b| format!("删除《{}》？", truncate(&clean_book_title(&b.title), 18))).unwrap_or_else(|| "移出书架？".to_string());
                        self.shelf_sheet = None;
                        self.dialog = Some(Dialog { text: title, detail: "仅从书架移除，不会删除原文件".to_string(), action: DialogAction::DeleteBook(id) });
                        self.flash = true;
                    }
                    _ => {}
                }
            }
            ShelfSheet::Collection(id) => {
                let n = self.config.lib_collections.len();
                if row == 0 {
                    self.assign_collection(&id, "");
                    self.shelf_sheet = None;
                } else if row <= n {
                    let c = self.config.lib_collections[row - 1].clone();
                    self.assign_collection(&id, &c);
                    self.shelf_sheet = None;
                } else if row == n + 1 {
                    // 新建收藏夹并直接归入该书（键盘确认走 submit_shelf_new_name kind=2）
                    self.shelf_new_kind = 2;
                    self.shelf_new_book = id;
                    self.shelf_sheet = None;
                    self.ime.clear();
                    self.open_keyboard(KeyboardTarget::ShelfNewCat);
                }
            }
            ShelfSheet::Category(id) => {
                let cats = self.category_list();
                let n = cats.len();
                if row == 0 {
                    self.assign_category(&id, "");
                    self.shelf_sheet = None;
                } else if row <= n {
                    let c = cats[row - 1].clone();
                    self.assign_category(&id, &c);
                    self.shelf_sheet = None;
                } else if row == n + 1 {
                    self.shelf_new_kind = 1;
                    self.shelf_new_book = id;
                    self.shelf_sheet = None;
                    self.ime.clear();
                    self.open_keyboard(KeyboardTarget::ShelfNewCat);
                }
            }
        }
    }

    fn render_shelf(&mut self, canvas: &mut Canvas) {
        let books = self.shelf_books();
        let style = self.config.shelf_style;
        // 顶部右侧：仅三横菜单图标，右边缘与 56px 版心对齐（替代原搜索按钮）
        let isz = 44i32;
        draw_icon(canvas, Icon::Menu, sw() - 56 - isz, SHELF_CHIP_Y + (SHELF_CHIP_H - isz) / 2, isz, 0);
        if style >= 2 {
            self.render_shelf_tabs(canvas, style);
            if self.shelf_filter == 0 {
                self.render_shelf_lib(canvas);
                self.render_nav(canvas, 0);
                return;
            }
            if books.is_empty() {
                let (t1, t2, t3) = if self.books.is_empty() {
                    ("书架为空", "把 TXT / EPUB / HTML / MOBI / AZW3 / PDF 放到 /mnt/us/books，", "或点击下方「导入书籍」开始。")
                } else {
                    ("这个分类下没有书", "切换上方『在读 / 书库』查看其他书籍。", "或点击下方快捷入口导入 / 使用 Web 传书。")
                };
                draw_ui_card(canvas, 56, 220, sw() - 112, 230, G_BORDER, 2.0);
                self.draw_empty_state(canvas, 56, 220, sw() - 112, 230, t1, &format!("{}\n{}", t2, t3), G_INK, G_MUTED);
                self.render_shelf_quick_cards(canvas, self.shelf_quick_y(0));
            } else {
                self.render_shelf_styled(canvas, &books, style);
            }
            self.render_nav(canvas, 0);
            return;
        }
        // 筛选胶囊：在读 / 书库
        let mut cx = 56i32;
        for (label, filter) in SHELF_FILTERS.iter() {
            let tw = self.ui_font.text_width(label, FS_ITEM_TITLE) as i32;
            let cw = tw + 56;
            let on = self.shelf_filter == *filter;
            let cr = Canvas::ui_radius(cw, SHELF_CHIP_H);
            if on {
                canvas.fill_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, 0);
                self.draw_centered_text(canvas, cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, label, FS_CONTROL, 255);
            } else {
                canvas.fill_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, G_SURFACE_ALT);
                canvas.stroke_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, 3.0, 170);
                self.draw_centered_text(canvas, cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, label, FS_CONTROL, 68);
            }
            cx += cw + 14;
        }
        if self.shelf_filter == 0 {
            self.render_shelf_lib(canvas);
            self.render_nav(canvas, 0);
            return;
        }
        if books.is_empty() {
            let (t1, t2, t3) = if self.books.is_empty() {
                ("书架为空", "把 TXT / EPUB / HTML / MOBI / AZW3 / PDF 放到 /mnt/us/books，", "或点击下方「导入书籍」开始。")
            } else {
                ("这个分类下没有书", "切换上方『在读 / 书库』查看其他书籍。", "或点击下方快捷入口导入 / 使用 Web 传书。")
            };
            draw_ui_card(canvas, 56, 220, sw() - 112, 230, G_BORDER, 2.0);
            self.draw_empty_state(canvas, 56, 220, sw() - 112, 230, t1, &format!("{}\n{}", t2, t3), G_INK, G_MUTED);
            self.render_shelf_quick_cards(canvas, self.shelf_quick_y(0));
        } else {
            let per_page = SHELF_PER_PAGE;
            if self.config.shelf_style == 1 {
                let max_page = books.len().saturating_sub(1) / per_page;
                if self.shelf_page > max_page { self.shelf_page = max_page; }
                self.render_shelf_list(canvas, &books, per_page);
            } else {
            // 继续阅读大卡片（取最近阅读）
            let hero = &books[0];
            self.render_shelf_hero(canvas, hero);
            // hero 已占用第一本，网格从 books[1..] 开始，避免重复；不再单独占一行标题
            let grid_books = &books[1..];
            let max_page = if grid_books.is_empty() { 0 } else { (grid_books.len() - 1) / per_page };
            if self.shelf_page > max_page { self.shelf_page = max_page; }
            let grid_top = SHELF_GRID_TOP;
            // 顶部栏右侧（三横菜单图标左边）承载页码与导入/缓存状态
            let top_cy = SHELF_CHIP_Y + SHELF_CHIP_H / 2;
            let mut top_right = sw() - 56 - isz - 20;
            if max_page > 0 {
                let page_s = format!("{}/{}", self.shelf_page + 1, max_page + 1);
                let mw = self.ui_text_width(&page_s, FS_BODY) as i32;
                self.ui_draw_text_ink_right(canvas, top_right, top_cy, &page_s, FS_BODY, G_MUTED_SOFT);
                top_right -= mw + 24;
            }
            let sec_status = self.import_label().unwrap_or_else(|| if self.message.is_empty() { String::new() } else { truncate(&self.message, 40) });
            if !sec_status.is_empty() {
                let st = self.ui_fit_text(&sec_status, FS_META, (top_right - 320).max(120));
                self.ui_draw_text_ink_right(canvas, top_right, top_cy, &st, FS_META, G_MUTED_SOFT);
            }
            if grid_books.is_empty() {
                let qy = self.shelf_quick_y(books.len());
                let area_h = (qy - 16 - SHELF_GRID_TOP).max(60);
                self.ui_font.draw_text_box_centered(canvas, 56, SHELF_GRID_TOP, sw() - 112, area_h, "暂无其他书籍，可通过下方快捷入口导入或传书", FS_BODY, G_MUTED);
            } else {
                // 4 列 × 2 行卡片式网格：浅灰圆角卡片（170 灰 3px 描边 + 白色封面衬底 + 封面右下角格式徽标 + 两行书名 + 细进度条）
                let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
                for (i, b) in page_books.iter().enumerate() {
                    let col = (i % SHELF_COLS) as i32; let row = (i / SHELF_COLS) as i32;
                    let x = SHELF_MARGIN_X + col * (SHELF_COVER_W + SHELF_GAP_X);
                    let y = grid_top + row * SHELF_ROW_H;
                    self.render_shelf_card(canvas, x, y, b);
                }
            }
            }
            if books.len() <= 1 {
                self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len()));
            }
        }
        let status = self.import_label().unwrap_or_else(|| if self.message.is_empty() { String::new() } else { truncate(&self.message, 40) });
        // 网格卡片已加高到导航栏前 8px，状态改在「最近阅读」标题行显示；列表/空书架仍走底部状态行
        if !status.is_empty() && (self.config.shelf_style == 1 || books.is_empty()) {
            self.ui_draw_text(canvas, 56, NAV_Y - 40, &status, FS_META, G_MUTED_SOFT);
        }
        self.render_nav(canvas, 0);
    }


    fn hero_progress_info(&self, hero: &Book) -> (i32, String, String) {
        let pct = self.book_percent(hero);
        let chap = hero.progress.chapter.min(hero.chapter_count.saturating_sub(1));
        let author = truncate(&clean_book_author(&hero.author), 12);
        let meta = format!("{} · 读至 第 {} 章", author, chap + 1);
        let foot = format!("已读 {}% · 共 {} 章", pct, hero.chapter_count);
        (pct, meta, foot)
    }

    fn draw_hero_btn(&mut self, canvas: &mut Canvas, pbx: i32, pby: i32) {
        let br = Canvas::ui_radius(240, 62);
        canvas.fill_round_rect(pbx, pby, 240, 62, br, 0);
        let isz = 36i32; let gap = 10i32;
        let icon_left = (8.0f32 / 24.0 * isz as f32).round() as i32;
        let icon_w = (11.0f32 / 24.0 * isz as f32).round() as i32;
        let (_, iw, _, _) = self.ui_font.measure_ink("继续阅读", FS_CONTROL);
        let ink_left = pbx + (240 - (icon_w + gap + iw)) / 2;
        let cy = pby + 31;
        draw_icon(canvas, Icon::Play, ink_left - icon_left, cy - isz / 2, isz, 255);
        self.ui_font.draw_text_ink_left_center_y(canvas, ink_left + icon_w + gap, cy, "继续阅读", FS_CONTROL, 255);
    }

    /// 继续阅读大卡片：封面底边、「已读」文字底边与继续阅读按钮底边统一对齐；
    /// 标题限制在按钮左侧宽度内，作者始终显示；封面右下角用白色磁贴标注格式。
    fn render_shelf_hero(&mut self, canvas: &mut Canvas, hero: &Book) {
        let hx = 56i32; let hy = SHELF_HERO_Y; let hw = sw() - 112; let hh = SHELF_HERO_H;
        canvas.fill_round_rect(hx, hy, hw, hh, Canvas::ui_radius(hw, hh), G_SURFACE_ALT);
        canvas.stroke_round_rect(hx, hy, hw, hh, Canvas::ui_radius(hw, hh), 3.0, 170);
        let base_y = hy + hh - 26;
        // 封面撑满卡片高度（上下各留 16），随 hero 加高放大
        let hero_cov_h = hh - 32;
        let hero_cov_w = ((hero_cov_h as f32) * 118.0 / 166.0).round() as i32;
        let cover_top = hy + 16;
        self.draw_hero_cover(canvas, hx + 16, cover_top, hero_cov_w, hero_cov_h, hero);
        let tx = hx + 10 + (hero_cov_w + 12) + 20;
        let pbx = hx + hw - 26 - 240;
        let pby = base_y - 62;
        let text_w = (pbx - 26 - tx).max(200);
        let (pct, meta, foot) = self.hero_progress_info(hero);
        let meta = self.ui_fit_text(&meta, FS_META, text_w);
        let title_size = FS_ITEM_TITLE;
        let hero_title = clean_book_title(&hero.title);
        let title_lines = self.ui_wrap_title_2(&hero_title, title_size, text_w);
        let foot_sz = (FS_META as f32 * self.ui_font.scale).round() as i32;
        let (_, _, foot_min_y, foot_max_y) = self.ui_font.measure_ink(&foot, FS_META);
        let foot_y = base_y - foot_sz - foot_max_y;
        // 作者行与已读行到进度条的墨迹间距保持一致（不低于全局最小行距）
        let gap = crate::draw::MIN_UI_LINE_GAP;
        let bar_h = 8i32;
        let bar_y = foot_y + foot_sz + foot_min_y - gap - bar_h;
        let meta_sz = (FS_META as f32 * self.ui_font.scale).round() as i32;
        let (_, _, meta_min_y, meta_max_y) = self.ui_measure_ink(&meta, FS_META);
        let meta_y = bar_y - gap - meta_sz - meta_max_y;
        let meta_ink_top = meta_y + meta_sz + meta_min_y;
        // 标题按实际字形墨迹高度逐行堆叠，首行墨迹顶边对齐封面顶边；空间不足时先压缩行距
        let title_hs: Vec<i32> = title_lines.iter().map(|line| {
            if line.trim().is_empty() { self.ui_line_box(title_size).height }
            else { let (_, _, mn, mx) = self.ui_measure_ink(line, title_size); (mx - mn).max(1) }
        }).collect();
        let n = title_hs.len() as i32;
        let gap_line = crate::draw::MIN_UI_LINE_GAP;
        let block = |g: i32| title_hs.iter().sum::<i32>() + g * (n - 1).max(0);
        let avail_title = (meta_ink_top - 4 - cover_top).max(1);
        let title_gap = if block(gap_line) <= avail_title { gap_line } else { 0 };
        let mut ty = cover_top;
        for (i, line) in title_lines.iter().enumerate() {
            let th = title_hs[i];
            if !line.trim().is_empty() {
                self.ui_draw_text_ink(canvas, tx, ty + th / 2, line, title_size, 0);
            }
            if i + 1 < title_lines.len() { ty += th + title_gap; }
        }
        // 作者栏与「已读」栏同字号（FS_META），不再比脚注大一号
        self.ui_draw_text(canvas, tx, meta_y, &meta, FS_META, G_MUTED_SOFT);
        canvas.fill_rect(tx, bar_y, text_w, bar_h, G_SUNK);
        canvas.fill_rect(tx, bar_y, (text_w as f32 * pct as f32 / 100.0).round() as i32, bar_h, G_INK);
        self.ui_font.draw_text(canvas, tx, foot_y, &foot, FS_META, G_MUTED_SOFT);
        self.draw_hero_btn(canvas, pbx, pby);
    }

    /// 续读卡片封面：复用封面/占位图，右下角叠加白色圆角格式磁贴（替代黑底胶囊）。
    fn draw_hero_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        // 白色衬底托住封面，浅色封面与无封面占位在浅灰卡片上仍有清晰边界
        canvas.fill_round_rect(x - 6, y - 6, w + 12, h + 12, 12, 255);
        self.draw_cover_image(canvas, x, y, w, h, book, None);
        self.draw_format_tile(canvas, x, y, w, h, book);
    }

    pub(super) fn render_shelf_quick_cards(&mut self, canvas: &mut Canvas, y: i32) {
        // 书架为空时只保留「导入书籍」并水平居中，避免与「Web 传书」并列重复；有书时保持两张快捷卡
        let single = self.books.is_empty();
        let mut cards = vec![(
            if single { (sw() - SHELF_QUICK_W) / 2 } else { SHELF_QUICK_X1 },
            Icon::Plus, "导入书籍".to_string(), "本地书库 · /mnt/us/books".to_string(), FS_META,
        )];
        if !single {
            let web_on = self.web.is_some();
            let (web_sub, web_size) = if web_on {
                (format!("已开启 · {}", self.web_address()), FS_META)
            } else {
                ("点击开启 · 浏览器无线传书".to_string(), FS_META)
            };
            cards.push((SHELF_QUICK_X2, Icon::WifiOn, "Web 传书".to_string(), web_sub, web_size));
        }
        for (x, icon, title, sub, sub_size) in cards {
            draw_ui_card(canvas, x, y, SHELF_QUICK_W, SHELF_QUICK_H, G_BORDER, 2.0);
            let iy = y + (SHELF_QUICK_H - 72) / 2;
            canvas.fill_round_rect(x + 24, iy, 72, 72, 16, G_SURFACE_ALT);
            draw_icon(canvas, icon, x + 24 + 20, iy + 20, 32, 0);
            self.ui_font.draw_text(canvas, x + 116, y + 34, &title, FS_TITLE, G_INK);
            let sub_fit = self.ui_fit_text(&sub, sub_size, SHELF_QUICK_W - 116 - 60);
            self.ui_font.draw_text(canvas, x + 116, y + 96 + (FS_META as i32 - sub_size as i32) / 2, &sub_fit, sub_size, G_MUTED);
            draw_icon(canvas, Icon::ChevronRight, x + SHELF_QUICK_W - 48, y + (SHELF_QUICK_H - 28) / 2, 28, 153);
        }
    }

    fn render_shelf_list(&mut self, canvas: &mut Canvas, books: &[Book], per_page: usize) {
        for (i, b) in books.iter().skip(self.shelf_page * per_page).take(per_page).enumerate() {
            let y = SHELF_LIST_TOP + i as i32 * SHELF_LIST_STEP;
            draw_ui_card(canvas, 56, y, sw() - 112, SHELF_LIST_ROW_H, G_BORDER, 2.0);
            self.draw_cover_box(canvas, 72, y + 12, 94, 124, b);
            let tx = 184;
            let bt = clean_book_title(&b.title);
            let title = self.ui_fit_text(&bt, FS_ITEM_TITLE, 760);
            self.ui_draw_text(canvas, tx, y + 20, &title, FS_ITEM_TITLE, 0);
            let pct = self.book_percent(b);
            let raw_meta = format!("{} · {} · {} 章", truncate(&clean_book_author(&b.author), 16), book_type_label(b), b.chapter_count);
            let meta = self.ui_fit_text(&raw_meta, FS_BODY, 780);
            self.ui_draw_text(canvas, tx, y + 64, &meta, FS_META, G_MUTED);
            let bar_w = 560i32;
            let bar_y = y + 112;
            canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
            canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
            let pct_s = format!("{}%", pct);
            let pw = self.ui_font.text_width(&pct_s, FS_BODY) as i32;
            self.ui_font.draw_text(canvas, sw() - 112 - pw, y + 50, &pct_s, FS_BODY, G_INK);
            let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
            let chap_s = format!("第 {}/{} 章", chap + 1, b.chapter_count.max(1));
            let cw = self.ui_font.text_width(&chap_s, FS_META) as i32;
            self.ui_font.draw_text(canvas, sw() - 112 - cw, y + 98, &chap_s, FS_META, G_MUTED_SOFT);
            draw_icon(canvas, Icon::ChevronRight, sw() - 94, y + 60, 28, 153);
        }
    }

    fn render_shelf_menu(&mut self, canvas: &mut Canvas) {
        let x = SHELF_MENU_X;
        let y = SHELF_MENU_Y;
        let h = SHELF_MENU_PAD * 2 + SHELF_MENU_ROWS as i32 * SHELF_MENU_ROW_H;
        draw_ui_card(canvas, x, y, SHELF_MENU_W, h, G_BORDER, 2.0);
        let web_on = self.web.is_some();
        let cache_ch: usize = self.cache_records.values().map(|r| r.success).sum();
        let items: [(&str, String); 8] = [
            ("书架样式", super::shelf_styles::shelf_style_name(self.config.shelf_style).to_string()),
            ("夜间模式", if self.config.dark_mode { "开".to_string() } else { "关".to_string() }),
            ("Web 服务", if web_on { self.web_address() } else { "关闭".to_string() }),
            ("书源管理", format!("{} 个", self.sources.len())),
            ("本地书库", "导入 / 管理".to_string()),
            ("重新扫描", "刷新当前书架".to_string()),
            ("清理缓存", if cache_ch > 0 { format!("{} 章", cache_ch) } else { "释放空间".to_string() }),
            ("退出软件", "返回系统界面".to_string()),
        ];
        for (i, (title, value)) in items.iter().enumerate() {
            let ry = y + SHELF_MENU_PAD + i as i32 * SHELF_MENU_ROW_H;
            let tw = self.ui_text_width(title, FS_BODY) as i32;
            self.ui_font.draw_text(canvas, x + 28, ry + 28, title, FS_BODY, G_INK);
            // 右侧取值按剩余宽度裁剪，避免大字号或长地址（Web 服务地址）贴到左侧标题
            let vmax = (SHELF_MENU_W - 28 - 16 - 28 - tw).max(60);
            let vfit = self.ui_fit_text(value, FS_META, vmax);
            let vw = self.ui_text_width(&vfit, FS_META) as i32;
            self.ui_font.draw_text(canvas, x + SHELF_MENU_W - 28 - vw, ry + 31, &vfit, FS_META, G_MUTED);
            if i + 1 < SHELF_MENU_ROWS {
                canvas.fill_rect(x + 24, ry + SHELF_MENU_ROW_H - 3, SHELF_MENU_W - 48, 2, G_BORDER_SOFT);
            }
        }
    }

    pub(crate) fn tap_shelf_menu(&mut self, x: i32, y: i32) {
        let rx = x - SHELF_MENU_X;
        let ry = y - (SHELF_MENU_Y + SHELF_MENU_PAD);
        if rx >= 0 && rx < SHELF_MENU_W && ry >= 0 {
            let row = (ry / SHELF_MENU_ROW_H) as usize;
            if row < SHELF_MENU_ROWS {
                match row {
                    0 => {
                        self.shelf_menu = false;
                        self.shelf_sheet = Some(ShelfSheet::Style);
                        self.message.clear();
                        self.flash = true;
                    }
                    1 => {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.store.save_config(&self.config);
                        self.message.clear();
                        self.flash = false;
                    }
                    2 => {
                        self.toggle_web_service();
                    }
                    3 => {
                        self.shelf_menu = false;
                        self.open_sources_screen();
                    }
                    4 => {
                        self.open_library();
                    }
                    5 => {
                        self.shelf_menu = false;
                        self.scan_import_async(false, false);
                        self.flash = true;
                    }
                    6 => {
                        self.shelf_menu = false;
                        self.dialog = Some(Dialog { text: "清理缓存？".to_string(), detail: "清理封面与预取缓存，不会删除书架与阅读进度".to_string(), action: DialogAction::ClearCache });
                        self.flash = false;
                    }
                    7 => {
                        self.shelf_menu = false;
                        self.dialog = Some(Dialog { text: "退出阅读？".to_string(), detail: "退出后会回到系统界面，阅读进度已自动保存".to_string(), action: DialogAction::Exit });
                        self.flash = false;
                    }
                    _ => {}
                }
                return;
            }
        }
        self.shelf_menu = false;
        self.flash = false;
    }

    pub(crate) fn web_port(&self) -> u16 {
        std::env::var("LEGADO_WEB_PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(self.config.web_port)
    }

    /// Web 服务完整访问地址（局域网 IP + 实际监听端口）。
    pub(crate) fn web_address(&self) -> String {
        let ip = super::network::local_ipv4().unwrap_or_else(|| "无 IP".to_string());
        format!("http://{}:{}", ip, self.web_port())
    }

    pub(crate) fn toggle_web_service(&mut self) {
        if let Some(mut w) = self.web.take() {
            w.stop();
            self.config.web_enabled = false;
            self.store.save_config(&self.config);
            self.message = "Web 服务已关闭".to_string();
        } else {
            let port = self.web_port();
            match crate::web::start(&self.store, port) {
                Some(w) => {
                    self.web = Some(w);
                    self.config.web_enabled = true;
                    self.store.save_config(&self.config);
                    self.message.clear();
                    let addr = self.web_address();
                    self.dialog = Some(Dialog {
                        text: "Web 服务已开启".to_string(),
                        detail: format!("访问地址：{}\n在电脑浏览器打开即可传书与查看书架", addr),
                        action: DialogAction::Notice,
                    });
                }
                None => {
                    self.message = "Web 服务开启失败（端口可能被占用）".to_string();
                }
            }
        }
        self.flash = false;
    }

    fn render_library(&mut self, canvas: &mut Canvas) {
        let all_files = self.lib_files_cached();
        let entries = self.lib_filter_files(&all_files);
        let pages = ((entries.len() + LIB_ROWS - 1) / LIB_ROWS).max(1);
        if self.lib_page >= pages { self.lib_page = pages - 1; }
        self.render_header(canvas, "书库", &format!("{} 个文件 · 已导入 {} 本", all_files.len(), self.books.len()));
        // 状态筛选 + 管理开关
        self.draw_lib_chips(canvas, &LIB_STATUS_FILTERS, LIB_STATUS_Y, self.lib_status);
        let toggle = if self.lib_manage { "完成" } else { "管理" };
        self.draw_button(canvas, sw() - 56 - 168, LIB_STATUS_Y, 168, LIB_CHIP_H, toggle, FS_CONTROL, self.lib_manage);
        // 格式筛选 + 导入全部 / 全选本页
        self.draw_lib_chips(canvas, &LIB_FORMAT_FILTERS, LIB_FORMAT_Y, self.lib_format);
        if self.lib_manage {
            let start = self.lib_page * LIB_ROWS;
            let page_paths: Vec<String> = entries.iter().skip(start).take(LIB_ROWS).map(|(p, _)| p.display().to_string()).collect();
            let all_sel = !page_paths.is_empty() && page_paths.iter().all(|p| self.lib_selected.contains(p));
            let label = if all_sel { "取消本页" } else { "全选" };
            self.draw_button(canvas, sw() - 56 - 224, LIB_FORMAT_Y, 224, LIB_CHIP_H, label, FS_CONTROL, false);
        } else {
            let label = if self.import_job.is_some() { "导入中…" } else { "导入全部" };
            self.draw_button(canvas, sw() - 56 - 224, LIB_FORMAT_Y, 224, LIB_CHIP_H, label, FS_CONTROL, false);
        }
        // 导入进度 / 操作提示行
        let status = self.import_label().or_else(|| if self.message.is_empty() { None } else { Some(truncate(&self.message, 42)) });
        if let Some(s) = status {
            let col = if self.import_job.is_some() { 0 } else { G_MUTED };
            self.ui_draw_text(canvas, 56, 250, &s, FS_BODY, col);
        }
        // 文件列表（仅 /mnt/us/books）
        if entries.is_empty() {
            let area_h = (LIB_PAGER_Y - 290 - 20).max(120);
            if all_files.is_empty() {
                self.draw_empty_state(canvas, 56, 290, sw() - 112, area_h, "未找到 TXT / EPUB / HTML / MOBI / AZW3 / PDF 文件", "请把文件放到 /mnt/us/books/ 后点击「导入全部」", 85, 85);
            } else {
                self.draw_empty_state(canvas, 56, 290, sw() - 112, area_h, "这个筛选下没有文件", "切换上方状态或格式筛选查看其他文件", 85, 85);
            }
        } else {
            let current_path = self.import_current_path();
            for i in 0..LIB_ROWS {
                let idx = self.lib_page * LIB_ROWS + i;
                if idx >= entries.len() { break; }
                let (p, done) = entries[idx].clone();
                let ps = p.display().to_string();
                let y = LIB_LIST_TOP + i as i32 * LIB_ROW_STEP;
                draw_ui_card(canvas, 56, y, sw() - 112, LIB_ROW_H, G_BORDER, 2.0);
                let selected = self.lib_selected.contains(&ps);
                let mut tx = 80i32;
                if self.lib_manage {
                    let bx = 78i32; let by = y + (LIB_ROW_H - 40) / 2;
                    if selected {
                        canvas.fill_round_rect(bx, by, 40, 40, 8, 0);
                        draw_icon(canvas, Icon::Check, bx + 6, by + 6, 28, 255);
                    } else {
                        canvas.stroke_round_rect(bx, by, 40, 40, 8, 2.5, G_BORDER);
                    }
                    tx = 140;
                }
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                let fmt = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_uppercase();
                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                let right_w = if self.lib_manage { 24 } else { 24 + 120 + 16 };
                let max_w = sw() - 56 - right_w - tx;
                let shown = self.ui_fit_text(name, FS_ITEM_TITLE, max_w);
                self.ui_draw_text(canvas, tx, y + 16, &shown, FS_ITEM_TITLE, if self.lib_manage && !selected { G_MUTED } else { 0 });
                let meta = format!("{} · {} · {}", fmt, human_size(size), if done { "已导入" } else { "未导入" });
                self.ui_font.draw_text(canvas, tx, y + 66, &meta, FS_META, if done { G_MUTED } else { 68 });
                if !self.lib_manage {
                    let importing_this = self.import_job.is_some() && current_path == ps;
                    let label = if importing_this { "导入中" } else if done { "阅读" } else { "导入" };
                    let bx = sw() - 56 - 24 - 120;
                    let by = y + (LIB_ROW_H - 52) / 2;
                    let r = Canvas::ui_radius(120, 52);
                    if label == "导入" {
                        canvas.fill_round_rect(bx, by, 120, 52, r, 0);
                        self.draw_centered_text(canvas, bx, by, 120, 52, label, FS_CONTROL, 255);
                    } else {
                        canvas.fill_round_rect(bx, by, 120, 52, r, G_SURFACE_ALT);
                        canvas.stroke_round_rect(bx, by, 120, 52, r, 2.0, G_BORDER_SOFT);
                        self.draw_centered_text(canvas, bx, by, 120, 52, label, FS_CONTROL, if importing_this { 68 } else { 0 });
                    }
                }
            }
        }
        // 翻页（翻页按钮靠右，页码/信息靠左）
        let lib_next_x = sw() - 56 - 340;
        let lib_prev_x = lib_next_x - 16 - 340;
        self.draw_button(canvas, lib_prev_x, LIB_PAGER_Y, 340, 88, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, lib_next_x, LIB_PAGER_Y, 340, 88, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页 · 共 {} 项", self.lib_page + 1, pages, entries.len());
        let info_fit = self.ui_fit_text(&info, FS_BODY, (lib_prev_x - 16 - 56).max(120));
        self.ui_draw_text_ink(canvas, 56, LIB_PAGER_Y + 44, &info_fit, FS_BODY, G_MUTED);
        // 底部管理区
        if self.lib_manage {
            let n = self.lib_selected.len();
            let rm = format!("移出书架 ({})", n);
            let del = format!("删除文件 ({})", n);
            self.draw_button(canvas, 56, LIB_ACTION_Y, 560, LIB_ACTION_H, &rm, FS_CONTROL, n > 0);
            self.draw_button(canvas, 656, LIB_ACTION_Y, 560, LIB_ACTION_H, &del, FS_CONTROL, n > 0);
        } else {
            self.draw_button(canvas, 56, LIB_ACTION_Y, 360, LIB_ACTION_H, "清理失效书架", FS_CONTROL, false);
            self.ui_font.draw_text(canvas, 456, LIB_ACTION_Y + 12, "轻点文件：未导入后台导入，已导入直接阅读", FS_CONTROL, G_MUTED);
            self.ui_font.draw_text(canvas, 456, LIB_ACTION_Y + 48, "长按文件可删除 · 右上「管理」可批量操作", FS_CONTROL, G_MUTED);
        }
        self.ui_font.draw_text(canvas, 56, 1436, &format!("书库目录：{}", LIB_DIR), FS_META, G_MUTED_SOFT);
        self.render_nav(canvas, 0);
    }

    fn render_discover(&mut self, canvas: &mut Canvas) {
        if self.discover_source_picker { self.render_discover_picker(canvas, true); return; }
        if self.discover_kind_picker { self.render_discover_picker(canvas, false); return; }

        // 顶部：品牌徽记（指南针）+ 右侧书源胶囊
        self.draw_brand_header(canvas, Icon::Discover);
        let (px, py, pw, ph) = self.discover_source_pill_rect();
        let pill_r = ph / 2;
        canvas.fill_round_rect(px, py, pw, ph, pill_r, 255);
        canvas.stroke_round_rect(px, py, pw, ph, pill_r, 2.0, G_BORDER_SOFT);
        let pcy = py + ph / 2;
        let src_label = "书源";
        let slw = self.ui_font.text_width(src_label, FS_META) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, px + 24, pcy, src_label, FS_META, G_MUTED);
        let src_name = if self.explore_source_name.trim().is_empty() { "选择书源".to_string() } else { self.explore_source_name.trim().to_string() };
        let src_fit = self.ui_fit_text(&src_name, FS_BODY, 300);
        self.ui_draw_text_ink(canvas, px + 24 + slw + 10, pcy, &src_fit, FS_BODY, G_INK);
        let arrow_x = px + pw - 24 - 20;
        canvas.fill_polygon(&[
            (arrow_x as f32, (pcy - 4) as f32),
            ((arrow_x + 18) as f32, (pcy - 4) as f32),
            ((arrow_x + 9) as f32, (pcy + 7) as f32),
        ], G_MUTED);
        canvas.fill_rect(56, DISC_HEADER_RULE_Y, sw() - 112, 2, G_SUNK);

        // 分类 chips：与其他页面筛选胶囊统一 FS_CONTROL / 64px 高
        let bar = self.discover_chip_bar();
        for item in bar.items.iter() {
            let selected = self.explore_kinds.get(item.idx).and_then(|k| k.url.as_deref()).map(|u| u.trim()) == Some(self.explore_kind_url.trim());
            self.draw_discover_chip(canvas, item.x, DISC_CHIP_Y, item.w, DISC_CHIP_H, &item.label, selected);
        }
        if let Some((mx, mw)) = bar.more {
            self.draw_discover_chip_bg(canvas, mx, DISC_CHIP_Y, mw, DISC_CHIP_H, false);
            let more = "更多分类";
            let more_w = self.ui_font.text_width(more, DISC_CHIP_FONT) as i32;
            let total_w = more_w + 6 + 24;
            let tx = mx + (mw - total_w) / 2;
            let ccy = DISC_CHIP_Y + DISC_CHIP_H / 2;
            self.ui_font.draw_text_ink_left_center_y(canvas, tx, ccy, more, DISC_CHIP_FONT, 68);
            draw_icon(canvas, Icon::ChevronRight, tx + more_w + 6, ccy - 12, 24, G_MUTED);
        }

        // 书籍区：空状态或主推书 + 推荐网格
        if self.explore_books.is_empty() {
            let loading = matches!(self.pending.as_ref(), Some(PendingJob::ExploreKinds) | Some(PendingJob::ExploreBooks { .. }))
                || self.message.starts_with("正在加载");
            let (head, sub) = if loading {
                ("正在加载…".to_string(), String::new())
            } else if self.explore_kinds.is_empty() && !self.message.is_empty() {
                ("暂无发现内容".to_string(), self.message.clone())
            } else if !self.message.is_empty() {
                ("暂无书籍".to_string(), self.message.clone())
            } else if self.explore_source_url.is_empty() {
                ("还没有可用的书源".to_string(), "点右上角书源选择书源，或到「我的 → 书源管理」导入".to_string())
            } else {
                ("没有找到书籍".to_string(), "点右上角书源或「更多分类」看看其他内容".to_string())
            };
            let sub = if sub.contains("没有可用的发现书源，请到") { sub.replace("没有可用的发现书源，请到", "没有可用的发现书源\n请到") } else { sub };
            let area_h = (DISC_PAGER_RULE_Y - DISC_HERO_Y - 16).max(120);
            self.draw_empty_state(canvas, 56, DISC_HERO_Y, sw() - 112, area_h, &head, &sub, G_MUTED, G_MUTED_SOFT);
        } else {
            let pages = self.discover_local_pages();
            if self.explore_book_page >= pages { self.explore_book_page = pages - 1; }
            let start = self.explore_book_page * DISC_PER_PAGE;
            if let Some(hero) = self.explore_books.get(start).cloned() {
                self.render_discover_hero(canvas, &hero);
            }
            self.render_discover_section(canvas, pages);
            for i in 1..DISC_PER_PAGE {
                let idx = start + i;
                if idx >= self.explore_books.len() { break; }
                let sb = self.explore_books[idx].clone();
                let k = i - 1;
                let col = k % DISC_GRID_COLS;
                let row = k / DISC_GRID_COLS;
                let cx = DISC_CARD_X + col as i32 * (DISC_GRID_CARD_W + DISC_GRID_GAP_X);
                let cy = DISC_GRID_Y + row as i32 * DISC_GRID_STEP_Y;
                self.render_discover_card(canvas, cx, cy, &sb);
            }
        }

        // 分页条
        canvas.fill_rect(56, DISC_PAGER_RULE_Y, sw() - 112, 2, G_SUNK);
        let pages = self.discover_local_pages();
        let page = (self.explore_book_page + 1).min(pages);
        let total = self.explore_books.len();
        let label = format!("第 {} / {} 页 · 共 {} 本", page, pages, total);
        let lw = self.ui_text_width(&label, FS_BODY) as i32;
        let row_cy = DISC_PAGER_Y + BOTTOM_ROW_H / 2;
        let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
        let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
        self.ui_draw_text_ink(canvas, 56, row_cy, &label, FS_BODY, G_MUTED);
        if !self.message.is_empty() && !self.explore_books.is_empty() {
            let msg = self.message.clone();
            let m = self.ui_fit_text(&msg, FS_META, (prev_x - 56 - lw - 40).max(80));
            self.ui_draw_text_ink(canvas, 56 + lw + 24, row_cy, &m, FS_META, G_MUTED);
        }
        let prev_on = self.explore_book_page > 0;
        let next_on = self.explore_book_page + 1 < pages;
        self.draw_discover_pager_btn(canvas, prev_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "上一页", prev_on);
        self.draw_discover_pager_btn(canvas, next_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "下一页", next_on);
        self.render_nav(canvas, 1);
    }

    /// 顶部书源胶囊矩形（与绘制共用，保证点击区域一致）。
    pub(super) fn discover_source_pill_rect(&mut self) -> (i32, i32, i32, i32) {
        let label = "书源";
        let lw = self.ui_font.text_width(label, FS_BODY) as i32;
        let name = if self.explore_source_name.trim().is_empty() { "选择书源".to_string() } else { self.explore_source_name.trim().to_string() };
        let name_fit = self.ui_fit_text(&name, FS_BODY, 300);
        let nw = self.ui_text_width(&name_fit, FS_BODY) as i32;
        let w = 24 + lw + 10 + nw + 10 + 20 + 24;
        let h = DISC_SRC_PILL_H;
        let x = sw() - 56 - w;
        let y = (HEADER_H - h) / 2;
        (x, y, w, h)
    }

    /// 分类 chips 自适应布局：按 FS_CONTROL 实际宽度排布，放不下时自动减少可见数量并保留「更多分类」。
    pub(super) fn discover_chip_bar(&mut self) -> DiscoverChipBar {
        let n = self.explore_kinds.len();
        let mut bar = DiscoverChipBar { items: Vec::new(), more: None };
        if n == 0 { return bar; }
        let cur = self.explore_kinds.iter().position(|k| {
            k.url.as_deref().map(|u| u.trim()) == Some(self.explore_kind_url.trim())
        });
        let max_show = DISC_CHIP_VISIBLE;
        let mut cand: Vec<usize> = if n <= max_show { (0..n).collect() } else { (0..max_show).collect() };
        let forced = cur.filter(|&c| n > max_show && c >= max_show);
        if let Some(c) = forced { cand[max_show - 1] = c; }
        let more_w = self.ui_font.text_width("更多分类", DISC_CHIP_FONT) as i32 + 6 + 24 + DISC_CHIP_PAD * 2;
        let limit = DISC_CARD_W - more_w - DISC_CHIP_GAP;
        let mut entries: Vec<(usize, String, i32)> = Vec::new();
        for idx in cand {
            let title = self.explore_kinds.get(idx).map(|k| k.title.clone()).unwrap_or_default();
            let label = self.ui_fit_text(&title, DISC_CHIP_FONT, (DISC_CHIP_MAX_W - DISC_CHIP_PAD * 2).max(40));
            let w = (self.ui_text_width(&label, DISC_CHIP_FONT) as i32 + DISC_CHIP_PAD * 2).clamp(80, DISC_CHIP_MAX_W);
            entries.push((idx, label, w));
        }
        let mut chosen: Vec<(usize, String, i32)> = Vec::new();
        let mut used = 0i32;
        if let Some(fidx) = forced {
            if let Some(pos) = entries.iter().position(|e| e.0 == fidx) {
                let fw = entries[pos].2;
                for e in entries.iter().take(pos) {
                    let add = if chosen.is_empty() { e.2 } else { DISC_CHIP_GAP + e.2 };
                    if used + add + DISC_CHIP_GAP + fw <= limit {
                        used += add;
                        chosen.push(e.clone());
                    }
                }
                chosen.push(entries[pos].clone());
            }
        } else {
            for e in entries.iter() {
                let add = if chosen.is_empty() { e.2 } else { DISC_CHIP_GAP + e.2 };
                if used + add <= limit {
                    used += add;
                    chosen.push(e.clone());
                } else { break; }
            }
        }
        if chosen.is_empty() {
            if let Some(e) = entries.first() { chosen.push(e.clone()); }
        }
        let mut x = DISC_CARD_X;
        for (idx, label, w) in chosen {
            bar.items.push(DiscoverChipItem { idx, x, w, label });
            x += w + DISC_CHIP_GAP;
        }
        if bar.items.len() < n { bar.more = Some((x, more_w)); }
        bar
    }

    /// 方案 B 主推书大卡：左封面 + 右侧标签/书名/作者/简介 + 底部操作按钮。
    fn render_discover_hero(&mut self, canvas: &mut Canvas, sb: &OnlineSearchBook) {
        draw_ui_card(canvas, DISC_CARD_X, DISC_HERO_Y, DISC_CARD_W, DISC_HERO_H, G_BORDER_SOFT, 2.0);
        let name = sb.name.clone();
        let author = sb.author.clone();
        let kind = sb.kind.clone().unwrap_or_default();
        let intro = sb.intro.clone().unwrap_or_default();
        let latest = sb.last_chapter.clone().unwrap_or_default();
        let cover_url = sb.cover_url.clone().unwrap_or_default();
        let word_count = sb.word_count.clone().unwrap_or_default();
        self.draw_discover_cover(canvas, DISC_HERO_COVER_X, DISC_HERO_COVER_Y, DISC_HERO_COVER_W, DISC_HERO_COVER_H, &name, &author, &cover_url, true);

        let tx = DISC_HERO_TEXT_X;
        let max_w = DISC_HERO_TEXT_R - tx;
        let tag_h = 38;
        let tag_font = FS_META;
        let tag_y = DISC_HERO_COVER_Y;
        let label = "编辑精选";
        let tw = self.ui_font.text_width(label, tag_font) as i32;
        let w = tw + 24;
        canvas.fill_round_rect(tx, tag_y, w, tag_h, tag_h / 2, 0);
        self.ui_font.draw_text_ink_left_center_y(canvas, tx + 12, tag_y + tag_h / 2, label, tag_font, 255);
        let tag_x = tx + w + 10;
        let kind = kind.trim().to_string();
        if !kind.is_empty() {
            let avail = max_w - (tag_x - tx);
            if avail >= 70 {
                let kl = self.ui_fit_text(&kind, tag_font, (avail.min(280)) - 24);
                let kw = (self.ui_text_width(&kl, tag_font) as i32 + 24).min(avail);
                canvas.fill_round_rect(tag_x, tag_y, kw, tag_h, tag_h / 2, 255);
                canvas.stroke_round_rect(tag_x, tag_y, kw, tag_h, tag_h / 2, 2.0, G_SHADOW);
                let lw = self.ui_text_width(&kl, tag_font) as i32;
                self.ui_draw_text_ink(canvas, tag_x + (kw - lw) / 2, tag_y + tag_h / 2, &kl, tag_font, G_MUTED_SOFT);
            }
        }

        let name_clean = clean_book_title(&name);
        let title = self.ui_fit_text(&name_clean, FS_TITLE, max_w);
        let title_h = self.ui_ink_height(&title, FS_TITLE).max(1);
        let mut flow_top = tag_y + tag_h + 10;
        self.ui_draw_text_ink(canvas, tx, flow_top + title_h / 2, &title, FS_TITLE, G_INK);
        flow_top += title_h;

        let mut meta_parts: Vec<String> = Vec::new();
        let author_clean = clean_book_author(&author);
        if author_clean != "未知作者" || !author.trim().is_empty() { meta_parts.push(author_clean); }
        if !word_count.trim().is_empty() { meta_parts.push(word_count.trim().to_string()); }
        if !meta_parts.is_empty() {
            let meta = self.ui_fit_text(&meta_parts.join(" · "), FS_BODY, max_w);
            let mh = self.ui_ink_height(&meta, FS_BODY).max(1);
            flow_top += 10;
            self.ui_draw_text_ink(canvas, tx, flow_top + mh / 2, &meta, FS_BODY, G_MUTED);
            flow_top += mh;
        }

        // 简介按实际行高排布，按剩余高度限制行数（最多 3 行），绝不压到按钮区
        let intro_top = flow_top + 12;
        let intro_bottom = DISC_HERO_BTN_Y - 8;
        let clean_intro = Self::sanitize_online_text(&intro).replace(['\r', '\n', '\t'], " ").trim().to_string();
        if clean_intro.is_empty() {
            let ih = self.ui_ink_height("暂无简介", FS_BODY).max(1);
            if intro_top + ih <= intro_bottom {
                self.ui_draw_text_ink(canvas, tx, intro_top + ih / 2, "暂无简介", FS_BODY, G_MUTED_SOFT);
            }
        } else {
            let mut lines = self.ui_wrap_text(&clean_intro, FS_BODY, max_w as usize);
            let max_h = (intro_bottom - intro_top).max(0);
            let gap = 8i32;
            let mut allowed = 0usize;
            let mut used_h = 0i32;
            for line in lines.iter().take(3) {
                let lh = self.ui_ink_height(line, FS_BODY).max(1);
                let add = if allowed == 0 { lh } else { gap + lh };
                if used_h + add > max_h { break; }
                used_h += add;
                allowed += 1;
            }
            if allowed > 0 {
                self.ui_ellipsize_lines(&mut lines, allowed, FS_BODY, max_w);
                let mut iy = intro_top;
                for (i, line) in lines.iter().enumerate() {
                    if i >= allowed { break; }
                    let lh = self.ui_ink_height(line, FS_BODY).max(1);
                    self.ui_draw_text_ink(canvas, tx, iy + lh / 2, line, FS_BODY, G_MUTED_SOFT);
                    iy += lh + gap;
                }
            }
        }

        let by = DISC_HERO_BTN_Y;
        let bh = DISC_HERO_BTN_H;
        self.draw_discover_round_btn(canvas, tx, by, DISC_HERO_PRIMARY_W, bh, "开始阅读", FS_CONTROL, true);
        let in_shelf = self.discover_existing_book_id(sb).is_some();
        let sec_label = if in_shelf { "已在书架" } else { "加入书架" };
        let sx = tx + DISC_HERO_PRIMARY_W + DISC_HERO_BTN_GAP;
        self.draw_discover_round_btn(canvas, sx, by, DISC_HERO_SECONDARY_W, bh, sec_label, FS_CONTROL, false);
        let latest = latest.trim().to_string();
        if !latest.is_empty() {
            let latest_txt = if latest.starts_with("更新至") { latest } else { format!("更新至 {}", latest) };
            let max_latest_w = (DISC_HERO_TEXT_R - (sx + DISC_HERO_SECONDARY_W) - 24).max(80);
            let lf = self.ui_fit_text(&latest_txt, FS_META, max_latest_w);
            let lw = self.ui_text_width(&lf, FS_META) as i32;
            self.ui_draw_text_ink(canvas, DISC_HERO_TEXT_R - lw, by + bh / 2, &lf, FS_META, G_MUTED);
        }
    }

    /// 推荐区标题行：更多推荐 + 页码统计 + 右侧换一批。
    fn render_discover_section(&mut self, canvas: &mut Canvas, pages: usize) {
        let total = self.explore_books.len();
        let page = (self.explore_book_page + 1).min(pages);
        let cy = DISC_SECTION_CY;
        let title = "更多推荐";
        let tw = self.ui_font.text_width(title, FS_TITLE) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, cy, title, FS_TITLE, G_INK);
        let refresh = "换一批";
        let rw = self.ui_font.text_width(refresh, FS_BODY) as i32;
        let icon_sz = 28;
        let total_w = icon_sz + 8 + rw;
        let rx = DISC_CARD_X + DISC_CARD_W - total_w;
        let meta = format!("第 {} / {} 页 · 共 {} 本", page, pages, total);
        let meta_x = 56 + tw + 14;
        let meta_max = (rx - 24 - meta_x).max(80);
        let meta_fit = self.ui_fit_text(&meta, FS_BODY, meta_max);
        self.ui_draw_text_ink(canvas, meta_x, cy, &meta_fit, FS_BODY, G_MUTED);
        draw_icon(canvas, Icon::Refresh, rx, cy - icon_sz / 2, icon_sz, G_MUTED_SOFT);
        self.ui_font.draw_text_ink_left_center_y(canvas, rx + icon_sz + 8, cy, refresh, FS_BODY, G_MUTED_SOFT);
    }

    /// 推荐小卡：左小封面 + 右书名/标签/作者/两行简介/最新章节。
    fn render_discover_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, sb: &OnlineSearchBook) {
        draw_ui_card(canvas, x, y, DISC_GRID_CARD_W, DISC_GRID_CARD_H, G_SHADOW, 2.0);
        let name = sb.name.clone();
        let author = sb.author.clone();
        let kind = sb.kind.clone().unwrap_or_default();
        let intro = sb.intro.clone().unwrap_or_default();
        let latest = sb.last_chapter.clone().unwrap_or_default();
        let cover_url = sb.cover_url.clone().unwrap_or_default();
        let cx = x + DISC_GRID_CARD_PAD;
        let cy = y + (DISC_GRID_CARD_H - DISC_GRID_COVER_H) / 2;
        self.draw_discover_cover(canvas, cx, cy, DISC_GRID_COVER_W, DISC_GRID_COVER_H, &name, &author, &cover_url, false);
        let tx = x + DISC_GRID_TEXT_OFF;
        let max_w = DISC_GRID_CARD_W - DISC_GRID_TEXT_OFF - DISC_GRID_CARD_PAD;
        let tag_font = FS_META;
        let kind = kind.trim().to_string();
        let mut tag_label = String::new();
        let mut tag_w = 0i32;
        if !kind.is_empty() {
            tag_label = self.ui_fit_text(&kind, tag_font, 160);
            tag_w = self.ui_text_width(&tag_label, tag_font) as i32 + 24;
        }
        let name_clean = clean_book_title(&name);
        let title_max = max_w - if tag_w > 0 { tag_w + 8 } else { 0 };
        let title = self.ui_fit_text(&name_clean, FS_ITEM_TITLE, title_max.max(80));
        let title_top = y + 16;
        let title_h = self.ui_ink_height(&title, FS_ITEM_TITLE).max(1);
        let title_cy = title_top + title_h / 2;
        self.ui_draw_text_ink(canvas, tx, title_cy, &title, FS_ITEM_TITLE, G_INK);
        if tag_w > 0 {
            let title_w = self.ui_ink_width(&title, FS_ITEM_TITLE);
            let tag_x = (tx + title_w + 8).min(tx + max_w - tag_w);
            let tag_h = (self.ui_ink_height(&tag_label, tag_font) + 12).max(36);
            let tag_y = (title_cy - tag_h / 2).max(y + 8);
            canvas.fill_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 237);
            canvas.stroke_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 2.0, G_SUNK);
            self.ui_draw_text_ink_center(canvas, tag_x + tag_w / 2, tag_y + tag_h / 2, &tag_label, tag_font, G_INK2);
        }
        let mut content_bottom = title_top + title_h;
        let author_clean = clean_book_author(&author);
        if author_clean != "未知作者" || !author.trim().is_empty() {
            let a = self.ui_fit_text(&author_clean, FS_META, max_w);
            let ah = self.ui_ink_height(&a, FS_META).max(1);
            let a_top = content_bottom + crate::draw::MIN_UI_LINE_GAP;
            self.ui_draw_text_ink(canvas, tx, a_top + ah / 2, &a, FS_META, G_MUTED);
            content_bottom = a_top + ah;
        }
        let latest = latest.trim().to_string();
        let latest_fit = if latest.is_empty() { String::new() } else { self.ui_fit_text(&latest, FS_META, max_w) };
        let latest_h = if latest_fit.is_empty() { 0 } else { self.ui_ink_height(&latest_fit, FS_META).max(1) };
        let mut intro_bottom = y + DISC_GRID_CARD_H - 12;
        if latest_h > 0 {
            let latest_cy = y + DISC_GRID_CARD_H - 12 - latest_h / 2;
            self.ui_draw_text_ink(canvas, tx, latest_cy, &latest_fit, FS_META, G_MUTED);
            intro_bottom = y + DISC_GRID_CARD_H - 12 - latest_h - 8;
        }
        let intro_top = content_bottom + 8;
        let clean_intro = Self::sanitize_online_text(&intro).replace(['\r', '\n', '\t'], " ").trim().to_string();
        if clean_intro.is_empty() {
            let ih = self.ui_ink_height("暂无简介", FS_BODY).max(1);
            if intro_top + ih <= intro_bottom {
                self.ui_draw_text_ink(canvas, tx, intro_top + ih / 2, "暂无简介", FS_BODY, G_MUTED_SOFT);
            }
        } else {
            let mut lines = self.ui_wrap_text(&clean_intro, FS_BODY, max_w as usize);
            let avail = (intro_bottom - intro_top).max(0);
            let gap = crate::draw::MIN_UI_LINE_GAP;
            let mut allowed = 0usize;
            let mut used_h = 0i32;
            for line in lines.iter().take(2) {
                let lh = self.ui_ink_height(line, FS_BODY).max(1);
                let add = if allowed == 0 { lh } else { gap + lh };
                if used_h + add > avail { break; }
                used_h += add;
                allowed += 1;
            }
            if allowed > 0 {
                self.ui_ellipsize_lines(&mut lines, allowed, FS_BODY, max_w);
                let mut ty = intro_top + ((avail - used_h) / 2).max(0);
                for (i, line) in lines.iter().enumerate() {
                    if i >= allowed { break; }
                    let lh = self.ui_ink_height(line, FS_BODY).max(1);
                    self.ui_draw_text_ink(canvas, tx, ty + lh / 2, line, FS_BODY, G_MUTED_SOFT);
                    ty += lh + gap;
                }
            }
        }
    }

    /// 发现页封面：有缓存图则等比裁切填充，否则绘制按尺寸自适应的占位封面。
    fn draw_discover_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, name: &str, author: &str, cover_url: &str, dark_placeholder: bool) {
        let cover_url = cover_url.trim();
        let cover_hash = if cover_url.is_empty() { String::new() } else { Self::fnv_id(&absolute_url(&self.explore_source_url, cover_url)) };
        let radius = Canvas::ui_radius(w, h);
        let mut drawn = false;
        if !cover_hash.is_empty() {
            if let Some(Some(img)) = self.explore_covers.get(&cover_hash) {
                image::blit_fill(canvas, img, x, y, w, h, radius, self.config.dark_mode);
                drawn = true;
            }
        }
        if !drawn {
            self.draw_discover_cover_placeholder(canvas, x, y, w, h, name, author, dark_placeholder);
        }
        let border = if dark_placeholder && !drawn { 42 } else { G_BORDER };
        canvas.stroke_round_rect(x, y, w, h, radius, 2.0, border);
    }

    /// 发现页无封面占位：浅灰/深色底 + 右下角书名首字水印 + 左上书名、左下作者（按封面尺寸缩放）。
    fn draw_discover_cover_placeholder(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, author: &str, dark: bool) {
        let radius = Canvas::ui_radius(w, h);
        canvas.fill_round_rect(x, y, w, h, radius, if dark { 42 } else { G_SURFACE_ALT });
        let t = title.trim();
        let title = if t.is_empty() { "无题" } else { t };
        let wm_ch = title.chars().find(|c| c.is_alphanumeric()).or_else(|| title.chars().next()).unwrap_or('书');
        let wm_up: String = wm_ch.to_uppercase().collect();
        let wm = if wm_up.is_empty() { wm_ch.to_string() } else { wm_up };
        use crate::typography::cover as cv;
        let wm_code = ((w as f32) * cv::DISCOVER_WATERMARK_RATIO).round().max(24.0) as u32;
        let wm_margin = ((w as f32) * 0.04).round().max(6.0) as i32;
        self.cover_draw_watermark(canvas, x, y, w, h, &wm, wm_code, if dark { 64 } else { 214 }, wm_margin, wm_margin, true);
        let large = w >= 200;
        let margin = if large { 14 } else { 8 };
        let max_w = (w - margin * 2).max(24);
        let title_size = if large { cv::DISCOVER_TITLE_LARGE } else { cv::DISCOVER_TITLE_SMALL };
        let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
        if lines.is_empty() { lines.push("无题".to_string()); }
        self.cover_ellipsize(&mut lines, use_ui, if large { 3 } else { 2 }, title_size, max_w);
        let mut ty = y + margin;
        let line_step = if large { 26 } else { 18 };
        let title_color = if dark { 255 } else { G_INK };
        for line in lines.iter() {
            self.cover_draw_text(canvas, x + margin, ty, line, title_size, title_color);
            ty += line_step;
        }
        let author_size = if large { cv::DISCOVER_AUTHOR_LARGE } else { cv::DISCOVER_AUTHOR_SMALL };
        let author_clean = clean_book_author(author);
        let a_fit = self.cover_fit(&author_clean, author_size, max_w);
        let a_px = (self.cover_size(author_size) as f32 * self.ui_font.scale).round() as i32;
        let ay = y + h - margin - a_px - 2;
        self.cover_draw_text(canvas, x + margin, ay, &a_fit, author_size, if dark { 200 } else { G_MUTED });
    }

    fn draw_discover_round_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool) {
        let r = 12;
        if primary {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            self.draw_centered_text(canvas, x, y, w, h, label, size, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, size, G_INK);
        }
    }

    fn draw_discover_chip_bg(&self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, selected: bool) {
        let r = Canvas::ui_radius(w, h);
        if selected {
            canvas.fill_round_rect(x, y, w, h, r, 0);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        }
    }

    fn draw_discover_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, selected: bool) {
        self.draw_discover_chip_bg(canvas, x, y, w, h, selected);
        let color = if selected { 255 } else { 68 };
        let lw = self.ui_text_width(label, DISC_CHIP_FONT) as i32;
        self.ui_draw_text_ink(canvas, x + (w - lw) / 2, y + h / 2, label, DISC_CHIP_FONT, color);
    }

    fn draw_discover_pager_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) {
        let r = Canvas::ui_radius(w, h);
        if enabled {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, G_INK);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, G_MUTED_SOFT);
        }
    }

    fn draw_discover_current_pill(&mut self, canvas: &mut Canvas, x: i32, y: i32) {
        canvas.fill_round_rect(x, y, 96, 44, 12, 0);
        self.draw_centered_text(canvas, x, y, 96, 44, "当前", FS_META, 255);
    }

    /// 发现页书源/分类选择浮层（全屏列表，保留底部导航）。
    fn render_discover_picker(&mut self, canvas: &mut Canvas, source_mode: bool) {
        let (title, meta) = if source_mode {
            let list = self.discover_sources();
            let pages = ((list.len() + PICK_ROWS - 1) / PICK_ROWS).max(1);
            let page = self.discover_src_page.min(pages - 1);
            let cur = list.iter().position(|&i| {
                self.sources.get(i).and_then(|v| v.get("bookSourceUrl")).and_then(|u| u.as_str()) == Some(self.explore_source_url.as_str())
            }).map(|p| p + 1).unwrap_or(0);
            let meta = if cur > 0 {
                format!("当前第 {} · 共 {} 个 · 第 {} / {} 页", cur, list.len(), page + 1, pages)
            } else {
                format!("共 {} 个 · 第 {} / {} 页", list.len(), page + 1, pages)
            };
            ("切换书源".to_string(), meta)
        } else {
            let total = self.explore_kinds.len();
            let pages = ((total + PICK_ROWS - 1) / PICK_ROWS).max(1);
            let page = self.discover_cat_page.min(pages - 1);
            ("选择分类".to_string(), format!("共 {} 个 · 第 {} / {} 页", total, page + 1, pages))
        };
        let title_w = self.ui_font.text_width(&title, FS_TITLE) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, 48, &title, FS_TITLE, G_INK);
        let meta_max = (sw() - 56 - 56 - title_w - 24).max(120);
        let meta_fit = self.ui_fit_text(&meta, FS_BODY, meta_max);
        self.ui_draw_text_ink_right(canvas, sw() - 56, 48, &meta_fit, FS_BODY, G_MUTED);
        canvas.fill_rect(56, DISC_HEADER_RULE_Y, sw() - 112, 2, G_SUNK);

        let (count, page) = if source_mode {
            let list = self.discover_sources();
            (list.len(), self.discover_src_page)
        } else {
            (self.explore_kinds.len(), self.discover_cat_page)
        };
        let pages = ((count + PICK_ROWS - 1) / PICK_ROWS).max(1);
        let page = page.min(pages - 1);
        if source_mode {
            let list = self.discover_sources();
            for i in 0..PICK_ROWS {
                let idx = page * PICK_ROWS + i;
                let Some(&src_idx) = list.get(idx) else { break; };
                let (name, url, group) = {
                    let v = &self.sources[src_idx];
                    (
                        v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("未命名书源").to_string(),
                        v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        v.get("bookSourceGroup").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                    )
                };
                let cur = url == self.explore_source_url;
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                draw_ui_card(canvas, 40, ry, sw() - 80, PICK_ROW_H, if cur { G_INK } else { G_BORDER_SOFT }, if cur { 2.5 } else { 2.0 });
                let name_max = sw() - 80 - 24 - 24 - if cur { 130 } else { 24 };
                let nm = self.ui_fit_text(&name, FS_ITEM_TITLE, name_max);
                self.ui_draw_text(canvas, 64, ry + 16, &nm, FS_ITEM_TITLE, G_INK);
                let sub = if group.is_empty() { truncate(&url, 44) } else { format!("{} · {}", truncate(&group, 14), truncate(&url, 34)) };
                let sub = self.ui_fit_text(&sub, FS_META, sw() - 80 - 24 - 24);
                self.ui_draw_text(canvas, 64, ry + 68, &sub, FS_META, G_MUTED);
                if cur { self.draw_discover_current_pill(canvas, sw() - 40 - 24 - 96, ry + (PICK_ROW_H - 44) / 2); }
            }
        } else {
            let cur_url = self.explore_kind_url.clone();
            for i in 0..PICK_ROWS {
                let idx = page * PICK_ROWS + i;
                let Some(k) = self.explore_kinds.get(idx) else { break; };
                let title_k = k.title.clone();
                let url = k.url.clone().unwrap_or_default();
                let cur = url.trim() == cur_url.trim();
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                draw_ui_card(canvas, 40, ry, sw() - 80, PICK_ROW_H, if cur { G_INK } else { G_BORDER_SOFT }, if cur { 2.5 } else { 2.0 });
                let name_max = sw() - 80 - 24 - 24 - if cur { 130 } else { 24 };
                let nm = self.ui_fit_text(&title_k, FS_ITEM_TITLE, name_max);
                self.ui_draw_text_ink(canvas, 64, ry + PICK_ROW_H / 2, &nm, FS_ITEM_TITLE, G_INK);
                if cur { self.draw_discover_current_pill(canvas, sw() - 40 - 24 - 96, ry + (PICK_ROW_H - 44) / 2); }
            }
        }
        if count == 0 {
            let msg = if source_mode { "暂无可选书源" } else { "暂无可用分类" };
            self.ui_draw_text_centered(canvas, 40, PICK_LIST_Y, sw() - 80, (DISC_PAGER_RULE_Y - PICK_LIST_Y - 16).max(120), msg, FS_TITLE, G_MUTED);
        }
        canvas.fill_rect(56, DISC_PAGER_RULE_Y, sw() - 112, 2, G_SUNK);
        self.draw_button(canvas, 56, DISC_PAGER_Y, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
        let label = format!("第 {} / {} 页", page + 1, pages);
        let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
        let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
        self.draw_bottom_info(canvas, &label, FS_BODY, G_INK2, 316, prev_x, DISC_PAGER_Y, BOTTOM_ROW_H);
        self.draw_discover_pager_btn(canvas, prev_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "上一页", page > 0);
        self.draw_discover_pager_btn(canvas, next_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "下一页", page + 1 < pages);
        self.render_nav(canvas, 1);
    }

    pub(crate) fn draw_toggle_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        let w = 92i32; let h = 48i32; let r = 24i32;
        if on {
            canvas.fill_round_rect(x, y, w, h, r, G_INK);
            canvas.fill_round_rect(x + w - 44, y + 4, 40, 40, 20, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            canvas.fill_round_rect(x + 4, y + 4, 40, 40, 20, 102);
        }
    }

    /// 禁用态开关：浅灰描边 + 灰圆点（B2 自动切换未满足条件时）
    pub(crate) fn draw_toggle_disabled(&self, canvas: &mut Canvas, x: i32, y: i32) {
        let w = 92i32; let h = 48i32; let r = 24i32;
        canvas.fill_round_rect(x, y, w, h, r, 255);
        canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        canvas.fill_round_rect(x + 4, y + 4, 40, 40, 20, 198);
    }

    fn draw_settings_row(&mut self, canvas: &mut Canvas, rx: i32, rw: i32, y: i32, h: i32, icon: Icon, label: &str, value: &str, kind: u8, on: bool) {
        draw_ui_card(canvas, rx, y, rw, h, G_BORDER, 2.0);
        draw_icon(canvas, icon, rx + 30, y + (h - 44) / 2, 44, G_INK);
        let max_text_w = (rw - 102 - 120).max(120);
        let label_fit = self.ui_fit_text(label, FS_BODY, max_text_w);
        let value_fit = self.ui_fit_text(value, FS_META, max_text_w);
        self.ui_draw_pair_lines(canvas, rx + 102, y, h, &label_fit, FS_BODY, G_INK, &value_fit, FS_META, G_MUTED);
        let by = y + (h - 64) / 2;
        if kind == 1 {
            // 刷新模式：减 / 加（与亮度/暖光同尺寸同位置）
            self.draw_button(canvas, rx + rw - 236, by, 100, 64, "-", FS_CONTROL, false);
            self.draw_button(canvas, rx + rw - 124, by, 100, 64, "+", FS_CONTROL, false);
        } else if kind == 2 {
            self.draw_toggle_switch(canvas, rx + rw - 24 - 92, y + (h - 48) / 2, on);
        } else if kind == 3 {
            // 开关移到加减按钮左侧；减 / 加统一 100×64，与刷新模式对齐
            let sw_x = rx + rw - 236 - 16 - 92;
            self.draw_toggle_switch(canvas, sw_x, y + (h - 48) / 2, on);
            self.draw_button(canvas, rx + rw - 236, by, 100, 64, "-", FS_CONTROL, false);
            self.draw_button(canvas, rx + rw - 124, by, 100, 64, "+", FS_CONTROL, false);
        } else {
            self.ui_draw_text_ink_right(canvas, rx + rw - 28, y + h / 2, ">", FS_CONTROL, G_MUTED);
        }
    }

    /// 「我的」页左栏设备信息卡：型号 / 固件 / 地址 + 顶部电量·无线·蓝牙状态行。
    /// 返回 (型号, 固件, 电量文本, 地址文本, 无线开, 无线连, 蓝牙开)。
    fn device_info_values(&mut self) -> (String, String, String, String, bool, bool, bool) {
        let p = crate::device::detect_cached();
        let (wifi_on, wifi_conn) = self.wifi_status_cached();
        let bt_on = self.bluetooth_enabled();
        let (batt, _charging) = self.battery_status_cached();
        // 充电状态只改图标，下面百分比文本保持不变
        let batt_s = match batt {
            Some(v) => format!("{}%", v),
            None => "未知".to_string(),
        };
        // 设备信息卡「地址」只在 Web 服务开启且 WiFi 已连接时显示完整地址（前缀「地址:」由卡片绘制）
        let addr = if self.web.is_none() {
            "未开启".to_string()
        } else if wifi_conn {
            self.web_address()
        } else {
            "未连接".to_string()
        };
        // 设备信息卡首行型号去掉「Kindle」前缀，让后续型号文字更靠前、显示更完整
        let model = p.name.strip_prefix("Kindle").map(|v| v.trim()).filter(|v| !v.is_empty()).unwrap_or(p.name).to_string();
        (model, firmware_display(&p.firmware), batt_s, addr, wifi_on, wifi_conn, bt_on)
    }

    /// 设备信息卡（三行版 · 方案 A）：x=40、y=138，三张 364×104 卡片（间距 6），
    /// 与右栏「屏幕亮度 / 暖光调节 / 刷新模式」三行逐行对齐（138 / 248 / 358）。
    /// 第一张为深色头牌（机型 / 固件，不显示电量）；第二张为三格等分「无线 / 蓝牙 / 电池」，细线分隔、
    /// 每格 X 轴居中，图标墨迹高 28（与「暖光调节」文字等高）、状态文字 20px（与「0 / 24」同字号）；
    /// 第三张为「Web 访问」：标题 27px 黑色，下方「地址:」灰色前缀紧贴地址（21px）。
    fn draw_device_info_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, step: i32) {
        let (model, firmware, batt_text, _addr, wifi_on, wifi_conn, bt_on) = self.device_info_values();
        let (batt_pct, batt_charging) = self.battery_status_cached();
        let row_h = 104i32;
        let inner_w = w - 40;

        // ---------- 第一张：深色头牌（机型 27px / 固件 21px） ----------
        let row1 = y;
        draw_ui_card(canvas, x, row1, w, row_h, G_INK, 2.0);
        canvas.fill_round_rect(x + 2, row1 + 2, w - 4, row_h - 4, 10, G_INK);

        let model_shown = self.ui_fit_text(&model, FS_BODY, inner_w);
        let fw_text = format!("固件：{}", firmware);
        let fw_shown = self.ui_fit_text(&fw_text, FS_META, inner_w);
        self.ui_draw_pair_lines(canvas, x + 20, row1, row_h, &model_shown, FS_BODY, 255, &fw_shown, FS_META, 204);

        // ---------- 第三张：无线 / 蓝牙 / 电池 三格等分（细线分隔，每格 X 轴居中） ----------
        let row2 = y + step * 2;
        draw_ui_card(canvas, x, row2, w, row_h, G_BORDER, 2.0);
        let ink_h = 28.0f32;
        let icon_cy = (row2 + 31) as f32; // 图标墨迹带 top 17..45，中心 y=31（与右栏 27px 标签同高）
        let text_cy = row2 + 72;          // 文字 20px 行高 28，top 58 → 中心 y=72（与右栏小字同基线）
        // 三格边界（卡片内坐标）：0..121 / 121..242 / 242..364；分隔线 1px，上下各内缩 18px
        let cell_x = [x, x + 121, x + 242];
        let cell_w = [121i32, 121, w - 242];
        canvas.fill_rect(x + 121, row2 + 18, 1, 68, 201);
        canvas.fill_rect(x + 242, row2 + 18, 1, 68, 201);

        // 无线：图标墨迹 35.5×28，状态文字 20px
        let wifi_text = if wifi_conn { "已连接" } else if wifi_on { "已开启" } else { "关闭" };
        let wifi_w = crate::icon::status_wifi_width(ink_h, 3.0);
        let wifi_x = cell_x[0] as f32 + (cell_w[0] as f32 - wifi_w) * 0.5;
        crate::icon::draw_status_wifi(canvas, wifi_x, icon_cy, ink_h, 3.0, if wifi_on { G_INK } else { G_BORDER }, wifi_on);
        let wifi_fit = self.ui_fit_text(wifi_text, FS_META, cell_w[0] - 8);
        let wifi_tw = self.ui_text_width(&wifi_fit, FS_META) as i32;
        let wifi_tx = cell_x[0] + (cell_w[0] - wifi_tw) / 2;
        self.ui_draw_text_ink(canvas, wifi_tx, text_cy, &wifi_fit, FS_META, if wifi_on { G_INK } else { G_MUTED });

        // 蓝牙：圆角方框轮廓 28×28 + 内部符文（关闭态整体灰色，无斜杠）
        let bt_text = if bt_on { "开启" } else { "关闭" };
        let bt_w = crate::icon::status_bt_outline_width(ink_h);
        let bt_x = cell_x[1] as f32 + (cell_w[1] as f32 - bt_w) * 0.5;
        crate::icon::draw_status_bluetooth_outline(canvas, bt_x + bt_w * 0.5, icon_cy, ink_h, if bt_on { G_INK } else { G_BORDER });
        let bt_fit = self.ui_fit_text(bt_text, FS_META, cell_w[1] - 8);
        let bt_tw = self.ui_text_width(&bt_fit, FS_META) as i32;
        let bt_tx = cell_x[1] + (cell_w[1] - bt_tw) / 2;
        self.ui_draw_text_ink(canvas, bt_tx, text_cy, &bt_fit, FS_META, if bt_on { G_INK } else { G_MUTED });

        // 电池：图标 56×28 等比（不变形），文字 20px 超宽时 20→16 逐级缩小
        let bat_w = crate::icon::status_battery_width(ink_h);
        let bat_x = cell_x[2] as f32 + (cell_w[2] as f32 - bat_w) * 0.5;
        let bat_on = batt_pct.is_some();
        crate::icon::draw_status_battery(canvas, bat_x, icon_cy, ink_h, batt_pct, batt_charging, if bat_on { G_INK } else { G_BORDER });
        let bat_fit = self.ui_fit_text(&batt_text, FS_META, cell_w[2] - 8);
        let bat_tw = self.ui_text_width(&bat_fit, FS_META) as i32;
        let bat_tx = cell_x[2] + (cell_w[2] - bat_tw) / 2;
        self.ui_draw_text_ink(canvas, bat_tx, text_cy, &bat_fit, FS_META, if bat_on { G_INK } else { G_MUTED });

        // ---------- 第二张：存储空间（标题 + 已用/总容量） ----------
        let row3 = y + step;
        draw_ui_card(canvas, x, row3, w, row_h, G_BORDER, 2.0);
        let (total_b, used_b, _avail_b) = super::filemanage::stat_us();
        let storage_s = if total_b >= 1024 * 1024 * 1024 {
            format!("已用 {:.1}G / {:.1}G", used_b as f64 / 1073741824.0, total_b as f64 / 1073741824.0)
        } else {
            format!("已用 {} / {}", super::filemanage::fm_size(used_b), super::filemanage::fm_size(total_b))
        };
        let storage_shown = self.ui_fit_text(&storage_s, FS_META, inner_w);
        let (cy3a, cy3b) = self.ui_pair_centers(row3, row_h, "存储空间", FS_BODY, &storage_shown, FS_META);
        self.ui_draw_text_ink(canvas, x + 20, cy3a, "存储空间", FS_BODY, G_INK);
        self.ui_draw_text_ink(canvas, x + 20, cy3b, &storage_shown, FS_META, G_MUTED);
    }

    fn render_settings(&mut self, canvas: &mut Canvas) {
        // 顶部：品牌徽记（人像）+ 右上角「退出软件」
        self.draw_brand_header(canvas, Icon::User);
        let exit_label = "退出软件";
        let exit_w = (self.ui_text_width(exit_label, FS_CONTROL) as i32 + 40).max(148);
        let exit_h = (self.ui_line_box(FS_CONTROL).height + 20).max(56);
        self.draw_button(canvas, sw() - 40 - exit_w, 16, exit_w, exit_h, exit_label, FS_CONTROL, false);
        canvas.fill_rect(40, 92, sw() - 80, 2, G_BORDER_SOFT);
        // 两栏布局由当前字号档位的字体度量推导（渲染与点击共用）
        let layout = self.settings_layout();

        // 左栏：设备信息卡（三张卡片与右栏首三行逐行对齐）
        let lx = 40i32; let lw = 364i32;
        self.ui_draw_text(canvas, lx, layout.header_display_y, "设备信息", FS_META, G_MUTED);
        let dev_step = layout.display[1].y - layout.display[0].y;
        self.draw_device_info_card(canvas, lx, layout.display[0].y, lw, dev_step);
        // 左栏（方案 B）：分组「快捷开关」（无边框列表行，只切换开关）/「服务」（深描边图标卡，点卡片进配置）
        let web_on = self.web.is_some();
        let ssh_on = Self::ssh_running();
        let (wifi_on, wifi_conn) = self.wifi_status_cached();
        let bt_on = self.bluetooth_enabled();
        let wifi_sub = if wifi_on { if wifi_conn { "已连接" } else { "已开启" } } else { "已关闭" };
        let toggles: [(Icon, &str, bool, &str); 5] = [
            (Icon::Moon, "夜间模式", self.config.dark_mode, if self.config.dark_mode { "已开启" } else { "已关闭" }),
            (if wifi_on { Icon::WifiOn } else { Icon::WifiOff }, "无线网络", wifi_on, wifi_sub),
            (if bt_on { Icon::BluetoothOn } else { Icon::BluetoothOff }, "蓝牙", bt_on, if bt_on { "已开启" } else { "已关闭" }),
            (Icon::Terminal, "SSH 服务", ssh_on, if ssh_on { "已开启" } else { "已关闭" }),
            (Icon::Globe, "Web 服务", web_on, if web_on { "已开启" } else { "已关闭" }),
        ];
        // 快捷开关：5 行与右栏「内容与资源」5 张卡片逐一对齐
        // 左栏两组的图标槽中线与文字左起点共用同一套坐标，保证「快捷开关」与「远程书库」逐行对齐
        let icon_slot = 44i32;
        let icon_x = lx + 14;
        let text_x = icon_x + icon_slot + 8;
        let toggle_x = lx + lw - 14 - 92;
        self.ui_draw_text(canvas, lx, layout.header_content_y, "快捷开关", FS_META, G_MUTED);
        for (i, (icon, label, on, sub)) in toggles.iter().enumerate() {
            let slot = layout.content[i];
            // 与右栏「阅读与显示 / 内容与资源」行内图标同尺寸（44px），避免左右两列图标一大一小
            draw_icon(canvas, *icon, icon_x, slot.y + (slot.h - icon_slot) / 2, icon_slot, G_INK);
            let max_text_w = (toggle_x - 4 - text_x).max(80);
            let label_fit = self.ui_fit_text(label, FS_BODY, max_text_w);
            let sub_fit = self.ui_fit_text(sub, FS_META, max_text_w);
            // 与卡片内“大字+小字”一致：按实际墨迹高度整体垂直居中，间距统一为 UI_TEXT_PAIR_GAP
            self.ui_draw_pair_lines(canvas, text_x, slot.y, slot.h, &label_fit, FS_BODY, G_INK, &sub_fit, FS_META, G_MUTED);
            self.draw_toggle_switch(canvas, toggle_x, slot.y + (slot.h - 48) / 2, *on);
            if i < 4 { canvas.fill_rect(lx, slot.y + slot.h - 1, lw, 1, G_BORDER_SOFT); }
        }
        // 远程书库：与右栏「系统」前 3 张卡片逐一对齐
        self.ui_draw_text(canvas, lx, layout.header_system_y, "远程书库", FS_META, G_MUTED);
        let fnr_on = self.fnreader.config.enabled;
        let fnr_conn = fnr_on && self.fnreader_configured() && self.fnreader.status != 2;
        let opds_on = self.opds.config.enabled;
        let opds_conn = opds_on && self.opds_configured() && self.opds.status != 2;
        let bo_on = self.bookorbit.config.enabled;
        let bo_conn = bo_on && self.bookorbit_configured() && self.bookorbit.status != 2;
        let svcs: [(&str, bool, bool); 3] = [
            ("飞牛书库", fnr_on, fnr_conn),
            ("OPDS书库", opds_on, opds_conn),
            ("BookOrbit", bo_on, bo_conn),
        ];
        for (i, (title, on, connected)) in svcs.iter().enumerate() {
            let slot = layout.system[i];
            let y = slot.y;
            draw_ui_card(canvas, lx, y, lw, slot.h, G_INK, 2.0);
            // 连接状态图标（书 + 信号）放大到与快捷开关图标同尺寸（44px 槽），
            // 与上方图标中线对齐；文字左缘共用 text_x
            let cy = y + slot.h / 2;
            let icon_size = icon_slot;
            let tx = text_x;
            let chev_fs: u32 = FS_CONTROL;
            let chev_w = self.ui_text_width("›", chev_fs) as i32;
            let full_w = self.ui_text_width(title, FS_BODY) as i32;
            let with_chev_max = (toggle_x - 10 - tx - 4 - chev_w).max(80);
            let no_chev_max = (toggle_x - 4 - tx).max(80);
            // 空间不足时隐藏辅助箭头，优先保证服务名完整显示（不缩小字号）
            let show_chev = full_w <= with_chev_max;
            let title_max = if show_chev { with_chev_max } else { no_chev_max };
            self.draw_conn_icon(canvas, icon_x + (icon_slot - icon_size) / 2, cy - icon_size / 2, icon_size, *connected, G_INK, 255);
            let title_fit = self.ui_fit_text(title, FS_BODY, title_max);
            self.ui_draw_text_ink(canvas, tx, cy, &title_fit, FS_BODY, G_INK);
            if show_chev {
                let tw = self.ui_text_width(&title_fit, FS_BODY) as i32;
                self.ui_draw_text_ink(canvas, tx + tw + 4, cy, "›", chev_fs, G_MUTED);
            }
            // 与上方快捷开关列严格对齐（右边缘同一 x）
            self.draw_toggle_switch(canvas, toggle_x, y + (slot.h - 48) / 2, *on);
        }
        // 左栏底部不再放全局按钮：清理缓存 → 书架右上角菜单（带确认），退出软件 → 本页右上角

        // 右栏：分组设置（内容驱动行高 + 行间距自适应）
        let rx = 420i32;
        let rw = sw() - 40 - rx;
        self.ui_draw_text(canvas, rx, layout.header_display_y, "阅读与显示", FS_META, G_MUTED);
        let maxv = self.brightness_max.max(1);
        let amax = self.amber_max.max(1);
        let d = layout.display;
        self.draw_settings_row(canvas, rx, rw, d[0].y, d[0].h, Icon::Sun, "屏幕亮度", &format!("{} / {}", self.brightness, maxv), 3, self.brightness > 0);
        let amber_val = if self.warm_available { format!("{} / {}", self.amber, amax) } else { "不支持".to_string() };
        self.draw_settings_row(canvas, rx, rw, d[1].y, d[1].h, Icon::Moon, "暖光调节", &amber_val, 3, self.amber > 0);
        self.draw_settings_row(canvas, rx, rw, d[2].y, d[2].h, Icon::Refresh, "刷新模式", refresh_mode_name(self.config.refresh_mode), 1, false);
        self.ui_draw_text(canvas, rx, layout.header_content_y, "内容与资源", FS_META, G_MUTED);
        let rules_on = self.replace_rules.iter().filter(|r| r.is_enabled).count()
            + self.highlight_rules.iter().filter(|r| r.is_enabled).count()
            + self.dict_rules.iter().filter(|r| r.enabled).count()
            + self.txt_toc_rules.iter().filter(|r| r.enable).count();
        let c = layout.content;
        self.draw_settings_row(canvas, rx, rw, c[0].y, c[0].h, Icon::Sources, "书源管理", &format!("{} 个", self.sources.len()), 0, false);
        self.draw_settings_row(canvas, rx, rw, c[1].y, c[1].h, Icon::Swap, "规则设置", &format!("4 类 · {} 条启用", rules_on), 0, false);
        self.draw_settings_row(canvas, rx, rw, c[2].y, c[2].h, Icon::List, "文件管理", "浏览 / 整理 / 删除", 0, false);
        self.draw_settings_row(canvas, rx, rw, c[3].y, c[3].h, Icon::Shelf, "备份与恢复", "本地 / WebDAV", 0, false);
        self.draw_settings_row(canvas, rx, rw, c[4].y, c[4].h, Icon::BookOpen, "阅读统计", "年度 / 月度 / 每日", 0, false);
        self.ui_draw_text(canvas, rx, layout.header_system_y, "系统", FS_META, G_MUTED);
        let proxy_label = match self.config.network_proxy_mode { 1 => "手动代理", 2 => "直连", _ => "跟随系统" };
        let s = layout.system;
        self.draw_settings_row(canvas, rx, rw, s[0].y, s[0].h, Icon::WifiOn, "网络设置", &format!("代理 · {}", proxy_label), 0, false);
        self.draw_settings_row(canvas, rx, rw, s[1].y, s[1].h, Icon::Feedback, "问题反馈", if self.web.is_some() { "Web 服务 · 已开启" } else { "Web 服务 · 未开启" }, 0, false);
        self.draw_settings_row(canvas, rx, rw, s[2].y, s[2].h, Icon::About, "关于", &format!("v{}", APP_VERSION), 0, false);
        // 界面字号：5 档位直接切换（按字体度量布局，保持字号不缩小）
        let slot = s[3];
        draw_ui_card(canvas, rx, slot.y, rw, slot.h, G_BORDER, 2.0);
        draw_icon(canvas, Icon::Font, rx + 30, slot.y + (slot.h - 44) / 2, 44, G_INK);
        self.ui_draw_text_ink(canvas, rx + 102, slot.y + slot.h / 2, "界面字号", FS_BODY, G_INK);
        let cur_tier = crate::typography::FontTier::from_u8(self.config.ui_font_tier);
        let chips = self.settings_tier_chips(rx, rw, slot.y, slot.h);
        for (tier, cx, cy, cw, ch) in chips {
            self.draw_button(canvas, cx, cy, cw, ch, tier.label(), FS_CONTROL, tier == cur_tier);
        }

        if !self.message.is_empty() {
            let m = truncate(&self.message, 28);
            let lb = self.ui_line_box(FS_META);
            let bh = (lb.height + 12).max(44);
            // 顶部居中显示，避开左右品牌徽记与「退出软件」按钮，不遮挡下方字号档位行
            let left = 160i32;
            let right = (sw() - 40 - exit_w - 16).max(left + 200);
            let avail = (right - left).max(200);
            let t = self.ui_fit_text(&m, FS_META, avail - 32);
            let tw2 = self.ui_text_width(&t, FS_META) as i32;
            let pw = (tw2 + 32).max(160).min(avail);
            let px = left + (avail - pw) / 2;
            let py = 20i32;
            canvas.fill_round_rect(px, py, pw, bh, 22, 255);
            canvas.stroke_round_rect(px, py, pw, bh, 22, 2.0, G_BORDER);
            self.ui_draw_text(canvas, px + (pw - tw2) / 2, py + (bh - lb.height) / 2, &t, FS_META, G_INK);
        }
        self.render_nav(canvas, 3);
    }

    #[allow(clippy::too_many_arguments)]
    fn reader_body_cache_key(
        c: &ReadConfig, book_id: &str, chapter_idx: usize, page_idx: usize, chrome: bool,
        canvas: &Canvas, lines: &[String], justifies: &[bool], page_hl: &[Vec<HlSpan>], note_hl: &[Vec<HlSpan>],
        extra: &str,
    ) -> String {
        use std::fmt::Write as _;
        let mut w = FnvWriter::new();
        let _ = write!(&mut w, "{}|{}|{}|{}|{}|{}|{}|{}|", book_id, chapter_idx, page_idx, chrome as u8, c.dark_mode as u8, canvas.phys_w, canvas.phys_h, canvas.scale);
        let _ = write!(&mut w, "{}|{}|{}|{}|{}|{}|{}|{}|", c.font_size, c.line_height, c.pad_top(), c.pad_bottom(), c.pad_left(), c.pad_right(), c.show_header as u8, c.show_footer as u8);
        let _ = write!(&mut w, "style={}|{}|", c.reader_style, c.style());
        let _ = write!(&mut w, "{}|{}|{}|{}|{}|{}|{}|{}|", c.font_path, c.font_family, c.indent as u8, c.indent_chars, c.paragraph_spacing, c.letter_spacing, c.text_weight, c.text_justify as u8);
        let _ = write!(&mut w, "{}|{}|{}|{}|{}|{}|{}|{}|", c.hanging_punctuation as u8, c.punct_compress, c.chinese_convert as u8, c.header_font_size, c.footer_font_size, c.underline_mode, c.underline_width, c.underline_distance);
        let _ = write!(&mut w, "{}|{}|{}|{}|{}|{}|{}|{}|", c.underline_body_enabled as u8, c.underline_title_enabled as u8, c.title_mode, c.title_size, c.title_weight, c.title_underline as u8, c.compress_empty_lines as u8, c.text_darken);
        let _ = write!(&mut w, "{}|", c.title_font);
        for line in lines { w.push_char('\u{1f}'); w.push_str(line); }
        for j in justifies { w.push_char(if *j { '1' } else { '0' }); }
        let total_hl = page_hl.len().max(note_hl.len()).max(lines.len());
        for i in 0..total_hl {
            w.push_char('\u{1e}');
            if let Some(spans) = page_hl.get(i) {
                for sp in spans { let _ = write!(&mut w, "{}:{}:{:?};", sp.start, sp.end, sp.style); }
            }
            if let Some(spans) = note_hl.get(i) {
                for sp in spans { let _ = write!(&mut w, "{}:{}:{:?};", sp.start, sp.end, sp.style); }
            }
        }
        if !extra.is_empty() { w.push_char('\u{1d}'); w.push_str(extra); }
        format!("{:016x}", w.finish())
    }
    fn render_reader(&mut self, canvas: &mut Canvas) {
        let marked = self.is_page_bookmarked();
        let (chapter_title, book_id, chapter_idx, chapter_cnt, page_idx, page_cnt, menu) = match &self.reader {
            Some(r) => {
                let ct = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
                (ct, r.book_id.clone(), r.chapter, r.chapters.len(), r.page, r.pages.len(), r.menu)
            }
            None => return,
        };
        // 单页只有一张图片（固定版式 EPUB 整页图）：整屏铺图，隐藏页眉页脚与章节标题
        let fixed_image: Option<(String, usize, usize)> = match self.reader.as_ref().and_then(|r| r.pages.get(r.page)) {
            Some(p) => {
                let mut it = p.lines.iter().filter(|l| !l.trim().is_empty());
                match (it.next(), it.next()) {
                    (Some(line), None) => image::parse_marker(line).map(|m| (m.hash.to_string(), m.w, m.h)),
                    _ => None,
                }
            }
            None => None,
        };
        let fixed_page = fixed_image.is_some();
        let is_pdf = self.reader_book_is_pdf();
        // PDF 横屏双页并排：锚定偶数页配对，末页两页不齐时退回单页居中
        let mut spread_pair: Option<((String, usize, usize), (String, usize, usize))> = None;
        if is_pdf && fixed_page && self.pdf_spread_active() {
            let anchor = chapter_idx & !1;
            if anchor + 1 < chapter_cnt {
                let cur = fixed_image.clone().unwrap();
                let left = if anchor == chapter_idx { Some(cur.clone()) } else { self.pdf_chapter_marker(&book_id, anchor) };
                let right = if anchor + 1 == chapter_idx { Some(cur) } else { self.pdf_chapter_marker(&book_id, anchor + 1) };
                if let (Some(l), Some(r)) = (left, right) { spread_pair = Some((l, r)); }
            }
        }
        let pdf_extra = if is_pdf {
            let pair_desc = match &spread_pair {
                Some((l, r)) => format!("{},{},{},{},{},{}", l.0, l.1, l.2, r.0, r.1, r.2),
                None => String::new(),
            };
            format!("pdf|{}|{}|{}|{}|{}|{}|{}|{}|{}", self.pdf_cfg.fit_mode, self.pdf_cfg.rotation % 360,
                self.pdf_cfg.landscape_dir, self.pdf_cfg.landscape_spread as u8, is_landscape() as u8,
                self.pdf_pan_x, self.pdf_pan_y, spread_pair.is_some() as u8, pair_desc)
        } else { String::new() };
        let chrome = self.reader_chrome;
        // 工具栏以浮层覆盖正文，不改变正文分页/位置；排版面板打开时隐藏工具栏
        let chrome_bars = chrome && !self.layout_panel;
        let show_header = self.config.show_header && !chrome_bars && !fixed_page;
        let show_footer = self.config.show_footer && !fixed_page;
        let (size, line_h, _top, lines_per_page) = reader_metrics(&self.config, false);
        let ml = self.config.pad_left() as i32;
        let mr = self.config.pad_right() as i32;
        let double_page = is_landscape() && self.config.landscape_page_mode == 1;
        let col_gap = 48;
        let content_w = (sw() - ml - mr).max(100);
        let col_w = if double_page { ((content_w - col_gap) / 2).max(100) } else { content_w };
        let max_w = col_w;
        let footer_h = if show_footer { reader_footer_h(&self.config) } else { 0 };
        let area_bottom = sh() - footer_h - self.config.pad_bottom() as i32;

        // ===== 正文静态缓存：正文不变时复用物理缓冲，仅重绘页眉/菜单/工具栏 =====
        let spacing_px = self.config.letter_spacing * size as f32;
        let para_gap_px = (size as f32 * self.config.paragraph_spacing.max(0.0)).round() as i32;
        let punct_mode = self.config.punct_mode();
        let weight = self.config.text_weight;
        let do_justify = self.config.text_justify;
        // 先用借用计算正文缓存键与笔记高亮：命中缓存时不再克隆整页 lines/justify/hl
        let (body_key, note_hl) = match self.reader.as_ref() {
            Some(r) => {
                let lines_ref: &[String] = r.pages.get(r.page).map(|p| p.lines.as_slice()).unwrap_or(&[]);
                let just_ref: &[bool] = r.pages.get(r.page).map(|p| p.justify.as_slice()).unwrap_or(&[]);
                let hl_ref: &[Vec<HlSpan>] = r.pages.get(r.page).map(|p| p.hl.as_slice()).unwrap_or(&[]);
                let note_hl = self.note_spans_for_page(r.chapter, r.page, lines_ref);
                let key = Self::reader_body_cache_key(&self.config, &r.book_id, r.chapter, r.page, false, canvas, lines_ref, just_ref, hl_ref, &note_hl, &pdf_extra);
                (key, note_hl)
            }
            None => return,
        };
        // 图文混排页的笔记/选区高亮在绘制文本层时叠加，不走正文缓存，避免标记变化后仍命中旧页
        // PDF 页需每帧重建文本层/标记，不走正文静态缓存
        let doc_marks = fixed_image.is_some() && (is_pdf || {
            let sel_hit = self.sel.as_ref().map(|s| s.chapter == chapter_idx && s.len > 0).unwrap_or(false);
            let note_hit = self.notes.iter().any(|n| n.book_id == book_id && n.chapter == chapter_idx && n.len > 0);
            sel_hit || note_hit
        });
        let hit = !doc_marks && self.reader_body_cache.as_ref().map(|(k, _)| k == &body_key).unwrap_or(false);
        if hit {
            if let Some((_, buf)) = &self.reader_body_cache { canvas.buf.copy_from_slice(buf); }
        } else {
            if fixed_image.is_none() || is_pdf { self.doc_text_layer = None; }
            let (lines, justifies, mut page_hl, drop_lines) = match self.reader.as_ref().and_then(|r| r.pages.get(r.page)) {
                Some(p) => (p.lines.clone(), p.justify.clone(), p.hl.clone(), p.drop_lines.clone()),
                None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            };
            // 把用户笔记/划线/当前选区叠加到本页高亮区间（无规则时 page_hl 为空，需要先补齐行数）
            if page_hl.len() < lines.len() { page_hl.resize(lines.len(), Vec::new()); }
            for (i, spans) in note_hl.into_iter().enumerate() {
                if i < page_hl.len() { page_hl[i].extend(spans); }
            }
            let (lines2, justifies2, page_hl2) = if double_page {
                self.reader.as_ref().and_then(|r| r.pages.get(r.page + 1)).map(|p| (p.lines.clone(), p.justify.clone(), p.hl.clone())).unwrap_or_default()
            } else { (Vec::new(), Vec::new(), Vec::new()) };
            let mut tmp = canvas.blank_like();
            let has_next = page_idx + 1 < page_cnt;
            let (top, line_tops) = reader_page_layout(&self.config, page_idx, &lines, &justifies, has_next);
            let rstyle = self.config.style();
            if page_idx == 0 && rstyle == 5 && !fixed_page {
                self.draw_style5_title(&mut tmp, &chapter_title, top, ml, max_w, size, chapter_idx);
            } else if page_idx == 0 && self.config.title_mode() != 2 && !fixed_page {
                let ts = self.config.title_size_px(size);
                let ty = top + self.config.title_top_spacing as i32;
                let centered = self.config.title_mode() == 1;
                self.draw_title_line(&mut tmp, &chapter_title, ml, ty, ts, max_w, centered);
            }
            let page_avail_h = lines_per_page.max(1) as f32 * line_h as f32;
            let mut cacheable = !doc_marks;
            if let Some((hash, marker_w, marker_h)) = &fixed_image {
                if is_pdf {
                    cacheable = false;
                    let cur = (hash.clone(), *marker_w, *marker_h);
                    if let Some((left, right)) = &spread_pair {
                        let half = (sw() / 2).max(1);
                        let rw = (sw() - half).max(1);
                        let ok_l = self.draw_pdf_page_clipped(&mut tmp, &book_id, left, 0, 0, half, sh());
                        let ok_r = self.draw_pdf_page_clipped(&mut tmp, &book_id, right, half, 0, rw, sh());
                        // 两页的文字块都需重绘（位图文字已抹白）；仅当前页建立文本层供选区/查词/笔记
                        let anchor = chapter_idx & !1;
                        let cur_left = left == &cur;
                        let cur_right = right == &cur;
                        if ok_l {
                            let (px, py, dw, dh, iw, ih) = self.pdf_page_display_rect(&book_id, left, 0, 0, half, sh());
                            // 左页属于配对锚点章节；render 的当前页可能是右页，此时用锚点章
                            self.pdf_attach_text_layer(&mut tmp, &book_id, anchor, page_idx, left, px, py, dw, dh, iw, ih, cur_left);
                        } else if cur_left {
                            self.doc_text_layer = None;
                        }
                        if ok_r {
                            let (px, py, dw, dh, iw, ih) = self.pdf_page_display_rect(&book_id, right, half, 0, rw, sh());
                            self.pdf_attach_text_layer(&mut tmp, &book_id, anchor + 1, page_idx, right, px, py, dw, dh, iw, ih, cur_right);
                        } else if cur_right {
                            self.doc_text_layer = None;
                        }
                        if !cur_left && !cur_right { self.doc_text_layer = None; }
                    } else {
                        let single = cur;
                        if self.draw_pdf_page_clipped(&mut tmp, &book_id, &single, 0, 0, sw(), sh()) {
                            let (px, py, dw, dh, iw, ih) = self.pdf_page_display_rect(&book_id, &single, 0, 0, sw(), sh());
                            self.pdf_attach_text_layer(&mut tmp, &book_id, chapter_idx, page_idx, &single, px, py, dw, dh, iw, ih, true);
                        } else {
                            self.doc_text_layer = None;
                        }
                    }
                } else {
                    // 图文混排页：legado-doc display list 由阅读器直接绘制；否则走整页位图
                    let mut vector_drawn = false;
                    self.doc_text_layer = None;
                    if let Some(dl) = self.store.load_chapter_display_list(&book_id, hash) {
                        vector_drawn = self.draw_display_list_page(&mut tmp, &dl, &book_id, chapter_idx, page_idx);
                        if !vector_drawn { cacheable = false; }
                    }
                    if !vector_drawn {
                        // 图文混排页的 display list 由后台按章懒生成：生成期间显示中性的「正在排版…」，
                        // 不再套用普通图片缺失占位「[图片]」；生成完成后 poll_image_job 会触发重绘。
                        let reflow_page = self.store.pdf_page_spec(&book_id, hash)
                            .map(|s| s.starts_with("reflowpage:")).unwrap_or(false);
                        if reflow_page && self.config.doc_reflow_vector {
                            let msg = "正在排版…";
                            let tw = self.ui_text_width(msg, FS_META) as i32;
                            self.ui_draw_text(&mut tmp, (sw() - tw) / 2, (sh() - FS_META as i32) / 2, msg, FS_META, G_MUTED);
                            cacheable = false;
                        } else {
                            // 固定版式整页图：等比适配整屏居中，不裁切、不加页边距；
                            // 优先用缓存图实际尺寸（缺失时回退标记尺寸）
                            let (src_w, src_h) = self.store.image_dimensions(&book_id, hash).unwrap_or((*marker_w, *marker_h));
                            let iw = src_w.max(1) as f32;
                            let ih = src_h.max(1) as f32;
                            let scale = (sw() as f32 / iw).min(sh() as f32 / ih);
                            let dw = (iw * scale).round().max(1.0) as i32;
                            let dh = (ih * scale).round().max(1.0) as i32;
                            let img_x = (sw() - dw) / 2;
                            let img_y = (sh() - dh) / 2;
                            if !self.draw_chapter_image(&mut tmp, &book_id, hash, img_x, img_y, dw, dh) { cacheable = false; }
                        }
                    }
                }
            } else {
            // 掌阅题头（风格 5）：章节首页首字下沉，前 1~2 行右移并缩窄
            let dc_w = if rstyle == 5 && page_idx == 0 && !fixed_page { dropcap_w(&self.config, line_h) } else { 0 };
            let dc_line_idx = drop_lines.iter().position(|&b| b);
            if dc_w > 0 {
                if let Some(di) = dc_line_idx {
                    if di < line_tops.len() {
                        let dc_ch = self.reader.as_ref()
                            .and_then(|r| r.chapters.get(r.chapter))
                            .and_then(|c| c.text.chars().find(|ch| ch.is_alphanumeric()));
                        if let Some(ch) = dc_ch {
                            let mut s = String::new();
                            s.push(ch);
                            let n_dc = drop_lines.iter().filter(|&&b| b).count();
                            let two_line = n_dc >= 2 && di + 1 < line_tops.len();
                            // 标准：首字墨迹从第一行字顶延伸到第二行字底（按正文字形实际墨迹上下沿对齐）
                            let body_m = self.font.measure_ink_raw(&s, size);
                            let target_top = line_tops[di] + size as i32 + body_m.2;
                            let target_bottom = if two_line {
                                line_tops[di + 1] + size as i32 + body_m.3
                            } else {
                                line_tops[di] + size as i32 + body_m.3
                            };
                            let target_h = (target_bottom - target_top).max(1);
                            let base_dc = if two_line { dropcap_px(&self.config, line_h) } else { (line_h as f32 * 0.9).round().max(24.0) as u32 };
                            let m0 = self.font.measure_ink_raw(&s, base_dc);
                            let h0 = (m0.3 - m0.2).max(1);
                            let dc = ((base_dc as f32) * (target_h as f32) / (h0 as f32)).round().clamp(24.0, 400.0) as u32;
                            let m1 = self.font.measure_ink_raw(&s, dc);
                            let baseline = target_top - m1.2;
                            self.font.draw_reading_line(&mut tmp, ml, baseline - dc as i32, &s, dc, 0, 0, false, false, 0.0, weight, 0, &[], None);
                        }
                    }
                }
            }
            // 图注判定：紧跟图片、单行未折行且形如「图1 / 图注 / Figure 1」的短行按 0.82 字号排印
            let is_caption = |s: &str| -> bool {
                let t = s.trim();
                let n = t.chars().count();
                if n == 0 || n > 24 || t.starts_with('-') { return false; }
                let mut it = t.chars();
                if let Some(first) = it.next() {
                    if first == '图' || first == '表' {
                        if matches!(it.next(), Some(c) if c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | '、' | '：' | ':' | '-' | '—' | '·' | '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十')) { return true; }
                    }
                }
                t.starts_with("Figure") || t.starts_with("Fig.") || t.starts_with("插图") || t.starts_with("Photo")
            };
            let cap_size = ((size as f32) * 0.82).round().max(16.0) as u32;
            let cap_spacing = spacing_px * 0.82;
            let mut prev_img = false;
            for (i, line) in lines.iter().enumerate() {
                let y = line_tops.get(i).copied().unwrap_or(area_bottom);
                if y + line_h > area_bottom { break; }
                if let Some(mi) = image::parse_marker(line) {
                    let (dw, dh, _slots) = image::image_layout(mi.w, mi.h, max_w, page_avail_h, line_h);
                    let img_x = ml + (max_w - dw) / 2;
                    if !self.draw_chapter_image(&mut tmp, &book_id, mi.hash, img_x, y, dw, dh) { cacheable = false; }
                    prev_img = true;
                    continue;
                }
                if line.is_empty() { continue; }
                let wrapped = justifies.get(i).copied().unwrap_or(false);
                let hl = page_hl.get(i).map(|v| v.as_slice()).unwrap_or(&[]);
                let is_dc_line = drop_lines.get(i).copied().unwrap_or(false);
                let (lx, lw) = if is_dc_line { (ml + dc_w, (max_w - dc_w).max(40)) } else { (ml, max_w) };
                let cap = prev_img && !wrapped && is_caption(line);
                prev_img = false;
                if cap {
                    let cy = y + ((line_h - cap_size as i32) / 2).max(0);
                    self.font.draw_reading_line(&mut tmp, lx, cy, line, cap_size, 0, lw, false, false, cap_spacing, weight, punct_mode, hl, self.config.body_underline());
                } else {
                    self.font.draw_reading_line(&mut tmp, lx, y, line, size, 0, lw, do_justify && wrapped, wrapped, spacing_px, weight, punct_mode, hl, self.config.body_underline());
                }
            }
            if double_page && !lines2.is_empty() {
                let x2 = ml + col_w + col_gap;
                let (_top2, line_tops2) = reader_page_layout(&self.config, page_idx + 1, &lines2, &justifies2, page_idx + 2 < page_cnt);
                let mut prev_img2 = false;
                for (i, line) in lines2.iter().enumerate() {
                    let y2 = line_tops2.get(i).copied().unwrap_or(area_bottom);
                    if y2 + line_h > area_bottom { break; }
                    if let Some(mi) = image::parse_marker(line) {
                        let (dw, dh, _slots) = image::image_layout(mi.w, mi.h, col_w, page_avail_h, line_h);
                        let img_x = x2 + (col_w - dw) / 2;
                        if !self.draw_chapter_image(&mut tmp, &book_id, mi.hash, img_x, y2, dw, dh) { cacheable = false; }
                        prev_img2 = true;
                        continue;
                    }
                    if line.is_empty() { continue; }
                    let wrapped2 = justifies2.get(i).copied().unwrap_or(false);
                    let hl2 = page_hl2.get(i).map(|v| v.as_slice()).unwrap_or(&[]);
                    let cap2 = prev_img2 && !wrapped2 && is_caption(line);
                    prev_img2 = false;
                    if cap2 {
                        let cy = y2 + ((line_h - cap_size as i32) / 2).max(0);
                        self.font.draw_reading_line(&mut tmp, x2, cy, line, cap_size, 0, col_w, false, false, cap_spacing, weight, punct_mode, hl2, self.config.body_underline());
                    } else {
                        self.font.draw_reading_line(&mut tmp, x2, y2, line, size, 0, col_w, do_justify && wrapped2, wrapped2, spacing_px, weight, punct_mode, hl2, self.config.body_underline());
                    }
                }
            }
            }
            let buf = tmp.buf;
            canvas.buf.copy_from_slice(&buf);
            if cacheable { self.reader_body_cache = Some((body_key, buf)); }
        }

        if chrome_bars {
        // 工具栏浮层：白底覆盖页眉与正文边缘，不改变正文排版
        canvas.fill_rect(0, 0, sw(), READER_TOP, 255);
        // ===== 顶部导航栏（96px）：大返回按钮 + 简繁切换 + 靠右排列的换源/缓存/书签 =====
        let (bm_x, bm_y, bm_w, bm_h) = self.reader_top_bookmark_rect();
        let (sw_r, cache_r) = self.reader_top_action_rects();
        let (cv_x, cv_y, cv_w, cv_h) = self.reader_top_convert_rect();
        draw_icon(canvas, Icon::Back, 44, 14, 68, 0);
        // 简繁切换：最右侧，与其它顶部按钮统一白底描边风格；显示「简」或「繁」
        canvas.fill_round_rect(cv_x, cv_y, cv_w, cv_h, 14, 255);
        canvas.stroke_round_rect(cv_x, cv_y, cv_w, cv_h, 14, 2.0, G_BORDER_SOFT);
        let cv_label = if self.config.chinese_convert { "简" } else { "繁" };
        self.draw_centered_text(canvas, cv_x, cv_y, cv_w, cv_h, cv_label, FS_ITEM_TITLE, 0);
        // 换源 / 离线缓存图标按钮：80×72，浅灰描边，位于书签左侧
        for (r, icon) in [(sw_r, Icon::Swap), (cache_r, Icon::Download)] {
            canvas.fill_round_rect(r.0, r.1, r.2, r.3, 14, 255);
            canvas.stroke_round_rect(r.0, r.1, r.2, r.3, 14, 2.0, G_BORDER_SOFT);
            draw_icon(canvas, icon, r.0 + (r.2 - 42) / 2, r.1 + (r.3 - 42) / 2, 42, 0);
        }
        // 书签按钮：80×72
        canvas.fill_round_rect(bm_x, bm_y, bm_w, bm_h, 14, 255);
        canvas.stroke_round_rect(bm_x, bm_y, bm_w, bm_h, 14, 2.0, G_BORDER_SOFT);
        let bmi = if marked { Icon::BookmarkFilled } else { Icon::Bookmark };
        draw_icon(canvas, bmi, bm_x + (bm_w - 42) / 2, bm_y + (bm_h - 42) / 2, 42, 0);
        // 导航栏下方 2px 细线（左右留 56px 版心边距）
        canvas.fill_rect(56, READER_TOP - 2, sw() - 112, 2, G_SUNK);
        }

        // ===== 常显页眉（沉浸阅读时）：左 / 中 / 右三段可配置 =====
        let book_title = self.books.iter().find(|b| b.id == book_id).map(|b| b.title.clone()).unwrap_or_default();
        if show_header {
            if matches!(self.config.style(), 1 | 2 | 3 | 4 | 6) {
                self.draw_reader_style_header(canvas, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt, ml, mr);
            } else {
            let cy = (PAGE_HEADER_H - 2) / 2;
            let right = sw() - mr;
            let hsize = self.config.header_size();
            let l = self.reader_tip_text(self.config.tip_header_left, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
            let m = self.reader_tip_text(self.config.tip_header_middle, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
            let r = self.reader_tip_text(self.config.tip_header_right, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
            self.draw_reader_tip(canvas, &l, hsize, ml, cy, false, ml, right);
            if !m.is_empty() {
                let mw = self.reader_tip_width(&m, hsize);
                self.draw_reader_tip(canvas, &m, hsize, (sw() - mw) / 2, cy, false, ml, right);
            }
            // 页眉右选「无」时不绘制任何内容，不再回退显示时间 + 蓝牙 + WiFi + 电量状态簇
            if !r.is_empty() {
                let rw = self.reader_tip_width(&r, hsize);
                self.draw_reader_tip(canvas, &r, hsize, right - rw, cy, false, ml, right);
            }
            if self.config.show_header_line { canvas.fill_rect(ml, PAGE_HEADER_H - 2, sw() - ml - mr, 2, G_BORDER_SOFT); }
            }
        }

        if chrome_bars {
        canvas.fill_rect(0, READER_BAR_Y(), sw(), sh() - READER_BAR_Y(), 255);
        // ===== 底部常驻工具栏：8px 章节进度条 + 140px 信息/工具区 =====
        let chap_pct = if page_cnt > 0 { (((page_idx + 1) as f32 / page_cnt as f32) * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
        canvas.fill_rect(0, READER_BAR_Y(), sw(), 8, G_SUNK);
        let pfw = (sw() as f32 * chap_pct as f32 / 100.0).round() as i32;
        if pfw > 0 { canvas.fill_rect(0, READER_BAR_Y(), pfw, 8, 0); }
        let row_center = (READER_BAR_Y() + 8 + sh()) / 2;
        // 左侧不显示章节/页码信息；仅在有操作提示时显示提示
        if !self.message.is_empty() {
            let msg_s = truncate(&self.message, 30);
            let fsize = self.config.footer_size();
            let tail_max = (READER_TOOL_X0() - 56 - 12).max(40);
            let tail = fit_text(&mut self.ui_font, &msg_s, fsize, tail_max);
            let (_, _, mn, mx) = self.ui_font.measure_ink(&tail, fsize);
            let baseline = row_center - (mn + mx) / 2;
            self.ui_font.draw_text(canvas, 56, baseline - fsize as i32, &tail, fsize, G_MUTED_SOFT);
        }
        // 右侧 5 个工具按钮（138×96）：目录 / 记录 / 排版 / 亮度 / 更多
        let tools: [(Icon, &str, i32); 5] = [
            (Icon::List, "目录", 36),
            (Icon::BookOpen, "记录", 36),
            (Icon::Sliders, "排版", 36),
            (Icon::Sun, "亮度", 36),
            (Icon::More, "更多", 36),
        ];
        for (i, (icon, label, isz)) in tools.iter().enumerate() {
            let tx = READER_TOOL_X0() + i as i32 * READER_TOOL_W;
            if i > 0 { canvas.fill_rect(tx, READER_TOOL_Y(), 2, READER_TOOL_H, G_SURFACE_ALT); }
            let lsize = FS_BODY;
            let (_, ink_w, lmin, lmax) = self.ui_font.measure_ink(label, lsize);
            let ih = (lmax - lmin).max(1);
            let total = *isz + 10 + ih;
            let top_y = READER_TOOL_Y() + (READER_TOOL_H - total) / 2;
            draw_icon(canvas, *icon, tx + (READER_TOOL_W - *isz) / 2, top_y, *isz, 0);
            let label_center = top_y + *isz + 10 + ih / 2;
            self.ui_font.draw_text_ink_left_center_y(canvas, tx + (READER_TOOL_W - ink_w) / 2, label_center, label, lsize, G_INK2);
        }
        // 亮度弹出菜单：紧贴底部工具栏上沿
        if self.bright_toolbar {
            canvas.fill_rect(0, BR_PANEL_TOP(), sw(), BR_PANEL_H(), 255);
            canvas.fill_rect(0, BR_PANEL_TOP(), sw(), 3, 170);
            canvas.fill_rect(0, READER_BAR_Y() - 3, sw(), 3, 170);
            let maxv = self.brightness_max.max(1);
            let row1_cy = BR_ROW1_Y() + BR_ROW_H / 2;
            let row2_cy = BR_ROW2_Y() + BR_ROW_H / 2;
            let btxt = format!("亮度 {} / {}", self.brightness, maxv);
            let atxt = if self.warm_available {
                format!("暖光 {} / {}", self.amber, self.amber_max.max(1))
            } else {
                "暖光 不可用".to_string()
            };
            self.ui_font.draw_text_ink_left_center_y(canvas, 56, row1_cy, &btxt, FS_BODY, G_INK2);
            self.ui_font.draw_text_ink_left_center_y(canvas, 56, row2_cy, &atxt, FS_BODY, if self.warm_available { G_INK2 } else { G_MUTED_SOFT });
            let bar_y1 = row1_cy - 5;
            let bar_w = BR_BAR_W();
            canvas.fill_rect(BR_BAR_X(), bar_y1, bar_w, 10, G_SUNK);
            let bw = (bar_w as f32 * self.brightness as f32 / maxv as f32).round() as i32;
            if bw > 0 { canvas.fill_rect(BR_BAR_X(), bar_y1, bw, 10, 0); }
            let bar_y2 = row2_cy - 5;
            canvas.fill_rect(BR_BAR_X(), bar_y2, bar_w, 10, G_SUNK);
            if self.warm_available {
                let amax = self.amber_max.max(1);
                let aw = (bar_w as f32 * self.amber as f32 / amax as f32).round() as i32;
                if aw > 0 { canvas.fill_rect(BR_BAR_X(), bar_y2, aw, 10, 0); }
            }
            let bq = if self.brightness > 0 { "快关" } else { "开启" };
            let aq = if self.amber > 0 { "快关" } else { "开启" };
            for (row_y, enabled, quick) in [(BR_ROW1_Y(), true, bq), (BR_ROW2_Y(), self.warm_available, aq)] {
                if enabled {
                    self.draw_button(canvas, BR_MINUS_X(), row_y, BR_STEP_W, BR_ROW_H, "-", FS_CONTROL, false);
                    self.draw_button(canvas, BR_PLUS_X(), row_y, BR_STEP_W, BR_ROW_H, "+", FS_CONTROL, false);
                    self.draw_button(canvas, BR_QUICK_X(), row_y, BR_QUICK_W, BR_ROW_H, quick, FS_CONTROL, false);
                } else {
                    for (bx, bw_, label, sz) in [
                        (BR_MINUS_X(), BR_STEP_W, "-", FS_TITLE),
                        (BR_PLUS_X(), BR_STEP_W, "+", FS_TITLE),
                        (BR_QUICK_X(), BR_QUICK_W, "开启", FS_BODY),
                    ] {
                        canvas.fill_rect(bx, row_y, bw_, BR_ROW_H, G_SURFACE_ALT);
                        canvas.frame_rect(bx, row_y, bw_, BR_ROW_H, 2, G_BORDER_SOFT);
                        self.draw_centered_text(canvas, bx, row_y, bw_, BR_ROW_H, label, sz, G_MUTED_SOFT);
                    }
                }
            }
        }

        }
        if chrome {
            if self.layout_panel {
                if self.reader_book_is_pdf() {
                    self.render_pdf_layout_panel(canvas);
                } else {
                    self.render_layout_panel(canvas);
                    if self.font_picker { self.render_font_picker(canvas); }
                }
            } else if self.sim_panel {
                self.render_sim_panel(canvas);
            } else if menu {
                self.render_reader_more_popup(canvas);
            }
        }
        if self.sel.is_some() {
            self.draw_selection_handles(canvas);
            self.render_selection_toolbar(canvas);
        }
        if self.note_editor.is_some() { self.render_note_editor(canvas); }
        if self.note_detail.is_some() { self.render_note_detail(canvas); }
        if self.dict_panel.is_some() { self.render_dict_panel(canvas); }
        // 选区标记面板 / 写笔记 / 详情 / 查词面板展开时不再绘制页脚与底部提示，避免与面板重叠
        if !chrome_bars && self.sel.is_none() && self.note_editor.is_none() && self.note_detail.is_none() && self.dict_panel.is_none() {
            if show_footer {
                if matches!(self.config.style(), 1 | 2 | 3 | 4 | 6) {
                    self.draw_reader_style_footer(canvas, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt, ml, mr, footer_h);
                } else {
                let footer_top = sh() - footer_h;
                if self.config.show_footer_line { canvas.fill_rect(ml, footer_top + 2, sw() - ml - mr, 2, G_BORDER_SOFT); }
                let cy = footer_top + (footer_h + 4) / 2;
                let fsize = self.config.footer_size();
                let right = sw() - mr;
                let l = self.reader_tip_text(self.config.tip_footer_left, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
                let m = self.reader_tip_text(self.config.tip_footer_middle, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
                let r = self.reader_tip_text(self.config.tip_footer_right, &book_title, &chapter_title, page_idx, page_cnt, chapter_idx, chapter_cnt);
                self.draw_reader_tip(canvas, &l, fsize, ml, cy, true, ml, right);
                if !m.is_empty() {
                    let mw = self.reader_tip_width(&m, fsize);
                    self.draw_reader_tip(canvas, &m, fsize, (sw() - mw) / 2, cy, true, ml, right);
                }
                if !r.is_empty() {
                    let rw = self.reader_tip_width(&r, fsize);
                    self.draw_reader_tip(canvas, &r, fsize, right - rw, cy, true, ml, right);
                }
                }
            }
            if !self.message.is_empty() {
                let m = truncate(&self.message, 30);
                let msg_size = FS_META;
                let lb = self.ui_line_box(msg_size);
                let bh = (lb.height + 12).max(38);
                let txt = self.ui_fit_text(&m, msg_size, sw() - ml - mr - 64);
                if !txt.is_empty() {
                    let tw = self.ui_text_width(&txt, msg_size) as i32;
                    let pw = (tw + 40).max(120).min(sw() - 40);
                    let px = (sw() - pw) / 2;
                    let py_lim = sh() - (if show_footer { footer_h } else { 0 }) - bh - 6;
                    let py = (area_bottom + 4).min(py_lim).max(0);
                    canvas.fill_round_rect(px, py, pw, bh, 12, 255);
                    canvas.stroke_round_rect(px, py, pw, bh, 12, 2.0, G_BORDER_SOFT);
                    self.ui_draw_text(canvas, px + (pw - tw) / 2, py + (bh - lb.height) / 2, &txt, msg_size, G_INK2);
                }
            }
        }
        // 自动翻页底部细进度条：沉浸阅读时贴屏幕底部，随停留时间填充
        if self.auto_turn_bar_visible() {
            let bar_x = ml;
            let bar_w = (sw() - ml - mr).max(120);
            let bar_y = sh() - AUTO_BAR_BOTTOM - AUTO_BAR_H;
            draw_auto_turn_bar(canvas, bar_x, bar_y, bar_w, self.auto_turn_progress);
        }
    }

    fn layout_card_values(&self) -> [String; 9] {
        let c = &self.config;
        [
            format!("{} px", c.font_size.round() as i32),
            format!("{:.2}", c.line_height),
            format!("{:.1} em", c.paragraph_spacing),
            format!("{} px", c.pad_top()),
            format!("{} px", c.pad_bottom()),
            format!("+{}%", c.text_weight / 10),
            format!("{} px", c.pad_left()),
            format!("{} px", c.pad_right()),
            format!("{:.2} em", c.letter_spacing),
        ]
    }

    fn layout_card_fraction(&self, idx: usize) -> f32 {
        let c = &self.config;
        let f = match idx {
            0 => (c.font_size - 20.0) / 60.0,
            1 => (c.line_height - 1.1) / 1.3,
            2 => c.paragraph_spacing / 1.5,
            3 => c.pad_top().saturating_sub(8) as f32 / 152.0,
            4 => c.pad_bottom().saturating_sub(8) as f32 / 152.0,
            5 => c.text_weight as f32 / 300.0,
            6 => c.pad_left().saturating_sub(16) as f32 / 164.0,
            7 => c.pad_right().saturating_sub(16) as f32 / 164.0,
            8 => (c.letter_spacing + 0.05) / 0.35,
            _ => 0.0,
        };
        f.clamp(0.0, 1.0)
    }

    fn draw_layout_capsule(&mut self, canvas: &mut Canvas, x: i32, y: i32, on: bool, _big: bool) {
        // 胶囊开关统一尺寸 92×48，与设置页 / 书源页保持一致
        self.draw_toggle_switch(canvas, x, y, on);
    }

    /// 内置阅读风格激活时，与风格冲突或由风格专属渲染接管的排版项锁定为只读
    fn lp_locked(&self) -> bool { self.config.style() != 0 }

    fn draw_layout_switch(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, on: bool, big: bool, font: u32, dim: bool) {
        draw_ui_card(canvas, x, y, w, h, if dim { G_BORDER_SOFT } else { G_BORDER }, 2.0);
        let lb = self.ui_line_box(font);
        let ty = y + ((h - lb.height) / 2).max(0);
        self.ui_font.draw_text(canvas, x + 14, ty, label, font, if dim { 180 } else { 0 });
        let (tw, th) = (92, 48);
        self.draw_layout_capsule(canvas, x + w - 14 - tw, y + (h - th) / 2, on && !dim, big);
        if dim { canvas.fill_round_rect(x + w - 14 - tw, y + (h - th) / 2, tw, th, th / 2, 190); }
    }

    fn draw_layout_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, key: &str, value: &str, arrow: bool, font: u32, dim: bool) {
        draw_ui_card(canvas, x, y, w, h, if dim { G_BORDER_SOFT } else { G_BORDER }, 2.0);
        let lb = self.ui_line_box(font);
        let ty = y + ((h - lb.height) / 2).max(0);
        self.ui_font.draw_text(canvas, x + 14, ty, key, font, if dim { 180 } else { G_MUTED });
        let kw = self.ui_font.text_width(key, font) as i32;
        let vx = x + 14 + kw + 8;
        let aw = self.ui_font.text_width(">", font) as i32;
        // 箭头左侧留 10px 空隙，取值可用宽度必须扣除箭头本身，避免长取值贴住/压住箭头
        let max_w = (x + w - if arrow { 12 + aw + 10 } else { 14 }) - vx;
        // 大字号下按钮宽度放不下完整取值时不再省略号截断：只显示名称 + 箭头，点开下拉小弹窗看完整选项
        let vw = self.ui_font.text_width(value, font) as i32;
        if max_w > 20 && vw <= max_w {
            self.ui_font.draw_text(canvas, vx, ty, value, font, if dim { 180 } else { 0 });
        }
        if arrow && !dim {
            self.ui_font.draw_text(canvas, x + w - 12 - aw, ty, ">", font, G_MUTED_SOFT);
        }
    }

    fn draw_layout_tall_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, label: &str, val: &str, frac: f32, dim: bool) {
        let h = 142;
        draw_ui_card(canvas, x, y, w, h, if dim { G_BORDER_SOFT } else { G_BORDER }, 2.0);
        let ink = if dim { 180 } else { 0 };
        self.ui_font.draw_text(canvas, x + 18, y + 12, label, FS_META, if dim { 190 } else { G_MUTED });
        let vw = self.ui_font.text_width(val, FS_BODY ) as i32;
        self.ui_font.draw_text(canvas, x + w - 18 - vw, y + 8, val, FS_BODY, ink);
        for (bx, s) in [(x + 12, "-"), (x + w - 12 - 56, "+")] {
            if dim {
                canvas.fill_round_rect(bx, y + 66, 56, 56, 12, G_SURFACE_ALT);
                canvas.stroke_round_rect(bx, y + 66, 56, 56, 12, 1.5, G_BORDER_SOFT);
                let sw = self.ui_font.text_width(s, FS_CONTROL) as i32;
                let lb = self.ui_line_box(FS_CONTROL);
                self.ui_font.draw_text(canvas, bx + (56 - sw) / 2, y + 66 + (56 - lb.height) / 2, s, FS_CONTROL, 190);
            } else {
                self.draw_button(canvas, bx, y + 66, 56, 56, s, FS_CONTROL, false);
            }
        }
        let tx1 = x + 82;
        let tx2 = x + w - 82;
        let twd = tx2 - tx1;
        if twd > 10 {
            canvas.fill_rect(tx1, y + 90, twd, 10, G_SUNK);
            let fw = (twd as f32 * frac.clamp(0.0, 1.0)).round() as i32;
            if fw > 0 { canvas.fill_rect(tx1, y + 90, fw, 10, ink); }
        }
    }

    fn draw_underline_sample(&mut self, canvas: &mut Canvas, x: i32, y: i32, mode: u8) {
        let text = "下划线示例";
        let sz = FS_BODY;
        let x0 = x + 18;
        let (_, ink_w, min_y, max_y) = self.ui_measure_ink(text, sz);
        let ink_w = ink_w.max(1);
        // 示例文字居中于样式名下方（样式名墨迹中心 y+20），下划线按文字实际墨迹底边向下留白；
        // 卡片高 104：文字中心 y+58 时墨迹底约 y+75，双线/波浪线最低到 y+87，距卡片底边仍有余量
        let text_cy = y + 58;
        self.ui_draw_text_ink(canvas, x0, text_cy, text, sz, 0);
        let ink_bottom = text_cy + (max_y - min_y) / 2;
        let x1 = x0 + ink_w;
        let ly = ink_bottom + 5;
        match mode {
            2 => {
                let mut xx = x0;
                while xx < x1 {
                    let w = 12.min(x1 - xx);
                    canvas.fill_rect(xx, ly, w, 3, 0);
                    xx += 20;
                }
            }
            3 => {
                let mut xx = x0;
                while xx < x1 {
                    let w = 3.min(x1 - xx);
                    canvas.fill_rect(xx, ly, w, 3, 0);
                    xx += 9;
                }
            }
            4 => {
                canvas.fill_rect(x0, ly - 3, ink_w, 2, 0);
                canvas.fill_rect(x0, ly + 4, ink_w, 2, 0);
            }
            5 => {
                let mut xx = x0;
                let mut k = 0;
                while xx < x1 {
                    let dy = match k % 4 { 0 => 0, 1 => 3, 2 => 0, _ => -3 };
                    let w = 5.min(x1 - xx);
                    canvas.fill_rect(xx, ly + dy, w, 2, 0);
                    xx += 5;
                    k += 1;
                }
            }
            6 => {
                let mut xx = x0;
                while xx < x1 {
                    let w = 12.min(x1 - xx);
                    canvas.fill_rect(xx, ly - 3, w, 2, 0);
                    canvas.fill_rect(xx, ly + 4, w, 2, 0);
                    xx += 20;
                }
            }
            _ => { canvas.fill_rect(x0, ly, ink_w, 3, 0); }
        }
    }

    fn layout_font_label(&self) -> String {
        match self.config.font_family {
            0 => "黑体".to_string(),
            1 => "粗黑".to_string(),
            2 => "宋体".to_string(),
            3 => "粗宋".to_string(),
            _ => self.current_font_name(),
        }
    }

    /// 按 title_font/title_weight 解析标题字形文件路径；None 表示跟随正文。
    fn title_font_path(&self) -> Option<String> {
        let bold = match self.config.title_weight() {
            1 => true,
            0 => false,
            _ => self.config.text_weight > 0,
        };
        match self.config.title_font.as_str() {
            "黑体" => {
                let p = if bold { "/usr/java/lib/fonts/STHeitiBold.ttf" } else { "/usr/java/lib/fonts/STHeitiMedium.ttf" };
                std::path::Path::new(p).is_file().then(|| p.to_string())
            }
            "宋体" => {
                let p = if bold { "/usr/java/lib/fonts/STSongBold.ttf" } else { "/usr/java/lib/fonts/STSongMedium.ttf" };
                std::path::Path::new(p).is_file().then(|| p.to_string())
            }
            "文楷" => {
                let rd = std::fs::read_dir("/mnt/us/fonts").ok()?;
                let mut cands: Vec<(bool, String)> = Vec::new();
                for ent in rd.flatten() {
                    let p = ent.path();
                    if !p.is_file() { continue; }
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    if ext != "ttf" && ext != "otf" && ext != "ttc" { continue; }
                    let name = super::settings::font_display_name(&p).to_lowercase();
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    if !(name.contains("文楷") || name.contains("wenkai") || stem.contains("文楷") || stem.contains("wenkai") || stem.contains("lxgw")) { continue; }
                    let is_bold = name.contains("bold") || name.contains("粗") || stem.contains("bold");
                    cands.push((is_bold, p.display().to_string()));
                }
                cands.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
                if bold {
                    if let Some((_, p)) = cands.iter().find(|(b, _)| *b) { return Some(p.clone()); }
                }
                cands.into_iter().next().map(|(_, p)| p)
            }
            _ => {
                if !bold { return None; }
                let bold_p = match self.config.font_path.as_str() {
                    "/usr/java/lib/fonts/STHeitiMedium.ttf" | "/usr/java/lib/fonts/STHeitiBold.ttf" => "/usr/java/lib/fonts/STHeitiBold.ttf",
                    "/usr/java/lib/fonts/STSongMedium.ttf" | "/usr/java/lib/fonts/STSongBold.ttf" => "/usr/java/lib/fonts/STSongBold.ttf",
                    _ => return None,
                };
                std::path::Path::new(bold_p).is_file().then(|| bold_p.to_string())
            }
        }
    }

    /// 懒加载标题字体；切换 title_font/title_weight 后自动重建。
    fn ensure_title_font(&mut self) {
        let key = self.title_font_path().unwrap_or_default();
        if let Some((k, _)) = &self.title_font {
            if *k == key { return; }
        }
        let loaded = if key.is_empty() {
            None
        } else {
            match FontCtx::load(&key) {
                Ok(mut f) => {
                    f.scale = self.ui_font.scale;
                    f.eff_boost_px = self.font.eff_boost_px;
                    f.attach_system_fallback(&key);
                    Some(f)
                }
                Err(_) => None,
            }
        };
        self.title_font = Some((key, loaded));
    }

    /// 按 title_font/title_weight 用真实字形绘制标题：不传 150 描边伪粗。
    fn draw_title_line(&mut self, canvas: &mut Canvas, text: &str, x: i32, ty: i32, ts: u32, max_w: i32, centered: bool) {
        self.ensure_title_font();
        let ul = self.config.title_underline_deco();
        let (slot, fallback) = (&mut self.title_font, &mut self.font);
        let f = slot.as_mut().and_then(|(_, x)| x.as_mut()).unwrap_or(fallback);
        let mut chars: Vec<char> = text.chars().collect();
        let mut raw_w: f32 = chars.iter().map(|&c| f.advance(c, ts)).sum();
        let mut s = text.to_string();
        if raw_w > max_w as f32 {
            while !chars.is_empty() {
                chars.pop();
                let mut t: String = chars.iter().collect();
                t.push('…');
                let mut w = 0f32;
                for c in t.chars() { w += f.advance(c, ts); }
                if w <= max_w as f32 || chars.is_empty() { s = t; raw_w = w; break; }
            }
        }
        if s.is_empty() { return; }
        let tx = if centered { x + (max_w - raw_w.ceil() as i32).max(0) / 2 } else { x };
        f.draw_reading_line(canvas, tx, ty, &s, ts, 0, 0, false, false, 0.0, 0, 0, &[], ul);
    }

    fn layout_tip_name(&self, idx: u8) -> &'static str {
        LP_TIP_NAMES[idx.min(9) as usize]
    }

    fn layout_template_matches_current(&self, t: &LayoutTemplate) -> bool {
        let c = &self.config;
        (c.font_size - t.font_size).abs() < 0.01
            && (c.line_height - t.line_height).abs() < 0.01
            && (c.paragraph_spacing - t.paragraph_spacing).abs() < 0.01
            && c.text_weight == t.text_weight
            && (c.letter_spacing - t.letter_spacing).abs() < 0.01
            && c.pad_top() == t.margin_top && c.pad_bottom() == t.margin_bottom
            && c.pad_left() == t.margin_left && c.pad_right() == t.margin_right
            && c.font_path == t.font_path && c.font_family == t.font_family
            && c.indent == t.indent && c.indent_chars == t.indent_chars
            && c.text_justify == t.text_justify && c.chinese_convert == t.chinese_convert
            && c.punct_compress == t.punct_compress && c.hanging_punctuation == t.hanging_punctuation
            && c.underline_mode == t.underline_mode && (c.underline_width - t.underline_width).abs() < 0.01
            && (c.underline_distance - t.underline_distance).abs() < 0.01
            && c.underline_body_enabled == t.underline_body_enabled && c.underline_title_enabled == t.underline_title_enabled
            && c.title_mode == t.title_mode && c.title_size == t.title_size
            && (c.title_line_spacing - t.title_line_spacing).abs() < 0.01
            && c.title_top_spacing == t.title_top_spacing && c.title_bottom_spacing == t.title_bottom_spacing
            && c.title_weight == t.title_weight && c.title_font == t.title_font && c.title_underline == t.title_underline
            && c.compress_empty_lines == t.compress_empty_lines
            && t.tips.as_ref().map(|tips| c.template_tips() == *tips).unwrap_or(true)
    }

    /// 全书阅读进度百分比（章节内页码 + 已完成章节）
    fn reader_whole_percent(&self, page_idx: usize, page_cnt: usize, chapter_idx: usize, chapter_cnt: usize) -> f32 {
        let total_ch = chapter_cnt.max(1) as f32;
        let in_ch = (page_idx as f32 + 1.0) / page_cnt.max(1) as f32;
        (((chapter_idx as f32 + in_ch) / total_ch) * 100.0).clamp(0.0, 100.0)
    }

    /// 内置阅读风格专属页眉：Kindle 极简 / 微信读书 / 纸书精排 / KOReader / 沉浸页边
    fn draw_reader_style_header(&mut self, canvas: &mut Canvas, book_title: &str, chapter_title: &str, page_idx: usize, page_cnt: usize, chapter_idx: usize, chapter_cnt: usize, ml: i32, mr: i32) {
        let _ = (page_idx, page_cnt, chapter_idx, chapter_cnt);
        let style = self.config.style();
        let hsize = self.config.header_size();
        let right = sw() - mr;
        let cy = (PAGE_HEADER_H - 2) / 2;
        match style {
            1 => {
                // Kindle 极简：左书名，右章名，无顶栏装饰
                let max_half = ((right - ml) * 55 / 100).max(120);
                let r = fit_text(&mut self.font, chapter_title, hsize, max_half);
                let rw = self.reader_tip_width(&r, hsize);
                let lmax = (right - ml - rw - 24).max(80);
                let l = fit_text(&mut self.font, book_title, hsize, lmax);
                self.draw_reader_tip(canvas, &l, hsize, ml, cy, false, ml, right);
                if rw > 0 { self.draw_reader_tip(canvas, &r, hsize, right - rw, cy, false, ml, right); }
            }
            2 => {
                // 微信读书：左章名，右时间 + 电量
                let r = format!("{} · {}%", system_time_hm(), self.battery_status_cached().0.unwrap_or(0));
                let rw = self.reader_tip_width(&r, hsize);
                let lmax = (right - ml - rw - 24).max(80);
                let l = fit_text(&mut self.font, chapter_title, hsize, lmax);
                self.draw_reader_tip(canvas, &l, hsize, ml, cy, false, ml, right);
                if rw > 0 { self.draw_reader_tip(canvas, &r, hsize, right - rw, cy, false, ml, right); }
            }
            3 => {
                // 纸书精排：居中书眉，两侧短横线
                let max_w = (sw() - 2 * ml - 180).max(80);
                let s = fit_text(&mut self.font, book_title, hsize, max_w);
                if !s.is_empty() {
                    let tw = self.reader_tip_width(&s, hsize);
                    let cx = sw() / 2;
                    self.draw_reader_tip(canvas, &s, hsize, cx - tw / 2, cy, false, ml, right);
                    let dash_w = 44;
                    let gap = 18;
                    canvas.fill_rect(cx - tw / 2 - gap - dash_w, cy - 1, dash_w, 2, G_BORDER_SOFT);
                    canvas.fill_rect(cx + tw / 2 + gap, cy - 1, dash_w, 2, G_BORDER_SOFT);
                }
            }
            4 => {
                // KOReader：左 书名 · 章名，右时间 + 电量
                let r = format!("{} · {}%", system_time_hm(), self.battery_status_cached().0.unwrap_or(0));
                let rw = self.reader_tip_width(&r, hsize);
                let left = if chapter_title.is_empty() { book_title.to_string() } else { format!("{} · {}", book_title, chapter_title) };
                let lmax = (right - ml - rw - 24).max(80);
                let l = fit_text(&mut self.font, &left, hsize, lmax);
                self.draw_reader_tip(canvas, &l, hsize, ml, cy, false, ml, right);
                if rw > 0 { self.draw_reader_tip(canvas, &r, hsize, right - rw, cy, false, ml, right); }
            }
            6 => {
                // 沉浸页边：左页边竖排章名（距顶 150）、右页边竖排页码「— N —」（距底 150）
                let cx_l = (ml / 2).max(20);
                let cstep = 34i32;
                let max_n = ((sh() - 150 - 24).max(cstep) / cstep) as usize;
                let ctext: String = chapter_title.chars().filter(|c| !c.is_whitespace()).take(max_n).collect();
                self.draw_reader_vertical_text(canvas, &ctext, 28, cstep, cx_l, 150, 153);
                let num = format!("— {} —", page_idx + 1);
                let pstep = 30i32;
                let cx_r = sw() - (mr / 2).max(20);
                let n = num.chars().count() as i32;
                let top = (sh() - 150 - n * pstep).max(0);
                self.draw_reader_vertical_text(canvas, &num, 26, pstep, cx_r, top, 136);
            }
            _ => {}
        }
    }

    /// 内置阅读风格专属页脚：底部进度条 / 圆角进度线 / 居中页码 / 三行信息栏 / 刻度进度
    fn draw_reader_style_footer(&mut self, canvas: &mut Canvas, _book_title: &str, _chapter_title: &str, page_idx: usize, page_cnt: usize, chapter_idx: usize, chapter_cnt: usize, ml: i32, mr: i32, footer_h: i32) {
        let style = self.config.style();
        let fsize = self.config.footer_size();
        let right = sw() - mr;
        let footer_top = sh() - footer_h;
        let pct = self.reader_whole_percent(page_idx, page_cnt, chapter_idx, chapter_cnt);
        let pct_s = format!("{}%", pct.round() as i32);
        let pages_s = format!("{}/{}", page_idx + 1, page_cnt.max(1));
        let bar_w = (right - ml).max(80);
        match style {
            1 => {
                // Kindle 极简：细线 + 页码 + 百分比 + 贴边进度条
                canvas.fill_rect(ml, footer_top + 2, bar_w, 2, G_BORDER_SOFT);
                let cy = footer_top + 34;
                self.draw_reader_tip(canvas, &pages_s, fsize, ml, cy, true, ml, right);
                let rw = self.reader_tip_width(&pct_s, fsize);
                if rw > 0 { self.draw_reader_tip(canvas, &pct_s, fsize, right - rw, cy, true, ml, right); }
                let by = sh() - 8;
                canvas.fill_rect(0, by, sw(), 8, G_SUNK);
                let fw = (sw() as f32 * pct / 100.0).round() as i32;
                if fw > 0 { canvas.fill_rect(0, by, fw, 8, 0); }
            }
            2 => {
                // 微信读书：页数/百分比左右对齐 + 圆角进度线
                let cy = footer_top + 32;
                self.draw_reader_tip(canvas, &pages_s, fsize, ml, cy, true, ml, right);
                let rw = self.reader_tip_width(&pct_s, fsize);
                if rw > 0 { self.draw_reader_tip(canvas, &pct_s, fsize, right - rw, cy, true, ml, right); }
                let by = sh() - 32;
                let bh = 12;
                canvas.fill_round_rect(ml, by, bar_w, bh, bh / 2, G_SUNK);
                let fw = (bar_w as f32 * pct / 100.0).round() as i32;
                if fw > 0 { canvas.fill_round_rect(ml, by, fw.max(bh).min(bar_w), bh, bh / 2, 0); }
            }
            3 => {
                // 纸书精排：居中「— 128 —」
                let cy = footer_top + footer_h / 2;
                let s = format!("— {} —", page_idx + 1);
                let tw = self.reader_tip_width(&s, fsize);
                self.draw_reader_tip(canvas, &s, fsize, (sw() - tw) / 2, cy, true, ml, right);
            }
            4 => {
                // KOReader：三行信息栏（页码/百分比、粗进度条、本章剩余时间）
                let cy1 = footer_top + 28;
                self.draw_reader_tip(canvas, &pages_s, fsize, ml, cy1, true, ml, right);
                let rw = self.reader_tip_width(&pct_s, fsize);
                if rw > 0 { self.draw_reader_tip(canvas, &pct_s, fsize, right - rw, cy1, true, ml, right); }
                let by = footer_top + 52;
                let bh = 12;
                canvas.fill_rect(ml, by, bar_w, bh, G_SUNK);
                let fw = (bar_w as f32 * pct / 100.0).round() as i32;
                if fw > 0 { canvas.fill_rect(ml, by, fw, bh, 0); }
                let cy3 = footer_top + 98;
                let left_pages = page_cnt.saturating_sub(page_idx + 1);
                let mins = (left_pages as f32 * 0.6).ceil() as i32;
                let remain = if mins > 0 { format!("本章剩余约 {} 分钟", mins) } else { "本章已读完".to_string() };
                self.draw_reader_tip(canvas, &remain, fsize, ml, cy3, true, ml, right);
            }
            6 => {
                // 沉浸页边：底部居中 40 刻度进度（5×12、间距 10，已读部分深色）
                let count = 40i32;
                let tw = 5i32;
                let gap = 10i32;
                let th = 12i32;
                let total_w = count * tw + (count - 1) * gap;
                let x0 = (sw() - total_w) / 2;
                let y0 = sh() - 56;
                let on = (pct.clamp(0.0, 100.0) / 100.0 * count as f32).round() as i32;
                for i in 0..count {
                    let color = if i < on { 51 } else { 221 };
                    canvas.fill_rect(x0 + i * (tw + gap), y0, tw, th, color);
                }
            }
            _ => {}
        }
    }

    /// 掌阅题头（风格 5）章节首页题头：章序号 + 大标题 + 粗细线
    fn draw_style5_title(&mut self, canvas: &mut Canvas, chapter_title: &str, top: i32, ml: i32, max_w: i32, size: u32, chapter_idx: usize) {
        if self.config.title_mode() == 2 { return; }
        let left = self.config.title_mode() == 0;
        let ts = self.config.title_size_px(size);
        let top_sp = self.config.title_top_spacing as i32;
        let cx = sw() / 2;
        let mut y = top + top_sp;
        // 从章节标题中拆出「第 N 章」作为章序号，剩余部分作为大标题；拆不出时用章节索引
        let trimmed = chapter_title.trim();
        let (ord, big) = match trimmed.find('章') {
            Some(pos) if trimmed.starts_with('第') && pos <= 12 => {
                let ord_part = trimmed[..pos + '章'.len_utf8()].to_string();
                let rest = trimmed[pos + '章'.len_utf8()..]
                    .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '：' | ':' | '、' | '·' | '-' | '—'))
                    .to_string();
                if rest.is_empty() { (ord_part, trimmed.to_string()) } else { (ord_part, rest) }
            }
            _ => (format!("第 {} 章", chapter_idx + 1), trimmed.to_string()),
        };
        let osize = 28u32;
        self.ensure_title_font();
        {
            let (slot, fallback) = (&mut self.title_font, &mut self.font);
            let f = slot.as_mut().and_then(|(_, x)| x.as_mut()).unwrap_or(fallback);
            let ow = f.text_width(&ord, osize) as i32;
            f.draw_text(canvas, if left { ml } else { cx - ow / 2 }, y, &ord, osize, G_MUTED);
        }
        y += 42;
        self.draw_title_line(canvas, &big, if left { ml } else { cx - max_w / 2 }, y, ts, max_w, !left);
        let lh = if self.config.title_line_spacing > 0.0 { self.config.title_line_spacing } else { 1.18 };
        y += (ts as f32 * lh).round() as i32 + 20;
        let lw = max_w.min(520).max(200);
        let lx = if left { ml } else { cx - lw / 2 };
        canvas.fill_rect(lx, y, lw, 4, 0);
        canvas.fill_rect(lx, y + 8, lw, 2, G_BORDER_SOFT);
    }

    fn reader_tip_text(&mut self, kind: u8, book_title: &str, chapter_title: &str, page_idx: usize, page_cnt: usize, chapter_idx: usize, chapter_cnt: usize) -> String {
        let chap_pct = if page_cnt > 0 { (((page_idx + 1) as f32 / page_cnt as f32) * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
        let total_ch = chapter_cnt.max(1);
        let whole_pct = (((chapter_idx as f32 + ((page_idx + 1) as f32 / page_cnt.max(1) as f32)) / total_ch as f32) * 100.0).round().clamp(0.0, 100.0) as i32;
        // 电量/电量%/时间+电量：走带缓存的状态读取，避免缓存未填充时显示 0%
        let batt = if matches!(kind, 4 | 5 | 9) { self.battery_status_cached().0.unwrap_or(0) } else { 0 };
        match kind {
            1 => book_title.to_string(),
            2 => chapter_title.to_string(),
            3 => system_time_hm(),
            4 => format!("电量 {}%", batt),
            5 => format!("{}%", batt),
            6 => format!("{}", page_idx + 1),
            7 => format!("本章 {}%", chap_pct),
            8 => format!("{}/{}", page_idx + 1, page_cnt.max(1)),
            9 => format!("{} · {}%", system_time_hm(), batt),
            _ => {
                let _ = whole_pct;
                String::new()
            }
        }
    }

    /// 页眉/页脚默认跟随正文字体，避免 UI 子集字体缺字导致显示不全；
    /// 正文字体也缺字时才回退 UI 字体。
    fn reader_tip_prefer_content(&mut self, text: &str) -> bool {
        self.font.supports_all(text) || !self.ui_font.supports_all(text)
    }

    fn reader_tip_width(&mut self, text: &str, size: u32) -> i32 {
        if text.is_empty() { return 0; }
        if self.reader_tip_prefer_content(text) {
            self.font.text_width(text, size) as i32
        } else {
            self.ui_font.text_width(text, size) as i32
        }
    }

    /// 竖排逐字绘制（沉浸页边）：每个字符占 step 高的槽位，墨迹在槽内居中；'—' 画成竖条。
    fn draw_reader_vertical_text(&mut self, canvas: &mut Canvas, text: &str, size: u32, step: i32, cx: i32, top: i32, color: u8) {
        let mut slot_top = top;
        for ch in text.chars() {
            if ch == ' ' { slot_top += step; continue; }
            if ch == '—' {
                let bh = (size as i32 * 22 / 26).clamp(12, 30);
                canvas.fill_rect(cx - 1, slot_top + (step - bh) / 2, 2, bh, color);
            } else {
                let s = ch.to_string();
                let cy = slot_top + step / 2;
                let use_content = self.reader_tip_prefer_content(&s);
                if use_content {
                    let tw = self.font.text_width(&s, size) as i32;
                    let (_, _, mn, mx) = self.font.measure_ink(&s, size);
                    let baseline = cy - (mn + mx) / 2;
                    let eff = ((size as f32) * self.font.scale).round().max(1.0) as i32;
                    self.font.draw_text(canvas, cx - tw / 2, baseline - eff, &s, size, color);
                } else {
                    let tw = self.ui_font.text_width(&s, size) as i32;
                    let (_, _, mn, mx) = self.ui_font.measure_ink(&s, size);
                    let baseline = cy - (mn + mx) / 2;
                    let eff = ((size as f32) * self.ui_font.scale).round().max(1.0) as i32;
                    self.ui_font.draw_text(canvas, cx - tw / 2, baseline - eff, &s, size, color);
                }
            }
            slot_top += step;
        }
    }

    fn draw_reader_tip(&mut self, canvas: &mut Canvas, text: &str, size: u32, x: i32, cy: i32, _muted: bool, _left_bound: i32, right_bound: i32) {
        if text.is_empty() { return; }
        let max_w = (right_bound - x).max(24);
        // 页眉与页脚文字统一纯黑
        let color = 0;
        let use_content = self.reader_tip_prefer_content(text);
        if use_content {
            let s = fit_text(&mut self.font, text, size, max_w);
            if s.is_empty() { return; }
            let (_, _, mn, mx) = self.font.measure_ink(&s, size);
            let baseline = cy - (mn + mx) / 2;
            let eff = ((size as f32) * self.font.scale).round().max(1.0) as i32;
            self.font.draw_text(canvas, x, baseline - eff, &s, size, color);
        } else {
            let s = fit_text(&mut self.ui_font, text, size, max_w);
            if s.is_empty() { return; }
            let (_, _, mn, mx) = self.ui_font.measure_ink(&s, size);
            let baseline = cy - (mn + mx) / 2;
            let eff = ((size as f32) * self.ui_font.scale).round().max(1.0) as i32;
            self.ui_font.draw_text(canvas, x, baseline - eff, &s, size, color);
        }
    }

    fn render_layout_panel(&mut self, canvas: &mut Canvas) {
        canvas.fill_round_rect(LP_X() + 10, LP_Y() + 10, LP_W, LP_H, 16, G_SHADOW);
        canvas.fill_round_rect(LP_X(), LP_Y(), LP_W, LP_H, 16, 255);
        canvas.stroke_round_rect(LP_X(), LP_Y(), LP_W, LP_H, 16, 3.0, 0);
        self.ui_font.draw_text(canvas, LP_X() + LP_PAD, LP_Y() + 24, "排版", FS_TITLE, 0);
        let tw = self.ui_font.text_width("排版", FS_TITLE) as i32;
        let sub = if self.lp_locked() { "内置风格 · 灰项已锁定" } else { "正文实时重排" };
        self.ui_font.draw_text(canvas, LP_X() + LP_PAD + tw + 18, LP_Y() + 36, sub, FS_META, 85);
        self.draw_button(canvas, LP_RESET_X(), LP_RESET_Y(), LP_RESET_W, LP_RESET_H, "恢复默认", FS_CONTROL, false);
        let tab = self.layout_tab.min(4);
        for (i, name) in LP_TABS.iter().enumerate() {
            let x = LP_X() + LP_PAD + i as i32 * LP_TAB_STEP;
            let active = i as u8 == tab;
            if active {
                canvas.fill_round_rect(x, LP_TAB_Y(), LP_TAB_W, LP_TAB_H, LP_TAB_H / 2, 0);
                self.draw_centered_text(canvas, x, LP_TAB_Y(), LP_TAB_W, LP_TAB_H, name, LP_TAB_FONT, 255);
            } else {
                canvas.fill_round_rect(x, LP_TAB_Y(), LP_TAB_W, LP_TAB_H, LP_TAB_H / 2, 255);
                canvas.stroke_round_rect(x, LP_TAB_Y(), LP_TAB_W, LP_TAB_H, LP_TAB_H / 2, 2.0, G_BORDER);
                self.draw_centered_text(canvas, x, LP_TAB_Y(), LP_TAB_W, LP_TAB_H, name, LP_TAB_FONT, 0);
            }
        }
        canvas.fill_rect(LP_X() + LP_PAD, LP_Y() + 160, LP_W - LP_PAD * 2, 2, G_SUNK);

        let ct = LP_CONTENT_Y();
        match tab {
            0 => {
                let locked = self.lp_locked();
                let values = self.layout_card_values();
                for (i, label) in LP_CARDS.iter().enumerate() {
                    let dim = locked && i != 0;
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let x = LP_X() + LP_PAD + col * LP_COL_STEP;
                    let y = LP_CARD_Y() + row * LP_ROW_STEP;
                    draw_ui_card(canvas, x, y, LP_CARD_W, LP_CARD_H, if dim { G_BORDER_SOFT } else { G_BORDER }, 2.0);
                    self.ui_font.draw_text(canvas, x + 14, y + 8, label, FS_META, if dim { 190 } else { G_MUTED });
                    let vw = self.ui_font.text_width(&values[i], FS_BODY ) as i32;
                    self.ui_font.draw_text(canvas, x + LP_CARD_W - 14 - vw, y + 4, &values[i], FS_BODY, if dim { 180 } else { 0 });
                    for (bx, s) in [(x + 12, "-"), (x + LP_CARD_W - 12 - 54, "+")] {
                        if dim {
                            canvas.fill_round_rect(bx, y + 56, 54, 52, 12, G_SURFACE_ALT);
                            canvas.stroke_round_rect(bx, y + 56, 54, 52, 12, 1.5, G_BORDER_SOFT);
                            let sw = self.ui_font.text_width(s, FS_CONTROL) as i32;
                            let lb = self.ui_line_box(FS_CONTROL);
                            self.ui_font.draw_text(canvas, bx + (54 - sw) / 2, y + 56 + (52 - lb.height) / 2, s, FS_CONTROL, 190);
                        } else {
                            self.draw_button(canvas, bx, y + 56, 54, 52, s, FS_CONTROL, false);
                        }
                    }
                    let tx1 = x + 76;
                    let tx2 = x + LP_CARD_W - 76;
                    let twd = tx2 - tx1;
                    if twd > 10 {
                        canvas.fill_rect(tx1, y + 78, twd, 10, G_SUNK);
                        let fw = (twd as f32 * self.layout_card_fraction(i)).round() as i32;
                        if fw > 0 { canvas.fill_rect(tx1, y + 78, fw, 10, if dim { 180 } else { 0 }); }
                    }
                }
                let indent = self.config.effective_indent_chars();
                let indent_s = if indent == 0 { "关".to_string() } else { format!("{} 字", indent) };
                let font_s = self.current_font_name();
                let punct_s = LP_PUNCT_MODES[self.config.punct_mode() as usize];
                let orient_s = LP_ORIENT_MODES[self.config.screen_orientation.min(2) as usize];
                let land_s = LP_LANDSCAPE_MODES[self.config.landscape_page_mode.min(1) as usize];
                let row1 = [("字体", font_s.as_str()), ("缩进", indent_s.as_str()), ("挤压", punct_s), ("屏幕方向", orient_s)];
                for (i, (k, v)) in row1.iter().enumerate() {
                    let x = LP_X() + LP_PAD + i as i32 * LP_CHIP1_STEP;
                    self.draw_layout_chip(canvas, x, LP_CHIP1_Y(), LP_CHIP1_W, LP_CHIP_H, k, v, true, FS_CONTROL, locked && i <= 2);
                }
                let x0 = LP_X() + LP_PAD;
                let y2 = LP_CHIP2_Y();
                self.draw_layout_chip(canvas, x0, y2, LP_CHIP2_W, LP_CHIP_H, "横屏分页", land_s, true, FS_CONTROL, false);
                self.draw_layout_chip(canvas, x0 + LP_CHIP2_STEP, y2, LP_CHIP2_W, LP_CHIP_H, "悬挂", if self.config.hanging_punctuation { "开" } else { "关" }, true, FS_CONTROL, locked);
                let dark_s = LP_DARKEN_MODES[self.config.text_darken.min(2) as usize];
                self.draw_layout_chip(canvas, x0 + LP_CHIP2_STEP * 2, y2, LP_CHIP2_W, LP_CHIP_H, "文字加深", dark_s, true, FS_CONTROL, locked);
                let anim_s = if self.config.page_anim && !self.config.dark_mode { "开" } else { "关" };
                self.draw_layout_chip(canvas, x0 + LP_CHIP2_STEP * 3, y2, LP_CHIP2_W, LP_CHIP_H, "翻页动画", anim_s, true, FS_CONTROL, false);
            }
            1 => {
                draw_ui_card(canvas, LP_X() + LP_PAD, ct, LP_W - LP_PAD * 2, 64, G_BORDER, 2.0);
                let (_, tplw, _, _) = self.ui_measure_ink("标题位置", FS_META);
                let tplx = LP_X() + LP_PAD + 14;
                self.ui_draw_text_ink(canvas, tplx, ct + 32, "标题位置", FS_META, G_MUTED);
                let opt_x0 = tplx + tplw + 12;
                let opt_w = ((LP_W - LP_PAD * 2) - 12 - (opt_x0 - (LP_X() + LP_PAD)) - 20) / 3;
                for (i, name) in LP_TITLE_MODES.iter().enumerate() {
                    let ox = opt_x0 + i as i32 * (opt_w + 10);
                    self.draw_button(canvas, ox, ct + 9, opt_w, 46, name, FS_CONTROL, self.config.title_mode() == i as u8);
                }
                let ts = if self.config.title_size > 0 { format!("{} px", self.config.title_size) } else { format!("{} px", self.config.font_size.round() as i32) };
                let tl = if self.config.title_line_spacing > 0.0 { format!("{:.2}", self.config.title_line_spacing) } else { format!("{:.2}", self.config.line_height) };
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD, ct + 84, 538, "标题字号", &ts, (self.config.title_size_px(self.config.font_size.round() as u32) as f32 - 20.0) / 52.0, false);
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD + 558, ct + 84, 538, "标题行距", &tl, (self.config.title_line_spacing.max(1.0) - 1.0) / 1.4, false);
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD, ct + 234, 538, "标题上间距", &format!("{} px", self.config.title_top_spacing), self.config.title_top_spacing as f32 / 80.0, false);
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD + 558, ct + 234, 538, "标题下间距", &format!("{} px", self.config.title_bottom_spacing), self.config.title_bottom_spacing as f32 / 80.0, false);
                let tw_s = LP_TITLE_WEIGHTS[(self.config.title_weight().max(0)) as usize];
                let tf_s = if self.config.title_font.trim().is_empty() { "跟随正文".to_string() } else { truncate(&self.config.title_font, 8) };
                // 三个控件总宽 330+16+330+16+402 = 1094（版心 1096）：标题字体取值较长，单独加宽
                self.draw_layout_chip(canvas, LP_X() + LP_PAD, ct + 384, 330, 72, "标题字重", tw_s, true, FS_CONTROL, false);
                self.draw_layout_switch(canvas, LP_X() + LP_PAD + 346, ct + 384, 330, 72, "标题下划线", self.config.title_underline, true, FS_CONTROL, false);
                self.draw_layout_chip(canvas, LP_X() + LP_PAD + 692, ct + 384, 402, 72, "标题字体", &tf_s, true, FS_CONTROL, false);
                self.ui_font.draw_text(canvas, LP_X() + LP_PAD, ct + 484, "标题位置、字号与间距在章节首行实时生效", FS_META, G_MUTED);
            }
            2 => {
                let locked = self.lp_locked();
                self.draw_layout_switch(canvas, LP_X() + LP_PAD, ct, 538, 72, "正文下划线", self.config.underline_body_enabled, true, FS_CONTROL, locked);
                self.draw_layout_switch(canvas, LP_X() + LP_PAD + 558, ct, 538, 72, "标题下划线", self.config.underline_title_enabled, true, FS_CONTROL, locked);
                let active = if self.config.underline_mode() == 0 { None } else { Some((self.config.underline_mode() - 1) as usize) };
                for (i, name) in LP_UNDERLINE_STYLES.iter().enumerate() {
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let x = LP_X() + LP_PAD + col * LP_COL_STEP;
                    let y = ct + 100 + row * 118;
                    let on = active == Some(i);
                    draw_ui_card(canvas, x, y, 352, 104, if locked { G_BORDER_SOFT } else if on { 0 } else { G_BORDER }, if on { 3.0 } else { 2.0 });
                    if on && !locked { canvas.fill_round_rect(x + 2, y + 2, 348, 100, 12, G_SURFACE_ALT); }
                    // 样式名按墨迹中心定位在卡片上部，示例文字居中于其下，避免两者压字
                    self.ui_draw_text_ink(canvas, x + 18, y + 20, name, FS_META, if locked { 190 } else if on { 0 } else { G_MUTED });
                    self.draw_underline_sample(canvas, x, y, (i + 1) as u8);
                }
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD, ct + 330, 538, "离文字距离", &format!("{:.1}", self.config.underline_distance()), self.config.underline_distance() / 8.0, locked);
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD + 558, ct + 330, 538, "线条粗细", &format!("{:.1}", self.config.underline_width()), (self.config.underline_width() - 0.5) / 3.0, locked);
                let hint = self.ui_fit_text("高亮规则自带下划线时优先按规则绘制，其余位置使用这里的全局样式", FS_META, LP_W - LP_PAD * 2);
                self.ui_font.draw_text(canvas, LP_X() + LP_PAD, ct + 480, &hint, FS_META, G_MUTED);
            }
            3 => {
                let locked = self.lp_locked();
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD, ct, 538, "页眉字号", &format!("{} px", self.config.header_size()), (self.config.header_size() as f32 - 20.0) / 20.0, false);
                self.draw_layout_tall_card(canvas, LP_X() + LP_PAD + 558, ct, 538, "页脚字号", &format!("{} px", self.config.footer_size()), (self.config.footer_size() as f32 - 16.0) / 24.0, false);
                let sy = ct + 154;
                let sw = [("页眉显示", self.config.show_header), ("页脚显示", self.config.show_footer), ("页眉分隔线", self.config.show_header_line), ("页脚分隔线", self.config.show_footer_line)];
                for (i, (label, on)) in sw.iter().enumerate() {
                    self.draw_layout_chip(canvas, LP_X() + LP_PAD + i as i32 * 277, sy, 263, 72, label, if *on { "开" } else { "关" }, true, FS_CONTROL, locked && i >= 2);
                }
                let hdr = [("页眉左", self.config.tip_header_left), ("页眉中", self.config.tip_header_middle), ("页眉右", self.config.tip_header_right)];
                for (i, (k, v)) in hdr.iter().enumerate() {
                    self.draw_layout_chip(canvas, LP_X() + LP_PAD + i as i32 * 370, ct + 250, 354, 72, k, self.layout_tip_name(*v), true, FS_CONTROL, locked);
                }
                let ftr = [("页脚左", self.config.tip_footer_left), ("页脚中", self.config.tip_footer_middle), ("页脚右", self.config.tip_footer_right)];
                for (i, (k, v)) in ftr.iter().enumerate() {
                    self.draw_layout_chip(canvas, LP_X() + LP_PAD + i as i32 * 370, ct + 346, 354, 72, k, self.layout_tip_name(*v), true, FS_CONTROL, locked);
                }
                let hint = self.ui_fit_text("页眉与页脚在阅读页顶部 / 底部实时生效，无需预览", FS_META, LP_W - LP_PAD * 2);
                let hw = self.ui_font.text_width(&hint, FS_META ) as i32;
                self.ui_font.draw_text(canvas, LP_X() + LP_PAD + (LP_W - LP_PAD * 2 - hw) / 2, ct + 444, &hint, FS_META, G_MUTED);
            }
            _ => {
                let (lb_b, card_h, row_step, del_w) = self.layout_tpl_metrics();
                let lb_m = self.ui_line_box(FS_META).height;
                let x0 = LP_X() + LP_PAD;
                let cw = LP_W - LP_PAD * 2;
                let pitch_x = LP_TPL_W + LP_TPL_GAP;
                // 内置阅读风格样张（3 列 × 2 行，单行紧凑卡片）
                let cy0 = ct + lb_b / 2;
                self.ui_draw_text_ink(canvas, x0, cy0, "阅读风格", FS_BODY, 0);
                let hint1 = "内置 6 种 · 点按立即应用";
                let hw1 = self.ui_text_width(hint1, FS_META) as i32;
                self.ui_draw_text_ink(canvas, x0 + cw - hw1, cy0, hint1, FS_META, G_MUTED);
                let style_y = ct + lb_b + 8;
                for (i, name) in super::reader::READER_STYLE_PRESETS.iter().enumerate() {
                    let col = i as i32 % LP_TPL_COLS;
                    let row = i as i32 / LP_TPL_COLS;
                    let x = x0 + col * pitch_x;
                    let y = style_y + row * row_step;
                    let on = self.reader_style_preset_matches(i);
                    if on {
                        draw_ui_card(canvas, x, y, LP_TPL_W, card_h, 0, 3.0);
                        canvas.fill_round_rect(x + 3, y + 3, LP_TPL_W - 6, card_h - 6, 12, G_SURFACE_ALT);
                    } else {
                        draw_ui_card(canvas, x, y, LP_TPL_W, card_h, G_BORDER, 2.0);
                    }
                    let cy = y + card_h / 2;
                    self.ui_draw_text_ink(canvas, x + 20, cy, name, FS_BODY, 0);
                    if on {
                        let tw = self.ui_ink_width("当前", FS_META);
                        self.ui_draw_text_ink(canvas, x + LP_TPL_W - 18 - tw, cy, "当前", FS_META, G_MUTED);
                    }
                }
                // 我的模板（3 列 × 2 行，最多 LP_MAX_TEMPLATES 个）
                let my_y = style_y + 2 * row_step + LP_TPL_GAP_SECTION;
                let cy_m = my_y + lb_b / 2;
                self.ui_draw_text_ink(canvas, x0, cy_m, "我的模板", FS_BODY, 0);
                let hint2 = format!("最多保存 {} 个 · 点按应用", LP_MAX_TEMPLATES);
                let hw2 = self.ui_text_width(&hint2, FS_META) as i32;
                self.ui_draw_text_ink(canvas, x0 + cw - hw2, cy_m, &hint2, FS_META, G_MUTED);
                let templates = self.config.layout_templates.clone();
                let base_y = my_y + lb_b + 8;
                let del_h = (lb_m + 16).max(40);
                for i in 0..LP_MAX_TEMPLATES {
                    let col = i as i32 % LP_TPL_COLS;
                    let row = i as i32 / LP_TPL_COLS;
                    let x = x0 + col * pitch_x;
                    let y = base_y + row * row_step;
                    let cy = y + card_h / 2;
                    if let Some(t) = templates.get(i) {
                        let cur = self.layout_template_matches_current(t);
                        if cur {
                            draw_ui_card(canvas, x, y, LP_TPL_W, card_h, 0, 3.0);
                            canvas.fill_round_rect(x + 3, y + 3, LP_TPL_W - 6, card_h - 6, 12, G_SURFACE_ALT);
                        } else {
                            draw_ui_card(canvas, x, y, LP_TPL_W, card_h, G_BORDER, 2.0);
                        }
                        let dx = x + LP_TPL_W - 10 - del_w;
                        let dy = y + (card_h - del_h) / 2;
                        let cur_w = if cur { self.ui_ink_width("当前", FS_META) + 12 } else { 0 };
                        let title = self.ui_fit_text(&format!("模板 {}", i + 1), FS_BODY, (LP_TPL_W - 20 - del_w - 10 - cur_w).max(60));
                        self.ui_draw_text_ink(canvas, x + 20, cy, &title, FS_BODY, 0);
                        if cur {
                            let tw = self.ui_ink_width("当前", FS_META);
                            self.ui_draw_text_ink(canvas, dx - 12 - tw, cy, "当前", FS_META, G_MUTED);
                        }
                        canvas.fill_round_rect(dx, dy, del_w, del_h, 12, 255);
                        canvas.stroke_round_rect(dx, dy, del_w, del_h, 12, 2.0, G_BORDER);
                        self.draw_centered_text(canvas, dx, dy, del_w, del_h, "删除", FS_META, G_MUTED);
                    } else {
                        draw_ui_card(canvas, x, y, LP_TPL_W, card_h, G_BORDER_SOFT, 2.0);
                        if i == templates.len() {
                            self.ui_draw_text_ink(canvas, x + 20, cy, "＋ 保存当前", FS_CONTROL, G_MUTED);
                        } else {
                            self.ui_draw_text_ink(canvas, x + 20, cy, "空槽位", FS_CONTROL, G_BORDER_SOFT);
                        }
                    }
                }
            }
        }
        canvas.fill_rect(LP_X() + LP_PAD, LP_Y() + LP_H - 76, LP_W - LP_PAD * 2, 2, G_SUNK);
        let lb_ft = self.ui_line_box(FS_META);
        let ft_y = LP_DONE_Y() + (LP_DONE_H - lb_ft.height) / 2;
        self.ui_font.draw_text(canvas, LP_X() + LP_PAD, ft_y, "改动即时生效 · 正文自动重排", FS_META, 85);
        self.draw_button(canvas, LP_DONE_X(), LP_DONE_Y(), LP_DONE_W, LP_DONE_H, "完成", FS_CONTROL, true);
        if let Some(p) = self.layout_picker.clone() { self.render_layout_picker(canvas, &p); }
    }

    /// 排版模板卡片度量：返回 (FS_BODY 行高, 卡片高, 行步进, 删除按钮宽)。
    /// 卡片高度随字号档位按行盒动态计算，避免最大字号下卡片内三行信息重叠。
    pub(super) fn layout_tpl_metrics(&mut self) -> (i32, i32, i32, i32) {
        let lb_b = self.ui_line_box(FS_BODY).height;
        let lb_m = self.ui_line_box(FS_META).height;
        let card_h = LP_TPL_H.max(lb_b.max(lb_m) + 28);
        let row_step = card_h + (LP_TPL_STEP - LP_TPL_H);
        let del_w = (self.ui_text_width("删除", FS_META) as i32).max(64) + 24;
        (lb_b, card_h, row_step, del_w)
    }

    /// 下拉选择器几何：返回 (x, y, w, h, row_h, cols, col_w, pad)。
    /// 选项多于 6 个时按两列排布，避免弹窗高于面板内容区。
    pub(super) fn layout_picker_geom(&mut self, p: &LayoutPicker) -> (i32, i32, i32, i32, i32, i32, i32, i32) {
        let n = p.options.len().max(1) as i32;
        let cols = if n > 6 { 2 } else { 1 };
        let rows = (n + cols - 1) / cols;
        let lb = self.ui_line_box(FS_BODY);
        let row_h = (lb.height + 16).max(48);
        let pad = 8i32;
        let col_w = if cols == 2 { 260 } else { p.aw.max(360).min(520) };
        let w = cols * col_w + pad * 2;
        let h = rows * row_h + pad * 2;
        let min_x = LP_X() + LP_PAD;
        let max_x = LP_X() + LP_W - LP_PAD - w;
        let x = p.ax.min(max_x).max(min_x);
        let top_limit = LP_CONTENT_Y();
        let bottom_limit = LP_Y() + LP_H - 76 - 8;
        let mut y = p.ay + p.ah + 8;
        if y + h > bottom_limit { y = p.ay - h - 8; }
        if y < top_limit { y = top_limit; }
        if y + h > bottom_limit { y = (bottom_limit - h).max(top_limit); }
        (x, y, w, h, row_h, cols, col_w, pad)
    }

    fn render_layout_picker(&mut self, canvas: &mut Canvas, p: &LayoutPicker) {
        let (px, py, pw, ph, row_h, cols, col_w, pad) = self.layout_picker_geom(p);
        canvas.fill_round_rect(px + 4, py + 4, pw, ph, 12, G_SHADOW);
        canvas.fill_round_rect(px, py, pw, ph, 12, 255);
        canvas.stroke_round_rect(px, py, pw, ph, 12, 3.0, 0);
        let lb = self.ui_line_box(FS_BODY);
        for (i, opt) in p.options.iter().enumerate() {
            let r = i as i32 / cols;
            let c = i as i32 % cols;
            let ox = px + pad + c * col_w;
            let oy = py + pad + r * row_h;
            let on = i == p.current;
            if on { canvas.fill_round_rect(ox + 2, oy + 2, col_w - 4, row_h - 4, 8, G_SURFACE_ALT); }
            let fit = self.ui_fit_text(opt, FS_BODY, col_w - 24);
            let ty = oy + (row_h - lb.height) / 2;
            self.ui_draw_text(canvas, ox + 12, ty, &fit, FS_BODY, if on { G_INK } else { G_INK2 });
        }
    }

    fn render_explore(&mut self, canvas: &mut Canvas) {
        let rows = 8usize;
        match self.explore_view {
            ExploreView::Kinds => {
                let src_name = self.explore_source_name.trim().to_string();
                let title = if src_name.is_empty() { "发现".to_string() } else { format!("发现 · {}", truncate(&src_name, 12)) };
                let info = format!("{} 个分类", self.explore_kinds.len());
                self.render_header(canvas, &title, &info);
                if self.explore_kinds.is_empty() {
                    let m = truncate(&self.message, 60);
                    self.draw_empty_state(canvas, 40, 130, sw() - 80, (SUB_BOTTOM_Y80 - 130 - 20).max(120), "没有发现分类", &m, 0, 85);
                } else {
                    let pages = (self.explore_kinds.len() + rows - 1) / rows;
                    if self.explore_kind_page >= pages { self.explore_kind_page = pages.saturating_sub(1); }
                    for i in 0..rows {
                        let idx = self.explore_kind_page * rows + i;
                        if idx >= self.explore_kinds.len() { break; }
                        let y = 130 + i as i32 * 150;
                        draw_ui_card(canvas, 40, y, sw() - 80, 142, 170, 2.0);
                        let name = truncate(&self.explore_kinds[idx].title, 28);
                        let name_fit = self.ui_fit_text(&name, FS_ITEM_TITLE, sw() - 80 - 48 - 24);
                        self.ui_draw_text_ink(canvas, 64, y + 71, &name_fit, FS_ITEM_TITLE, 0);
                    }
                }
                self.draw_button(canvas, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
                self.draw_button(canvas, 560, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
                self.draw_button(canvas, 896, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
                if !self.message.is_empty() && !self.explore_kinds.is_empty() {
                    let m = truncate(&self.message, 40);
                    self.ui_draw_text_centered(canvas, 56, SUB_BOTTOM_Y80 - 50, sw() - 112, 36, &m, FS_META, 68);
                }
            }
            ExploreView::Books => {
                let title = format!("发现 · {}", truncate(&self.explore_kind_title, 12));
                let info = format!("{} 本 · 第{}页", self.explore_books.len(), self.explore_page);
                self.render_header_with_info_size(canvas, &title, &info, FS_BODY);
                if self.explore_books.is_empty() {
                    let m = truncate(&self.message, 60);
                    self.draw_empty_state(canvas, 40, 130, sw() - 80, (SUB_BOTTOM_Y80 - 130 - 20).max(120), "没有找到书籍", &m, 0, 85);
                } else {
                    let pages = (self.explore_books.len() + rows - 1) / rows;
                    if self.explore_book_page >= pages { self.explore_book_page = pages.saturating_sub(1); }
                    for i in 0..rows {
                        let idx = self.explore_book_page * rows + i;
                        if idx >= self.explore_books.len() { break; }
                        let (name, sub, intro) = {
                            let sb = &self.explore_books[idx];
                            let sub = format!("{} · {}", truncate(&clean_book_author(&sb.author), 10), truncate(sb.last_chapter.as_deref().unwrap_or(""), 18));
                            (truncate(&clean_book_title(&sb.name), 24), truncate(&sub, 36), truncate(sb.intro.as_deref().unwrap_or(""), 40))
                        };
                        let y = 130 + i as i32 * 150;
                        draw_ui_card(canvas, 40, y, sw() - 80, 142, 170, 2.0);
                        self.ui_draw_text(canvas, 64, y + 16, &name, FS_ITEM_TITLE, 0);
                        self.ui_draw_text(canvas, 64, y + 64, &sub, FS_META, 85);
                        self.ui_draw_text(canvas, 64, y + 100, &intro, FS_META, 119);
                    }
                }
                self.draw_button(canvas, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
                self.draw_button(canvas, 560, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
                self.draw_button(canvas, 896, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
                if !self.message.is_empty() && !self.explore_books.is_empty() {
                    let m = truncate(&self.message, 40);
                    self.ui_draw_text_centered(canvas, 56, SUB_BOTTOM_Y80 - 50, sw() - 112, 36, &m, FS_META, 68);
                }
            }
        }
    }

    fn render_toc(&mut self, canvas: &mut Canvas) {
        let (chapter_idx, toc_page0, entries): (usize, usize, Vec<(String, usize, u8)>) = match &self.reader {
            Some(r) => {
                if !r.outline.is_empty() {
                    (r.chapter, r.toc_page, r.outline.iter().map(|e| (e.title.clone(), e.page, e.level.min(4))).collect())
                } else {
                    (r.chapter, r.toc_page, r.chapters.iter().enumerate().map(|(i, c)| (c.title.clone(), i, c.level.min(4))).collect())
                }
            }
            None => return,
        };
        let total = entries.len();
        let pages = ((total + TOC_ROWS - 1) / TOC_ROWS).max(1);
        let toc_page = toc_page0.min(pages.saturating_sub(1));
        let cur_entry = entries.iter().rposition(|(_, page, _)| *page <= chapter_idx);
        // 顶部：目录 + 当前章节信息（返回统一在底部）
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, READER_TOP / 2, "目录", FS_TITLE, G_INK);
        let meta = if total == 0 { "暂无章节".to_string() } else if let Some(i) = cur_entry { format!("共 {} 章 · 当前第 {} 章", total, i + 1) } else { format!("共 {} 章", total) };
        let mw = self.ui_font.text_width(&meta, FS_META) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, sw() - 56 - mw, READER_TOP / 2, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, READER_TOP - 2, sw() - 112, 2, G_SUNK);

        if total == 0 {
            self.ui_font.draw_text_box_centered(canvas, 56, READER_TOP + 10, sw() - 112, (TOC_PAGER_Y - READER_TOP - 20).max(120), "暂无章节", FS_TITLE, G_MUTED);
        } else {
            // 标题区域右界固定在当前页标牌左侧，子级条目按 level 向右缩进体现目录层级
            for i in 0..TOC_ROWS {
                let idx = toc_page * TOC_ROWS + i;
                if idx >= total { break; }
                let y = TOC_TOP + i as i32 * TOC_ROW_H;
                let cur = cur_entry == Some(idx);
                if cur {
                    canvas.fill_round_rect(40, y + 4, sw() - 80, TOC_ROW_H - 8, 14, G_SURFACE_ALT);
                    canvas.fill_rect(40, y + 18, 6, TOC_ROW_H - 36, 0);
                } else if i + 1 < TOC_ROWS && idx + 1 < total {
                    canvas.fill_rect(56, y + TOC_ROW_H - 2, sw() - 112, 2, G_SURFACE_ALT);
                }
                let num = format!("{:03}", idx + 1);
                self.ui_font.draw_text_ink_left_center_y(canvas, 56, y + TOC_ROW_H / 2, &num, FS_META, if cur { G_INK } else { G_MUTED });
                let level = entries[idx].2.min(4) as i32;
                let title_x = 132 + level * 44;
                let title_max = (sw() - 136 - 16 - title_x).max(160);
                if level > 0 {
                    // 子级条目前画短横线作为层级引导
                    canvas.fill_rect(132 + (level - 1) * 44 + 12, y + TOC_ROW_H / 2 - 1, 14, 3, G_BORDER);
                }
                let title = self.ui_fit_text(&entries[idx].0, FS_ITEM_TITLE, title_max);
                self.ui_draw_text_ink(canvas, title_x, y + TOC_ROW_H / 2, &title, FS_ITEM_TITLE, G_INK);
                if cur {
                    let pill_w = 80; let pill_h = 40;
                    let px = sw() - 56 - pill_w;
                    let py = y + (TOC_ROW_H - pill_h) / 2;
                    canvas.fill_round_rect(px, py, pill_w, pill_h, 10, 0);
                    self.draw_centered_text(canvas, px, py, pill_w, pill_h, "当前", FS_META, 255);
                }
            }
        }

        // 底部分页条：页码 + 上一页 / 下一页
        canvas.fill_rect(56, TOC_RULE_Y, sw() - 112, 2, G_SUNK);
        let page_label = format!("第 {} / {} 页", toc_page + 1, pages);
        self.draw_bottom_back(canvas);
        let prev_x = sw() - 56 - TOC_BTN_W * 2 - 16;
        let next_x = sw() - 56 - TOC_BTN_W;
        self.draw_bottom_info(canvas, &page_label, FS_BODY, G_INK2, 316, prev_x, TOC_PAGER_Y, TOC_BTN_H);
        for (x, label, enabled) in [(prev_x, "上一页", toc_page > 0), (next_x, "下一页", toc_page + 1 < pages)] {
            if enabled {
                self.draw_button(canvas, x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, label, FS_CONTROL, false);
            } else {
                canvas.fill_rect(x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, G_SURFACE_ALT);
                canvas.frame_rect(x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, 2, G_BORDER_SOFT);
                self.draw_centered_text(canvas, x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, label, FS_CONTROL, G_MUTED_SOFT);
            }
        }
    }

    fn render_sim_panel(&mut self, canvas: &mut Canvas) {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let book = match self.books.iter().find(|b| b.id == book_id).cloned() { Some(b) => b, None => return };
        canvas.fill_rect(0, 870, sw(), sh() - 870, 255);
        canvas.fill_rect(0, 870, sw(), 3, 170);
        let lb_title = self.ui_line_box(FS_TITLE).height;
        self.ui_font.draw_text(canvas, 60, 894, "模拟追读", FS_TITLE, G_INK);
        self.ui_font.draw_text(canvas, 60, 894 + lb_title + 2, "按起始章节 + 天数 × 每日章数推算追更进度", FS_META, G_MUTED);
        self.ui_font.draw_text(canvas, 60, 1030, "启用模拟追读", FS_BODY, G_INK);
        self.draw_button(canvas, 980, 1014, 232, 72, if book.read_simulating { "开" } else { "关" }, FS_CONTROL, book.read_simulating);
        let start_ch = book.sim_start_chapter.unwrap_or(0);
        self.ui_font.draw_text(canvas, 60, 1130, "起始章节", FS_BODY, G_INK);
        self.draw_button(canvas, 780, 1114, 96, 72, "-", FS_CONTROL, false);
        let s_val = format!("第 {} 章", start_ch + 1);
        let vw = self.ui_font.text_width(&s_val, FS_BODY) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 990 - vw / 2, 1150, &s_val, FS_BODY, G_INK);
        self.draw_button(canvas, 1116, 1114, 96, 72, "+", FS_CONTROL, false);
        self.ui_font.draw_text(canvas, 60, 1230, "每日章数", FS_BODY, G_INK);
        self.draw_button(canvas, 780, 1214, 96, 72, "-", FS_CONTROL, false);
        let d_val = format!("{} 章/天", book.sim_daily_chapters);
        let dw = self.ui_font.text_width(&d_val, FS_BODY) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 990 - dw / 2, 1250, &d_val, FS_BODY, G_INK);
        self.draw_button(canvas, 1116, 1214, 96, 72, "+", FS_CONTROL, false);
        let sim = simulated_chapters(&book);
        let mut info = format!("当前推算：第 {} 章 / 共 {} 章", sim, book.chapter_count);
        if book.read_simulating && !book.sim_start_date.trim().is_empty() {
            info.push_str(&format!("（起始日 {}）", book.sim_start_date));
        }
        let info = self.ui_fit_text(&info, FS_BODY, 1152);
        self.ui_draw_text(canvas, 60, 1326, &info, FS_BODY, G_INK2);
        self.draw_button(canvas, 60, 1460, 1152, 88, "完成", FS_CONTROL, true);
    }

    fn render_reader_search(&mut self, canvas: &mut Canvas) {
        let info = format!("共 {} 条", self.reader_search_results.len());
        self.render_header(canvas, "搜索内容", &info);
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::ReaderSearch;
        let keyword = if editing || self.reader_search_keyword.is_empty() { self.ime.display() } else { self.reader_search_keyword.clone() };
        draw_ui_card(canvas, 40, 104, 904, 84, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        if keyword.trim().is_empty() {
            self.ui_draw_text_ink(canvas, 68, 146, "输入关键词搜索本书内容", FS_CONTROL, 119);
            if editing { self.ui_draw_input_text(canvas, 68, 146, "", 0, FS_ITEM_TITLE, 740, G_INK); }
        } else {
            if editing {
                let cur = self.ime.display_cursor();
                self.ui_draw_input_text(canvas, 68, 146, &keyword, cur, FS_ITEM_TITLE, 740, G_INK);
            } else {
                let shown = self.ui_fit_text(&keyword, FS_ITEM_TITLE, 740);
                self.ui_draw_text_ink(canvas, 68, 146, &shown, FS_ITEM_TITLE, G_INK);
                let cw = self.ui_text_width("清除", FS_META ) as i32;
                self.ui_draw_text_ink(canvas, 944 - 20 - cw, 146, "清除", FS_META, G_MUTED);
            }
        }
        self.draw_button(canvas, 976, 104, 256, 84, "搜索", FS_CONTROL, true);
        let results = self.reader_search_results.clone();
        let rows = RSEARCH_ROWS;
        let pages = ((results.len() + rows - 1) / rows).max(1);
        let page = self.reader_search_page.min(pages - 1);
        if results.is_empty() {
            let msg = if self.reader_search_ran && !self.reader_search_keyword.trim().is_empty() { "没有找到匹配内容" } else { "输入关键词搜索本书内容" };
            self.ui_draw_text_centered(canvas, 40, RSEARCH_TOP, sw() - 80, SUB_BOTTOM_Y80 - RSEARCH_TOP, msg, FS_ITEM_TITLE, G_MUTED);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= results.len() { break; }
                let h = &results[idx];
                let y = RSEARCH_TOP + i as i32 * RSEARCH_STEP;
                draw_ui_card(canvas, 40, y, sw() - 80, RSEARCH_CARD_H, G_BORDER, 2.0);
                let title = self.ui_fit_text(&format!("第 {} 章 · {}", h.chapter + 1, h.chapter_title), FS_BODY, 1120);
                self.ui_draw_text(canvas, 64, y + 22, &title, FS_BODY, G_INK);
                let ex = self.ui_fit_text(&h.excerpt, FS_BODY, 1120);
                self.ui_draw_text(canvas, 64, y + 78, &ex, FS_META, G_MUTED);
            }
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_CONTROL, false);
        let info2 = format!("第 {} / {} 页 · 共 {} 条", page + 1, pages, results.len());
        self.draw_bottom_info(canvas, &info2, FS_BODY, G_MUTED, 316, 800, py, bh);
        if !self.message.is_empty() {
            let m = self.ui_fit_text(&truncate(&self.message, 40), FS_BODY, sw() - 112);
            let mw = self.ui_text_width(&m, FS_META) as i32;
            self.ui_draw_text_ink(canvas, (sw() - mw) / 2, py - 24, &m, FS_META, G_MUTED);
        }
    }

    fn render_bookmarks(&mut self, canvas: &mut Canvas) {
        let (book_id, bookmark_page) = match &self.reader { Some(r) => (r.book_id.clone(), r.bookmark_page), None => return };
        let marks = self.books.iter().find(|b| b.id == book_id).map(|b| b.bookmarks.clone()).unwrap_or_default();
        let chapter_titles: Vec<String> = self.reader.as_ref().map(|r| r.chapters.iter().map(|c| c.title.clone()).collect()).unwrap_or_default();
        self.render_header(canvas, "书签", &format!("共 {} 个", marks.len()));
        let rows = BOOKMARK_ROWS;
        let pages = ((marks.len() + rows - 1) / rows).max(1);
        let page = bookmark_page.min(pages - 1);
        if marks.is_empty() {
            let card_y = 96 + (SUB_BOTTOM_Y80 - 96 - 240) / 2;
            draw_ui_card(canvas, BOOKMARK_CARD_X, card_y, BOOKMARK_CARD_W, 240, G_BORDER, 2.0);
            self.draw_empty_state(canvas, BOOKMARK_CARD_X, card_y, BOOKMARK_CARD_W, 240, "暂无书签", "阅读时长按屏幕，即可为当前页添加书签", G_INK, G_MUTED);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= marks.len() { break; }
                let m = &marks[idx];
                let y = BOOKMARK_TOP + i as i32 * BOOKMARK_STEP;
                draw_ui_card(canvas, BOOKMARK_CARD_X, y, BOOKMARK_CARD_W, BOOKMARK_CARD_H, G_BORDER, 2.0);
                let ct = chapter_titles.get(m.chapter).cloned().unwrap_or_else(|| format!("第 {} 章", m.chapter + 1));
                let title = self.ui_fit_text(&format!("第 {} 章 · {}", m.chapter + 1, ct), FS_ITEM_TITLE, 900);
                self.ui_draw_text(canvas, BOOKMARK_CARD_X + 28, y + 22, &title, FS_ITEM_TITLE, G_INK);
                let ex = if m.excerpt.trim().is_empty() { "（无摘录）".to_string() } else { truncate(m.excerpt.trim(), 36) };
                let ex = self.ui_fit_text(&ex, FS_META, 900);
                self.ui_draw_text(canvas, BOOKMARK_CARD_X + 28, y + 82, &ex, FS_META, G_MUTED);
                let del_x = BOOKMARK_CARD_X + BOOKMARK_CARD_W - 24 - BOOKMARK_DEL_W;
                let del_y = y + (BOOKMARK_CARD_H - BOOKMARK_DEL_H) / 2;
                self.draw_button(canvas, del_x, del_y, BOOKMARK_DEL_W, BOOKMARK_DEL_H, "删除", FS_CONTROL, false);
            }
        }
        // 底部统一操作栏（无导航子页面，贴近屏幕底边）
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_CONTROL, false);
        let info = format!("第 {} / {} 页 · 共 {} 个", page + 1, pages, marks.len());
        self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, 316, 800, py, bh);
        if !self.message.is_empty() {
            let m = self.ui_fit_text(&truncate(&self.message, 40), FS_BODY, sw() - 112);
            let mw = self.ui_text_width(&m, FS_META) as i32;
            self.ui_draw_text_ink(canvas, (sw() - mw) / 2, py - 24, &m, FS_META, G_MUTED);
        }
    }

    fn render_keyboard(&mut self, canvas: &mut Canvas) {
        match self.keyboard_target {
            KeyboardTarget::NoteText => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, "写想法", &self.ime, "输入想法", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "确定", &status, hint, "输入想法");
            }
            KeyboardTarget::Search => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索输入", "搜索", &status, hint, "输入书名或作者");
            }
            KeyboardTarget::RecordsSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "搜索书名 / 引文 / 想法 / 词条" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索记录", "搜索", &status, hint, "搜索书名 / 引文 / 想法 / 词条");
            }
            KeyboardTarget::DictWord => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "输入要查询的词（最多 8 字）";
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, "修改查词", &self.ime, "输入词条", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "查询", &status, hint, "输入词条");
            }
            KeyboardTarget::ReaderSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索内容", "搜索", &status, hint, "输入关键词搜索本书内容");
            }
            KeyboardTarget::ShelfSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索书库", "搜索", &status, hint, "搜索书名 / 作者 / 文件名");
            }
            KeyboardTarget::ShelfNewCat => {
                let title = if self.shelf_new_kind == 5 { "重命名分类" } else { "新建分类" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入分类名称后点确定" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, "输入分类名称", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "确定", &status, hint, "输入分类名称");
            }
            KeyboardTarget::WebDav => {
                let title = match self.webdav_field { 0 => "WebDAV 地址", 1 => "账号", 2 => "密码", 3 => "目录", 4 => "设备名", _ => "输入" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.webdav_ime.ascii { "英文直输模式；也可在网页「在线资源」填写" } else { "也可在网页「在线资源」填写" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.webdav_ime, "输入内容", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.webdav_ime, "", "确定", &status, hint, "输入内容");
            }
            KeyboardTarget::SourceSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入书源名称 / 网址 / 分组" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索书源", "搜索", &status, hint, "搜索书源名称 / 网址 / 分组");
            }
            KeyboardTarget::SourceField => {
                let title = if self.src_edit_path.is_empty() { "编辑字段".to_string() } else { format!("编辑 {}", truncate(&self.src_edit_path, 18)) };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, &title, &self.ime, "输入内容", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "确定", &status, hint, "输入内容");
            }
            KeyboardTarget::RuleField => {
                let title = self.rule_field_title();
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, &title, &self.ime, "输入内容", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "确定", &status, hint, "输入内容");
            }
            KeyboardTarget::SourceGroup => {
                let title = match self.src_group_ctx { 1 => "重命名分组", 2 => "加入分组", 3 => "移出分组", _ => "新增分组" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "输入分组名称（多个用逗号分隔）";
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, "输入分组名称", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "确定", &status, hint, "输入分组名称");
            }
            KeyboardTarget::SourceUrl => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "http:// 或 https:// 开头的书源 JSON 地址";
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, "在线导入地址", &self.ime, "http:// 或 https:// 开头", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "导入", &status, hint, "http:// 或 https:// 开头");
            }
            KeyboardTarget::SourceDebug => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入搜索关键词" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "调试关键词", "确定", &status, hint, "输入搜索关键词");
            }
            KeyboardTarget::SourceCookie => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "粘贴登录后的 Cookie 字符串";
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, "登录 Cookie", &self.ime, "粘贴登录后的 Cookie 字符串", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, "粘贴登录后的 Cookie 字符串");
            }
            KeyboardTarget::SourceCheckKey => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "用于搜索校验的关键词";
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, "校验关键词", &self.ime, "输入关键词", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "开始校验", &status, hint, "输入关键词");
            }
            KeyboardTarget::NetworkInput => {
                let (title, hint) = match self.net_input_field {
                    0 => ("代理地址", "如 http://127.0.0.1:7890；留空清除"),
                    1 => ("默认 User-Agent", "留空恢复内置默认 UA"),
                    _ => ("Web 访问密码", "留空清除密码并关闭 Web 认证"),
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let placeholder = if self.net_input_field == 2 { "留空清除密码并关闭 Web 认证" } else { "输入后点保存" };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::ProxyInput => {
                let (title, hint, placeholder) = match self.px_input_field {
                    0 => ("自建服务器地址", "如 http://proxy.example.com:18080；留空清除", "http://proxy.example.com:18080"),
                    1 => ("自建服务器 Key", "与服务端访问 Key 一致；留空清除", "输入访问 Key"),
                    2 => ("Cloudflare Worker 地址", "如 https://biqu-proxy.example.workers.dev；留空清除", "https://biqu-proxy.example.workers.dev"),
                    _ => ("Cloudflare Worker Key", "与 Worker 环境变量 AUTH_KEY 一致；留空清除", "输入访问 Key"),
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::FnReaderBase | KeyboardTarget::FnReaderToken => {
                let (title, hint, placeholder) = if self.keyboard_target == KeyboardTarget::FnReaderBase {
                    ("服务器地址", "FnReader 地址；也可在网页「在线资源」填写", "http://192.168.1.10:1122")
                } else {
                    ("访问令牌", "见设置→手机接入；也可在网页「在线资源」填写", "输入或粘贴令牌")
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::OpdsUrl | KeyboardTarget::OpdsUser | KeyboardTarget::OpdsPass => {
                let (title, hint, placeholder) = match self.keyboard_target {
                    KeyboardTarget::OpdsUrl => ("OPDS 地址", "OPDS 目录地址；也可在网页「在线资源」填写", "http://192.168.1.10:8080/opds"),
                    KeyboardTarget::OpdsUser => ("用户名（可选）", "Basic 用户名，可留空；也可在网页填写", "留空或输入用户名"),
                    _ => ("密码（可选）", "Basic 密码，可留空；也可在网页填写", "留空或输入密码"),
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::BookOrbitUrl | KeyboardTarget::BookOrbitApiKey | KeyboardTarget::BookOrbitUser | KeyboardTarget::BookOrbitPass => {
                let (title, hint, placeholder) = match self.keyboard_target {
                    KeyboardTarget::BookOrbitUrl => ("BookOrbit 地址", "BookOrbit 地址；也可在网页「在线资源」填写", "https://books.example.com"),
                    KeyboardTarget::BookOrbitApiKey => ("API Key", "API Key（bok_ 开头）；也可在网页「在线资源」填写", "bok_…"),
                    KeyboardTarget::BookOrbitUser => ("KOReader 用户名", "KOReader 用户名；也可在网页「在线资源」填写", "用户名"),
                    _ => ("KOReader 密码", "KOReader 密码；也可在网页「在线资源」填写", "密码"),
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::BookTitle | KeyboardTarget::BookAuthor => {
                let (title, hint, placeholder) = if self.keyboard_target == KeyboardTarget::BookTitle {
                    ("修改书名", "输入新的书名", "书名")
                } else {
                    ("修改作者", "输入新的作者", "作者")
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, placeholder, hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, placeholder);
            }
            KeyboardTarget::FileRename | KeyboardTarget::FileNewFolder => {
                let title = if self.keyboard_target == KeyboardTarget::FileRename { "重命名" } else { "新建文件夹" };
                let hint = r#"支持中英文；不能包含 / \ : * ? " < > |"#;
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render_input_dialog(canvas, &mut self.ui_font, &mut self.font, title, &self.ime, "输入名称", hint);
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "", "保存", &status, hint, "输入名称");
            }
            KeyboardTarget::CacheStart | KeyboardTarget::CacheEnd => {
                let title = if self.keyboard_target == KeyboardTarget::CacheStart { "起始章节" } else { "结束章节" };
                let typed: String = self.cache_ime.text.chars().filter(|c| c.is_ascii_digit()).collect();
                let status = if !self.message.is_empty() {
                    self.message.clone()
                } else if typed.is_empty() {
                    "请输入章节序号".to_string()
                } else {
                    format!("第 {} 章", typed)
                };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.cache_ime, title, "确定", &status, "输入数字", "输入数字");
            }
            KeyboardTarget::ReaderEdit => {
                // 编辑内容：整屏编辑器内直接呈现输入（编辑器自行绘制正文与光标），键盘只负责字符输入
                let hint = if self.reader_edit_ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.reader_edit_ime, "", "完成", &status, hint, "输入正文");
            }
        }
    }

    fn draw_search_arrow_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, right: bool, enabled: bool) {
        let r = Canvas::ui_radius(w, h);
        if enabled {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            let icon = if right { Icon::ChevronRight } else { Icon::ChevronLeft };
            draw_icon(canvas, icon, x + (w - 28) / 2, y + (h - 28) / 2, 28, G_INK);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
            let icon = if right { Icon::ChevronRight } else { Icon::ChevronLeft };
            draw_icon(canvas, icon, x + (w - 28) / 2, y + (h - 28) / 2, 28, G_BORDER);
        }
    }

    fn draw_search_pager_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) {
        if enabled {
            self.draw_button(canvas, x, y, w, h, label, FS_CONTROL, false);
        } else {
            canvas.fill_round_rect(x, y, w, h, Canvas::ui_radius(w, h), G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, Canvas::ui_radius(w, h), 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, G_BORDER);
        }
    }

    fn render_search(&mut self, canvas: &mut Canvas) {
        let enabled = self.sources.iter().filter(|s| s.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true)).count();
        self.render_brand_header(canvas, Icon::Search, &format!("{} 个启用书源", enabled));
        // 顶部搜索栏
        let keyword = if self.keyboard.open {
            self.ime.display()
        } else if !self.search_keyword.is_empty() {
            self.search_keyword.clone()
        } else {
            self.ime.display()
        };
        let editing = self.keyboard.open;
        draw_ui_card(canvas, 40, 104, 904, 84, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        if keyword.trim().is_empty() {
            self.ui_draw_text_ink(canvas, 68, 146, "输入书名或作者", FS_CONTROL, 119);
            if editing { self.ui_draw_input_text(canvas, 68, 146, "", 0, FS_ITEM_TITLE, 740, G_INK); }
        } else {
            if editing {
                let cur = self.ime.display_cursor();
                self.ui_draw_input_text(canvas, 68, 146, &keyword, cur, FS_ITEM_TITLE, 740, G_INK);
            } else {
                let shown = self.ui_fit_text(&keyword, FS_ITEM_TITLE, 740);
                self.ui_draw_text_ink(canvas, 68, 146, &shown, FS_ITEM_TITLE, G_INK);
            }
            let cw = self.ui_text_width("清除", FS_META ) as i32;
            self.ui_draw_text_ink(canvas, 944 - 20 - cw, 146, "清除", FS_META, G_MUTED);
        }
        if self.search_searching {
            self.draw_button(canvas, 976, 104, 256, 84, "取消搜索", FS_CONTROL, true);
        } else {
            self.draw_button(canvas, 976, 104, 256, 84, "搜索", FS_CONTROL, true);
        }

        // 左侧书源进度栏
        canvas.fill_rect(0, 200, 320, NAV_Y - 200, 244);
        canvas.fill_rect(318, 200, 2, NAV_Y - 200, G_BORDER_SOFT);
        let all_sel = self.search_filter_url.is_none();
        let all_y = 210i32;
        if all_sel {
            canvas.fill_round_rect(12, all_y, 296, 88, 12, G_INK);
        } else {
            draw_ui_card(canvas, 12, all_y, 296, 88, G_BORDER_SOFT, 2.0);
        }
        let col = if all_sel { 255 } else { G_INK };
        self.ui_draw_text_ink(canvas, 32, all_y + 44, "全部书源", FS_BODY, col);
        let cnt = self.search_hits.len().to_string();
        let cw = self.ui_text_width(&cnt, FS_META ) as i32;
        self.ui_draw_text_ink(canvas, 288 - cw, all_y + 44, &cnt, FS_META, if all_sel { 220 } else { G_MUTED });
        let states = self.sorted_search_source_states();
        let per = 9usize;
        let pages = ((states.len() + per - 1) / per).max(1);
        if self.search_src_page >= pages { self.search_src_page = pages - 1; }
        let start = self.search_src_page * per;
        for i in 0..per {
            let idx = start + i;
            if idx >= states.len() { break; }
            let st = &states[idx];
            let y = 312 + i as i32 * 110;
            let selected = self.search_filter_url.as_deref() == Some(st.url.as_str());
            if selected {
                canvas.fill_round_rect(12, y, 296, 96, 12, G_INK);
            } else if st.status == 1 {
                draw_ui_card(canvas, 12, y, 296, 96, G_BORDER, 2.0);
                canvas.fill_round_rect(18, y + 16, 6, 64, 3, G_INK);
            }
            let name = self.ui_fit_text(&st.name, FS_BODY, 210);
            let main_col = if selected { 255 } else { G_INK };
            self.ui_draw_text_ink(canvas, 36, y + 34, &name, FS_BODY, main_col);
            let status = match st.status {
                0 => "等待".to_string(),
                1 => "搜索中".to_string(),
                2 => format!("完成 {} 条", st.count),
                4 => "超时".to_string(),
                _ => "失败".to_string(),
            };
            self.ui_draw_text_ink(canvas, 36, y + 70, &status, FS_META, if selected { 220 } else { G_MUTED });
            if st.status == 2 && !selected {
                let cs = st.count.to_string();
                let cw2 = self.ui_text_width(&cs, FS_META ) as i32;
                self.ui_draw_text_ink(canvas, 288 - cw2, y + 34, &cs, FS_META, G_MUTED);
            }
        }
        if states.is_empty() {
            self.ui_draw_text_centered(canvas, 12, 312, 296, (BOTTOM_ROW_Y - 312 - 20).max(120), "暂无可用书源", FS_META, G_MUTED);
        }
        if pages > 1 {
            // 左侧书源分页：侧栏底部独立一行，明确标注「书源 x / y」
            let py = BOTTOM_ROW_Y + (BOTTOM_ROW_H - 64) / 2;
            canvas.fill_rect(16, 1408, 288, 2, G_BORDER_SOFT);
            self.draw_search_arrow_btn(canvas, 16, py, 64, 64, false, self.search_src_page > 0);
            self.draw_search_arrow_btn(canvas, 240, py, 64, 64, true, self.search_src_page + 1 < pages);
            let info = format!("书源 {}/{}", self.search_src_page + 1, pages);
            let info_fit = self.ui_fit_text(&info, FS_BODY, 156);
            let iw = self.ui_ink_width(&info_fit, FS_BODY);
            self.ui_draw_text_ink(canvas, 160 - iw / 2, py + 32, &info_fit, FS_BODY, G_INK2);
        }

        // 右侧进度卡
        let rx = 344i32;
        let rw = sw() - 40 - rx;
        draw_ui_card(canvas, rx, 200, rw, 96, G_BORDER, 2.0);
        let elapsed = self.search_started.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
        let left_status = if self.search_searching {
            let cur = if self.search_current.is_empty() { String::new() } else { format!(" · {}", truncate(&self.search_current, 14)) };
            format!("搜索中{}  {}/{} 书源", cur, self.search_done, self.search_total)
        } else if self.search_total > 0 {
            format!("{} 书源 · 成功 {} · 失败 {}", self.search_total, self.search_ok, self.search_fail)
        } else {
            "输入书名或作者".to_string()
        };
        let lf = self.ui_fit_text(&left_status, FS_BODY, rw - 260);
        self.ui_draw_text_ink(canvas, rx + 24, 228, &lf, FS_BODY, G_INK);
        let right_s = if self.search_searching {
            format!("已找到 {} 条 · {:.1}s", self.search_hits.len(), elapsed)
        } else {
            format!("已找到 {} 条", self.search_hits.len())
        };
        let rw_t = self.ui_text_width(&right_s, FS_META ) as i32;
        self.ui_draw_text_ink(canvas, rx + rw - 24 - rw_t, 228, &right_s, FS_META, G_MUTED);
        let bar_x = rx + 24; let bar_w = rw - 48; let bar_y = 264;
        canvas.fill_rect(bar_x, bar_y, bar_w, 10, G_SUNK);
        let pct = if self.search_total > 0 { (self.search_done as f32 / self.search_total as f32).clamp(0.0, 1.0) } else { 0.0 };
        let fw = (bar_w as f32 * pct).round() as i32;
        if fw > 0 { canvas.fill_rect(bar_x, bar_y, fw, 10, G_INK); }

        // 结果列表（按选中书源筛选）
        let filtered: Vec<SearchHit> = self.search_hits.iter()
            .filter(|h| self.search_filter_url.as_deref().map(|u| h.source_url == u).unwrap_or(true))
            .cloned().collect();
        let rows = 5usize;
        let pages_r = ((filtered.len() + rows - 1) / rows).max(1);
        if self.search_page >= pages_r { self.search_page = pages_r - 1; }
        if filtered.is_empty() {
            let msg = if self.search_searching {
                "正在搜索…".to_string()
            } else if !self.message.is_empty() {
                truncate(&self.message, 40)
            } else {
                "没有找到结果".to_string()
            };
            self.ui_draw_text_centered(canvas, rx, 312, rw, BOTTOM_ROW_Y - 312, &msg, FS_ITEM_TITLE, if self.search_searching { G_MUTED } else { G_INK });
        } else {
            for i in 0..rows {
                let idx = self.search_page * rows + i;
                if idx >= filtered.len() { break; }
                let h = &filtered[idx];
                let y = 312 + i as i32 * 210;
                draw_ui_card(canvas, rx, y, rw, 196, G_BORDER, 2.0);
                let name = truncate(&clean_book_title(&h.book.name), 20);
                self.ui_draw_text(canvas, rx + 24, y + 18, &name, FS_CONTROL, G_INK);
                let src = truncate(&h.source_name, 12);
                let sw = self.ui_text_width(&src, FS_META ) as i32 + 28;
                canvas.fill_round_rect(rx + rw - 24 - sw, y + 18, sw, 36, 18, 255);
                canvas.stroke_round_rect(rx + rw - 24 - sw, y + 18, sw, 36, 18, 2.0, G_BORDER_SOFT);
                self.ui_draw_text_ink(canvas, rx + rw - 24 - sw + 14, y + 36, &src, FS_META, G_MUTED);
                let sub = format!("{} · {}", truncate(&clean_book_author(&h.book.author), 16), truncate(&h.source_name, 16));
                self.ui_draw_text(canvas, rx + 24, y + 72, &sub, FS_META, G_MUTED);
                let last = truncate(h.book.last_chapter.as_deref().unwrap_or(""), 36);
                if !last.is_empty() {
                    self.ui_draw_text(canvas, rx + 24, y + 118, &last, FS_META, G_MUTED_SOFT);
                }
            }
        }
        // 底部操作栏：左侧提示/取消搜索；右侧固定一组结果分页（上一页 / 页码 / 下一页）
        let py = BOTTOM_ROW_Y;
        let bh = BOTTOM_ROW_H;
        if self.search_searching {
            self.draw_button(canvas, 344, py, 200, bh, "取消搜索", FS_CONTROL, false);
        } else {
            self.ui_draw_text_ink(canvas, 344, py + bh / 2, "点击结果查看", FS_META, G_MUTED);
        }
        self.draw_search_pager_btn(canvas, 624, py, 160, bh, "上一页", self.search_page > 0);
        self.draw_search_pager_btn(canvas, 1072, py, 160, bh, "下一页", self.search_page + 1 < pages_r);
        // 结果总数已在进度卡右上方显示，底栏只保留页码，给放大后的页码留出足够宽度
        let info = format!("第 {} / {} 页", self.search_page + 1, pages_r);
        let info_fit = self.ui_fit_text(&info, FS_BODY, 260);
        let iw = self.ui_ink_width(&info_fit, FS_BODY);
        self.ui_draw_text_ink(canvas, 798 + (260 - iw) / 2, py + bh / 2, &info_fit, FS_BODY, G_MUTED);
        self.render_nav(canvas, 2);
    }


    fn render_book_detail(&mut self, canvas: &mut Canvas) {
        let d = match self.detail.clone() { Some(d) => d, None => return };
        if d.switching {
            let rows = 6usize;
            let title = format!("换源 · {}", truncate(&d.title, 14));
            let info = format!("{} 个候选", d.switch_hits.len());
            self.render_header(canvas, &title, &info);
            if d.switch_hits.is_empty() {
                let m = truncate(&self.message, 60);
                self.draw_empty_state(canvas, 40, 110, sw() - 80, (SUB_BOTTOM_Y80 - 110 - 20).max(120), "没有可换的书源", &m, 0, 85);
            } else {
                let pages = (d.switch_hits.len() + rows - 1) / rows;
                let page = d.switch_page.min(pages.saturating_sub(1));
                for i in 0..rows {
                    let idx = page * rows + i;
                    if idx >= d.switch_hits.len() { break; }
                    let h = &d.switch_hits[idx];
                    let sub = if h.book.author.trim().is_empty() { h.source_name.clone() } else { format!("{} · {}", truncate(&h.book.author, 10), truncate(&h.source_name, 12)) };
                    let last = truncate(h.book.last_chapter.as_deref().unwrap_or(""), 34);
                    let name = truncate(&h.book.name, 24);
                    let y = 130 + i as i32 * 150;
                    draw_ui_card(canvas, 40, y, sw() - 80, 142, 170, 2.0);
                    self.ui_draw_text(canvas, 64, y + 14, &name, FS_ITEM_TITLE, 0);
                    self.ui_draw_text(canvas, 64, y + 60, &sub, FS_META, 85);
                    self.ui_draw_text(canvas, 64, y + 98, &last, FS_META, 119);
                }
            }
            self.draw_bottom_back(canvas);
            self.draw_button(canvas, 560, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, 896, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "下一页", FS_CONTROL, false);
            if !self.message.is_empty() && !d.switch_hits.is_empty() {
                let m = truncate(&self.message, 40);
                self.ui_draw_text_centered(canvas, 56, SUB_BOTTOM_Y80 - 50, sw() - 112, 36, &m, FS_META, 68);
            }
            return;
        }
        let header_right = if d.source_name.trim().is_empty() || d.source_name == "未知书源" { String::new() } else { format!("书源 · {}", truncate(&d.source_name, 14)) };
        self.render_header(canvas, "书籍详情", &header_right);
        let book_opt = d.book_id.as_ref().and_then(|id| self.books.iter().find(|b| &b.id == id).cloned());
        let in_shelf = d.book_id.is_some();
        let total_chapters = if !d.toc.is_empty() { d.toc.len() } else { book_opt.as_ref().map(|b| b.chapter_count).unwrap_or(0) };
        let cur_chapter = book_opt.as_ref().map(|b| b.progress.chapter).unwrap_or(0);
        let pct = if total_chapters > 0 { ((cur_chapter * 100) / total_chapters).min(100) } else { 0 };

        // ===== 左栏：封面 + 书籍信息 + 操作 =====
        const LX: i32 = 56;
        const LW: i32 = 300;
        let (cx, cy, cw, ch) = (LX, 124, 280, 458);
        canvas.fill_rect(cx + 8, cy + 8, cw, ch, 204);
        let mut cover_drawn = false;
        let has_shelf_cover = if let Some(id) = d.book_id.as_deref() {
            self.covers.get(id).map(|c| c.is_some()).unwrap_or(false) || self.store.load_cover(id).is_some()
        } else { false };
        if has_shelf_cover {
            if let Some(book) = book_opt.as_ref() {
                self.draw_cover_image(canvas, cx, cy, cw, ch, book, None);
                cover_drawn = true;
            }
        }
        if !cover_drawn {
            let cu = d.cover_url.trim();
            let hash = if cu.is_empty() { String::new() } else { Self::fnv_id(&absolute_url(&d.source_url, cu)) };
            let mut img_drawn = false;
            if !hash.is_empty() {
                if let Some(Some(img)) = self.explore_covers.get(&hash) {
                    image::blit_fill(canvas, img, cx, cy, cw, ch, 0, self.config.dark_mode);
                    img_drawn = true;
                }
            }
            if !img_drawn { self.draw_discover_cover_placeholder(canvas, cx, cy, cw, ch, &d.title, &d.author, false); }
        }
        canvas.frame_rect(cx, cy, cw, ch, 2, 153);
        if let Some(book) = book_opt.as_ref() {
            self.draw_format_tile(canvas, cx, cy, cw, ch, book);
        }

        let d_title = clean_book_title(&d.title);
        let tlines = self.ui_wrap_title_2(&d_title, FS_TITLE, LW);
        let mut ty = 612;
        for line in tlines.iter().take(2) {
            self.ui_draw_text(canvas, LX, ty, line, FS_TITLE, 0);
            ty += 48;
        }
        let author = clean_book_author(&d.author);
        let author_s = self.ui_fit_text(&author, FS_META, LW);
        self.ui_draw_text(canvas, LX, 726, &author_s, FS_META, 85);
        let src_line = if d.source_name.trim().is_empty() || d.source_name == "未知书源" {
            "本地书籍".to_string()
        } else {
            format!("书源 · {}", truncate(&d.source_name, 12))
        };
        let src_s = self.ui_fit_text(&src_line, FS_META, LW);
        self.ui_draw_text(canvas, LX, 784, &src_s, FS_META, 102);
        if !d.latest.trim().is_empty() {
            let latest_line = format!("最新章节 · {}", truncate(&clean_meta_text(&d.latest), 16));
            let latest_s = self.ui_fit_text(&latest_line, FS_META, LW);
            self.ui_draw_text(canvas, LX, 824, &latest_s, FS_META, 102);
        }
        self.draw_button(canvas, LX, 904, LW, 84, "开始阅读", FS_CONTROL, true);
        let shelf_label = if in_shelf { "移出书架" } else { "加入书架" };
        self.draw_button(canvas, LX, 1004, LW, 84, shelf_label, FS_CONTROL, false);
        let can_switch = !d.source_url.trim().is_empty() && d.source_name != "未知书源";
        if can_switch {
            self.draw_button(canvas, LX, 1104, LW, 84, "换源", FS_CONTROL, false);
        } else {
            canvas.fill_round_rect(LX, 1104, LW, 84, 14, 255);
            canvas.stroke_round_rect(LX, 1104, LW, 84, 14, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, LX, 1104, LW, 84, "换源", FS_CONTROL, G_BORDER_SOFT);
        }
        let status1 = format!("已读 {}% · {}", pct, if in_shelf { "已加入书架" } else { "尚未加入书架" });
        let online = book_opt.as_ref().map(|b| b.is_online).unwrap_or(true);
        let status2 = if total_chapters == 0 && d.toc_loading {
            "共 -- 章 · 连载中".to_string()
        } else {
            format!("共 {} 章 · {}", total_chapters, if online { "连载中" } else { "本地书籍" })
        };
        self.ui_draw_text(canvas, LX, 1224, &status1, FS_META, 102);
        self.ui_draw_text(canvas, LX, 1256, &status2, FS_META, 102);

        // ===== 右栏：简介 + 目录 =====
        const RX: i32 = 404;
        const RW: i32 = 812;
        self.ui_draw_text(canvas, RX, 124, "简介", FS_ITEM_TITLE, 0);
        self.ui_draw_text(canvas, RX + 90, 136, "SYNOPSIS", FS_META, 85);
        let intro = if d.intro.trim().is_empty() { "（暂无简介）".to_string() } else { d.intro.trim().to_string() };
        let ilines = self.ui_wrap_text(&intro, FS_BODY, RW as usize);
        let mut iy = 182;
        for (i, line) in ilines.iter().take(5).enumerate() {
            let shown = if i == 4 && ilines.len() > 5 {
                self.ui_fit_text(&format!("{}…", line), FS_BODY, RW)
            } else {
                line.clone()
            };
            self.ui_draw_text(canvas, RX, iy, &shown, FS_BODY, 34);
            iy += 44;
        }
        canvas.fill_rect(RX, 438, RW, 2, G_BORDER_SOFT);

        self.ui_draw_text(canvas, RX, 468, "目录", FS_ITEM_TITLE, 0);
        let toc_count = if d.toc_loading {
            "正在获取…".to_string()
        } else if !d.toc_error.is_empty() && !d.toc_loaded {
            "加载失败".to_string()
        } else {
            format!("共 {} 章", d.toc.len())
        };
        self.ui_draw_text(canvas, RX + 90, 478, &toc_count, FS_META, 102);
        let sort_enabled = d.toc_loaded && !d.toc.is_empty();
        let sort_label = if d.chapter_desc { "倒序 ↓" } else { "正序 ↑" };
        if sort_enabled {
            self.draw_button(canvas, 1106, 462, 110, 48, sort_label, FS_CONTROL, false);
        } else {
            canvas.fill_round_rect(1106, 462, 110, 48, 10, 255);
            canvas.stroke_round_rect(1106, 462, 110, 48, 10, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, 1106, 462, 110, 48, sort_label, FS_CONTROL, G_BORDER_SOFT);
        }

        let mut toc_pages = 1usize;
        let mut toc_page = 0usize;
        if d.toc_loading {
            self.draw_centered_text(canvas, RX, 608, RW, 48, "目录加载中…", FS_CONTROL, 0);
            self.draw_centered_text(canvas, RX, 676, RW, 36, "正在从书源获取目录，请稍候", FS_META, 102);
            for (i, w) in [812i32, 660, 740, 580, 700].iter().enumerate() {
                canvas.fill_round_rect(RX, 772 + i as i32 * 60, *w, 24, 6, 221);
            }
            self.draw_centered_text(canvas, RX, 1100, RW, 34, "目录返回后将自动刷新列表", FS_META, 119);
        } else if !d.toc_error.is_empty() && !d.toc_loaded {
            self.draw_centered_text(canvas, RX, 660, RW, 48, "目录加载失败", FS_CONTROL, 0);
            let err = self.ui_fit_text(&d.toc_error, FS_META, RW);
            self.draw_centered_text(canvas, RX, 728, RW, 36, &err, FS_META, 102);
            self.draw_button(canvas, 710, 820, 200, 64, "重试", FS_CONTROL, false);
        } else if d.toc.is_empty() {
            self.draw_centered_text(canvas, RX, 660, RW, 48, "暂无目录", FS_CONTROL, 102);
        } else {
            toc_pages = ((d.toc.len() + 9) / 10).max(1);
            toc_page = d.chapter_page.min(toc_pages - 1);
            let row_h = 86i32;
            for i in 0..10usize {
                let pos = toc_page * 10 + i;
                if pos >= d.toc.len() { break; }
                let idx = if d.chapter_desc { d.toc.len() - 1 - pos } else { pos };
                let y = 536 + i as i32 * 92;
                let num = (idx + 1).to_string();
                let nw = self.ui_text_width(&num, FS_BODY ) as i32;
                self.ui_draw_text_ink(canvas, RX + 76 - 20 - nw, y + row_h / 2, &num, FS_BODY, 102);
                let tag = if idx + 1 == d.toc.len() { Some("最新") } else if idx < cur_chapter { Some("已读") } else { None };
                let tag_w = tag.map(|t| self.ui_text_width(t, FS_META ) as i32 + 24).unwrap_or(0);
                let title_max = RW - 76 - if tag.is_some() { tag_w + 16 } else { 0 };
                let title = self.ui_fit_text(&d.toc[idx].title, FS_BODY, title_max);
                self.ui_draw_text_ink(canvas, RX + 76, y + row_h / 2, &title, FS_BODY, 0);
                if let Some(t) = tag {
                    let pw = tag_w;
                    let ph = 36i32;
                    let px = RX + RW - pw;
                    let py = y + (row_h - ph) / 2;
                    canvas.stroke_round_rect(px, py, pw, ph, 18, 2.0, 187);
                    let tw = self.ui_text_width(t, FS_META ) as i32;
                    self.ui_draw_text_ink(canvas, px + (pw - tw) / 2, py + ph / 2, t, FS_META, 68);
                }
                canvas.fill_rect(RX, y + row_h - 2, RW, 2, G_BORDER_SOFT);
            }
        }

        if !self.message.is_empty() {
            let m = self.ui_fit_text(&truncate(&self.message, 44), FS_BODY, RW);
            self.ui_draw_text(canvas, RX, 1514, &m, FS_META, 68);
        }

        // ===== 底部统一操作栏：返回 + 页码 + 上一页 / 下一页 =====
        self.draw_bottom_back(canvas);
        let pager_ready = d.toc_loaded && !d.toc.is_empty();
        let bottom_info = if d.toc_loading {
            "目录加载中 · 暂不可翻页".to_string()
        } else if !pager_ready {
            "目录不可用 · 暂不可翻页".to_string()
        } else {
            format!("第 {} / {} 页 · 共 {} 章", toc_page + 1, toc_pages, d.toc.len())
        };
        self.draw_bottom_info(canvas, &bottom_info, FS_BODY, G_MUTED, 316, 800, SUB_BOTTOM_Y80, BOTTOM_ROW_H);
        let prev_on = pager_ready && toc_page > 0;
        let next_on = pager_ready && toc_page + 1 < toc_pages;
        for (x, label, on) in [(800i32, "上一页", prev_on), (1016, "下一页", next_on)] {
            if on {
                self.draw_button(canvas, x, SUB_BOTTOM_Y80, 200, BOTTOM_ROW_H, label, FS_CONTROL, false);
            } else {
                canvas.fill_round_rect(x, SUB_BOTTOM_Y80, 200, BOTTOM_ROW_H, 12, 255);
                canvas.stroke_round_rect(x, SUB_BOTTOM_Y80, 200, BOTTOM_ROW_H, 12, 2.0, G_BORDER_SOFT);
                self.draw_centered_text(canvas, x, SUB_BOTTOM_Y80, 200, BOTTOM_ROW_H, label, FS_CONTROL, G_BORDER_SOFT);
            }
        }
    }

    fn draw_rule_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, name: &str, summary: &str, enabled: bool, tag: Option<&str>) {
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 2.0);
        let bits = self.rule_card_bits(x, y, w, h, tag);
        let mut max_right = bits.pill_x - 20;
        if let Some(t) = tag {
            canvas.fill_round_rect(bits.tag_x, bits.tag_y, bits.tag_w, bits.tag_h, bits.tag_h / 2, G_SURFACE_ALT);
            canvas.stroke_round_rect(bits.tag_x, bits.tag_y, bits.tag_w, bits.tag_h, bits.tag_h / 2, 2.0, G_BORDER);
            self.ui_draw_text_ink_center(canvas, bits.tag_x + bits.tag_w / 2, bits.tag_y + bits.tag_h / 2, t, FS_BODY, G_INK2);
            max_right = bits.tag_x - 16;
        }
        let max_w = (max_right - (x + 28)).max(100);
        let name_s = self.ui_fit_text(name, FS_ITEM_TITLE, max_w);
        let sum_s = self.ui_fit_text(summary, FS_META, max_w);
        self.ui_draw_pair_lines(canvas, x + 28, y, h, &name_s, FS_ITEM_TITLE, G_INK, &sum_s, FS_META, G_MUTED);
        let label = if enabled { "已启用" } else { "已停用" };
        if enabled {
            canvas.fill_round_rect(bits.pill_x, bits.pill_y, bits.pill_w, bits.pill_h, bits.pill_h / 2, 0);
        } else {
            canvas.fill_round_rect(bits.pill_x, bits.pill_y, bits.pill_w, bits.pill_h, bits.pill_h / 2, G_SURFACE_ALT);
            canvas.stroke_round_rect(bits.pill_x, bits.pill_y, bits.pill_w, bits.pill_h, bits.pill_h / 2, 2.0, G_BORDER);
        }
        self.ui_draw_text_ink_center(canvas, bits.pill_x + bits.pill_w / 2, bits.pill_y + bits.pill_h / 2, label, FS_META, if enabled { 255 } else { G_MUTED });
    }

    fn render_replace(&mut self, canvas: &mut Canvas) {
        let counts: [(usize, usize); 4] = [
            (self.replace_rules.len(), self.replace_rules.iter().filter(|r| r.is_enabled).count()),
            (self.highlight_rules.len(), self.highlight_rules.iter().filter(|r| r.is_enabled).count()),
            (self.dict_rules.len(), self.dict_rules.iter().filter(|r| r.enabled).count()),
            (self.txt_toc_rules.len(), self.txt_toc_rules.iter().filter(|r| r.enable).count()),
        ];
        let total_all: usize = counts.iter().map(|c| c.0).sum();
        self.render_header(canvas, "规则设置", &format!("4 类 · {} 条", total_all));
        let cats: [&str; 4] = ["替换净化", "高亮规则", "字典规则", "TXT目录"];
        canvas.fill_rect(0, 96, 300, sh() - 96, 244);
        canvas.fill_rect(298, 96, 2, sh() - 96, G_BORDER_SOFT);
        let cur = (self.replace_tab as usize).min(3);
        let L = self.rule_page_layout(cur as u8);
        for (i, name) in cats.iter().enumerate() {
            let iy = L.cat_top + i as i32 * L.cat_step;
            let on = i == cur;
            let r = Canvas::ui_radius(276, L.cat_h);
            if on {
                canvas.fill_round_rect(12, iy, 276, L.cat_h, r, 0);
            } else {
                canvas.fill_round_rect(12, iy, 276, L.cat_h, r, 255);
                canvas.stroke_round_rect(12, iy, 276, L.cat_h, r, 2.0, G_BORDER_SOFT);
            }
            let nm = self.ui_fit_text(name, FS_ITEM_TITLE, 228);
            let sub_raw = format!("{} 条 · {} 启用", counts[i].0, counts[i].1);
            let sub = self.ui_fit_text(&sub_raw, FS_META, 228);
            // 与其它双行卡片一致：按实际墨迹高度整体垂直居中，间距统一为 UI_TEXT_PAIR_GAP
            self.ui_draw_pair_lines(canvas, 36, iy, L.cat_h, &nm, FS_ITEM_TITLE, if on { 255 } else { G_INK }, &sub, FS_META, if on { 221 } else { G_MUTED });
        }
        let rx = L.rx;
        let rw = L.rw;
        let btns = L.btns.clone();
        for b in &btns {
            self.draw_button(canvas, b.x, b.y, b.w, b.h, b.label, FS_CONTROL, false);
        }
        let info = format!("共 {} 条 · 已启用 {}", counts[cur].0, counts[cur].1);
        let _ = self.draw_pair_row(canvas, rx, rx + rw, L.title_cy, cats[cur], FS_TITLE, G_INK, &info, FS_META, G_MUTED, 24);
        let rows = L.rows;
        let (total, page_raw) = match cur {
            0 => (self.replace_rules.len(), self.replace_page),
            1 => (self.highlight_rules.len(), self.highlight_page),
            2 => (self.dict_rules.len(), self.dict_page),
            _ => (self.txt_toc_rules.len(), self.txt_toc_page),
        };
        let pages = ((total + rows - 1) / rows).max(1);
        let page = page_raw.min(pages - 1);
        if total == 0 {
            let (msg, hint) = match cur {
                0 => ("暂无净化规则".to_string(), "点「新建规则」自定义，或点「导入规则文件」\n选择具体的 JSON 规则文件导入"),
                1 => ("暂无高亮规则".to_string(), "点「新建规则」自定义，或点「导入规则文件」\n选择具体的 JSON 规则文件导入"),
                2 => ("暂无字典规则".to_string(), "点「新建规则」添加网络词典，或点「本地词典」\n导入本地词典文件（JSON / TXT / TSV）"),
                _ => ("暂无 TXT 目录规则".to_string(), "点「新建规则」自定义，或点「导入规则文件」\n选择具体的 JSON 规则文件导入"),
            };
            self.draw_empty_state(canvas, rx, L.list_top, rw, (SUB_BOTTOM_Y80 - L.list_top - 30).max(160), &msg, hint, 85, 85);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= total { break; }
                let y = L.list_top + i as i32 * L.card_step;
                let (name, sum, en, tag) = match cur {
                    0 => {
                        let r = &self.replace_rules[idx];
                        (r.name.clone(), format!("{} → {}", truncate(&r.pattern, 26), truncate(&r.replacement, 16)), r.is_enabled, None)
                    }
                    1 => {
                        let r = &self.highlight_rules[idx];
                        let st = crate::highlight::parse_style(r);
                        let summary = crate::highlight::style_summary(&st);
                        let scope = if r.apply_to_title && r.apply_to_body { "标题+正文" } else if r.apply_to_title { "标题" } else { "正文" };
                        (truncate(&r.display_name(), 24), format!("{} · {} · {}", truncate(&r.pattern, 22), summary, scope), r.is_enabled, None)
                    }
                    2 => {
                        let r = &self.dict_rules[idx];
                        let tag = if r.is_local() { "本地" } else { "网络" };
                        let sum = if r.is_local() {
                            let fname = std::path::Path::new(&r.local_path).file_name().and_then(|s| s.to_str()).unwrap_or("词典文件");
                            format!("词典文件 · {}", truncate(fname, 32))
                        } else {
                            let show = if r.show_rule.trim().is_empty() { "无显示规则".to_string() } else { truncate(&r.show_rule, 18) };
                            format!("{} · {}", truncate(&r.url_rule, 34), show)
                        };
                        (truncate(&r.name, 24), sum, r.enabled, Some(tag))
                    }
                    _ => {
                        let r = &self.txt_toc_rules[idx];
                        let sum = if r.example.trim().is_empty() { truncate(&r.rule, 48) } else { format!("{} · 示例：{}", truncate(&r.rule, 30), truncate(&r.example, 14)) };
                        (truncate(&r.name, 24), sum, r.enable, None)
                    }
                };
                self.draw_rule_card(canvas, rx, y, rw, L.card_h, &name, &sum, en, tag);
            }
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        self.draw_button(canvas, rx, py, BACK_BTN_W, bh, "返回", FS_CONTROL, false);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_CONTROL, false);
        let pinfo = format!("第 {}/{} 页", page + 1, pages);
        let center = rx + rw / 2;
        self.draw_bottom_info(canvas, &pinfo, FS_BODY, G_MUTED, rx + BACK_BTN_W, 800, py, bh);
        if !self.message.is_empty() {
            let raw = truncate(&self.message, 44);
            let m = self.ui_fit_text(&raw, FS_META, rw - 24);
            self.ui_draw_text_ink_center(canvas, center, py - 48, &m, FS_META, G_MUTED_SOFT);
        }
    }

    fn render_cache(&mut self, canvas: &mut Canvas) {
        let (book_id, book_title, total, cached_cnt) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.len(), r.chapters.iter().filter(|c| !c.text.trim().is_empty()).count()),
            None => { self.screen = Screen::Shelf; return; }
        };
        let book_url = self.books.iter().find(|b| b.id == book_id).map(|b| b.book_url.clone()).unwrap_or_default();
        // ===== 顶部：标题 + 已缓存（返回统一在底部） =====
        self.ui_font.draw_text(canvas, 48, 22, "离线缓存", FS_TITLE, G_INK);
        let info = format!("已缓存 {}/{} 章", cached_cnt, total);
        let itw = self.ui_font.text_width(&info, FS_META) as i32;
        self.ui_font.draw_text(canvas, sw() - 56 - itw, 34, &info, FS_META, G_MUTED_SOFT);
        canvas.fill_rect(0, HEADER_H - 3, sw(), 3, G_BORDER_SOFT);
        let bt = self.ui_fit_text(&format!("《{}》", book_title), FS_BODY, sw() - 80);
        self.ui_draw_text(canvas, 40, 112, &bt, FS_BODY, G_MUTED);

        // ===== 缓存范围 =====
        self.ui_font.draw_text(canvas, 40, 160, "缓存范围", FS_ITEM_TITLE, G_INK);
        draw_ui_card(canvas, CACHE_PAD_X, CACHE_RANGE_Y, CACHE_CARD_W, CACHE_RANGE_H, 170, 2.0);
        let label_x = 68;
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_START_Y + 16, "起始章", FS_BODY, G_INK2);
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_END_Y + 16, "结束章", FS_BODY, G_INK2);
        for (row_y, cur, is_end) in [(CACHE_ROW_START_Y, self.cache_start, false), (CACHE_ROW_END_Y, self.cache_end, true)] {
            let editing = self.keyboard.open && ((is_end && self.keyboard_target == KeyboardTarget::CacheEnd) || (!is_end && self.keyboard_target == KeyboardTarget::CacheStart));
            for k in 0..5usize {
                let bx = CACHE_STEP_X[k]; let bw = CACHE_STEP_W[k];
                if k == 2 {
                    canvas.fill_rect(bx, row_y, bw, CACHE_ROW_H, 255);
                    canvas.frame_rect(bx, row_y, bw, CACHE_ROW_H, if editing { 3 } else { 2 }, if editing { G_INK } else { G_BORDER });
                    if editing {
                        let display = self.cache_ime.display();
                        let cursor = self.cache_ime.display_cursor();
                        if display.is_empty() {
                            self.ui_draw_text_ink(canvas, bx + 12, row_y + CACHE_ROW_H / 2, "…", FS_CONTROL, 119);
                            self.ui_draw_input_text(canvas, bx + 12, row_y + CACHE_ROW_H / 2, "", 0, FS_CONTROL, bw - 24, G_INK);
                        } else {
                            self.ui_draw_input_text(canvas, bx + 12, row_y + CACHE_ROW_H / 2, &display, cursor, FS_CONTROL, bw - 24, G_INK);
                        }
                    } else {
                        let val = format!("{}", cur + 1);
                        self.draw_centered_text(canvas, bx, row_y, bw, CACHE_ROW_H, &val, FS_CONTROL, G_INK);
                    }
                } else {
                    let label = match k { 0 => "-10", 1 => "-1", 3 => "+1", _ => "+10" };
                    self.draw_button(canvas, bx, row_y, bw, CACHE_ROW_H, label, FS_CONTROL, false);
                }
            }
        }
        self.draw_button(canvas, 790, CACHE_ROW_START_Y, 140, CACHE_ROW_H, "当前章", FS_CONTROL, false);
        self.draw_button(canvas, 950, CACHE_ROW_START_Y, 160, CACHE_ROW_H, "从头开始", FS_CONTROL, false);
        self.draw_button(canvas, 790, CACHE_ROW_END_Y, 150, CACHE_ROW_H, "最后50章", FS_CONTROL, false);
        self.draw_button(canvas, 950, CACHE_ROW_END_Y, 120, CACHE_ROW_H, "末章", FS_CONTROL, false);
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_INT_Y + 16, "请求间隔", FS_BODY, G_INK2);
        for (i, (ms, label)) in CACHE_INTERVAL_OPTS.iter().enumerate() {
            let bx = CACHE_INT_X0 + i as i32 * (CACHE_INT_W + CACHE_INT_GAP);
            let on = self.config.cache_interval_ms == *ms;
            self.draw_button(canvas, bx, CACHE_ROW_INT_Y, CACHE_INT_W, CACHE_ROW_H, label, FS_CONTROL, on);
        }

        // ===== 缓存进度 =====
        self.ui_font.draw_text(canvas, 40, 508, "缓存进度", FS_ITEM_TITLE, G_INK);
        draw_ui_card(canvas, CACHE_PAD_X, CACHE_PROG_Y, CACHE_CARD_W, CACHE_PROG_H, 170, 2.0);
        let (running, stopping, remaining, rec) = self.cache_display_record(&book_url, &book_title);
        let has_data = running || rec.planned > 0 || rec.success > 0 || rec.fail > 0 || rec.update_time > 0;
        let status = if running && stopping {
            "正在终止缓存…".to_string()
        } else if running {
            format!("正在缓存 · 剩余 {} 章", remaining)
        } else {
            "空闲".to_string()
        };
        self.ui_font.draw_text(canvas, 68, 570, &status, FS_ITEM_TITLE, G_INK);
        if !running && rec.update_time > 0 {
            let t = format_mmdd_hhmm(rec.update_time);
            let tw = self.ui_font.text_width(&t, FS_META) as i32;
            self.ui_font.draw_text(canvas, CACHE_PAD_X + CACHE_CARD_W - 28 - tw, 576, &t, FS_META, G_MUTED_SOFT);
        }
        let counts = if !has_data {
            "暂无缓存记录".to_string()
        } else if rec.retrying > 0 {
            format!("成功 {} / 计划 {} · 失败 {} · 重试中 {}", rec.success, rec.planned, rec.fail, rec.retrying)
        } else {
            format!("成功 {} / 计划 {} · 失败 {}", rec.success, rec.planned, rec.fail)
        };
        self.ui_draw_text(canvas, 68, 630, &counts, FS_BODY, G_INK2);
        let bar_x = 68; let bar_y = 686; let bar_w = CACHE_CARD_W - 56; let bar_h = 20;
        canvas.fill_round_rect(bar_x, bar_y, bar_w, bar_h, 10, G_SUNK);
        if rec.planned > 0 && rec.success > 0 {
            let pct = (rec.success as f32 / rec.planned as f32).clamp(0.0, 1.0);
            let fw = ((bar_w as f32) * pct).round() as i32;
            if fw > 0 { canvas.fill_round_rect(bar_x, bar_y, fw.max(8), bar_h, 10, 0); }
        }
        if !rec.fail_indexes.is_empty() {
            let shown: Vec<String> = rec.fail_indexes.iter().take(CACHE_FAIL_SHOW).map(|i| (i + 1).to_string()).collect();
            let more = if rec.fail_indexes.len() > CACHE_FAIL_SHOW { "…" } else { "" };
            let txt = format!("失败章节：{}{}", shown.join("、"), more);
            let txt = self.ui_fit_text(&txt, FS_BODY, CACHE_CARD_W - 56);
            self.ui_draw_text(canvas, 68, 738, &txt, FS_BODY, 68);
        }
        if !rec.last_error.is_empty() && has_data && (rec.fail > 0 || rec.retrying > 0 || running) {
            let txt = format!("最近错误：{}", rec.last_error);
            let txt = self.ui_fit_text(&txt, FS_META, CACHE_CARD_W - 56);
            self.ui_draw_text(canvas, 68, 792, &txt, FS_META, G_MUTED);
        }
        canvas.fill_rect(68, 846, CACHE_CARD_W - 56, 2, G_BORDER_SOFT);
        self.ui_draw_text(canvas, 68, 868, "· 按所选范围顺序缓存，已缓存章节计入成功", FS_META, G_MUTED);
        self.ui_draw_text(canvas, 68, 914, "· 同一书源串行 1 线程，请求间隔按上方设置限速", FS_META, G_MUTED);
        self.ui_draw_text(canvas, 68, 960, "· 单章失败自动重排重试，最多尝试 3 次", FS_META, G_MUTED);
        self.ui_draw_text(canvas, 68, 1006, "· 失败重试只重排上一轮失败章节；清空历史不打断运行", FS_CONTROL, G_MUTED);

        if !self.message.is_empty() {
            let msg = self.message.clone();
            let m = self.ui_fit_text(&msg, FS_BODY, sw() - 80);
            self.ui_draw_text(canvas, 40, 1124, &m, FS_META, 68);
        }

        // ===== 四个操作按钮 =====
        let start_enabled = !running && total > 0;
        let retry_enabled = !running && !rec.fail_indexes.is_empty();
        let clear_enabled = has_data;
        let stop_enabled = running && !stopping;
        let actions: [(&str, bool); 4] = [
            ("开始缓存", start_enabled), ("失败重试", retry_enabled), ("清空历史", clear_enabled), ("终止下载", stop_enabled),
        ];
        for (i, (label, enabled)) in actions.iter().enumerate() {
            let bx = CACHE_PAD_X + i as i32 * (CACHE_ACT_W + CACHE_ACT_GAP);
            if *enabled {
                self.draw_button(canvas, bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, label, FS_CONTROL, i == 0);
            } else {
                canvas.fill_rect(bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, 255);
                canvas.frame_rect(bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, 2, G_BORDER_SOFT);
                self.draw_centered_text(canvas, bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, label, FS_CONTROL, G_BORDER);
            }
        }
        self.ui_draw_text(canvas, 40, CACHE_ACT_Y - 48, "缓存期间请保持联网；返回阅读或切屏不会中断缓存任务", FS_CONTROL, G_MUTED_SOFT);
        self.draw_bottom_back(canvas);
    }

    fn render_dialog(&mut self, canvas: &mut Canvas) {
        let (text, detail, single) = match &self.dialog {
            Some(d) => (d.text.clone(), d.detail.clone(), matches!(&d.action, DialogAction::ProxyAutoUnavailable | DialogAction::Notice)),
            None => return,
        };
        let x = 120; let y = 470; let w = 1032; let h = 700;
        draw_ui_card(canvas, x, y, w, h, 68, 4.0);
        canvas.stroke_round_rect(x + 12, y + 12, w - 24, h - 24, Canvas::ui_radius(w - 24, h - 24), 1.5, G_BORDER_SOFT);
        let lines = self.ui_wrap_text(&text, FS_TITLE, (w - 140) as usize);
        let mut ty = y + 80;
        for line in lines.iter().take(3) {
            let tw = self.ui_text_width(line, FS_TITLE) as i32;
            self.ui_draw_text(canvas, x + (w - tw) / 2, ty, line, FS_TITLE, 0);
            ty += 56;
        }
        if !detail.is_empty() {
            let dlines = self.ui_wrap_text(&detail, FS_META, (w - 160) as usize);
            let mut dy = y + 260;
            for line in dlines.iter().take(3) {
                let tw = self.ui_text_width(line, FS_META) as i32;
                self.ui_draw_text(canvas, x + (w - tw) / 2, dy, line, FS_META, 85);
                dy += 38;
            }
        }
        if single {
            self.draw_button(canvas, 446, 980, 380, 120, "知道了", FS_CONTROL, true);
        } else {
            self.draw_button(canvas, 180, 980, 380, 120, "取消", FS_CONTROL, false);
            self.draw_button(canvas, 712, 980, 380, 120, "确定", FS_CONTROL, true);
        }
    }

    /// 远程书籍加载弹窗：书名 + 阶段 + 进度条（已知总大小按百分比填充，否则往返不定进度）+ 已用时。
    fn render_load_modal(&mut self, canvas: &mut Canvas) {
        let Some(m) = self.load_modal.clone() else { return };
        let w = 860i32;
        let h = 460i32;
        let x = (SCREEN_W as i32 - w) / 2;
        let y = 620i32;
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
        canvas.stroke_round_rect(x + 12, y + 12, w - 24, h - 24, Canvas::ui_radius(w - 24, h - 24), 1.5, G_BORDER_SOFT);

        let local = m.kind == 3;
        let generic = m.kind == 4;
        let title = if generic { "请稍候" } else if local { "正在整理书籍" } else { "正在加载" };
        let tw = self.ui_text_width(title, FS_TITLE ) as i32;
        self.ui_draw_text(canvas, x + (w - tw) / 2, y + 40, title, FS_TITLE, G_INK);

        let bt = self.ui_fit_text(&m.title, FS_BODY, w - 120);
        let bw = self.ui_text_width(&bt, FS_BODY ) as i32;
        self.ui_draw_text(canvas, x + (w - bw) / 2, y + 96, &bt, FS_BODY, G_INK2);

        if let Some(p) = m.percent {
            let big = format!("{}%", p);
            let ptw = self.ui_text_width(&big, FS_DISPLAY ) as i32;
            self.ui_draw_text(canvas, x + (w - ptw) / 2, y + 150, &big, FS_DISPLAY, G_INK);
            let sub = self.ui_fit_text(&format!("{}…", m.stage), FS_META, w - 120);
            let sw_ = self.ui_text_width(&sub, FS_META ) as i32;
            self.ui_draw_text(canvas, x + (w - sw_) / 2, y + 224, &sub, FS_META, G_MUTED);
        } else {
            let sub = self.ui_fit_text(&format!("{}…", m.stage), FS_CONTROL, w - 120);
            let sw_ = self.ui_text_width(&sub, FS_CONTROL ) as i32;
            self.ui_draw_text(canvas, x + (w - sw_) / 2, y + 176, &sub, FS_CONTROL, G_INK);
        }

        // 进度条：640×18 圆角 9
        let bar_x = x + 110;
        let bar_w = w - 220;
        let bar_y = y + 282;
        let bar_h = 18i32;
        canvas.fill_round_rect(bar_x, bar_y, bar_w, bar_h, bar_h / 2, G_SUNK);
        if let Some(p) = m.percent {
            let fw = ((bar_w as f32) * (p.min(100) as f32 / 100.0)).round() as i32;
            if fw > 0 { canvas.fill_round_rect(bar_x, bar_y, fw.min(bar_w), bar_h, bar_h / 2, G_INK); }
        } else {
            // 不定进度：一段黑色滑块按三角波往返（1.4s 一个来回），表明仍在工作
            let seg_w = (bar_w * 2 / 5).max(bar_h);
            let span = (bar_w - seg_w).max(1) as f32;
            let phase = ((m.started.elapsed().as_millis() as f32) / 1400.0) % 1.0;
            let frac = if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 };
            let sx = bar_x + (span * frac).round() as i32;
            canvas.fill_round_rect(sx, bar_y, seg_w, bar_h, bar_h / 2, G_INK);
        }

        let elapsed = format!("已用时 {} 秒", m.started.elapsed().as_secs());
        let ew = self.ui_text_width(&elapsed, FS_META ) as i32;
        self.ui_draw_text(canvas, x + (w - ew) / 2, y + 324, &elapsed, FS_META, G_MUTED);
        let hint = self.ui_fit_text(if generic { "处理完成后自动继续，请勿重复操作" } else if local { "旧版书籍首次打开需整理一次缓存，完成后自动进入阅读" } else { "远程书库较慢时请耐心等待，完成后自动进入阅读" }, FS_META, w - 120);
        let hw = self.ui_text_width(&hint, FS_META ) as i32;
        self.ui_draw_text(canvas, x + (w - hw) / 2, y + 368, &hint, FS_META, G_MUTED_SOFT);
    }
}

#[cfg(test)]
mod device_info_tests {
    use super::firmware_display;

    #[test]
    fn firmware_display_extracts_dotted_version() {
        assert_eq!(firmware_display("System Software Version: 5.20.2.0.1"), "5.20.2.0.1");
        assert_eq!(firmware_display("System Software Version: 5.20.2.0.1 (build 123)"), "5.20.2.0.1");
        assert_eq!(firmware_display("5.18.6"), "5.18.6");
    }

    #[test]
    fn firmware_display_falls_back_to_build_string() {
        assert_eq!(
            firmware_display("System Software Version: 041-juno_1806_sangria_bellatrix4-458621"),
            "041-juno_1806_sangria_bellatrix4-458621"
        );
        assert_eq!(firmware_display("unknown"), "未知");
    }
}

#[cfg(test)]
mod body_cache_tests {
    use super::*;

    #[test]
    fn key_changes_with_content_notes_and_config() {
        let cfg = ReadConfig::default();
        let canvas = Canvas::new();
        let lines = vec!["第一行".to_string(), "第二行".to_string()];
        let just = vec![true, false];
        let hl: Vec<Vec<HlSpan>> = vec![Vec::new(), Vec::new()];
        let notes: Vec<Vec<HlSpan>> = vec![Vec::new(), Vec::new()];
        let k0 = App::reader_body_cache_key(&cfg, "book", 0, 0, false, &canvas, &lines, &just, &hl, &notes, "");
        let k1 = App::reader_body_cache_key(&cfg, "book", 0, 0, false, &canvas, &lines, &just, &hl, &notes, "");
        assert_eq!(k0, k1);
        let mut lines2 = lines.clone();
        lines2[0].push('!');
        assert_ne!(k0, App::reader_body_cache_key(&cfg, "book", 0, 0, false, &canvas, &lines2, &just, &hl, &notes, ""));
        let mut notes2 = notes.clone();
        notes2[0].push(HlSpan { start: 0, end: 1, style: crate::model::HighlightStyle::default() });
        assert_ne!(k0, App::reader_body_cache_key(&cfg, "book", 0, 0, false, &canvas, &lines, &just, &hl, &notes2, ""));
        let mut cfg2 = cfg.clone();
        cfg2.font_size += 1.0;
        assert_ne!(k0, App::reader_body_cache_key(&cfg2, "book", 0, 0, false, &canvas, &lines, &just, &hl, &notes, ""));
        assert_ne!(k0, App::reader_body_cache_key(&cfg, "book2", 0, 0, false, &canvas, &lines, &just, &hl, &notes, ""));
    }
}
