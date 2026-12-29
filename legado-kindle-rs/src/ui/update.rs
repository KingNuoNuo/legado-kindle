//! 「设置 → 关于」里的应用内自更新：检查更新、下载并安装新版。
//! 下载/校验/替换由后台引擎（update_install）完成，这里负责清单解析、状态与界面。

use super::*;
use serde_json::Value;

/// 更新清单默认地址：指向 GitHub Release 最新更新清单，发布新版本后自动生效，
/// 可在 config.json 用 update_url 或环境变量 LEGADO_UPDATE_URL 覆盖
/// （可填仓库目录地址或完整 manifest.json 地址）。
pub const DEFAULT_UPDATE_MANIFEST_URL: &str =
    "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json";

const UPDATE_BTN_W: i32 = 220;
const UPDATE_BTN_H: i32 = 64;

/// 关于面板的统一几何：面板高度随内容与字号档位撑开，渲染与点击热区共用。
pub(super) struct AboutLayout {
    pub panel_top: i32,
    pub close: (i32, i32, i32, i32),
    pub title_cy: i32,
    pub rule1_y: i32,
    pub rule2_y: i32,
    pub app_cy: i32,
    pub version_x: i32,
    pub subtitle_base: i32,
    pub dev_base: i32,
    pub update_label_cy: i32,
    pub card_y: i32,
    pub card_h: i32,
    pub status_cy: i32,
    pub btn: (i32, i32, i32, i32),
    pub bar_y: i32,
    pub lines_top: i32,
    pub line_step: i32,
    pub n_lines: usize,
    pub divider_y: i32,
    pub accel_cy: i32,
    pub hint_cy: i32,
    pub chips_y: i32,
    pub chip_h: i32,
    pub thanks_rule_y: i32,
    pub thanks_title_cy: i32,
    pub thanks_card_y: i32,
    pub thanks_row_h: i32,
    pub footer_cy: i32,
    pub panel_h: i32,
}

/// 更新加速服务（GitHub 代理）：id、显示名、前缀。
pub const UPDATE_ACCEL_SERVICES: [(&str, &str, &str); 5] = [
    ("direct", "直连", ""),
    ("gh-proxy", "gh-proxy", "https://gh-proxy.com/"),
    ("fastgit", "fastgit", "https://fastgit.cc/"),
    ("tvv", "tvv", "https://tvv.tw/"),
    ("imciel", "imciel", "https://ghproxy.imciel.com/"),
];

/// 解析加速服务 id；空值或未知 id 回落到直连。
pub fn resolve_update_accel(id: &str) -> (&'static str, &'static str, &'static str) {
    let key = id.trim();
    *UPDATE_ACCEL_SERVICES
        .iter()
        .find(|(k, _, _)| *k == key)
        .unwrap_or(&UPDATE_ACCEL_SERVICES[0])
}

fn is_github_update_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    const PREFIXES: [&str; 6] = [
        "https://github.com/",
        "https://www.github.com/",
        "https://raw.githubusercontent.com/",
        "https://objects.githubusercontent.com/",
        "https://release-assets.githubusercontent.com/",
        "https://codeload.github.com/",
    ];
    PREFIXES.iter().any(|p| lower.starts_with(p))
}

