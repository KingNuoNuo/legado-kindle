use super::*;
use super::network::{reverse_proxy_mode, reverse_proxy_base_key, reverse_proxy_summary};

const PX_ROW_X: i32 = 56;
const PX_ROW_W: i32 = 1160;

fn px_mode_name(m: u8) -> &'static str {
    match m { 1 => "自建服务器", 2 => "Cloudflare Worker", _ => "关闭" }
}

impl App {
    pub(super) fn open_proxy_settings(&mut self) {
        self.px_input_field = 0;
        self.message.clear();
        self.screen = Screen::ProxySettings;
        self.flash = true;
    }

    fn draw_proxy_card_row(&mut self, canvas: &mut Canvas, y: i32, h: i32, label: &str, value: &str, sub: &str) {
        draw_ui_card(canvas, PX_ROW_X, y, PX_ROW_W, h, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, PX_ROW_X + 28, y + 16, label, 27, G_INK);
        let val = self.ui_fit_text(value, 25, 620);
        let vw = self.ui_text_width(&val, 25) as i32;
        self.ui_draw_text(canvas, PX_ROW_X + PX_ROW_W - 28 - vw, y + 18, &val, 25, G_INK2);
        if !sub.is_empty() {
            let s = self.ui_fit_text(sub, 20, PX_ROW_W - 56);
            self.ui_draw_text(canvas, PX_ROW_X + 28, y + 56, &s, 20, G_MUTED_SOFT);
        }
    }

    fn draw_proxy_section(&mut self, canvas: &mut Canvas, y: i32, title: &str) {
        self.ui_draw_text(canvas, 56, y, title, 22, G_MUTED);
    }

    pub(super) fn render_proxy_settings(&mut self, canvas: &mut Canvas) {
        self.ui_font.draw_text(canvas, 56, 22, "反代设置", FS_H1, G_INK);
        let meta = "网络加速 · 反代";
        let mw = self.ui_font.text_width(meta, FS_META) as i32;
        self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);

        let mode = reverse_proxy_mode(&self.config);
        self.draw_proxy_section(canvas, 108, "模式");
        let cards = [("关闭", "不用反代", 0u8), ("自建服务器", "自己的 VPS / 云服务器", 1u8), ("Cloudflare Worker", "免服务器 · 边缘节点", 2u8)];
        for (i, (title, sub, m)) in cards.iter().enumerate() {
            let x = 56 + i as i32 * 392;
            if *m == mode {
                canvas.fill_rect(x, 142, 376, 132, 0);
                self.draw_centered_text(canvas, x, 142 + 36, 376, 40, title, 28, 255);
                self.draw_centered_text(canvas, x, 142 + 86, 376, 26, sub, 20, 205);
            } else {
                canvas.fill_rect(x, 142, 376, 132, G_SURFACE_ALT);
                canvas.frame_rect(x, 142, 376, 132, 2, G_BORDER);
                self.draw_centered_text(canvas, x, 142 + 36, 376, 40, title, 28, G_INK);
                self.draw_centered_text(canvas, x, 142 + 86, 376, 26, sub, 20, G_MUTED);
            }
        }

