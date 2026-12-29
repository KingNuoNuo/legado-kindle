use super::*;

const NET_ROW_X: i32 = 56;
const NET_ROW_W: i32 = SCREEN_W as i32 - 112;
const NET_ROW_H: i32 = 88;
const NET_ROW_STEP: i32 = 96;
const NET_BOTTOM_Y: i32 = SCREEN_H as i32 - 24 - 80;
const NET_CHECK_TIMEOUTS: [u64; 7] = [10, 15, 20, 25, 30, 45, 60];
const NET_PREFETCH_OPTS: [u8; 4] = [0, 1, 3, 5];
/// 11 行：连接(0-5) / 传送服务(6-7) / 预下载(8) / 诊断(9-10)
const NET_ROW_Y: [i32; 11] = [142, 238, 334, 430, 526, 622, 778, 874, 1030, 1186, 1282];
const NET_SEC_CONNECT_Y: i32 = 108;
const NET_SEC_WEB_Y: i32 = 744;
const NET_SEC_PREFETCH_Y: i32 = 996;
const NET_SEC_DIAG_Y: i32 = 1152;

pub(super) fn local_ipv4() -> Option<String> {
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 { return None; }
        let mut cur = ifap;
        let mut found: Option<String> = None;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null() {
                let fam = (*ifa.ifa_addr).sa_family as i32;
                if fam == libc::AF_INET {
                    let flags = ifa.ifa_flags as i32;
                    if flags & libc::IFF_UP != 0 && flags & libc::IFF_LOOPBACK == 0 {
                        let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                        let ip = u32::from_be(sin.sin_addr.s_addr);
                        if ip != 0 {
                            found = Some(format!("{}.{}.{}.{}", (ip >> 24) & 255, (ip >> 16) & 255, (ip >> 8) & 255, ip & 255));
                            break;
                        }
                    }
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
        found
    }
}

fn proxy_mode_name(m: u8) -> &'static str {
    match m { 1 => "手动代理", 2 => "直连", _ => "跟随系统" }
}

/// 旧配置兼容：反代模式 0 关闭 1 自建服务器 2 Cloudflare Worker。
/// 旧配置没有 mode 字段时：自建地址与 Key 都已填写则按自建服务器处理。
pub(crate) fn reverse_proxy_mode(c: &ReadConfig) -> u8 {
    match c.network_reverse_proxy_mode {
        Some(m) => m.min(2),
        None => if reverse_proxy_configured(c, 1) { 1 } else { 0 },
    }
}

/// 某条线路是否配置完整（地址与 Key 都非空）。
pub(crate) fn reverse_proxy_configured(c: &ReadConfig, line: u8) -> bool {
    match line {
        1 => !c.network_reverse_proxy.trim().is_empty() && !c.network_reverse_proxy_key.trim().is_empty(),
        2 => !c.network_cf_proxy.trim().is_empty() && !c.network_cf_proxy_key.trim().is_empty(),
        _ => false,
    }
}

pub(crate) fn reverse_proxy_both_configured(c: &ReadConfig) -> bool {
    reverse_proxy_configured(c, 1) && reverse_proxy_configured(c, 2)
}

/// 反代总开关；缺省（旧配置）时：旧 mode 非 0 视为启用。
pub(crate) fn reverse_proxy_enabled(c: &ReadConfig) -> bool {
    match c.network_reverse_proxy_enabled {
        Some(v) => v,
        None => reverse_proxy_mode(c) != 0,
    }
}

/// 首选线路：1 自建服务器 2 Cloudflare Worker。
pub(crate) fn reverse_proxy_preferred(c: &ReadConfig) -> u8 {
    match c.network_reverse_proxy_mode {
        Some(2) => 2,
        _ => 1,
    }
}

/// 首选线路名（写入 network.json / 发给引擎的 mode）。
pub(crate) fn reverse_proxy_mode_str(c: &ReadConfig) -> &'static str {
    if reverse_proxy_preferred(c) == 2 { "cf" } else { "self" }
}

/// 自动切换开关（策略为自动且两条线路都配置完整时生效）。
pub(crate) fn reverse_proxy_auto(c: &ReadConfig) -> bool {
    c.network_reverse_proxy_strategy.unwrap_or(0) != 0 && reverse_proxy_both_configured(c)
}

pub(crate) fn reverse_proxy_strategy_str(c: &ReadConfig) -> &'static str {
    if reverse_proxy_auto(c) { "auto" } else { "fixed" }
}