/// 按所选加速服务改写更新地址：仅 GitHub 相关域名拼接前缀，其余地址与直连保持原样。
pub fn apply_update_accel(url: &str, accel_id: &str) -> String {
    let (_, _, prefix) = resolve_update_accel(accel_id);
    if prefix.is_empty() || url.trim().is_empty() {
        return url.to_string();
    }
    if url.starts_with(prefix) || !is_github_update_url(url) {
        return url.to_string();
    }
    format!("{}{}", prefix, url.trim())
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateInfo {
    pub version: String,
    pub version_list: Vec<u32>,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub enum UpdateState {
    Idle,
    Checking,
    Latest,
    Available(UpdateInfo),
    Downloading { version: String, percent: u8, stage: String },
    Installed { version: String },
    Failed(String),
}

impl Default for UpdateState {
    fn default() -> Self { UpdateState::Idle }
}

impl UpdateState {
    fn is_busy(&self) -> bool {
        matches!(self, UpdateState::Checking | UpdateState::Downloading { .. })
    }
}

/// 取字符串开头的数字段作为版本号（支持 "v0.3.140" / "5.17.1" / "5.16.3-extra"）。
pub fn parse_version_parts(input: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in input.trim().trim_start_matches(['v', 'V']).split('.') {
        let digits: String = part.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() { break; }
        match digits.parse::<u32>() {
            Ok(n) => out.push(n),
            Err(_) => break,
        }
    }
    out
}

/// a 是否严格大于 b（缺失段按 0 处理）。
pub fn version_gt(a: &[u32], b: &[u32]) -> bool {
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y { return x > y; }
    }
    false
}

/// 与 PC 安装器一致：固件 >= 5.16.3 为 kindlehf，低于为 kindlepw2；读不到固件按 kindlehf。
pub fn platform_for_firmware(fw: &str) -> &'static str {
    let v = parse_version_parts(fw);
    if v.is_empty() { return "kindlehf"; }
    if version_gt(&[5, 16, 3], &v) { "kindlepw2" } else { "kindlehf" }
}

/// 规范化更新清单地址：空值回落默认地址；填仓库目录时自动补 /manifest.json。
pub fn normalize_update_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() { return DEFAULT_UPDATE_MANIFEST_URL.to_string(); }
    if t.to_ascii_lowercase().ends_with(".json") {
        t.to_string()
    } else {
        format!("{}/manifest.json", t.trim_end_matches('/'))
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

/// 解析 KPM 仓库 manifest.json，选出适用于当前平台的最高版本；
/// 不高于当前版本返回 Ok(None)，格式错误返回 Err。
pub fn parse_update_manifest(
    text: &str,
    current: &[u32],
    platform: &str,
    manifest_url: &str,
) -> Result<Option<UpdateInfo>, String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("更新清单格式错误：{}", e))?;
    let pkg = v.get("packages").and_then(|p| p.get("legado-kindle"))
        .ok_or_else(|| "更新清单缺少一隅阅读条目".to_string())?;
    let artifacts = pkg.get("artifacts").and_then(|a| a.as_array())
        .ok_or_else(|| "更新清单缺少安装包".to_string())?;
    let mut best: Option<(Vec<u32>, UpdateInfo)> = None;
    for art in artifacts {
        let plats: Vec<&str> = art.get("supported_platforms").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|s| s.as_str()).collect())
            .unwrap_or_default();
        if !plats.is_empty() && !plats.iter().any(|p| *p == platform) { continue; }
        let ver: Vec<u32> = art.get("version").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as u32).collect())
            .unwrap_or_default();
        if ver.is_empty() { continue; }
        let rel = art.get("url").and_then(|x| x.as_str()).unwrap_or("").trim();
        if rel.is_empty() { continue; }
        let sha256 = art.get("sha256").and_then(|x| x.as_str()).unwrap_or("").trim().to_ascii_lowercase();
        if !sha256.is_empty() && (sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit())) {
            return Err("更新清单校验值格式无效".to_string());
        }
        let size = art.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
        let notes = art.get("notes").and_then(|x| x.as_str())
            .or_else(|| pkg.get("notes").and_then(|x| x.as_str()))
            .unwrap_or("")
            .trim()
            .to_string();
        let version = ver.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".");
        let info = UpdateInfo {
            version,
            version_list: ver.clone(),
            url: legado_ipc::absolute_url(manifest_url, rel),
            sha256,
            size,
            notes,
        };
        if best.as_ref().map(|(bv, _)| version_gt(&ver, bv)).unwrap_or(true) {
            best = Some((ver, info));
        }
    }
    let Some((ver, info)) = best else {
        return Err("更新清单中没有适用于当前设备的安装包".to_string());
    };
    if !version_gt(&ver, current) {
        return Ok(None);
    }
    Ok(Some(info))
}

