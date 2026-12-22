use super::*;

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
    pub(super) fn bluetooth_enabled(&mut self) -> bool {
        let now = std::time::Instant::now();
        if let (Some(v), Some(t)) = (self.bt_on, self.bt_checked) {
            if now.duration_since(t).as_millis() < 15000 { return v; }
        }
        let on = match crate::frontlight::lipc_get_int("com.lab126.btfd", "BTstate") {
            Some(v) => v != 0,
            None => rfkill_or_sysfs_bluetooth(),
        };
        self.bt_on = Some(on);
        self.bt_checked = Some(now);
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
    pub(super) fn reader_top_bookmark_rect(&mut self) -> (i32, i32, i32, i32) {
        let right = SCREEN_W as i32 - 56;
        (right - 64, (READER_TOP - 60) / 2, 64, 60)
    }

    /// 顶部导航栏「换源」「离线缓存」按钮位置（位于书签按钮左侧，从右往左排列）
    pub(super) fn reader_top_action_rects(&mut self) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
        let (bx, by, _, bh) = self.reader_top_bookmark_rect();
        let cache_w = 64;
        let switch_w = 64;
        let gap = 10;
        let cache = (bx - gap - cache_w, by, cache_w, bh);
        let sw = (cache.0 - gap - switch_w, by, switch_w, bh);
        (sw, cache)
    }

    /// 切换阅读页顶部导航栏/底部工具栏；正文按新区域重排并保持当前字符位置
    pub(super) fn set_reader_chrome(&mut self, on: bool) {
        if self.reader_chrome == on { return; }
        let fallback = self.reader.as_ref().and_then(|r| r.pages.get(r.page).map(|p| p.start_char)).unwrap_or(0);
        let anchor = if on { fallback } else { self.chrome_anchor.unwrap_or(fallback) };
        let prev_chrome = self.reader_chrome;
        self.reader_chrome = on;
        if !on {
            if let Some(r) = self.reader.as_mut() { r.menu = false; }
            self.layout_panel = false;
            self.bright_toolbar = false;
            self.message.clear();
        }
        if self.reader.is_some() {
            self.layout_keep_offset_with(Some(anchor), Some(prev_chrome));
            self.chrome_anchor = if on { Some(anchor) } else { None };
        }
        self.flash = false;
    }

    pub(super) fn reader_back_to_shelf(&mut self) {
        self.save_progress();
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.reader_chrome = false;
        self.chrome_anchor = None;
        self.screen = Screen::Shelf;
        self.flash = true;
    }

    pub(super) fn reader_tool_action(&mut self, idx: usize) {
        match idx {
            0 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; r.toc_page = r.chapter / TOC_ROWS; }
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.set_reader_chrome(false);
                self.screen = Screen::Toc;
                self.flash = true;
            }
            1 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; r.bookmark_page = 0; }
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.set_reader_chrome(false);
                self.screen = Screen::Bookmarks;
                self.flash = true;
            }
            2 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.bright_toolbar = false;
                self.layout_panel = true;
                self.message.clear();
                self.flash = false;
            }
            3 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.layout_panel = false;
                self.refresh_frontlight();
                self.bright_toolbar = true;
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

    /// 顶部导航栏命中：返回 / 换源 / 离线缓存 / 书签切换；顶部区域内的事件一律消费
    pub(super) fn reader_top_bar_tap(&mut self, x: i32, y: i32) -> bool {
        if y >= READER_TOP { return false; }
        if x >= 36 && x < 36 + 96 && y >= 6 && y < 90 {
            self.reader_back_to_shelf();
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

    pub(super) fn tap_reader(&mut self, x: i32, y: i32) {
        // 1. 面板展开时先处理面板与顶部导航
        if self.layout_panel {
            if self.reader_top_bar_tap(x, y) { return; }
            if y < LP_TOP { self.layout_panel = false; self.font_picker = false; self.flash = true; return; }
            self.tap_layout_panel(x, y);
            return;
        }
        if self.sim_panel {
            if self.reader_top_bar_tap(x, y) { return; }
            self.tap_sim_panel(x, y);
            return;
        }
        let menu = self.reader.as_ref().map(|r| r.menu).unwrap_or(false);
        if menu {
            if self.reader_top_bar_tap(x, y) { return; }
            let style = Self::reader_more_style();
            let mut hit: Option<i32> = None;
            for idx in 0..10i32 {
                let (bx, by, bw, bh) = match style {
                    2 => { let col = idx % 2; let row = idx / 2; (60 + col * 588, 190 + row * 96, 564, 84) }
                    3 => { let col = idx % 2; let row = idx / 2; (60 + col * 588, 970 + row * 92, 564, 84) }
                    _ => {
                        if idx < 6 { let col = idx % 3; let row = idx / 3; (60 + col * 384, 1022 + row * 96, 368, 84) }
                        else { let j = idx - 6; let col = j % 2; let row = j / 2; (60 + col * 588, 1390 + row * 96, 564, 84) }
                    }
                };
                if x >= bx && x < bx + bw && y >= by && y < by + bh { hit = Some(idx); break; }
            }
            if let Some(idx) = hit {
                self.reader_menu_action(idx);
                return;
            }
            let outside = match style {
                2 => y < 96 || y > 696,
                3 => y < 880,
                _ => y < 860,
            };
            if outside {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.flash = true;
            }
            return;
        }
        if self.bright_toolbar {
            if y >= READER_BAR_Y {
                let in_row1 = y >= BR_ROW1_Y && y < BR_ROW1_Y + BR_ROW_H;
                let in_row2 = y >= BR_ROW2_Y && y < BR_ROW2_Y + BR_ROW_H;
                if (in_row1 || in_row2) && x >= BR_DONE_X && x < BR_DONE_X + BR_DONE_W {
                    self.bright_toolbar = false;
                    self.flash = false;
                    return;
                }
                if in_row1 {
                    if x >= BR_QUICK_X && x < BR_QUICK_X + BR_QUICK_W { self.toggle_brightness_quick(); return; }
                    if x >= BR_MINUS_X && x < BR_MINUS_X + BR_STEP_W { self.adjust_brightness(-1); return; }
                    if x >= BR_PLUS_X && x < BR_PLUS_X + BR_STEP_W { self.adjust_brightness(1); return; }
                } else if in_row2 {
                    if x >= BR_QUICK_X && x < BR_QUICK_X + BR_QUICK_W { self.toggle_amber_quick(); return; }
                    if x >= BR_MINUS_X && x < BR_MINUS_X + BR_STEP_W { self.adjust_amber(-1); return; }
                    if x >= BR_PLUS_X && x < BR_PLUS_X + BR_STEP_W { self.adjust_amber(1); return; }
                }
                return;
            }
            self.bright_toolbar = false;
            self.flash = false;
        }
        // 2. 沉浸阅读：未显示导航/工具栏时，点击屏幕中央展开
        if !self.reader_chrome {
            if self.config.show_header && y < PAGE_HEADER_H { return; }
            if self.config.show_footer && y >= SCREEN_H as i32 - PAGE_FOOTER_H { return; }
            if x < (SCREEN_W as i32 * 28) / 100 { self.prev_page(); }
            else if x > (SCREEN_W as i32 * 72) / 100 { self.next_page(); }
            else { self.set_reader_chrome(true); }
            return;
        }
        // 3. 显示导航/工具栏时：顶部返回/书签，底部 5 个工具
        if self.reader_top_bar_tap(x, y) { return; }
        if y >= READER_BAR_Y {
            if y >= READER_TOOL_Y && y < READER_TOOL_Y + READER_TOOL_H
                && x >= READER_TOOL_X0 && x < READER_TOOL_X0 + READER_TOOL_W * 5
            {
                let idx = ((x - READER_TOOL_X0) / READER_TOOL_W) as usize;
                self.reader_tool_action(idx);
            }
            return;
        }
        // 4. 正文区域：左右翻页，点击中央再次收回导航/工具栏
        if x < (SCREEN_W as i32 * 28) / 100 { self.prev_page(); }
        else if x > (SCREEN_W as i32 * 72) / 100 { self.next_page(); }
        else { self.set_reader_chrome(false); }
    }

    pub(super) fn tap_layout_panel(&mut self, x: i32, y: i32) {
        if y >= 1602 && y < 1672 && x >= 996 && x < 1216 {
            self.layout_panel = false;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        if y >= 920 && y < 982 && x >= 1040 && x < 1216 {
            self.reset_layout_defaults();
            return;
        }
        let (tx1, tx2) = self.layout_header_toggles();
        if y >= LP_HEADER_TOGGLE_Y && y < LP_HEADER_TOGGLE_Y + LP_HEADER_TOGGLE_H {
            if x >= tx1 && x < tx1 + LP_HEADER_TOGGLE_W { self.toggle_layout_panel_flag(true); return; }
            if x >= tx2 && x < tx2 + LP_HEADER_TOGGLE_W { self.toggle_layout_panel_flag(false); return; }
        }
        for i in 0..9usize {
            let col = (i % 3) as i32;
            let row = (i / 3) as i32;
            let bx = 56 + col * LP_COL_STEP;
            let by = LP_CARD_Y + row * LP_ROW_STEP;
            if x >= bx && x < bx + LP_CARD_W && y >= by && y < by + LP_CARD_H {
                if y >= by + 56 && y < by + 112 {
                    if x >= bx + 14 && x < bx + 14 + 58 {
                        self.adjust_layout_param(i as i32, -1);
                    } else if x >= bx + LP_CARD_W - 14 - 58 && x < bx + LP_CARD_W - 14 {
                        self.adjust_layout_param(i as i32, 1);
                    }
                }
                return;
            }
        }
        if y >= LP_CHIP1_Y && y < LP_CHIP1_Y + LP_CHIP_H {
            for i in 0..4i32 {
                let bx = 56 + i * 293;
                if x >= bx && x < bx + 281 { self.cycle_layout_option(i); return; }
            }
        }
        if y >= LP_CHIP2_Y && y < LP_CHIP2_Y + LP_CHIP_H {
            for i in 0..3i32 {
                let bx = 56 + i * 390;
                if x >= bx && x < bx + 378 { self.cycle_layout_option(4 + i); return; }
            }
        }
    }

    pub(super) fn adjust_layout_param(&mut self, idx: i32, delta: i32) {
        {
            let c = &mut self.config;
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
                3 => c.text_weight = (c.text_weight + delta * 20).clamp(0, 300),
                4 => {
                    let v = ((c.letter_spacing + 0.05 * delta as f32) * 100.0).round() / 100.0;
                    c.letter_spacing = v.clamp(-0.05, 0.30);
                }
                5 => c.margin_h = (c.margin_h as i32 + delta * 8).clamp(16, 180) as u32,
                6 => c.margin_v = (c.margin_v as i32 + delta * 8).clamp(8, 160) as u32,
                7 => c.header_font_size = (c.header_size() as i32 + delta * 2).clamp(20, 40) as u32,
                8 => c.footer_font_size = (c.footer_size() as i32 + delta * 2).clamp(16, 40) as u32,
                _ => {}
            }
        }
        self.store.save_config(&self.config);
        let needs_reflow = matches!(idx, 0 | 1 | 2 | 4 | 5 | 6);
        if needs_reflow && self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn layout_header_toggles(&mut self) -> (i32, i32) {
        let tw = self.ui_font.text_width("排版", FS_H1) as i32;
        let sw = self.ui_font.text_width("正文实时重排", FS_META) as i32;
        let x1 = 56 + tw + 18 + sw + 26;
        (x1, x1 + LP_HEADER_TOGGLE_W + 12)
    }

    pub(super) fn toggle_layout_panel_flag(&mut self, header: bool) {
        if header { self.config.show_header = !self.config.show_header; }
        else { self.config.show_footer = !self.config.show_footer; }
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn cycle_layout_option(&mut self, idx: i32) {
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
            2 => self.config.text_justify = !self.config.text_justify,
            3 => self.config.chinese_convert = !self.config.chinese_convert,
            4 => self.config.punct_compress = (self.config.punct_compress + 1) % 5,
            5 => self.config.hanging_punctuation = !self.config.hanging_punctuation,
            6 => {
                self.config.dark_mode = !self.config.dark_mode;
                self.store.save_config(&self.config);
                self.flash = false;
                return;
            }
            _ => return,
        }
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.flash = false;
    }

    pub(super) fn reset_layout_defaults(&mut self) {
        let d = ReadConfig::default();
        let font_path = {
            let c = &mut self.config;
            c.font_size = d.font_size;
            c.line_height = d.line_height;
            c.margin_h = d.margin_h;
            c.margin_v = d.margin_v;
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
            c.font_path.clone() 
        };
        if let Ok(f) = FontCtx::load(&font_path) { self.font = f; }
        self.store.save_config(&self.config);
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn reader_menu_action(&mut self, idx: i32) {
        self.layout_panel = false;
        self.bright_toolbar = false;
        match idx {
            0 => { self.open_reader_search(); }
            1 => {
                if !self.config.auto_page_turn {
                    self.config.auto_page_turn = true;
                    if !matches!(self.config.auto_page_interval, 15 | 30 | 60) { self.config.auto_page_interval = 15; }
                } else {
                    self.config.auto_page_interval = match self.config.auto_page_interval {
                        15 => 30,
                        30 => 60,
                        _ => { self.config.auto_page_turn = false; 15 }
                    };
                }
                self.store.save_config(&self.config);
                self.message = if self.config.auto_page_turn {
                    format!("自动翻页：{}秒", self.config.auto_page_interval)
                } else {
                    "自动翻页：关".to_string()
                };
                self.flash = false;
            }
            2 => { self.reader_switch_source(); }
            3 => { self.reader_refresh_chapter(); }
            4 => { self.open_cache_screen(); }
            5 => {
                self.toggle_bookmark();
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.flash = true;
            }
            6 => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_replace_screen(0, Screen::Reader);
            }
            7 => { self.open_sim_panel(); }
            8 => { self.reader_toggle_resegment(); }
            9 => {
                self.config.page_anim = !self.config.page_anim;
                self.store.save_config(&self.config);
                self.message = format!("翻页动画：{}", if self.config.page_anim { "开" } else { "关" });
                self.flash = false;
            }
            _ => {}
        }
    }


    pub(super) fn tap_cache(&mut self, x: i32, y: i32) {
        if x >= CACHE_BACK.0 && x < CACHE_BACK.0 + CACHE_BACK.2 && y >= CACHE_BACK.1 && y < CACHE_BACK.1 + CACHE_BACK.3 {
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
        // 顶部返回阅读
        if x >= 44 && x < 44 + 68 && y >= 14 && y < 14 + 68 {
            self.screen = Screen::Reader;
            self.flash = true;
            return;
        }
        let (total, toc_page) = match &self.reader { Some(r) => (r.chapters.len(), r.toc_page), None => return };
        let pages = ((total + TOC_ROWS - 1) / TOC_ROWS).max(1);
        let tp = toc_page.min(pages.saturating_sub(1));
        // 章节行
        if y >= TOC_TOP && y < TOC_TOP + TOC_ROWS as i32 * TOC_ROW_H && x >= 40 && x < SCREEN_W as i32 - 40 {
            let i = ((y - TOC_TOP) / TOC_ROW_H) as usize;
            let idx = tp * TOC_ROWS + i;
            if idx < total {
                self.layout_panel = false;
                self.bright_toolbar = false;
                self.reader_chrome = false;
                if let Some(r) = self.reader.as_mut() { r.menu = false; r.toc_page = tp; }
                self.screen = Screen::Reader;
                self.load_chapter_pages(idx, 0);
                self.flash = true;
            }
            return;
        }
        // 底部分页按钮
        if y >= TOC_PAGER_Y && y < TOC_PAGER_Y + TOC_BTN_H {
            let prev_x = SCREEN_W as i32 - 56 - TOC_BTN_W * 2 - 16;
            let next_x = SCREEN_W as i32 - 56 - TOC_BTN_W;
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
        for (i, title) in titles.iter().enumerate() {
            if results.len() >= 200 { break; }
            let text = if let Some(r) = self.reader.as_ref() {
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
        if x >= 44 && x < 44 + 68 && y >= 14 && y < 14 + 68 {
            self.keyboard.close();
            self.screen = Screen::Reader;
            self.flash = true;
            return;
        }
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
            if !self.reader_search_keyword.is_empty() { self.ime.text = self.reader_search_keyword.clone(); }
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
        if y >= RSEARCH_TOP && y < RSEARCH_TOP + rows as i32 * RSEARCH_STEP && x >= 40 && x < SCREEN_W as i32 - 40 {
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
