use super::*;
use super::network::{
    reverse_proxy_base_key, reverse_proxy_enabled, reverse_proxy_preferred,
    reverse_proxy_configured, reverse_proxy_both_configured, reverse_proxy_auto,
};

const PX_X: i32 = 56;
const PX_W: i32 = 1160;
const PX_RIGHT: i32 = PX_X + PX_W; // 1216

struct ProxyLayout {
    top_y: i32,
    top_h: i32,
    off_y: i32,
    off_h: i32,
    line_sec_y: i32,
    line1_y: i32,
    line2_y: i32,
    line_h: i32,
    line_head_h: i32,
    line_rows_top: i32,
    line_row_h: i32,
    line_row_gap: i32,
    auto_sec_y: i32,
    auto_y: i32,
    auto_h: i32,
    diag_sec_y: i32,
    test_y: i32,
    test_h: i32,
    hint_sec_y: i32,
    hints_y: i32,
}

fn px_line_name(kind: u8) -> &'static str {
    if kind == 2 { "Cloudflare Worker" } else { "自建服务器" }
}

impl App {
    pub(super) fn open_proxy_settings(&mut self) {
        self.px_input_field = 0;
        self.message.clear();
        self.screen = Screen::ProxySettings;
        self.flash = true;
    }

    fn draw_proxy_section(&mut self, canvas: &mut Canvas, y: i32, title: &str) {
        self.ui_draw_text(canvas, PX_X, y, title, FS_SECONDARY, G_MUTED);
    }

    fn draw_proxy_line_card(
        &mut self,
        canvas: &mut Canvas,
        y0: i32,
        h: i32,
        kind: u8,
        selected: bool,
        auto_on: bool,
        configured: bool,
        addr_label: &str,
        addr_val: &str,
        key_val: &str,
    ) {
        draw_ui_card(canvas, PX_X, y0, PX_W, h, if selected { G_INK } else { G_BORDER }, if selected { 3.0 } else { 2.0 });
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let pad = 24i32;
        let header_h = lb_body.height.max(40);
        let div_gap1 = 12i32;
        let div_gap2 = 14i32;
        let row_gap = 12i32;
        let row_h = lb_body.height.max(lb_sec.height);
        let head_cy = y0 + pad + header_h / 2;
        // 左侧单选圆点
        let cx = (PX_X + 28 + 20) as f32;
        let cy = head_cy as f32;
        if selected {
            canvas.stroke_circle(cx, cy, 20.0, 2.0, G_INK);
            canvas.fill_circle(cx, cy, 10.0, G_INK);
        } else {
            canvas.stroke_circle(cx, cy, 20.0, 2.0, G_BORDER);
        }
        self.ui_draw_text_ink(canvas, PX_X + 86, head_cy, px_line_name(kind), FS_BODY, G_INK);

        // 右上角状态 chip：高度随字号，中心线与标题同行
        let (chip, solid, muted) = if selected {
            ("首选", true, false)
        } else if !configured {
            ("未配置", false, true)
        } else if auto_on {
            ("备用", false, false)
        } else {
            ("未使用", false, true)
        };
        let tw = self.ui_ink_width(chip, FS_SECONDARY);
        let cw = tw + 32;
        let ch = (lb_sec.height + 10).max(32);
        let chip_x = PX_RIGHT - 28 - cw;
        let chip_y = head_cy - ch / 2;
        if solid {
            canvas.fill_round_rect(chip_x, chip_y, cw, ch, ch / 2, G_INK);
            self.draw_centered_text(canvas, chip_x, chip_y, cw, ch, chip, FS_SECONDARY, 255);
        } else if muted {
            canvas.fill_round_rect(chip_x, chip_y, cw, ch, ch / 2, 255);
            canvas.stroke_round_rect(chip_x, chip_y, cw, ch, ch / 2, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, chip_x, chip_y, cw, ch, chip, FS_SECONDARY, G_MUTED);
        } else {
            canvas.fill_round_rect(chip_x, chip_y, cw, ch, ch / 2, G_SURFACE_ALT);
            canvas.stroke_round_rect(chip_x, chip_y, cw, ch, ch / 2, 2.0, G_INK);
            self.draw_centered_text(canvas, chip_x, chip_y, cw, ch, chip, FS_SECONDARY, G_INK);
        }

        // 卡内分隔线
        let div_y = y0 + pad + header_h + div_gap1;
        canvas.fill_rect(PX_X + 24, div_y, PX_W - 48, 1, G_SUNK);

        // 两行：地址 / 访问 Key（同一行按墨迹中心线对齐）
        let rows_top = div_y + 1 + div_gap2;
        let chev_w = self.ui_ink_width("›", FS_ITEM_TITLE);
        let chev_x = PX_RIGHT - 28 - chev_w;
        let val_right = chev_x - 12;
        let rows: [(i32, &str, &str); 2] = [
            (rows_top + row_h / 2, addr_label, addr_val),
            (rows_top + row_h + row_gap + row_h / 2, "访问 Key", key_val),
        ];
        for (cy, label, val) in rows {
            self.ui_draw_text_ink(canvas, PX_X + 32, cy, label, FS_SECONDARY, G_MUTED);
            let lw = self.ui_ink_width(label, FS_SECONDARY);
            let maxw = (val_right - (PX_X + 32 + lw + 24)).max(60);
            let v = self.ui_fit_text(val, FS_BODY, maxw);
            let vc = if val == "未设置" { G_MUTED } else { G_INK };
            self.ui_draw_text_ink_right(canvas, val_right, cy, &v, FS_BODY, vc);
            self.ui_draw_text_ink(canvas, chev_x, cy, "›", FS_ITEM_TITLE, G_MUTED);
        }
    }

