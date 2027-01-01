//! PDF 专用「更多」菜单（单列分组弹层，无标题栏）。
//!
//! 设计稿见 design/reader-more-pdf.html：顶部 2×2 快捷开关（自动翻页/夜间模式/无线网络/蓝牙），
//! 分组「缓存与目录」（重新提取书签目录/清理本书图像缓存/清理全库图像缓存）与
//! 「页面与重置」（重置全书白边裁剪/恢复 PDF 默认排版/退出软件）。
use super::*;

const PM_W: i32 = 728;
const PM_PAD: i32 = 18;
const PM_QUICK_H: i32 = 86;
const PM_QUICK_GAP: i32 = 12;
const PM_QUICK_W: i32 = (PM_W - PM_PAD * 2 - PM_QUICK_GAP) / 2;
const PM_SEC_H: i32 = 44;
const PM_SEC2_H: i32 = 42;
const PM_ACT_H: i32 = 70;
const PM_ACT_GAP: i32 = 8;
const PM_SEC1_ACTS: usize = 3;
const PM_SEC2_ACTS: usize = 4;
const PM_TOGGLE_H: i32 = 86;
const PM_TOGGLE_GAP: i32 = 12;

fn pm_rect() -> (i32, i32, i32, i32) {
    let h = PM_PAD + (PM_QUICK_H * 2 + PM_QUICK_GAP) + PM_TOGGLE_H + PM_TOGGLE_GAP + PM_SEC_H
        + PM_SEC1_ACTS as i32 * (PM_ACT_H + PM_ACT_GAP)
        + PM_SEC2_H + PM_SEC2_ACTS as i32 * (PM_ACT_H + PM_ACT_GAP) + 16;
    let w = PM_W;
    let x = sw() - 56 - w;
    let y = (READER_BAR_Y() - 8 - h).max(12);
    (x, y, w, h)
}

fn pm_quick_rects(px: i32, py: i32) -> [(i32, i32, i32, i32); 4] {
    let x0 = px + PM_PAD;
    let y0 = py + PM_PAD;
    [
        (x0, y0, PM_QUICK_W, PM_QUICK_H),
        (x0 + PM_QUICK_W + PM_QUICK_GAP, y0, PM_QUICK_W, PM_QUICK_H),
        (x0, y0 + PM_QUICK_H + PM_QUICK_GAP, PM_QUICK_W, PM_QUICK_H),
        (x0 + PM_QUICK_W + PM_QUICK_GAP, y0 + PM_QUICK_H + PM_QUICK_GAP, PM_QUICK_W, PM_QUICK_H),
    ]
}

fn pm_vector_rect(px: i32, py: i32) -> (i32, i32, i32, i32) {
    let x0 = px + PM_PAD;
    let y0 = py + PM_PAD + PM_QUICK_H * 2 + PM_QUICK_GAP;
    (x0, y0, PM_W - PM_PAD * 2, PM_TOGGLE_H)
}

fn pm_act_rects(px: i32, py: i32) -> (Vec<(i32, i32, i32, i32)>, i32, i32, i32) {
    let x0 = px + PM_PAD;
    let w = PM_W - PM_PAD * 2;
    let y0 = py + PM_PAD + PM_QUICK_H * 2 + PM_QUICK_GAP + PM_TOGGLE_H + PM_TOGGLE_GAP;
    let sec1_y = y0;
    let mut y = y0 + PM_SEC_H;
    let mut acts = Vec::new();
    for _ in 0..PM_SEC1_ACTS {
        y += PM_ACT_GAP;
        acts.push((x0, y, w, PM_ACT_H));
        y += PM_ACT_H;
    }
    let sec2_y = y;
    y += PM_SEC2_H;
    for _ in 0..PM_SEC2_ACTS {
        y += PM_ACT_GAP;
        acts.push((x0, y, w, PM_ACT_H));
        y += PM_ACT_H;
    }
    (acts, sec1_y, sec2_y, y)
}

fn pm_bytes(n: u64) -> String {
    if n >= 1024 * 1024 { format!("{:.0} MB", n as f64 / (1024.0 * 1024.0)) }
    else if n >= 1024 { format!("{} KB", n / 1024) }
    else { format!("{} B", n) }
}

impl App {
    pub(super) fn pdf_more_rect(&self) -> (i32, i32, i32, i32) { pm_rect() }

