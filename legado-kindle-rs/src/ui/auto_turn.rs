use super::*;

// ===== 自动翻页设置弹窗 / 定时提醒弹窗 =====
const AP_X: i32 = 96;
const AP_Y: i32 = 330;
const AP_W: i32 = 1080;
const AP_H: i32 = 840;
const AP_PRESETS_INTERVAL: [u32; 6] = [5, 10, 15, 30, 60, 120];
const AP_PRESETS_REMIND: [u32; 5] = [5, 10, 15, 20, 30];
const AP_PRESETS_TIMEOUT: [u32; 4] = [10, 15, 30, 60];

const AR_X: i32 = 166;
const AR_Y: i32 = 600;
const AR_W: i32 = 940;
const AR_H: i32 = 420;

fn ap_chip_rect(i: usize, n: usize, y: i32) -> (i32, i32, i32, i32) {
    let gap = 14;
    let total = AP_W - 88;
    let w = (total - gap * (n as i32 - 1)) / n as i32;
    (AP_X + 44 + i as i32 * (w + gap), y, w, 68)
}

impl App {
    pub fn auto_reminder_open(&self) -> bool {
        self.auto_reminder_since.is_some()
    }

    pub fn auto_reminder_remaining_ms(&self) -> u64 {
        let Some(since) = self.auto_reminder_since else { return 0; };
        let timeout_ms = self.config.auto_page_reminder_timeout_secs.max(1) as u64 * 1000;
        let elapsed = since.elapsed().as_millis() as u64;
        timeout_ms.saturating_sub(elapsed)
    }

    pub(super) fn open_auto_turn_panel(&mut self) {
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.auto_turn_panel = true;
        self.auto_reminder_since = None;
        self.flash = true;
    }

    pub fn open_auto_turn_reminder(&mut self) {
        self.auto_turn_panel = false;
        self.auto_reminder_since = Some(std::time::Instant::now());
        self.flash = true;
    }

    /// 主循环每轮调用：提醒弹窗超时未操作则自动停止自动翻页。
    pub fn tick_auto_turn_reminder(&mut self) {
        let Some(since) = self.auto_reminder_since else { return; };
        let timeout = self.config.auto_page_reminder_timeout_secs.max(1) as u64;
        if since.elapsed().as_secs() >= timeout {
            self.stop_auto_turn("长时间未操作，自动翻页已停止");
        }
    }

    /// 退出正文（回到书架/切到其他页面）时停止自动翻页，避免下次进入正文自动继续。
    pub fn stop_auto_turn_if_not_reader(&mut self) {
        if self.screen != Screen::Reader && self.config.auto_page_turn {
            self.config.auto_page_turn = false;
            self.store.save_config(&self.config);
            self.auto_reminder_since = None;
            self.auto_turn_panel = false;
            self.auto_turn_progress = 0.0;
            eprintln!("auto page: stopped on leaving reader");
        }
    }

    pub(super) fn stop_auto_turn(&mut self, msg: &str) {
        self.config.auto_page_turn = false;
        self.store.save_config(&self.config);
        self.auto_reminder_since = None;
        self.auto_turn_progress = 0.0;
        self.message = msg.to_string();
        self.flash = true;
    }

    fn ap_toggle_auto(&mut self) {
        self.config.auto_page_turn = !self.config.auto_page_turn;
        if self.config.auto_page_turn {
            if self.config.auto_page_interval == 0 { self.config.auto_page_interval = 15; }
            if self.config.auto_page_reminder_minutes == 0 { self.config.auto_page_reminder_minutes = 10; }
            if self.config.auto_page_reminder_timeout_secs == 0 { self.config.auto_page_reminder_timeout_secs = 15; }
        } else {
            self.auto_reminder_since = None;
            self.auto_turn_progress = 0.0;
        }
        self.store.save_config(&self.config);
        self.flash = true;
    }