impl App {
    pub(super) fn update_manifest_url(&self) -> String {
        if let Ok(v) = std::env::var("LEGADO_UPDATE_URL") {
            if !v.trim().is_empty() { return normalize_update_url(&v); }
        }
        normalize_update_url(&self.config.update_url)
    }

    fn update_current_version(&self) -> Vec<u32> {
        parse_version_parts(APP_VERSION)
    }

    pub(super) fn check_update(&mut self) {
        if self.update_state.is_busy() { return; }
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let manifest_url = self.update_manifest_url();
        let request_url = apply_update_accel(&manifest_url, &self.config.update_accel);
        let req = WorkerRequest::UpdateCheck { url: request_url, timeout: 20 };
        self.update_state = UpdateState::Checking;
        self.flash = true;
        if !self.send_job(PendingJob::UpdateCheck { manifest_url }, req, Duration::from_secs(35)) {
            self.update_state = UpdateState::Failed("无法启动更新检查".to_string());
            self.flash = true;
        }
    }

    pub(super) fn finish_update_check(&mut self, manifest_url: &str, res: Result<Value, String>) {
        let next = match res {
            Ok(v) => {
                let text = v.as_str().unwrap_or("").to_string();
                let cur = self.update_current_version();
                let platform = platform_for_firmware(&crate::device::detect().firmware);
                match parse_update_manifest(&text, &cur, platform, manifest_url) {
                    Ok(Some(info)) => UpdateState::Available(info),
                    Ok(None) => UpdateState::Latest,
                    Err(e) => UpdateState::Failed(format!("检查失败：{}", truncate(&e, 24))),
                }
            }
            Err(e) => UpdateState::Failed(format!("检查失败：{}", truncate(&e, 24))),
        };
        self.update_state = next;
        self.flash = true;
    }

    pub(super) fn start_update_install(&mut self) {
        let info = match self.update_state.clone() {
            UpdateState::Available(info) => info,
            _ => { self.check_update(); return; }
        };
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        let req = WorkerRequest::UpdateInstall {
            url: apply_update_accel(&info.url, &self.config.update_accel),
            sha256: info.sha256.clone(),
            size: info.size,
            version: info.version_list.clone(),
            timeout: 300,
        };
        self.update_state = UpdateState::Downloading {
            version: info.version.clone(),
            percent: 0,
            stage: "download".to_string(),
        };
        self.flash = true;
        if !self.send_job(PendingJob::UpdateInstall { version: info.version.clone() }, req, Duration::from_secs(330)) {
            self.update_state = UpdateState::Failed("无法启动更新下载".to_string());
            self.flash = true;
        }
    }

