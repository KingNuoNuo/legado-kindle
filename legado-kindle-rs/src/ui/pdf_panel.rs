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
            .map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf") && !self.pdf_cfg.reflow)
            .unwrap_or(false)
    }

    /// 当前视口下 PDF 页位图的显示位置与缩放：(px, py, dw, dh, 源图宽, 源图高)，与 draw_pdf_page_clipped 保持一致。
    pub(crate) fn pdf_page_display_rect(&self, book_id: &str, marker: &(String, usize, usize), vx: i32, vy: i32, vw: i32, vh: i32) -> (i32, i32, i32, i32, usize, usize) {
        let (hash, marker_w, marker_h) = marker;
        let (src_w, src_h) = self.store.image_dimensions(book_id, hash).unwrap_or((*marker_w, *marker_h));
        let iw = src_w.max(1) as f32;
        let ih = src_h.max(1) as f32;
        let (dw, dh) = Self::pdf_fit_dims(iw, ih, vw, vh, self.pdf_cfg.fit_mode);
        let (min_x, max_x) = if dw > vw { (vw - dw, 0) } else { (0, 0) };
        let (min_y, max_y) = if dh > vh { (vh - dh, 0) } else { (0, 0) };
        let base_x = if dw <= vw { vx + (vw - dw) / 2 } else { vx };
        let base_y = if dh <= vh { vy + (vh - dh) / 2 } else { vy };
        let px = base_x + self.pdf_pan_x.clamp(min_x, max_x);
        let py = base_y + self.pdf_pan_y.clamp(min_y, max_y);
        (px, py, dw, dh, src_w.max(1), src_h.max(1))
    }

    /// 旧缓存缺少 PDF 文本层侧栏时强制后台重渲染（抹白文字并写侧栏）。
    pub(crate) fn pdf_request_text_rerender(&mut self, book_id: &str, hash: &str, dw: i32, dh: i32, iw: usize, ih: usize) {
        self.maybe_request_pdf_rerender(book_id, hash, dw, dh, iw.max(1) as f32, ih.max(1) as f32, true);
    }

    /// 位图绘制完成后叠加该页文本层；侧栏缺失时触发一次强制重渲染补齐。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pdf_attach_text_layer(&mut self, canvas: &mut Canvas, book_id: &str, chapter: usize, page: usize,
        marker: &(String, usize, usize), px: i32, py: i32, dw: i32, dh: i32, iw: usize, ih: usize,
        build_layer: bool) {
        let hash = &marker.0;
        if let Some(runs) = self.store.load_pdf_text_runs(book_id, hash) {
            if runs.is_empty() {
                if build_layer { self.doc_text_layer = None; }
                return;
            }
            let sx = dw as f32 / iw.max(1) as f32;
            let sy = dh as f32 / ih.max(1) as f32;
            // 位图经夜间反色与深色模式两次翻转后，背景为深色时文字取白色
            let dark_bg = self.config.dark_mode != self.pdf_cfg.night_invert;
            let color = if dark_bg { vec![255, 255, 255, 255] } else { vec![0, 0, 0, 255] };
            self.draw_pdf_text_overlay(canvas, book_id, chapter, page, &runs, px as f32, py as f32, sx, sy, color, build_layer);
        } else {
            if build_layer {
                self.doc_text_layer = None;
                let tw = (dw as f32 * canvas.scale).round() as i32;
                let th = (dh as f32 * canvas.scale).round() as i32;
                self.pdf_request_text_rerender(book_id, hash, tw, th, iw, ih);
            }
        }
    }

    /// PDF 页面适配尺寸：0 适合屏幕 1 适合宽度 2 原始尺寸。
    pub(crate) fn pdf_fit_dims(iw: f32, ih: f32, vw: i32, vh: i32, fit_mode: u8) -> (i32, i32) {
        let iw = iw.max(1.0);
        let ih = ih.max(1.0);
        let vw = vw.max(1);
        let vh = vh.max(1);
        match fit_mode {
            1 => {
                let dw = vw;
                let dh = (ih * (vw as f32 / iw)).round().max(1.0) as i32;
                (dw, dh)
            }
            2 => (iw.round().max(1.0) as i32, ih.round().max(1.0) as i32),
            _ => {
                let scale = (vw as f32 / iw).min(vh as f32 / ih);
                ((iw * scale).round().max(1.0) as i32, (ih * scale).round().max(1.0) as i32)
            }
        }
    }

    /// 横屏双页并排是否生效：PDF + 横屏 + 打开双页设置。
    /// 以阅读配置的屏幕方向为准，避免章节加载时上一屏方向尚未刷新导致漏取相邻页。
    pub(crate) fn pdf_spread_active(&self) -> bool {
        self.reader_book_is_pdf() && self.config.screen_orientation.min(2) != 0 && self.pdf_cfg.landscape_spread
    }

    /// 当前跨页是否确实有两页（末页单页时按单页显示）。
    pub(crate) fn pdf_spread_pair_exists(&self) -> bool {
        if !self.pdf_spread_active() { return false; }
        let Some(r) = self.reader.as_ref() else { return false };
        (r.chapter & !1) + 1 < r.chapters.len()
    }

    pub(crate) fn reset_pdf_pan(&mut self) {
        self.pdf_pan_x = 0;
        self.pdf_pan_y = 0;
        self.pdf_pan_drag = None;
    }

    /// 读取指定页（章节）的整页图片标记，横屏并排时用于取相邻页。
    pub(crate) fn pdf_chapter_marker(&mut self, book_id: &str, idx: usize) -> Option<(String, usize, usize)> {
        if let Some(r) = self.reader.as_ref() {
            if r.book_id == book_id && r.chapter == idx {
                if let Some(p) = r.pages.get(r.page) {
                    let mut it = p.lines.iter().filter(|l| !l.trim().is_empty());
                    if let (Some(line), None) = (it.next(), it.next()) {
                        if let Some(m) = image::parse_marker(line) {
                            return Some((m.hash.to_string(), m.w, m.h));
                        }
                    }
                }
            }
        }
        if let Some((bid, cidx, hash, w, h)) = self.pdf_aux_marker.as_ref() {
            if bid == book_id && *cidx == idx {
                return Some((hash.clone(), *w, *h));
            }
        }
        let text = self.store.load_chapter_text(book_id, idx)?;
        let mut marker = None;
        for line in text.lines() {
            if let Some(m) = image::parse_marker(line) {
                marker = Some((m.hash.to_string(), m.w, m.h));
                break;
            }
        }
        if let Some((ref hash, w, h)) = marker {
            self.pdf_aux_marker = Some((book_id.to_string(), idx, hash.clone(), w, h));
        }
        marker
    }

    /// 当前页在适合宽度/原始尺寸下可平移范围：(min_x, max_x, min_y, max_y)。
    pub(crate) fn pdf_pan_bounds(&self) -> Option<(i32, i32, i32, i32)> {
        if !self.reader_book_is_pdf() || self.pdf_cfg.fit_mode == 0 { return None; }
        let r = self.reader.as_ref()?;
        let page = r.pages.get(r.page)?;
        let marker = page.lines.iter().find_map(|l| image::parse_marker(l))?;
        let (h, mw, mh) = (marker.hash.to_string(), marker.w, marker.h);
        let (src_w, src_h) = self.store.image_dimensions(&r.book_id, &h).unwrap_or((mw, mh));
        let vw = if self.pdf_spread_pair_exists() { (sw() / 2).max(1) } else { sw() };
        let vh = sh();
        let (dw, dh) = Self::pdf_fit_dims(src_w.max(1) as f32, src_h.max(1) as f32, vw, vh, self.pdf_cfg.fit_mode);
        let (min_x, max_x) = if dw > vw { (vw - dw, 0) } else { (0, 0) };
        let (min_y, max_y) = if dh > vh { (vh - dh, 0) } else { (0, 0) };
        Some((min_x, max_x, min_y, max_y))
    }

    /// 是否允许在阅读页拖动平移 PDF 页面。
    pub(crate) fn pdf_pan_eligible(&self) -> bool {
        if self.screen != Screen::Reader || !self.reader_book_is_pdf() || self.pdf_cfg.fit_mode == 0 { return false; }
        if self.layout_panel || self.bright_toolbar || self.sel.is_some() || self.note_editor.is_some()
            || self.note_detail.is_some() || self.dict_panel.is_some() { return false; }
        if self.reader.as_ref().map(|r| r.menu).unwrap_or(false) { return false; }
        if self.auto_turn_panel || self.auto_reminder_open() { return false; }
        true
    }

    /// 当前章节用于图片提取的文本：横屏双页并排时一并包含相邻页标记。
    pub(crate) fn reader_spread_text(&self, book_id: &str, chapter: usize, text: &str) -> String {
        if !self.pdf_spread_active() {
            return text.to_string();
        }
        let mut out = text.to_string();
        let Some(r) = self.reader.as_ref() else { return out };
        let anchor = chapter & !1;
        for idx in [anchor, anchor + 1] {
            if idx == chapter || idx >= r.chapters.len() { continue; }
            if let Some(t) = self.store.load_chapter_text(book_id, idx) {
                out.push('\n');
                out.push_str(&t);
            }
        }
        out
    }

    /// 重新按当前章节（含横屏相邻页）补提取缺失图片。
    pub(crate) fn pdf_reload_current_images(&mut self) {
        let Some(r) = self.reader.as_ref() else { return };
        let book_id = r.book_id.clone();
        let chapter = r.chapter;
        let text = r.chapters.get(chapter).map(|c| c.text.clone()).filter(|t| !t.trim().is_empty())
            .or_else(|| self.store.load_chapter_text(&book_id, chapter))
            .unwrap_or_default();
        let combined = self.reader_spread_text(&book_id, chapter, &text);
        self.ensure_chapter_images(&book_id, &combined);
    }

    pub(crate) fn pdf_render_options(&self) -> PdfRenderOptions {
        let c = &self.pdf_cfg;
        // 目标视口物理像素：按屏幕实际像素渲染，避免先按规格尺寸渲染再缩放导致笔画发虚
        let scale = if self.device_scale > 0.01 { self.device_scale } else { 1.0 };
        let mut vw = sw() as f32;
        let vh = sh() as f32;
        if self.pdf_spread_active() { vw = (vw * 0.5).max(1.0); }
        let pw = (vw * scale).round().max(16.0) as u32;
        let ph = (vh * scale).round().max(16.0) as u32;
        let max_side = legado_ipc::image::PDF_RENDER_MAX_SIDE;
        let (view_w, view_h) = match c.fit_mode {
            0 => (pw.min(max_side), ph.min(max_side)),
            1 => (pw.min(max_side), max_side),
            _ => (0, 0),
        };
        PdfRenderOptions {
            view_w,
            view_h,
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
            vector_text: c.vector_text,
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
        let text = r.chapters.get(chapter).map(|c| c.text.clone())
            .filter(|t| !t.trim().is_empty())
            .or_else(|| self.store.load_chapter_text(&book_id, chapter))
            .unwrap_or_default();
        if reset_crop { self.store.reset_pdf_crop_specs(&book_id); }
        self.store.clear_book_image_cache(&book_id);
        self.chapter_images.clear();
        self.scaled_images.clear();
        self.chapter_image_lru.clear();
        self.scaled_image_lru.clear();
        self.reader_body_cache = None;
        self.reset_pdf_pan();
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
        format!("{} · {}", fit, crop)
    }

    fn pdf_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        canvas.fill_round_rect(x, y, 68, 38, 19, if on { 0 } else { 255 });
        canvas.stroke_round_rect(x, y, 68, 38, 19, 2.0, if on { 0 } else { G_INK2 });
        let kx = if on { x + 34 } else { x + 4 };
        canvas.fill_round_rect(kx, y + 4, 26, 26, 13, if on { 255 } else { G_INK2 });
    }

    fn pdf_seg_row(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, labels: &[&str], active: usize, _font: u32) {
        let n = labels.len() as i32;
        if n <= 0 { return; }
        let gap = 10;
        let bw = (w - gap * (n - 1)) / n;
        for (i, lab) in labels.iter().enumerate() {
            let bx = x + i as i32 * (bw + gap);
            let on = i == active;
            if on {
                canvas.fill_rect(bx, y, bw, 52, 0);
            } else {
                canvas.fill_rect(bx, y, bw, 52, G_SURFACE_ALT);
                canvas.frame_rect(bx, y, bw, 52, 2, G_BORDER);
            }
            let fit = self.ui_fit_text(lab, FS_META, (bw - 16).max(40));
            self.ui_draw_text_ink_center(canvas, bx + bw / 2, y + 26, &fit, FS_META, if on { 255 } else { G_INK });
        }
    }

    /// 卡片标题：在控件上方区域按墨迹垂直居中，单行超宽自动省略。
    fn pdf_card_title(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, controls_off: i32, title: &str) {
        let fit = self.ui_fit_text(title, FS_BODY, (w - 40).max(80));
        self.ui_draw_text_ink(canvas, x + 20, y + controls_off / 2, &fit, FS_BODY, 0);
    }

    pub(super) fn render_pdf_layout_panel(&mut self, canvas: &mut Canvas) {
        let px = pp_x(); let py = pp_y();
        canvas.fill_round_rect(px + 10, py + 10, PP_W, PP_H, 22, G_SHADOW);
        canvas.fill_round_rect(px, py, PP_W, PP_H, 22, if self.config.dark_mode { 32 } else { 255 });
        canvas.stroke_round_rect(px, py, PP_W, PP_H, 22, 3.0, 0);
        // 标题、页码与按钮共用中线，页码起点按标题实际墨迹宽度避让
        let head_cy = py + 49;
        let title = "PDF 排版";
        let title_w = self.ui_ink_width(title, FS_TITLE);
        let restore_x = px + PP_W - PP_PAD - 150;
        let page_no = self.reader.as_ref().map(|r| r.chapter + 1).unwrap_or(0);
        let total = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
        let sub = format!("第 {} / {} 页", page_no, total);
        let sub_x = (px + PP_PAD + title_w + 20).min(restore_x - 80);
        self.ui_draw_text_ink(canvas, px + PP_PAD, head_cy, title, FS_TITLE, 0);
        let sub_fit = self.ui_fit_text(&sub, FS_META, (restore_x - 16 - sub_x).max(80));
        self.ui_draw_text_ink(canvas, sub_x, head_cy, &sub_fit, FS_META, G_MUTED);
        self.draw_button(canvas, restore_x, py + 22, 150, 54, "恢复默认", FS_META, false);
        // 5 个页签
        let tab = self.layout_tab.min(4);
        let ty = py + PP_TAB_Y_OFF;
        for (i, name) in PP_TABS.iter().enumerate() {
            let tx = px + PP_PAD + i as i32 * (PP_TAB_W + 12);
            self.draw_button(canvas, tx, ty, PP_TAB_W, PP_TAB_H, name, FS_BODY, i as u8 == tab);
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

        // 底部操作栏：只保留完成 / 取消按钮
        let fy = pp_foot_y();
        canvas.fill_rect(px + PP_PAD, fy, PP_CONTENT_W, 2, G_SUNK);
        let cancel_x = px + PP_W - PP_PAD - 180 - 16 - 150;
        self.draw_button(canvas, px + PP_W - PP_PAD - 180, fy + 17, 180, 64, "完成", FS_BODY, true);
        self.draw_button(canvas, cancel_x, fy + 17, 150, 64, "取消", FS_BODY, false);
    }

    fn render_pdf_page_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        self.ui_draw_text_ink(canvas, x0, ct + 14, "适配方式", FS_META, G_MUTED);
        let opt_y = ct + 30;
        let ow = (w_all - 32) / 3;
        let fits = ["适合屏幕", "适合宽度", "原始尺寸"];
        let pill_text = "当前";
        let pill_w = self.ui_ink_width(pill_text, FS_META) + 24;
        let pill_h = 30;
        for (i, name) in fits.iter().enumerate() {
            let ox = x0 + i as i32 * (ow + 16);
            let active = cfg.fit_mode as usize == i;
            draw_ui_card(canvas, ox, opt_y, ow, 116, if active { 0 } else { G_BORDER }, if active { 3.0 } else { 2.0 });
            canvas.fill_round_rect(ox + 18, opt_y + 32, 42, 52, 6, G_SURFACE_ALT);
            canvas.stroke_round_rect(ox + 18, opt_y + 32, 42, 52, 6, 2.0, G_INK2);
            let text_x = ox + 78;
            let max_w = (ow - 78 - 20 - if active { pill_w + 10 } else { 0 }).max(60);
            let name_fit = self.ui_fit_text(name, FS_BODY, max_w);
            self.ui_draw_text_ink(canvas, text_x, opt_y + 58, &name_fit, FS_BODY, 0);
            if active {
                let pxl = ox + ow - 14 - pill_w;
                let pyl = opt_y + 14;
                canvas.fill_round_rect(pxl, pyl, pill_w, pill_h, pill_h / 2, 0);
                self.ui_draw_text_ink_center(canvas, pxl + pill_w / 2, pyl + pill_h / 2, pill_text, FS_META, 255);
            }
        }
        // 旋转 + 横屏分栏
        let row_y = ct + 166;
        let cw = (w_all - 18) / 2;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row_y, cw, 142, G_BORDER, 2.0);
        }
        self.pdf_card_title(canvas, x0, row_y, cw, 76, "页面旋转");
        let rot_labels = ["0°", "90°", "180°", "270°"];
        let sel = match cfg.rotation % 360 { 90 => 1, 180 => 2, 270 => 3, _ => 0 };
        self.pdf_seg_row(canvas, x0 + 20, row_y + 76, cw - 40, &rot_labels, sel, FS_META);
        let cx2 = x0 + cw + 18;
        self.pdf_card_title(canvas, cx2, row_y, cw, 76, "横屏分栏");
        self.pdf_seg_row(canvas, cx2 + 20, row_y + 76, cw - 40, &["单页", "双页并排"], if cfg.landscape_spread { 1 } else { 0 }, FS_META);
        // 翻页方向 + 翻页刷新
        let row2_y = ct + 326;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row2_y, cw, 142, G_BORDER, 2.0);
        }
        self.pdf_card_title(canvas, x0, row2_y, cw, 76, "翻页方向");
        self.pdf_seg_row(canvas, x0 + 20, row2_y + 76, cw - 40, &["← 左翻下页", "右翻下页 →"], if cfg.turn_reverse { 1 } else { 0 }, FS_META);
        self.pdf_card_title(canvas, cx2, row2_y, cw, 76, "翻页刷新");
        self.pdf_seg_row(canvas, cx2 + 20, row2_y + 76, cw - 40, &["局部刷新", "每次全刷"], if cfg.full_refresh { 1 } else { 0 }, FS_META);
        // 当前页信息
        let info_y = ct + 486;
        draw_ui_card(canvas, x0, info_y, w_all, 84, G_BORDER_SOFT, 2.0);
        let (_h, bw, bh, _) = self.pdf_current_page_info();
        let dims = if bw > 0 && bh > 0 { format!("当前页 {} × {}", bw, bh) } else { "当前页未渲染".to_string() };
        let info_cy = info_y + 42;
        let btn_w = 180;
        let btn_x = x0 + w_all - 20 - btn_w;
        let screen_raw = format!("屏幕 {} × {}", sw(), sh());
        let screen_w = self.ui_ink_width(&screen_raw, FS_META);
        let pill_max = (btn_x - 16 - 16 - x0 - 20 - screen_w - 16).max(180);
        let pill_w = (self.ui_ink_width(&dims, FS_META) + 28).min(pill_max);
        let dims_fit = self.ui_fit_text(&dims, FS_META, (pill_w - 24).max(40));
        canvas.fill_round_rect(x0 + 20, info_y + 22, pill_w, 40, 20, 255);
        canvas.stroke_round_rect(x0 + 20, info_y + 22, pill_w, 40, 20, 2.0, G_BORDER);
        self.ui_draw_text_ink_center(canvas, x0 + 20 + pill_w / 2, info_cy, &dims_fit, FS_META, G_INK2);
        let screen_x = x0 + 20 + pill_w + 16;
        let screen_fit = self.ui_fit_text(&screen_raw, FS_META, (btn_x - 16 - screen_x).max(80));
        self.ui_draw_text_ink(canvas, screen_x, info_cy, &screen_fit, FS_META, G_MUTED);
        self.draw_button(canvas, btn_x, info_y + 14, btn_w, 56, "重渲染当前页", FS_META, false);
    }

    fn render_pdf_crop_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        // 自动裁白边总开关
        draw_ui_card(canvas, x0, ct, w_all, 126, if cfg.crop_enabled { 0 } else { G_BORDER }, if cfg.crop_enabled { 3.0 } else { 2.0 });
        let top_cy = ct + 63;
        self.pdf_switch(canvas, x0 + 24, top_cy - 19, cfg.crop_enabled);
        let title = "自动裁白边";
        self.ui_draw_text_ink(canvas, x0 + 112, top_cy, title, FS_BODY, 0);
        let tw = self.ui_ink_width(title, FS_BODY);
        let status = if cfg.crop_enabled { "已开启" } else { "已关闭" };
        let status_w = self.ui_ink_width(status, FS_META) + 24;
        let sx_status = x0 + 112 + tw + 14;
        canvas.fill_round_rect(sx_status, top_cy - 17, status_w, 34, 17, 255);
        canvas.stroke_round_rect(sx_status, top_cy - 17, status_w, 34, 17, 2.0, 0);
        self.ui_draw_text_ink_center(canvas, sx_status + status_w / 2, top_cy, status, FS_META, 0);
        let pct = self.pdf_crop_percent();
        let pct_label = if pct > 0 { format!("本页已裁 {}%", pct) } else { "本页未裁剪".to_string() };
        let pw = (self.ui_ink_width(&pct_label, FS_META) + 28).clamp(150, 260);
        let px_pill = x0 + w_all - 28 - pw;
        canvas.fill_round_rect(px_pill, top_cy - 21, pw, 42, 21, 255);
        canvas.stroke_round_rect(px_pill, top_cy - 21, pw, 42, 21, 2.0, 0);
        let pct_fit = self.ui_fit_text(&pct_label, FS_META, (pw - 20).max(60));
        self.ui_draw_text_ink_center(canvas, px_pill + pw / 2, top_cy, &pct_fit, FS_META, 0);
        // 检测强度 + 保留边距
        let row_y = ct + 144;
        let cw = (w_all - 18) / 2;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, row_y, cw, 150, G_BORDER, 2.0);
        }
        self.pdf_card_title(canvas, x0, row_y, cw, 76, "检测强度");
        let st = cfg.crop_strength.min(2) as usize;
        self.pdf_seg_row(canvas, x0 + 20, row_y + 84, cw - 40, &["灵敏", "标准", "保守"], st, FS_META);
        let cx2 = x0 + cw + 18;
        self.pdf_card_title(canvas, cx2, row_y, cw, 76, "保留边距");
        self.draw_button(canvas, cx2 + 20, row_y + 84, 58, 52, "-", FS_BODY, false);
        let vx = cx2 + 20 + 58 + 12;
        let vw = cw - 40 - 58 * 2 - 24;
        canvas.fill_round_rect(vx, row_y + 84, vw, 52, 12, 255);
        canvas.stroke_round_rect(vx, row_y + 84, vw, 52, 12, 2.0, G_INK2);
        let margin_val = format!("{} px", cfg.crop_margin);
        self.ui_draw_text_ink_center(canvas, vx + vw / 2, row_y + 84 + 26, &margin_val, FS_BODY, 0);
        self.draw_button(canvas, vx + vw + 12, row_y + 84, 58, 52, "+", FS_BODY, false);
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
            let row_top = card_y + 22 + i as i32 * 50;
            let ry_cy = row_top + 20;
            self.ui_draw_text_ink(canvas, ix, ry_cy, k, FS_META, G_MUTED);
            let kw = self.ui_ink_width(k, FS_META);
            let v_fit = self.ui_fit_text(v, FS_META, (iw - kw - 16).max(60));
            self.ui_draw_text_ink_right(canvas, ix + iw, ry_cy, &v_fit, FS_META, 0);
            canvas.fill_rect(ix, row_top + 40, iw, 2, G_SURFACE_ALT);
        }
        self.draw_button(canvas, ix, card_y + 232, 200, 52, "重新检测本页", FS_META, false);
    }

    fn render_pdf_display_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        let cw = (w_all - 18) / 2;
        for i in 0..2 {
            let cx = x0 + i as i32 * (cw + 18);
            draw_ui_card(canvas, cx, ct, cw, 176, G_BORDER, 2.0);
        }
        let draw_slider = |app: &mut App, canvas: &mut Canvas, cx: i32, title: &str, val: &str, frac: f32, ticks: [&str; 3]| {
            app.ui_draw_text_ink(canvas, cx + 22, ct + 36, title, FS_BODY, 0);
            let title_w = app.ui_ink_width(title, FS_BODY);
            let vfit = app.ui_fit_text(val, FS_BODY, (cw - 44 - title_w - 16).max(60));
            app.ui_draw_text_ink_right(canvas, cx + cw - 22, ct + 36, &vfit, FS_BODY, 0);
            let tx = cx + 22; let tw = cw - 44; let ty = ct + 108;
            canvas.fill_round_rect(tx, ty, tw, 12, 6, G_SUNK);
            let fw = (tw as f32 * frac).round() as i32;
            if fw > 0 { canvas.fill_round_rect(tx, ty, fw, 12, 6, 0); }
            let kx = tx + fw - 14;
            canvas.fill_round_rect(kx, ty - 8, 28, 28, 14, 255);
            canvas.stroke_round_rect(kx, ty - 8, 28, 28, 14, 3.0, 0);
            for (i, t) in ticks.iter().enumerate() {
                let tf = app.ui_fit_text(t, FS_META, (tw / 3 - 8).max(40));
                let tw2 = app.ui_ink_width(&tf, FS_META);
                let x_t = if i == 0 { tx } else if i == 2 { tx + tw - tw2 } else { tx + (tw - tw2) / 2 };
                app.ui_draw_text_ink(canvas, x_t, ct + 146, &tf, FS_META, G_MUTED);
            }
        };
        let cfrac = ((cfg.contrast - 0.8) / 0.8).clamp(0.0, 1.0);
        draw_slider(self, canvas, x0, "对比度", &format!("{:.2}", cfg.contrast), cfrac, ["柔和 0.8", "标准 1.0", "强烈 1.6"]);
        let bfrac = ((cfg.brightness + 20) as f32 / 40.0).clamp(0.0, 1.0);
        draw_slider(self, canvas, x0 + cw + 18, "纸面亮度", &format!("{:+}", cfg.brightness), bfrac, ["更暗 −20", "0", "更亮 +20"]);
        // 文字加深
        let dk_y = ct + 194;
        draw_ui_card(canvas, x0, dk_y, w_all, 132, G_BORDER, 2.0);
        self.pdf_card_title(canvas, x0, dk_y, w_all, 62, "文字加深");
        self.pdf_seg_row(canvas, x0 + 22, dk_y + 72, w_all - 44, &["关闭", "标准", "加强"], cfg.text_darken.min(2) as usize, FS_META);
        // 四个开关卡片
        let q_y = ct + 344;
        let q_w = (w_all - 16) / 2;
        let q_h = 92;
        let items: [(&str, bool); 4] = [
            ("夜间反色", cfg.night_invert),
            ("去底灰", cfg.bg_remove),
            ("边缘锐化", cfg.edge_sharpen),
            ("二值化", cfg.binarize),
        ];
        for (i, (name, on)) in items.iter().enumerate() {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let qx = x0 + col * (q_w + 16);
            let qy = q_y + row * (q_h + 14);
            draw_ui_card(canvas, qx, qy, q_w, q_h, if *on { G_INK2 } else { G_BORDER }, 2.0);
            let fit = self.ui_fit_text(name, FS_BODY, (q_w - 40 - 68 - 12).max(80));
            self.ui_draw_text_ink(canvas, qx + 20, qy + q_h / 2, &fit, FS_BODY, 0);
            self.pdf_switch(canvas, qx + q_w - 20 - 68, qy + (q_h - 38) / 2, *on);
        }
    }

    fn render_pdf_read_tab(&mut self, canvas: &mut Canvas, cfg: &PdfSettings, ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        // 邻页预渲染
        draw_ui_card(canvas, x0, ct, w_all, 170, G_BORDER, 2.0);
        self.ui_draw_text_ink(canvas, x0 + 24, ct + 46, "邻页预渲染", FS_BODY, 0);
        self.pdf_switch(canvas, x0 + w_all - 24 - 68, ct + 46 - 19, cfg.prefetch_enabled);
        let pref_sel = match cfg.prefetch_pages { 1 => 0, 5 => 2, _ => 1 };
        self.pdf_seg_row(canvas, x0 + 24, ct + 92, w_all - 48, &["前后 1 页", "前后 3 页", "前后 5 页"], pref_sel, FS_META);
        // 翻页动效 + 屏幕方向
        let row_y = ct + 188;
        let cw = (w_all - 18) / 2;
        for i in 0..2 { draw_ui_card(canvas, x0 + i as i32 * (cw + 18), row_y, cw, 142, G_BORDER, 2.0); }
        self.pdf_card_title(canvas, x0, row_y, cw, 76, "翻页动效");
        self.pdf_seg_row(canvas, x0 + 20, row_y + 76, cw - 40, &["无", "轻扫", "滑动"], cfg.page_anim.min(2) as usize, FS_META);
        let cx2 = x0 + cw + 18;
        self.pdf_card_title(canvas, cx2, row_y, cw, 76, "屏幕方向");
        let cur_orient = self.config.screen_orientation.min(2);
        let dir_sel = if cur_orient == 0 { 0 } else if cfg.landscape_dir == 0 { 1 } else { 2 };
        self.pdf_seg_row(canvas, cx2 + 20, row_y + 76, cw - 40, &["竖屏", "左横", "右横"], dir_sel, FS_META);
        // 三个开关
        let q_y = ct + 348;
        let q_w = (w_all - 24) / 3;
        let q_h = 92;
        let items: [(&str, bool); 3] = [
            ("点击两侧翻页", cfg.tap_sides),
            ("上下键翻页", cfg.updown_turn),
            ("隐藏工具栏", cfg.hide_toolbar),
        ];
        for (i, (name, on)) in items.iter().enumerate() {
            let qx = x0 + i as i32 * (q_w + 12);
            draw_ui_card(canvas, qx, q_y, q_w, q_h, if *on { G_INK2 } else { G_BORDER }, 2.0);
            let fit = self.ui_fit_text(name, FS_BODY, (q_w - 40 - 68 - 12).max(60));
            self.ui_draw_text_ink(canvas, qx + 20, q_y + q_h / 2, &fit, FS_BODY, 0);
            self.pdf_switch(canvas, qx + q_w - 20 - 68, q_y + (q_h - 38) / 2, *on);
        }
    }

    fn render_pdf_theme_tab(&mut self, canvas: &mut Canvas, themes: &[PdfTheme], ct: i32) {
        let px = pp_x();
        let x0 = px + PP_PAD;
        let w_all = PP_CONTENT_W;
        let label = format!("我的主题 · {} 个", themes.len());
        self.ui_draw_text_ink(canvas, x0, ct + 10, &label, FS_META, G_MUTED);
        let grid_y = ct + 30;
        let cw = (w_all - 18) / 2;
        let ch = 186;
        let pill_text = "当前";
        let pill_w = self.ui_ink_width(pill_text, FS_META) + 24;
        for slot in 0..4usize {
            let col = (slot % 2) as i32;
            let row = (slot / 2) as i32;
            let bx = x0 + col * (cw + 18);
            let by = grid_y + row * (ch + 18);
            if let Some(t) = themes.get(slot) {
                let cur = t.settings == self.pdf_cfg;
                draw_ui_card(canvas, bx, by, cw, ch, if cur { 0 } else { G_BORDER }, if cur { 3.0 } else { 2.0 });
                let name = if t.name.trim().is_empty() { "未命名主题".to_string() } else { t.name.clone() };
                let name_max = (cw - 40 - if cur { pill_w + 10 } else { 0 }).max(100);
                let fit_name = self.ui_fit_text(&name, FS_BODY, name_max);
                self.ui_draw_text_ink(canvas, bx + 20, by + 34, &fit_name, FS_BODY, 0);
                if cur {
                    let pxl = bx + cw - 20 - pill_w;
                    canvas.fill_round_rect(pxl, by + 19, pill_w, 30, 15, 0);
                    self.ui_draw_text_ink_center(canvas, pxl + pill_w / 2, by + 34, pill_text, FS_META, 255);
                }
                let summary = Self::pdf_theme_summary(&t.settings);
                let s1 = self.ui_fit_text(&summary, FS_META, cw - 40);
                self.ui_draw_text_ink(canvas, bx + 20, by + 74, &s1, FS_META, G_MUTED);
                let tags = format!("{}° · 对比度 {:.2} · {:+} · {}", t.settings.rotation, t.settings.contrast, t.settings.brightness,
                    if t.settings.full_refresh { "每次全刷" } else { "局部刷新" });
                let fit_tags = self.ui_fit_text(&tags, FS_META, cw - 40);
                self.ui_draw_text_ink(canvas, bx + 20, by + 110, &fit_tags, FS_META, G_MUTED);
                self.draw_button(canvas, bx + cw - 20 - 96, by + ch - 58, 96, 42, "删除", FS_META, false);
            } else {
                // 空槽位：点击保存当前设置
                canvas.fill_round_rect(bx, by, cw, ch, 16, G_SURFACE_ALT);
                canvas.stroke_round_rect(bx, by, cw, ch, 16, 2.0, G_BORDER_SOFT);
                let txt = "＋ 保存当前设置为主题";
                let fit = self.ui_fit_text(txt, FS_BODY, cw - 40);
                self.ui_draw_text_ink_center(canvas, bx + cw / 2, by + ch / 2, &fit, FS_BODY, G_MUTED);
            }
        }
        let save_y = grid_y + ch * 2 + 18 + 16;
        canvas.fill_round_rect(x0, save_y, w_all, 62, 16, 255);
        canvas.stroke_round_rect(x0, save_y, w_all, 62, 16, 2.0, G_INK2);
        let st = "＋ 保存当前设置为主题";
        let fit = self.ui_fit_text(st, FS_BODY, w_all - 40);
        self.ui_draw_text_ink_center(canvas, x0 + w_all / 2, save_y + 31, &fit, FS_BODY, G_INK);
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
                        self.reset_pdf_pan();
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
                    let on = i == 1;
                    if self.pdf_cfg.landscape_spread != on {
                        self.pdf_cfg.landscape_spread = on;
                        self.save_pdf_cfg();
                        self.reset_pdf_pan();
                        self.reader_body_cache = None;
                        if on { self.pdf_reload_current_images(); }
                        self.flash = true;
                    }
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
            // 屏幕方向：竖屏 / 左横 / 右横
            let cx2 = x0 + cw + 18;
            let bw3 = (cw - 40 - 20) / 3;
            for i in 0..3i32 {
                let bx = cx2 + 20 + i * (bw3 + 10);
                if x >= bx && x < bx + bw3 {
                    let new_orient = i as u8;
                    self.config.screen_orientation = new_orient;
                    if new_orient != 0 {
                        self.pdf_cfg.landscape_dir = if new_orient == 2 { 1 } else { 0 };
                    }
                    self.store.save_config(&self.config);
                    self.save_pdf_cfg();
                    self.reset_pdf_pan();
                    self.reader_body_cache = None;
                    self.pdf_reload_current_images();
                    self.flash = true;
                    return;
                }
            }
        }
        let q_y = ct + 348;
        let q_w = (w_all - 24) / 3;
        let q_h = 92;
        for i in 0..3usize {
            let qx = x0 + i as i32 * (q_w + 12);
            if in_rect(x, y, qx, q_y, q_w, q_h) {
                match i {
                    0 => self.pdf_cfg.tap_sides = !self.pdf_cfg.tap_sides,
                    1 => self.pdf_cfg.updown_turn = !self.pdf_cfg.updown_turn,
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