    pub(super) fn render_auto_turn_panel(&mut self, canvas: &mut Canvas) {
        draw_ui_card(canvas, AP_X, AP_Y, AP_W, AP_H, 68, 4.0);
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 34, "自动翻页", FS_TITLE, G_INK);
        let state = if self.config.auto_page_turn { "已开启" } else { "已关闭" };
        let sw = self.ui_text_width(state, FS_SECONDARY) as i32;
        self.ui_draw_text_ink(canvas, AP_X + AP_W - 44 - sw, AP_Y + 48, state, FS_SECONDARY, G_MUTED);

        // 自动翻页开关
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 122, "自动翻页", FS_ITEM_TITLE, G_INK);
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 166, "按设定间隔自动翻到下一页", FS_SECONDARY, G_MUTED);
        self.draw_toggle_switch(canvas, AP_X + AP_W - 44 - 92, AP_Y + 122, self.config.auto_page_turn);
        canvas.fill_rect(AP_X + 44, AP_Y + 198, AP_W - 88, 2, G_SUNK);

        // 翻页间隔
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 214, "翻页间隔", FS_BODY, G_INK);
        let cur_iv = self.config.auto_page_interval;
        for (i, &v) in AP_PRESETS_INTERVAL.iter().enumerate() {
            let (x, y, w, h) = ap_chip_rect(i, AP_PRESETS_INTERVAL.len(), AP_Y + 250);
            self.draw_button(canvas, x, y, w, h, &format!("{} 秒", v), FS_CONTROL, cur_iv == v);
        }

        // 定时提醒
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 360, "定时提醒", FS_ITEM_TITLE, G_INK);
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 404, "弹出「还再看吗？」，不点会自动停止", FS_SECONDARY, G_MUTED);
        self.draw_toggle_switch(canvas, AP_X + AP_W - 44 - 92, AP_Y + 360, self.config.auto_page_reminder);
        canvas.fill_rect(AP_X + 44, AP_Y + 436, AP_W - 88, 2, G_SUNK);

        // 提醒间隔
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 452, "提醒间隔", FS_BODY, G_INK);
        let cur_min = self.config.auto_page_reminder_minutes;
        for (i, &v) in AP_PRESETS_REMIND.iter().enumerate() {
            let (x, y, w, h) = ap_chip_rect(i, AP_PRESETS_REMIND.len(), AP_Y + 488);
            self.draw_button(canvas, x, y, w, h, &format!("{} 分钟", v), FS_CONTROL, cur_min == v);
        }

        // 无操作自动停止
        self.ui_font.draw_text(canvas, AP_X + 44, AP_Y + 588, "无操作自动停止", FS_BODY, G_INK);
        let cur_to = self.config.auto_page_reminder_timeout_secs;
        for (i, &v) in AP_PRESETS_TIMEOUT.iter().enumerate() {
            let (x, y, w, h) = ap_chip_rect(i, AP_PRESETS_TIMEOUT.len(), AP_Y + 624);
            self.draw_button(canvas, x, y, w, h, &format!("{} 秒", v), FS_CONTROL, cur_to == v);
        }

        // 底部按钮
        let by = AP_Y + AP_H - 100;
        let primary = if self.config.auto_page_turn { "停止自动翻页" } else { "开始自动翻页" };
        self.draw_button(canvas, AP_X + 44, by, 420, 72, primary, FS_CONTROL, !self.config.auto_page_turn);
        self.draw_button(canvas, AP_X + AP_W - 44 - 260, by, 260, 72, "关闭", FS_CONTROL, false);
    }

    pub(super) fn tap_auto_turn_panel(&mut self, x: i32, y: i32) {
        if x < AP_X || x >= AP_X + AP_W || y < AP_Y || y >= AP_Y + AP_H {
            self.auto_turn_panel = false;
            self.flash = true;
            return;
        }
        // 自动翻页开关行
        if y >= AP_Y + 104 && y < AP_Y + 198 {
            self.ap_toggle_auto();
            return;
        }
        // 翻页间隔 chips
        if y >= AP_Y + 250 && y < AP_Y + 250 + 68 {
            for (i, &v) in AP_PRESETS_INTERVAL.iter().enumerate() {
                let (cx, _, cw, _) = ap_chip_rect(i, AP_PRESETS_INTERVAL.len(), AP_Y + 250);
                if x >= cx && x < cx + cw {
                    self.config.auto_page_interval = v;
                    self.store.save_config(&self.config);
                    self.flash = true;
                    return;
                }
            }
            return;
        }
        // 定时提醒开关行
        if y >= AP_Y + 342 && y < AP_Y + 436 {
            self.config.auto_page_reminder = !self.config.auto_page_reminder;
            self.store.save_config(&self.config);
            self.flash = true;
            return;
        }
        // 提醒间隔 chips
        if y >= AP_Y + 488 && y < AP_Y + 488 + 68 {
            for (i, &v) in AP_PRESETS_REMIND.iter().enumerate() {
                let (cx, _, cw, _) = ap_chip_rect(i, AP_PRESETS_REMIND.len(), AP_Y + 488);
                if x >= cx && x < cx + cw {
                    self.config.auto_page_reminder_minutes = v;
                    self.store.save_config(&self.config);
                    self.flash = true;
                    return;
                }
            }
            return;
        }
        // 无操作自动停止 chips
        if y >= AP_Y + 624 && y < AP_Y + 624 + 68 {
            for (i, &v) in AP_PRESETS_TIMEOUT.iter().enumerate() {
                let (cx, _, cw, _) = ap_chip_rect(i, AP_PRESETS_TIMEOUT.len(), AP_Y + 624);
                if x >= cx && x < cx + cw {
                    self.config.auto_page_reminder_timeout_secs = v;
                    self.store.save_config(&self.config);
                    self.flash = true;
                    return;
                }
            }
            return;
        }
        // 底部按钮
        let by = AP_Y + AP_H - 100;
        if y >= by && y < by + 72 {
            if x >= AP_X + 44 && x < AP_X + 44 + 420 {
                self.ap_toggle_auto();
                return;
            }
            if x >= AP_X + AP_W - 44 - 260 && x < AP_X + AP_W - 44 {
                self.auto_turn_panel = false;
                self.flash = true;
                return;
            }
        }
    }

    pub(super) fn render_auto_turn_reminder(&mut self, canvas: &mut Canvas) {
        draw_ui_card(canvas, AR_X, AR_Y, AR_W, AR_H, 68, 4.0);
        let title = "还再看吗？";
        let tw = self.ui_text_width(title, FS_TITLE ) as i32;
        self.ui_font.draw_text(canvas, AR_X + (AR_W - tw) / 2, AR_Y + 64, title, FS_TITLE, G_INK);
        let timeout = self.config.auto_page_reminder_timeout_secs.max(1);
        let detail = format!("自动翻页中，{} 秒内不操作将自动停止", timeout);
        let dw = self.ui_text_width(&detail, FS_SECONDARY) as i32;
        self.ui_font.draw_text(canvas, AR_X + (AR_W - dw) / 2, AR_Y + 166, &detail, FS_SECONDARY, G_MUTED);
        let by = AR_Y + AR_H - 120;
        self.draw_button(canvas, AR_X + 60, by, 380, 78, "继续看", FS_CONTROL, true);
        self.draw_button(canvas, AR_X + AR_W - 60 - 380, by, 380, 78, "停止", FS_CONTROL, false);
    }

    pub(super) fn tap_auto_turn_reminder(&mut self, x: i32, y: i32) {
        let by = AR_Y + AR_H - 120;
        if y >= by && y < by + 78 {
            if x >= AR_X + 60 && x < AR_X + 60 + 380 {
                self.auto_reminder_since = None;
                self.message = "继续自动翻页".to_string();
                self.flash = true;
                return;
            }
            if x >= AR_X + AR_W - 60 - 380 && x < AR_X + AR_W - 60 {
                self.stop_auto_turn("自动翻页已停止");
                return;
            }
        }
        // 点在弹窗外/其他位置不响应，等待超时自动停止
    }
}