    pub(super) fn finish_update_install(&mut self, version: &str, res: Result<Value, String>) {
        let next = match res {
            Ok(v) => {
                let actual = v.get("version_name").and_then(|x| x.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(version)
                    .to_string();
                self.message = format!("已更新到 v{}，请退出重新打开", actual);
                UpdateState::Installed { version: actual }
            }
            Err(e) => UpdateState::Failed(format!("更新失败：{}", truncate(&e, 24))),
        };
        self.update_state = next;
        self.flash = true;
    }

    /// 是否有更新包正在下载/安装（主循环据此提高唤醒频率读取进度）。
    pub fn update_downloading(&self) -> bool {
        matches!(self.update_state, UpdateState::Downloading { .. })
    }

    /// 主循环每轮调用：读取引擎写入的下载进度文件，进度变化时触发重绘。
    pub fn tick_update_progress(&mut self) {
        if !self.update_downloading() { return; }
        let progress_path = self.store.root.join("update").join("progress");
        let Ok(text) = fs::read_to_string(&progress_path) else { return; };
        let mut phase = String::new();
        let mut done = 0u64;
        let mut total = 0u64;
        for line in text.lines() {
            if let Some((k, val)) = line.split_once('=') {
                match k.trim() {
                    "phase" => phase = val.trim().to_string(),
                    "downloaded" => done = val.trim().parse().unwrap_or(0),
                    "total" => total = val.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        if phase.is_empty() { return; }
        let percent = if total > 0 { ((done.min(total) * 100) / total) as u8 } else { 0 };
        if let UpdateState::Downloading { percent: p, stage: s, .. } = &mut self.update_state {
            if *p != percent || s != &phase {
                *p = percent;
                *s = phase;
                self.flash = true;
            }
        }
    }

    fn update_section_shape(&self) -> (usize, bool) {
        match &self.update_state {
            UpdateState::Latest => (0, false),
            UpdateState::Available(info) => {
                let note = info.notes.lines().map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                let n = 1 + if note.is_empty() { 0 } else { 1 };
                (n, false)
            }
            UpdateState::Downloading { stage, .. } => {
                if stage == "download" { (1, true) } else { (1, false) }
            }
            _ => (1, false),
        }
    }

    pub(super) fn about_panel_layout(&mut self) -> AboutLayout {
        let lb_title = self.ui_line_box(FS_TITLE);
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let (n_lines, has_bar) = self.update_section_shape();
        let pad = 20i32;
        let header_h = lb_title.height.max(60);
        let rule1_off = pad + header_h + 12;
        let app_start = rule1_off + 16;
        let app_h = lb_title.height + 8 + lb_sec.height + 8 + lb_body.height;
        let rule2_off = app_start + app_h + 16;
        let update_label_top = rule2_off + 16;
        let card_off = update_label_top + lb_body.height + 10;

        let row_h = lb_body.height.max(UPDATE_BTN_H);
        let status_cy_off = pad + row_h / 2;
        let mut after = pad + row_h;
        let bar_off = if has_bar { after + 8 } else { -1 };
        if has_bar { after += 8 + 14; }
        let lines_top_off = if n_lines > 0 { after + 6 } else { after };
        let line_step = lb_sec.height + 2;
        if n_lines > 0 { after = lines_top_off + n_lines as i32 * line_step - 2; }
        let divider_off = after + 12;
        let lower = divider_off + 1 + 12;
        let accel_cy_off = lower + lb_body.height / 2;
        let hint_top = lower + lb_body.height + 4;
        let hint_cy_off = hint_top + lb_sec.height / 2;
        let chips_off = hint_top + lb_sec.height + 10;
        let chip_h = (lb_sec.height + 16).max(56);
        let card_h = chips_off + chip_h + pad;
        let card_bottom = card_off + card_h;
        let thanks_rule_off = card_bottom + 20;
        let thanks_title_top = thanks_rule_off + 16;
        let thanks_title_cy_off = thanks_title_top + lb_body.height / 2;
        let thanks_card_off = thanks_title_top + lb_body.height + 10;
        let thanks_row_h = (lb_body.height + 16).max(72);
        let thanks_card_h = thanks_row_h * 5;
        let footer_top = thanks_card_off + thanks_card_h + 12;
        let footer_cy_off = footer_top + lb_sec.height / 2;
        let total_h = footer_top + lb_sec.height + 20;
        let top = NAV_Y - total_h;
        let card_y = top + card_off;
        let close_w = 160i32;
        let close_h = 60i32;
        let close = (sw() - 56 - close_w, top + pad + (header_h - close_h) / 2, close_w, close_h);
        AboutLayout {
            panel_top: top,
            close,
            title_cy: top + pad + header_h / 2,
            rule1_y: top + rule1_off,
            rule2_y: top + rule2_off,
            app_cy: top + app_start + lb_title.height / 2,
            version_x: 56 + self.ui_ink_width("一隅阅读", FS_TITLE) + 16,
            subtitle_base: top + app_start + lb_title.height + 8 + lb_sec.ascent,
            dev_base: top + app_start + lb_title.height + 8 + lb_sec.height + 8 + lb_body.ascent,
            update_label_cy: top + update_label_top + lb_body.height / 2,
            card_y,
            card_h,
            status_cy: card_y + status_cy_off,
            btn: (sw() - 84 - UPDATE_BTN_W, card_y + pad + (row_h - UPDATE_BTN_H) / 2, UPDATE_BTN_W, UPDATE_BTN_H),
            bar_y: if has_bar { card_y + bar_off } else { -1 },
            lines_top: card_y + lines_top_off,
            line_step,
            n_lines,
            divider_y: card_y + divider_off,
            accel_cy: card_y + accel_cy_off,
            hint_cy: card_y + hint_cy_off,
            chips_y: card_y + chips_off,
            chip_h,
            thanks_rule_y: top + thanks_rule_off,
            thanks_title_cy: top + thanks_title_cy_off,
            thanks_card_y: top + thanks_card_off,
            thanks_row_h,
            footer_cy: top + footer_cy_off,
            panel_h: total_h,
        }
    }

    /// 更新卡片下半的分段选择器：线路按文字宽度排布，整体右对齐到卡片内边距 84。
    pub(super) fn update_accel_chip_rects(
        &mut self,
    ) -> Vec<(&'static str, &'static str, i32, i32, i32, i32)> {
        let L = self.about_panel_layout();
        let CHIP_GAP: i32 = 10;
        let CHIP_PAD: i32 = 18;
        let items: Vec<(&'static str, &'static str, i32)> = UPDATE_ACCEL_SERVICES
            .iter()
            .map(|(id, label, _)| {
                let tw = self.ui_ink_width(label, FS_SECONDARY);
                (*id, *label, tw + CHIP_PAD * 2)
            })
            .collect();
        let total: i32 = items.iter().map(|(_, _, w)| *w).sum::<i32>()
            + CHIP_GAP * items.len().saturating_sub(1) as i32;
        let mut x = (sw() - 84 - total).max(84);
        let y = L.chips_y;
        items
            .into_iter()
            .map(|(id, label, w)| {
                let r = (id, label, x, y, w, L.chip_h);
                x += w + CHIP_GAP;
                r
            })
            .collect()
    }

    /// 点选加速线路：检查/下载中忽略；已选中同一条时只提示；失败状态下切换后自动重新检查。
    pub(super) fn select_update_accel(&mut self, id: &str, label: &str) {
        if self.update_state.is_busy() {
            self.message = "正在检查或下载更新，稍后再切换加速服务".to_string();
            self.flash = true;
            return;
        }
        if resolve_update_accel(&self.config.update_accel).0 == id {
            self.message = format!("当前已使用加速服务：{}", label);
            self.flash = true;
            return;
        }
        self.config.update_accel = id.to_string();
        self.store.save_config(&self.config);
        self.message = format!("已切换加速服务：{}", label);
        self.flash = true;
        if matches!(self.update_state, UpdateState::Failed(_)) {
            self.check_update();
        }
    }

    pub(super) fn tap_update_button(&mut self) {
        if matches!(self.update_state, UpdateState::Available(_)) {
            self.start_update_install();
        } else if matches!(self.update_state, UpdateState::Installed { .. }) {
            self.dialog = Some(Dialog {
                text: "退出并重新打开？".to_string(),
                detail: "更新已安装，退出后重新打开即可生效".to_string(),
                action: DialogAction::Exit,
            });
            self.flash = true;
        } else if matches!(self.update_state, UpdateState::Checking | UpdateState::Downloading { .. }) {
            // 检查/下载进行中，忽略点击
        } else {
            self.check_update();
        }
    }

    pub(super) fn render_update_section(&mut self, canvas: &mut Canvas) {
        let full_w = sw();
        let inner_x = 84;
        let L = self.about_panel_layout();
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        // 标题行与「感谢名单」同级，放在卡片外
        self.ui_draw_text_ink(canvas, 56, L.update_label_cy, "软件更新", FS_BODY, G_INK);

        let card_top = L.card_y;
        let card_w = full_w - 112;
        let card_h = L.card_h;
        let radius = Canvas::ui_radius(card_w, card_h);
        canvas.fill_round_rect(56, card_top, card_w, card_h, radius, 255);
        canvas.stroke_round_rect(56, card_top, card_w, card_h, radius, 2.0, G_BORDER);

        let (bx, by, bw, bh) = L.btn;
        let line_w = (bx - 24 - inner_x).max(320);
        let state = self.update_state.clone();
        let busy = matches!(state, UpdateState::Checking | UpdateState::Downloading { .. });
        let (status, lines, bar, btn_label, btn_active): (String, Vec<String>, Option<u8>, &'static str, bool) =
            match &state {
                UpdateState::Idle => (
                    "检查是否有新版本".to_string(),
                    vec!["点击「检查更新」获取最新版本".to_string()],
                    None, "检查更新", false,
                ),
                UpdateState::Checking => (
                    "正在检查更新…".to_string(),
                    vec!["正在获取版本清单".to_string()],
                    None, "检查中…", false,
                ),
                UpdateState::Latest => (
                    "已是最新版本".to_string(),
                    Vec::new(),
                    None, "检查更新", false,
                ),
                UpdateState::Available(info) => {
                    let mut lines = Vec::new();
                    if info.size > 0 {
                        lines.push(format!("安装包 {} · 点击立即更新", format_size(info.size)));
                    } else {
                        lines.push("点击立即更新".to_string());
                    }
                    let note = info.notes.lines().map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                    if !note.is_empty() {
                        lines.push(self.ui_fit_text(&note, FS_SECONDARY, line_w));
                    }
                    (format!("发现新版本 v{}", info.version), lines, None, "立即更新", true)
                }
                UpdateState::Downloading { version, percent, stage } => {
                    if stage == "download" {
                        (
                            format!("正在下载更新 v{}… {}%", version, percent),
                            vec!["请连接电源并保持网络，不要退出软件".to_string()],
                            Some(*percent), "下载中…", false,
                        )
                    } else {
                        (
                            "正在校验并安装更新…".to_string(),
                            vec!["即将完成，请勿退出软件".to_string()],
                            None, "安装中…", false,
                        )
                    }
                }
                UpdateState::Installed { version } => (
                    format!("已更新到 v{}", version),
                    vec!["退出软件后重新打开，新版本即可生效".to_string()],
                    None, "退出软件", true,
                ),
                UpdateState::Failed(msg) => (
                    msg.clone(),
                    vec!["点击「检查更新」重试，或切换加速线路".to_string()],
                    None, "重新检查", false,
                ),
            };

        if busy {
            canvas.fill_rect(bx, by, bw, bh, G_SURFACE_ALT);
            canvas.frame_rect(bx, by, bw, bh, 2, G_BORDER_SOFT);
            self.draw_centered_text(canvas, bx, by, bw, bh, btn_label, FS_CONTROL, G_MUTED);
        } else {
            self.draw_button(canvas, bx, by, bw, bh, btn_label, FS_CONTROL, btn_active);
        }

        let status_fit = self.ui_fit_text(&status, FS_BODY, line_w);
        self.ui_draw_text_ink(canvas, inner_x, L.status_cy, &status_fit, FS_BODY, G_INK);
        if let (Some(percent), true) = (bar, L.bar_y >= 0) {
            let px = inner_x;
            let py = L.bar_y;
            let pw = line_w;
            let ph = 14;
            canvas.fill_rect(px, py, pw, ph, 255);
            canvas.frame_rect(px, py, pw, ph, 2, G_BORDER);
            let inner = ((pw - 4) as f32 * (percent.min(100) as f32 / 100.0)) as i32;
            if inner > 0 { canvas.fill_rect(px + 2, py + 2, inner, ph - 4, G_INK); }
        }
        for (i, line) in lines.iter().enumerate().take(L.n_lines) {
            let fit = self.ui_fit_text(line, FS_SECONDARY, line_w);
            let base = L.lines_top + i as i32 * L.line_step + lb_sec.ascent;
            self.ui_draw_text_baseline(canvas, inner_x, base, &fit, FS_SECONDARY, G_MUTED);
        }

        canvas.fill_rect(inner_x, L.divider_y, full_w - 168, 1, G_SUNK);

        // 下半：网络加速分段选择（点一下直接选中，不再循环切换）
        self.ui_draw_text_ink(canvas, inner_x, L.accel_cy, "网络加速", FS_BODY, G_INK);
        let hint = self.ui_fit_text("GitHub 线路 · 自定义源直连", FS_SECONDARY, full_w - 168);
        self.ui_draw_text_ink(canvas, inner_x, L.hint_cy, &hint, FS_SECONDARY, G_MUTED);
        let cur_id = resolve_update_accel(&self.config.update_accel).0;
        let chips = self.update_accel_chip_rects();
        for (id, label, x, y, w, h) in chips {
            let selected = id == cur_id;
            if busy {
                if selected {
                    canvas.fill_round_rect(x, y, w, h, 12, G_MUTED);
                    canvas.stroke_round_rect(x, y, w, h, 12, 2.0, G_MUTED);
                    self.draw_centered_text(canvas, x, y, w, h, label, FS_SECONDARY, 255);
                } else {
                    canvas.fill_round_rect(x, y, w, h, 12, G_SURFACE_ALT);
                    canvas.stroke_round_rect(x, y, w, h, 12, 2.0, G_BORDER_SOFT);
                    self.draw_centered_text(canvas, x, y, w, h, label, FS_SECONDARY, G_MUTED);
                }
            } else if selected {
                canvas.fill_round_rect(x, y, w, h, 12, G_INK);
                self.draw_centered_text(canvas, x, y, w, h, label, FS_SECONDARY, 255);
            } else {
                canvas.fill_round_rect(x, y, w, h, 12, 255);
                canvas.stroke_round_rect(x, y, w, h, 12, 2.0, G_BORDER);
                self.draw_centered_text(canvas, x, y, w, h, label, FS_SECONDARY, G_INK);
            }
        }
        let _ = lb_body;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_json() -> String {
        r#"{
          "manifest_version": 2,
          "id": "legado-kindle-repo",
          "packages": {
            "legado-kindle": {
              "name": "一隅阅读",
              "artifacts": [
                {
                  "url": "packages/legado-kindle/artifacts/yiyu-reader_0.3.140_kindlehf-kindlepw2.kpkg",
                  "version": [0, 3, 140],
                  "supported_platforms": ["kindlehf", "kindlepw2"],
                  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                  "size": 8707489,
                  "notes": "修复若干问题"
                },
                {
                  "url": "packages/legado-kindle/artifacts/yiyu-reader_0.3.141_kindlehf-kindlepw2.kpkg",
                  "version": [0, 3, 141],
                  "supported_platforms": ["kindlehf", "kindlepw2"],
                  "sha256": "2f38303bccc9227a4abbf829c47bb39ed7826bfa6a28d58987be69d93bdd38b3",
                  "size": 8707489,
                  "notes": "新增应用内检查更新"
                },
                {
                  "url": "packages/legado-kindle/artifacts/yiyu-reader_0.3.150_other.kpkg",
                  "version": [0, 3, 150],
                  "supported_platforms": ["kindleother"],
                  "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                  "size": 100
                }
              ]
            }
          }
        }"#.to_string()
    }

    #[test]
    fn parse_manifest_picks_newest_supported_and_resolves_url() {
        let m = manifest_json();
        let url = "https://example.com/kpm-repo/manifest.json";
        let info = parse_update_manifest(&m, &[0, 3, 140], "kindlehf", url).unwrap().unwrap();
        assert_eq!(info.version, "0.3.141");
        assert_eq!(info.version_list, vec![0, 3, 141]);
        assert_eq!(info.url, "https://example.com/kpm-repo/packages/legado-kindle/artifacts/yiyu-reader_0.3.141_kindlehf-kindlepw2.kpkg");
        assert_eq!(info.size, 8707489);
        assert_eq!(info.sha256, "2f38303bccc9227a4abbf829c47bb39ed7826bfa6a28d58987be69d93bdd38b3");
        assert!(info.notes.contains("应用内检查更新"));

        assert!(parse_update_manifest(&m, &[0, 3, 141], "kindlehf", url).unwrap().is_none());
        assert!(parse_update_manifest(&m, &[0, 3, 140], "kindleother", url).unwrap().unwrap().version == "0.3.150");
    }

    #[test]
    fn parse_manifest_rejects_bad_sha_and_missing_package() {
        let bad = r#"{"packages":{"legado-kindle":{"artifacts":[{"url":"a.kpkg","version":[1,0,0],"sha256":"xyz"}]}}}"#;
        assert!(parse_update_manifest(bad, &[0, 3, 140], "kindlehf", "https://e.com/manifest.json").is_err());
        assert!(parse_update_manifest("{}", &[0, 3, 140], "kindlehf", "https://e.com/manifest.json").is_err());
        assert!(parse_update_manifest("not json", &[0, 3, 140], "kindlehf", "https://e.com/manifest.json").is_err());
    }

    #[test]
    fn platform_and_version_helpers() {
        assert_eq!(platform_for_firmware("5.16.2"), "kindlepw2");
        assert_eq!(platform_for_firmware("5.16.3"), "kindlehf");
        assert_eq!(platform_for_firmware("5.17.1"), "kindlehf");
        assert_eq!(platform_for_firmware(""), "kindlehf");
        assert_eq!(parse_version_parts("v0.3.140"), vec![0, 3, 140]);
        assert_eq!(parse_version_parts("5.19.2 (build)"), vec![5, 19, 2]);
        assert!(version_gt(&[0, 3, 141], &[0, 3, 140]));
        assert!(!version_gt(&[0, 3, 140], &[0, 3, 140]));
        assert!(!version_gt(&[0, 3, 9], &[0, 3, 140]));
        assert_eq!(format_size(8707489), "8.3 MB");
        assert_eq!(normalize_update_url(""), DEFAULT_UPDATE_MANIFEST_URL);
        assert_eq!(DEFAULT_UPDATE_MANIFEST_URL, "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json");
        assert_eq!(normalize_update_url("https://h/kpm-repo/"), "https://h/kpm-repo/manifest.json");
        assert_eq!(normalize_update_url("https://h/m.json"), "https://h/m.json");
    }

    #[test]
    fn update_accel_resolves_and_rewrites_only_github_urls() {
        assert_eq!(resolve_update_accel("").0, "direct");
        assert_eq!(resolve_update_accel("unknown").0, "direct");
        assert_eq!(resolve_update_accel("gh-proxy").0, "gh-proxy");
        assert_eq!(resolve_update_accel("tvv").2, "https://tvv.tw/");

        let raw = "https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo/manifest.json";
        let pkg = "https://github.com/KingNuoNuo/legado-eink/releases/download/v0.4.2/app.kpkg";
        let rel = "https://release-assets.githubusercontent.com/github-production-release-asset/1/2";

        // 直连与未知 id 不改写
        assert_eq!(apply_update_accel(raw, "direct"), raw);
        assert_eq!(apply_update_accel(raw, "nope"), raw);
        // GitHub 相关域名拼接前缀
        assert_eq!(
            apply_update_accel(raw, "gh-proxy"),
            format!("https://gh-proxy.com/{}", raw)
        );
        assert_eq!(
            apply_update_accel(pkg, "fastgit"),
            format!("https://fastgit.cc/{}", pkg)
        );
        assert_eq!(
            apply_update_accel(rel, "tvv"),
            format!("https://tvv.tw/{}", rel)
        );
        // 已下线的线路（ednovas）按未知 id 回落到直连
        assert_eq!(resolve_update_accel("ednovas").0, "direct");
        assert_eq!(apply_update_accel(pkg, "ednovas"), pkg);
        // 非 GitHub 地址（自定义源）保持原样
        let custom = "https://example.com/kpm-repo/manifest.json";
        assert_eq!(apply_update_accel(custom, "gh-proxy"), custom);
        // 已带前缀不重复拼接
        let prefixed = format!("https://gh-proxy.com/{}", raw);
        assert_eq!(apply_update_accel(&prefixed, "gh-proxy"), prefixed);
        // 空地址保持原样
        assert_eq!(apply_update_accel("", "gh-proxy"), "");
    }
}
