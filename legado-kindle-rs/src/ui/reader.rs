use super::*;
use crate::model::{LayoutTemplate, TemplateTips};

/// 模板页签内置的六种阅读页风格样张（与设计稿一致）
pub(super) const READER_STYLE_PRESETS: [&str; 6] = [
    "Kindle 极简",
    "微信读书",
    "纸书精排",
    "KOReader",
    "掌阅题头",
    "沉浸页边",
];

/// 应用内置阅读风格：只改版式相关的排版与页眉页脚，不动字体文件与替换/转换开关
pub(super) fn apply_reader_style_preset(c: &mut ReadConfig, idx: usize) {
    // 记录风格标识：1..=6 接管专属渲染，手动改冲突项时清 0 退回自定义
    c.reader_style = idx as u8 + 1;
    // 公共基线：取消下划线/压缩空行，统一缩进与标点
    c.indent = true;
    c.indent_chars = 2;
    c.text_justify = true;
    c.hanging_punctuation = true;
    c.punct_compress = 3;
    c.letter_spacing = 0.0;
    c.text_weight = 0;
    c.underline_mode = 0;
    c.underline_body_enabled = true;
    c.underline_title_enabled = true;
    c.compress_empty_lines = false;
    c.text_darken = 0;
    c.title_line_spacing = 0.0;
    c.title_weight = 1;
    c.title_underline = false;
    match idx {
        0 => {
            // Kindle 极简：无顶栏分隔线，页脚细线 + 进度/页码
            c.font_size = 44.0; c.line_height = 1.78; c.paragraph_spacing = 0.06;
            c.margin_left = 96; c.margin_right = 96; c.margin_top = 56; c.margin_bottom = 62;
            c.show_header = true; c.header_font_size = 24;
            c.tip_header_left = 1; c.tip_header_middle = 0; c.tip_header_right = 2;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 22;
            c.tip_footer_left = 7; c.tip_footer_middle = 0; c.tip_footer_right = 6;
            c.show_footer_line = true;
            c.title_mode = 1; c.title_size = 0;
            c.title_top_spacing = 24; c.title_bottom_spacing = 24;
        }
        1 => {
            // 微信读书：章名 + 时间电量，页脚页码/总数 + 进度，正文更松
            c.font_size = 46.0; c.line_height = 1.72; c.paragraph_spacing = 0.22;
            c.letter_spacing = 0.01;
            c.margin_left = 88; c.margin_right = 88; c.margin_top = 64; c.margin_bottom = 66;
            c.show_header = true; c.header_font_size = 26;
            c.tip_header_left = 2; c.tip_header_middle = 0; c.tip_header_right = 9;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 24;
            c.tip_footer_left = 8; c.tip_footer_middle = 0; c.tip_footer_right = 7;
            c.show_footer_line = true;
            c.title_mode = 0; c.title_size = 0;
            c.title_top_spacing = 16; c.title_bottom_spacing = 16;
        }
        2 => {
            // 纸书精排：窄版心、宽行距、书眉与页码居中
            c.font_size = 48.0; c.line_height = 1.80; c.paragraph_spacing = 0.30;
            c.margin_left = 152; c.margin_right = 152; c.margin_top = 72; c.margin_bottom = 68;
            c.show_header = true; c.header_font_size = 26;
            c.tip_header_left = 0; c.tip_header_middle = 2; c.tip_header_right = 0;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 24;
            c.tip_footer_left = 0; c.tip_footer_middle = 6; c.tip_footer_right = 0;
            c.show_footer_line = false;
            c.title_mode = 1; c.title_size = 52;
            c.title_top_spacing = 40; c.title_bottom_spacing = 32;
        }
        3 => {
            // KOReader：底栏信息最密（页码/总数 + 进度 + 章节），底部留白加大
            c.font_size = 44.0; c.line_height = 1.64; c.paragraph_spacing = 0.14;
            c.margin_left = 72; c.margin_right = 72; c.margin_top = 44; c.margin_bottom = 78;
            c.show_header = true; c.header_font_size = 22;
            c.tip_header_left = 1; c.tip_header_middle = 0; c.tip_header_right = 9;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 22;
            c.tip_footer_left = 8; c.tip_footer_middle = 7; c.tip_footer_right = 2;
            c.show_footer_line = true;
            c.title_mode = 0; c.title_size = 0;
            c.title_top_spacing = 16; c.title_bottom_spacing = 16;
        }
        4 => {
            // 掌阅题头：居中大标题 + 上下留白，页脚轻量化
            c.font_size = 44.0; c.line_height = 1.72; c.paragraph_spacing = 0.18;
            c.margin_left = 88; c.margin_right = 88; c.margin_top = 56; c.margin_bottom = 60;
            c.show_header = true; c.header_font_size = 24;
            c.tip_header_left = 1; c.tip_header_middle = 0; c.tip_header_right = 9;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 22;
            c.tip_footer_left = 1; c.tip_footer_middle = 0; c.tip_footer_right = 6;
            c.show_footer_line = false;
            c.title_mode = 1; c.title_size = 60;
            c.title_top_spacing = 48; c.title_bottom_spacing = 36;
        }
        5 => {
            // 沉浸页边：左右竖排页边注 + 底部刻度进度，版心最宽
            c.font_size = 46.0; c.line_height = 1.80; c.paragraph_spacing = 0.16;
            c.margin_left = 104; c.margin_right = 104; c.margin_top = 56; c.margin_bottom = 20;
            c.show_header = true; c.header_font_size = 24;
            c.tip_header_left = 0; c.tip_header_middle = 0; c.tip_header_right = 0;
            c.show_header_line = false;
            c.show_footer = true; c.footer_font_size = 22;
            c.tip_footer_left = 0; c.tip_footer_middle = 0; c.tip_footer_right = 0;
            c.show_footer_line = false;
            c.title_mode = 0; c.title_size = 0;
            c.title_top_spacing = 20; c.title_bottom_spacing = 20;
        }
        _ => {}
    }
}

/// 比较与内置风格相关的排版字段是否一致
pub(super) fn reader_style_fields_match(a: &ReadConfig, b: &ReadConfig) -> bool {
    a.reader_style == b.reader_style
        && (a.font_size - b.font_size).abs() < 0.01
        && (a.line_height - b.line_height).abs() < 0.01
        && (a.paragraph_spacing - b.paragraph_spacing).abs() < 0.01
        && (a.letter_spacing - b.letter_spacing).abs() < 0.01
        && a.text_weight == b.text_weight
        && a.indent == b.indent && a.indent_chars == b.indent_chars
        && a.text_justify == b.text_justify && a.hanging_punctuation == b.hanging_punctuation
        && a.punct_compress == b.punct_compress
        && a.underline_mode == b.underline_mode
        && a.underline_body_enabled == b.underline_body_enabled
        && a.underline_title_enabled == b.underline_title_enabled
        && a.compress_empty_lines == b.compress_empty_lines && a.text_darken == b.text_darken
        && a.pad_top() == b.pad_top() && a.pad_bottom() == b.pad_bottom()
        && a.pad_left() == b.pad_left() && a.pad_right() == b.pad_right()
        && a.show_header == b.show_header && a.show_footer == b.show_footer
        && a.show_header_line == b.show_header_line && a.show_footer_line == b.show_footer_line
        && a.header_size() == b.header_size() && a.footer_size() == b.footer_size()
        && a.tip_header_left == b.tip_header_left && a.tip_header_middle == b.tip_header_middle
        && a.tip_header_right == b.tip_header_right
        && a.tip_footer_left == b.tip_footer_left && a.tip_footer_middle == b.tip_footer_middle
        && a.tip_footer_right == b.tip_footer_right
}

impl App {
    pub(super) fn status_bt_w() -> i32 {
        crate::icon::status_bt_width(STATUS_ICON_H as f32, STATUS_ICON_STROKE).round() as i32
    }

    pub(super) fn status_wifi_w() -> i32 {
        crate::icon::status_wifi_width(STATUS_ICON_H as f32, STATUS_ICON_STROKE).round() as i32
    }

    pub(super) fn status_battery_total_w() -> i32 {
        let nub_w = ((STATUS_BATTERY_H as f32) * 0.18).round().max(3.0) as i32;
        STATUS_BATTERY_W + nub_w + 1
    }

    /// 右上角状态区总宽度：时间 + 蓝牙 + WiFi + 电池（含触点）
    /// 时间按固定模板 "88:88" 测量，分钟变化时标题可用宽度与状态区不抖动
    pub(super) fn status_cluster_width(&mut self) -> i32 {
        let (_, tw, _, _) = self.ui_font.measure_ink("88:88", STATUS_TIME_SIZE);
        tw + STATUS_GAP + Self::status_bt_w() + STATUS_GAP + Self::status_wifi_w() + STATUS_GAP + Self::status_battery_total_w()
    }

    /// 蓝牙开关状态：优先读 com.lab126.btfd BTstate（短时缓存，避免每帧 fork），失败回退 rfkill/sysfs
    /// 读后台线程缓存的蓝牙开关状态；首次尚未查询时同步兜底一次。
    pub(super) fn bluetooth_enabled(&mut self) -> bool {
        if let Some(v) = super::settings::cached_bluetooth() { return v; }
        let on = super::settings::query_bluetooth_status();
        super::settings::publish_device_status(None, Some(on));
        on
    }

    /// 电池图标：小圆角轮廓 + 正极触点 + 按电量比例填充（不显示百分比数字）
    pub(super) fn draw_battery_badge(&mut self, canvas: &mut Canvas, x: i32, cy: i32, batt_pct: Option<u32>, batt_charging: bool) {
        let w = STATUS_BATTERY_W; let h = STATUS_BATTERY_H;
        // stroke_round_rect 以路径中心描边：向内收半个线宽，保证外轮廓墨迹高度正好等于 h
        let inset = (STATUS_BATTERY_STROKE * 0.5).round() as i32;
        let bx = x + inset; let bw = w - inset * 2;
        let by = cy - h / 2 + inset; let bh = h - inset * 2;
        let nub_w = ((h as f32) * 0.18).round().max(3.0) as i32;
        let nub_h = ((h as f32) * 0.44).round() as i32;
        canvas.fill_round_rect(x + w + 1, cy - nub_h / 2, nub_w, nub_h, (nub_w / 2).max(1), 0);
        canvas.fill_round_rect(bx, by, bw, bh, STATUS_BATTERY_RADIUS, 255);
        canvas.stroke_round_rect(bx, by, bw, bh, STATUS_BATTERY_RADIUS, STATUS_BATTERY_STROKE, 0);
        if batt_charging {
            // 充电中：电池内部改为闪电标识（不再画电量填充条）
            let cx = (bx + bw / 2) as f32;
            let cyf = cy as f32;
            let pts = [
                (cx + 2.0, cyf - 7.5),
                (cx - 4.0, cyf + 1.0),
                (cx - 0.5, cyf + 1.0),
                (cx - 1.5, cyf + 7.5),
                (cx + 4.0, cyf - 1.0),
                (cx + 0.5, cyf - 1.0),
            ];
            canvas.fill_polygon(&pts, 0);
            return;
        }
        if let Some(p) = batt_pct {
            let bar_inset = (STATUS_BATTERY_STROKE + 2.2).max(3.2);
            let iw = ((bw as f32 - bar_inset * 2.0) * (p.min(100) as f32 / 100.0)).round() as i32;
            let ih = (bh as f32 - bar_inset * 2.0).round() as i32;
            if iw > 0 && ih > 0 {
                let r = ((STATUS_BATTERY_RADIUS as f32) * 0.45).round().max(1.0) as i32;
                let ix = bx + bar_inset.round() as i32;
                let iy = by + bar_inset.round() as i32;
                canvas.fill_round_rect(ix, iy, iw, ih, r, 0);
            }
        }
    }