    fn proxy_layout(&self) -> ProxyLayout {
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let enabled = reverse_proxy_enabled(&self.config);
        let top_y = 116;
        let top_total = lb_item.height + 4 + lb_sec.height;
        let top_h = (top_total + 40).max(108);
        let mut y = top_y + top_h + 16;
        let mut L = ProxyLayout {
            top_y, top_h,
            off_y: 0, off_h: 0,
            line_sec_y: 0, line1_y: 0, line2_y: 0, line_h: 0,
            line_head_h: 0, line_rows_top: 0, line_row_h: 0, line_row_gap: 0,
            auto_sec_y: 0, auto_y: 0, auto_h: 0,
            diag_sec_y: 0, test_y: 0, test_h: 0,
            hint_sec_y: 0, hints_y: 0,
        };
        if !enabled {
            let off_total = lb_item.height + 6 + lb_sec.height * 2 + 4;
            L.off_y = y;
            L.off_h = off_total + 48;
            y += L.off_h + 16;
            L.hint_sec_y = y;
            y += lb_sec.height + 8;
            L.hints_y = y;
        } else {
            L.line_sec_y = y;
            y += lb_sec.height + 8;
            let pad = 24i32;
            let header_h = lb_body.height.max(40);
            let row_h = lb_body.height.max(lb_sec.height);
            L.line_h = pad + header_h + 12 + 1 + 14 + row_h * 2 + 12 + pad;
            L.line_head_h = pad + header_h + 6;
            L.line_rows_top = pad + header_h + 12 + 1 + 14;
            L.line_row_h = row_h;
            L.line_row_gap = 12;
            L.line1_y = y;
            y += L.line_h + 16;
            L.line2_y = y;
            y += L.line_h + 16;
            L.auto_sec_y = y;
            y += lb_sec.height + 8;
            let card_total = lb_body.height + 4 + lb_sec.height;
            L.auto_h = card_total + 40;
            L.auto_y = y;
            y += L.auto_h + 16;
            L.diag_sec_y = y;
            y += lb_sec.height + 8;
            L.test_y = y;
            L.test_h = L.auto_h;
            y += L.test_h + 16;
            L.hint_sec_y = y;
            y += lb_sec.height + 8;
            L.hints_y = y;
        }
        L
    }