    fn pm_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        canvas.fill_round_rect(x, y, 68, 38, 19, if on { 0 } else { 255 });
        canvas.stroke_round_rect(x, y, 68, 38, 19, 2.0, if on { 0 } else { G_INK2 });
        let kx = if on { x + 34 } else { x + 4 };
        canvas.fill_round_rect(kx, y + 4, 26, 26, 13, if on { 255 } else { G_INK2 });
    }

    fn pm_section(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, title: &str) {
        self.ui_font.draw_text(canvas, x + 4, y + 16, title, 18, G_MUTED);
        let tw = self.ui_text_width(title, 18) as i32;
        canvas.fill_rect(x + 4 + tw + 12, y + 26, (w - tw - 28).max(0), 2, G_SURFACE_ALT);
    }

    fn pm_action(&mut self, canvas: &mut Canvas, r: (i32, i32, i32, i32), name: &str, value: &str) {
        let (x, y, w, h) = r;
        draw_ui_card(canvas, x, y, w, h, G_BORDER_SOFT, 2.0);
        self.ui_font.draw_text(canvas, x + 20, y + (h - 29) / 2, name, 24, G_INK);
        let aw = self.ui_text_width(">", 28) as i32;
        self.ui_font.draw_text(canvas, x + w - 22 - aw, y + (h - 34) / 2, ">", 28, G_MUTED_SOFT);
        if !value.is_empty() {
            let vw = self.ui_text_width(value, 19) as i32;
            let vx = x + w - 22 - aw - 16 - vw;
            self.ui_font.draw_text(canvas, vx, y + (h - 24) / 2, value, 19, G_MUTED);
        }
    }

    pub(super) fn render_pdf_more_popup(&mut self, canvas: &mut Canvas) {
        let (px, py, pw, ph) = pm_rect();
        canvas.fill_round_rect(px, py, pw, ph, 18, 255);
        canvas.stroke_round_rect(px, py, pw, ph, 18, 2.0, G_BORDER);
        let (wifi_on, _) = self.wifi_status_cached();
        let bt_on = self.bluetooth_enabled();
        let dark = self.config.dark_mode;
        let auto = self.config.auto_page_turn;
        let quick = [
            ("自动翻页", format!("{} 秒 · 每页停留", self.config.auto_page_interval), auto),
            ("夜间模式", format!("黑底白字 · {}", if dark { "开" } else { "关" }), dark),
            ("无线网络", format!("Wi-Fi · {}", if wifi_on { "已连接" } else { "已关闭" }), wifi_on),
            ("蓝牙", format!("Bluetooth · {}", if bt_on { "开" } else { "关" }), bt_on),
        ];
        for (i, (name, sub, on)) in quick.iter().enumerate() {
            let (x, y, w, h) = pm_quick_rects(px, py)[i];
            draw_ui_card(canvas, x, y, w, h, G_BORDER_SOFT, 2.0);
            self.ui_font.draw_text(canvas, x + 18, y + 18, name, 24, G_INK);
            self.ui_font.draw_text(canvas, x + 18, y + 52, sub, 16, G_MUTED);
            self.pm_switch(canvas, x + w - 18 - 68, y + (h - 38) / 2, *on);
        }
        // 矢量文字层开关
        let (vx, vy, vw, vh) = pm_vector_rect(px, py);
        let vector_on = self.pdf_cfg.vector_text;
        draw_ui_card(canvas, vx, vy, vw, vh, G_BORDER_SOFT, 2.0);
        self.ui_font.draw_text(canvas, vx + 18, vy + 18, "矢量文字层", 24, G_INK);
        let vsub = if vector_on { "文字可选 · 矢量重绘" } else { "整页位图" };
        self.ui_font.draw_text(canvas, vx + 18, vy + 52, vsub, 16, G_MUTED);
        self.pm_switch(canvas, vx + vw - 18 - 68, vy + (vh - 38) / 2, vector_on);
        let (acts, sec1_y, sec2_y, _) = pm_act_rects(px, py);
        let x0 = px + PM_PAD;
        let w0 = PM_W - PM_PAD * 2;
        self.pm_section(canvas, x0, sec1_y, w0, "缓存与目录");
        let outline_n = self.reader.as_ref().map(|r| r.outline.len()).unwrap_or(0);
        let book_id = self.book_id_str().to_string();
        let book_bytes = if book_id.is_empty() { 0 } else { self.store.book_image_cache_bytes(&book_id) };
        let all_bytes = self.store.all_image_cache_bytes();
        let names1 = [
            ("重新提取书签目录", if outline_n > 0 { format!("{} 章", outline_n) } else { "无目录".to_string() }),
            ("清理本书图像缓存", pm_bytes(book_bytes)),
            ("清理全库图像缓存", pm_bytes(all_bytes)),
        ];
        for i in 0..3 {
            let (name, val) = &names1[i];
            self.pm_action(canvas, acts[i], name, val);
        }
        self.pm_section(canvas, x0, sec2_y, w0, "页面与重置");
        let names2 = ["PDF 文字重排", "重置全书白边裁剪", "恢复 PDF 默认排版", "退出软件"];
        for i in 0..names2.len() {
            self.pm_action(canvas, acts[3 + i], names2[i], "");
        }
    }

    pub(super) fn tap_pdf_more_popup(&mut self, x: i32, y: i32) -> bool {
        let (px, py, pw, ph) = pm_rect();
        let in_popup = x >= px && x < px + pw && y >= py && y < py + ph;
        if !in_popup { return false; }
        // 快捷开关
        for (i, (rx, ry, rw, rh)) in pm_quick_rects(px, py).iter().enumerate() {
            if x >= *rx && x < rx + rw && y >= *ry && y < ry + rh {
                match i {
                    0 => {
                        if let Some(r) = self.reader.as_mut() { r.menu = false; }
                        self.open_auto_turn_panel();
                        self.flash = true;
                    }
                    1 => {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.store.save_config(&self.config);
                        self.message = format!("夜间模式：{}", if self.config.dark_mode { "开" } else { "关" });
                        self.flash = true;
                    }
                    2 => { self.toggle_wifi(); self.flash = false; }
                    _ => { self.toggle_bt(); self.flash = false; }
                }
                return true;
            }
        }
        // 矢量文字层开关
        let (vx, vy, vw, vh) = pm_vector_rect(px, py);
        if x >= vx && x < vx + vw && y >= vy && y < vy + vh {
            if let Some(r) = self.reader.as_mut() { r.menu = false; }
            self.pdf_cfg.vector_text = !self.pdf_cfg.vector_text;
            self.pdf_render_changed(false);
            return true;
        }
        // 操作项
        let (acts, _, _, _) = pm_act_rects(px, py);
        for (i, &(rx, ry, rw, rh)) in acts.iter().enumerate() {
            if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                self.pdf_more_action(i);
                return true;
            }
        }
        true
    }

    fn pdf_more_action(&mut self, idx: usize) {
        let book_id = self.book_id_str().to_string();
        if book_id.is_empty() { return; }
        match idx {
            0 => {
                // 重新提取书签目录
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.store.remove_pdf_outline_cache(&book_id);
                if let Some(r) = self.reader.as_mut() { r.outline.clear(); r.toc_page = 0; }
                let src = self.books.iter().find(|b| b.id == book_id).map(|b| b.source_path.clone()).unwrap_or_default();
                if self.pdf_outline_job.is_some() {
                    self.message = "正在提取书签目录…".to_string();
                } else if !src.is_empty() && std::path::Path::new(&src).is_file() {
                    self.start_pdf_outline_job(&book_id, &src);
                    self.message = "正在重新提取书签目录…".to_string();
                } else {
                    self.message = "源 PDF 文件不存在，无法提取目录".to_string();
                }
                self.flash = true;
            }
            1 => {
                // 清理本书图像缓存
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                let freed = self.with_busy("正在清理图像缓存", "正在删除本书图像缓存，请稍候…", |me| me.store.clear_book_image_cache(&book_id));
                self.pdf_kick_render(false);
                self.message = format!("已清理本书图像缓存 {}", pm_bytes(freed));
                self.flash = true;
            }
            2 => {
                // 清理全库图像缓存
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                let freed = self.with_busy("正在清理图像缓存", "正在删除全库图像缓存，请稍候…", |me| me.store.clear_all_image_cache());
                self.pdf_kick_render(false);
                self.message = format!("已清理全库图像缓存 {}", pm_bytes(freed));
                self.flash = true;
            }
            3 => {
                // PDF 文字重排：后台抽取文字生成按页重排章节
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                let src = self.books.iter().find(|b| b.id == book_id).map(|b| b.source_path.clone()).unwrap_or_default();
                if !src.is_empty() && std::path::Path::new(&src).is_file() {
                    self.start_pdf_reflow_job(&book_id, &src, true);
                } else {
                    self.message = "源 PDF 文件不存在，无法重排".to_string();
                    self.flash = true;
                }
            }
            4 => {
                // 重置全书白边裁剪
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.pdf_kick_render(true);
                self.message = "已重置全书白边裁剪，正在重新检测…".to_string();
                self.flash = true;
            }
            5 => {
                // 恢复 PDF 默认排版
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.reset_pdf_layout_defaults();
                self.message = "已恢复 PDF 默认排版".to_string();
                self.flash = true;
            }
            _ => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.dialog = Some(Dialog {
                    text: "退出软件？".to_string(),
                    detail: "退出后会回到系统界面，阅读进度已自动保存".to_string(),
                    action: DialogAction::Exit,
                });
                self.flash = true;
            }
        }
    }
}
