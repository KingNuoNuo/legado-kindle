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

    fn feedback_enable_btn(&self) -> (i32, i32, i32, i32) {
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let label_top = 112 + 24;
        let main_top = label_top + lb_sec.height + 6;
        let btn_h = (lb_item.height + 20).max(84);
        (84, main_top, 360, btn_h)
    }

    pub(super) fn render_feedback_hint(&mut self, canvas: &mut Canvas) {
        let web_on = self.web.is_some();
        let st = if web_on { "Web 服务 · 已开启" } else { "Web 服务 · 未开启" };
        self.render_header(canvas, "问题反馈", st);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);

        // 地址卡片：高度由内容行盒推导
        let card_y = 112i32;
        let pad = 24i32;
        let label_top = card_y + pad;
        let main_top = label_top + lb_sec.height + 6;
        let main_h = if web_on { lb_title.height } else { self.feedback_enable_btn().3 };
        let desc_top = main_top + main_h + 12;
        let pill_h = (lb_sec.height + 16).max(52);
        let pill_top = desc_top + lb_sec.height + 12;
        let card_h = pill_top + pill_h + pad - card_y;
        draw_ui_card(canvas, 56, card_y, sw() - 112, card_h, G_BORDER, 2.0);
        self.ui_draw_text_baseline(canvas, 84, label_top + lb_sec.ascent, "反馈页面地址", FS_SECONDARY, G_MUTED);
        if web_on {
            let url = self.feedback_url();
            let url_fit = self.ui_fit_text(&url, FS_TITLE, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, main_top + lb_title.ascent, &url_fit, FS_TITLE, G_INK);
            let desc = self.ui_fit_text("手机或电脑需与 Kindle 连接同一个 WiFi，再在浏览器打开此地址", FS_SECONDARY, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, desc_top + lb_sec.ascent, &desc, FS_SECONDARY, G_MUTED_SOFT);
        } else {
            let (bx, by, bw, bh) = self.feedback_enable_btn();
            fb_btn(canvas, &mut self.ui_font, bx, by, bw, bh, "开启 Web 服务", FS_ITEM_TITLE, true);
            let desc = self.ui_fit_text("开启后才能通过浏览器访问反馈页面；端口可能被占用，失败会提示。", FS_SECONDARY, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, desc_top + lb_sec.ascent, &desc, FS_SECONDARY, G_MUTED_SOFT);
        }
        canvas.fill_round_rect(84, pill_top, sw() - 168, pill_h, 12, G_SURFACE_ALT);
        let pill_text = self.ui_fit_text("反馈在网页中填写和提交；本页仅用于提示操作步骤", FS_SECONDARY, sw() - 168 - 36);
        self.ui_draw_text_ink(canvas, 102, pill_top + pill_h / 2, &pill_text, FS_SECONDARY, G_MUTED);

        // 操作步骤：按剩余高度铺满（时间线 + 均分槽位）
        let steps_y = card_y + card_h + 20;
        let steps_bottom = SUB_BOTTOM_Y80 - 24;
        let steps_h = (steps_bottom - steps_y).max(320);
        draw_ui_card(canvas, 56, steps_y, sw() - 112, steps_h, G_BORDER, 2.0);
        let title_top = steps_y + 24;
        self.ui_draw_text_baseline(canvas, 84, title_top + lb_item.ascent, "操作步骤", FS_ITEM_TITLE, G_INK);
        let steps = [
            ("连接同一 WiFi", "手机或电脑与 Kindle 连接同一个无线网络"),
            ("打开反馈页面", "在浏览器输入上面的地址，进入 /bug 页面"),
            ("填写问题并截取画面", "可多次截取 Kindle 画面，也可手动上传图片，最多 4 张"),
            ("提交并查看进度", "提交后得到反馈编号，可在网页「我的反馈」查看处理状态"),
        ];
        let top = title_top + lb_item.height + 16;
        let bottom = steps_y + steps_h - 24;
        let slot_h = ((bottom - top) / 4).max(96);
        let circle = 56i32;
        let cx = 84i32;
        let desc_max = (sw() - 112 - 28 - (cx + circle + 20)).max(160);
        let mut title_cys: Vec<i32> = Vec::new();
        let mut plans: Vec<(String, String, i32, i32)> = Vec::new();
        for i in 0..4 {
            let (title, desc) = steps[i];
            let tfit = self.ui_fit_text(title, FS_ITEM_TITLE, desc_max);
            let dfit = self.ui_fit_text(desc, FS_SECONDARY, desc_max);
            let slot_top = top + i as i32 * slot_h;
            let (cy1, cy2) = self.ui_pair_centers(slot_top, slot_h, &tfit, FS_ITEM_TITLE, &dfit, FS_SECONDARY);
            title_cys.push(cy1);
            plans.push((tfit, dfit, cy1, cy2));
        }
        for i in 0..4 {
            let slot_top = top + i as i32 * slot_h;
            let title_cy = title_cys[i];
            let circle_y = title_cy - circle / 2;
            if i < 3 {
                let next_cy = title_cys[i + 1];
                let y1 = circle_y + circle + 12;
                let y2 = next_cy - circle / 2 - 12;
                if y2 > y1 { canvas.fill_rect(cx + circle / 2 - 1, y1, 2, y2 - y1, G_SUNK); }
            }
            canvas.fill_round_rect(cx, circle_y, circle, circle, circle / 2, if web_on { 0 } else { G_BORDER });
            let num = (i + 1).to_string();
            self.draw_centered_text(canvas, cx, circle_y, circle, circle, &num, FS_BODY, if web_on { 255 } else { G_MUTED });
            let (ref tfit, ref dfit, cy1, cy2) = plans[i];
            self.ui_draw_text_ink(canvas, cx + circle + 20, cy1, tfit, FS_ITEM_TITLE, if web_on { G_INK } else { G_MUTED });
            self.ui_draw_text_ink(canvas, cx + circle + 20, cy2, dfit, FS_SECONDARY, G_MUTED_SOFT);
            let _ = slot_top;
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
        if self.web.is_none() {
            let (bx, by, bw, bh) = self.feedback_enable_btn();
            if x >= bx && x < bx + bw && y >= by && y < by + bh {
                self.toggle_web_service();
                self.flash = true;
            }
        }
    }
}