/// 测试/摘要使用的地址与 Key：关闭时为空；启用时取首选线路。
pub(super) fn reverse_proxy_base_key(c: &ReadConfig) -> (&str, &str) {
    if !reverse_proxy_enabled(c) { return ("", ""); }
    match reverse_proxy_preferred(c) {
        2 => (c.network_cf_proxy.trim(), c.network_cf_proxy_key.trim()),
        _ => (c.network_reverse_proxy.trim(), c.network_reverse_proxy_key.trim()),
    }
}

pub(super) fn reverse_proxy_summary(c: &ReadConfig) -> String {
    if !reverse_proxy_enabled(c) { return "已关闭".to_string(); }
    let pref = reverse_proxy_preferred(c);
    let name = if pref == 2 { "Cloudflare Worker" } else { "自建服务器" };
    if !reverse_proxy_configured(c, pref) {
        return format!("{} · 未配置", name);
    }
    if reverse_proxy_auto(c) {
        format!("{} · 自动切换", name)
    } else {
        format!("{} · 已配置", name)
    }
}

impl App {
    pub(super) fn write_network_config(&self) {
        let mode = match self.config.network_proxy_mode { 1 => "manual", 2 => "direct", _ => "system" };
        let rp_mode = reverse_proxy_mode_str(&self.config);
        let v = serde_json::json!({
            "proxy_mode": mode,
            "proxy": self.config.network_proxy.trim(),
            "user_agent": self.config.network_user_agent.trim(),
            "reverse_proxy_enabled": reverse_proxy_enabled(&self.config),
            "reverse_proxy_mode": rp_mode,
            "reverse_proxy_strategy": reverse_proxy_strategy_str(&self.config),
            "reverse_proxy": self.config.network_reverse_proxy.trim(),
            "reverse_proxy_key": self.config.network_reverse_proxy_key.trim(),
            "cf_proxy": self.config.network_cf_proxy.trim(),
            "cf_proxy_key": self.config.network_cf_proxy_key.trim(),
        });
        let _ = fs::create_dir_all(&self.store.dir);
        let _ = fs::write(self.store.dir.join("network.json"), serde_json::to_string_pretty(&v).unwrap_or_default());
    }

    pub(super) fn apply_network_config(&mut self) {
        // 任一条线路被清空后自动切换失效，回落固定选择
        if self.config.network_reverse_proxy_strategy.unwrap_or(0) != 0 && !reverse_proxy_both_configured(&self.config) {
            self.config.network_reverse_proxy_strategy = Some(0);
        }
        self.store.save_config(&self.config);
        self.write_network_config();
        if let Some(c) = self.client.as_mut() {
            if c.is_running() {
                let mode = match self.config.network_proxy_mode { 1 => "manual", 2 => "direct", _ => "system" };
                let rp_mode = reverse_proxy_mode_str(&self.config);
                let rp_enabled = reverse_proxy_enabled(&self.config);
                let rp_strategy = reverse_proxy_strategy_str(&self.config);
                let req = WorkerRequest::Configure {
                    proxy_mode: mode.to_string(),
                    proxy: self.config.network_proxy.trim().to_string(),
                    user_agent: self.config.network_user_agent.trim().to_string(),
                    reverse_proxy_mode: rp_mode.to_string(),
                    reverse_proxy_enabled: Some(rp_enabled),
                    reverse_proxy: self.config.network_reverse_proxy.trim().to_string(),
                    reverse_proxy_key: self.config.network_reverse_proxy_key.trim().to_string(),
                    cf_proxy: self.config.network_cf_proxy.trim().to_string(),
                    cf_proxy_key: self.config.network_cf_proxy_key.trim().to_string(),
                    reverse_proxy_strategy: rp_strategy.to_string(),
                };
                let _ = c.request_sync(req, Duration::from_secs(3));
            }
        }
    }

    pub(super) fn reset_network_settings(&mut self) {
        self.config.network_proxy_mode = 0;
        self.config.network_proxy.clear();
        self.config.network_user_agent.clear();
        self.config.network_reverse_proxy_enabled = Some(false);
        self.config.network_reverse_proxy_mode = Some(1);
        self.config.network_reverse_proxy_strategy = Some(0);
        self.config.network_reverse_proxy.clear();
        self.config.network_reverse_proxy_key.clear();
        self.config.network_cf_proxy.clear();
        self.config.network_cf_proxy_key.clear();
        self.config.source_check_timeout_secs = 25;
        self.config.search_threads = 16;
        self.config.prefetch_chapters = 3;
        self.apply_network_config();
        self.net_test_result.clear();
        self.px_test_result.clear();
        self.px_test_ok = false;
        self.message = "网络设置已恢复默认".to_string();
        self.flash = true;
    }

