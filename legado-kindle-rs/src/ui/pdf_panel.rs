//! PDF 排版弹窗（页面 / 裁切 / 画面 / 阅读 / 主题）。
//!
//! 几何常量对齐 design/pdf-layout-panel.html（1272×1696 基准，面板居中 1168×976）。
//! 设置按书籍保存到 cache/books/<id>/pdf_config.json；修改裁剪/画面参数会清空该书图像缓存，
//! 由后台按最新参数重渲染当前页。
use super::*;

const PP_W: i32 = 1168;
const PP_H: i32 = 976;
fn pp_x() -> i32 { (sw() - PP_W) / 2 }
fn pp_y() -> i32 { (sh() - PP_H) / 2 }
const PP_PAD: i32 = 40;
const PP_CONTENT_W: i32 = PP_W - PP_PAD * 2;
fn pp_ct() -> i32 { pp_y() + 196 }
fn pp_foot_y() -> i32 { pp_y() + PP_H - 98 }

const PP_TABS: [&str; 5] = ["页面", "裁切", "画面", "阅读", "主题"];
fn pp_tab_x(i: usize) -> i32 { pp_x() + PP_PAD + i as i32 * (PP_TAB_W + 12) }
fn pp_tab_w() -> i32 { (PP_CONTENT_W - 12 * 4) / 5 }
const PP_TAB_W: i32 = 208;
const PP_TAB_Y_OFF: i32 = 92;
const PP_TAB_H: i32 = 58;

