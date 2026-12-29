use super::*;

fn fb_btn(canvas: &mut Canvas, ui: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool) {
    let r = Canvas::ui_radius(w, h);
    if primary {
        canvas.fill_round_rect(x, y, w, h, r, 0);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, 255);
    } else {
        canvas.fill_round_rect(x, y, w, h, r, 255);
        canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, 0);
    }
}

impl App {
    fn feedback_url(&self) -> String {
        let ip = super::network::local_ipv4().unwrap_or_else(|| "设备IP".to_string());
        format!("http://{}:{}/bug", ip, self.web_port())
    }

    pub(super) fn render_feedback_hint(&mut self, canvas: &mut Canvas) {
        let web_on = self.web.is_some();
        // 顶部
        self.ui_font.draw_text(canvas, 48, 18, "问题反馈", FS_TITLE, G_INK);
        let st = if web_on { "Web 服务 · 已开启" } else { "Web 服务 · 未开启" };
        let tw = self.ui_font.text_width(st, FS_SECONDARY) as i32;
        self.ui_font.draw_text(canvas, sw() - 48 - tw, 28, st, FS_SECONDARY, if web_on { G_INK } else { G_MUTED });
        canvas.fill_rect(0, HEADER_H - 3, sw(), 3, G_BORDER_SOFT);

        // 地址卡片：未开启时在地址位置直接显示「开启 Web 服务」；开启后同位置显示反馈地址，按钮消失
        draw_ui_card(canvas, 56, 124, sw() - 112, 268, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, 146, "反馈页面地址", FS_SECONDARY, G_MUTED);
        if web_on {
            let url = self.feedback_url();
            self.ui_font.draw_text(canvas, 84, 186, &url, FS_TITLE, G_INK);
            self.ui_font.draw_text(canvas, 84, 254, "手机或电脑需与 Kindle 连接同一个 WiFi，再在浏览器打开此地址", FS_SECONDARY, G_MUTED_SOFT);
        } else {
            fb_btn(canvas, &mut self.ui_font, 84, 180, 360, 84, "开启 Web 服务", FS_ITEM_TITLE, true);
            self.ui_font.draw_text(canvas, 84, 278, "开启后才能通过浏览器访问反馈页面；端口可能被占用，失败会提示。", FS_SECONDARY, G_MUTED_SOFT);
        }
        canvas.fill_round_rect(84, 312, sw() - 168, 52, 12, G_SURFACE_ALT);
        self.ui_font.draw_text(canvas, 102, 326, "反馈在网页中填写和提交；本页仅用于提示操作步骤", FS_SECONDARY, G_MUTED);

        // 操作步骤：按剩余高度铺满（时间线 + 均分槽位）
        let steps_y = 416;
        let steps_bottom = SUB_BOTTOM_Y80 - 24;
        let steps_h = (steps_bottom - steps_y).max(320);
        draw_ui_card(canvas, 56, steps_y, sw() - 112, steps_h, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, steps_y + 26, "操作步骤", FS_ITEM_TITLE, G_INK);
        let steps = [
            ("连接同一 WiFi", "手机或电脑与 Kindle 连接同一个无线网络"),
            ("打开反馈页面", "在浏览器输入上面的地址，进入 /bug 页面"),
            ("填写问题并截取画面", "可多次截取 Kindle 画面，也可手动上传图片，最多 4 张"),
            ("提交并查看进度", "提交后得到反馈编号，可在网页「我的反馈」查看处理状态"),
        ];
        let top = steps_y + 104;
        let bottom = steps_y + steps_h - 44;
        let slot_h = ((bottom - top) / 4).max(96);
        let circle = 56i32;
        let cx = 84i32;
        for (i, (title, desc)) in steps.iter().enumerate() {
            let row_top = top + i as i32 * slot_h + (slot_h - 86) / 2;
            if i < steps.len() - 1 {
                let y1 = row_top + circle + 14;
                let next_top = top + (i as i32 + 1) * slot_h + (slot_h - 86) / 2;
                let y2 = next_top - 12;
                if y2 > y1 { canvas.fill_rect(cx + circle / 2 - 1, y1, 2, y2 - y1, G_SUNK); }
            }
            canvas.fill_round_rect(cx, row_top, circle, circle, circle / 2, if web_on { 0 } else { G_BORDER });
            let num = (i + 1).to_string();
            self.ui_font.draw_text_box_centered(canvas, cx, row_top, circle, circle, &num, FS_BODY, if web_on { 255 } else { G_MUTED });
            self.ui_font.draw_text(canvas, cx + circle + 20, row_top - 4, title, FS_ITEM_TITLE, if web_on { G_INK } else { G_MUTED });
            self.ui_font.draw_text(canvas, cx + circle + 20, row_top + 42, desc, FS_SECONDARY, G_MUTED_SOFT);
        }

        // 底部：仅保留「返回」
        fb_btn(canvas, &mut self.ui_font, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
    }

    pub(super) fn tap_feedback_hint(&mut self, x: i32, y: i32) {
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        if y >= py && y < py + bh {
            if x >= 56 && x < 316 { self.screen = Screen::Settings; self.flash = true; }
            return;
        }
        // 未开启时，地址位置显示「开启 Web 服务」主按钮；点按后开启 Web 服务并显示反馈地址
        if self.web.is_none() && x >= 84 && x < 444 && y >= 180 && y < 264 {
            self.toggle_web_service();
            self.flash = true;
        }
    }
}