    pub(super) fn open_network_settings(&mut self) {
        self.net_input_field = 0;
        self.message.clear();
        self.screen = Screen::NetworkSettings;
        self.flash = true;
    }

    fn start_net_test(&mut self) {
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        self.net_test_result = "正在测试…".to_string();
        self.net_test_ok = false;
        self.message.clear();
        self.flash = true;
        let req = WorkerRequest::HttpGet { url: "https://www.baidu.com/".to_string(), timeout: 10 };
        let started = std::time::Instant::now();
        let ok = self.send_job(PendingJob::NetTest { started }, req, Duration::from_secs(15));
        if !ok { self.net_test_result = "测试失败：后台任务启动失败".to_string(); }
    }

    pub(super) fn finish_net_test(&mut self, started: std::time::Instant, res: Result<serde_json::Value, String>) {
        let ms = started.elapsed().as_millis();
        match res {
            Ok(v) => {
                let len = v.as_str().map(|s| s.len()).unwrap_or(0);
                self.net_test_result = format!("连接成功 · {} ms · 返回 {} 字节", ms, len);
                self.net_test_ok = true;
            }
            Err(e) => {
                self.net_test_result = format!("连接失败：{}", truncate(&e, 34));
                self.net_test_ok = false;
            }
        }
        self.message.clear();
        self.flash = true;
    }

    fn net_row_h(&self) -> i32 {
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        lb_body.height + 2 + lb_sec.height + 8
    }

    /// 网络设置页分组与行几何：11 行按 6/2/1/2 分组，渲染与点击共用。
    fn net_layout(&self) -> ([i32; 11], [i32; 4], i32) {
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let row_h = self.net_row_h();
        let row_gap = 4i32;
        let sec_gap = 8i32;
        let mut y = 108i32;
        let mut sec_y = [0i32; 4];
        let mut row_y = [0i32; 11];
        let counts = [6usize, 2, 1, 2];
        let starts = [0usize, 6, 8, 9];
        for g in 0..4 {
            sec_y[g] = y;
            y += lb_sec.height + 4;
            for j in 0..counts[g] {
                row_y[starts[g] + j] = y;
                y += row_h;
                if j + 1 < counts[g] { y += row_gap; }
            }
            if g < 3 { y += sec_gap; }
        }
        (row_y, sec_y, y)
    }

    fn draw_net_row(&mut self, canvas: &mut Canvas, y: i32, label: &str, value: &str, sub: &str) {
        let row_h = self.net_row_h();
        draw_ui_card(canvas, NET_ROW_X, y, NET_ROW_W, row_h, G_BORDER, 2.0);
        let label_fit = self.ui_fit_text(label, FS_BODY, 400);
        let title_w = self.ui_ink_width(&label_fit, FS_BODY);
        let maxv = (NET_ROW_W - 28 - 28 - title_w - 24).max(120);
        let val = self.ui_fit_text(value, FS_BODY, maxv);
        let s = if sub.is_empty() { String::new() } else { self.ui_fit_text(sub, FS_SECONDARY, NET_ROW_W - 56) };
        let mut h1 = self.ui_ink_height(&label_fit, FS_BODY);
        if !val.is_empty() { h1 = h1.max(self.ui_ink_height(&val, FS_BODY)); }
        let (cy, sub_cy) = self.ui_pair_centers_first_h(y, row_h, h1, &s, FS_SECONDARY);
        self.ui_draw_text_ink(canvas, NET_ROW_X + 28, cy, &label_fit, FS_BODY, G_INK);
        self.ui_draw_text_ink_right(canvas, NET_ROW_X + NET_ROW_W - 28, cy, &val, FS_BODY, G_INK2);
        if !s.is_empty() {
            self.ui_draw_text_ink(canvas, NET_ROW_X + 28, sub_cy, &s, FS_SECONDARY, G_MUTED_SOFT);
        }
    }