fn in_rect(x: i32, y: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

impl App {
    pub(crate) fn reader_book_is_pdf(&self) -> bool {
        let Some(r) = self.reader.as_ref() else { return false };
        self.books.iter().find(|b| b.id == r.book_id)
            .map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false)
    }

    pub(crate) fn pdf_render_options(&self) -> PdfRenderOptions {
        let c = &self.pdf_cfg;
        PdfRenderOptions {
            crop_enabled: c.crop_enabled,
            crop_threshold: c.crop_threshold(),
            crop_margin: c.crop_margin,
            contrast: c.contrast,
            brightness: c.brightness,
            text_darken: c.text_darken,
            invert: c.night_invert,
            bg_remove: c.bg_remove,
            sharpen: c.edge_sharpen,
            binarize: c.binarize,
            rotation: c.rotation % 360,
        }
    }

    pub(crate) fn save_pdf_cfg(&self) {
        let Some(r) = self.reader.as_ref() else { return };
        let book = self.books.iter().find(|b| b.id == r.book_id);
        let is_pdf = book.map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf")).unwrap_or(false);
        if !is_pdf { return; }
        let cfg = PdfBookConfig { settings: self.pdf_cfg.clone(), themes: self.pdf_themes.clone() };
        self.store.save_pdf_book_config(&r.book_id, &cfg);
    }

    /// 画面/裁切/旋转设置变化：保存配置、清空缓存并让当前页按新参数重渲染。
    pub(crate) fn pdf_render_changed(&mut self, reset_crop: bool) {
        if !self.reader_book_is_pdf() { return; }
        self.save_pdf_cfg();
        self.pdf_kick_render(reset_crop);
        self.flash = true;
    }

    pub(crate) fn pdf_kick_render(&mut self, reset_crop: bool) {
        let Some(r) = self.reader.as_ref() else { return };
        let book_id = r.book_id.clone();
        let chapter = r.chapter;
        if reset_crop { self.store.reset_pdf_crop_specs(&book_id); }
        self.store.clear_book_image_cache(&book_id);
        self.chapter_images.clear();
        self.scaled_images.clear();
        self.chapter_image_lru.clear();
        self.scaled_image_lru.clear();
        self.reader_body_cache = None;
        let text = r.chapters.get(chapter).map(|c| c.text.clone())
            .filter(|t| !t.trim().is_empty())
            .or_else(|| self.store.load_chapter_text(&book_id, chapter))
            .unwrap_or_default();
        if self.image_job.is_some() {
            self.pdf_rerender_pending = true;
        } else {
            self.ensure_chapter_images(&book_id, &text);
        }
        self.flash = true;
    }

    pub(crate) fn reset_pdf_layout_defaults(&mut self) {
        self.pdf_cfg = PdfSettings::default();
        self.save_pdf_cfg();
        self.pdf_kick_render(true);
        self.message.clear();
    }

    fn pdf_current_page_info(&self) -> (String, usize, usize, Option<(u32, u32, u32, u32)>) {
        let mut hash = String::new();
        let mut bw = 0usize;
        let mut bh = 0usize;
        if let Some(r) = self.reader.as_ref() {
            if let Some(p) = r.pages.get(r.page) {
                for l in &p.lines {
                    if let Some(mi) = image::parse_marker(l) {
                        hash = mi.hash.to_string();
                        bw = mi.w;
                        bh = mi.h;
                        break;
                    }
                }
            }
        }
        let spec = if hash.is_empty() { None } else { self.store.pdf_page_spec(self.book_id_str(), &hash) };
        let crop = spec.and_then(|s| {
            let parts: Vec<&str> = s.split(':').collect();
            if parts.len() == 7 {
                Some((parts[3].parse().ok()?, parts[4].parse().ok()?, parts[5].parse().ok()?, parts[6].parse().ok()?))
            } else { None }
        });
        if bw == 0 || bh == 0 {
            if let Some(s) = self.store.pdf_page_spec(self.book_id_str(), &hash) {
                let parts: Vec<&str> = s.split(':').collect();
                if parts.len() >= 3 {
                    bw = parts[1].parse().unwrap_or(0);
                    bh = parts[2].parse().unwrap_or(0);
                }
            }
        }
        (hash, bw, bh, crop)
    }

    pub(crate) fn book_id_str(&self) -> &str {
        self.reader.as_ref().map(|r| r.book_id.as_str()).unwrap_or("")
    }

    fn pdf_crop_percent(&self) -> i32 {
        let (_h, bw, bh, crop) = self.pdf_current_page_info();
        let Some((_, _, cw, ch)) = crop else { return 0 };
        if bw == 0 || bh == 0 { return 0; }
        let total = (bw as f64) * (bh as f64);
        let kept = (cw as f64) * (ch as f64);
        (((total - kept) / total) * 100.0).round().clamp(0.0, 99.0) as i32
    }

    fn pdf_theme_summary(s: &PdfSettings) -> String {
        let fit = ["适合屏幕", "适合宽度", "原始尺寸"][s.fit_mode.min(2) as usize];
        let crop = if s.crop_enabled {
            format!("自动裁边 {}", ["灵敏", "标准", "保守"][s.crop_strength.min(2) as usize])
        } else { "不裁边".to_string() };
        let dk = if s.text_darken == 0 { "文字加深关".to_string() } else { format!("文字加深{}", ["", "标准", "加强"][s.text_darken.min(2) as usize]) };
        format!("{} · {} · 对比度 {:.2} · 纸面亮度 {:+}", fit, crop, s.contrast, s.brightness)
    }

    fn pdf_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        canvas.fill_round_rect(x, y, 68, 38, 19, if on { 0 } else { 255 });
        canvas.stroke_round_rect(x, y, 68, 38, 19, 2.0, if on { 0 } else { G_INK2 });
        let kx = if on { x + 34 } else { x + 4 };
        canvas.fill_round_rect(kx, y + 4, 26, 26, 13, if on { 255 } else { G_INK2 });
    }

    fn pdf_seg_row(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, labels: &[&str], active: usize, font: u32) {
        let n = labels.len() as i32;
        if n <= 0 { return; }
        let gap = 10;
        let bw = (w - gap * (n - 1)) / n;
        for (i, lab) in labels.iter().enumerate() {
            let bx = x + i as i32 * (bw + gap);
            self.draw_button(canvas, bx, y, bw, 52, lab, font, i == active);
        }
    }

    pub(super) fn render_pdf_layout_panel(&mut self, canvas: &mut Canvas) {
        let px = pp_x(); let py = pp_y();
        canvas.fill_round_rect(px + 10, py + 10, PP_W, PP_H, 22, G_SHADOW);
        canvas.fill_round_rect(px, py, PP_W, PP_H, 22, if self.config.dark_mode { 32 } else { 255 });
        canvas.stroke_round_rect(px, py, PP_W, PP_H, 22, 3.0, 0);
        // 标题与当前页信息
        self.ui_font.draw_text(canvas, px + PP_PAD, py + 24, "PDF 排版", 38, 0);
        let page_no = self.reader.as_ref().map(|r| r.chapter + 1).unwrap_or(0);
        let total = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
        let sub = format!("第 {} / {} 页 · 按页优化，即时生效", page_no, total);
        self.ui_font.draw_text(canvas, px + PP_PAD + 190, py + 38, &sub, 20, G_MUTED);
        self.draw_button(canvas, px + PP_W - PP_PAD - 150, py + 22, 150, 54, "恢复默认", 22, false);
        // 5 个页签
        let tab = self.layout_tab.min(4);
        let ty = py + PP_TAB_Y_OFF;
        for (i, name) in PP_TABS.iter().enumerate() {
            let tx = px + PP_PAD + i as i32 * (PP_TAB_W + 12);
            self.draw_button(canvas, tx, ty, PP_TAB_W, PP_TAB_H, name, 24, i as u8 == tab);
        }
        canvas.fill_rect(px + PP_PAD, py + 172, PP_CONTENT_W, 2, G_SUNK);

        let cfg = self.pdf_cfg.clone();
        let themes = self.pdf_themes.clone();
        let ct = pp_ct();
        match tab {
            0 => self.render_pdf_page_tab(canvas, &cfg, ct),
            1 => self.render_pdf_crop_tab(canvas, &cfg, ct),
            2 => self.render_pdf_display_tab(canvas, &cfg, ct),
            3 => self.render_pdf_read_tab(canvas, &cfg, ct),
            _ => self.render_pdf_theme_tab(canvas, &themes, ct),
        }

        // 底部操作栏
        let fy = pp_foot_y();
        canvas.fill_rect(px + PP_PAD, fy, PP_CONTENT_W, 2, G_SUNK);
        self.ui_font.draw_text(canvas, px + PP_PAD, fy + 38, "改动即时生效", 20, G_INK);
        self.ui_font.draw_text(canvas, px + PP_PAD + 124, fy + 38, "· PDF 排版设置按书籍保存", 20, G_MUTED);
        self.draw_button(canvas, px + PP_W - PP_PAD - 180, fy + 17, 180, 64, "完成", 26, true);
        self.draw_button(canvas, px + PP_W - PP_PAD - 180 - 16 - 150, fy + 17, 150, 64, "取消", 26, false);
    }

    fn render_pdf_page_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        self.ui_font.draw_text(canvas, x0, ct, "适配方式", 19, G_MUTED);
        let opt_y = ct + 30;
        let ow = (w_all - 32) / 3;
        let fits = [("适合屏幕", "整页完整显示
四周自动留黑"), ("适合宽度", "左右铺满屏幕
上下延展显示"), ("原始尺寸", "按渲染像素
1:1 呈现")];
        for (i, (name, desc)) in fits.iter().enumerate() {
            let ox = x0 + i as i32 * (ow + 16);
            let active = cfg.fit_mode as usize == i;
            draw_ui_card(canvas, ox, opt_y, ow, 116, if active { 0 } else { G_BORDER }, if active { 3.0 } else { 2.0 });
            canvas.fill_round_rect(ox + 18, opt_y + 22, 42, 52, 6, G_SURFACE_ALT);
            canvas.stroke_round_rect(ox + 18, opt_y + 22, 42, 52, 6, 2.0, G_INK2);
            self.ui_font.draw_text(canvas, ox + 78, opt_y + 26, name, 25, 0);
            let d0 = desc.lines().next().unwrap_or("");
            let d1 = desc.lines().nth(1).unwrap_or("");
            self.ui_font.draw_text(canvas, ox + 78, opt_y + 62, d0, 17, G_MUTED);
            self.ui_font.draw_text(canvas, ox + 78, opt_y + 84, d1, 17, G_MUTED);
            if active {
                canvas.fill_round_rect(ox + ow - 74, opt_y + 14, 56, 30, 15, 0);
                self.draw_centered_text(canvas, ox + ow - 74, opt_y + 14, 56, 30, "当前", 15, 255);
            }
        }
        // 旋转 + 横屏分栏
        let row_y = ct + 166;
        let cw = (w_all - 18) / 2;
        for (i, _) in [0, 1].iter().enumerate() {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row_y, cw, 142, G_BORDER, 2.0);
        }
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 16, "页面旋转", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 46, "仅旋转显示方向，不改写源文件", 17, G_MUTED);
        let rot_labels = ["0°", "90°", "180°", "270°"];
        let sel = match cfg.rotation % 360 { 90 => 1, 180 => 2, 270 => 3, _ => 0 };
        self.pdf_seg_row(canvas, x0 + 20, row_y + 76, cw - 40, &rot_labels, sel, 21);
        let cx2 = x0 + cw + 18;
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 16, "横屏分栏", 22, 0);
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 46, "横屏时单页居中或双页并排", 17, G_MUTED);
        self.pdf_seg_row(canvas, cx2 + 20, row_y + 76, cw - 40, &["单页", "双页并排"], if cfg.landscape_spread { 1 } else { 0 }, 21);
        // 翻页方向 + 翻页刷新
        let row2_y = ct + 326;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row2_y, cw, 142, G_BORDER, 2.0);
        }
        self.ui_font.draw_text(canvas, x0 + 20, row2_y + 16, "翻页方向", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 20, row2_y + 46, "实体翻页键与点击热区跟随此方向", 17, G_MUTED);
        self.pdf_seg_row(canvas, x0 + 20, row2_y + 76, cw - 40, &["← 左翻下一页", "右翻下一页 →"], if cfg.turn_reverse { 1 } else { 0 }, 21);
        self.ui_font.draw_text(canvas, cx2 + 20, row2_y + 16, "翻页刷新", 22, 0);
        self.ui_font.draw_text(canvas, cx2 + 20, row2_y + 46, "扫描书 / 漫画可选每次全刷，减少残影", 17, G_MUTED);
        self.pdf_seg_row(canvas, cx2 + 20, row2_y + 76, cw - 40, &["局部刷新", "每次全刷"], if cfg.full_refresh { 1 } else { 0 }, 21);
        // 当前页信息
        let info_y = ct + 486;
        draw_ui_card(canvas, x0, info_y, w_all, 84, G_BORDER_SOFT, 2.0);
        let (_h, bw, bh, _) = self.pdf_current_page_info();
        let dims = if bw > 0 && bh > 0 { format!("当前页 {} × {}", bw, bh) } else { "当前页未渲染".to_string() };
        canvas.fill_round_rect(x0 + 20, info_y + 22, 220, 40, 20, 255);
        canvas.stroke_round_rect(x0 + 20, info_y + 22, 220, 40, 20, 2.0, G_BORDER);
        self.draw_centered_text(canvas, x0 + 20, info_y + 22, 220, 40, &dims, 18, G_INK2);
        self.ui_font.draw_text(canvas, x0 + 258, info_y + 32, &format!("屏幕 {} × {} · 清晰度优先", sw(), sh()), 18, G_MUTED);
        self.draw_button(canvas, x0 + w_all - 20 - 180, info_y + 14, 180, 56, "重渲染当前页", 20, false);
    }

    fn render_pdf_crop_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        // 自动裁白边总开关
        draw_ui_card(canvas, x0, ct, w_all, 126, if cfg.crop_enabled { 0 } else { G_BORDER }, if cfg.crop_enabled { 3.0 } else { 2.0 });
        self.pdf_switch(canvas, x0 + 24, ct + 44, cfg.crop_enabled);
        self.ui_font.draw_text(canvas, x0 + 112, ct + 26, "自动裁白边", 27, 0);
        let status = if cfg.crop_enabled { "已开启" } else { "已关闭" };
        canvas.fill_round_rect(x0 + 112 + 150, ct + 26, 92, 36, 18, 255);
        canvas.stroke_round_rect(x0 + 112 + 150, ct + 26, 92, 36, 18, 2.0, 0);
        self.draw_centered_text(canvas, x0 + 112 + 150, ct + 26, 92, 36, status, 18, 0);
        self.ui_font.draw_text(canvas, x0 + 112, ct + 70, "按页独立检测四周空白，裁掉页边留白并放大正文区；裁剪框缓存在本页索引中，重复打开不再检测。", 17, G_MUTED);
        let pct = self.pdf_crop_percent();
        let pill = if pct > 0 { format!("本页已裁 {}%", pct) } else { "本页未裁剪".to_string() };
        canvas.fill_round_rect(x0 + w_all - 28 - 170, ct + 42, 170, 42, 21, 255);
        canvas.stroke_round_rect(x0 + w_all - 28 - 170, ct + 42, 170, 42, 21, 2.0, 0);
        self.draw_centered_text(canvas, x0 + w_all - 28 - 170, ct + 42, 170, 42, &pill, 18, 0);
        // 检测强度 + 保留边距
        let row_y = ct + 144;
        let cw = (w_all - 18) / 2;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row_y, cw, 150, G_BORDER, 2.0);
        }
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 16, "检测强度", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 46, &format!("灰度阈值 {} · 采样 4px · 适合扫描书与打印版", cfg.crop_threshold()), 17, G_MUTED);
        let st = cfg.crop_strength.min(2) as usize;
        self.pdf_seg_row(canvas, x0 + 20, row_y + 84, cw - 40, &["灵敏", "标准", "保守"], st, 21);
        let cx2 = x0 + cw + 18;
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 16, "保留边距", 22, 0);
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 46, "在内容外保留安全距离，避免贴边裁切", 17, G_MUTED);
        self.draw_button(canvas, cx2 + 20, row_y + 84, 58, 52, "-", 30, false);
        let vx = cx2 + 20 + 58 + 12;
        let vw = cw - 40 - 58 * 2 - 24;
        canvas.fill_round_rect(vx, row_y + 84, vw, 52, 12, 255);
        canvas.stroke_round_rect(vx, row_y + 84, vw, 52, 12, 2.0, G_INK2);
        self.draw_centered_text(canvas, vx, row_y + 84, vw, 52, &format!("{} px", cfg.crop_margin), 25, 0);
        self.draw_button(canvas, vx + vw + 12, row_y + 84, 58, 52, "+", 30, false);
        // 当前页裁剪信息
        let card_y = ct + 310;
        let card_h = 328;
        draw_ui_card(canvas, x0, card_y, w_all, card_h, G_BORDER, 2.0);
        // 左侧示意图
        let dx = x0 + 24; let dy = card_y + 22; let dw = 258; let dh = card_h - 44;
        canvas.fill_round_rect(dx, dy, dw, dh, 12, G_SURFACE_ALT);
        canvas.stroke_round_rect(dx, dy, dw, dh, 12, 2.0, G_BORDER_SOFT);
        canvas.fill_rect(dx + 36, dy + 24, dw - 72, dh - 48, 255);
        canvas.frame_rect(dx + 20, dy + 40, dw - 40, dh - 80, 3, 0);
        for i in 0..4 {
            canvas.fill_rect(dx + 46, dy + 72 + i * 32, dw - 92 - (i % 2) * 28, 8, G_BORDER);
        }
        // 右侧键值信息
        let (_h, bw, bh, crop) = self.pdf_current_page_info();
        let ix = x0 + 316;
        let iw = w_all - 316 - 24;
        let rows: [(&str, String); 4] = [
            ("页面原尺寸", if bw > 0 && bh > 0 { format!("{} × {} px", bw, bh) } else { "尚未加载".to_string() }),
            ("裁剪后区域", crop.map(|(_, _, cw_, ch_)| format!("{} × {} px", cw_, ch_)).unwrap_or_else(|| "未裁剪".to_string())),
            ("裁剪框原点", crop.map(|(cx, cy, _, _)| format!("x {} · y {}", cx, cy)).unwrap_or_else(|| "—".to_string())),
            ("裁剪缓存", if crop.is_some() { "已写入本页索引".to_string() } else { "待检测".to_string() }),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let ry = card_y + 22 + i as i32 * 50;
            self.ui_font.draw_text(canvas, ix, ry + 4, k, 19, G_MUTED);
            let vw2 = self.ui_text_width(v, 20) as i32;
            self.ui_font.draw_text(canvas, ix + iw - vw2, ry + 3, v, 20, 0);
            canvas.fill_rect(ix, ry + 40, iw, 2, G_SURFACE_ALT);
        }
        self.draw_button(canvas, ix, card_y + 232, 200, 52, "重新检测本页", 20, false);
        self.ui_font.draw_text(canvas, ix + 216, card_y + 246, "奇偶页各自计算 · 全书重置见「更多」", 17, G_MUTED);
    }

    fn render_pdf_display_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        let cw = (w_all - 18) / 2;
        // 对比度 + 纸面亮度滑块
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, ct, cw, 176, G_BORDER, 2.0);
        }
        let draw_slider = |app: &mut App, canvas: &mut Canvas, cx: i32, title: &str, val: &str, frac: f32, ticks: [&str; 3]| {
            app.ui_font.draw_text(canvas, cx + 22, ct + 20, title, 22, 0);
            let vw = app.ui_text_width(val, 28) as i32;
            app.ui_font.draw_text(canvas, cx + cw - 22 - vw, ct + 16, val, 28, 0);
            let tx = cx + 22; let tw = cw - 44; let ty = ct + 108;
            canvas.fill_round_rect(tx, ty, tw, 12, 6, G_SUNK);
            let fw = (tw as f32 * frac).round() as i32;
            if fw > 0 { canvas.fill_round_rect(tx, ty, fw, 12, 6, 0); }
            let kx = tx + fw - 14;
            canvas.fill_round_rect(kx, ty - 8, 28, 28, 14, 255);
            canvas.stroke_round_rect(kx, ty - 8, 28, 28, 14, 3.0, 0);
            for (i, t) in ticks.iter().enumerate() {
                let tw2 = app.ui_text_width(t, 16) as i32;
                let x_t = if i == 0 { tx } else if i == 2 { tx + tw - tw2 } else { tx + (tw - tw2) / 2 };
                app.ui_font.draw_text(canvas, x_t, ct + 132, t, 16, G_MUTED);
            }
        };
        let cfrac = ((cfg.contrast - 0.8) / 0.8).clamp(0.0, 1.0);
        draw_slider(self, canvas, x0, "对比度", &format!("{:.2}", cfg.contrast), cfrac, ["柔和 0.8", "标准 1.0", "强烈 1.6"]);
        let bfrac = ((cfg.brightness + 20) as f32 / 40.0).clamp(0.0, 1.0);
        draw_slider(self, canvas, x0 + cw + 18, "纸面亮度", &format!("{:+}", cfg.brightness), bfrac, ["更暗 −20", "0", "更亮 +20"]);
        // 文字加深
        let dk_y = ct + 194;
        draw_ui_card(canvas, x0, dk_y, w_all, 132, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, x0 + 22, dk_y + 16, "文字加深", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 22, dk_y + 46, "浅淡扫描件可增强笔画墨度，避免发灰", 17, G_MUTED);
        self.pdf_seg_row(canvas, x0 + 22, dk_y + 72, w_all - 44, &["关闭", "标准", "加强"], cfg.text_darken.min(2) as usize, 21);
        // 四个开关卡片
        let q_y = ct + 344;
        let q_w = (w_all - 16) / 2;
        let q_h = 92;
        let items: [(&str, &str, bool); 4] = [
            ("夜间反色", "黑底白字，保护暗光阅读", cfg.night_invert),
            ("去底灰", "压掉扫描底纹，纸面更干净", cfg.bg_remove),
            ("边缘锐化", "补强细笔画与小字轮廓", cfg.edge_sharpen),
            ("二值化", "纯黑白输出，适合文字扫描页", cfg.binarize),
        ];
        for (i, (name, desc, on)) in items.iter().enumerate() {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let qx = x0 + col * (q_w + 16);
            let qy = q_y + row * (q_h + 14);
            draw_ui_card(canvas, qx, qy, q_w, q_h, if *on { G_INK2 } else { G_BORDER }, 2.0);
            self.ui_font.draw_text(canvas, qx + 20, qy + 14, name, 22, 0);
            self.ui_font.draw_text(canvas, qx + 20, qy + 46, desc, 16, G_MUTED);
            self.pdf_switch(canvas, qx + q_w - 20 - 68, qy + (q_h - 38) / 2, *on);
        }
        let hint = "画面参数仅作用于 PDF 页面灰度位图，不改动源文件；切换页面后自动生效";
        let hw = self.ui_text_width(hint, 17) as i32;
        self.ui_font.draw_text(canvas, px + (PP_W - hw) / 2, ct + 562, hint, 17, G_MUTED);
    }

    fn render_pdf_read_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        // 邻页预渲染
        draw_ui_card(canvas, x0, ct, w_all, 170, G_BORDER, 2.0);
        self.ui_font.draw_text(canvas, x0 + 24, ct + 20, "邻页预渲染", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 24, ct + 50, "翻页前在后台提前渲染相邻页并写入缓存，翻页无需等待", 17, G_MUTED);
        self.pdf_switch(canvas, x0 + w_all - 24 - 68, ct + 22, cfg.prefetch_enabled);
        let pref_sel = match cfg.prefetch_pages { 1 => 0, 5 => 2, _ => 1 };
        self.pdf_seg_row(canvas, x0 + 24, ct + 92, w_all - 48, &["前后 1 页", "前后 3 页", "前后 5 页"], pref_sel, 21);
        // 翻页动效 + 横屏方向
        let row_y = ct + 188;
        let cw = (w_all - 18) / 2;
        for i in 0..2 { draw_ui_card(canvas, x0 + i as i32 * (cw + 18), row_y, cw, 142, G_BORDER, 2.0); }
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 16, "翻页动效", 22, 0);
        self.ui_font.draw_text(canvas, x0 + 20, row_y + 46, "电子墨水屏建议轻扫或无动画", 17, G_MUTED);
        self.pdf_seg_row(canvas, x0 + 20, row_y + 76, cw - 40, &["无", "轻扫", "滑动"], cfg.page_anim.min(2) as usize, 21);
        let cx2 = x0 + cw + 18;
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 16, "横屏方向", 22, 0);
        self.ui_font.draw_text(canvas, cx2 + 20, row_y + 46, "横屏时页面旋转方向", 17, G_MUTED);
        self.pdf_seg_row(canvas, cx2 + 20, row_y + 76, cw - 40, &["左横", "右横"], cfg.landscape_dir.min(1) as usize, 21);
        // 四个开关
        let q_y = ct + 348;
        let q_w = (w_all - 16) / 2;
        let q_h = 92;
        let items: [(&str, &str, bool); 4] = [
            ("页码浮层", "翻页时短暂显示当前页码", cfg.page_overlay),
            ("点击两侧翻页", "左侧上一页，右侧下一页", cfg.tap_sides),
            ("上下键翻页", "横屏时使用上下键翻页", cfg.updown_turn),
            ("隐藏工具栏", "进入正文后自动收起阅读工具栏", cfg.hide_toolbar),
        ];
        for (i, (name, desc, on)) in items.iter().enumerate() {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let qx = x0 + col * (q_w + 16);
            let qy = q_y + row * (q_h + 14);
            draw_ui_card(canvas, qx, qy, q_w, q_h, if *on { G_INK2 } else { G_BORDER }, 2.0);
            self.ui_font.draw_text(canvas, qx + 20, qy + 14, name, 22, 0);
            self.ui_font.draw_text(canvas, qx + 20, qy + 46, desc, 16, G_MUTED);
            self.pdf_switch(canvas, qx + q_w - 20 - 68, qy + (q_h - 38) / 2, *on);
        }
        let hint = "预渲染会占用少量内存与缓存空间，可在「更多」中清理缓存";
        let hw = self.ui_text_width(hint, 17) as i32;
        self.ui_font.draw_text(canvas, px + (PP_W - hw) / 2, ct + 562, hint, 17, G_MUTED);
    }

    fn render_pdf_theme_tab(&mut self, canvas: &mut Canvas, themes: &[PdfTheme], ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        let label = format!("我的主题 · {} 个 · 点卡片一键切换", themes.len());
        self.ui_font.draw_text(canvas, x0, ct, &label, 19, G_MUTED);
        let grid_y = ct + 30;
        let cw = (w_all - 18) / 2;
        let ch = 186;
        for slot in 0..4usize {
            let col = (slot % 2) as i32;
            let row = (slot / 2) as i32;
            let bx = x0 + col * (cw + 18);
            let by = grid_y + row * (ch + 18);
            if let Some(t) = themes.get(slot) {
                let cur = t.settings == self.pdf_cfg;
                draw_ui_card(canvas, bx, by, cw, ch, if cur { 0 } else { G_BORDER }, if cur { 3.0 } else { 2.0 });
                let name = if t.name.trim().is_empty() { "未命名主题".to_string() } else { t.name.clone() };
                let fit_name = self.ui_fit_text(&name, 25, cw - 140);
                self.ui_font.draw_text(canvas, bx + 20, by + 16, &fit_name, 25, 0);
                if cur {
                    canvas.fill_round_rect(bx + cw - 92, by + 14, 72, 32, 16, 0);
                    self.draw_centered_text(canvas, bx + cw - 92, by + 14, 72, 32, "当前", 16, 255);
                }
                let summary = Self::pdf_theme_summary(&t.settings);
                let s1 = self.ui_fit_text(&summary, 17, cw - 40);
                self.ui_font.draw_text(canvas, bx + 20, by + 62, &s1, 17, G_MUTED);
                let tags = format!("{}° · {} · {}", t.settings.rotation, if t.settings.crop_enabled { "自动裁边" } else { "不裁边" }, if t.settings.full_refresh { "每次全刷" } else { "局部刷新" });
                let fit_tags = self.ui_fit_text(&tags, 16, cw - 40);
                self.ui_font.draw_text(canvas, bx + 20, by + 94, &fit_tags, 16, G_MUTED);
                self.draw_button(canvas, bx + cw - 20 - 96, by + ch - 58, 96, 42, "删除", 18, false);
                self.ui_font.draw_text(canvas, bx + 20, by + ch - 42, "点卡片应用整套设置", 15, G_MUTED);
            } else {
                // 空槽位：点击保存当前设置
                canvas.fill_round_rect(bx, by, cw, ch, 16, G_SURFACE_ALT);
                canvas.stroke_round_rect(bx, by, cw, ch, 16, 2.0, G_BORDER_SOFT);
                let txt = "＋ 保存当前设置为主题";
                let tw = self.ui_text_width(txt, 23) as i32;
                self.ui_font.draw_text(canvas, bx + (cw - tw) / 2, by + ch / 2 - 14, txt, 23, G_MUTED);
            }
        }
        let save_y = grid_y + ch * 2 + 18 + 16;
        canvas.fill_round_rect(x0, save_y, w_all, 62, 16, 255);
        canvas.stroke_round_rect(x0, save_y, w_all, 62, 16, 2.0, G_INK2);
        let st = "＋ 保存当前设置为主题";
        let stw = self.ui_text_width(st, 23) as i32;
        self.ui_font.draw_text(canvas, x0 + (w_all - stw) / 2, save_y + 17, st, 23, G_INK);
        let hint = "点主题卡片一键应用整套设置 · 修改后可再次保存覆盖 · 删除仅移除主题，不影响当前排版";
        let hw = self.ui_text_width(hint, 17) as i32;
        self.ui_font.draw_text(canvas, px + (PP_W - hw) / 2, save_y + 80, hint, 17, G_MUTED);
    }

    pub(super) fn tap_pdf_layout_panel(&mut self, x: i32, y: i32) {
        let px = pp_x(); let py = pp_y();
        if x < px || x >= px + PP_W || y < py || y >= py + PP_H {
            self.layout_panel = false;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        // 底部按钮
        let fy = pp_foot_y();
        if in_rect(x, y, px + PP_W - PP_PAD - 180, fy + 17, 180, 64) {
            self.layout_panel = false;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        if in_rect(x, y, px + PP_W - PP_PAD - 180 - 16 - 150, fy + 17, 150, 64) {
            self.layout_panel = false;
            self.font_picker = false;
            self.flash = true;
            return;
        }
        // 恢复默认
        if in_rect(x, y, px + PP_W - PP_PAD - 150, py + 22, 150, 54) {
            self.reset_pdf_layout_defaults();
            return;
        }
        // 页签
        let ty = py + PP_TAB_Y_OFF;
        if in_rect(x, y, px + PP_PAD, ty, PP_CONTENT_W, PP_TAB_H) {
            for i in 0..5usize {
                let tx = px + PP_PAD + i as i32 * (PP_TAB_W + 12);
                if in_rect(x, y, tx, ty, PP_TAB_W, PP_TAB_H) {
                    self.layout_tab = i as u8;
                    self.flash = false;
                    return;
                }
            }
        }
        let ct = pp_ct();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        match self.layout_tab.min(4) {
            0 => self.tap_pdf_page_tab(x, y, ct, x0, w_all),
            1 => self.tap_pdf_crop_tab(x, y, ct, x0, w_all),
            2 => self.tap_pdf_display_tab(x, y, ct, x0, w_all),
            3 => self.tap_pdf_read_tab(x, y, ct, x0, w_all),
            _ => self.tap_pdf_theme_tab(x, y, ct, x0, w_all),
        }
    }

    fn tap_pdf_page_tab(&mut self, x: i32, y: i32, ct: i32, x0: i32, w_all: i32) {
        // 适配方式
        let opt_y = ct + 30;
        let ow = (w_all - 32) / 3;
        if y >= opt_y && y < opt_y + 116 {
            for i in 0..3usize {
                if in_rect(x, y, x0 + i as i32 * (ow + 16), opt_y, ow, 116) {
                    if self.pdf_cfg.fit_mode != i as u8 {
                        self.pdf_cfg.fit_mode = i as u8;
                        self.save_pdf_cfg();
                        self.reader_body_cache = None;
                        self.flash = true;
                    }
                    return;
                }
            }
        }
        let cw = (w_all - 18) / 2;
        // 旋转
        let row_y = ct + 166;
        if y >= row_y + 76 && y < row_y + 128 {
            for i in 0..4i32 {
                let bw = (cw - 40 - 30) / 4;
                let bx = x0 + 20 + i * (bw + 10);
                if x >= bx && x < bx + bw {
                    self.pdf_cfg.rotation = (i * 90) as u16;
                    self.pdf_render_changed(false);
                    return;
                }
            }
            let cx2 = x0 + cw + 18;
            let bw = (cw - 40 - 10) / 2;
            for i in 0..2i32 {
                let bx = cx2 + 20 + i * (bw + 10);
                if x >= bx && x < bx + bw {
                    self.pdf_cfg.landscape_spread = i == 1;
                    self.save_pdf_cfg();
                    self.flash = true;
                    return;
                }
            }
        }
        // 翻页方向 / 刷新
        let row2_y = ct + 326;
        if y >= row2_y + 76 && y < row2_y + 128 {
            let bw = (cw - 40 - 10) / 2;
            if x >= x0 + 20 && x < x0 + 20 + bw { self.pdf_cfg.turn_reverse = false; self.save_pdf_cfg(); self.flash = true; return; }
            if x >= x0 + 20 + bw + 10 && x < x0 + 20 + 2 * bw + 10 { self.pdf_cfg.turn_reverse = true; self.save_pdf_cfg(); self.flash = true; return; }
            let cx2 = x0 + cw + 18;
            if x >= cx2 + 20 && x < cx2 + 20 + bw { self.pdf_cfg.full_refresh = false; self.save_pdf_cfg(); self.flash = true; return; }
            if x >= cx2 + 20 + bw + 10 && x < cx2 + 20 + 2 * bw + 10 { self.pdf_cfg.full_refresh = true; self.save_pdf_cfg(); self.flash = true; return; }
        }
        // 重渲染当前页
        let info_y = ct + 486;
        if in_rect(x, y, x0 + w_all - 20 - 180, info_y + 14, 180, 56) {
            self.pdf_kick_render(false);
            self.message = "正在重渲染当前页…".to_string();
            return;
        }
    }

    fn tap_pdf_crop_tab(&mut self, x: i32, y: i32, ct: i32, x0: i32, w_all: i32) {
        // 自动裁白边开关
        if in_rect(x, y, x0, ct, w_all, 126) {
            self.pdf_cfg.crop_enabled = !self.pdf_cfg.crop_enabled;
            self.pdf_render_changed(false);
            return;
        }
        let cw = (w_all - 18) / 2;
        let row_y = ct + 144;
        if y >= row_y + 84 && y < row_y + 136 {
            // 检测强度
            let bw = (cw - 40 - 20) / 3;
            for i in 0..3i32 {
                let bx = x0 + 20 + i * (bw + 10);
                if x >= bx && x < bx + bw {
                    if self.pdf_cfg.crop_strength != i as u8 {
                        self.pdf_cfg.crop_strength = i as u8;
                        self.pdf_render_changed(true);
                    }
                    return;
                }
            }
            // 保留边距
            let cx2 = x0 + cw + 18;
            if in_rect(x, y, cx2 + 20, row_y + 84, 58, 52) {
                self.pdf_cfg.crop_margin = self.pdf_cfg.crop_margin.saturating_sub(1).min(16);
                self.pdf_render_changed(true);
                return;
            }
            let vx = cx2 + 20 + 58 + 12;
            let vw = cw - 40 - 58 * 2 - 24;
            if in_rect(x, y, vx + vw + 12, row_y + 84, 58, 52) {
                self.pdf_cfg.crop_margin = (self.pdf_cfg.crop_margin + 1).min(16);
                self.pdf_render_changed(true);
                return;
            }
        }
        // 重新检测本页
        let card_y = ct + 310;
        let ix = x0 + 316;
        if in_rect(x, y, ix, card_y + 232, 200, 52) {
            let (hash, _bw, _bh, _) = self.pdf_current_page_info();
            if !hash.is_empty() {
                self.store.reset_pdf_crop_for_hash(self.book_id_str(), &hash);
                let path = self.store.image_path(self.book_id_str(), &hash);
                let _ = std::fs::remove_file(path);
                self.chapter_images.clear();
                self.scaled_images.clear();
                self.chapter_image_lru.clear();
                self.scaled_image_lru.clear();
                self.reader_body_cache = None;
                self.pdf_kick_render(false);
                self.message = "已重置本页裁剪，正在重新检测…".to_string();
            }
            return;
        }
    }

    fn tap_pdf_display_tab(&mut self, x: i32, y: i32, ct: i32, x0: i32, w_all: i32) {
        let cw = (w_all - 18) / 2;
        // 滑块
        if y >= ct + 60 && y < ct + 150 {
            let tx = x0 + 22; let tw = cw - 44;
            if x >= tx - 20 && x <= tx + tw + 20 {
                let frac = ((x - tx) as f32 / tw as f32).clamp(0.0, 1.0);
                let v = (0.8 + frac * 0.8) * 20.0;
                self.pdf_cfg.contrast = (v.round() / 20.0).clamp(0.8, 1.6);
                self.pdf_render_changed(false);
                return;
            }
            let cx2 = x0 + cw + 18;
            let tx2 = cx2 + 22;
            if x >= tx2 - 20 && x <= tx2 + tw + 20 {
                let frac = ((x - tx2) as f32 / tw as f32).clamp(0.0, 1.0);
                self.pdf_cfg.brightness = ((frac * 40.0).round() as i32 - 20).clamp(-20, 20);
                self.pdf_render_changed(false);
                return;
            }
        }
        // 文字加深
        let dk_y = ct + 194;
        if y >= dk_y + 72 && y < dk_y + 124 {
            let bw = (w_all - 44 - 20) / 3;
            for i in 0..3i32 {
                let bx = x0 + 22 + i * (bw + 10);
                if x >= bx && x < bx + bw {
                    if self.pdf_cfg.text_darken != i as u8 {
                        self.pdf_cfg.text_darken = i as u8;
                        self.pdf_render_changed(false);
                    }
                    return;
                }
            }
        }
        // 四个开关
        let q_y = ct + 344;
        let q_w = (w_all - 16) / 2;
        let q_h = 92;
        for i in 0..4usize {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let qx = x0 + col * (q_w + 16);
            let qy = q_y + row * (q_h + 14);
            if in_rect(x, y, qx, qy, q_w, q_h) {
                match i {
                    0 => self.pdf_cfg.night_invert = !self.pdf_cfg.night_invert,
                    1 => self.pdf_cfg.bg_remove = !self.pdf_cfg.bg_remove,
                    2 => self.pdf_cfg.edge_sharpen = !self.pdf_cfg.edge_sharpen,
                    _ => self.pdf_cfg.binarize = !self.pdf_cfg.binarize,
                }
                self.pdf_render_changed(false);
                return;
            }
        }
    }

    fn tap_pdf_read_tab(&mut self, x: i32, y: i32, ct: i32, x0: i32, w_all: i32) {
        // 预渲染范围（先判，避免被卡片开关热区拦截）
        if y >= ct + 92 && y < ct + 144 {
            let bw = (w_all - 48 - 20) / 3;
            for (i, v) in [1u8, 3, 5].iter().enumerate() {
                let bx = x0 + 24 + i as i32 * (bw + 10);
                if x >= bx && x < bx + bw {
                    self.pdf_cfg.prefetch_pages = *v;
                    self.save_pdf_cfg();
                    self.flash = false;
                    return;
                }
            }
        }
        // 邻页预渲染开关
        if in_rect(x, y, x0, ct, w_all, 170) {
            self.pdf_cfg.prefetch_enabled = !self.pdf_cfg.prefetch_enabled;
            self.save_pdf_cfg();
            self.flash = false;
            return;
        }
        let cw = (w_all - 18) / 2;
        let row_y = ct + 188;
        if y >= row_y + 76 && y < row_y + 128 {
            // 翻页动效
            let bw = (cw - 40 - 20) / 3;
            for i in 0..3i32 {
                let bx = x0 + 20 + i * (bw + 10);
                if x >= bx && x < bx + bw {
                    self.pdf_cfg.page_anim = i as u8;
                    self.save_pdf_cfg();
                    self.flash = false;
                    return;
                }
            }
            // 横屏方向
            let cx2 = x0 + cw + 18;
            let bw2 = (cw - 40 - 10) / 2;
            for i in 0..2i32 {
                let bx = cx2 + 20 + i * (bw2 + 10);
                if x >= bx && x < bx + bw2 {
                    self.pdf_cfg.landscape_dir = i as u8;
                    self.save_pdf_cfg();
                    self.flash = false;
                    return;
                }
            }
        }
        let q_y = ct + 348;
        let q_w = (w_all - 16) / 2;
        let q_h = 92;
        for i in 0..4usize {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let qx = x0 + col * (q_w + 16);
            let qy = q_y + row * (q_h + 14);
            if in_rect(x, y, qx, qy, q_w, q_h) {
                match i {
                    0 => self.pdf_cfg.page_overlay = !self.pdf_cfg.page_overlay,
                    1 => self.pdf_cfg.tap_sides = !self.pdf_cfg.tap_sides,
                    2 => self.pdf_cfg.updown_turn = !self.pdf_cfg.updown_turn,
                    _ => self.pdf_cfg.hide_toolbar = !self.pdf_cfg.hide_toolbar,
                }
                self.save_pdf_cfg();
                self.flash = false;
                return;
            }
        }
    }

    fn tap_pdf_theme_tab(&mut self, x: i32, y: i32, ct: i32, x0: i32, w_all: i32) {
        let grid_y = ct + 30;
        let cw = (w_all - 18) / 2;
        let ch = 186;
        // 已有主题卡片：删除按钮 / 点卡片应用
        let n = self.pdf_themes.len();
        for slot in 0..n.min(4) {
            let col = (slot % 2) as i32;
            let row = (slot / 2) as i32;
            let bx = x0 + col * (cw + 18);
            let by = grid_y + row * (ch + 18);
            if in_rect(x, y, bx + cw - 20 - 96, by + ch - 58, 96, 42) {
                self.pdf_themes.remove(slot);
                self.save_pdf_cfg();
                self.message = "已删除主题".to_string();
                self.flash = true;
                return;
            }
            if in_rect(x, y, bx, by, cw, ch) {
                let s = self.pdf_themes[slot].settings.clone();
                let name = self.pdf_themes[slot].name.clone();
                self.pdf_cfg = s;
                self.pdf_render_changed(true);
                self.message = format!("已应用主题：{}", name);
                return;
            }
        }
        // 空槽位保存
        if n < 4 {
            for slot in n..4usize {
                let col = (slot % 2) as i32;
                let row = (slot / 2) as i32;
                let bx = x0 + col * (cw + 18);
                let by = grid_y + row * (ch + 18);
                if in_rect(x, y, bx, by, cw, ch) {
                    self.save_current_theme();
                    return;
                }
            }
        }
        // 底部保存按钮
        let save_y = grid_y + ch * 2 + 18 + 16;
        if in_rect(x, y, x0, save_y, w_all, 62) {
            self.save_current_theme();
        }
    }

    fn save_current_theme(&mut self) {
        if self.pdf_themes.len() >= 4 {
            self.message = "最多保存 4 个主题，请先删除一个".to_string();
            self.flash = true;
            return;
        }
        let mut n = self.pdf_themes.len() + 1;
        loop {
            let name = format!("主题 {}", n);
            if !self.pdf_themes.iter().any(|t| t.name == name) { break; }
            n += 1;
        }
        let name = format!("主题 {}", n);
        self.pdf_themes.push(PdfTheme { name: name.clone(), settings: self.pdf_cfg.clone() });
        self.save_pdf_cfg();
        self.message = format!("已保存主题：{}", name);
        self.flash = true;
    }
}
