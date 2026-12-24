use super::*;

fn fb_btn(canvas: &mut Canvas, ui: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool, disabled: bool) {
    let r = Canvas::ui_radius(w, h);
    if disabled {
        canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
        canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, G_MUTED_SOFT);
    } else if primary {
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

    fn copy_feedback_url(&mut self) {
        let url = self.feedback_url();
        let cmd = format!("printf '%s' '{}' | xclip -selection clipboard 2>/dev/null", url.replace('\'', ""));
        let c = std::ffi::CString::new(cmd).unwrap();
        let ok = unsafe { libc::system(c.as_ptr()) } == 0;
        self.message = if ok { "已复制反馈地址".to_string() } else { format!("反馈地址：{}", url) };
        self.flash = true;
    }

    pub(super) fn render_feedback_hint(&mut self, canvas: &mut Canvas) {
        let web_on = self.web.is_some();
        let url = self.feedback_url();
        // 顶部
        self.ui_font.draw_text(canvas, 48, 18, "问题反馈", FS_H1, G_INK);
        let st = if web_on { "Web 服务 · 已开启" } else { "Web 服务 · 未开启" };
        let tw = self.ui_font.text_width(st, FS_META) as i32;
        self.ui_font.draw_text(canvas, sw() - 48 - tw, 28, st, FS_META, if web_on { G_INK } else { G_MUTED });
        canvas.fill_rect(0, HEADER_H - 3, sw(), 3, G_BORDER_SOFT);
        // 地址卡片
        draw_ui_card(canvas, 56, 124, sw() - 112, 268, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, 146, "反馈页面地址", 22, G_MUTED);
        self.ui_font.draw_text(canvas, 84, 186, &url, 40, if web_on { G_INK } else { G_MUTED_SOFT });
        self.ui_font.draw_text(canvas, 84, 254, "手机或电脑需与 Kindle 连接同一个 WiFi，再在浏览器打开此地址", 20, G_MUTED_SOFT);
        fb_btn(canvas, &mut self.ui_font, sw() - 280, 180, 196, 72, "复制地址", 26, false, !web_on);
        canvas.fill_round_rect(84, 312, sw() - 168, 52, 12, G_SURFACE_ALT);
        self.ui_font.draw_text(canvas, 102, 326, "反馈在网页中填写和提交；本页仅用于提示操作步骤", 20, G_MUTED);
        // 操作步骤
        draw_ui_card(canvas, 56, 420, sw() - 112, 560, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, 84, 444, "操作步骤", 28, G_INK);
        let steps = [
            ("连接同一 WiFi", "手机或电脑与 Kindle 连接同一个无线网络"),
            ("打开反馈页面", "在浏览器输入上面的地址，进入 /bug 页面"),
            ("填写问题并截取画面", "可多次截取 Kindle 画面，也可手动上传图片，最多 4 张"),
            ("提交并查看进度", "提交后得到反馈编号，可在网页「我的反馈」查看处理状态"),
        ];
        for (i, (title, desc)) in steps.iter().enumerate() {
            let y = 512 + i as i32 * 108;
            canvas.fill_round_rect(84, y, 44, 44, 22, if web_on { 0 } else { G_BORDER });
            let num = (i + 1).to_string();
            self.ui_font.draw_text_box_centered(canvas, 84, y, 44, 44, &num, 24, if web_on { 255 } else { G_MUTED });
            self.ui_font.draw_text(canvas, 148, y - 6, title, 28, if web_on { G_INK } else { G_MUTED });
            self.ui_font.draw_text(canvas, 148, y + 32, desc, 20, G_MUTED_SOFT);
        }
        // 状态卡片
        draw_ui_card(canvas, 56, 1004, sw() - 112, 132, G_BORDER, 2.0);
        if web_on {
            self.ui_font.draw_text(canvas, 84, 1028, &format!("Web 服务已开启（端口 {}）", self.web_port()), 24, G_INK);
            self.ui_font.draw_text(canvas, 84, 1070, "如页面无法访问，请检查手机/电脑是否与 Kindle 连接同一个 WiFi。", 20, G_MUTED);
            fb_btn(canvas, &mut self.ui_font, sw() - 280, 1036, 196, 68, "网络设置", 24, false, false);
        } else {
            self.ui_font.draw_text(canvas, 84, 1028, "Web 服务未开启", 24, G_INK);
            self.ui_font.draw_text(canvas, 84, 1070, "开启后才能通过浏览器访问反馈页面；端口可能被占用，失败会提示。", 20, G_MUTED);
            fb_btn(canvas, &mut self.ui_font, sw() - 340, 1036, 256, 68, "开启 Web 服务", 24, true, false);
        }
        // 底部
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        fb_btn(canvas, &mut self.ui_font, 56, py, 260, bh, "返回", FS_BODY, false, false);
        fb_btn(canvas, &mut self.ui_font, 280, py, 200, bh, "复制地址", FS_BODY, false, !web_on);
        fb_btn(canvas, &mut self.ui_font, sw() - 256, py, 200, bh, "网络设置", FS_BODY, false, false);
    }

    pub(super) fn tap_feedback_hint(&mut self, x: i32, y: i32) {
        let web_on = self.web.is_some();
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        if y >= py && y < py + bh {
            if x >= 56 && x < 316 { self.screen = Screen::Settings; self.flash = true; return; }
            if x >= 280 && x < 480 {
                if web_on { self.copy_feedback_url(); }
                return;
            }
            if x >= sw() - 256 && x < sw() - 56 { self.open_network_settings(); return; }
            return;
        }
        // 地址卡片复制按钮
        if y >= 180 && y < 252 && x >= sw() - 280 && x < sw() - 84 {
            if web_on { self.copy_feedback_url(); }
            return;
        }
        if y >= 1004 && y < 1136 {
            if web_on {
                if y >= 1036 && y < 1104 && x >= sw() - 280 && x < sw() - 84 { self.open_network_settings(); }
            } else if y >= 1036 && y < 1104 && x >= sw() - 340 && x < sw() - 84 {
                self.toggle_web_service();
                self.flash = true;
            }
        }
    }
}
