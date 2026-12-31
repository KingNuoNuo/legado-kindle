use super::*;

const FB_APP_ID: &str = "legado-kindle";
const FB_PER_PAGE: usize = 4;
/// 反馈页辅助字号（标签、时间、页码）：比全局 Caption 大一档，避免真机上过小
const FS_FB_AUX: u32 = FS_META;
const FB_TAB_ALL: u8 = 0;
const FB_TAB_MINE: u8 = 1;
const FB_TAB_FEATURED: u8 = 2;

/// 公开未解决反馈条目（仅摘要与官方回复，不含联系方式/日志/附件/设备标识）
#[derive(Clone)]
pub struct FeedbackOpenItem {
    pub id: String,
    pub category: String,
    pub description: String,
    pub status: String,
    pub admin_note: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub mine: bool,
    pub featured: bool,
}

impl FeedbackOpenItem {
    pub(crate) fn from_json(v: &serde_json::Value) -> Self {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let ts = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
        let created_at = ts("created_at");
        let updated_at = { let u = ts("updated_at"); if u > 0 { u } else { created_at } };
        Self {
            id: s("id"),
            category: s("category"),
            description: s("description"),
            status: s("status"),
            admin_note: s("admin_note"),
            created_at,
            updated_at,
            mine: v.get("mine").and_then(|x| x.as_bool()).unwrap_or(false),
            featured: v.get("featured").and_then(|x| x.as_bool()).unwrap_or(false),
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.status.as_str(), "new" | "triaged" | "in_progress")
    }
}

fn fb_category_label(cat: &str) -> &'static str {
    match cat {
        "crash" => "闪退 / 崩溃",
        "display" => "显示 / 排版",
        "source_search" => "书源 / 搜索",
        "transfer_file" => "传书 / 文件",
        _ => "其他",
    }
}

fn fb_status_label(st: &str) -> &'static str {
    match st {
        "triaged" => "已确认",
        "in_progress" => "处理中",
        "resolved" => "已解决",
        "closed" => "已关闭",
        "wontfix" => "不处理",
        _ => "待处理",
    }
}

fn fb_status_style(st: &str) -> u8 {
    match st { "in_progress" => 1, "triaged" => 2, _ => 0 }
}

fn fb_status_step(st: &str) -> i32 {
    match st { "triaged" => 1, "in_progress" => 2, "resolved" => 3, _ => 0 }
}

fn fb_btn_st(canvas: &mut Canvas, ui: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool, disabled: bool) {
    let r = Canvas::ui_radius(w, h);
    if disabled {
        canvas.fill_round_rect(x, y, w, h, r, 255);
        canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, G_BORDER_SOFT);
    } else if primary {
        canvas.fill_round_rect(x, y, w, h, r, 0);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, 255);
    } else {
        canvas.fill_round_rect(x, y, w, h, r, 255);
        canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
        ui.draw_text_box_centered(canvas, x, y, w, h, label, size, 0);
    }
}

fn fb_btn(canvas: &mut Canvas, ui: &mut FontCtx, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool) {
    fb_btn_st(canvas, ui, x, y, w, h, label, size, primary, false);
}

struct FbListGeom {
    notice: Option<(i32, i32, i32, i32)>,
    notice_lines: Vec<String>,
    all: (i32, i32, i32, i32),
    mine: (i32, i32, i32, i32),
    featured: (i32, i32, i32, i32),
    refresh: (i32, i32, i32, i32),
    hint: (i32, i32, i32, i32),
    hint_btn: (i32, i32, i32, i32),
    list_top: i32,
    list_bottom: i32,
    card_h: i32,
    card_gap: i32,
    info_y: i32,
}

struct FbStateLayout {
    icon: (i32, i32, i32, i32),
    title: (i32, i32, i32, i32),
    hint: (i32, i32, i32, i32),
    sub: Option<(i32, i32, i32, i32)>,
    btn: (i32, i32, i32, i32),
}

struct FbDetailLayout {
    status: (i32, i32, i32, i32),
    reply: (i32, i32, i32, i32),
    desc: (i32, i32, i32, i32),
    info: (i32, i32, i32, i32),
    related: Option<(i32, i32, i32, i32)>,
    related_rects: Vec<(i32, i32, i32, i32, String)>,
    reply_lines: Vec<String>,
    reply_waiting: bool,
    quote_h: i32,
    pill_h: i32,
}

impl App {
    fn feedback_url(&self) -> String {
        let ip = super::network::local_ipv4().unwrap_or_else(|| "设备IP".to_string());
        format!("http://{}:{}/bug", ip, self.web_port())
    }

    fn feedback_enable_btn(&self) -> (i32, i32, i32, i32) {
        let lb_sec = self.ui_line_box(FS_BODY);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let label_top = 112 + 24;
        let main_top = label_top + lb_sec.height + 6;
        let btn_h = (lb_item.height + 20).max(84);
        (84, main_top, 360, btn_h)
    }

    // ---------- 问题反馈列表 / 详情 ----------

    pub(super) fn open_feedback_list(&mut self) {
        self.screen = Screen::FeedbackList;
        self.feedback_detail_id.clear();
        self.feedback_error = None;
        if !self.feedback_loading { self.request_feedback_open(); }
        self.flash = true;
    }