    pub(super) fn render_network_settings(&mut self, canvas: &mut Canvas) {
        self.render_header(canvas, "网络设置", "本机网络");
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let (row_y, sec_y, rows_bottom) = self.net_layout();
        let secs = ["连接", "传送服务", "预下载", "诊断"];
        for i in 0..4 {
            self.ui_draw_text_ink(canvas, 56, sec_y[i] + lb_sec.height / 2, secs[i], FS_SECONDARY, G_MUTED);
        }

        let mode = self.config.network_proxy_mode.min(2);
        let proxy_val = if self.config.network_proxy.trim().is_empty() { "未设置".to_string() } else { self.config.network_proxy.trim().to_string() };
        let ua_val = if self.config.network_user_agent.trim().is_empty() { "默认（Chrome 120）".to_string() } else { self.config.network_user_agent.trim().to_string() };
        let rp_summary = reverse_proxy_summary(&self.config);
        let timeout_val = format!("{} 秒", self.config.source_check_timeout_secs);
        let ip = local_ipv4().unwrap_or_else(|| "无 IP".to_string());
        let port = std::env::var("LEGADO_WEB_PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(self.config.web_port);
        let web_run = if self.web.is_some() { "运行中" } else { "已关闭" };
        let web_val = format!("http://{}:{} · {}", ip, port, web_run);
        let pwd = self.config.web_password.trim();
        let pwd_val = if pwd.is_empty() { "未设置（关闭认证）".to_string() } else { format!("已设置（{} 位，开启认证）", pwd.chars().count()) };
        let test_val = if self.net_test_result.is_empty() { "点击测试（www.baidu.com）".to_string() } else { self.net_test_result.clone() };

        let prefetch_val = match self.config.prefetch_chapters {
            0 => "关闭".to_string(),
            n => format!("前后 {} 章", n.clamp(1, 10)),
        };
        let rows: [(String, String, &str); 11] = [
            ("代理模式".to_string(), proxy_mode_name(mode).to_string(), "点击切换：跟随系统 / 手动代理 / 直连；书源与网络测试共用"),
            ("代理地址".to_string(), proxy_val, "手动代理地址，如 http://127.0.0.1:7890（点击编辑，留空清除）"),
            ("反代".to_string(), rp_summary, "点击进入：启用开关、两条线路配置、自动切换与连接测试"),
            ("默认 User-Agent".to_string(), ua_val, "点击编辑；留空恢复内置默认 UA，对书源与 HTTP 请求生效"),
            ("校验超时".to_string(), timeout_val, "点击切换：10 / 15 / 20 / 25 / 30 / 45 / 60 秒"),
            ("搜索线程".to_string(), format!("{} 线程", self.config.search_threads.clamp(1, 16)), "点击切换：1 / 2 / 4 / 8 / 16 线程；书源搜索并发数（默认 16 线程）"),
            ("Web 服务".to_string(), web_val, "点击开启 / 关闭 Web 传送服务（端口 1122）"),
            ("Web 访问密码".to_string(), pwd_val, "点击设置 / 修改；留空清除密码并关闭 Web 认证"),
            ("章节预下载".to_string(), prefetch_val, "点击切换：关闭 / 前后 1 / 3 / 5 章；默认前后 3 章"),
            ("测试网络连接".to_string(), test_val, "通过后台引擎请求 https://www.baidu.com/，验证代理与网络是否可用"),
            ("重置网络设置".to_string(), "恢复默认代理 / 反代 / UA / 超时 / 线程 / 预下载".to_string(), "点击确认重置"),
        ];
        for (i, (label, value, sub)) in rows.iter().enumerate() {
            let value = if i == 9 && !self.net_test_result.is_empty() && self.net_test_result.starts_with("连接失败") { truncate(value, 34) } else { value.clone() };
            self.draw_net_row(canvas, row_y[i], label, &value, sub);
        }
        let hint = "说明：代理 / User-Agent / 反代由后台引擎应用，保存后立即生效并写入 network.json；反代入口已合并为本页一行，书源端开关在书源编辑页第一行。";
        let lines = self.ui_wrap_text(hint, FS_SECONDARY, (SCREEN_W as i32 - 112) as usize);
        let hstep = lb_sec.height + 4;
        let hint_y = rows_bottom + 8;
        if hint_y + lines.len() as i32 * hstep <= 1496 {
            let mut hy = hint_y;
            for line in lines.iter().take(3) {
                let t = self.ui_fit_text(line, FS_SECONDARY, SCREEN_W as i32 - 112);
                self.ui_draw_text_baseline(canvas, 56, hy + lb_sec.ascent, &t, FS_SECONDARY, G_MUTED_SOFT);
                hy += hstep;
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 52);
            self.draw_centered_text(canvas, 56, 1512, SCREEN_W as i32 - 112, 40, &m, FS_SECONDARY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.ui_draw_text_ink(canvas, 336, NET_BOTTOM_Y + 40, "修改立即生效 · 配置保存在本机", FS_CONTROL, G_MUTED);
    }

    pub(super) fn tap_network_settings(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Settings;
            self.message.clear();
            self.flash = true;
            return;
        }
        if x < NET_ROW_X || x >= NET_ROW_X + NET_ROW_W { return; }
        let (row_y, _, _) = self.net_layout();
        let row_h = self.net_row_h();
        let mut hit: Option<usize> = None;
        for (i, &ry) in row_y.iter().enumerate() {
            if y >= ry && y < ry + row_h { hit = Some(i); break; }
        }
        let Some(idx) = hit else { return; };
        match idx {
            0 => {
                self.config.network_proxy_mode = (self.config.network_proxy_mode + 1) % 3;
                self.apply_network_config();
                self.message = format!("代理模式：{}", proxy_mode_name(self.config.network_proxy_mode));
                self.flash = true;
            }
            1 => {
                self.net_input_field = 0;
                self.ime.clear();
                self.ime.set_text(self.config.network_proxy.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::NetworkInput);
            }
            2 => { self.open_proxy_settings(); }
            3 => {
                self.net_input_field = 1;
                self.ime.clear();
                self.ime.set_text(self.config.network_user_agent.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::NetworkInput);
            }
            4 => {
                let cur = self.config.source_check_timeout_secs;
                let pos = NET_CHECK_TIMEOUTS.iter().position(|&v| v == cur).unwrap_or(3);
                self.config.source_check_timeout_secs = NET_CHECK_TIMEOUTS[(pos + 1) % NET_CHECK_TIMEOUTS.len()];
                self.store.save_config(&self.config);
                self.message = format!("校验超时：{} 秒", self.config.source_check_timeout_secs);
                self.flash = true;
            }
            5 => {
                let cur = self.config.search_threads.clamp(1, 16);
                let next = match cur { 1 => 2, 2 => 4, 4 => 8, 8 => 16, _ => 1 };
                self.config.search_threads = next;
                self.store.save_config(&self.config);
                self.message = format!("搜索线程：{} 线程", next);
                self.flash = true;
            }
            6 => {
                self.toggle_web_service();
                self.flash = true;
            }
            7 => {
                self.net_input_field = 2;
                self.ime.clear();
                self.ime.set_text(self.config.web_password.clone());
                self.ime.ascii = true;
                self.open_keyboard(KeyboardTarget::NetworkInput);
            }
            8 => {
                let cur = self.config.prefetch_chapters;
                let pos = NET_PREFETCH_OPTS.iter().position(|&v| v == cur).unwrap_or(2);
                let next = NET_PREFETCH_OPTS[(pos + 1) % NET_PREFETCH_OPTS.len()];
                self.config.prefetch_chapters = next;
                self.store.save_config(&self.config);
                self.message = if next == 0 { "章节预下载：关闭".to_string() } else { format!("章节预下载：前后 {} 章", next) };
                self.flash = true;
            }
            9 => { self.start_net_test(); }
            10 => {
                self.dialog = Some(Dialog {
                    text: "重置网络设置？".to_string(),
                    detail: "代理恢复跟随系统、关闭反代并清空自建与 Cloudflare Worker 配置、清空自定义 User-Agent、校验超时恢复 25 秒、搜索线程恢复 2、章节预下载恢复前后 3 章".to_string(),
                    action: DialogAction::ResetNetworkSettings,
                });
                self.flash = true;
            }
            _ => {}
        }
    }

    pub(super) fn submit_network_input(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let val = self.ime.keyword();
        match self.net_input_field {
            0 => {
                let p = val.trim().to_string();
                if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://") || p.starts_with("socks5://") || p.starts_with("socks5h://")) {
                    self.message = "代理地址需以 http:// 或 socks5:// 开头".to_string();
                    self.flash = true;
                    return;
                }
                self.config.network_proxy = p;
                if !self.config.network_proxy.is_empty() { self.config.network_proxy_mode = 1; }
                self.apply_network_config();
                self.message = if self.config.network_proxy.is_empty() { "代理地址已清空".to_string() } else { "代理地址已保存，模式设为手动代理".to_string() };
            }
            1 => {
                self.config.network_user_agent = val.trim().to_string();
                self.apply_network_config();
                self.message = if self.config.network_user_agent.is_empty() { "已恢复默认 User-Agent".to_string() } else { "User-Agent 已保存".to_string() };
            }
            2 => {
                self.config.web_password = val.trim().to_string();
                self.store.save_config(&self.config);
                self.message = if self.config.web_password.is_empty() { "Web 访问密码已清除（关闭认证）".to_string() } else { "Web 访问密码已保存（开启认证）".to_string() };
            }
            _ => {}
        }
        self.ime.clear();
        self.keyboard.close();
        self.flash = true;
    }
}