        if mode == 0 {
            self.draw_proxy_section(canvas, 304, "当前状态");
            draw_ui_card(canvas, PX_ROW_X, 338, PX_ROW_W, 264, G_BORDER, 2.0);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 364, "未启用反代", 30, G_INK);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 420, "所有书源请求仍由本机网络直接发出。", 23, G_INK2);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 458, "遇到打不开的站点时，在顶部切换到下面任一模式：", 23, G_INK2);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 500, "· 自建服务器 —— 有 VPS / 云服务器，部署前缀反代程序", 23, G_INK2);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 538, "· Cloudflare Worker —— 免服务器，部署一个 Worker 脚本", 23, G_INK2);

            self.draw_proxy_section(canvas, 638, "书源端");
            self.draw_proxy_card_row(canvas, 672, 104, "书源开关", "沿用书源编辑页第一行", "启用任一种反代模式后，仍需在具体书源打开「反代」开关，该源才会走反代");

            self.draw_proxy_section(canvas, 806, "说明");
            let hints = [
                "· 关闭状态不会改动任何请求，原有代理 / 直连设置保持原样。",
                "· 重新打开「自建服务器」或「Cloudflare Worker」时，会保留上次填写的地址与 Key。",
                "· 测试反代只在选中后两种模式时出现；关闭状态不显示测试项。",
            ];
            for (i, line) in hints.iter().enumerate() {
                let t = self.ui_fit_text(line, 21, PX_ROW_W);
                self.ui_draw_text(canvas, 56, 840 + i as i32 * 34, &t, 21, G_MUTED_SOFT);
            }
        } else {
            let is_self = mode == 1;
            self.draw_proxy_section(canvas, 304, if is_self { "自建服务器配置" } else { "Cloudflare Worker 配置" });
            let (base, key) = if is_self {
                (self.config.network_reverse_proxy.trim(), self.config.network_reverse_proxy_key.trim())
            } else {
                (self.config.network_cf_proxy.trim(), self.config.network_cf_proxy_key.trim())
            };
            let base_val = if base.is_empty() { "未设置".to_string() } else { base.to_string() };
            let key_val = if key.is_empty() { "未设置".to_string() } else { format!("已设置（{} 位）", key.chars().count()) };
            let (base_sub, key_sub) = if is_self {
                ("gh-proxy 风格前缀，如 http://proxy.example.com:18080（点击编辑，留空清除）", "与服务端访问 Key 一致；点击编辑，留空清除")
            } else {
                ("如 https://biqu-proxy.example.workers.dev，也支持绑定的自定义域名（点击编辑，留空清除）", "与 Worker 环境变量 AUTH_KEY 一致；点击编辑，留空清除")
            };
            self.draw_proxy_card_row(canvas, 338, 104, if is_self { "服务器地址" } else { "Worker 地址" }, &base_val, base_sub);
            self.draw_proxy_card_row(canvas, 454, 104, "访问 Key", &key_val, key_sub);

            self.draw_proxy_section(canvas, 586, "连接测试");
            let test_val = if self.px_test_result.is_empty() { "点击测试（经反代请求 www.350zw.com）".to_string() } else { self.px_test_result.clone() };
            self.draw_proxy_card_row(canvas, 620, 104, "测试反代", &test_val, "验证当前模式的地址与 Key 是否可用；失败时显示原因");

            self.draw_proxy_section(canvas, 752, "地址改写示例");
            draw_ui_card(canvas, PX_ROW_X, 786, PX_ROW_W, 196, G_BORDER, 2.0);
            let ex_base = if is_self { "http://proxy.example.com:18080" } else { "https://biqu-proxy.example.workers.dev" };
            self.ui_draw_text(canvas, PX_ROW_X + 28, 800, "目标　https://www.350zw.com/sort/1/1/", 21, G_MUTED);
            let ex = format!("改写　{}/p/k1a2b3c4/https/www.350zw.com/sort/1/1/", ex_base);
            let ex = self.ui_fit_text(&ex, 21, PX_ROW_W - 56);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 840, &ex, 21, G_INK);
            self.ui_draw_text(canvas, PX_ROW_X + 28, 900, "书源未打开「反代」开关时仍走原地址直连", 21, G_MUTED);

            self.draw_proxy_section(canvas, 1010, "说明");
            let hints = [
                "· 只对书源编辑页第一行打开了「反代」开关的书源生效，其他书源保持直连。".to_string(),
                "· 自建服务器：在服务器部署支持 /p/ 前缀的反代程序（可复用现有端口）。".to_string(),
                "· Cloudflare Worker：在 Cloudflare 创建 Worker 并填入反代脚本与 AUTH_KEY。".to_string(),
                "· 修改立即生效并写入 network.json；应用重启后自动恢复。".to_string(),
            ];
            for (i, line) in hints.iter().enumerate() {
                let t = self.ui_fit_text(line, 21, PX_ROW_W);
                self.ui_draw_text(canvas, 56, 1044 + i as i32 * 34, &t, 21, G_MUTED_SOFT);
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 54);
            self.ui_draw_text_centered(canvas, 56, 1540, SCREEN_W as i32 - 112, 38, &m, FS_META, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.ui_font.draw_text_ink_left_center_y(canvas, 336, 1632, "修改立即生效 · 保存在本机", 24, G_MUTED);
    }

    pub(super) fn tap_proxy_settings(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::NetworkSettings;
            self.message.clear();
            self.flash = true;
            return;
        }
        let mode = reverse_proxy_mode(&self.config);
        if y >= 142 && y < 274 {
            let picked = if x >= 840 && x < 1216 { 2u8 } else if x >= 448 && x < 824 { 1u8 } else if x >= 56 && x < 432 { 0u8 } else { mode };
            if picked != mode || self.config.network_reverse_proxy_mode != Some(picked) {
                self.config.network_reverse_proxy_mode = Some(picked);
                self.px_test_result.clear();
                self.px_test_ok = false;
                self.apply_network_config();
                self.message = format!("反代模式：{}", px_mode_name(picked));
                self.flash = true;
            }
            return;
        }
        if mode == 0 || x < PX_ROW_X || x >= PX_ROW_X + PX_ROW_W { return; }
        let field = if y >= 338 && y < 442 { Some(0u8) } else if y >= 454 && y < 558 { Some(1u8) } else { None };
        if let Some(f) = field {
            let idx = if mode == 1 { f } else { f + 2 };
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
        if y >= 620 && y < 724 {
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
        if field == 0 || field == 2 {
            let p = val.trim().trim_end_matches('/').to_string();
            if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://")) {
                self.message = "地址需以 http:// 或 https:// 开头".to_string();
                self.flash = true;
                return;
            }
            if field == 0 { self.config.network_reverse_proxy = p; } else { self.config.network_cf_proxy = p; }
            self.apply_network_config();
            self.message = if field == 0 { "服务器地址已保存".to_string() } else { "Worker 地址已保存".to_string() };
        } else {
            let k = val.trim().to_string();
            if field == 1 { self.config.network_reverse_proxy_key = k; } else { self.config.network_cf_proxy_key = k; }
            self.apply_network_config();
            self.message = "访问 Key 已保存".to_string();
        }
        self.px_test_result.clear();
        self.px_test_ok = false;
        self.ime.clear();
        self.keyboard.close();
        self.flash = true;
    }
}