    pub(super) fn request_feedback_open(&mut self) {
        if self.feedback_loading { return; }
        let base = self.config.feedback_server_url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            self.feedback_error = Some("未配置反馈服务端地址".to_string());
            self.feedback_loading = false;
            self.flash = true;
            return;
        }
        if self.pending.is_some() {
            self.feedback_error = Some("正在处理其他任务，请稍后重试".to_string());
            self.flash = true;
            return;
        }
        let dev = crate::feedback::device_id(&self.store);
        let url = format!("{}/api/v1/feedback/open?limit=50&app_id={}", base, FB_APP_ID);
        let req = WorkerRequest::FeedbackQuery { url, device_id: dev, token: String::new(), timeout: 15 };
        self.feedback_loading = true;
        self.feedback_error = None;
        if !self.send_job(PendingJob::FeedbackOpen, req, Duration::from_secs(20)) {
            self.feedback_loading = false;
            self.feedback_error = Some("后台任务启动失败".to_string());
        }
        self.flash = true;
    }

    pub(super) fn finish_feedback_open(&mut self, res: Result<serde_json::Value, String>) {
        self.feedback_loading = false;
        let (st, text) = match res {
            Ok(v) => (
                v.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
                v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            ),
            Err(e) => {
                if self.feedback_items.is_empty() {
                    self.feedback_error = Some(format!("无法连接反馈服务：{}", e));
                } else {
                    self.message = format!("刷新失败：{}", e);
                }
                self.flash = true;
                return;
            }
        };
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
        if st == 200 {
            if let Some(arr) = parsed.get("items").and_then(|x| x.as_array()) {
                let items: Vec<FeedbackOpenItem> = arr.iter().map(FeedbackOpenItem::from_json).collect();
                self.feedback_total = parsed.get("total").and_then(|x| x.as_u64()).map(|v| v as usize).unwrap_or(items.len());
                self.feedback_mine_total = parsed.get("mine_total").and_then(|x| x.as_u64()).map(|v| v as usize)
                    .unwrap_or_else(|| items.iter().filter(|i| i.mine).count());
                self.feedback_featured_total = parsed.get("featured_total").and_then(|x| x.as_u64()).map(|v| v as usize)
                    .unwrap_or_else(|| items.iter().filter(|i| i.featured).count());
                self.feedback_notice = parsed.get("notice").and_then(|x| x.as_str()).unwrap_or("")
                    .trim().chars().take(200).collect();
                self.feedback_items = items;
                self.feedback_loaded = true;
                self.feedback_error = None;
                if self.feedback_tab == FB_TAB_MINE && self.feedback_mine_total == 0 { self.feedback_tab = FB_TAB_ALL; }
                if self.feedback_tab == FB_TAB_FEATURED && self.feedback_featured_total == 0 { self.feedback_tab = FB_TAB_ALL; }
                let pages = self.feedback_pages();
                if self.feedback_page >= pages { self.feedback_page = pages - 1; }
                self.message.clear();
            } else {
                self.feedback_error = Some("反馈服务响应异常".to_string());
            }
        } else {
            let msg = parsed.get("message").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty())
                .unwrap_or("暂时无法加载未解决的反馈").to_string();
            if self.feedback_items.is_empty() {
                self.feedback_error = Some(msg);
            } else {
                self.message = format!("刷新失败：{}", msg);
            }
        }
        self.flash = true;
    }

    fn feedback_filtered_indices(&self) -> Vec<usize> {
        self.feedback_items.iter().enumerate()
            .filter(|(_, it)| match self.feedback_tab {
                FB_TAB_MINE => it.mine && it.is_open(),
                FB_TAB_FEATURED => it.featured,
                _ => it.is_open(),
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn feedback_page_indices(&self) -> Vec<usize> {
        self.feedback_filtered_indices().into_iter()
            .skip(self.feedback_page * FB_PER_PAGE)
            .take(FB_PER_PAGE)
            .collect()
    }

    fn feedback_pages(&self) -> usize {
        let n = self.feedback_filtered_indices().len();
        ((n + FB_PER_PAGE - 1) / FB_PER_PAGE).max(1)
    }

    fn fb_list_geom(&mut self) -> FbListGeom {
        let lb_sec = self.ui_line_box(FS_BODY);
        let lb_author = self.ui_line_box(FS_BODY);
        // 置顶公告：服务端有公告时占据标题下方整行，后续区域整体下移
        let notice_text = self.feedback_notice.trim().to_string();
        let mut notice = None;
        let mut notice_lines: Vec<String> = Vec::new();
        let mut tab_y = HEADER_H + 6;
        if !notice_text.is_empty() {
            let pad_x = 16;
            let pad_y = 12;
            let tag_w = (self.ui_text_width("置顶公告", FS_FB_AUX) as i32 + 28).max(40);
            let text_w = (sw() - 112 - pad_x * 2 - tag_w - 12).max(120);
            notice_lines = self.ui_wrap_text(&notice_text, FS_BODY, text_w as usize);
            self.ui_ellipsize_lines(&mut notice_lines, 2, FS_BODY, text_w);
            if notice_lines.is_empty() { notice_lines.push(String::new()); }
            let h = (pad_y * 2 + lb_author.height * notice_lines.len() as i32).max(56);
            let y = HEADER_H + 6;
            notice = Some((56, y, sw() - 112, h));
            tab_y = y + h + 10;
        }
        let tab_h = (lb_sec.height + 18).max(48);
        let all_text = format!("全部未解决 {}", self.feedback_total);
        let mine_text = format!("我的 {}", self.feedback_mine_total);
        let featured_text = format!("优质反馈 {}", self.feedback_featured_total);
        let all_w = (self.ui_text_width(&all_text, FS_BODY) as i32 + 44).max(140);
        let mine_w = (self.ui_text_width(&mine_text, FS_BODY) as i32 + 44).max(100);
        let featured_w = (self.ui_text_width(&featured_text, FS_BODY) as i32 + 44).max(140);
        let gap = 12;
        let all = (56, tab_y, all_w, tab_h);
        let mine = (56 + all_w + gap, tab_y, mine_w, tab_h);
        let featured = (56 + all_w + gap + mine_w + gap, tab_y, featured_w, tab_h);
        let refresh_w = (self.ui_text_width("刷新", FS_BODY) as i32 + 44).max(112);
        let refresh = (sw() - 56 - refresh_w, tab_y, refresh_w, tab_h);
        let hint_y = tab_y + tab_h + 8;
        let hint_h = (lb_author.height + 24).max(56);
        let hint = (56, hint_y, sw() - 112, hint_h);
        let btn_label = if self.web.is_some() { "提交说明" } else { "开启" };
        let btn_w = (self.ui_text_width(btn_label, FS_BODY) as i32 + 40).max(112);
        let btn_h = (hint_h - 12).max(42);
        let hint_btn = (56 + (sw() - 112) - 8 - btn_w, hint_y + (hint_h - btn_h) / 2, btn_w, btn_h);
        let list_top = hint_y + hint_h + 10;
        let info_y = SUB_BOTTOM_Y80 - 48;
        let list_bottom = info_y - 8;
        let card_gap = 10;
        let list_h = (list_bottom - list_top).max(240);
        let card_h = ((list_h - card_gap * (FB_PER_PAGE as i32 - 1)) / FB_PER_PAGE as i32).max(120);
        FbListGeom { notice, notice_lines, all, mine, featured, refresh, hint, hint_btn, list_top, list_bottom, card_h, card_gap, info_y }
    }

    fn fb_state_layout(&mut self, g: &FbListGeom, empty: bool, msg: &str) -> FbStateLayout {
        let area_top = g.list_top;
        let area_h = (g.list_bottom - g.list_top).max(200);
        let lb_title = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_BODY);
        let lb_cap = self.ui_line_box(FS_FB_AUX);
        let icon = 112;
        let has_sub = !empty && !msg.trim().is_empty();
        let gap1 = 28; let gap2 = 12; let gap3 = 10; let gap4 = 30;
        let btn_w = 280; let btn_h = 76;
        let total = icon + gap1 + lb_title.height + gap2 + lb_sec.height + if has_sub { gap3 + lb_cap.height } else { 0 } + gap4 + btn_h;
        let mut y = area_top + (area_h - total) / 2;
        let cx = sw() / 2;
        let icon_rect = (cx - icon / 2, y, icon, icon);
        y += icon + gap1;
        let title = (56, y, sw() - 112, lb_title.height); y += lb_title.height + gap2;
        let hint = (56, y, sw() - 112, lb_sec.height); y += lb_sec.height;
        let sub = if has_sub {
            let r = (56, y + gap3, sw() - 112, lb_cap.height);
            y += gap3 + lb_cap.height;
            Some(r)
        } else { None };
        y += gap4;
        let btn = (cx - btn_w / 2, y, btn_w, btn_h);
        FbStateLayout { icon: icon_rect, title, hint, sub, btn }
    }

    fn fb_pill_width(&mut self, text: &str, size: u32) -> i32 {
        (self.ui_text_width(text, size) as i32 + 24).max(40)
    }

    fn fb_pill(&mut self, canvas: &mut Canvas, x: i32, cy: i32, text: &str, size: u32, style: u8) -> i32 {
        let lb = self.ui_line_box(size);
        let h = (lb.height + 8).max(28);
        let w = self.fb_pill_width(text, size);
        let y = cy - h / 2;
        let r = h / 2;
        match style {
            1 => {
                canvas.fill_round_rect(x, y, w, h, r, 0);
                self.ui_draw_text_centered(canvas, x, y, w, h, text, size, 255);
            }
            2 => {
                canvas.fill_round_rect(x, y, w, h, r, 255);
                canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_INK);
                self.ui_draw_text_centered(canvas, x, y, w, h, text, size, G_INK);
            }
            _ => {
                canvas.fill_round_rect(x, y, w, h, r, 255);
                canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
                self.ui_draw_text_centered(canvas, x, y, w, h, text, size, G_INK2);
            }
        }
        w
    }

    fn fb_chip(&mut self, canvas: &mut Canvas, rect: (i32, i32, i32, i32), text: &str, active: bool) {
        let (x, y, w, h) = rect;
        let r = h / 2;
        if active {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            self.ui_draw_text_centered(canvas, x, y, w, h, text, FS_BODY, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            self.ui_draw_text_centered(canvas, x, y, w, h, text, FS_BODY, G_INK2);
        }
    }

    fn draw_feedback_notice(&mut self, canvas: &mut Canvas, rect: (i32, i32, i32, i32), lines: &[String]) {
        let (x, y, w, h) = rect;
        canvas.fill_round_rect(x, y, w, h, 14, 0);
        let lb_cap = self.ui_line_box(FS_FB_AUX);
        let lb_author = self.ui_line_box(FS_BODY);
        let tag = "置顶公告";
        let tag_h = (lb_cap.height + 8).max(28);
        let tag_w = (self.ui_text_width(tag, FS_FB_AUX) as i32 + 28).max(40);
        let pad_x = 16;
        let ty = y + (h - tag_h) / 2;
        canvas.fill_round_rect(x + pad_x, ty, tag_w, tag_h, tag_h / 2, 255);
        self.ui_draw_text_centered(canvas, x + pad_x, ty, tag_w, tag_h, tag, FS_FB_AUX, G_INK);
        let line_h = lb_author.height;
        let text_top = y + (h - line_h * lines.len() as i32) / 2;
        let tx = x + pad_x + tag_w + 12;
        for (i, line) in lines.iter().enumerate() {
            let baseline = text_top + i as i32 * line_h + lb_author.ascent;
            self.ui_draw_text_baseline(canvas, tx, baseline, line, FS_BODY, 255);
        }
    }

    fn draw_feedback_hintbar(&mut self, canvas: &mut Canvas, rect: (i32, i32, i32, i32), btn_rect: (i32, i32, i32, i32)) {
        let (x, y, w, h) = rect;
        let cy = y + h / 2;
        canvas.fill_round_rect(x, y, w, h, 12, G_SURFACE_ALT);
        canvas.stroke_round_rect(x, y, w, h, 12, 2.0, G_INK);
        let tag_w = self.fb_pill(canvas, x + 16, cy, "网页提交", FS_FB_AUX, 1);
        let text_x = x + 16 + tag_w + 12;
        let max_text_w = (btn_rect.0 - 12 - text_x).max(80);
        let text = if self.web.is_some() {
            format!("连同一 WiFi，浏览器打开 {} 填写并截图", self.feedback_url())
        } else {
            "Web 服务未开启，开启后可在网页填写并提交反馈".to_string()
        };
        let shown = self.ui_fit_text(&text, FS_BODY, max_text_w);
        self.ui_draw_text_ink(canvas, text_x, cy, &shown, FS_BODY, G_INK);
        let label = if self.web.is_some() { "提交说明" } else { "开启" };
        fb_btn_st(canvas, &mut self.ui_font, btn_rect.0, btn_rect.1, btn_rect.2, btn_rect.3, label, FS_BODY, false, false);
    }

    fn draw_feedback_state(&mut self, canvas: &mut Canvas, lay: &FbStateLayout, empty: bool, msg: &str) {
        let (ix, iy, iw, ih) = lay.icon;
        canvas.fill_round_rect(ix, iy, iw, ih, iw / 2, 255);
        canvas.stroke_round_rect(ix, iy, iw, ih, iw / 2, 3.0, G_INK);
        self.ui_draw_text_centered(canvas, ix, iy, iw, ih, if empty { "✓" } else { "!" }, FS_TITLE, G_INK);
        let feat_tab = self.feedback_tab == FB_TAB_FEATURED;
        let title = if empty { if feat_tab { "暂无优质反馈" } else { "暂无未解决反馈" } } else { if feat_tab { "无法加载优质反馈" } else { "无法加载未解决反馈" } };
        self.ui_draw_text_centered(canvas, lay.title.0, lay.title.1, lay.title.2, lay.title.3, title, FS_ITEM_TITLE, G_INK);
        let hint = if empty { if feat_tab { "近一个月暂无设为优质的反馈" } else { "问题都已处理完成，或还没有人提交反馈" } } else { "请检查 Kindle 是否已连接 WiFi，或稍后重试" };
        self.ui_draw_text_centered(canvas, lay.hint.0, lay.hint.1, lay.hint.2, lay.hint.3, hint, FS_BODY, G_MUTED);
        if let Some((sx, sy, sw_, sh_)) = lay.sub {
            let shown = self.ui_fit_text(msg, FS_FB_AUX, sw_ - 80);
            self.ui_draw_text_centered(canvas, sx, sy, sw_, sh_, &shown, FS_FB_AUX, G_BORDER_SOFT);
        }
        let label = if empty { "提交反馈" } else { "重试" };
        fb_btn_st(canvas, &mut self.ui_font, lay.btn.0, lay.btn.1, lay.btn.2, lay.btn.3, label, FS_CONTROL, true, false);
    }

    fn draw_feedback_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, it: &FeedbackOpenItem) {
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 2.0);
        let pad_x = 20; let pad_top = 10; let pad_bottom = 8;
        let lb_cap = self.ui_line_box(FS_FB_AUX);
        let lb_sec = self.ui_line_box(FS_BODY);
        let pill_h = (lb_cap.height + 8).max(28);
        let row_cy = y + pad_top + pill_h / 2;
        let cw = self.fb_pill(canvas, x + pad_x, row_cy, fb_category_label(&it.category), FS_FB_AUX, 0);
        let mut px = x + pad_x + cw + 8;
        if it.featured {
            let fw = self.fb_pill(canvas, px, row_cy, "优质反馈", FS_FB_AUX, 2);
            px += fw + 8;
        }
        let tag = if it.mine { "我的" } else { "其他用户" };
        self.fb_pill(canvas, px, row_cy, tag, FS_FB_AUX, if it.mine { 1 } else { 0 });
        let st = fb_status_label(&it.status);
        let st_w = self.fb_pill_width(st, FS_FB_AUX);
        self.fb_pill(canvas, x + w - pad_x - st_w, row_cy, st, FS_FB_AUX, fb_status_style(&it.status));
        let meta_top = y + pad_top + pill_h + 2;
        let meta = format!("{} · {}", it.id, format_mmdd_hhmm(it.updated_at.max(it.created_at)));
        let meta_fit = self.ui_fit_text(&meta, FS_FB_AUX, w - 2 * pad_x);
        self.ui_draw_text_baseline(canvas, x + pad_x, meta_top + lb_cap.ascent, &meta_fit, FS_FB_AUX, G_MUTED_SOFT);
        let foot_h = lb_cap.height.max(22);
        let foot_cy = y + h - pad_bottom - foot_h / 2;
        let upd = format!("更新于 {}", format_mmdd_hhmm(it.updated_at.max(it.created_at)));
        let _ = self.draw_pair_row(canvas, x + pad_x, x + w - pad_x, foot_cy, &upd, FS_FB_AUX, G_MUTED_SOFT, "查看详情 →", FS_FB_AUX, G_INK2, 10);
        let reply_h = (lb_sec.height + 12).max(34);
        let reply_bottom = foot_cy - foot_h / 2 - 2;
        let reply_top = reply_bottom - reply_h;
        let desc_top = meta_top + lb_cap.height + 2;
        let desc_bottom = reply_top - 2;
        let desc_avail = (desc_bottom - desc_top).max(lb_sec.height);
        let max_lines = (desc_avail / lb_sec.height.max(1)).clamp(1, 3) as usize;
        let mut lines = self.ui_wrap_text(&it.description, FS_BODY, (w - 2 * pad_x).max(80) as usize);
        self.ui_ellipsize_lines(&mut lines, max_lines, FS_BODY, w - 2 * pad_x);
        for (i, line) in lines.iter().take(max_lines).enumerate() {
            let ly = desc_top + i as i32 * lb_sec.height;
            if ly + lb_sec.height > reply_top { break; }
            self.ui_draw_text_baseline(canvas, x + pad_x, ly + lb_sec.ascent, line, FS_BODY, G_INK);
        }
        let reply_cy = reply_top + reply_h / 2;
        let note = it.admin_note.trim();
        if !note.is_empty() {
            canvas.fill_round_rect(x + pad_x, reply_top, w - 2 * pad_x, reply_h, 9, G_SURFACE_ALT);
            canvas.fill_round_rect(x + pad_x + 7, reply_top + 6, 4, reply_h - 12, 2, G_INK);
            let label = "官方回复";
            let lw = self.ui_text_width(label, FS_FB_AUX) as i32 + 8;
            self.ui_draw_text_ink(canvas, x + pad_x + 20, reply_cy, label, FS_FB_AUX, G_MUTED);
            let max_tw = w - 2 * pad_x - 20 - lw - 8;
            let shown = self.ui_fit_text(note, FS_BODY, max_tw.max(60));
            self.ui_draw_text_ink(canvas, x + pad_x + 20 + lw, reply_cy, &shown, FS_BODY, G_INK);
        } else {
            self.ui_draw_text_ink(canvas, x + pad_x, reply_cy, "暂无官方回复，有新进展会在这里更新", FS_FB_AUX, G_BORDER_SOFT);
        }
    }

    pub(super) fn render_feedback_list(&mut self, canvas: &mut Canvas) {
        let header_info = if self.feedback_loading && self.feedback_items.is_empty() {
            "加载中".to_string()
        } else if self.feedback_error.is_some() && self.feedback_items.is_empty() {
            "未连接".to_string()
        } else if self.feedback_tab == FB_TAB_FEATURED {
            format!("优质反馈 {}", self.feedback_featured_total)
        } else if self.feedback_loaded || !self.feedback_items.is_empty() {
            format!("未解决 {}", self.feedback_total)
        } else { String::new() };
        self.render_header(canvas, "问题反馈", &header_info);
        let g = self.fb_list_geom();
        if let Some(nr) = g.notice {
            self.draw_feedback_notice(canvas, nr, &g.notice_lines);
        }
        let all_text = format!("全部未解决 {}", self.feedback_total);
        let mine_text = format!("我的 {}", self.feedback_mine_total);
        let featured_text = format!("优质反馈 {}", self.feedback_featured_total);
        self.fb_chip(canvas, g.all, &all_text, self.feedback_tab == FB_TAB_ALL);
        self.fb_chip(canvas, g.mine, &mine_text, self.feedback_tab == FB_TAB_MINE);
        self.fb_chip(canvas, g.featured, &featured_text, self.feedback_tab == FB_TAB_FEATURED);
        fb_btn_st(canvas, &mut self.ui_font, g.refresh.0, g.refresh.1, g.refresh.2, g.refresh.3, "刷新", FS_BODY, false, false);
        self.draw_feedback_hintbar(canvas, g.hint, g.hint_btn);
        let page_indices = self.feedback_page_indices();
        if self.feedback_loading && self.feedback_items.is_empty() {
            self.ui_draw_text_centered(canvas, 56, g.list_top, sw() - 112, g.list_bottom - g.list_top, "正在加载未解决的反馈…", FS_BODY, G_MUTED);
        } else if self.feedback_error.is_some() && self.feedback_items.is_empty() {
            let msg = self.feedback_error.clone().unwrap_or_default();
            let sl = self.fb_state_layout(&g, false, &msg);
            self.draw_feedback_state(canvas, &sl, false, &msg);
        } else if page_indices.is_empty() {
            let sl = self.fb_state_layout(&g, true, "");
            self.draw_feedback_state(canvas, &sl, true, "");
        } else {
            let page_items: Vec<FeedbackOpenItem> = page_indices.iter().filter_map(|&i| self.feedback_items.get(i).cloned()).collect();
            for (i, it) in page_items.iter().enumerate() {
                let y = g.list_top + i as i32 * (g.card_h + g.card_gap);
                self.draw_feedback_card(canvas, 56, y, sw() - 112, g.card_h, it);
            }
        }
        let pages = self.feedback_pages();
        let info = if self.feedback_tab == FB_TAB_FEATURED {
            format!("第 {} / {} 页 · 近一个月优质反馈 {} 条", self.feedback_page + 1, pages, self.feedback_featured_total)
        } else if self.feedback_tab == FB_TAB_MINE {
            format!("第 {} / {} 页 · 我的未解决 {} 条", self.feedback_page + 1, pages, self.feedback_mine_total)
        } else {
            format!("第 {} / {} 页 · 未解决 {} 条（我的 {} 条）", self.feedback_page + 1, pages, self.feedback_total, self.feedback_mine_total)
        };
        self.ui_draw_text_centered(canvas, 56, g.info_y, sw() - 112, 36, &info, FS_BODY, G_MUTED);
        fb_btn_st(canvas, &mut self.ui_font, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false, false);
        fb_btn_st(canvas, &mut self.ui_font, 332, SUB_BOTTOM_Y80, 220, BOTTOM_ROW_H, "提交反馈", FS_CONTROL, true, false);
        fb_btn_st(canvas, &mut self.ui_font, 560, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "上一页", FS_CONTROL, false, self.feedback_page == 0);
        fb_btn_st(canvas, &mut self.ui_font, 896, SUB_BOTTOM_Y80, 320, BOTTOM_ROW_H, "下一页", FS_CONTROL, false, self.feedback_page + 1 >= pages);
    }

    pub(super) fn tap_feedback_list(&mut self, x: i32, y: i32) {
        let g = self.fb_list_geom();
        let hit = |r: (i32, i32, i32, i32)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3;
        if hit(g.all) { self.feedback_tab = FB_TAB_ALL; self.feedback_page = 0; self.flash = true; return; }
        if hit(g.mine) { self.feedback_tab = FB_TAB_MINE; self.feedback_page = 0; self.flash = true; return; }
        if hit(g.featured) { self.feedback_tab = FB_TAB_FEATURED; self.feedback_page = 0; self.flash = true; return; }
        if hit(g.refresh) { self.request_feedback_open(); self.flash = true; return; }
        if hit(g.hint) {
            if self.web.is_some() { self.screen = Screen::FeedbackHint; }
            else { self.toggle_web_service(); }
            self.flash = true;
            return;
        }
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 { self.screen = Screen::Settings; self.flash = true; }
            else if x >= 332 && x < 552 { self.screen = Screen::FeedbackHint; self.flash = true; }
            else if x >= 560 && x < 880 {
                if self.feedback_page > 0 { self.feedback_page -= 1; self.flash = true; }
            } else if x >= 896 && x < 1216 {
                let pages = self.feedback_pages();
                if self.feedback_page + 1 < pages { self.feedback_page += 1; self.flash = true; }
            }
            return;
        }
        if self.feedback_items.is_empty() {
            if self.feedback_loading { return; }
            let empty = self.feedback_error.is_none();
            let msg = self.feedback_error.clone().unwrap_or_default();
            let sl = self.fb_state_layout(&g, empty, &msg);
            if hit(sl.btn) {
                if empty { self.screen = Screen::FeedbackHint; }
                else { self.request_feedback_open(); }
                self.flash = true;
            }
            return;
        }
        if y < g.list_top || y > g.list_bottom { return; }
        let page_indices = self.feedback_page_indices();
        for (i, &idx) in page_indices.iter().enumerate() {
            let cy = g.list_top + i as i32 * (g.card_h + g.card_gap);
            if y >= cy && y < cy + g.card_h && x >= 56 && x < sw() - 56 {
                if let Some(it) = self.feedback_items.get(idx) {
                    self.feedback_detail_id = it.id.clone();
                    self.screen = Screen::FeedbackDetail;
                    self.flash = true;
                }
                return;
            }
        }
    }

    fn fb_detail_layout(&mut self, item: &FeedbackOpenItem) -> FbDetailLayout {
        let x = 56;
        let w = sw() - 112;
        let top = HEADER_H + 8;
        let bottom = SUB_BOTTOM_Y80 - 16;
        let stack_h = (bottom - top).max(300);
        let gap = 14;
        let lb_sec = self.ui_line_box(FS_BODY);
        let lb_cap = self.ui_line_box(FS_FB_AUX);
        let lb_author = self.ui_line_box(FS_BODY);
        let pad = 16;
        let pill_h = (lb_cap.height + 8).max(28);
        let status_h = pad + pill_h + 4 + lb_cap.height + 10 + 38 + 6 + lb_cap.height + 8 + lb_cap.height + pad;
        let waiting = item.admin_note.trim().is_empty();
        let note_text = if waiting { "等待官方回复".to_string() } else { item.admin_note.trim().to_string() };
        let quote_w = (w - 2 * pad - 46).max(120);
        let mut reply_lines = self.ui_wrap_text(&note_text, FS_BODY, quote_w as usize);
        self.ui_ellipsize_lines(&mut reply_lines, 3, FS_BODY, quote_w);
        if reply_lines.is_empty() { reply_lines.push(String::new()); }
        let quote_h = reply_lines.len() as i32 * lb_sec.height + 16;
        let reply_h = pad + lb_author.height + 8 + quote_h + if waiting { 0 } else { 6 + lb_cap.height } + pad;
        let info_note = if item.mine {
            "本人可在网页「我的反馈」查看附件与完整记录；他人反馈仅展示公开摘要与官方回复。"
        } else {
            "他人反馈仅展示公开摘要与官方回复，不展示联系方式、日志与截图。"
        };
        let mut note_lines = self.ui_wrap_text(info_note, FS_FB_AUX, (w - 2 * pad).max(120) as usize);
        self.ui_ellipsize_lines(&mut note_lines, 2, FS_FB_AUX, w - 2 * pad);
        let note_h = (note_lines.len().max(1) as i32) * lb_cap.height;
        let cell_h = lb_cap.height + lb_sec.height + 6;
        let info_h = pad + lb_author.height + 8 + 2 * cell_h + 6 + note_h + pad;
        let rel_item_h = 16 + pill_h + 2 + lb_sec.height + 2 + lb_cap.height;
        let rel_title_h = lb_author.height;
        let rel_gap = 8;
        let rel_candidates: Vec<FeedbackOpenItem> = self.feedback_items.iter().filter(|it| it.id != item.id && it.is_open()).take(5).cloned().collect();
        let desc_text = if item.description.trim().is_empty() { "（无描述）" } else { item.description.trim() };
        let desc_w = (w - 2 * pad).max(120);
        let mut desc_lines = self.ui_wrap_text(desc_text, FS_BODY, desc_w as usize);
        let desc_extra = pad * 2 + lb_author.height + 8;
        let desc_min = desc_extra + 2 * lb_sec.height;
        let mut n = rel_candidates.len();
        let mut rel_h = 0i32;
        let mut desc_max_lines = 2usize;
        loop {
            let rh = if n > 0 { pad + rel_title_h + 8 + n as i32 * rel_item_h + (n as i32 - 1).max(0) * rel_gap + pad } else { 0 };
            let gaps = gap * 3 + if n > 0 { gap } else { 0 };
            let avail = stack_h - status_h - reply_h - info_h - gaps - rh;
            if avail >= desc_min || n == 0 {
                rel_h = rh;
                desc_max_lines = ((avail - desc_extra).max(lb_sec.height) / lb_sec.height.max(1)).max(1) as usize;
                break;
            }
            n -= 1;
        }
        if desc_lines.len() > desc_max_lines {
            self.ui_ellipsize_lines(&mut desc_lines, desc_max_lines, FS_BODY, desc_w);
        }
        let desc_h = desc_extra + (desc_lines.len().max(1) as i32) * lb_sec.height;
        let mut y = top;
        let status = (x, y, w, status_h); y += status_h + gap;
        let reply = (x, y, w, reply_h); y += reply_h + gap;
        let desc = (x, y, w, desc_h); y += desc_h + gap;
        let info = (x, y, w, info_h); y += info_h + gap;
        let related = if n > 0 { Some((x, y, w, rel_h)) } else { None };
        let mut related_rects = Vec::new();
        if let Some((rx, ry, rw, _)) = related {
            let first_y = ry + pad + rel_title_h + 8;
            for (i, it) in rel_candidates.iter().take(n).enumerate() {
                let iy = first_y + i as i32 * (rel_item_h + rel_gap);
                related_rects.push((rx + pad, iy, rw - 2 * pad, rel_item_h, it.id.clone()));
            }
        }
        FbDetailLayout { status, reply, desc, info, related, related_rects, reply_lines, reply_waiting: waiting, quote_h, pill_h }
    }

    pub(super) fn render_feedback_detail(&mut self, canvas: &mut Canvas) {
        let item = self.feedback_items.iter().find(|i| i.id == self.feedback_detail_id).cloned();
        let Some(item) = item else {
            self.render_header(canvas, "反馈详情", "");
            self.ui_draw_text_centered(canvas, 56, HEADER_H + 40, sw() - 112, 360, "该反馈已不在未解决列表", FS_BODY, G_MUTED);
            fb_btn_st(canvas, &mut self.ui_font, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回列表", FS_CONTROL, false, false);
            return;
        };
        let header_info = format!("{} · {}", if item.mine { "我的反馈" } else { "其他用户" }, fb_status_label(&item.status));
        self.render_header(canvas, "反馈详情", &header_info);
        let lay = self.fb_detail_layout(&item);
        let pad = 16;
        let lb_sec = self.ui_line_box(FS_BODY);
        let lb_cap = self.ui_line_box(FS_FB_AUX);
        let lb_author = self.ui_line_box(FS_BODY);
        // 状态卡
        let (sx, sy, sw_, sh_) = lay.status;
        draw_ui_card(canvas, sx, sy, sw_, sh_, G_BORDER, 2.0);
        let row_cy = sy + pad + lay.pill_h / 2;
        let cw = self.fb_pill(canvas, sx + pad, row_cy, fb_category_label(&item.category), FS_FB_AUX, 0);
        let mut px = sx + pad + cw + 8;
        if item.featured {
            let fw = self.fb_pill(canvas, px, row_cy, "优质反馈", FS_FB_AUX, 2);
            px += fw + 8;
        }
        let tag = if item.mine { "我的" } else { "其他用户" };
        self.fb_pill(canvas, px, row_cy, tag, FS_FB_AUX, if item.mine { 1 } else { 0 });
        let st = fb_status_label(&item.status);
        let st_w = self.fb_pill_width(st, FS_FB_AUX);
        self.fb_pill(canvas, sx + sw_ - pad - st_w, row_cy, st, FS_FB_AUX, fb_status_style(&item.status));
        let meta_top = sy + pad + lay.pill_h + 4;
        let meta = format!("{} · 提交于 {} · 更新于 {}", item.id, format_mmdd_hhmm(item.created_at), format_mmdd_hhmm(item.updated_at));
        let meta_fit = self.ui_fit_text(&meta, FS_FB_AUX, sw_ - 2 * pad);
        self.ui_draw_text_baseline(canvas, sx + pad, meta_top + lb_cap.ascent, &meta_fit, FS_FB_AUX, G_MUTED_SOFT);
        let steps_y = meta_top + lb_cap.height + 10;
        let dot = 38;
        let dot_cy = steps_y + dot / 2;
        let current = fb_status_step(&item.status) as usize;
        let labels = ["待处理", "已确认", "处理中", "已解决"];
        let inner_x = sx + pad;
        let inner_w = sw_ - 2 * pad;
        let mut centers = [0i32; 4];
        for i in 0..4 {
            centers[i] = inner_x + ((inner_w as f32) * (i as f32 + 0.5) / 4.0) as i32;
        }
        for i in 0..3 {
            let x1 = centers[i] + dot / 2 + 4;
            let x2 = centers[i + 1] - dot / 2 - 4;
            if x2 > x1 { canvas.fill_rect(x1, dot_cy - 1, x2 - x1, 2, if i < current { G_INK } else { G_BORDER_SOFT }); }
        }
        for i in 0..4 {
            let cx = centers[i];
            let dx = cx - dot / 2;
            if i == current {
                canvas.fill_round_rect(dx, steps_y, dot, dot, dot / 2, 0);
                self.ui_draw_text_centered(canvas, dx, steps_y, dot, dot, &(i + 1).to_string(), FS_FB_AUX, 255);
            } else {
                canvas.fill_round_rect(dx, steps_y, dot, dot, dot / 2, 255);
                canvas.stroke_round_rect(dx, steps_y, dot, dot, dot / 2, 2.0, if i < current { G_INK } else { G_BORDER });
                self.ui_draw_text_centered(canvas, dx, steps_y, dot, dot, &(i + 1).to_string(), FS_FB_AUX, if i < current { G_INK } else { G_MUTED });
            }
            let label_w = 160;
            self.ui_draw_text_centered(canvas, cx - label_w / 2, steps_y + dot + 6, label_w, lb_cap.height, labels[i], FS_FB_AUX, if i == current { G_INK } else { G_MUTED });
        }
        let hint = if item.admin_note.trim().is_empty() { "等待官方处理" } else { "官方已回复，详见下方" };
        let hint_top = steps_y + dot + 6 + lb_cap.height + 8;
        self.ui_draw_text_ink(canvas, sx + pad, hint_top + lb_cap.height / 2, hint, FS_FB_AUX, G_MUTED_SOFT);
        // 官方回复
        let (rx, ry, rw, rh) = lay.reply;
        draw_ui_card(canvas, rx, ry, rw, rh, G_BORDER, 2.0);
        self.ui_draw_text_baseline(canvas, rx + pad, ry + pad + lb_author.ascent, "官方回复", FS_BODY, G_INK);
        let quote_top = ry + pad + lb_author.height + 8;
        canvas.fill_round_rect(rx + pad, quote_top, rw - 2 * pad, lay.quote_h, 10, G_SURFACE_ALT);
        canvas.fill_round_rect(rx + pad + 10, quote_top + 8, 4, lay.quote_h - 16, 2, G_INK);
        for (i, line) in lay.reply_lines.iter().enumerate() {
            let baseline = quote_top + 8 + lb_sec.ascent + i as i32 * lb_sec.height;
            self.ui_draw_text_baseline(canvas, rx + pad + 28, baseline, line, FS_BODY, if lay.reply_waiting { G_MUTED } else { G_INK });
        }
        if !lay.reply_waiting {
            let rt = format!("回复时间 {}", format_mmdd_hhmm(item.updated_at));
            let rtop = quote_top + lay.quote_h + 6;
            self.ui_draw_text_baseline(canvas, rx + pad, rtop + lb_cap.ascent, &rt, FS_FB_AUX, G_MUTED_SOFT);
        }
        // 问题描述
        let (dx, dy, dw, dh) = lay.desc;
        draw_ui_card(canvas, dx, dy, dw, dh, G_BORDER, 2.0);
        self.ui_draw_text_baseline(canvas, dx + pad, dy + pad + lb_author.ascent, "问题描述", FS_BODY, G_INK);
        let desc_top = dy + pad + lb_author.height + 8;
        let desc_max_lines = ((dh - pad * 2 - lb_author.height - 8) / lb_sec.height.max(1)).max(1) as usize;
        let desc_text = if item.description.trim().is_empty() { "（无描述）" } else { item.description.trim() };
        let mut dlines = self.ui_wrap_text(desc_text, FS_BODY, (dw - 2 * pad).max(120) as usize);
        self.ui_ellipsize_lines(&mut dlines, desc_max_lines, FS_BODY, dw - 2 * pad);
        for (i, line) in dlines.iter().take(desc_max_lines).enumerate() {
            let baseline = desc_top + lb_sec.ascent + i as i32 * lb_sec.height;
            if baseline + lb_sec.descent > dy + dh - pad { break; }
            self.ui_draw_text_baseline(canvas, dx + pad, baseline, line, FS_BODY, G_INK);
        }
        // 反馈信息
        let (ix, iy, iw, ih) = lay.info;
        draw_ui_card(canvas, ix, iy, iw, ih, G_BORDER, 2.0);
        self.ui_draw_text_baseline(canvas, ix + pad, iy + pad + lb_author.ascent, "反馈信息", FS_BODY, G_INK);
        let grid_top = iy + pad + lb_author.height + 8;
        let col_w = (iw - 2 * pad - 16) / 2;
        let cell_h = lb_cap.height + lb_sec.height + 6;
        let cells = [
            ("反馈编号", item.id.clone()),
            ("来源", if item.mine { "我的反馈".to_string() } else { "其他用户".to_string() }),
            ("提交时间", format_mmdd_hhmm(item.created_at)),
            ("最近更新", format_mmdd_hhmm(item.updated_at)),
        ];
        for (i, (k, v)) in cells.iter().enumerate() {
            let cx = ix + pad + (i as i32 % 2) * (col_w + 16);
            let cy = grid_top + (i as i32 / 2) * cell_h;
            self.ui_draw_text_baseline(canvas, cx, cy + lb_cap.ascent, k, FS_FB_AUX, G_MUTED_SOFT);
            let vfit = self.ui_fit_text(v, FS_BODY, col_w);
            self.ui_draw_text_baseline(canvas, cx, cy + lb_cap.height + 2 + lb_sec.ascent, &vfit, FS_BODY, G_INK);
        }
        let note_top = grid_top + 2 * cell_h + 6;
        let note = if item.mine {
            "本人可在网页「我的反馈」查看附件与完整记录；他人反馈仅展示公开摘要与官方回复。"
        } else {
            "他人反馈仅展示公开摘要与官方回复，不展示联系方式、日志与截图。"
        };
        let mut nlines = self.ui_wrap_text(note, FS_FB_AUX, (iw - 2 * pad).max(120) as usize);
        self.ui_ellipsize_lines(&mut nlines, 2, FS_FB_AUX, iw - 2 * pad);
        for (i, line) in nlines.iter().enumerate() {
            let baseline = note_top + lb_cap.ascent + i as i32 * lb_cap.height;
            if baseline + lb_cap.descent > iy + ih - 8 { break; }
            self.ui_draw_text_baseline(canvas, ix + pad, baseline, line, FS_FB_AUX, G_MUTED);
        }
        // 其他未解决反馈
        if let Some((rx, ry, rw, rh)) = lay.related {
            draw_ui_card(canvas, rx, ry, rw, rh, G_BORDER, 2.0);
            self.ui_draw_text_baseline(canvas, rx + pad, ry + pad + lb_author.ascent, "其他未解决反馈", FS_BODY, G_INK);
            let rel_items: Vec<FeedbackOpenItem> = self.feedback_items.iter()
                .filter(|x| x.id != item.id && x.is_open())
                .take(lay.related_rects.len())
                .cloned()
                .collect();
            for (i, rect) in lay.related_rects.iter().enumerate() {
                let (ix2, iy2, iw2, ih2, _) = rect;
                let Some(it) = rel_items.get(i) else { continue; };
                canvas.fill_round_rect(*ix2, *iy2, *iw2, *ih2, 10, 255);
                canvas.stroke_round_rect(*ix2, *iy2, *iw2, *ih2, 10, 2.0, G_BORDER_SOFT);
                let row_cy2 = *iy2 + 8 + lay.pill_h / 2;
                let cw2 = self.fb_pill(canvas, *ix2 + 14, row_cy2, fb_category_label(&it.category), FS_FB_AUX, 0);
                let tag2 = if it.mine { "我的" } else { "其他用户" };
                self.fb_pill(canvas, *ix2 + 14 + cw2 + 8, row_cy2, tag2, FS_FB_AUX, if it.mine { 1 } else { 0 });
                let st2 = fb_status_label(&it.status);
                let stw2 = self.fb_pill_width(st2, FS_FB_AUX);
                self.fb_pill(canvas, *ix2 + *iw2 - 14 - stw2, row_cy2, st2, FS_FB_AUX, fb_status_style(&it.status));
                let desc_y = *iy2 + 8 + lay.pill_h + 2;
                let dfit = self.ui_fit_text(&it.description, FS_BODY, *iw2 - 28);
                self.ui_draw_text_baseline(canvas, *ix2 + 14, desc_y + lb_sec.ascent, &dfit, FS_BODY, G_INK);
                let meta_cy = *iy2 + *ih2 - 8 - lb_cap.height / 2;
                let meta_l = format!("{} · 更新于 {}", it.id, format_mmdd_hhmm(it.updated_at.max(it.created_at)));
                let _ = self.draw_pair_row(canvas, *ix2 + 14, *ix2 + *iw2 - 14, meta_cy, &meta_l, FS_FB_AUX, G_MUTED_SOFT, "查看详情 →", FS_FB_AUX, G_INK2, 8);
            }
        }
        fb_btn_st(canvas, &mut self.ui_font, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回列表", FS_CONTROL, false, false);
        fb_btn_st(canvas, &mut self.ui_font, 332, SUB_BOTTOM_Y80, 220, BOTTOM_ROW_H, "刷新", FS_CONTROL, false, false);
    }

    pub(super) fn tap_feedback_detail(&mut self, x: i32, y: i32) {
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= 56 && x < 316 { self.screen = Screen::FeedbackList; self.flash = true; }
            else if x >= 332 && x < 552 { self.request_feedback_open(); self.flash = true; }
            return;
        }
        let item = self.feedback_items.iter().find(|i| i.id == self.feedback_detail_id).cloned();
        let Some(item) = item else { return; };
        let lay = self.fb_detail_layout(&item);
        for (rx, ry, rw, rh, id) in lay.related_rects {
            if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                self.feedback_detail_id = id;
                self.flash = true;
                return;
            }
        }
    }

    pub(super) fn render_feedback_hint(&mut self, canvas: &mut Canvas) {
        let web_on = self.web.is_some();
        let st = if web_on { "Web 服务 · 已开启" } else { "Web 服务 · 未开启" };
        self.render_header(canvas, "提交反馈", st);
        let lb_sec = self.ui_line_box(FS_BODY);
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
        self.ui_draw_text_baseline(canvas, 84, label_top + lb_sec.ascent, "反馈页面地址", FS_BODY, G_MUTED);
        if web_on {
            let url = self.feedback_url();
            let url_fit = self.ui_fit_text(&url, FS_TITLE, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, main_top + lb_title.ascent, &url_fit, FS_TITLE, G_INK);
            let desc = self.ui_fit_text("手机或电脑需与 Kindle 连接同一个 WiFi，再在浏览器打开此地址", FS_BODY, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, desc_top + lb_sec.ascent, &desc, FS_BODY, G_MUTED_SOFT);
        } else {
            let (bx, by, bw, bh) = self.feedback_enable_btn();
            fb_btn(canvas, &mut self.ui_font, bx, by, bw, bh, "开启 Web 服务", FS_ITEM_TITLE, true);
            let desc = self.ui_fit_text("开启后才能通过浏览器访问反馈页面；端口可能被占用，失败会提示。", FS_BODY, sw() - 112 - 56);
            self.ui_draw_text_baseline(canvas, 84, desc_top + lb_sec.ascent, &desc, FS_BODY, G_MUTED_SOFT);
        }
        canvas.fill_round_rect(84, pill_top, sw() - 168, pill_h, 12, G_SURFACE_ALT);
        let pill_text = self.ui_fit_text("反馈在网页中填写和提交；本页仅用于提示操作步骤", FS_BODY, sw() - 168 - 36);
        self.ui_draw_text_ink(canvas, 102, pill_top + pill_h / 2, &pill_text, FS_BODY, G_MUTED);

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
            let dfit = self.ui_fit_text(desc, FS_BODY, desc_max);
            let slot_top = top + i as i32 * slot_h;
            let (cy1, cy2) = self.ui_pair_centers(slot_top, slot_h, &tfit, FS_ITEM_TITLE, &dfit, FS_BODY);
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
            self.ui_draw_text_ink(canvas, cx + circle + 20, cy2, dfit, FS_BODY, G_MUTED_SOFT);
            let _ = slot_top;
        }

        // 底部：仅保留「返回」
        fb_btn(canvas, &mut self.ui_font, 56, SUB_BOTTOM_Y80, 260, BOTTOM_ROW_H, "返回", FS_CONTROL, false);
    }

    pub(super) fn tap_feedback_hint(&mut self, x: i32, y: i32) {
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        if y >= py && y < py + bh {
            if x >= 56 && x < 316 { self.screen = Screen::FeedbackList; self.flash = true; }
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