    pub(super) fn blit_buffer(canvas: &mut Canvas, sx: i32, sy: i32, w: usize, h: usize, buf: &[u8]) {
        Self::blit_buffer_inv(canvas, sx, sy, w, h, buf, false);
    }

    pub(super) fn blit_buffer_inv(canvas: &mut Canvas, sx: i32, sy: i32, w: usize, h: usize, buf: &[u8], invert: bool) {
        if w == 0 || h == 0 { return; }
        // buf 为与主画布同 scale 的临时画布物理像素（尺寸 ceil(w*scale) × ceil(h*scale)）
        let pw = ((w as f32) * canvas.scale).ceil().max(1.0) as usize;
        let ph = ((h as f32) * canvas.scale).ceil().max(1.0) as usize;
        if buf.len() < pw * ph { return; }
        let dx0 = canvas.px(sx as f32).round() as i32;
        let dy0 = canvas.py(sy as f32).round() as i32;
        let cw = canvas.phys_w as i32;
        let ch = canvas.phys_h as i32;
        for row in 0..ph {
            let dy = dy0 + row as i32;
            if dy < 0 || dy >= ch { continue; }
            let x_start = dx0.max(0);
            let x_end = (dx0 + pw as i32).min(cw);
            if x_end <= x_start { continue; }
            let src_x0 = (x_start - dx0) as usize;
            let len = (x_end - x_start) as usize;
            let dst = dy as usize * canvas.phys_w + x_start as usize;
            let src = row * pw + src_x0;
            let dst_slice = &mut canvas.buf[dst..dst + len];
            dst_slice.copy_from_slice(&buf[src..src + len]);
            if invert {
                for v in dst_slice.iter_mut() { *v = 255 - *v; }
            }
        }
    }

    /// 右上角状态簇：时间、蓝牙、WiFi、电量图标（三者墨迹等高 24px，不显示百分比文字）
    /// 结果按 (时间/蓝牙/WiFi/电量/位置) 缓存为小位图，重绘时直接拷贝。
    pub(super) fn draw_status_cluster(&mut self, canvas: &mut Canvas, right_x: i32, cy: i32) {
        let time = system_time_hm();
        let bt = self.bluetooth_enabled();
        let wifi = self.wifi_link_up_cached();
        let (batt_pct, batt_charging) = self.battery_status_cached();
        let key = format!("{}|{}|{}|{:?}|{}|{}|{}", time, bt as u8, wifi as u8, batt_pct, batt_charging as u8, right_x, cy);
        // 注：时间宽度已按 88:88 固定，key 仍包含具体时间以便分钟变化时刷新
        if let Some(sc) = self.status_cache.as_ref() {
            if sc.key == key {
                Self::blit_buffer(canvas, sc.x, sc.y, sc.w, sc.h, &sc.buf);
                return;
            }
        }
        // 时间固定占 "88:88" 的宽度，实际时间左对齐画在模板内
        let (ink_left, tw, mn, mx) = self.ui_font.measure_ink("88:88", STATUS_TIME_SIZE);
        let bt_w = Self::status_bt_w();
        let wifi_w = Self::status_wifi_w();
        let total = tw + STATUS_GAP + bt_w + STATUS_GAP + wifi_w + STATUS_GAP + Self::status_battery_total_w();
        let w = total.max(1) as usize;
        let h = 44usize;
        let cy_local = (h / 2) as i32;
        let mut tmp = Canvas::new_scaled(w, h, canvas.scale);
        let base = cy_local - (mn + mx) / 2;
        let mut x = 0i32;
        self.ui_font.draw_text(&mut tmp, x - ink_left, base - STATUS_TIME_SIZE as i32, &time, STATUS_TIME_SIZE, G_INK2);
        x += tw + STATUS_GAP;
        crate::icon::draw_status_bluetooth(&mut tmp, x as f32, cy_local as f32, STATUS_ICON_H as f32, STATUS_ICON_STROKE, if bt { 0 } else { G_MUTED }, bt);
        x += bt_w + STATUS_GAP;
        crate::icon::draw_status_wifi(&mut tmp, x as f32, cy_local as f32, STATUS_ICON_H as f32, STATUS_ICON_STROKE, if wifi { 0 } else { G_MUTED }, wifi);
        x += wifi_w + STATUS_GAP;
        self.draw_battery_badge(&mut tmp, x, cy_local, batt_pct, batt_charging);
        let sx = right_x - total;
        let sy = cy - cy_local;
        Self::blit_buffer(canvas, sx, sy, w, h, &tmp.buf);
        self.status_cache = Some(StatusCache { key, x: sx, y: sy, w, h, buf: tmp.buf });
    }

    /// 阅读页当前是否在正文界面显示时钟（页眉/页脚「时间」或内置微信读书/KOReader 页眉右上时间）。
    /// 供主循环在分钟跳变时触发一次重绘，避免时间停在翻页那一刻。
    pub(crate) fn reader_clock_visible(&self) -> bool {
        if self.screen != Screen::Reader || self.overlay_open() || self.reader_chrome { return false; }
        let Some(r) = self.reader.as_ref() else { return false; };
        // 固定版式整页图（PDF/固定 EPUB）隐藏页眉页脚
        if let Some(p) = r.pages.get(r.page) {
            let mut it = p.lines.iter().filter(|l| !l.trim().is_empty());
            if let (Some(line), None) = (it.next(), it.next()) {
                if crate::image::parse_marker(line).is_some() { return false; }
            }
        } else {
            return false;
        }
        let c = &self.config;
        let style = c.style();
        let has_time = |a: u8, b: u8, d: u8| matches!(a, 3 | 9) || matches!(b, 3 | 9) || matches!(d, 3 | 9);
        if c.show_header {
            if matches!(style, 2 | 4) { return true; }
            if !matches!(style, 1 | 3 | 6) && has_time(c.tip_header_left, c.tip_header_middle, c.tip_header_right) { return true; }
        }
        if c.show_footer && !matches!(style, 1 | 2 | 3 | 4 | 6)
            && has_time(c.tip_footer_left, c.tip_footer_middle, c.tip_footer_right) { return true; }
        false
    }

    /// 页眉章名高亮：按章号/标题/字号/可用宽度/标题规则签名缓存，避免每帧重新 fit_text 与匹配。
    pub(super) fn title_hl_cached(&mut self, chapter_idx: usize, chapter_title: &str, hsize: u32, title_max: i32) -> (String, Vec<HlSpan>) {
        let mut sig = 0xcbf29ce484222325u64;
        for r in &self.highlight_rules {
            if !r.is_enabled || !r.apply_to_title || r.pattern.trim().is_empty() { continue; }
            for b in r.pattern.bytes().chain(r.style.bytes()).chain(std::iter::once(0)) {
                sig ^= b as u64;
                sig = sig.wrapping_mul(0x100000001b3);
            }
        }
        let key = format!("{}|{}|{}|{}|{:016x}", chapter_idx, hsize, title_max, chapter_title, sig);
        if let Some((k, ct, spans)) = &self.title_hl_cache {
            if *k == key { return (ct.clone(), spans.clone()); }
        }
        let ct = fit_text(&mut self.font, chapter_title, hsize, title_max);
        let spans = if ct.is_empty() {
            Vec::new()
        } else {
            let tranges = crate::highlight::compute_ranges(chapter_title, &self.highlight_rules);
            crate::highlight::title_spans(&ct, &tranges)
        };
        self.title_hl_cache = Some((key, ct.clone(), spans.clone()));
        (ct, spans)
    }

    /// 顶部导航栏右侧书签按钮位置（靠右对齐，不再为状态区让位）
    /// 顶部导航栏最右侧「简繁切换」按钮
    pub(super) fn reader_top_convert_rect(&mut self) -> (i32, i32, i32, i32) {
        let right = sw() - 56;
        (right - 80, (READER_TOP - 72) / 2, 80, 72)
    }

    pub(super) fn reader_top_bookmark_rect(&mut self) -> (i32, i32, i32, i32) {
        let (cx, cy, _, ch) = self.reader_top_convert_rect();
        (cx - 12 - 80, cy, 80, ch)
    }