    pub(super) fn render_proxy_settings(&mut self, canvas: &mut Canvas) {
        self.render_header(canvas, "反代设置", "网络加速 · 反代");
        let enabled = reverse_proxy_enabled(&self.config);
        let L = self.proxy_layout();
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);

        // 总开关卡
        draw_ui_card(canvas, PX_X, L.top_y, PX_W, L.top_h, G_BORDER, 2.0);
        let top_total = lb_item.height + 4 + lb_sec.height;
        let top = L.top_y + (L.top_h - top_total) / 2;
        self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_item.ascent, "启用反代", FS_ITEM_TITLE, G_INK);
        self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_item.height + 4 + lb_sec.ascent, "关闭后所有书源请求直连，不改写请求", FS_SECONDARY, G_MUTED_SOFT);
        self.draw_toggle_switch(canvas, 1096, L.top_y + (L.top_h - 48) / 2, enabled);

        if !enabled {
            draw_ui_card(canvas, PX_X, L.off_y, PX_W, L.off_h, G_BORDER, 2.0);
            let off_total = lb_item.height + 6 + lb_sec.height * 2 + 4;
            let top = L.off_y + (L.off_h - off_total) / 2;
            self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_item.ascent, "反代已关闭", FS_ITEM_TITLE, G_INK);
            let y1 = top + lb_item.height + 6;
            self.ui_draw_text_baseline(canvas, PX_X + 32, y1 + lb_sec.ascent, "所有书源请求直连，不改写请求。", FS_SECONDARY, G_INK2);
            let y2 = y1 + lb_sec.height + 4;
            self.ui_draw_text_baseline(canvas, PX_X + 32, y2 + lb_sec.ascent, "打开上方「启用反代」后可继续配置线路与自动切换。", FS_SECONDARY, G_INK2);

            self.ui_draw_text_ink(canvas, PX_X, L.hint_sec_y + lb_sec.height / 2, "说明", FS_SECONDARY, G_MUTED);
            let hints = [
                "· 关闭反代不会清空线路配置，再次开启后恢复原来的首选线路与地址 / Key。",
                "· 关闭时点击「启用反代」开关会先弹出确认弹窗。",
                "· 只对书源编辑页打开「反代」开关的书源生效；修改立即生效并写入 network.json。",
            ];
            let step = lb_sec.height + 4;
            for (i, line) in hints.iter().enumerate() {
                let t = self.ui_fit_text(line, FS_SECONDARY, PX_W);
                self.ui_draw_text_baseline(canvas, PX_X, L.hints_y + i as i32 * step + lb_sec.ascent, &t, FS_SECONDARY, G_MUTED_SOFT);
            }
        } else {
            let pref = reverse_proxy_preferred(&self.config);
            let self_ok = reverse_proxy_configured(&self.config, 1);
            let cf_ok = reverse_proxy_configured(&self.config, 2);
            let both = self_ok && cf_ok;
            let auto_on = reverse_proxy_auto(&self.config);

            let self_addr = if self.config.network_reverse_proxy.trim().is_empty() { "未设置".to_string() } else { self.config.network_reverse_proxy.trim().to_string() };
            let self_key = if self.config.network_reverse_proxy_key.trim().is_empty() { "未设置".to_string() } else { format!("已设置（{} 位）", self.config.network_reverse_proxy_key.trim().chars().count()) };
            let cf_addr = if self.config.network_cf_proxy.trim().is_empty() { "未设置".to_string() } else { self.config.network_cf_proxy.trim().to_string() };
            let cf_key = if self.config.network_cf_proxy_key.trim().is_empty() { "未设置".to_string() } else { format!("已设置（{} 位）", self.config.network_cf_proxy_key.trim().chars().count()) };

            self.ui_draw_text_ink(canvas, PX_X, L.line_sec_y + lb_sec.height / 2, "线路", FS_SECONDARY, G_MUTED);
            self.draw_proxy_line_card(canvas, L.line1_y, L.line_h, 1, pref == 1, auto_on, self_ok, "服务器地址", &self_addr, &self_key);
            self.draw_proxy_line_card(canvas, L.line2_y, L.line_h, 2, pref == 2, auto_on, cf_ok, "Worker 地址", &cf_addr, &cf_key);

            // 容错：自动切换
            self.ui_draw_text_ink(canvas, PX_X, L.auto_sec_y + lb_sec.height / 2, "容错", FS_SECONDARY, G_MUTED);
            draw_ui_card(canvas, PX_X, L.auto_y, PX_W, L.auto_h, G_BORDER, 2.0);
            let (lcol, scol) = if both { (G_INK, G_MUTED_SOFT) } else { (G_MUTED, G_BORDER) };
            let auto_sub = if !both {
                "需两条线路都填好地址与 Key 后才能开启"
            } else if auto_on {
                "首选失败（超时 / 连接失败 / 5xx）时自动换到备用线路并重试一次"
            } else {
                "关闭：只使用首选线路，请求失败也不切换"
            };
            let auto_sub = self.ui_fit_text(auto_sub, FS_SECONDARY, PX_W - 56 - 92 - 24);
            let auto_total = lb_body.height + 4 + lb_sec.height;
            let top = L.auto_y + (L.auto_h - auto_total) / 2;
            self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_body.ascent, "自动切换", FS_BODY, lcol);
            self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_body.height + 4 + lb_sec.ascent, &auto_sub, FS_SECONDARY, scol);
            if both {
                self.draw_toggle_switch(canvas, 1096, L.auto_y + (L.auto_h - 48) / 2, auto_on);
            } else {
                self.draw_toggle_disabled(canvas, 1096, L.auto_y + (L.auto_h - 48) / 2);
            }

            // 诊断：测试反代
            self.ui_draw_text_ink(canvas, PX_X, L.diag_sec_y + lb_sec.height / 2, "诊断", FS_SECONDARY, G_MUTED);
            draw_ui_card(canvas, PX_X, L.test_y, PX_W, L.test_h, G_BORDER, 2.0);
            let test_val = if self.px_test_result.is_empty() {
                "点击测试（经反代请求 www.350zw.com）".to_string()
            } else {
                self.px_test_result.clone()
            };
            let test_sub = if auto_on {
                "测试当前首选线路；失败时按自动切换换到备用并重试一次"
            } else {
                "测试当前首选线路；自动切换关闭时不换线"
            };
            let title_w = self.ui_ink_width("测试反代", FS_BODY);
            let tv_max = (PX_RIGHT - 28 - (PX_X + 32 + title_w + 24)).max(120);
            let tv = self.ui_fit_text(&test_val, FS_BODY, tv_max);
            let test_sub = self.ui_fit_text(test_sub, FS_SECONDARY, PX_W - 64);
            let test_total = lb_body.height + 4 + lb_sec.height;
            let top = L.test_y + (L.test_h - test_total) / 2;
            let row_cy = top + lb_body.height / 2;
            self.ui_draw_text_ink(canvas, PX_X + 32, row_cy, "测试反代", FS_BODY, G_INK);
            self.ui_draw_text_ink_right(canvas, PX_RIGHT - 28, row_cy, &tv, FS_BODY, G_INK2);
            self.ui_draw_text_baseline(canvas, PX_X + 32, top + lb_body.height + 4 + lb_sec.ascent, &test_sub, FS_SECONDARY, G_MUTED_SOFT);

            // 说明
            self.ui_draw_text_ink(canvas, PX_X, L.hint_sec_y + lb_sec.height / 2, "说明", FS_SECONDARY, G_MUTED);
            let hints = [
                if auto_on { "· 点线路卡左侧圆点切换「首选」；自动切换开启时首选失败会在两条线路间自动换线。" } else { "· 点线路卡左侧圆点切换「首选」；自动切换关闭时只使用首选线路，不会换线。" },
                "· 自动切换开启需要两条线路都填好地址与 Key；只配一条时开关置灰并提示。",
                "· 只对书源编辑页打开「反代」开关的书源生效；修改立即生效并写入 network.json。",
            ];
            let step = lb_sec.height + 4;
            for (i, line) in hints.iter().enumerate() {
                let t = self.ui_fit_text(line, FS_SECONDARY, PX_W);
                self.ui_draw_text_baseline(canvas, PX_X, L.hints_y + i as i32 * step + lb_sec.ascent, &t, FS_SECONDARY, G_MUTED_SOFT);
            }
        }

        if !self.message.is_empty() {
            let m = truncate(&self.message, 54);
            self.draw_centered_text(canvas, 56, 1540, SCREEN_W as i32 - 112, 40, &m, FS_SECONDARY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.ui_draw_text_ink(canvas, 336, 1632, "修改立即生效 · 保存在本机", FS_CONTROL, G_MUTED);
    }

    pub(super) fn set_reverse_proxy_enabled(&mut self, enabled: bool) {
        self.config.network_reverse_proxy_enabled = Some(enabled);
        if enabled {
            if self.config.network_reverse_proxy_mode != Some(1) && self.config.network_reverse_proxy_mode != Some(2) {
                let pref = if reverse_proxy_configured(&self.config, 1) {
                    1
                } else if reverse_proxy_configured(&self.config, 2) {
                    2
                } else {
                    1
                };
                self.config.network_reverse_proxy_mode = Some(pref);
            }
        }
        self.px_test_result.clear();
        self.px_test_ok = false;
        self.apply_network_config();
        self.message = if enabled { "反代已开启".to_string() } else { "反代已关闭".to_string() };
        self.flash = true;
    }

    fn toggle_proxy_auto(&mut self) {
        if !reverse_proxy_both_configured(&self.config) {
            let self_ok = reverse_proxy_configured(&self.config, 1);
            let cf_ok = reverse_proxy_configured(&self.config, 2);
            let missing = if !self_ok && !cf_ok {
                "请先完善「自建服务器」与「Cloudflare Worker」的地址与 Key。"
            } else if !self_ok {
                "请先完善「自建服务器」的地址与 Key。"
            } else {
                "请先完善「Cloudflare Worker」的地址与 Key。"
            };
            self.dialog = Some(Dialog {
                text: "无法开启自动切换".to_string(),
                detail: format!("自动切换需要两条线路都配置完整，首选失败时才会换到另一条重试。\n{}", missing),
                action: DialogAction::ProxyAutoUnavailable,
            });
            self.flash = true;
            return;
        }
        let next = !reverse_proxy_auto(&self.config);
        self.config.network_reverse_proxy_strategy = Some(if next { 1 } else { 0 });
        self.px_test_result.clear();
        self.px_test_ok = false;
        self.apply_network_config();
        self.message = if next { "自动切换已开启".to_string() } else { "自动切换已关闭".to_string() };
        self.flash = true;
    }

    pub(super) fn tap_proxy_settings(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::NetworkSettings;
            self.message.clear();
            self.flash = true;
            return;
        }
        if x < PX_X || x >= PX_RIGHT { return; }
        let L = self.proxy_layout();
        // 总开关卡
        if y >= L.top_y && y < L.top_y + L.top_h {
            if reverse_proxy_enabled(&self.config) {
                self.dialog = Some(Dialog {
                    text: "关闭反代？".to_string(),
                    detail: "关闭后所有书源请求将直接直连，不再改写为反代地址。\n线路地址与 Key 会保留，重新开启后恢复。".to_string(),
                    action: DialogAction::DisableProxy,
                });
                self.flash = true;
            } else {
                self.set_reverse_proxy_enabled(true);
            }
            return;
        }
        if !reverse_proxy_enabled(&self.config) { return; }

        // 两条线路卡
        let line = if y >= L.line1_y && y < L.line1_y + L.line_h {
            Some((1u8, L.line1_y))
        } else if y >= L.line2_y && y < L.line2_y + L.line_h {
            Some((2u8, L.line2_y))
        } else {
            None
        };
        if let Some((kind, top)) = line {
            if y < top + L.line_head_h {
                if reverse_proxy_preferred(&self.config) != kind {
                    self.config.network_reverse_proxy_mode = Some(kind);
                    self.px_test_result.clear();
                    self.px_test_ok = false;
                    self.apply_network_config();
                    self.message = format!("首选线路：{}", px_line_name(kind));
                    self.flash = true;
                }
                return;
            }
            let is_key = y >= top + L.line_rows_top + L.line_row_h + L.line_row_gap / 2;
            let idx: u8 = match (kind, is_key) {
                (1, false) => 0,
                (1, true) => 1,
                (2, false) => 2,
                _ => 3,
            };
            self.px_input_field = idx;
            self.ime.clear();
            let text = match idx {
                0 => self.config.network_reverse_proxy.clone(),
                1 => self.config.network_reverse_proxy_key.clone(),
                2 => self.config.network_cf_proxy.clone(),
                _ => self.config.network_cf_proxy_key.clone(),
            };
            self.ime.set_text(text);
            self.ime.ascii = true;
            self.open_keyboard(KeyboardTarget::ProxyInput);
            return;
        }

        // 自动切换行
        if y >= L.auto_y && y < L.auto_y + L.auto_h {
            self.toggle_proxy_auto();
            return;
        }

        // 测试行
        if y >= L.test_y && y < L.test_y + L.test_h {
            self.start_proxy_test();
        }
    }

    fn start_proxy_test(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let (base, key) = reverse_proxy_base_key(&self.config);
        let base = base.to_string();
        let key = key.to_string();
        if base.is_empty() || key.is_empty() {
            self.px_test_result = "请先填写地址和 Key".to_string();
            self.px_test_ok = false;
            self.flash = true;
            return;
        }
        let url = format!("{}/p/{}/https/www.350zw.com/", base.trim_end_matches('/'), key);
        self.px_test_result = "正在测试…".to_string();
        self.px_test_ok = false;
        self.message.clear();
        self.flash = true;
        let req = WorkerRequest::HttpGet { url, timeout: 15 };
        let started = std::time::Instant::now();
        let ok = self.send_job(PendingJob::ProxyTest { started }, req, Duration::from_secs(20));
        if !ok {
            self.px_test_result = "测试失败：后台任务启动失败".to_string();
        }
    }

    pub(super) fn finish_proxy_test(&mut self, started: std::time::Instant, res: Result<serde_json::Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                let len = v.as_str().map(|s| s.len()).unwrap_or(0);
                self.px_test_result = format!("✓ 成功 · {} ms · {} 字节", ms, len);
                self.px_test_ok = true;
            }
            Err(e) => {
                self.px_test_result = format!("失败：{}", truncate(&e, 34));
                self.px_test_ok = false;
            }
        }
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn submit_proxy_input(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let val = self.ime.keyword();
        let field = self.px_input_field;
        let was_auto = self.config.network_reverse_proxy_strategy.unwrap_or(0) != 0;
        let saved_msg;
        if field == 0 || field == 2 {
            let p = val.trim().trim_end_matches('/').to_string();
            if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://")) {
                self.message = "地址需以 http:// 或 https:// 开头".to_string();
                self.flash = true;
                return;
            }
            if field == 0 { self.config.network_reverse_proxy = p; } else { self.config.network_cf_proxy = p; }
            saved_msg = if field == 0 { "服务器地址已保存" } else { "Worker 地址已保存" };
        } else {
            let k = val.trim().to_string();
            if field == 1 { self.config.network_reverse_proxy_key = k; } else { self.config.network_cf_proxy_key = k; }
            saved_msg = "访问 Key 已保存";
        }
        self.apply_network_config();
        let auto_off = was_auto && self.config.network_reverse_proxy_strategy.unwrap_or(0) == 0;
        self.message = if auto_off { format!("{}，自动切换已关闭", saved_msg) } else { saved_msg.to_string() };
        self.px_test_result.clear();
        self.px_test_ok = false;
        self.ime.clear();
        self.keyboard.close();
        self.flash = true;
    }
}