    /// 顶部导航栏「换源」「离线缓存」按钮位置（位于书签按钮左侧，从右往左排列）
    pub(super) fn reader_top_action_rects(&mut self) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
        let (bx, by, _, bh) = self.reader_top_bookmark_rect();
        let cache_w = 80;
        let switch_w = 80;
        let gap = 12;
        let cache = (bx - gap - cache_w, by, cache_w, bh);
        let sw = (cache.0 - gap - switch_w, by, switch_w, bh);
        (sw, cache)
    }

    /// 切换阅读页顶部导航栏/底部工具栏：浮层显示，不重排、不挤压正文
    pub(super) fn set_reader_chrome(&mut self, on: bool) {
        if self.reader_chrome == on { return; }
        self.reader_chrome = on;
        if !on {
            if let Some(r) = self.reader.as_mut() { r.menu = false; }
            self.layout_panel = false;
            self.bright_toolbar = false;
            self.message.clear();
        }
        self.flash = false;
    }

    pub(super) fn reader_back_to_shelf(&mut self) {
        self.stats_end_session();
        self.save_progress();
        self.report_fnreader_progress(true);
        self.report_bookorbit_progress(true);
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.reader_chrome = false;
        self.screen = Screen::Shelf;
        self.flash = true;
    }

    pub(super) fn reader_tool_action(&mut self, idx: usize) {
        match idx {
            0 => {
                if let Some(r) = self.reader.as_mut() {
                    r.menu = false;
                    let cur = if !r.outline.is_empty() { r.outline.iter().rposition(|e| e.page <= r.chapter).unwrap_or(0) } else { r.chapter };
                    r.toc_page = cur / TOC_ROWS;
                }
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.set_reader_chrome(false);
                self.screen = Screen::Toc;
                self.flash = true;
            }
            1 => {
                // 工具栏「记录」：直接进入阅读记录，返回时回到正文
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.set_reader_chrome(false);
                self.records_page = 0;
                self.records_select = false;
                self.records_selected.clear();
                self.records_back = Screen::Reader;
                self.screen = Screen::Records;
                self.flash = true;
            }
            2 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.bright_toolbar = false;
                self.layout_panel = true;
                self.layout_tab = 0;
                self.layout_picker = None;
                self.message.clear();
                self.flash = false;
            }
            3 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.layout_panel = false;
                self.refresh_frontlight();
                self.bright_toolbar = !self.bright_toolbar;
                self.flash = false;
            }
            _ => {
                let menu = self.reader.as_ref().map(|r| r.menu).unwrap_or(false);
                if let Some(r) = self.reader.as_mut() { r.menu = !menu; }
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.refresh_frontlight();
                self.flash = true;
            }
        }
    }

    /// 底部工具栏按钮命中索引（0 目录 / 1 记录 / 2 排版 / 3 亮度 / 4 更多）
    pub(super) fn reader_toolbar_index(&self, x: i32, y: i32) -> Option<usize> {
        if y >= READER_TOOL_Y() && y < READER_TOOL_Y() + READER_TOOL_H
            && x >= READER_TOOL_X0() && x < READER_TOOL_X0() + READER_TOOL_W * 5
        {
            Some(((x - READER_TOOL_X0()) / READER_TOOL_W) as usize)
        } else {
            None
        }
    }

    /// 底部工具栏命中：5 个工具按钮（目录 / 记录 / 排版 / 亮度 / 更多）
    pub(super) fn reader_toolbar_tap(&mut self, x: i32, y: i32) {
        if let Some(idx) = self.reader_toolbar_index(x, y) {
            self.reader_tool_action(idx);
        }
    }

    /// 顶部导航栏命中：返回 / 换源 / 离线缓存 / 书签切换；顶部区域内的事件一律消费
    pub(super) fn reader_top_bar_tap(&mut self, x: i32, y: i32) -> bool {
        if y >= READER_TOP { return false; }
        if x >= 28 && x < 28 + 108 && y >= 6 && y < 90 {
            self.reader_back_to_shelf();
            return true;
        }
        let (cv_x, cv_y, cv_w, cv_h) = self.reader_top_convert_rect();
        if x >= cv_x && x < cv_x + cv_w && y >= cv_y && y < cv_y + cv_h {
            self.config.chinese_convert = !self.config.chinese_convert;
            self.store.save_config(&self.config);
            if self.reader.is_some() { self.layout_keep_offset(None); }
            self.message.clear();
            self.flash = false;
            return true;
        }
        let (sw, cache) = self.reader_top_action_rects();
        if x >= sw.0 && x < sw.0 + sw.2 && y >= sw.1 && y < sw.1 + sw.3 {
            self.reader_switch_source();
            return true;
        }
        if x >= cache.0 && x < cache.0 + cache.2 && y >= cache.1 && y < cache.1 + cache.3 {
            self.open_cache_screen();
            return true;
        }
        let (bx, by, bw, bh) = self.reader_top_bookmark_rect();
        if x >= bx && x < bx + bw && y >= by && y < by + bh {
            self.toggle_bookmark();
        }
        true
    }

    pub(super) fn reader_switch_source(&mut self) {
        let book_id = match &self.reader { Some(r) => r.book_id.clone(), None => return };
        let online = self.books.iter().find(|b| b.id == book_id).map(|b| b.is_online).unwrap_or(false);
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        if online {
            self.open_detail_for_book(&book_id, Screen::Reader);
        } else {
            self.message = "本地书籍无需换源".to_string();
        }
        self.flash = true;
    }

    /// 点击左右翻页热区：PDF 可关闭两侧翻页或按「翻页方向」反转左右含义。
    /// 现代码改由九宫格点击区域分发，保留供 PDF 两侧翻页语义兼容使用。
    #[allow(dead_code)]
    fn reader_side_turn(&mut self, left: bool) {
        if self.reader_book_is_pdf() {
            if !self.pdf_cfg.tap_sides { return; }
            let go_next = if self.pdf_cfg.turn_reverse { left } else { !left };
            if go_next { self.next_page(); } else { self.prev_page(); }
        } else if left {
            self.prev_page();
        } else {
            self.next_page();
        }
    }

    /// PDF 重排页内超链接（TOC 页/引用链接）：按 PDF 链接注释所在文本行标签命中，跳转目标页或提示外链。
    pub(super) fn tap_pdf_reflow_link(&mut self, x: i32, y: i32) -> bool {
        let _ = x;
        if self.reader_book_is_pdf() { return false; }
        let (book_id, chapter, page, page_cnt, lines, justifies) = match self.reader.as_ref() {
            Some(r) => {
                let Some(p) = r.pages.get(r.page) else { return false };
                (r.book_id.clone(), r.chapter, r.page, r.pages.len(), p.lines.clone(), p.justify.clone())
            }
            None => return false,
        };
        let is_pdf_reflow = self.books.iter().find(|b| b.id == book_id)
            .map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf") && self.pdf_cfg.reflow)
            .unwrap_or(false);
        if !is_pdf_reflow || lines.is_empty() { return false; }
        let links_map = self.store.load_pdf_reflow_links(&book_id);
        let Some(ch_links) = links_map.get(&chapter) else { return false };
        if ch_links.is_empty() { return false; }
        let (_, _line_h, _top, _) = reader_metrics(&self.config, false);
        let (_, tops) = reader_page_layout(&self.config, page, &lines, &justifies, page + 1 < page_cnt);
        if tops.is_empty() { return false; }
        let mut li = 0usize;
        for i in 0..tops.len() { if y >= tops[i] { li = i; } }
        let Some(line) = lines.get(li) else { return false };
        if image::parse_marker(line).is_some() { return false; }
        let norm = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
        let tapped = norm(line);
        if tapped.is_empty() { return false; }
        let tapped_n = tapped.chars().count();
        let mut best: Option<&crate::storage::PdfReflowLink> = None;
        for l in ch_links {
            let lab = norm(&l.text);
            if lab.is_empty() { continue; }
            if lab == tapped { best = Some(l); break; }
            if best.is_none() && tapped_n >= 2 && lab.chars().count() >= 2 && (lab.contains(&tapped) || tapped.contains(&lab)) {
                best = Some(l);
            }
        }
        let Some(link) = best else { return false };
        let link = link.clone();
        match link.kind.as_str() {
            "p" => {
                let total = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
                if total == 0 { return true; }
                let target = link.page.min(total.saturating_sub(1));
                if target != chapter {
                    self.ensure_chapter(target, ChapterLoad::Pages { page: 0 });
                    self.flash = true;
                }
                true
            }
            "u" => {
                self.message = format!("暂不支持打开链接：{}", link.url.chars().take(40).collect::<String>());
                self.flash = true;
                true
            }
            _ => false,
        }
    }

    /// 点击当前图文混排页/整页位图页内的超链接：命中则跳转到目标章节、页或锚点并返回 true。
    pub(super) fn tap_doc_link(&mut self, x: i32, y: i32) -> bool {
        if self.reader_book_is_pdf() { return false; }
        let Some(r) = self.reader.as_ref() else { return false };
        let (book_id, chapter, page) = (r.book_id.clone(), r.chapter, r.page);
        if !self.doc_meta.as_ref().map(|(id, _)| *id == book_id).unwrap_or(false) { return false; }
        let Some(p) = r.pages.get(page) else { return false };
        let Some(mi) = p.lines.iter().find_map(|l| image::parse_marker(l)) else { return false };
        let (pw, ph) = (mi.w as f32, mi.h as f32);
        if pw <= 0.0 || ph <= 0.0 { return false; }
        let (swf, shf) = (sw() as f32, sh() as f32);
        let scale = (swf / pw).min(shf / ph);
        if scale <= 0.0 { return false; }
        let ox = (swf - pw * scale) * 0.5;
        let oy = (shf - ph * scale) * 0.5;
        let px = (x as f32 - ox) / scale;
        let py = (y as f32 - oy) / scale;
        let (all, anchors) = self.store.load_reflow_chapter_links(&book_id, chapter);
        let Some(links) = all.get(page) else { return false };
        let tol = 8.0f32;
        let mut hit: Option<(f32, usize)> = None;
        for (i, l) in links.iter().enumerate() {
            if px >= l.x - tol && px <= l.x + l.w + tol && py >= l.y - tol && py <= l.y + l.h + tol {
                let area = l.w.max(1.0) * l.h.max(1.0);
                if hit.map(|(a, _)| area < a).unwrap_or(true) { hit = Some((area, i)); }
            }
        }
        let Some((_, idx)) = hit else { return false };
        let link = links[idx].clone();
        match link.kind.as_str() {
            "p" => {
                self.ensure_chapter(chapter, ChapterLoad::Pages { page: link.target });
                self.flash = true;
            }
            "a" => {
                if let Some(&pg) = anchors.get(&link.anchor) {
                    self.ensure_chapter(chapter, ChapterLoad::Pages { page: pg });
                    self.flash = true;
                }
            }
            "c" => {
                let mut pg = 0usize;
                if !link.anchor.is_empty() {
                    let (_l, anc) = self.store.load_reflow_chapter_links(&book_id, link.target);
                    if let Some(&v) = anc.get(&link.anchor) { pg = v; }
                }
                self.ensure_chapter(link.target, ChapterLoad::Pages { page: pg });
                self.flash = true;
            }
            "u" => {
                self.message = format!("暂不支持打开链接：{}", link.uri.chars().take(40).collect::<String>());
                self.flash = true;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn tap_reader(&mut self, x: i32, y: i32) {
        // 1. 排版面板展开时：隐藏工具栏，仅处理居中面板；点面板外关闭
        if self.layout_panel {
            if x < LP_X() || x >= LP_X() + LP_W || y < LP_Y() || y >= LP_Y() + LP_H {
                self.layout_panel = false;
                self.layout_picker = None;
                self.font_picker = false;
                self.flash = true;
                return;
            }
            self.tap_layout_panel(x, y);
            return;
        }
        if self.sim_panel {
            if self.reader_top_bar_tap(x, y) { return; }
            self.tap_sim_panel(x, y);
            return;
        }
        if self.note_detail.is_some() { self.tap_note_detail(x, y); return; }
        if self.dict_panel.is_some() { self.tap_dict_panel(x, y); return; }
        if self.note_editor.is_some() { self.tap_note_editor(x, y); return; }
        if self.sel.is_some() { self.tap_selection_toolbar(x, y); return; }
        let menu = self.reader.as_ref().map(|r| r.menu).unwrap_or(false);
        if menu {
            if self.reader_top_bar_tap(x, y) { return; }
            let ((px, py, pw, ph), _, _) = self.more_popup_layout();
            if x >= px && x < px + pw && y >= py && y < py + ph {
                self.tap_reader_more_popup(x, y);
                return;
            }
            // 点击弹层外：菜单与工具栏一起收起；落到工具栏内则继续响应对应按钮
            if let Some(r) = self.reader.as_mut() { r.menu = false; }
            self.message.clear();
            self.flash = false;
            if y >= READER_BAR_Y() {
                match self.reader_toolbar_index(x, y) {
                    Some(4) => {} // 再次点「更多」只收起菜单，保留工具栏
                    Some(idx) => self.reader_tool_action(idx),
                    None => {}
                }
            } else {
                self.set_reader_chrome(false);
            }
            return;
        }
        if self.bright_toolbar {
            if self.reader_top_bar_tap(x, y) { return; }
            if y >= BR_PANEL_TOP() && y < READER_BAR_Y() {
                let in_row1 = y >= BR_ROW1_Y() && y < BR_ROW1_Y() + BR_ROW_H;
                let in_row2 = y >= BR_ROW2_Y() && y < BR_ROW2_Y() + BR_ROW_H;
                if in_row1 {
                    if x >= BR_QUICK_X() && x < BR_QUICK_X() + BR_QUICK_W { self.toggle_brightness_quick(); return; }
                    if x >= BR_MINUS_X() && x < BR_MINUS_X() + BR_STEP_W { self.adjust_brightness(-1); return; }
                    if x >= BR_PLUS_X() && x < BR_PLUS_X() + BR_STEP_W { self.adjust_brightness(1); return; }
                } else if in_row2 {
                    if x >= BR_QUICK_X() && x < BR_QUICK_X() + BR_QUICK_W { self.toggle_amber_quick(); return; }
                    if x >= BR_MINUS_X() && x < BR_MINUS_X() + BR_STEP_W { self.adjust_amber(-1); return; }
                    if x >= BR_PLUS_X() && x < BR_PLUS_X() + BR_STEP_W { self.adjust_amber(1); return; }
                }
                return;
            }
            self.bright_toolbar = false;
            // 点击弹出面板外：与工具栏一起收起；落到工具栏内则继续响应对应按钮
            if y >= READER_BAR_Y() {
                self.flash = false;
                match self.reader_toolbar_index(x, y) {
                    Some(3) => {} // 再次点「亮度」收起面板，保留工具栏
                    Some(idx) => self.reader_tool_action(idx),
                    None => {}
                }
            } else {
                self.set_reader_chrome(false);
            }
            return;
        }
        // 1.5 点中已有标记（反白/下划线）时打开样式面板，可改样式或清除
        if self.tap_note_open(x, y) { return; }
        // 2. 沉浸阅读：未显示导航/工具栏时，按点击区域配置执行动作
        if !self.reader_chrome {
            if self.config.show_header && y < reader_header_h(&self.config) { return; }
            if self.config.show_footer && y >= sh() - reader_footer_h(&self.config) { return; }
            if self.tap_pdf_reflow_link(x, y) { return; }
            if self.tap_doc_link(x, y) { return; }
            self.reader_click_tap(x, y);
            return;
        }
        // 3. 显示导航/工具栏时：顶部返回/书签，底部 5 个工具
        if self.reader_top_bar_tap(x, y) { return; }
        if y >= READER_BAR_Y() {
            self.reader_toolbar_tap(x, y);
            return;
        }
        // 4. 正文区域：先判页内超链接，再按九宫格点击区域配置执行动作
        if self.tap_pdf_reflow_link(x, y) { return; }
        if self.tap_doc_link(x, y) { return; }
        self.reader_click_tap(x, y);
    }

    pub(super) fn tap_layout_panel(&mut self, x: i32, y: i32) {
        if self.reader_book_is_pdf() {
            self.tap_pdf_layout_panel(x, y);
            return;
        }
        if x < LP_X() || x >= LP_X() + LP_W || y < LP_Y() || y >= LP_Y() + LP_H {
            self.layout_panel = false;
            self.layout_picker = None;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        // 下拉选择器展开时优先处理：点选项应用并关闭，点其他位置仅关闭
        if let Some(p) = self.layout_picker.clone() {
            let (px, py, pw, ph, row_h, cols, col_w, pad) = self.layout_picker_geom(&p);
            if x >= px && x < px + pw && y >= py && y < py + ph {
                let c = ((x - px - pad) / col_w).max(0);
                let r = ((y - py - pad) / row_h).max(0);
                let idx = (r * cols + c) as usize;
                if idx < p.options.len() {
                    self.layout_picker = None;
                    self.apply_layout_picker(p.kind, idx);
                    return;
                }
            }
            self.layout_picker = None;
            self.flash = false;
            return;
        }
        if x >= LP_DONE_X() && x < LP_DONE_X() + LP_DONE_W && y >= LP_DONE_Y() && y < LP_DONE_Y() + LP_DONE_H {
            self.layout_panel = false;
            self.layout_picker = None;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        if x >= LP_RESET_X() && x < LP_RESET_X() + LP_RESET_W && y >= LP_RESET_Y() && y < LP_RESET_Y() + LP_RESET_H {
            self.reset_layout_defaults();
            return;
        }
        // 页签切换
        if y >= LP_TAB_Y() && y < LP_TAB_Y() + LP_TAB_H {
            for i in 0..5i32 {
                let bx = LP_X() + LP_PAD + i * LP_TAB_STEP;
                if x >= bx && x < bx + LP_TAB_W {
                    self.layout_tab = i as u8;
                    self.layout_picker = None;
                    self.message.clear();
                    self.flash = false;
                    return;
                }
            }
        }
        let ct = LP_CONTENT_Y();
        let locked = self.config.style() != 0;
        match self.layout_tab {
            0 => {
                for i in 0..9usize {
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let bx = LP_X() + LP_PAD + col * LP_COL_STEP;
                    let by = LP_CARD_Y() + row * LP_ROW_STEP;
                    if x >= bx && x < bx + LP_CARD_W && y >= by && y < by + LP_CARD_H {
                        if locked && i != 0 { return; }
                        if y >= by + 56 && y < by + 108 {
                            if x >= bx + 12 && x < bx + 12 + 54 {
                                self.adjust_layout_param(i as i32, -1);
                            } else if x >= bx + LP_CARD_W - 12 - 54 && x < bx + LP_CARD_W - 12 {
                                self.adjust_layout_param(i as i32, 1);
                            }
                        }
                        return;
                    }
                }
                let x0 = LP_X() + LP_PAD;
                if y >= LP_CHIP1_Y() && y < LP_CHIP1_Y() + LP_CHIP_H {
                    for i in 0..4i32 {
                        let bx = x0 + i * LP_CHIP1_STEP;
                        if x >= bx && x < bx + LP_CHIP1_W {
                            if locked && i <= 2 { return; }
                            match i {
                                0 => self.open_font_picker(),
                                1 => {
                                    let opts: Vec<String> = ["关", "1 字", "2 字", "3 字", "4 字"].iter().map(|s| s.to_string()).collect();
                                    let cur = self.config.effective_indent_chars();
                                    self.open_layout_picker(0, opts, cur, bx, LP_CHIP1_Y(), LP_CHIP1_W, LP_CHIP_H);
                                }
                                2 => {
                                    let opts: Vec<String> = LP_PUNCT_MODES.iter().map(|s| s.to_string()).collect();
                                    let cur = self.config.punct_mode() as usize;
                                    self.open_layout_picker(1, opts, cur, bx, LP_CHIP1_Y(), LP_CHIP1_W, LP_CHIP_H);
                                }
                                3 => {
                                    let opts: Vec<String> = LP_ORIENT_MODES.iter().map(|s| s.to_string()).collect();
                                    let cur = self.config.screen_orientation.min(2) as usize;
                                    self.open_layout_picker(2, opts, cur, bx, LP_CHIP1_Y(), LP_CHIP1_W, LP_CHIP_H);
                                }
                                _ => {}
                            }
                            return;
                        }
                    }
                }
                if y >= LP_CHIP2_Y() && y < LP_CHIP2_Y() + LP_CHIP_H {
                    for i in 0..4i32 {
                        let bx = x0 + i * LP_CHIP2_STEP;
                        if x >= bx && x < bx + LP_CHIP2_W {
                            if locked && (i == 1 || i == 2) { return; }
                            match i {
                                0 => {
                                    let opts: Vec<String> = LP_LANDSCAPE_MODES.iter().map(|s| s.to_string()).collect();
                                    let cur = self.config.landscape_page_mode.min(1) as usize;
                                    self.open_layout_picker(3, opts, cur, bx, LP_CHIP2_Y(), LP_CHIP2_W, LP_CHIP_H);
                                }
                                1 => {
                                    let opts: Vec<String> = ["关", "开"].iter().map(|s| s.to_string()).collect();
                                    let cur = if self.config.hanging_punctuation { 1 } else { 0 };
                                    self.open_layout_picker(13, opts, cur, bx, LP_CHIP2_Y(), LP_CHIP2_W, LP_CHIP_H);
                                }
                                2 => {
                                    let opts: Vec<String> = LP_DARKEN_MODES.iter().map(|s| s.to_string()).collect();
                                    let cur = self.config.text_darken.min(2) as usize;
                                    self.open_layout_picker(4, opts, cur, bx, LP_CHIP2_Y(), LP_CHIP2_W, LP_CHIP_H);
                                }
                                3 => {
                                    let opts: Vec<String> = ["关", "开"].iter().map(|s| s.to_string()).collect();
                                    let cur = if self.config.page_anim && !self.config.dark_mode { 1 } else { 0 };
                                    self.open_layout_picker(14, opts, cur, bx, LP_CHIP2_Y(), LP_CHIP2_W, LP_CHIP_H);
                                }
                                _ => {}
                            }
                            return;
                        }
                    }
                }
            }
            1 => {
                // 标题位置分段
                if y >= ct && y < ct + 64 && x >= LP_X() + LP_PAD && x < LP_X() + LP_PAD + LP_W - LP_PAD * 2 {
                    let (_, tplw, _, _) = self.ui_measure_ink("标题位置", FS_META);
                    let tplx = LP_X() + LP_PAD + 14;
                    let opt_x0 = tplx + tplw + 12;
                    let opt_w = ((LP_W - LP_PAD * 2) - 12 - (opt_x0 - (LP_X() + LP_PAD)) - 20) / 3;
                    for i in 0..3i32 {
                        let ox = opt_x0 + i * (opt_w + 10);
                        if x >= ox && x < ox + opt_w {
                            self.config.title_mode = i as u8;
                            self.layout_after_change(true);
                            return;
                        }
                    }
                }
                let cards = [(LP_X() + LP_PAD, ct + 84, 0u8), (LP_X() + LP_PAD + 558, ct + 84, 1u8), (LP_X() + LP_PAD, ct + 234, 2u8), (LP_X() + LP_PAD + 558, ct + 234, 3u8)];
                for (bx, by, kind) in cards {
                    if x >= bx && x < bx + 538 && y >= by && y < by + 142 {
                        if y >= by + 66 && y < by + 122 {
                            if x >= bx + 12 && x < bx + 68 { self.adjust_layout_extra(kind, -1); }
                            else if x >= bx + 538 - 68 && x < bx + 538 - 12 { self.adjust_layout_extra(kind, 1); }
                        }
                        return;
                    }
                }
                if y >= ct + 384 && y < ct + 456 {
                    for i in 0..3i32 {
                        let bx = LP_X() + LP_PAD + i * 370;
                        if x >= bx && x < bx + 354 {
                            match i {
                                0 => {
                                    let opts: Vec<String> = LP_TITLE_WEIGHTS.iter().map(|s| s.to_string()).collect();
                                    let cur = match self.config.title_weight() { -1 => 0, 1 => 1, _ => 2 };
                                    self.open_layout_picker(5, opts, cur, bx, ct + 384, 354, 72);
                                }
                                1 => { self.config.title_underline = !self.config.title_underline; self.layout_after_change(true); }
                                2 => {
                                    let opts: Vec<String> = ["跟随正文", "黑体", "宋体", "文楷"].iter().map(|s| s.to_string()).collect();
                                    let cur = match self.config.title_font.as_str() { "黑体" => 1, "宋体" => 2, "文楷" => 3, _ => 0 };
                                    self.open_layout_picker(6, opts, cur, bx, ct + 384, 354, 72);
                                }
                                _ => {}
                            }
                            return;
                        }
                    }
                }
            }
            2 => {
                if locked { return; }
                if y >= ct && y < ct + 72 {
                    if x >= LP_X() + LP_PAD && x < LP_X() + LP_PAD + 538 {
                        self.config.underline_body_enabled = !self.config.underline_body_enabled;
                        self.layout_after_change(true);
                        return;
                    }
                    if x >= LP_X() + LP_PAD + 558 && x < LP_X() + LP_PAD + 558 + 538 {
                        self.config.underline_title_enabled = !self.config.underline_title_enabled;
                        self.layout_after_change(true);
                        return;
                    }
                }
                for i in 0..6usize {
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let bx = LP_X() + LP_PAD + col * LP_COL_STEP;
                    let by = ct + 100 + row * 118;
                    if x >= bx && x < bx + 352 && y >= by && y < by + 104 {
                        let mode = (i + 1) as u8;
                        self.config.underline_mode = if self.config.underline_mode() == mode { 0 } else { mode };
                        self.layout_after_change(true);
                        return;
                    }
                }
                let cards = [(LP_X() + LP_PAD, 4u8), (LP_X() + LP_PAD + 558, 5u8)];
                for (bx, kind) in cards {
                    let by = ct + 330;
                    if x >= bx && x < bx + 538 && y >= by && y < by + 142 {
                        if y >= by + 66 && y < by + 122 {
                            if x >= bx + 12 && x < bx + 68 { self.adjust_layout_extra(kind, -1); }
                            else if x >= bx + 538 - 68 && x < bx + 538 - 12 { self.adjust_layout_extra(kind, 1); }
                        }
                        return;
                    }
                }
            }
            3 => {
                let cards = [(LP_X() + LP_PAD, 6u8), (LP_X() + LP_PAD + 558, 7u8)];
                for (bx, kind) in cards {
                    if x >= bx && x < bx + 538 && y >= ct && y < ct + 142 {
                        if y >= ct + 66 && y < ct + 122 {
                            if x >= bx + 12 && x < bx + 68 { self.adjust_layout_extra(kind, -1); }
                            else if x >= bx + 538 - 68 && x < bx + 538 - 12 { self.adjust_layout_extra(kind, 1); }
                        }
                        return;
                    }
                }
                if y >= ct + 154 && y < ct + 226 {
                    for i in 0..4i32 {
                        let bx = LP_X() + LP_PAD + i * 277;
                        if x >= bx && x < bx + 263 {
                            if locked && i >= 2 { return; }
                            let (kind, on) = match i {
                                0 => (15u8, self.config.show_header),
                                1 => (16, self.config.show_footer),
                                2 => (17, self.config.show_header_line),
                                3 => (18, self.config.show_footer_line),
                                _ => (15, false),
                            };
                            let opts: Vec<String> = ["关", "开"].iter().map(|s| s.to_string()).collect();
                            self.open_layout_picker(kind, opts, if on { 1 } else { 0 }, bx, ct + 154, 263, 72);
                            return;
                        }
                    }
                }
                for (row_y, base) in [(ct + 250, 0u8), (ct + 346, 3u8)] {
                    if y >= row_y && y < row_y + 72 {
                        for i in 0..3i32 {
                            let bx = LP_X() + LP_PAD + i * 370;
                            if x >= bx && x < bx + 354 {
                                if locked { return; }
                                let idx = base + i as u8;
                                let cur = match idx {
                                    0 => self.config.tip_header_left,
                                    1 => self.config.tip_header_middle,
                                    2 => self.config.tip_header_right,
                                    3 => self.config.tip_footer_left,
                                    4 => self.config.tip_footer_middle,
                                    _ => self.config.tip_footer_right,
                                };
                                let opts: Vec<String> = LP_TIP_NAMES.iter().map(|s| s.to_string()).collect();
                                self.open_layout_picker(7 + idx, opts, cur.min(9) as usize, bx, row_y, 354, 72);
                                return;
                            }
                        }
                    }
                }
            }
            _ => {
                let x0 = LP_X() + LP_PAD;
                let pitch_x = LP_TPL_W + LP_TPL_GAP;
                let (lb_b, card_h, row_step, del_w) = self.layout_tpl_metrics();
                let lb_m = self.ui_line_box(FS_META).height;
                // 内置阅读风格样张（3 列 × 2 行）
                let style_y = ct + lb_b + 8;
                if y >= style_y && y < style_y + 2 * row_step && x >= x0 {
                    let rel_x = x - x0;
                    let col = (rel_x / pitch_x) as usize;
                    let row = ((y - style_y) / row_step) as usize;
                    if col < LP_TPL_COLS as usize && rel_x % pitch_x <= LP_TPL_W && (y - style_y) % row_step <= card_h {
                        let idx = row * LP_TPL_COLS as usize + col;
                        if idx < READER_STYLE_PRESETS.len() {
                            self.layout_apply_style_preset(idx);
                            return;
                        }
                    }
                }
                // 我的模板（3 列 × 2 行，最多 LP_MAX_TEMPLATES 个）
                let my_y = style_y + 2 * row_step + LP_TPL_GAP_SECTION;
                let base_y = my_y + lb_b + 8;
                if y >= base_y && y < base_y + 2 * row_step && x >= x0 {
                    let rel_x = x - x0;
                    let col = (rel_x / pitch_x) as usize;
                    let row = ((y - base_y) / row_step) as usize;
                    if col >= LP_TPL_COLS as usize || rel_x % pitch_x > LP_TPL_W || (y - base_y) % row_step > card_h {
                        return;
                    }
                    let i = row * LP_TPL_COLS as usize + col;
                    let bx = x0 + col as i32 * pitch_x;
                    let by = base_y + row as i32 * row_step;
                    if i < self.config.layout_templates.len() {
                        let del_h = (lb_m + 16).max(40);
                        let dx = bx + LP_TPL_W - 10 - del_w;
                        let dy = by + (card_h - del_h) / 2;
                        if x >= dx && x < dx + del_w && y >= dy && y < dy + del_h {
                            self.layout_delete_template(i);
                        } else {
                            self.layout_apply_template(i);
                        }
                    } else if i == self.config.layout_templates.len() && i < LP_MAX_TEMPLATES {
                        self.layout_save_template(i);
                    }
                    return;
                }
            }
        }
    }

    fn open_layout_picker(&mut self, kind: u8, options: Vec<String>, current: usize, ax: i32, ay: i32, aw: i32, ah: i32) {
        self.layout_picker = Some(LayoutPicker { kind, options, current, ax, ay, aw, ah });
        self.flash = false;
    }

    fn apply_layout_picker(&mut self, kind: u8, idx: usize) {
        match kind {
            0 => {
                self.leave_reader_style();
                self.config.indent = idx > 0;
                if idx > 0 { self.config.indent_chars = idx as u8; }
                self.layout_after_change(true);
            }
            1 => { self.leave_reader_style(); self.config.punct_compress = idx as u8; self.layout_after_change(true); }
            2 => {
                self.config.screen_orientation = idx as u8;
                // 先同步全局朝向，后续重排与缓存键才能按新画布尺寸计算，避免横竖屏互切后沿用旧方向分页
                crate::fb::set_orientation(idx as u8);
                self.layout_after_change(true);
            }
            3 => { self.config.landscape_page_mode = idx as u8; self.layout_after_change(true); }
            4 => { self.config.text_darken = idx as u8; self.layout_after_change(false); }
            5 => {
                self.config.title_weight = match idx { 0 => -1, 1 => 1, _ => 0 };
                self.layout_after_change(true);
            }
            6 => {
                self.config.title_font = match idx { 1 => "黑体", 2 => "宋体", 3 => "文楷", _ => "" }.to_string();
                self.layout_after_change(true);
            }
            7 => { self.config.tip_header_left = idx as u8; self.layout_after_change(true); }
            8 => { self.config.tip_header_middle = idx as u8; self.layout_after_change(true); }
            9 => { self.config.tip_header_right = idx as u8; self.layout_after_change(true); }
            10 => { self.config.tip_footer_left = idx as u8; self.layout_after_change(true); }
            11 => { self.config.tip_footer_middle = idx as u8; self.layout_after_change(true); }
            12 => { self.config.tip_footer_right = idx as u8; self.layout_after_change(true); }
            13 => { self.leave_reader_style(); self.config.hanging_punctuation = idx == 1; self.layout_after_change(true); }
            14 => {
                if idx == 1 && self.config.dark_mode {
                    self.message = "夜间模式下翻页动画已关闭".to_string();
                    self.flash = false;
                } else {
                    self.config.page_anim = idx == 1;
                    self.layout_after_change(false);
                }
            }
            15 => { self.config.show_header = idx == 1; self.layout_after_change(true); }
            16 => { self.config.show_footer = idx == 1; self.layout_after_change(true); }
            17 => { self.config.show_header_line = idx == 1; self.layout_after_change(true); }
            18 => { self.config.show_footer_line = idx == 1; self.layout_after_change(true); }
            _ => {}
        }
    }

    /// 内置风格仅允许调节字号：改动其它排版项时退回自定义
    fn leave_reader_style(&mut self) {
        if self.config.style() != 0 { self.config.reader_style = 0; }
    }

    pub(super) fn layout_after_change(&mut self, reflow: bool) {
        self.store.save_config(&self.config);
        if reflow && self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn adjust_layout_param(&mut self, idx: i32, delta: i32) {
        {
            let c = &mut self.config;
            if idx != 0 { c.reader_style = 0; }
            match idx {
                0 => c.font_size = (c.font_size + 2.0 * delta as f32).clamp(20.0, 80.0),
                1 => {
                    let v = ((c.line_height + 0.1 * delta as f32) * 100.0).round() / 100.0;
                    c.line_height = v.clamp(1.1, 2.4);
                }
                2 => {
                    let v = ((c.paragraph_spacing + 0.2 * delta as f32) * 10.0).round() / 10.0;
                    c.paragraph_spacing = v.clamp(0.0, 1.5);
                }
                3 => c.margin_top = c.pad_top().saturating_add_signed(8 * delta).clamp(8, 160),
                4 => c.margin_bottom = c.pad_bottom().saturating_add_signed(8 * delta).clamp(8, 160),
                5 => c.text_weight = (c.text_weight + delta * 20).clamp(0, 300),
                6 => c.margin_left = c.pad_left().saturating_add_signed(8 * delta).clamp(16, 180),
                7 => c.margin_right = c.pad_right().saturating_add_signed(8 * delta).clamp(16, 180),
                8 => {
                    let v = ((c.letter_spacing + 0.05 * delta as f32) * 100.0).round() / 100.0;
                    c.letter_spacing = v.clamp(-0.05, 0.30);
                }
                _ => {}
            }
        }
        self.store.save_config(&self.config);
        let needs_reflow = matches!(idx, 0 | 1 | 2 | 3 | 4 | 6 | 7 | 8);
        if needs_reflow && self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn adjust_layout_extra(&mut self, kind: u8, delta: i32) {
        {
            let c = &mut self.config;
            if (4..=5).contains(&kind) { c.reader_style = 0; }
            match kind {
                0 => {
                    let cur = if c.title_size == 0 { c.font_size.round() as i32 } else { c.title_size as i32 };
                    let nv = (cur + delta * 2).clamp(20, 72);
                    c.title_size = nv as u32;
                }
                1 => {
                    let v = ((c.title_line_spacing + 0.1 * delta as f32) * 100.0).round() / 100.0;
                    c.title_line_spacing = v.clamp(0.0, 2.4);
                }
                2 => c.title_top_spacing = c.title_top_spacing.saturating_add_signed(8 * delta).min(100),
                3 => c.title_bottom_spacing = c.title_bottom_spacing.saturating_add_signed(8 * delta).min(100),
                4 => {
                    let v = ((c.underline_distance + 0.5 * delta as f32) * 10.0).round() / 10.0;
                    c.underline_distance = v.clamp(0.0, 8.0);
                }
                5 => {
                    let v = ((c.underline_width + 0.5 * delta as f32) * 10.0).round() / 10.0;
                    c.underline_width = v.clamp(0.5, 4.0);
                }
                6 => c.header_font_size = (c.header_size() as i32 + delta * 2).clamp(20, 40) as u32,
                7 => c.footer_font_size = (c.footer_size() as i32 + delta * 2).clamp(16, 40) as u32,
                _ => {}
            }
        }
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn cycle_layout_option(&mut self, idx: i32) {
        if idx != 0 { self.leave_reader_style(); }
        match idx {
            0 => { self.open_font_picker(); return; }
            1 => {
                if !self.config.indent {
                    self.config.indent = true;
                    self.config.indent_chars = 1;
                } else if self.config.indent_chars < 2 {
                    self.config.indent_chars = 2;
                } else {
                    self.config.indent = false;
                }
            }
            2 => self.config.punct_compress = (self.config.punct_compress + 1) % 5,
            _ => return,
        }
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.flash = false;
    }

    pub(super) fn layout_save_template(&mut self, slot: usize) {
        let c = &self.config;
        let t = LayoutTemplate {
            font_size: c.font_size, line_height: c.line_height, paragraph_spacing: c.paragraph_spacing,
            text_weight: c.text_weight, letter_spacing: c.letter_spacing,
            margin_top: c.pad_top(), margin_bottom: c.pad_bottom(), margin_left: c.pad_left(), margin_right: c.pad_right(),
            font_path: c.font_path.clone(), font_family: c.font_family, indent: c.indent, indent_chars: c.indent_chars,
            text_justify: c.text_justify, chinese_convert: c.chinese_convert, punct_compress: c.punct_compress,
            hanging_punctuation: c.hanging_punctuation, underline_mode: c.underline_mode,
            underline_width: c.underline_width, underline_distance: c.underline_distance,
            underline_body_enabled: c.underline_body_enabled, underline_title_enabled: c.underline_title_enabled,
            title_mode: c.title_mode, title_size: c.title_size, title_line_spacing: c.title_line_spacing,
            title_top_spacing: c.title_top_spacing, title_bottom_spacing: c.title_bottom_spacing,
            title_weight: c.title_weight, title_font: c.title_font.clone(), title_underline: c.title_underline,
            compress_empty_lines: c.compress_empty_lines,
            text_darken: c.text_darken,
            tips: Some(c.template_tips()),
        };
        let mut v = self.config.layout_templates.clone();
        if slot < v.len() {
            v[slot] = t;
        } else if v.len() < LP_MAX_TEMPLATES {
            v.push(t);
        } else if slot < LP_MAX_TEMPLATES {
            v[slot] = t;
        }
        self.config.layout_templates = v;
        self.layout_after_change(false);
    }

    pub(super) fn layout_delete_template(&mut self, slot: usize) {
        let mut v = self.config.layout_templates.clone();
        if slot >= v.len() { return; }
        v.remove(slot);
        self.config.layout_templates = v;
        self.layout_after_change(false);
    }

    pub(super) fn layout_apply_template(&mut self, slot: usize) {
        let t = match self.config.layout_templates.get(slot).cloned() { Some(t) => t, None => return };
        self.with_busy("正在应用排版模板", "正在加载字体并重新分页，请稍候…", |me| {
            let fp = {
                let c = &mut me.config;
                c.font_size = t.font_size; c.line_height = t.line_height; c.paragraph_spacing = t.paragraph_spacing;
                c.text_weight = t.text_weight; c.letter_spacing = t.letter_spacing;
                c.margin_top = t.margin_top; c.margin_bottom = t.margin_bottom; c.margin_left = t.margin_left; c.margin_right = t.margin_right;
                c.font_path = t.font_path.clone(); c.font_family = t.font_family; c.indent = t.indent; c.indent_chars = t.indent_chars;
                c.text_justify = t.text_justify; c.chinese_convert = t.chinese_convert; c.punct_compress = t.punct_compress;
                c.hanging_punctuation = t.hanging_punctuation; c.underline_mode = t.underline_mode;
                c.underline_width = t.underline_width; c.underline_distance = t.underline_distance;
                c.underline_body_enabled = t.underline_body_enabled; c.underline_title_enabled = t.underline_title_enabled;
                c.title_mode = t.title_mode; c.title_size = t.title_size; c.title_line_spacing = t.title_line_spacing;
                c.title_top_spacing = t.title_top_spacing; c.title_bottom_spacing = t.title_bottom_spacing;
                c.title_weight = t.title_weight; c.title_font = t.title_font.clone(); c.title_underline = t.title_underline;
                c.compress_empty_lines = t.compress_empty_lines;
                c.text_darken = t.text_darken;
                c.reader_style = 0;
                if let Some(tips) = &t.tips { c.apply_template_tips(tips); }
                c.font_path.clone()
            };
            if let Ok(mut f) = FontCtx::load(&fp) { f.scale = me.ui_font.scale; f.attach_system_fallback(&fp); me.font = f; }
            me.layout_after_change(true);
        });
    }

    pub(super) fn reader_style_preset_matches(&self, idx: usize) -> bool {
        let mut c = self.config.clone();
        apply_reader_style_preset(&mut c, idx);
        reader_style_fields_match(&self.config, &c)
    }

    pub(super) fn layout_apply_style_preset(&mut self, idx: usize) {
        apply_reader_style_preset(&mut self.config, idx);
        self.layout_after_change(true);
        self.message.clear();
    }

    pub(super) fn reset_layout_defaults(&mut self) {
        self.with_busy("正在恢复默认排版", "正在加载字体并重新分页，请稍候…", |me| {
            let d = ReadConfig::default();
            let font_path = {
                let c = &mut me.config;
                c.font_size = d.font_size;
                c.line_height = d.line_height;
                c.margin_h = d.margin_h;
                c.margin_v = d.margin_v;
                c.margin_top = d.margin_top; c.margin_bottom = d.margin_bottom; c.margin_left = d.margin_left; c.margin_right = d.margin_right;
                c.font_family = d.font_family;
                c.font_path = d.font_path.clone();
                c.indent = d.indent;
                c.indent_chars = d.indent_chars;
                c.paragraph_spacing = d.paragraph_spacing;
                c.letter_spacing = d.letter_spacing;
                c.text_weight = d.text_weight;
                c.text_justify = d.text_justify;
                c.hanging_punctuation = d.hanging_punctuation;
                c.punct_compress = d.punct_compress;
                c.chinese_convert = d.chinese_convert;
                c.header_font_size = d.header_font_size;
                c.footer_font_size = d.footer_font_size;
                c.show_header = d.show_header;
                c.show_footer = d.show_footer;
                c.underline_mode = d.underline_mode; c.underline_width = d.underline_width; c.underline_distance = d.underline_distance;
                c.underline_body_enabled = d.underline_body_enabled; c.underline_title_enabled = d.underline_title_enabled;
                c.title_mode = d.title_mode; c.title_size = d.title_size; c.title_line_spacing = d.title_line_spacing;
                c.title_top_spacing = d.title_top_spacing; c.title_bottom_spacing = d.title_bottom_spacing;
                c.title_weight = d.title_weight; c.title_font = d.title_font.clone(); c.title_underline = d.title_underline;
                c.tip_header_left = d.tip_header_left; c.tip_header_middle = d.tip_header_middle; c.tip_header_right = d.tip_header_right;
                c.tip_footer_left = d.tip_footer_left; c.tip_footer_middle = d.tip_footer_middle; c.tip_footer_right = d.tip_footer_right;
                c.show_header_line = d.show_header_line; c.show_footer_line = d.show_footer_line;
                c.compress_empty_lines = d.compress_empty_lines;
                c.text_darken = d.text_darken;
                c.reader_style = d.reader_style;
                c.font_path.clone()
            };
            if let Ok(mut f) = FontCtx::load(&font_path) { f.scale = me.ui_font.scale; f.attach_system_fallback(&font_path); me.font = f; }
            me.store.save_config(&me.config);
            if me.reader.is_some() { me.layout_keep_offset(None); }
            me.message.clear();
            me.flash = false;
        });
    }

    pub(super) fn reader_menu_action(&mut self, idx: i32) {
        self.layout_panel = false;
        self.bright_toolbar = false;
        match idx {
            0 => {
                self.open_auto_turn_panel();
            }
            1 => {
                self.config.compress_empty_lines = !self.config.compress_empty_lines;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("压缩空行：{}", if self.config.compress_empty_lines { "开" } else { "关" });
                self.flash = false;
            }
            2 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.reader_toggle_resegment();
            }
            3 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_sim_panel();
            }
            4 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_replace_screen(0, Screen::Reader);
            }
            5 => {
                self.config.same_title_removed = !self.config.same_title_removed;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("去除相同标题：{}", if self.config.same_title_removed { "开" } else { "关" });
                self.flash = false;
            }
            6 => {
                self.config.reverse_content = !self.config.reverse_content;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("倒序内容：{}", if self.config.reverse_content { "开" } else { "关" });
                self.flash = false;
            }
            _ => {}
        }
    }


    pub(super) fn tap_cache(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.flash = true;
            return;
        }
        let total = match &self.reader { Some(r) => r.chapters.len(), None => { self.screen = Screen::Shelf; self.flash = true; return; } };
        if total == 0 { return; }
        let last = total - 1;
        for (row_y, is_end) in [(CACHE_ROW_START_Y, false), (CACHE_ROW_END_Y, true)] {
            if y >= row_y && y < row_y + CACHE_ROW_H {
                for k in 0..5usize {
                    let bx = CACHE_STEP_X[k]; let bw = CACHE_STEP_W[k];
                    if k == 2 && x >= bx && x < bx + bw {
                        self.open_cache_num_keyboard(if is_end { KeyboardTarget::CacheEnd } else { KeyboardTarget::CacheStart });
                        return;
                    }
                    if k != 2 && x >= bx && x < bx + bw {
                        let delta: i32 = match k { 0 => -10, 1 => -1, 3 => 1, _ => 10 };
                        let cur = if is_end { self.cache_end } else { self.cache_start } as i32;
                        let nv = (cur + delta).clamp(0, last as i32) as usize;
                        if is_end {
                            self.cache_end = nv.max(self.cache_start.min(last));
                        } else {
                            self.cache_start = nv.min(self.cache_end);
                        }
                        self.message.clear();
                        self.flash = true;
                        return;
                    }
                }
                if !is_end {
                    if x >= 790 && x < 930 {
                        self.cache_start = self.reader.as_ref().map(|r| r.chapter.min(last)).unwrap_or(0);
                        self.message.clear(); self.flash = true; return;
                    }
                    if x >= 950 && x < 1110 {
                        self.cache_start = 0;
                        self.message.clear(); self.flash = true; return;
                    }
                } else {
                    if x >= 790 && x < 940 {
                        self.cache_end = last;
                        self.cache_start = last.saturating_sub(49);
                        self.message.clear(); self.flash = true; return;
                    }
                    if x >= 950 && x < 1070 {
                        self.cache_end = last;
                        self.message.clear(); self.flash = true; return;
                    }
                }
                return;
            }
        }
        if y >= CACHE_ROW_INT_Y && y < CACHE_ROW_INT_Y + CACHE_ROW_H {
            for (i, (ms, _)) in CACHE_INTERVAL_OPTS.iter().enumerate() {
                let bx = CACHE_INT_X0 + i as i32 * (CACHE_INT_W + CACHE_INT_GAP);
                if x >= bx && x < bx + CACHE_INT_W {
                    if self.config.cache_interval_ms != *ms {
                        self.config.cache_interval_ms = *ms;
                        self.store.save_config(&self.config);
                    }
                    self.flash = true;
                    return;
                }
            }
            return;
        }
        if y >= CACHE_ACT_Y && y < CACHE_ACT_Y + CACHE_ACT_H {
            for i in 0..4i32 {
                let bx = CACHE_PAD_X + i * (CACHE_ACT_W + CACHE_ACT_GAP);
                if x >= bx && x < bx + CACHE_ACT_W {
                    match i {
                        0 => { if !self.cache_running() { self.start_cache(false); } }
                        1 => { if !self.cache_running() { self.start_cache(true); } }
                        2 => { self.clear_cache_history(); }
                        _ => { self.stop_cache(); }
                    }
                    return;
                }
            }
        }
    }

    pub(super) fn tap_toc(&mut self, x: i32, y: i32) {
        // 底部返回阅读
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.flash = true;
            return;
        }
        let (total, toc_page, targets): (usize, usize, Vec<usize>) = match &self.reader {
            Some(r) => {
                if !r.outline.is_empty() {
                    (r.outline.len(), r.toc_page, r.outline.iter().map(|e| e.page).collect())
                } else {
                    let n = r.chapters.len();
                    (n, r.toc_page, (0..n).collect())
                }
            }
            None => return,
        };
        let pages = ((total + TOC_ROWS - 1) / TOC_ROWS).max(1);
        let tp = toc_page.min(pages.saturating_sub(1));
        // 章节行
        if y >= TOC_TOP && y < TOC_TOP + TOC_ROWS as i32 * TOC_ROW_H && x >= 40 && x < sw() - 40 {
            let i = ((y - TOC_TOP) / TOC_ROW_H) as usize;
            let idx = tp * TOC_ROWS + i;
            if idx < total {
                let last = self.reader.as_ref().map(|r| r.chapters.len().saturating_sub(1)).unwrap_or(0);
                let target = targets[idx].min(last);
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.reader_chrome = false;
                if let Some(r) = self.reader.as_mut() { r.menu = false; r.toc_page = tp; }
                self.screen = Screen::Reader;
                self.load_chapter_pages(target, 0);
                self.flash = true;
            }
            return;
        }
        // 底部分页按钮
        if y >= TOC_PAGER_Y && y < TOC_PAGER_Y + TOC_BTN_H {
            let prev_x = sw() - 56 - TOC_BTN_W * 2 - 16;
            let next_x = sw() - 56 - TOC_BTN_W;
            if x >= prev_x && x < prev_x + TOC_BTN_W {
                if let Some(r) = self.reader.as_mut() { if r.toc_page > 0 { r.toc_page -= 1; } }
                self.flash = true;
            } else if x >= next_x && x < next_x + TOC_BTN_W {
                if let Some(r) = self.reader.as_mut() { if r.toc_page + 1 < pages { r.toc_page += 1; } }
                self.flash = true;
            }
        }
    }

    pub(super) fn open_reader_search(&mut self) {
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.sim_panel = false;
        self.reader_search_keyword.clear();
        self.reader_search_results.clear();
        self.reader_search_page = 0;
        self.reader_search_ran = false;
        self.ime.clear();
        self.message.clear();
        self.screen = Screen::ReaderSearch;
        self.flash = true;
    }

    pub(super) fn submit_reader_search(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = if self.ime.split_prefix().0 == 0 { "请检查拼音，退格或切英文".to_string() } else { "请先选择候选字".to_string() };
            self.flash = true;
            return;
        }
        let key = self.ime.keyword();
        let key = if key.trim().is_empty() { self.reader_search_keyword.trim().to_string() } else { key.trim().to_string() };
        if key.is_empty() {
            self.message = "请输入搜索关键词".to_string();
            self.flash = true;
            return;
        }
        self.reader_search_keyword = key;
        self.keyboard.close();
        self.perform_reader_search();
    }

    pub(super) fn perform_reader_search(&mut self) {
        let key = self.reader_search_keyword.trim().to_string();
        if key.is_empty() { return; }
        let (book_id, titles) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.chapters.iter().map(|c| c.title.clone()).collect::<Vec<_>>()),
            None => return,
        };
        let key_lower = key.to_lowercase();
        let key_chars = key.chars().count().max(1);
        let mut results: Vec<ReaderSearchHit> = Vec::new();
        let pdf_pages = self.reader_book_is_pdf();
        let pdf_texts = self.pdf_search_texts.clone();
        for (i, title) in titles.iter().enumerate() {
            if results.len() >= 200 { break; }
            // 可重排文档章节正文是整页图片标记：搜索改用导入时缓存的章节归一化文本
            let doc_text = self.doc_meta.as_ref()
                .filter(|(mid, _)| mid == &book_id)
                .and_then(|(_, m)| m.texts.get(i).cloned());
            let text = if pdf_pages {
                pdf_texts.get(i).cloned().unwrap_or_default()
            } else if let Some(t) = doc_text {
                t
            } else if let Some(r) = self.reader.as_ref() {
                let t = r.chapters.get(i).map(|c| c.text.clone()).unwrap_or_default();
                if t.trim().is_empty() { self.store.load_chapter_text(&book_id, i).unwrap_or_default() } else { t }
            } else { break };
            if text.is_empty() { continue; }
            let lower = text.to_lowercase();
            let chars: Vec<char> = text.chars().collect();
            let mut from = 0usize;
            while results.len() < 200 && from < lower.len() {
                let Some(rel) = lower[from..].find(&key_lower) else { break; };
                let byte_pos = from + rel;
                let char_offset = text[..byte_pos].chars().count();
                let start = char_offset.saturating_sub(18);
                let end = (char_offset + key_chars + 42).min(chars.len());
                let mut ex: String = chars[start..end].iter().collect();
                ex = ex.replace(['\n', '\r'], " ");
                if start > 0 { ex = format!("…{}", ex); }
                if end < chars.len() { ex.push('…'); }
                results.push(ReaderSearchHit { chapter: i, char_offset, chapter_title: title.clone(), excerpt: ex });
                from = byte_pos + key_lower.len().max(1);
            }
        }
        self.reader_search_results = results;
        self.reader_search_page = 0;
        self.reader_search_ran = true;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn tap_reader_search(&mut self, x: i32, y: i32) {
        if y >= 104 && y <= 188 && x >= 40 && x <= 944 {
            let kw = if !self.reader_search_keyword.is_empty() { self.reader_search_keyword.clone() } else { self.ime.display() };
            if !kw.trim().is_empty() && x >= 820 && x <= 936 {
                self.ime.clear();
                self.reader_search_keyword.clear();
                self.reader_search_results.clear();
                self.reader_search_page = 0;
                self.reader_search_ran = false;
                self.message.clear();
                self.flash = true;
                return;
            }
            self.ime.clear();
            if !self.reader_search_keyword.is_empty() { self.ime.set_text(self.reader_search_keyword.clone()); }
            self.open_keyboard(KeyboardTarget::ReaderSearch);
            return;
        }
        if y >= 104 && y <= 188 && x >= 976 && x <= 1232 {
            if !self.ime.keyword().trim().is_empty() || !self.reader_search_keyword.trim().is_empty() {
                self.submit_reader_search();
            } else {
                self.open_keyboard(KeyboardTarget::ReaderSearch);
            }
            return;
        }
        let results = self.reader_search_results.clone();
        let rows = RSEARCH_ROWS;
        let pages = ((results.len() + rows - 1) / rows).max(1);
        let page = self.reader_search_page.min(pages - 1);
        if y >= RSEARCH_TOP && y < RSEARCH_TOP + rows as i32 * RSEARCH_STEP && x >= 40 && x < sw() - 40 {
            let i = ((y - RSEARCH_TOP) / RSEARCH_STEP) as usize;
            let ry = RSEARCH_TOP + i as i32 * RSEARCH_STEP;
            if i < rows && y < ry + RSEARCH_CARD_H {
                let idx = page * rows + i;
                if let Some(h) = results.get(idx).cloned() {
                    self.layout_panel = false;
                    self.bright_toolbar = false;
                    self.sim_panel = false;
                    self.reader_chrome = false;
                    if let Some(r) = self.reader.as_mut() { r.menu = false; }
                    self.screen = Screen::Reader;
                    self.load_chapter_at(h.chapter, h.char_offset);
                    self.flash = true;
                }
            }
            return;
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 {
                self.keyboard.close();
                self.screen = Screen::Reader;
                self.flash = true;
            } else if x >= 800 && x < 1000 {
                if self.reader_search_page > 0 { self.reader_search_page -= 1; self.flash = true; }
            } else if x >= 1016 && x < 1216 {
                if self.reader_search_page + 1 < pages { self.reader_search_page += 1; self.flash = true; }
            }
        }
    }

    pub(super) fn reader_refresh_chapter(&mut self) {
        let (book_id, chapter, offset, is_online) = match &self.reader {
            Some(r) => {
                let off = r.pages.get(r.page).map(|p| p.start_char).unwrap_or(0);
                let online = self.books.iter().find(|b| b.id == r.book_id).map(|b| b.is_online).unwrap_or(false);
                (r.book_id.clone(), r.chapter, off, online)
            }
            None => return,
        };
        if let Some(r) = self.reader.as_mut() {
            if let Some(c) = r.chapters.get_mut(chapter) { c.text.clear(); }
            r.menu = false;
        }
        if is_online { self.store.clear_prefetch(&book_id, chapter); }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.sim_panel = false;
        self.reader_chrome = false;
        self.message = "正在刷新本章…".to_string();
        self.load_chapter_at(chapter, offset);
        self.flash = true;
    }

    pub(super) fn reader_toggle_resegment(&mut self) {
        let book_id = match &self.reader { Some(r) => r.book_id.clone(), None => return };
        let mut new_state = false;
        let mut books = self.books.clone();
        if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
            b.re_segment = !b.re_segment;
            new_state = b.re_segment;
        }
        self.books = books;
        self.store.save_library(&self.books);
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.message = format!("重新分段：{}", if new_state { "开" } else { "关" });
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.flash = true;
    }

    pub(super) fn open_sim_panel(&mut self) {
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.sim_panel = true;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn tap_sim_panel(&mut self, x: i32, y: i32) {
        let book_id = match &self.reader { Some(r) => r.book_id.clone(), None => { self.sim_panel = false; return; } };
        let chapter_count = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
        let cur_chapter = self.reader.as_ref().map(|r| r.chapter).unwrap_or(0);
        if y < 870 {
            self.sim_panel = false;
            self.flash = true;
            return;
        }
        let mut changed = false;
        if y >= 1010 && y < 1090 && x >= 980 && x < 1212 {
            let mut books = self.books.clone();
            if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                b.read_simulating = !b.read_simulating;
                if b.read_simulating {
                    if b.sim_start_date.trim().is_empty() { b.sim_start_date = local_today_iso(); }
                    if b.sim_start_chapter.is_none() { b.sim_start_chapter = Some(cur_chapter.min(chapter_count.saturating_sub(1))); }
                    if b.sim_daily_chapters == 0 { b.sim_daily_chapters = 2; }
                }
                changed = true;
            }
            self.books = books;
        } else if y >= 1114 && y < 1186 && x >= 780 && x < 876 {
            let mut books = self.books.clone();
            if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                let cur = b.sim_start_chapter.unwrap_or(cur_chapter);
                b.sim_start_chapter = Some(cur.saturating_sub(1));
                changed = true;
            }
            self.books = books;
        } else if y >= 1114 && y < 1186 && x >= 1116 && x < 1212 {
            let mut books = self.books.clone();
            if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                let cur = b.sim_start_chapter.unwrap_or(cur_chapter);
                let max = chapter_count.saturating_sub(1);
                b.sim_start_chapter = Some((cur + 1).min(max));
                changed = true;
            }
            self.books = books;
        } else if y >= 1214 && y < 1286 && x >= 780 && x < 876 {
            let mut books = self.books.clone();
            if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                b.sim_daily_chapters = b.sim_daily_chapters.saturating_sub(1).min(50);
                changed = true;
            }
            self.books = books;
        } else if y >= 1214 && y < 1286 && x >= 1116 && x < 1212 {
            let mut books = self.books.clone();
            if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                b.sim_daily_chapters = (b.sim_daily_chapters + 1).min(50);
                changed = true;
            }
            self.books = books;
        } else if y >= 1460 && y < 1548 && x >= 60 && x < 1212 {
            self.sim_panel = false;
            self.flash = true;
            return;
        }
        if changed {
            self.store.save_library(&self.books);
            self.flash = true;
        }
    }

    pub(super) fn tap_bookmarks(&mut self, x: i32, y: i32) {
        let (book_id, bookmark_page) = match &self.reader { Some(r) => (r.book_id.clone(), r.bookmark_page), None => return };
        let marks = self.books.iter().find(|b| b.id == book_id).map(|b| b.bookmarks.clone()).unwrap_or_default();
        let rows = BOOKMARK_ROWS;
        for i in 0..rows {
            let ry = BOOKMARK_TOP + i as i32 * BOOKMARK_STEP;
            if y >= ry && y < ry + BOOKMARK_CARD_H && x >= BOOKMARK_CARD_X && x < BOOKMARK_CARD_X + BOOKMARK_CARD_W {
                let idx = bookmark_page * rows + i;
                if idx >= marks.len() { return; }
                let del_x = BOOKMARK_CARD_X + BOOKMARK_CARD_W - 24 - BOOKMARK_DEL_W;
                let del_y = ry + (BOOKMARK_CARD_H - BOOKMARK_DEL_H) / 2;
                if x >= del_x && x < del_x + BOOKMARK_DEL_W && y >= del_y && y < del_y + BOOKMARK_DEL_H {
                    let mut books = self.books.clone();
                    if let Some(b) = books.iter_mut().find(|b| b.id == book_id) {
                        if idx < b.bookmarks.len() { b.bookmarks.remove(idx); }
                    }
                    self.books = books;
                    self.store.save_library(&self.books);
                    self.message = "已删除书签".to_string();
                    let remaining = marks.len().saturating_sub(1);
                    let max_page = remaining.saturating_sub(1) / rows;
                    if let Some(r) = self.reader.as_mut() { if r.bookmark_page > max_page { r.bookmark_page = max_page; } }
                    self.flash = true;
                } else {
                    let m = marks[idx].clone();
                    self.screen = Screen::Reader;
                    self.load_chapter_at(m.chapter, m.char_offset);
                }
                return;
            }
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 {
                self.screen = Screen::Reader; self.flash = true;
            } else if x >= 800 && x < 1000 {
                if let Some(r) = self.reader.as_mut() { r.bookmark_page = r.bookmark_page.saturating_sub(1); }
                self.flash = true;
            } else if x >= 1016 && x < 1216 {
                let pages = ((marks.len() + rows - 1) / rows).max(1);
                if let Some(r) = self.reader.as_mut() { if r.bookmark_page + 1 < pages { r.bookmark_page += 1; } }
                self.flash = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_style_presets_apply_and_match() {
        for idx in 0..READER_STYLE_PRESETS.len() {
            let mut a = ReadConfig::default();
            apply_reader_style_preset(&mut a, idx);
            let mut b = ReadConfig::default();
            apply_reader_style_preset(&mut b, idx);
            assert!(reader_style_fields_match(&a, &b), "preset {idx} 应用结果应稳定");
            // 从不同配置出发应用同一预设，结果应一致
            let mut dirty = ReadConfig::default();
            dirty.font_size = 30.0;
            dirty.line_height = 1.2;
            dirty.margin_left = 20;
            dirty.show_footer = false;
            apply_reader_style_preset(&mut dirty, idx);
            assert!(reader_style_fields_match(&dirty, &a), "preset {idx} 应用后应匹配");
            // 不同预设不应互相匹配
            for j in 0..READER_STYLE_PRESETS.len() {
                if j == idx { continue; }
                let mut c = ReadConfig::default();
                apply_reader_style_preset(&mut c, j);
                assert!(!reader_style_fields_match(&c, &a), "preset {idx} 与 {j} 不应相同");
            }
        }
    }

    #[test]
    fn title_settings_keep_reader_style_match() {
        for idx in 0..READER_STYLE_PRESETS.len() {
            let mut base = ReadConfig::default();
            apply_reader_style_preset(&mut base, idx);
            let mut c = base.clone();
            c.title_font = "宋体".to_string();
            c.title_weight = 0;
            c.title_underline = true;
            c.title_mode = 0;
            c.title_size = 58;
            c.title_line_spacing = 1.5;
            c.title_top_spacing = 40;
            c.title_bottom_spacing = 30;
            assert_eq!(c.reader_style, base.reader_style, "preset {idx} 标题改动不应清风格");
            assert!(reader_style_fields_match(&c, &base), "preset {idx} 标题改动后应仍匹配原风格");
        }
    }
    #[test]
    fn template_tips_roundtrip() {
        let mut c = ReadConfig::default();
        c.show_header = false;
        c.show_footer = false;
        c.tip_header_left = 2;
        c.tip_footer_right = 6;
        c.header_font_size = 28;
        c.footer_font_size = 22;
        let tips = c.template_tips();
        let mut d = ReadConfig::default();
        d.apply_template_tips(&tips);
        assert_eq!(d.template_tips(), tips);
    }
}
