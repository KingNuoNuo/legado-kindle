use super::*;

impl App {
    pub fn render(&mut self, canvas: &mut Canvas) {
        canvas.clear(255);
        match self.screen {
            Screen::Shelf => self.render_shelf(canvas),
            Screen::Discover => self.render_discover(canvas),
            Screen::Search => self.render_search(canvas),
            Screen::Library => self.render_library(canvas),
            Screen::Sources => self.render_sources(canvas),
            Screen::Settings => self.render_settings(canvas),
            Screen::Reader => self.render_reader(canvas),
            Screen::Toc => self.render_toc(canvas),
            Screen::Bookmarks => self.render_bookmarks(canvas),
            Screen::ReaderSearch => self.render_reader_search(canvas),
            Screen::Explore => self.render_explore(canvas),
            Screen::BookDetail => self.render_book_detail(canvas),
            Screen::Replace => self.render_replace(canvas),
            Screen::Cache => self.render_cache(canvas),
            Screen::SourceEdit => self.render_source_edit(canvas),
            Screen::SourceGroups => self.render_source_groups(canvas),
            Screen::SourceImport => self.render_source_import(canvas),
            Screen::SourceDebug => self.render_source_debug(canvas),
            Screen::SourceLogin => self.render_source_login(canvas),
            Screen::NetworkSettings => self.render_network_settings(canvas),
        }
        if self.shelf_sheet.is_some() && self.screen == Screen::Shelf { self.render_shelf_sheet(canvas); }
        if self.settings_panel.is_some() && self.screen == Screen::Settings { self.render_settings_panel(canvas); }
        if self.shelf_menu && self.screen == Screen::Shelf { self.render_shelf_menu(canvas); }
        if self.dialog.is_some() { self.render_dialog(canvas); }
        if self.keyboard.open { self.render_keyboard(canvas); }
        if self.config.dark_mode {
            for b in canvas.buf.iter_mut() { *b = 255 - *b; }
        }
        // 留边用内容边缘颜色延展，避免底部导航栏下方出现异色条
        canvas.extend_edges();
    }

    pub(crate) fn draw_centered_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, size: u32, color: u8) {
        self.ui_font.draw_text_box_centered(canvas, x, y, w, h, text, size, color);
    }

    /// 空状态提示：标题 + 说明在指定内容区域内整体水平、垂直居中
    pub(super) fn draw_empty_state(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, sub: &str, title_color: u8, sub_color: u8) {
        let mut title_h = 0i32;
        if !title.trim().is_empty() {
            let (_, _, mn, mx) = self.font.measure_ink(title, FS_H1);
            title_h = (mx - mn).max(1);
        }
        let mut lines: Vec<String> = Vec::new();
        if !sub.trim().is_empty() {
            let max_w = (w - 96).max(120) as usize;
            for para in sub.split('\n') {
                let p = para.trim();
                if p.is_empty() { continue; }
                lines.extend(self.font.wrap_text(p, FS_BODY, max_w).into_iter().take(4));
            }
        }
        let line_gap = 16i32;
        let title_gap = if title_h > 0 && !lines.is_empty() { 26 } else { 0 };
        let mut line_hs: Vec<i32> = Vec::new();
        for l in &lines {
            let (_, _, mn, mx) = self.font.measure_ink(l, FS_BODY);
            line_hs.push((mx - mn).max(1));
        }
        let sub_total: i32 = line_hs.iter().sum::<i32>() + line_gap * (lines.len() as i32 - 1).max(0);
        let total = title_h + title_gap + sub_total;
        let mut cy = y + (h - total) / 2;
        if title_h > 0 {
            self.font.draw_text_box_centered(canvas, x, cy, w, title_h, title, FS_H1, title_color);
            cy += title_h + title_gap;
        }
        for (i, l) in lines.iter().enumerate() {
            let lh = line_hs[i];
            self.font.draw_text_box_centered(canvas, x, cy, w, lh, l, FS_BODY, sub_color);
            cy += lh + line_gap;
        }
    }

    fn draw_cover_box(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        if !self.covers.contains_key(&book.id) {
            let mut img = self.store.load_cover(&book.id);
            // 旧版导入的 EPUB 没有 cover.bin 或缓存版本较旧（透明底曾发黑）：交给 worker 异步提取
            if !book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (img.is_none() || !self.store.cover_is_current(&book.id)) {
                self.maybe_request_local_cover(book);
            }
            self.cover_cache_put(book.id.clone(), img);
            let prefix = format!("{}:", book.id);
            self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
            self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
        } else {
            self.cover_cache_touch(&book.id);
        }
        let has_cover = matches!(self.covers.get(&book.id), Some(Some(_)));
        if has_cover {
            let radius = Canvas::ui_radius(w, h);
            let bkey = format!("{}:{}x{}:{}:{:.3}", book.id, w, h, radius, canvas.scale);
            if !self.cover_blits.contains_key(&bkey) {
                let built = if let Some(Some(img)) = self.covers.get(&book.id) {
                    let (tw, th) = (w.max(1) as usize, h.max(1) as usize);
                    let mut tmp = Canvas::new_scaled(tw, th, canvas.scale);
                    image::blit_fill(&mut tmp, img, 0, 0, w, h, radius, false);
                    Some(tmp.buf)
                } else { None };
                if let Some(buf) = built {
                    self.cover_blit_put(bkey.clone(), buf);
                }
            } else {
                self.cover_blit_touch(&bkey);
            }
            if let Some(buf) = self.cover_blits.get(&bkey) {
                Self::blit_buffer_inv(canvas, x, y, w.max(1) as usize, h.max(1) as usize, buf, self.config.dark_mode);
            }
        } else {
            // 无封面资源的 TXT/在线书：「墨字」占位封面
            self.draw_plain_cover(canvas, x, y, w, h, book);
        }
        // 封面描边保证浅色封面与页面白底有清晰边界
        canvas.frame_rect(x, y, w, h, 2, 153);
        if has_cover {
            // 左下角类型胶囊：仅真实封面保留；占位封面的格式缩写由 draw_plain_cover 以极小灰字绘制
            let label = book_type_label(book);
            let (fs, pad_x, min_w, margin, ph) = if w >= 240 {
                (24u32, 18i32, 82i32, 12i32, 40i32)
            } else {
                (20u32, 9i32, 50i32, 7i32, 26i32)
            };
            let (_, ink_w, _, _) = self.font.measure_ink(&label, fs);
            let bw = (ink_w + pad_x * 2).max(min_w).min((w - margin * 2).max(20));
            let bx = x + margin;
            let by = y + h - margin - ph;
            canvas.fill_round_rect(bx, by, bw, ph, ph / 2, 0);
            canvas.stroke_round_rect(bx, by, bw, ph, ph / 2, 2.0, 255);
            self.font.draw_text_ink_left_center_y(canvas, bx + (bw - ink_w) / 2, by + ph / 2, &label, fs, 255);
        }
    }

    /// 绘制顺时针旋转 90° 的竖排文字（书架卡片左侧格式标签 EPUB/PDF）。
    fn draw_vertical_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, size: u32, color: u8) {
        if text.is_empty() { return; }
        let tw = self.ui_font.text_width(text, size).max(1) as i32;
        let th = ((size as f32 * 1.15).round() as i32).max(1).min(64);
        let mut tmp = Canvas::new_scaled(tw as usize, th as usize, canvas.scale);
        self.ui_font.draw_text(&mut tmp, 0, 0, text, size, 0);
        let base_x = canvas.px(x as f32).round() as i32;
        let base_y = canvas.py(y as f32).round() as i32;
        let twp = tmp.phys_w as i32;
        let thp = tmp.phys_h as i32;
        for ty in 0..thp {
            for tx in 0..twp {
                let v = tmp.buf[(ty as usize) * tmp.phys_w + tx as usize];
                if v >= 250 { continue; }
                let cov = (255 - v) as f32 / 255.0;
                let dx = base_x + (thp - 1 - ty);
                let dy = base_y + tx;
                canvas.blend_pixel_phys(dx, dy, color, cov);
            }
        }
    }

    /// 只绘制封面/占位图（可选描边），不画左下角格式胶囊；用于书架卡片封面框与续读卡小封面。
    fn draw_cover_image(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book, border: Option<u8>) {
        if !self.covers.contains_key(&book.id) {
            let mut img = self.store.load_cover(&book.id);
            if !book.is_online && book.format.eq_ignore_ascii_case("epub") && !book.source_path.is_empty()
                && (img.is_none() || !self.store.cover_is_current(&book.id)) {
                self.maybe_request_local_cover(book);
            }
            self.cover_cache_put(book.id.clone(), img);
            let prefix = format!("{}:", book.id);
            self.cover_blits.retain(|k, _| !k.starts_with(&prefix));
            self.cover_blit_order.retain(|k| !k.starts_with(&prefix));
        } else {
            self.cover_cache_touch(&book.id);
        }
        let has_cover = matches!(self.covers.get(&book.id), Some(Some(_)));
        if has_cover {
            let radius = Canvas::ui_radius(w, h);
            let bkey = format!("{}:{}x{}:{}:{:.3}", book.id, w, h, radius, canvas.scale);
            if !self.cover_blits.contains_key(&bkey) {
                let built = if let Some(Some(img)) = self.covers.get(&book.id) {
                    let (tw, th) = (w.max(1) as usize, h.max(1) as usize);
                    let mut tmp = Canvas::new_scaled(tw, th, canvas.scale);
                    image::blit_fill_contrast(&mut tmp, img, 0, 0, w, h, radius, false, 1.18);
                    Some(tmp.buf)
                } else { None };
                if let Some(buf) = built {
                    self.cover_blit_put(bkey.clone(), buf);
                }
            } else {
                self.cover_blit_touch(&bkey);
            }
            if let Some(buf) = self.cover_blits.get(&bkey) {
                Self::blit_buffer_inv(canvas, x, y, w.max(1) as usize, h.max(1) as usize, buf, self.config.dark_mode);
            }
        } else {
            self.draw_plain_cover(canvas, x, y, w, h, book);
        }
        if let Some(g) = border {
            canvas.stroke_round_rect(x, y, w, h, Canvas::ui_radius(w, h), 2.0, g);
        }
    }

    /// 卡片式书架单张卡片：浅灰圆角卡片（170 灰 3px 描边，与导航分割线一致）+ 竖排格式标签 + 白色内嵌封面衬底 + 两行书名 + 作者/百分比 + 底部细进度条。
    fn render_shelf_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, b: &Book) {
        let (cw, ch) = (SHELF_COVER_W, SHELF_CARD_H);
        canvas.fill_round_rect(x, y, cw, ch, 18, G_SURFACE_ALT);
        canvas.stroke_round_rect(x, y, cw, ch, 18, 3.0, 170);
        // 左侧竖排格式标签
        let label = book_type_label(b).to_uppercase();
        self.draw_vertical_text(canvas, x + 8, y + 24, &label, 18, 68);
        // 白色封面衬底 213×337，内嵌封面 195×319
        let bx = x + 37; let by = y + 22;
        canvas.fill_round_rect(bx, by, 213, 337, 14, 255);
        self.draw_cover_image(canvas, bx + 9, by + 9, 195, 319, b, None);
        // 两行书名
        let lines = wrap_title_2(&mut self.font, &b.title, 28, 230);
        for (i, line) in lines.iter().enumerate() {
            self.font.draw_text(canvas, x + 21, y + 385 + i as i32 * 35, line, 28, 0);
        }
        // 作者 + 百分比
        let pct = self.book_percent(b);
        let pct_s = format!("{}%", pct);
        let pw = self.ui_font.text_width(&pct_s, 21) as i32;
        self.ui_font.draw_text(canvas, x + cw - 21 - pw, y + 461, &pct_s, 21, 0);
        let author = b.author.trim();
        if !author.is_empty() {
            let a = fit_text(&mut self.font, author, 21, 230 - pw - 14);
            self.font.draw_text(canvas, x + 21, y + 461, &a, 21, G_MUTED);
        }
        // 底部细进度条
        let bar_y = y + 499;
        canvas.fill_rect(x + 21, bar_y, 230, 4, G_SUNK);
        let fw = (230.0 * pct as f32 / 100.0).round() as i32;
        if fw > 0 { canvas.fill_rect(x + 21, bar_y, fw, 4, 0); }
    }

    /// 无封面占位「墨字」：浅灰底 + 书名首字大号浅灰水印 + 左对齐宋体书名/作者 + 右下角格式缩写。
    /// 书架网格（272×420）与继续阅读小封面（118×166）保留完整结构；列表缩略图（宽 <110）只放水印与书名。
    /// 旧版封面宋体字体加载（保留给 LEGADO_COVER_FONT 自定义场景，占位封面默认已改用普惠体 UI 字体）。
    #[allow(dead_code)]
    fn cover_font_mut(&mut self) -> &mut FontCtx {
        if self.cover_font.is_none() {
            let path = self.cover_font_path.clone();
            let loaded = match FontCtx::load(&path) {
                Ok(f) => { eprintln!("cover font loaded (lazy): {}", path); Some(f) }
                Err(e) => { eprintln!("cover font load failed ({}): {}", path, e); None }
            };
            let f = loaded.unwrap_or_else(|| {
                let fallback = self.config.font_path.clone();
                FontCtx::load(&fallback).unwrap_or_else(|e2| {
                    eprintln!("fallback cover font load failed ({}): {}", fallback, e2);
                    FontCtx::load("/usr/java/lib/fonts/STHeitiMedium.ttf").unwrap_or_else(|e3| {
                        eprintln!("device font load failed: {}", e3);
                        std::process::exit(1);
                    })
                })
            });
            self.cover_font = Some(f);
        }
        self.cover_font.as_mut().unwrap()
    }

    /// 封面占位统一使用普惠体 UI 字体；遇到子集外生僻字回退正文字体。
    fn cover_font_for(&mut self, text: &str) -> bool {
        self.ui_font.supports_all(text)
    }

    fn cover_text_width(&mut self, text: &str, size: u32) -> i32 {
        if self.cover_font_for(text) { self.ui_font.text_width(text, size) as i32 } else { self.font.text_width(text, size) as i32 }
    }

    fn cover_draw_text(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, size: u32, color: u8) {
        if self.cover_font_for(text) { self.ui_font.draw_text(canvas, x, y, text, size, color); } else { self.font.draw_text(canvas, x, y, text, size, color); }
    }

    fn cover_wrap(&mut self, text: &str, size: u32, max_w: i32) -> (Vec<String>, bool) {
        if self.cover_font_for(text) { (self.ui_font.wrap_text(text, size, max_w as usize), true) } else { (self.font.wrap_text(text, size, max_w as usize), false) }
    }

    fn cover_ellipsize(&mut self, lines: &mut Vec<String>, use_ui: bool, max_lines: usize, size: u32, max_w: i32) {
        if use_ui { Self::ellipsize_lines(&mut self.ui_font, lines, max_lines, size, max_w); } else { Self::ellipsize_lines(&mut self.font, lines, max_lines, size, max_w); }
    }

    fn cover_fit(&mut self, text: &str, size: u32, max_w: i32) -> String {
        if self.cover_font_for(text) { fit_text(&mut self.ui_font, text, size, max_w) } else { fit_text(&mut self.font, text, size, max_w) }
    }

    fn draw_plain_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        canvas.fill_rect(x, y, w, h, G_SURFACE_ALT);
        let title = {
            let t = book.title.trim();
            if t.is_empty() { "无题" } else { t }
        };
        // 取书名第一个有意义的字做水印（跳过书名号/引号等标点）
        let wm_ch = title.chars().find(|c| c.is_alphanumeric())
            .or_else(|| title.chars().next()).unwrap_or('书');
        let wm_up: String = wm_ch.to_uppercase().collect();
        let wm = if wm_up.is_empty() { wm_ch.to_string() } else { wm_up };
        let micro = w < 110;
        let large = w >= 200;
        let margin = if large { 24 } else if micro { 8 } else { 10 };

        if micro {
            let wm_size = 36u32;
            let wm_w = self.cover_text_width(&wm, wm_size);
            self.cover_draw_text(canvas, x + w - 2 - wm_w, y + 2, &wm, wm_size, 204);
            let max_w = (w - margin * 2).max(24);
            let title_size = 15u32;
            let line_h = 20i32;
            let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
            if lines.is_empty() { lines.push("无题".to_string()); }
            self.cover_ellipsize(&mut lines, use_ui, 3, title_size, max_w);
            let mut ty = y + 36;
            for line in lines.iter() {
                self.cover_draw_text(canvas, x + margin, ty, line, title_size, G_INK);
                ty += line_h;
            }
            return;
        }

        let (wm_size, wm_top, wm_right, title_size, line_h, title_top, max_lines) = if large {
            (184u32, 2i32, 6i32, 34u32, 46i32, 190i32, 3usize)
        } else {
            (74u32, 2i32, 4i32, 16u32, 22i32, 78i32, 2usize)
        };
        let wm_w = self.cover_text_width(&wm, wm_size);
        self.cover_draw_text(canvas, x + w - wm_right - wm_w, y + wm_top, &wm, wm_size, 204);

        let max_w = (w - margin * 2).max(24);
        let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
        if lines.is_empty() { lines.push("无题".to_string()); }
        self.cover_ellipsize(&mut lines, use_ui, max_lines, title_size, max_w);
        let mut ty = y + title_top;
        for line in lines.iter() {
            self.cover_draw_text(canvas, x + margin, ty, line, title_size, G_INK);
            ty += line_h;
        }
        // 书名下方短横线 + 作者（灰色小字）
        let last_top = ty - line_h;
        let rule_y = last_top + title_size as i32 + if large { 14 } else { 8 };
        let rule_w = if large { 28 } else { 14 };
        let rule_h = if large { 2 } else { 1 };
        canvas.fill_rect(x + margin, rule_y, rule_w, rule_h, G_MUTED);
        let author_raw = {
            let a = book.author.trim();
            if a.is_empty() { "legado-kindle" } else { a }
        };
        let author_size = if large { 22 } else { 12 };
        let author = self.cover_fit(author_raw, author_size, max_w);
        let author_y = rule_y + rule_h + if large { 12 } else { 6 };
        self.cover_draw_text(canvas, x + margin, author_y, &author, author_size, G_MUTED);
        // 右下角格式缩写：极小灰字替代原先的黑色胶囊
        let fmt_size = if large { 16 } else { 10 };
        let fmt = book_type_label(book).to_uppercase();
        let fmt_w = self.font.text_width(&fmt, fmt_size) as i32;
        let fmt_y = y + h - if large { 36 } else { 16 };
        self.font.draw_text(canvas, x + w - margin - fmt_w, fmt_y, &fmt, fmt_size, G_MUTED);
    }

    /// 只保留前 max_lines 行；被截断时给最后一行加省略号并裁到 max_w 内。
    fn ellipsize_lines(font: &mut FontCtx, lines: &mut Vec<String>, max_lines: usize, size: u32, max_w: i32) {
        if lines.len() <= max_lines { return; }
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let mut chars: Vec<char> = last.chars().collect();
            loop {
                let mut candidate: String = chars.iter().collect();
                candidate.push('…');
                if chars.is_empty() || font.text_width(&candidate, size) <= max_w.max(1) as usize {
                    *last = candidate;
                    break;
                }
                chars.pop();
            }
        }
    }

    /// 懒加载并绘制章节内嵌图片；按目标尺寸缓存缩放结果，避免每次渲染重复双线性缩放。
    /// 返回 true 表示真实图片已绘制，false 表示图片缺失/尺寸无效而绘制了占位。
    fn draw_chapter_image(&mut self, canvas: &mut Canvas, book_id: &str, hash: &str, x: i32, y: i32, dw: i32, dh: i32) -> bool {
        if dw <= 0 || dh <= 0 { return false; }
        let key = format!("{}/{}", book_id, hash);
        let skey = format!("{}/{}/{}x{}", book_id, hash, dw, dh);
        if !self.scaled_images.contains_key(&skey) {
            if !self.chapter_images.contains_key(&key) {
                if self.chapter_images.len() >= 16 { self.chapter_images.clear(); }
                let img = self.store.load_chapter_image(book_id, hash);
                self.chapter_images.insert(key.clone(), img);
            }
            let scaled = self.chapter_images.get(&key).and_then(|o| o.as_ref()).map(|img| img.resize_bilinear(dw as usize, dh as usize));
            if let Some(s) = scaled {
                if self.scaled_images.len() >= 8 { self.scaled_images.clear(); }
                self.scaled_images.insert(skey.clone(), s);
            }
        }
        let invert = self.config.dark_mode;
        if let Some(simg) = self.scaled_images.get(&skey) {
            // 正文图片直接融入纸面，不加边框轮廓
            image::blit_copy(canvas, simg, x, y, invert);
            true
        } else {
            canvas.fill_round_rect(x, y, dw, dh, 10, G_SURFACE_ALT);
            let msg = "[图片]";
            let sz = FS_META;
            let tw = self.font.text_width(msg, sz) as i32;
            self.font.draw_text(canvas, x + (dw - tw) / 2, y + (dh - sz as i32) / 2, msg, sz, G_MUTED);
            false
        }
    }

    pub(crate) fn draw_button(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, active: bool) {
        if active {
            canvas.fill_rect(x, y, w, h, 0);
            self.draw_centered_text(canvas, x, y, w, h, label, size, 255);
        } else {
            canvas.fill_rect(x, y, w, h, G_SURFACE_ALT);
            canvas.frame_rect(x, y, w, h, 2, G_BORDER);
            self.draw_centered_text(canvas, x, y, w, h, label, size, G_INK);
        }
    }


    fn render_header(&mut self, canvas: &mut Canvas, title: &str, info: &str) {
        self.render_header_ex(canvas, title, info, false);
    }

    /// 带左上角返回按钮的页头（设置子页面等），返回按钮与阅读页顶栏同款。
    fn render_header_back(&mut self, canvas: &mut Canvas, title: &str, info: &str) {
        self.render_header_ex(canvas, title, info, true);
    }

    fn render_header_ex(&mut self, canvas: &mut Canvas, title: &str, info: &str, back: bool) {
        let tx = if back {
            draw_icon(canvas, Icon::Back, 44 + (68 - 36) / 2, 14 + (68 - 36) / 2, 36, 0);
            120
        } else { 48 };
        // 标题可能带书源名/书名/搜索词等动态内容：UI 子集字体缺字时回退正文字体
        if self.ui_font.supports_all(title) {
            self.ui_font.draw_text(canvas, tx, 18, title, FS_H1, G_INK);
        } else {
            self.font.draw_text(canvas, tx, 18, title, FS_H1, G_INK);
        }
        if !info.is_empty() {
            let ui_ok = self.ui_font.supports_all(info);
            let tw = if ui_ok { self.ui_font.text_width(info, FS_META) as i32 } else { self.font.text_width(info, FS_META) as i32 };
            if ui_ok {
                self.ui_font.draw_text(canvas, SCREEN_W as i32 - 48 - tw, 28, info, FS_META, G_MUTED_SOFT);
            } else {
                self.font.draw_text(canvas, SCREEN_W as i32 - 48 - tw, 28, info, FS_META, G_MUTED_SOFT);
            }
        }
        canvas.fill_rect(0, HEADER_H - 3, SCREEN_W as i32, 3, G_BORDER_SOFT);
    }

    fn render_nav(&mut self, canvas: &mut Canvas, active: usize) {
        // 导航栏整体为浅灰次级面，选中项浮起白色胶囊
        canvas.fill_rect(0, NAV_Y + 3, SCREEN_W as i32, NAV_H - 3, G_SURFACE_ALT);
        canvas.fill_rect(0, NAV_Y, SCREEN_W as i32, 3, 170);
        let w = SCREEN_W as i32 / 4;
        // 以导航栏浅灰区域（不含顶线）的几何中心为基准
        let center_y = NAV_Y + 3 + (NAV_H - 3) / 2;
        let pill_w = 160i32; let pill_h = 112i32;
        let pill_y = center_y - pill_h / 2;
        let icon_size = 46i32;
        let label_size = FS_BODY;
        let icon_top = center_y - 40;       // 图标墨迹与文字墨迹作为整体居中
        let label_center_y = center_y + 21;
        for i in 0..4 {
            let x = i as i32 * w;
            let cw = if i == 3 { SCREEN_W as i32 - x } else { w };
            let on = i == active;
            let color = if on { G_INK } else { G_MUTED };
            let pill_x = x + (cw - pill_w) / 2;
            if on {
                canvas.fill_round_rect(pill_x, pill_y + 3, pill_w, pill_h, 20, G_SHADOW);
                canvas.fill_round_rect(pill_x, pill_y, pill_w, pill_h, 20, 255);
                canvas.stroke_round_rect(pill_x, pill_y, pill_w, pill_h, 20, 3.0, 170);
                canvas.fill_rect(x + cw / 2 - 38, NAV_Y, 76, 6, 0);
            }
            draw_icon(canvas, NAV_ICONS[i], x + (cw - icon_size) / 2, icon_top, icon_size, color);
            let (_, ink_w, _, _) = self.ui_font.measure_ink(NAV_LABELS[i], label_size);
            self.ui_font.draw_text_ink_left_center_y(canvas, x + (cw - ink_w) / 2, label_center_y, NAV_LABELS[i], label_size, color);
        }
    }

    fn draw_star_icon(&self, canvas: &mut Canvas, cx: i32, cy: i32, r: i32, filled: bool) {
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(10);
        for i in 0..10 {
            let ang = -std::f32::consts::PI / 2.0 + i as f32 * std::f32::consts::PI / 5.0;
            let rad = if i % 2 == 0 { r as f32 } else { r as f32 * 0.45 };
            pts.push((cx as f32 + rad * ang.cos(), cy as f32 + rad * ang.sin()));
        }
        if filled {
            canvas.fill_polygon(&pts, G_INK);
        } else {
            canvas.fill_polygon(&pts, 150);
            let mut inner: Vec<(f32, f32)> = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::PI / 2.0 + i as f32 * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { r as f32 * 0.55 } else { r as f32 * 0.24 };
                inner.push((cx as f32 + rad * ang.cos(), cy as f32 + rad * ang.sin()));
            }
            canvas.fill_polygon(&inner, 255);
        }
    }

    pub(crate) fn draw_sheet_row(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, selected: bool) {
        if selected {
            canvas.fill_round_rect(x, y, w, h, 14, 0);
            self.font.draw_text_ink_left_center_y(canvas, x + 24, y + h / 2, label, 28, 255);
        } else {
            self.font.draw_text_ink_left_center_y(canvas, x + 24, y + h / 2, label, 28, G_INK);
        }
        canvas.fill_rect(x + 16, y + h - 2, w - 32, 2, G_BORDER_SOFT);
    }

    /// 首页「书库」模式（样式 C）：左侧分类/收藏夹栏 + 右侧搜索/排序/筛选 + 紧凑列表
    fn render_shelf_lib(&mut self, canvas: &mut Canvas) {
        let base = self.shelf_lib_base();
        let books = self.shelf_lib_books();
        let pages = ((books.len() + SHELF_LIB_ROWS - 1) / SHELF_LIB_ROWS).max(1);
        if self.shelf_page >= pages { self.shelf_page = pages - 1; }
        // 左侧分类栏
        canvas.fill_rect(0, 110, SHELF_CAT_W, NAV_Y - 110, 244);
        canvas.fill_rect(SHELF_CAT_W - 2, 110, 2, NAV_Y - 110, G_BORDER_SOFT);
        let items = self.shelf_sidebar_items(&base);
        for (iy, ih, kind, name, label, n) in items {
            if kind == 255 {
                canvas.fill_rect(24, iy + 12, SHELF_CAT_W - 48, 2, G_BORDER_SOFT);
                continue;
            }
            if kind == 254 {
                self.font.draw_text(canvas, 32, iy + 8, &label, 22, G_MUTED);
                continue;
            }
            let selected = match kind {
                0 => self.shelf_cat_kind == 0,
                1 => self.shelf_cat_kind == 1,
                2 => self.shelf_cat_kind == 2,
                3 => self.shelf_cat_kind == 3 && self.shelf_cat_name == name,
                4 => self.shelf_cat_kind == 4,
                _ => false,
            };
            let cy = iy + 34;
            if selected {
                canvas.fill_round_rect(16, iy, SHELF_CAT_W - 32, 68, 14, 0);
                self.font.draw_text_ink_left_center_y(canvas, 36, cy, &label, 28, 255);
                if n > 0 || kind <= 4 {
                    let cs = n.to_string();
                    let cw = self.font.text_width(&cs, 22) as i32;
                    self.font.draw_text_ink_left_center_y(canvas, SHELF_CAT_W - 36 - cw, cy, &cs, 22, 225);
                }
            } else {
                self.font.draw_text_ink_left_center_y(canvas, 36, cy, &label, 28, if kind == 5 { G_INK2 } else { G_INK });
                if n > 0 || kind <= 4 {
                    let cs = n.to_string();
                    let cw = self.font.text_width(&cs, 22) as i32;
                    self.font.draw_text_ink_left_center_y(canvas, SHELF_CAT_W - 36 - cw, cy, &cs, 22, G_MUTED);
                }
            }
        }
        // 搜索框
        canvas.fill_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 246);
        canvas.stroke_round_rect(SHELF_MAIN_X, 122, SHELF_MAIN_R - SHELF_MAIN_X, 72, 16, 2.0, G_BORDER_SOFT);
        draw_icon(canvas, Icon::Search, SHELF_MAIN_X + 18, 140, 36, G_MUTED);
        if self.shelf_search.trim().is_empty() {
            self.font.draw_text_ink_left_center_y(canvas, SHELF_MAIN_X + 64, 158, "搜索书名 / 作者 / 文件名", FS_BODY, G_MUTED);
        } else {
            let q0 = self.shelf_search.clone();
            let max_w = (SHELF_MAIN_R - SHELF_MAIN_X) - 64 - 100;
            let shown = fit_text(&mut self.font, &q0, FS_BODY, max_w.max(80));
            self.font.draw_text_ink_left_center_y(canvas, SHELF_MAIN_X + 64, 158, &shown, FS_BODY, G_INK);
            let cw = self.font.text_width("清空", 24) as i32;
            self.font.draw_text_ink_left_center_y(canvas, SHELF_MAIN_R - 20 - cw, 158, "清空", 24, G_MUTED);
        }
        // 排序 / 筛选 / 管理
        let sort_idx = (self.shelf_sort as usize).min(SHELF_SORTS.len() - 1);
        let sort_label = format!("排序 · {}", SHELF_SORTS[sort_idx]);
        self.draw_button(canvas, SHELF_MAIN_X, 208, 280, 64, &sort_label, 24, false);
        let flt_label = if self.shelf_status == 0 && self.shelf_fmt == 0 {
            "筛选 · 全部".to_string()
        } else if self.shelf_status != 0 {
            format!("筛选 · {}", SHELF_STATUS_OPTS[(self.shelf_status as usize).min(SHELF_STATUS_OPTS.len() - 1)])
        } else {
            format!("筛选 · {}", SHELF_FMT_OPTS[(self.shelf_fmt as usize).min(SHELF_FMT_OPTS.len() - 1)])
        };
        self.draw_button(canvas, 620, 208, 230, 64, &flt_label, 24, false);
        self.draw_button(canvas, SHELF_MAIN_R - 160, 208, 160, 64, "管理", 24, false);
        // 列表
        if books.is_empty() {
            let msg = if !self.shelf_search.trim().is_empty() { "没有找到匹配的书籍" } else { "这个分类下没有书" };
            let area_h = (BOTTOM_ROW_Y - 16 - 280).max(80);
            self.font.draw_text_box_centered(canvas, SHELF_MAIN_X, 280, SHELF_MAIN_R - SHELF_MAIN_X, area_h, msg, 34, 85);
        } else {
            for i in 0..SHELF_LIB_ROWS {
                let idx = self.shelf_page * SHELF_LIB_ROWS + i;
                if idx >= books.len() { break; }
                let b = books[idx].clone();
                let y = SHELF_LIB_Y0 + i as i32 * SHELF_LIB_STEP;
                draw_ui_card(canvas, SHELF_MAIN_X, y, SHELF_MAIN_R - SHELF_MAIN_X, SHELF_LIB_ROW_H, G_BORDER, 2.0);
                let pct = self.book_percent(&b);
                if pct > 0 && pct < 100 {
                    canvas.fill_round_rect(SHELF_MAIN_X + 6, y + 24, 6, SHELF_LIB_ROW_H - 48, 3, G_INK);
                }
                self.draw_cover_box(canvas, SHELF_MAIN_X + 24, y + 32, 84, 116, &b);
                let tx = SHELF_MAIN_X + 128;
                let bt = b.title.clone();
                let title = fit_text(&mut self.font, &bt, FS_ITEM, 590);
                self.font.draw_text(canvas, tx, y + 24, &title, FS_ITEM, G_INK);
                let cat_s = if b.category.trim().is_empty() { "未分类".to_string() } else { truncate(b.category.trim(), 12) };
                let author = if b.author.trim().is_empty() { String::new() } else { format!("{} · ", truncate(b.author.trim(), 14)) };
                let meta_raw = format!("{}{} · {} · {} 章", author, cat_s, book_type_label(&b), b.chapter_count);
                let meta = fit_text(&mut self.font, &meta_raw, FS_META, 590);
                self.font.draw_text(canvas, tx, y + 78, &meta, FS_META, G_MUTED);
                let bar_w = 210i32;
                let bar_y = y + 140;
                canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
                canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
                let plabel = if pct >= 100 { "已读完".to_string() } else if pct > 0 { format!("已读 {}%", pct) } else { "未读".to_string() };
                self.ui_font.draw_text(canvas, tx + bar_w + 14, bar_y - 8, &plabel, FS_META, G_MUTED);
                if !b.collection.trim().is_empty() {
                    let cx0 = tx + bar_w + 126;
                    let cw = 150i32;
                    canvas.fill_round_rect(cx0, y + 120, cw, 40, 20, 255);
                    canvas.stroke_round_rect(cx0, y + 120, cw, 40, 20, 2.0, G_BORDER_SOFT);
                    let raw = format!("收藏夹：{}", b.collection.trim());
                    let lbl = fit_text(&mut self.font, &raw, 20, cw - 20);
                    self.font.draw_text_ink_left_center_y(canvas, cx0 + 12, y + 140, &lbl, 20, G_MUTED);
                }
                self.draw_star_icon(canvas, 1172, y + 50, 22, b.favorite);
                self.draw_button(canvas, 1064, y + 146, 132, 50, "阅读", FS_META, true);
            }
        }
        // 底部操作栏：导入书籍在最左，上一页/下一页在最右，页码居中，统一距导航栏 24px
        self.draw_button(canvas, SHELF_MAIN_X, BOTTOM_ROW_Y, 216, BOTTOM_ROW_H, "导入书籍", FS_META, false);
        let next_x = SHELF_MAIN_R - 184;
        let prev_x = next_x - 16 - 184;
        self.draw_button(canvas, prev_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "上一页", FS_META, false);
        self.draw_button(canvas, next_x, BOTTOM_ROW_Y, 184, BOTTOM_ROW_H, "下一页", FS_META, false);
        let info = format!("第 {} / {} 页", self.shelf_page + 1, pages);
        let iw = self.font.text_width(&info, 24) as i32;
        // 在「导入书籍」与「上一页」之间居中，避免贴近右侧翻页按钮
        let center_x = (SHELF_MAIN_X + 216 + prev_x) / 2;
        self.font.draw_text_ink_left_center_y(canvas, center_x - iw / 2, BOTTOM_ROW_Y + BOTTOM_ROW_H / 2, &info, 24, G_MUTED);
    }

    pub(crate) fn tap_shelf_lib(&mut self, x: i32, y: i32) {
        // 搜索框 / 清空
        if y >= 122 && y <= 194 && x >= SHELF_MAIN_X && x <= SHELF_MAIN_R {
            if !self.shelf_search.trim().is_empty() && x >= SHELF_MAIN_R - 110 {
                self.shelf_search.clear();
                self.shelf_page = 0;
                self.flash = true;
                return;
            }
            self.ime.clear();
            self.open_keyboard(KeyboardTarget::ShelfSearch);
            return;
        }
        // 排序 / 筛选 / 管理
        if y >= 208 && y <= 272 {
            if x >= SHELF_MAIN_X && x < 604 {
                self.shelf_sheet = Some(ShelfSheet::Sort);
                self.flash = true;
                return;
            }
            if x >= 620 && x < 850 {
                self.shelf_sheet = Some(ShelfSheet::Filter);
                self.flash = true;
                return;
            }
            if x >= SHELF_MAIN_R - 160 && x <= SHELF_MAIN_R {
                self.shelf_sheet = Some(ShelfSheet::Tools);
                self.flash = true;
                return;
            }
        }
        // 左侧分类栏
        if x < SHELF_CAT_W {
            if y < 124 { return; }
            let base = self.shelf_lib_base();
            let items = self.shelf_sidebar_items(&base);
            for (iy, ih, kind, name, _label, _n) in items {
                if y >= iy && y < iy + ih {
                    match kind {
                        0 | 1 | 2 | 3 | 4 => {
                            self.shelf_cat_kind = kind;
                            self.shelf_cat_name = if kind == 3 { name } else { String::new() };
                            self.shelf_page = 0;
                            self.shelf_sheet = None;
                            self.message.clear();
                            self.flash = true;
                        }
                        5 => {
                            self.shelf_sheet = Some(ShelfSheet::Tools);
                            self.flash = true;
                        }
                        _ => {}
                    }
                    return;
                }
            }
            return;
        }
        // 底部操作栏：导入书籍在最左，上一页/下一页在最右
        if y >= BOTTOM_ROW_Y && y < BOTTOM_ROW_Y + BOTTOM_ROW_H {
            if x >= SHELF_MAIN_X && x < SHELF_MAIN_X + 216 {
                self.open_library();
                return;
            }
            let next_x = SHELF_MAIN_R - 184;
            let prev_x = next_x - 16 - 184;
            if x >= prev_x && x < prev_x + 184 {
                if self.shelf_page > 0 {
                    self.shelf_page -= 1;
                    self.flash = true;
                }
                return;
            }
            if x >= next_x && x < next_x + 184 {
                let pages = self.shelf_lib_page_count();
                if self.shelf_page + 1 < pages {
                    self.shelf_page += 1;
                    self.flash = true;
                }
                return;
            }
        }
        // 列表行
        if let Some(row) = self.shelf_lib_row_at(x, y) {
            let books = self.shelf_lib_books();
            let idx = self.shelf_page * SHELF_LIB_ROWS + row;
            if let Some(b) = books.get(idx).cloned() {
                let top = SHELF_LIB_Y0 + row as i32 * SHELF_LIB_STEP;
                if x >= 1136 && x < 1208 && y >= top + 20 && y < top + 84 {
                    self.toggle_favorite(&b.id);
                    return;
                }
                self.open_book(&b.id);
            }
        }
    }

    fn render_shelf_sheet(&mut self, canvas: &mut Canvas) {
        let Some(sheet) = self.shelf_sheet.clone() else { return; };
        canvas.fill_rect(0, SHELF_SHEET_TOP, SCREEN_W as i32, NAV_Y - SHELF_SHEET_TOP, 255);
        canvas.fill_rect(0, SHELF_SHEET_TOP, SCREEN_W as i32, 3, 170);
        let mut title = match &sheet {
            ShelfSheet::Sort => "排序".to_string(),
            ShelfSheet::Filter => "筛选".to_string(),
            ShelfSheet::Actions(_) => "管理书籍".to_string(),
            ShelfSheet::Collection(_) => "选择收藏夹".to_string(),
            ShelfSheet::Category(_) => "选择分类".to_string(),
            ShelfSheet::Tools => "书库管理".to_string(),
        };
        if let ShelfSheet::Actions(id) = &sheet {
            if let Some(b) = self.books.iter().find(|b| &b.id == id) {
                title = format!("《{}》", truncate(&b.title, 16));
            }
        }
        let t = title.clone();
        self.font.draw_text(canvas, 56, SHELF_SHEET_TOP + 26, &t, 34, G_INK);
        self.draw_button(canvas, SCREEN_W as i32 - 56 - 160, SHELF_SHEET_TOP + 18, 160, 60, "取消", FS_META, false);
        let rows_y = SHELF_SHEET_TOP + SHELF_SHEET_HEAD;
        match sheet {
            ShelfSheet::Sort => {
                for (i, opt) in SHELF_SORTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, SCREEN_W as i32 - 112, 88, opt, i as u8 == self.shelf_sort);
                }
            }
            ShelfSheet::Filter => {
                let colw = 560;
                for (i, opt) in SHELF_STATUS_OPTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, colw, 88, opt, i as u8 == self.shelf_status);
                }
                for (i, opt) in SHELF_FMT_OPTS.iter().enumerate() {
                    self.draw_sheet_row(canvas, 660, rows_y + i as i32 * SHELF_SHEET_ROW, colw, 88, opt, i as u8 == self.shelf_fmt);
                }
            }
            ShelfSheet::Actions(id) => {
                let fav = self.books.iter().find(|b| b.id == id).map(|b| b.favorite).unwrap_or(false);
                let items = [if fav { "取消喜爱" } else { "喜爱" }, "收藏夹…", "分类…", "移出书架"];
                for (i, lab) in items.iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, SCREEN_W as i32 - 112, 88, lab, false);
                }
            }
            ShelfSheet::Collection(id) => {
                let cur = self.books.iter().find(|b| b.id == id).map(|b| b.collection.clone()).unwrap_or_default();
                let mut items: Vec<(String, bool)> = vec![("不收藏".to_string(), cur.trim().is_empty())];
                for c in self.config.lib_collections.clone() {
                    items.push((c.clone(), cur == c));
                }
                items.push(("＋ 新建收藏夹…".to_string(), false));
                for (i, (lab, sel)) in items.iter().enumerate() {
                    if i >= 10 { break; }
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, SCREEN_W as i32 - 112, 88, lab, *sel);
                }
            }
            ShelfSheet::Category(id) => {
                let cur = self.books.iter().find(|b| b.id == id).map(|b| b.category.clone()).unwrap_or_default();
                let mut items: Vec<(String, bool)> = vec![("未分类".to_string(), cur.trim().is_empty())];
                for c in self.config.lib_categories.clone() {
                    items.push((c.clone(), cur == c));
                }
                items.push(("＋ 新建分类…".to_string(), false));
                for (i, (lab, sel)) in items.iter().enumerate() {
                    if i >= 10 { break; }
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, SCREEN_W as i32 - 112, 88, lab, *sel);
                }
            }
            ShelfSheet::Tools => {
                for (i, lab) in ["新建分类…", "新建收藏夹…"].iter().enumerate() {
                    self.draw_sheet_row(canvas, 56, rows_y + i as i32 * SHELF_SHEET_ROW, SCREEN_W as i32 - 112, 88, lab, false);
                }
            }
        }
    }

    pub(crate) fn tap_shelf_sheet(&mut self, x: i32, y: i32) {
        let Some(sheet) = self.shelf_sheet.clone() else { return; };
        if y < SHELF_SHEET_TOP {
            self.shelf_sheet = None;
            self.flash = true;
            return;
        }
        if y >= SHELF_SHEET_TOP + 18 && y <= SHELF_SHEET_TOP + 78 && x >= SCREEN_W as i32 - 56 - 160 && x <= SCREEN_W as i32 - 56 {
            self.shelf_sheet = None;
            self.flash = true;
            return;
        }
        let rows_y = SHELF_SHEET_TOP + SHELF_SHEET_HEAD;
        if y < rows_y { return; }
        let row = ((y - rows_y) / SHELF_SHEET_ROW) as usize;
        match sheet {
            ShelfSheet::Sort => {
                if row < SHELF_SORTS.len() {
                    self.shelf_sort = row as u8;
                    self.shelf_page = 0;
                    self.shelf_sheet = None;
                    self.flash = true;
                }
            }
            ShelfSheet::Filter => {
                if x < 640 {
                    if row < SHELF_STATUS_OPTS.len() { self.shelf_status = row as u8; }
                } else if row < SHELF_FMT_OPTS.len() {
                    self.shelf_fmt = row as u8;
                }
                self.shelf_page = 0;
                self.shelf_sheet = None;
                self.flash = true;
            }
            ShelfSheet::Actions(id) => {
                match row {
                    0 => { self.toggle_favorite(&id); self.shelf_sheet = None; }
                    1 => { self.shelf_sheet = Some(ShelfSheet::Collection(id)); }
                    2 => { self.shelf_sheet = Some(ShelfSheet::Category(id)); }
                    3 => {
                        let title = self.books.iter().find(|b| b.id == id).map(|b| format!("删除《{}》？", truncate(&b.title, 18))).unwrap_or_else(|| "移出书架？".to_string());
                        self.shelf_sheet = None;
                        self.dialog = Some(Dialog { text: title, detail: "仅从书架移除，不会删除原文件".to_string(), action: DialogAction::DeleteBook(id) });
                        self.flash = true;
                    }
                    _ => {}
                }
            }
            ShelfSheet::Collection(id) => {
                let n = self.config.lib_collections.len();
                if row == 0 {
                    self.assign_collection(&id, "");
                    self.shelf_sheet = None;
                } else if row <= n {
                    let c = self.config.lib_collections[row - 1].clone();
                    self.assign_collection(&id, &c);
                    self.shelf_sheet = None;
                } else if row == n + 1 {
                    self.shelf_new_kind = 2;
                    self.shelf_new_book = id;
                    self.shelf_sheet = None;
                    self.ime.clear();
                    self.open_keyboard(KeyboardTarget::ShelfNewCol);
                }
            }
            ShelfSheet::Category(id) => {
                let n = self.config.lib_categories.len();
                if row == 0 {
                    self.assign_category(&id, "");
                    self.shelf_sheet = None;
                } else if row <= n {
                    let c = self.config.lib_categories[row - 1].clone();
                    self.assign_category(&id, &c);
                    self.shelf_sheet = None;
                } else if row == n + 1 {
                    self.shelf_new_kind = 1;
                    self.shelf_new_book = id;
                    self.shelf_sheet = None;
                    self.ime.clear();
                    self.open_keyboard(KeyboardTarget::ShelfNewCat);
                }
            }
            ShelfSheet::Tools => {
                match row {
                    0 => {
                        self.shelf_new_kind = 3;
                        self.shelf_new_book.clear();
                        self.shelf_sheet = None;
                        self.ime.clear();
                        self.open_keyboard(KeyboardTarget::ShelfNewCat);
                    }
                    1 => {
                        self.shelf_new_kind = 4;
                        self.shelf_new_book.clear();
                        self.shelf_sheet = None;
                        self.ime.clear();
                        self.open_keyboard(KeyboardTarget::ShelfNewCol);
                    }
                    _ => {}
                }
            }
        }
    }

    fn render_shelf(&mut self, canvas: &mut Canvas) {
        let books = self.shelf_books();
        // 顶部右侧：仅三横菜单图标，右边缘与 56px 版心对齐（替代原搜索按钮）
        let isz = 44i32;
        draw_icon(canvas, Icon::Menu, SCREEN_W as i32 - 56 - isz, SHELF_CHIP_Y + (SHELF_CHIP_H - isz) / 2, isz, 0);
        // 筛选胶囊：在读 / 书库
        let mut cx = 56i32;
        for (label, filter) in SHELF_FILTERS.iter() {
            let tw = self.ui_font.text_width(label, FS_ITEM) as i32;
            let cw = tw + 56;
            let on = self.shelf_filter == *filter;
            let cr = Canvas::ui_radius(cw, SHELF_CHIP_H);
            if on {
                canvas.fill_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, 0);
                self.draw_centered_text(canvas, cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, label, FS_BUTTON, 255);
            } else {
                canvas.fill_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, G_SURFACE_ALT);
                canvas.stroke_round_rect(cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, cr, 3.0, 170);
                self.draw_centered_text(canvas, cx, SHELF_CHIP_Y, cw, SHELF_CHIP_H, label, FS_BUTTON, 68);
            }
            cx += cw + 14;
        }
        if self.shelf_filter == 0 {
            self.render_shelf_lib(canvas);
            self.render_nav(canvas, 0);
            return;
        }
        if books.is_empty() {
            let (t1, t2, t3) = if self.books.is_empty() {
                ("书架为空", "把 TXT / EPUB / HTML / MOBI / AZW3 放到 /mnt/us/books，", "或点击下方「导入书籍 / Web 传书」开始。")
            } else {
                ("这个分类下没有书", "切换上方『在读 / 书库』查看其他书籍。", "或点击下方快捷入口导入 / 使用 Web 传书。")
            };
            draw_ui_card(canvas, 56, 220, SCREEN_W as i32 - 112, 230, G_BORDER, 2.0);
            self.draw_empty_state(canvas, 56, 220, SCREEN_W as i32 - 112, 230, t1, &format!("{}\n{}", t2, t3), G_INK, G_MUTED);
            self.render_shelf_quick_cards(canvas, self.shelf_quick_y(0));
        } else {
            let per_page = SHELF_PER_PAGE;
            if self.config.shelf_style == 1 {
                let max_page = books.len().saturating_sub(1) / per_page;
                if self.shelf_page > max_page { self.shelf_page = max_page; }
                self.render_shelf_list(canvas, &books, per_page);
            } else {
            // 继续阅读大卡片（取最近阅读）
            let hero = &books[0];
            self.render_shelf_hero(canvas, hero);
            // 分区标题 + 页码（hero 已占用第一本，网格从 books[1..] 开始，避免重复）
            let grid_books = &books[1..];
            let max_page = if grid_books.is_empty() { 0 } else { (grid_books.len() - 1) / per_page };
            if self.shelf_page > max_page { self.shelf_page = max_page; }
            self.ui_font.draw_text(canvas, 56, SHELF_SECTION_Y, "最近阅读", FS_H2, 0);
            if max_page > 0 {
                let page_s = format!("{}/{}", self.shelf_page + 1, max_page + 1);
                let mw = self.ui_font.text_width(&page_s, FS_META) as i32;
                self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - mw, SHELF_SECTION_Y + 6, &page_s, FS_META, G_MUTED_SOFT);
            }
            if grid_books.is_empty() {
                let qy = self.shelf_quick_y(books.len());
                let area_h = (qy - 16 - SHELF_GRID_TOP).max(60);
                self.ui_font.draw_text_box_centered(canvas, 56, SHELF_GRID_TOP, SCREEN_W as i32 - 112, area_h, "暂无其他书籍，可通过下方快捷入口导入或传书", FS_BODY, G_MUTED);
            } else {
                // 4 列 × 2 行卡片式网格：浅灰圆角卡片（170 灰 3px 描边 + 竖排格式标签 + 白色封面衬底 + 两行书名 + 细进度条）
                for (i, b) in grid_books.iter().skip(self.shelf_page * per_page).take(per_page).enumerate() {
                    let col = (i % SHELF_COLS) as i32; let row = (i / SHELF_COLS) as i32;
                    let x = SHELF_MARGIN_X + col * (SHELF_COVER_W + SHELF_GAP_X);
                    let y = SHELF_GRID_TOP + row * SHELF_ROW_H;
                    self.render_shelf_card(canvas, x, y, b);
                }
            }
            }
            if books.len() <= 1 {
                self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len()));
            }
        }
        let status = self.import_label().unwrap_or_else(|| if self.message.is_empty() { String::new() } else { truncate(&self.message, 40) });
        if !status.is_empty() {
            self.font.draw_text(canvas, 56, NAV_Y - 40, &status, FS_META, G_MUTED_SOFT);
        }
        self.render_nav(canvas, 0);
    }


    fn hero_progress_info(&self, hero: &Book) -> (i32, String, String) {
        let pct = self.book_percent(hero);
        let chap = hero.progress.chapter.min(hero.chapter_count.saturating_sub(1));
        let author = {
            let a = hero.author.trim();
            if a.is_empty() { "未知作者".to_string() } else { truncate(a, 12) }
        };
        let meta = format!("{} · 读至 第 {} 章", author, chap + 1);
        let foot = format!("已读 {}% · 共 {} 章", pct, hero.chapter_count);
        (pct, meta, foot)
    }

    fn draw_hero_btn(&mut self, canvas: &mut Canvas, pbx: i32, pby: i32) {
        let br = Canvas::ui_radius(240, 62);
        canvas.fill_round_rect(pbx, pby, 240, 62, br, 0);
        let isz = 36i32; let gap = 10i32;
        let icon_left = (8.0f32 / 24.0 * isz as f32).round() as i32;
        let icon_w = (11.0f32 / 24.0 * isz as f32).round() as i32;
        let (_, iw, _, _) = self.ui_font.measure_ink("继续阅读", FS_BUTTON);
        let ink_left = pbx + (240 - (icon_w + gap + iw)) / 2;
        let cy = pby + 31;
        draw_icon(canvas, Icon::Play, ink_left - icon_left, cy - isz / 2, isz, 255);
        self.ui_font.draw_text_ink_left_center_y(canvas, ink_left + icon_w + gap, cy, "继续阅读", FS_BUTTON, 255);
    }

    /// 继续阅读大卡片：封面底边、「已读」文字底边与继续阅读按钮底边统一对齐；
    /// 标题限制在按钮左侧宽度内，作者始终显示；封面右下角用白色磁贴标注格式。
    fn render_shelf_hero(&mut self, canvas: &mut Canvas, hero: &Book) {
        let hx = 56i32; let hy = SHELF_HERO_Y; let hw = SCREEN_W as i32 - 112; let hh = SHELF_HERO_H;
        canvas.fill_round_rect(hx, hy, hw, hh, Canvas::ui_radius(hw, hh), G_SURFACE_ALT);
        canvas.stroke_round_rect(hx, hy, hw, hh, Canvas::ui_radius(hw, hh), 3.0, 170);
        let base_y = hy + hh - 26;
        let cover_top = base_y - 166;
        self.draw_hero_cover(canvas, hx + 26, cover_top, 118, 166, hero);
        let tx = hx + 26 + 118 + 26;
        let pbx = hx + hw - 26 - 240;
        let pby = base_y - 62;
        let text_w = (pbx - 26 - tx).max(200);
        let (pct, meta, foot) = self.hero_progress_info(hero);
        let meta = fit_text(&mut self.font, &meta, FS_BODY, text_w);
        let title_size = 40u32;
        let title_lines = wrap_title_2(&mut self.font, &hero.title, title_size, text_w);
        let title_step = 36i32;
        let (_, _, title_min_y, _) = self.font.measure_ink(&title_lines[0], title_size);
        let title_sz = (title_size as f32 * self.font.scale).round() as i32;
        // 按字形墨迹顶边对齐封面顶边（draw_text 的 line_top 含字体上留白）
        let title_top = cover_top - (title_sz + title_min_y);
        let foot_sz = (FS_META as f32 * self.ui_font.scale).round() as i32;
        let (_, _, foot_min_y, foot_max_y) = self.ui_font.measure_ink(&foot, FS_META);
        let foot_y = base_y - foot_sz - foot_max_y;
        // 作者行与已读行到进度条的墨迹间距保持一致
        let gap = 6i32;
        let bar_h = 8i32;
        let bar_y = foot_y + foot_sz + foot_min_y - gap - bar_h;
        let meta_sz = (FS_BODY as f32 * self.font.scale).round() as i32;
        let (_, _, _, meta_max_y) = self.font.measure_ink(&meta, FS_BODY);
        let meta_y = bar_y - gap - meta_sz - meta_max_y;
        for (i, line) in title_lines.iter().enumerate() {
            self.font.draw_text(canvas, tx, title_top + i as i32 * title_step, line, title_size, 0);
        }
        self.font.draw_text(canvas, tx, meta_y, &meta, FS_BODY, G_MUTED_SOFT);
        canvas.fill_rect(tx, bar_y, text_w, bar_h, G_SUNK);
        canvas.fill_rect(tx, bar_y, (text_w as f32 * pct as f32 / 100.0).round() as i32, bar_h, G_INK);
        self.ui_font.draw_text(canvas, tx, foot_y, &foot, FS_META, G_MUTED_SOFT);
        self.draw_hero_btn(canvas, pbx, pby);
    }

    /// 续读卡片封面：复用封面/占位图，右下角叠加白色圆角格式磁贴（替代黑底胶囊）。
    fn draw_hero_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, book: &Book) {
        // 白色衬底托住封面，浅色封面与无封面占位在浅灰卡片上仍有清晰边界
        canvas.fill_round_rect(x - 6, y - 6, w + 12, h + 12, 12, 255);
        self.draw_cover_image(canvas, x, y, w, h, book, None);
        let label = book_type_label(book).to_uppercase();
        let fs = 16u32;
        let (_, ink_w, _, _) = self.ui_font.measure_ink(&label, fs);
        let tw = (ink_w + 14).max(40);
        let th = 26i32;
        let margin = 6i32;
        let bx = x + w - margin - tw;
        let by = y + h - margin - th;
        canvas.fill_round_rect(bx, by, tw, th, 6, 255);
        canvas.stroke_round_rect(bx, by, tw, th, 6, 2.0, G_BORDER);
        self.ui_font.draw_text_ink_left_center_y(canvas, bx + (tw - ink_w) / 2, by + th / 2, &label, fs, 0);
    }

    fn render_shelf_quick_cards(&mut self, canvas: &mut Canvas, y: i32) {
        let web_on = self.web.is_some();
        let web_sub = if web_on { format!("已开启 · 端口 {}", self.web_port()) } else { "点击开启 · 浏览器无线传书".to_string() };
        let cards = [
            (SHELF_QUICK_X1, Icon::Plus, "导入书籍".to_string(), "本地书库 · /mnt/us/books".to_string()),
            (SHELF_QUICK_X2, Icon::WifiOn, "Web 传书".to_string(), web_sub),
        ];
        for (x, icon, title, sub) in cards {
            draw_ui_card(canvas, x, y, SHELF_QUICK_W, SHELF_QUICK_H, G_BORDER, 2.0);
            let iy = y + (SHELF_QUICK_H - 72) / 2;
            canvas.fill_round_rect(x + 24, iy, 72, 72, 16, G_SURFACE_ALT);
            draw_icon(canvas, icon, x + 24 + 20, iy + 20, 32, 0);
            self.ui_font.draw_text(canvas, x + 116, y + 34, &title, FS_H2, G_INK);
            self.ui_font.draw_text(canvas, x + 116, y + 96, &sub, FS_META, G_MUTED);
            draw_icon(canvas, Icon::ChevronRight, x + SHELF_QUICK_W - 48, y + (SHELF_QUICK_H - 28) / 2, 28, 153);
        }
    }

    fn render_shelf_list(&mut self, canvas: &mut Canvas, books: &[Book], per_page: usize) {
        for (i, b) in books.iter().skip(self.shelf_page * per_page).take(per_page).enumerate() {
            let y = SHELF_LIST_TOP + i as i32 * SHELF_LIST_STEP;
            draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, SHELF_LIST_ROW_H, G_BORDER, 2.0);
            self.draw_cover_box(canvas, 76, y + 18, 84, 112, b);
            let tx = 184;
            let title = fit_text(&mut self.font, &b.title, FS_ITEM, 760);
            self.font.draw_text(canvas, tx, y + 20, &title, FS_ITEM, 0);
            let pct = self.book_percent(b);
            let raw_meta = if b.author.trim().is_empty() {
                format!("{} · {} 章", book_type_label(b), b.chapter_count)
            } else {
                format!("{} · {} · {} 章", truncate(b.author.trim(), 16), book_type_label(b), b.chapter_count)
            };
            let meta = fit_text(&mut self.font, &raw_meta, FS_META, 780);
            self.font.draw_text(canvas, tx, y + 64, &meta, FS_META, G_MUTED);
            let bar_w = 560i32;
            let bar_y = y + 112;
            canvas.fill_rect(tx, bar_y, bar_w, 8, G_SUNK);
            canvas.fill_rect(tx, bar_y, (bar_w as f32 * pct as f32 / 100.0).round() as i32, 8, G_INK);
            let pct_s = format!("{}%", pct);
            let pw = self.ui_font.text_width(&pct_s, FS_BODY) as i32;
            self.ui_font.draw_text(canvas, SCREEN_W as i32 - 112 - pw, y + 50, &pct_s, FS_BODY, G_INK);
            let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
            let chap_s = format!("第 {}/{} 章", chap + 1, b.chapter_count.max(1));
            let cw = self.ui_font.text_width(&chap_s, FS_META) as i32;
            self.ui_font.draw_text(canvas, SCREEN_W as i32 - 112 - cw, y + 98, &chap_s, FS_META, G_MUTED_SOFT);
            draw_icon(canvas, Icon::ChevronRight, SCREEN_W as i32 - 94, y + 60, 28, 153);
        }
    }

    fn render_shelf_menu(&mut self, canvas: &mut Canvas) {
        let x = SHELF_MENU_X;
        let y = SHELF_MENU_Y;
        let h = SHELF_MENU_PAD * 2 + SHELF_MENU_ROWS as i32 * SHELF_MENU_ROW_H;
        draw_ui_card(canvas, x, y, SHELF_MENU_W, h, G_BORDER, 2.0);
        let web_on = self.web.is_some();
        let items: [(&str, String); 7] = [
            ("书架样式", if self.config.shelf_style == 1 { "列表".to_string() } else { "网格封面".to_string() }),
            ("夜间模式", if self.config.dark_mode { "开".to_string() } else { "关".to_string() }),
            ("Web 服务", if web_on { format!("开启 · 端口 {}", self.web_port()) } else { "关闭".to_string() }),
            ("书源管理", format!("{} 个", self.sources.len())),
            ("本地书库", "导入 / 管理".to_string()),
            ("重新扫描", "刷新当前书架".to_string()),
            ("退出软件", "返回系统界面".to_string()),
        ];
        for (i, (title, value)) in items.iter().enumerate() {
            let ry = y + SHELF_MENU_PAD + i as i32 * SHELF_MENU_ROW_H;
            self.ui_font.draw_text(canvas, x + 28, ry + 28, title, FS_BODY, G_INK);
            let vw = self.ui_font.text_width(value, FS_META) as i32;
            self.ui_font.draw_text(canvas, x + SHELF_MENU_W - 28 - vw, ry + 31, value, FS_META, G_MUTED);
            if i + 1 < SHELF_MENU_ROWS {
                canvas.fill_rect(x + 24, ry + SHELF_MENU_ROW_H - 3, SHELF_MENU_W - 48, 2, G_BORDER_SOFT);
            }
        }
    }

    pub(crate) fn tap_shelf_menu(&mut self, x: i32, y: i32) {
        let rx = x - SHELF_MENU_X;
        let ry = y - (SHELF_MENU_Y + SHELF_MENU_PAD);
        if rx >= 0 && rx < SHELF_MENU_W && ry >= 0 {
            let row = (ry / SHELF_MENU_ROW_H) as usize;
            if row < SHELF_MENU_ROWS {
                match row {
                    0 => {
                        self.config.shelf_style = if self.config.shelf_style == 1 { 0 } else { 1 };
                        self.store.save_config(&self.config);
                        self.shelf_page = 0;
                        self.message.clear();
                        self.flash = false;
                    }
                    1 => {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.store.save_config(&self.config);
                        self.message.clear();
                        self.flash = false;
                    }
                    2 => {
                        self.toggle_web_service();
                    }
                    3 => {
                        self.shelf_menu = false;
                        self.open_sources_screen();
                    }
                    4 => {
                        self.open_library();
                    }
                    5 => {
                        self.shelf_menu = false;
                        self.scan_import_async(false, false);
                        self.flash = true;
                    }
                    6 => {
                        self.shelf_menu = false;
                        self.dialog = Some(Dialog { text: "退出 legado-kindle？".to_string(), detail: "退出后会回到系统界面，阅读进度已自动保存".to_string(), action: DialogAction::Exit });
                        self.flash = false;
                    }
                    _ => {}
                }
                return;
            }
        }
        self.shelf_menu = false;
        self.flash = false;
    }

    fn web_port(&self) -> u16 {
        std::env::var("LEGADO_WEB_PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(self.config.web_port)
    }

    pub(crate) fn toggle_web_service(&mut self) {
        if let Some(mut w) = self.web.take() {
            w.stop();
            self.config.web_enabled = false;
            self.store.save_config(&self.config);
            self.message = "Web 服务已关闭".to_string();
        } else {
            let port = self.web_port();
            match crate::web::start(&self.store, port) {
                Some(w) => {
                    self.web = Some(w);
                    self.config.web_enabled = true;
                    self.store.save_config(&self.config);
                    self.message = format!("Web 服务已开启：端口 {}", port);
                }
                None => {
                    self.message = "Web 服务开启失败（端口可能被占用）".to_string();
                }
            }
        }
        self.flash = false;
    }

    fn render_library(&mut self, canvas: &mut Canvas) {
        let all_files = self.lib_files_cached();
        let entries = self.lib_filter_files(&all_files);
        let pages = ((entries.len() + LIB_ROWS - 1) / LIB_ROWS).max(1);
        if self.lib_page >= pages { self.lib_page = pages - 1; }
        self.render_header_back(canvas, "书库", &format!("{} 个文件 · 已导入 {} 本", all_files.len(), self.books.len()));
        // 状态筛选 + 管理开关
        self.draw_lib_chips(canvas, &LIB_STATUS_FILTERS, LIB_STATUS_Y, self.lib_status);
        let toggle = if self.lib_manage { "完成" } else { "管理" };
        self.draw_button(canvas, SCREEN_W as i32 - 56 - 168, LIB_STATUS_Y, 168, LIB_CHIP_H, toggle, FS_BUTTON, self.lib_manage);
        // 格式筛选 + 导入全部 / 全选本页
        self.draw_lib_chips(canvas, &LIB_FORMAT_FILTERS, LIB_FORMAT_Y, self.lib_format);
        if self.lib_manage {
            let start = self.lib_page * LIB_ROWS;
            let page_paths: Vec<String> = entries.iter().skip(start).take(LIB_ROWS).map(|(p, _)| p.display().to_string()).collect();
            let all_sel = !page_paths.is_empty() && page_paths.iter().all(|p| self.lib_selected.contains(p));
            let label = if all_sel { "取消本页" } else { "全选本页" };
            self.draw_button(canvas, SCREEN_W as i32 - 56 - 224, LIB_FORMAT_Y, 224, LIB_CHIP_H, label, FS_BUTTON, false);
        } else {
            let label = if self.import_job.is_some() { "导入中…" } else { "导入全部" };
            self.draw_button(canvas, SCREEN_W as i32 - 56 - 224, LIB_FORMAT_Y, 224, LIB_CHIP_H, label, FS_BUTTON, false);
        }
        // 导入进度 / 操作提示行
        let status = self.import_label().or_else(|| if self.message.is_empty() { None } else { Some(truncate(&self.message, 42)) });
        if let Some(s) = status {
            let col = if self.import_job.is_some() { 0 } else { G_MUTED };
            self.font.draw_text(canvas, 56, 250, &s, FS_BODY, col);
        }
        // 文件列表（仅 /mnt/us/books）
        if entries.is_empty() {
            let area_h = (LIB_PAGER_Y - 290 - 20).max(120);
            if all_files.is_empty() {
                self.draw_empty_state(canvas, 56, 290, SCREEN_W as i32 - 112, area_h, "未找到 TXT / EPUB / HTML / MOBI / AZW3 文件", "请把文件放到 /mnt/us/books/ 后点击「导入全部」", 85, 85);
            } else {
                self.draw_empty_state(canvas, 56, 290, SCREEN_W as i32 - 112, area_h, "这个筛选下没有文件", "切换上方状态或格式筛选查看其他文件", 85, 85);
            }
        } else {
            let current_path = self.import_current_path();
            for i in 0..LIB_ROWS {
                let idx = self.lib_page * LIB_ROWS + i;
                if idx >= entries.len() { break; }
                let (p, done) = entries[idx].clone();
                let ps = p.display().to_string();
                let y = LIB_LIST_TOP + i as i32 * LIB_ROW_STEP;
                draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, LIB_ROW_H, G_BORDER, 2.0);
                let selected = self.lib_selected.contains(&ps);
                let mut tx = 80i32;
                if self.lib_manage {
                    let bx = 78i32; let by = y + (LIB_ROW_H - 40) / 2;
                    if selected {
                        canvas.fill_round_rect(bx, by, 40, 40, 8, 0);
                        draw_icon(canvas, Icon::Check, bx + 6, by + 6, 28, 255);
                    } else {
                        canvas.stroke_round_rect(bx, by, 40, 40, 8, 2.5, G_BORDER);
                    }
                    tx = 140;
                }
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                let fmt = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_uppercase();
                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                let right_w = if self.lib_manage { 24 } else { 24 + 120 + 16 };
                let max_w = SCREEN_W as i32 - 56 - right_w - tx;
                let shown = fit_text(&mut self.font, name, FS_ITEM, max_w);
                self.font.draw_text(canvas, tx, y + 16, &shown, FS_ITEM, if self.lib_manage && !selected { G_MUTED } else { 0 });
                let meta = format!("{} · {} · {}", fmt, human_size(size), if done { "已导入" } else { "未导入" });
                self.ui_font.draw_text(canvas, tx, y + 66, &meta, FS_META, if done { G_MUTED } else { 68 });
                if !self.lib_manage {
                    let importing_this = self.import_job.is_some() && current_path == ps;
                    let label = if importing_this { "导入中" } else if done { "阅读" } else { "导入" };
                    let bx = SCREEN_W as i32 - 56 - 24 - 120;
                    let by = y + (LIB_ROW_H - 52) / 2;
                    let r = Canvas::ui_radius(120, 52);
                    if label == "导入" {
                        canvas.fill_round_rect(bx, by, 120, 52, r, 0);
                        self.draw_centered_text(canvas, bx, by, 120, 52, label, FS_META, 255);
                    } else {
                        canvas.fill_round_rect(bx, by, 120, 52, r, G_SURFACE_ALT);
                        canvas.stroke_round_rect(bx, by, 120, 52, r, 2.0, G_BORDER_SOFT);
                        self.draw_centered_text(canvas, bx, by, 120, 52, label, FS_META, if importing_this { 68 } else { 0 });
                    }
                }
            }
        }
        // 翻页（翻页按钮靠右，页码/信息靠左）
        let lib_next_x = SCREEN_W as i32 - 56 - 340;
        let lib_prev_x = lib_next_x - 16 - 340;
        self.draw_button(canvas, lib_prev_x, LIB_PAGER_Y, 340, 88, "上一页", FS_BUTTON, false);
        self.draw_button(canvas, lib_next_x, LIB_PAGER_Y, 340, 88, "下一页", FS_BUTTON, false);
        let info = format!("第 {} / {} 页 · 共 {} 项", self.lib_page + 1, pages, entries.len());
        self.ui_font.draw_text(canvas, 56, LIB_PAGER_Y + 28, &info, FS_BODY, G_MUTED);
        // 底部管理区
        if self.lib_manage {
            let n = self.lib_selected.len();
            let rm = format!("移出书架 ({})", n);
            let del = format!("删除文件 ({})", n);
            self.draw_button(canvas, 56, LIB_ACTION_Y, 560, LIB_ACTION_H, &rm, FS_BUTTON, n > 0);
            self.draw_button(canvas, 656, LIB_ACTION_Y, 560, LIB_ACTION_H, &del, FS_BUTTON, n > 0);
        } else {
            self.draw_button(canvas, 56, LIB_ACTION_Y, 360, LIB_ACTION_H, "清理失效书架", FS_BUTTON, false);
            self.ui_font.draw_text(canvas, 456, LIB_ACTION_Y + 12, "轻点文件：未导入后台导入，已导入直接阅读", FS_META, G_MUTED);
            self.ui_font.draw_text(canvas, 456, LIB_ACTION_Y + 48, "长按文件可删除 · 右上「管理」可批量操作", FS_META, G_MUTED);
        }
        self.ui_font.draw_text(canvas, 56, 1436, &format!("书库目录：{}", LIB_DIR), FS_META, G_MUTED_SOFT);
        self.render_nav(canvas, 0);
    }

    fn render_discover(&mut self, canvas: &mut Canvas) {
        if self.discover_source_picker { self.render_discover_picker(canvas, true); return; }
        if self.discover_kind_picker { self.render_discover_picker(canvas, false); return; }

        // 顶部：标题 + 右侧书源胶囊（标题与其他页面统一 FS_H1）
        self.ui_font.draw_text(canvas, 56, 18, "发现", FS_H1, G_INK);
        let (px, py, pw, ph) = self.discover_source_pill_rect();
        let pill_r = ph / 2;
        canvas.fill_round_rect(px, py, pw, ph, pill_r, 255);
        canvas.stroke_round_rect(px, py, pw, ph, pill_r, 2.0, G_BORDER_SOFT);
        let pcy = py + ph / 2;
        let src_label = "书源";
        let slw = self.ui_font.text_width(src_label, FS_META) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, px + 24, pcy, src_label, FS_META, G_MUTED);
        let src_name = if self.explore_source_name.trim().is_empty() { "选择书源" } else { self.explore_source_name.trim() };
        let src_fit = fit_text(&mut self.font, src_name, FS_BODY, 300);
        self.font.draw_text_ink_left_center_y(canvas, px + 24 + slw + 10, pcy, &src_fit, FS_BODY, G_INK);
        let arrow_x = px + pw - 24 - 20;
        canvas.fill_polygon(&[
            (arrow_x as f32, (pcy - 4) as f32),
            ((arrow_x + 18) as f32, (pcy - 4) as f32),
            ((arrow_x + 9) as f32, (pcy + 7) as f32),
        ], G_MUTED);
        canvas.fill_rect(56, DISC_HEADER_RULE_Y, SCREEN_W as i32 - 112, 2, G_SUNK);

        // 分类 chips：与其他页面筛选胶囊统一 FS_BUTTON / 64px 高
        let bar = self.discover_chip_bar();
        for item in bar.items.iter() {
            let selected = self.explore_kinds.get(item.idx).and_then(|k| k.url.as_deref()).map(|u| u.trim()) == Some(self.explore_kind_url.trim());
            self.draw_discover_chip(canvas, item.x, DISC_CHIP_Y, item.w, DISC_CHIP_H, &item.label, selected);
        }
        if let Some((mx, mw)) = bar.more {
            self.draw_discover_chip_bg(canvas, mx, DISC_CHIP_Y, mw, DISC_CHIP_H, false);
            let more = "更多分类";
            let more_w = self.ui_font.text_width(more, DISC_CHIP_FONT) as i32;
            let total_w = more_w + 6 + 24;
            let tx = mx + (mw - total_w) / 2;
            let ccy = DISC_CHIP_Y + DISC_CHIP_H / 2;
            self.ui_font.draw_text_ink_left_center_y(canvas, tx, ccy, more, DISC_CHIP_FONT, 68);
            draw_icon(canvas, Icon::ChevronRight, tx + more_w + 6, ccy - 12, 24, G_MUTED);
        }

        // 书籍区：空状态或主推书 + 推荐网格
        if self.explore_books.is_empty() {
            let loading = matches!(self.pending.as_ref(), Some(PendingJob::ExploreKinds) | Some(PendingJob::ExploreBooks { .. }))
                || self.message.starts_with("正在加载");
            let (head, sub) = if loading {
                ("正在加载…".to_string(), String::new())
            } else if self.explore_kinds.is_empty() && !self.message.is_empty() {
                ("暂无发现内容".to_string(), self.message.clone())
            } else if !self.message.is_empty() {
                ("暂无书籍".to_string(), self.message.clone())
            } else if self.explore_source_url.is_empty() {
                ("还没有可用的书源".to_string(), "点右上角书源选择书源，或到「我的 → 书源管理」导入".to_string())
            } else {
                ("没有找到书籍".to_string(), "点右上角书源或「更多分类」看看其他内容".to_string())
            };
            let sub = if sub.contains("没有可用的发现书源，请到") { sub.replace("没有可用的发现书源，请到", "没有可用的发现书源\n请到") } else { sub };
            let area_h = (DISC_PAGER_RULE_Y - DISC_HERO_Y - 16).max(120);
            self.draw_empty_state(canvas, 56, DISC_HERO_Y, SCREEN_W as i32 - 112, area_h, &head, &sub, G_MUTED, G_MUTED_SOFT);
        } else {
            let pages = self.discover_local_pages();
            if self.explore_book_page >= pages { self.explore_book_page = pages - 1; }
            let start = self.explore_book_page * DISC_PER_PAGE;
            if let Some(hero) = self.explore_books.get(start).cloned() {
                self.render_discover_hero(canvas, &hero);
            }
            self.render_discover_section(canvas, pages);
            for i in 1..DISC_PER_PAGE {
                let idx = start + i;
                if idx >= self.explore_books.len() { break; }
                let sb = self.explore_books[idx].clone();
                let k = i - 1;
                let col = k % DISC_GRID_COLS;
                let row = k / DISC_GRID_COLS;
                let cx = DISC_CARD_X + col as i32 * (DISC_GRID_CARD_W + DISC_GRID_GAP_X);
                let cy = DISC_GRID_Y + row as i32 * DISC_GRID_STEP_Y;
                self.render_discover_card(canvas, cx, cy, &sb);
            }
        }

        // 分页条
        canvas.fill_rect(56, DISC_PAGER_RULE_Y, SCREEN_W as i32 - 112, 2, G_SUNK);
        let pages = self.discover_local_pages();
        let page = (self.explore_book_page + 1).min(pages);
        let total = self.explore_books.len();
        let label = format!("第 {} / {} 页 · 共 {} 本", page, pages, total);
        let lw = self.ui_font.text_width(&label, FS_BODY) as i32;
        let row_cy = DISC_PAGER_Y + BOTTOM_ROW_H / 2;
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, row_cy, &label, FS_BODY, G_MUTED);
        if !self.message.is_empty() && !self.explore_books.is_empty() {
            let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
            let max_w = (prev_x - 56 - lw - 40).max(80);
            let m = fit_text(&mut self.font, &self.message, FS_META, max_w);
            self.font.draw_text_ink_left_center_y(canvas, 56 + lw + 24, row_cy, &m, FS_META, G_MUTED);
        }
        let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
        let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
        let prev_on = self.explore_book_page > 0;
        let next_on = self.explore_book_page + 1 < pages;
        self.draw_discover_pager_btn(canvas, prev_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "上一页", prev_on);
        self.draw_discover_pager_btn(canvas, next_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "下一页", next_on);
        self.render_nav(canvas, 1);
    }

    /// 顶部书源胶囊矩形（与绘制共用，保证点击区域一致）。
    pub(super) fn discover_source_pill_rect(&mut self) -> (i32, i32, i32, i32) {
        let label = "书源";
        let lw = self.ui_font.text_width(label, FS_META) as i32;
        let name = if self.explore_source_name.trim().is_empty() { "选择书源" } else { self.explore_source_name.trim() };
        let name_fit = fit_text(&mut self.font, name, FS_BODY, 300);
        let nw = self.font.text_width(&name_fit, FS_BODY) as i32;
        let w = 24 + lw + 10 + nw + 10 + 20 + 24;
        let h = DISC_SRC_PILL_H;
        let x = SCREEN_W as i32 - 56 - w;
        let y = (HEADER_H - h) / 2;
        (x, y, w, h)
    }

    /// 分类 chips 自适应布局：按 FS_BUTTON 实际宽度排布，放不下时自动减少可见数量并保留「更多分类」。
    pub(super) fn discover_chip_bar(&mut self) -> DiscoverChipBar {
        let n = self.explore_kinds.len();
        let mut bar = DiscoverChipBar { items: Vec::new(), more: None };
        if n == 0 { return bar; }
        let cur = self.explore_kinds.iter().position(|k| {
            k.url.as_deref().map(|u| u.trim()) == Some(self.explore_kind_url.trim())
        });
        let max_show = DISC_CHIP_VISIBLE;
        let mut cand: Vec<usize> = if n <= max_show { (0..n).collect() } else { (0..max_show).collect() };
        let forced = cur.filter(|&c| n > max_show && c >= max_show);
        if let Some(c) = forced { cand[max_show - 1] = c; }
        let more_w = self.ui_font.text_width("更多分类", DISC_CHIP_FONT) as i32 + 6 + 24 + DISC_CHIP_PAD * 2;
        let limit = DISC_CARD_W - more_w - DISC_CHIP_GAP;
        let mut entries: Vec<(usize, String, i32)> = Vec::new();
        for idx in cand {
            let title = self.explore_kinds.get(idx).map(|k| k.title.clone()).unwrap_or_default();
            let label = fit_text(&mut self.font, &title, DISC_CHIP_FONT, (DISC_CHIP_MAX_W - DISC_CHIP_PAD * 2).max(40));
            let w = (self.font.text_width(&label, DISC_CHIP_FONT) as i32 + DISC_CHIP_PAD * 2).clamp(80, DISC_CHIP_MAX_W);
            entries.push((idx, label, w));
        }
        let mut chosen: Vec<(usize, String, i32)> = Vec::new();
        let mut used = 0i32;
        if let Some(fidx) = forced {
            if let Some(pos) = entries.iter().position(|e| e.0 == fidx) {
                let fw = entries[pos].2;
                for e in entries.iter().take(pos) {
                    let add = if chosen.is_empty() { e.2 } else { DISC_CHIP_GAP + e.2 };
                    if used + add + DISC_CHIP_GAP + fw <= limit {
                        used += add;
                        chosen.push(e.clone());
                    }
                }
                if !chosen.is_empty() { used += DISC_CHIP_GAP; }
                used += fw;
                chosen.push(entries[pos].clone());
            }
        } else {
            for e in entries.iter() {
                let add = if chosen.is_empty() { e.2 } else { DISC_CHIP_GAP + e.2 };
                if used + add <= limit {
                    used += add;
                    chosen.push(e.clone());
                } else { break; }
            }
        }
        if chosen.is_empty() {
            if let Some(e) = entries.first() { chosen.push(e.clone()); }
        }
        let mut x = DISC_CARD_X;
        for (idx, label, w) in chosen {
            bar.items.push(DiscoverChipItem { idx, x, w, label });
            x += w + DISC_CHIP_GAP;
        }
        if bar.items.len() < n { bar.more = Some((x, more_w)); }
        bar
    }

    /// 方案 B 主推书大卡：左封面 + 右侧标签/书名/作者/简介 + 底部操作按钮。
    fn render_discover_hero(&mut self, canvas: &mut Canvas, sb: &OnlineSearchBook) {
        draw_ui_card(canvas, DISC_CARD_X, DISC_HERO_Y, DISC_CARD_W, DISC_HERO_H, G_BORDER_SOFT, 2.0);
        let name = sb.name.clone();
        let author = sb.author.clone();
        let kind = sb.kind.clone().unwrap_or_default();
        let intro = sb.intro.clone().unwrap_or_default();
        let latest = sb.last_chapter.clone().unwrap_or_default();
        let cover_url = sb.cover_url.clone().unwrap_or_default();
        let word_count = sb.word_count.clone().unwrap_or_default();
        self.draw_discover_cover(canvas, DISC_HERO_COVER_X, DISC_HERO_COVER_Y, DISC_HERO_COVER_W, DISC_HERO_COVER_H, &name, &author, &cover_url, true);

        let tx = DISC_HERO_TEXT_X;
        let max_w = DISC_HERO_TEXT_R - tx;
        let tag_h = 38;
        let tag_font = 20;
        let tag_y = DISC_HERO_COVER_Y;
        let label = "编辑精选";
        let tw = self.ui_font.text_width(label, tag_font) as i32;
        let w = tw + 24;
        canvas.fill_round_rect(tx, tag_y, w, tag_h, tag_h / 2, 0);
        self.ui_font.draw_text_ink_left_center_y(canvas, tx + 12, tag_y + tag_h / 2, label, tag_font, 255);
        let tag_x = tx + w + 10;
        let kind = kind.trim().to_string();
        if !kind.is_empty() {
            let avail = max_w - (tag_x - tx);
            if avail >= 70 {
                let kl = fit_text(&mut self.font, &kind, tag_font, (avail.min(280)) - 24);
                let kw = (self.font.text_width(&kl, tag_font) as i32 + 24).min(avail);
                canvas.fill_round_rect(tag_x, tag_y, kw, tag_h, tag_h / 2, 255);
                canvas.stroke_round_rect(tag_x, tag_y, kw, tag_h, tag_h / 2, 2.0, G_SHADOW);
                let lw = self.font.text_width(&kl, tag_font) as i32;
                self.font.draw_text_ink_left_center_y(canvas, tag_x + (kw - lw) / 2, tag_y + tag_h / 2, &kl, tag_font, G_MUTED_SOFT);
            }
        }

        let title_raw = if name.trim().is_empty() { "未命名" } else { name.trim() };
        let title = fit_text(&mut self.font, title_raw, 40, max_w);
        self.font.draw_text(canvas, tx, 276, &title, 40, G_INK);

        let mut meta_parts: Vec<String> = Vec::new();
        if !author.trim().is_empty() { meta_parts.push(author.trim().to_string()); }
        if !word_count.trim().is_empty() { meta_parts.push(word_count.trim().to_string()); }
        if !meta_parts.is_empty() {
            let meta = fit_text(&mut self.font, &meta_parts.join(" · "), FS_BODY, max_w);
            self.font.draw_text(canvas, tx, 332, &meta, FS_BODY, G_MUTED);
        }

        let clean_intro = Self::sanitize_online_text(&intro).replace(['\r', '\n', '\t'], " ").trim().to_string();
        if clean_intro.is_empty() {
            self.font.draw_text(canvas, tx, 378, "暂无简介", FS_BODY, G_MUTED_SOFT);
        } else {
            let mut lines = self.font.wrap_text(&clean_intro, FS_BODY, max_w as usize);
            Self::ellipsize_lines(&mut self.font, &mut lines, 3, FS_BODY, max_w);
            let mut iy = 378;
            for line in lines.iter() {
                self.font.draw_text(canvas, tx, iy, line, FS_BODY, G_MUTED_SOFT);
                iy += 42;
            }
        }

        let by = DISC_HERO_BTN_Y;
        let bh = DISC_HERO_BTN_H;
        self.draw_discover_round_btn(canvas, tx, by, DISC_HERO_PRIMARY_W, bh, "开始阅读", FS_BUTTON, true);
        let in_shelf = self.discover_existing_book_id(sb).is_some();
        let sec_label = if in_shelf { "已在书架" } else { "加入书架" };
        let sx = tx + DISC_HERO_PRIMARY_W + DISC_HERO_BTN_GAP;
        self.draw_discover_round_btn(canvas, sx, by, DISC_HERO_SECONDARY_W, bh, sec_label, FS_BUTTON, false);
        let latest = latest.trim().to_string();
        if !latest.is_empty() {
            let latest_txt = if latest.starts_with("更新至") { latest } else { format!("更新至 {}", latest) };
            let max_latest_w = (DISC_HERO_TEXT_R - (sx + DISC_HERO_SECONDARY_W) - 24).max(80);
            let lf = fit_text(&mut self.font, &latest_txt, FS_META, max_latest_w);
            let lw = self.font.text_width(&lf, FS_META) as i32;
            self.font.draw_text_ink_left_center_y(canvas, DISC_HERO_TEXT_R - lw, by + bh / 2, &lf, FS_META, G_MUTED);
        }
    }

    /// 推荐区标题行：更多推荐 + 页码统计 + 右侧换一批。
    fn render_discover_section(&mut self, canvas: &mut Canvas, pages: usize) {
        let total = self.explore_books.len();
        let page = (self.explore_book_page + 1).min(pages);
        let cy = DISC_SECTION_CY;
        let title = "更多推荐";
        let tw = self.ui_font.text_width(title, FS_H2) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, cy, title, FS_H2, G_INK);
        let meta = format!("第 {} / {} 页 · 共 {} 本", page, pages, total);
        self.ui_font.draw_text_ink_left_center_y(canvas, 56 + tw + 14, cy + 2, &meta, FS_META, G_MUTED);
        let refresh = "换一批";
        let rw = self.ui_font.text_width(refresh, FS_BODY) as i32;
        let icon_sz = 28;
        let total_w = icon_sz + 8 + rw;
        let rx = DISC_CARD_X + DISC_CARD_W - total_w;
        draw_icon(canvas, Icon::Refresh, rx, cy - icon_sz / 2, icon_sz, G_MUTED_SOFT);
        self.ui_font.draw_text_ink_left_center_y(canvas, rx + icon_sz + 8, cy, refresh, FS_BODY, G_MUTED_SOFT);
    }

    /// 推荐小卡：左小封面 + 右书名/标签/作者/两行简介/最新章节。
    fn render_discover_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, sb: &OnlineSearchBook) {
        draw_ui_card(canvas, x, y, DISC_GRID_CARD_W, DISC_GRID_CARD_H, G_SHADOW, 2.0);
        let name = sb.name.clone();
        let author = sb.author.clone();
        let kind = sb.kind.clone().unwrap_or_default();
        let intro = sb.intro.clone().unwrap_or_default();
        let latest = sb.last_chapter.clone().unwrap_or_default();
        let cover_url = sb.cover_url.clone().unwrap_or_default();
        let cx = x + DISC_GRID_CARD_PAD;
        let cy = y + (DISC_GRID_CARD_H - DISC_GRID_COVER_H) / 2;
        self.draw_discover_cover(canvas, cx, cy, DISC_GRID_COVER_W, DISC_GRID_COVER_H, &name, &author, &cover_url, false);
        let tx = x + DISC_GRID_TEXT_OFF;
        let max_w = DISC_GRID_CARD_W - DISC_GRID_TEXT_OFF - DISC_GRID_CARD_PAD;
        let tag_font = 20;
        let kind = kind.trim().to_string();
        let mut tag_label = String::new();
        let mut tag_w = 0i32;
        if !kind.is_empty() {
            tag_label = fit_text(&mut self.font, &kind, tag_font, 120);
            tag_w = self.font.text_width(&tag_label, tag_font) as i32 + 24;
        }
        let title_raw = if name.trim().is_empty() { "未命名" } else { name.trim() };
        let title_max = max_w - if tag_w > 0 { tag_w + 8 } else { 0 };
        let title = fit_text(&mut self.font, title_raw, FS_ITEM, title_max.max(80));
        self.font.draw_text(canvas, tx, y + 14, &title, FS_ITEM, G_INK);
        if tag_w > 0 {
            let title_w = self.font.text_width(&title, FS_ITEM) as i32;
            let tag_x = (tx + title_w + 8).min(tx + max_w - tag_w);
            let tag_y = y + 16;
            let tag_h = 36;
            canvas.fill_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 237);
            canvas.stroke_round_rect(tag_x, tag_y, tag_w, tag_h, tag_h / 2, 2.0, G_SUNK);
            let lw = self.font.text_width(&tag_label, tag_font) as i32;
            self.font.draw_text_ink_left_center_y(canvas, tag_x + (tag_w - lw) / 2, tag_y + tag_h / 2, &tag_label, tag_font, G_INK2);
        }
        if !author.trim().is_empty() {
            let a = fit_text(&mut self.font, author.trim(), FS_META, max_w);
            self.font.draw_text(canvas, tx, y + 56, &a, FS_META, G_MUTED);
        }
        let clean_intro = Self::sanitize_online_text(&intro).replace(['\r', '\n', '\t'], " ").trim().to_string();
        if clean_intro.is_empty() {
            self.font.draw_text(canvas, tx, y + 92, "暂无简介", FS_BODY, G_MUTED_SOFT);
        } else {
            let mut lines = self.font.wrap_text(&clean_intro, FS_BODY, max_w as usize);
            Self::ellipsize_lines(&mut self.font, &mut lines, 2, FS_BODY, max_w);
            let mut iy = y + 92;
            for line in lines.iter() {
                self.font.draw_text(canvas, tx, iy, line, FS_BODY, G_MUTED_SOFT);
                iy += 38;
            }
        }
        let latest = latest.trim().to_string();
        if !latest.is_empty() {
            let lf = fit_text(&mut self.font, &latest, FS_META, max_w);
            self.font.draw_text(canvas, tx, y + 178, &lf, FS_META, G_MUTED);
        }
    }

    /// 发现页封面：有缓存图则等比裁切填充，否则绘制按尺寸自适应的占位封面。
    fn draw_discover_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, name: &str, author: &str, cover_url: &str, dark_placeholder: bool) {
        let cover_url = cover_url.trim();
        let cover_hash = if cover_url.is_empty() { String::new() } else { Self::fnv_id(&absolute_url(&self.explore_source_url, cover_url)) };
        let radius = Canvas::ui_radius(w, h);
        let mut drawn = false;
        if !cover_hash.is_empty() {
            if let Some(Some(img)) = self.explore_covers.get(&cover_hash) {
                image::blit_fill(canvas, img, x, y, w, h, radius, self.config.dark_mode);
                drawn = true;
            }
        }
        if !drawn {
            self.draw_discover_cover_placeholder(canvas, x, y, w, h, name, author, dark_placeholder);
        }
        let border = if dark_placeholder && !drawn { 42 } else { G_BORDER };
        canvas.stroke_round_rect(x, y, w, h, radius, 2.0, border);
    }

    /// 发现页无封面占位：浅灰/深色底 + 右下角书名首字水印 + 左上书名、左下作者（按封面尺寸缩放）。
    fn draw_discover_cover_placeholder(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, author: &str, dark: bool) {
        let radius = Canvas::ui_radius(w, h);
        canvas.fill_round_rect(x, y, w, h, radius, if dark { 42 } else { G_SURFACE_ALT });
        let t = title.trim();
        let title = if t.is_empty() { "无题" } else { t };
        let wm_ch = title.chars().find(|c| c.is_alphanumeric()).or_else(|| title.chars().next()).unwrap_or('书');
        let wm_up: String = wm_ch.to_uppercase().collect();
        let wm = if wm_up.is_empty() { wm_ch.to_string() } else { wm_up };
        let wm_code = ((w as f32) * 0.54).round().max(24.0) as u32;
        let wm_px = (wm_code as f32 * self.font.scale).round() as i32;
        let wm_w = self.font.text_width(&wm, wm_code) as i32;
        let wm_margin = ((w as f32) * 0.04).round().max(6.0) as i32;
        let wm_y = y + h - (wm_px as f32 * 0.95).round() as i32;
        self.font.draw_text(canvas, x + w - wm_margin - wm_w, wm_y, &wm, wm_code, if dark { 64 } else { 214 });
        let large = w >= 200;
        let margin = if large { 14 } else { 8 };
        let max_w = (w - margin * 2).max(24);
        let title_size = if large { 19 } else { 13 };
        let (mut lines, use_ui) = self.cover_wrap(title, title_size, max_w);
        if lines.is_empty() { lines.push("无题".to_string()); }
        self.cover_ellipsize(&mut lines, use_ui, if large { 3 } else { 2 }, title_size, max_w);
        let mut ty = y + margin;
        let line_step = if large { 26 } else { 18 };
        let title_color = if dark { 255 } else { G_INK };
        for line in lines.iter() {
            self.cover_draw_text(canvas, x + margin, ty, line, title_size, title_color);
            ty += line_step;
        }
        let author_size = if large { 13 } else { 10 };
        let a = if author.trim().is_empty() { "legado-kindle" } else { author.trim() };
        let a_fit = self.cover_fit(a, author_size, max_w);
        let a_px = (author_size as f32 * self.ui_font.scale).round() as i32;
        let ay = y + h - margin - a_px - 2;
        self.cover_draw_text(canvas, x + margin, ay, &a_fit, author_size, if dark { 200 } else { G_MUTED });
    }

    fn draw_discover_round_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, size: u32, primary: bool) {
        let r = 12;
        if primary {
            canvas.fill_round_rect(x, y, w, h, r, 0);
            self.draw_centered_text(canvas, x, y, w, h, label, size, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, size, G_INK);
        }
    }

    fn draw_discover_chip_bg(&self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, selected: bool) {
        let r = Canvas::ui_radius(w, h);
        if selected {
            canvas.fill_round_rect(x, y, w, h, r, 0);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        }
    }

    fn draw_discover_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, selected: bool) {
        self.draw_discover_chip_bg(canvas, x, y, w, h, selected);
        let color = if selected { 255 } else { 68 };
        let lw = self.font.text_width(label, DISC_CHIP_FONT) as i32;
        self.font.draw_text_ink_left_center_y(canvas, x + (w - lw) / 2, y + h / 2, label, DISC_CHIP_FONT, color);
    }

    fn draw_discover_pager_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) {
        let r = Canvas::ui_radius(w, h);
        if enabled {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_META, G_INK);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
            self.draw_centered_text(canvas, x, y, w, h, label, FS_META, G_MUTED_SOFT);
        }
    }

    fn draw_discover_current_pill(&mut self, canvas: &mut Canvas, x: i32, y: i32) {
        canvas.fill_round_rect(x, y, 96, 44, 12, 0);
        self.draw_centered_text(canvas, x, y, 96, 44, "当前", 22, 255);
    }

    /// 发现页书源/分类选择浮层（全屏列表，保留底部导航）。
    fn render_discover_picker(&mut self, canvas: &mut Canvas, source_mode: bool) {
        let (title, meta) = if source_mode {
            let list = self.discover_sources();
            let pages = ((list.len() + PICK_ROWS - 1) / PICK_ROWS).max(1);
            let page = self.discover_src_page.min(pages - 1);
            let cur = list.iter().position(|&i| {
                self.sources.get(i).and_then(|v| v.get("bookSourceUrl")).and_then(|u| u.as_str()) == Some(self.explore_source_url.as_str())
            }).map(|p| p + 1).unwrap_or(0);
            let meta = if cur > 0 {
                format!("当前第 {} · 共 {} 个 · 第 {} / {} 页", cur, list.len(), page + 1, pages)
            } else {
                format!("共 {} 个 · 第 {} / {} 页", list.len(), page + 1, pages)
            };
            ("切换书源".to_string(), meta)
        } else {
            let total = self.explore_kinds.len();
            let pages = ((total + PICK_ROWS - 1) / PICK_ROWS).max(1);
            let page = self.discover_cat_page.min(pages - 1);
            ("选择分类".to_string(), format!("共 {} 个 · 第 {} / {} 页", total, page + 1, pages))
        };
        draw_icon(canvas, Icon::Back, 44 + (68 - 36) / 2, 14 + (68 - 36) / 2, 36, 0);
        self.ui_font.draw_text_ink_left_center_y(canvas, 120, 48, &title, FS_H1, G_INK);
        let mw = self.ui_font.text_width(&meta, FS_META) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, SCREEN_W as i32 - 56 - mw, 48, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, DISC_HEADER_RULE_Y, SCREEN_W as i32 - 112, 2, G_SUNK);

        let (count, page) = if source_mode {
            let list = self.discover_sources();
            (list.len(), self.discover_src_page)
        } else {
            (self.explore_kinds.len(), self.discover_cat_page)
        };
        let pages = ((count + PICK_ROWS - 1) / PICK_ROWS).max(1);
        let page = page.min(pages - 1);
        if source_mode {
            let list = self.discover_sources();
            for i in 0..PICK_ROWS {
                let idx = page * PICK_ROWS + i;
                let Some(&src_idx) = list.get(idx) else { break; };
                let (name, url, group) = {
                    let v = &self.sources[src_idx];
                    (
                        v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("未命名书源").to_string(),
                        v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        v.get("bookSourceGroup").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                    )
                };
                let cur = url == self.explore_source_url;
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                draw_ui_card(canvas, 40, ry, SCREEN_W as i32 - 80, PICK_ROW_H, if cur { G_INK } else { G_BORDER_SOFT }, if cur { 2.5 } else { 2.0 });
                let name_max = SCREEN_W as i32 - 80 - 24 - 24 - if cur { 130 } else { 24 };
                let nm = fit_text(&mut self.font, &name, FS_ITEM, name_max);
                self.font.draw_text(canvas, 64, ry + 16, &nm, FS_ITEM, G_INK);
                let sub = if group.is_empty() { truncate(&url, 44) } else { format!("{} · {}", truncate(&group, 14), truncate(&url, 34)) };
                let sub = fit_text(&mut self.font, &sub, FS_META, SCREEN_W as i32 - 80 - 24 - 24);
                self.font.draw_text(canvas, 64, ry + 68, &sub, FS_META, G_MUTED);
                if cur { self.draw_discover_current_pill(canvas, SCREEN_W as i32 - 40 - 24 - 96, ry + (PICK_ROW_H - 44) / 2); }
            }
        } else {
            let cur_url = self.explore_kind_url.clone();
            for i in 0..PICK_ROWS {
                let idx = page * PICK_ROWS + i;
                let Some(k) = self.explore_kinds.get(idx) else { break; };
                let title_k = k.title.clone();
                let url = k.url.clone().unwrap_or_default();
                let cur = url.trim() == cur_url.trim();
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                draw_ui_card(canvas, 40, ry, SCREEN_W as i32 - 80, PICK_ROW_H, if cur { G_INK } else { G_BORDER_SOFT }, if cur { 2.5 } else { 2.0 });
                let name_max = SCREEN_W as i32 - 80 - 24 - 24 - if cur { 130 } else { 24 };
                let nm = fit_text(&mut self.font, &title_k, FS_ITEM, name_max);
                self.font.draw_text_ink_left_center_y(canvas, 64, ry + PICK_ROW_H / 2, &nm, FS_ITEM, G_INK);
                if cur { self.draw_discover_current_pill(canvas, SCREEN_W as i32 - 40 - 24 - 96, ry + (PICK_ROW_H - 44) / 2); }
            }
        }
        if count == 0 {
            let msg = if source_mode { "暂无可选书源" } else { "暂无可用分类" };
            self.font.draw_text_box_centered(canvas, 40, PICK_LIST_Y, SCREEN_W as i32 - 80, (DISC_PAGER_RULE_Y - PICK_LIST_Y - 16).max(120), msg, FS_H1, G_MUTED);
        }
        canvas.fill_rect(56, DISC_PAGER_RULE_Y, SCREEN_W as i32 - 112, 2, G_SUNK);
        let label = format!("第 {} / {} 页", page + 1, pages);
        let lw = self.ui_font.text_width(&label, FS_BODY) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - lw) / 2, DISC_PAGER_Y + BOTTOM_ROW_H / 2, &label, FS_BODY, G_INK2);
        let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
        let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
        self.draw_discover_pager_btn(canvas, prev_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "上一页", page > 0);
        self.draw_discover_pager_btn(canvas, next_x, DISC_PAGER_BTN_Y, DISC_PAGER_BTN_W, DISC_PAGER_BTN_H, "下一页", page + 1 < pages);
        self.render_nav(canvas, 1);
    }

    fn draw_glyph_box(&mut self, canvas: &mut Canvas, x: i32, y: i32, size: i32, ch: &str, filled: bool) {
        let fs = (size as f32 * 0.5) as u32;
        if filled {
            canvas.fill_round_rect(x, y, size, size, 12, G_INK);
        } else {
            canvas.fill_round_rect(x, y, size, size, 12, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, size, size, 12, 2.0, G_BORDER_SOFT);
        }
        let w = self.font.text_width(ch, fs) as i32;
        self.font.draw_text(canvas, x + (size - w) / 2, y + (size - fs as i32) / 2 - 2, ch, fs, if filled { 255 } else { G_INK });
    }

    pub(crate) fn draw_toggle_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        let w = 92i32; let h = 48i32; let r = 24i32;
        if on {
            canvas.fill_round_rect(x, y, w, h, r, G_INK);
            canvas.fill_round_rect(x + w - 44, y + 4, 40, 40, 20, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
            canvas.fill_round_rect(x + 4, y + 4, 40, 40, 20, 102);
        }
    }

    fn draw_settings_row(&mut self, canvas: &mut Canvas, rx: i32, rw: i32, y: i32, icon: Icon, label: &str, value: &str, kind: u8, on: bool) {
        draw_ui_card(canvas, rx, y, rw, 124, G_BORDER, 2.0);
        draw_icon(canvas, icon, rx + 30, y + 40, 44, G_INK);
        self.font.draw_text(canvas, rx + 102, y + 26, label, 27, G_INK);
        self.font.draw_text(canvas, rx + 102, y + 72, value, 21, G_MUTED);
        if kind == 1 {
            self.draw_button(canvas, rx + rw - 236, y + 30, 100, 64, "-", 28, false);
            self.draw_button(canvas, rx + rw - 124, y + 30, 100, 64, "+", 28, false);
        } else if kind == 2 {
            self.draw_toggle_switch(canvas, rx + rw - 24 - 92, y + 38, on);
        } else {
            let aw = self.ui_font.text_width(">", 30) as i32;
            self.ui_font.draw_text(canvas, rx + rw - 28 - aw, y + 46, ">", 30, G_MUTED);
        }
    }

    fn render_settings(&mut self, canvas: &mut Canvas) {
        // 顶部
        self.font.draw_text(canvas, 40, 18, "我的", 38, G_INK);
        let ver_s = format!("v{}", APP_VERSION);
        let ver = ver_s.as_str();
        let vw = self.font.text_width(ver, 22) as i32;
        self.font.draw_text(canvas, SCREEN_W as i32 - 40 - vw, 32, ver, 22, G_MUTED);
        canvas.fill_rect(40, 92, SCREEN_W as i32 - 80, 2, G_BORDER_SOFT);

        // 左栏：概览（app 图标 + 名称 legado-kindle）
        let lx = 40i32; let lw = 344i32;
        draw_ui_card(canvas, lx, 110, lw, 390, G_BORDER, 2.0);
        if self.app_icon.is_none() {
            let decoded = take_preloaded_app_icon()
                .unwrap_or_else(|| GrayImage::decode_raw(include_bytes!("../../kpm/legado-kindle/assets/icon.bin")));
            self.app_icon = Some(decoded);
        }
        let ix = lx + (lw - 100) / 2;
        let dark = self.config.dark_mode;
        let mut drew_icon = false;
        if let Some(Some(img)) = &self.app_icon {
            image::blit_fill(canvas, img, ix, 126, 100, 150, 10, dark);
            drew_icon = true;
        }
        if !drew_icon {
            self.draw_glyph_box(canvas, lx + 118, 142, 108, "墨", true);
        }
        let t1 = "legado-kindle";
        let tw = self.font.text_width(t1, 28) as i32;
        self.font.draw_text(canvas, lx + (lw - tw) / 2, 286, t1, 28, G_INK);
        let vv_s = format!("v{}", APP_VERSION);
        let vv = vv_s.as_str();
        let vvw = self.font.text_width(vv, 20) as i32;
        self.font.draw_text(canvas, lx + (lw - vvw) / 2, 324, vv, 20, G_MUTED);
        let cache_n: usize = self.cache_records.values().map(|r| r.success).sum();
        let rules_n = self.replace_rules.iter().filter(|r| r.is_enabled).count()
            + self.highlight_rules.iter().filter(|r| r.is_enabled).count()
            + self.dict_rules.iter().filter(|r| r.enabled).count()
            + self.txt_toc_rules.iter().filter(|r| r.enable).count();
        let stats: [(&str, usize); 4] = [("书架", self.books.len()), ("书源", self.sources.len()), ("规则", rules_n), ("缓存", cache_n)];
        for (i, (lab, val)) in stats.iter().enumerate() {
            let c = i % 2; let r = i / 2;
            let cx = lx + 32 + c as i32 * 160;
            let cy = 362 + r as i32 * 62;
            let vs = val.to_string();
            self.font.draw_text(canvas, cx, cy, &vs, 32, G_INK);
            let vw2 = self.font.text_width(&vs, 32) as i32;
            self.font.draw_text(canvas, cx + vw2 + 8, cy + 10, lab, 20, G_MUTED);
        }
        // 左栏：快捷开关（夜间模式 / 蓝牙翻页器 / SSH 服务 / Web 服务），统一胶囊开关
        let web_on = self.web.is_some();
        let toggles: [(&str, bool); 4] = [
            ("夜间模式", self.config.dark_mode),
            ("蓝牙翻页器", self.config.bt_page_turner),
            ("SSH 服务", Self::ssh_running()),
            ("Web 服务", web_on),
        ];
        for (i, (label, on)) in toggles.iter().enumerate() {
            let y = 516 + i as i32 * 120;
            draw_ui_card(canvas, lx, y, lw, 112, G_BORDER, 2.0);
            self.font.draw_text(canvas, lx + 24, y + 28, label, 26, G_INK);
            self.font.draw_text(canvas, lx + 24, y + 68, if *on { "已开启" } else { "已关闭" }, 20, G_MUTED);
            self.draw_toggle_switch(canvas, lx + lw - 24 - 92, y + 32, *on);
        }
        // 左栏：全局动作
        self.draw_button(canvas, lx, 1040, lw, 130, "备份与恢复", FS_BODY, false);
        self.draw_button(canvas, lx, 1184, lw, 130, "清理缓存", FS_BODY, false);
        self.draw_button(canvas, lx, 1330, lw, 130, "退出程序", FS_BODY, false);

        // 右栏：分组设置（10 行紧凑排布，行高 124 + 间距 4）
        let rx = 408i32;
        let rw = SCREEN_W as i32 - 40 - rx;
        self.font.draw_text(canvas, rx, 110, "阅读与显示", 22, G_MUTED);
        let maxv = self.brightness_max.max(1);
        self.draw_settings_row(canvas, rx, rw, 146, Icon::Sun, "屏幕亮度", &format!("{} / {}", self.brightness, maxv), 1, false);
        self.draw_settings_row(canvas, rx, rw, 274, Icon::Refresh, "刷新模式", refresh_mode_name(self.config.refresh_mode), 1, false);
        self.font.draw_text(canvas, rx, 410, "内容与资源", 22, G_MUTED);
        let rules_on = self.replace_rules.iter().filter(|r| r.is_enabled).count()
            + self.highlight_rules.iter().filter(|r| r.is_enabled).count()
            + self.dict_rules.iter().filter(|r| r.enabled).count()
            + self.txt_toc_rules.iter().filter(|r| r.enable).count();
        let cache_ch = self.cache_records.values().map(|r| r.success).sum::<usize>();
        self.draw_settings_row(canvas, rx, rw, 446, Icon::Sources, "书源管理", &format!("{} 个", self.sources.len()), 0, false);
        self.draw_settings_row(canvas, rx, rw, 574, Icon::Swap, "规则设置", &format!("4 类 · {} 条启用", rules_on), 0, false);
        self.draw_settings_row(canvas, rx, rw, 702, Icon::Shelf, "本地书库", "导入 / 管理", 0, false);
        self.draw_settings_row(canvas, rx, rw, 830, Icon::Download, "离线缓存", &format!("{} 章", cache_ch), 0, false);
        self.font.draw_text(canvas, rx, 966, "系统", 22, G_MUTED);
        let (wifi_on, wifi_conn) = self.wifi_status_cached();
        let wifi_label = if wifi_on {
            if wifi_conn { "已连接".to_string() } else { "已开启".to_string() }
        } else { "已关闭".to_string() };
        let bt_on = self.bluetooth_enabled();
        self.draw_settings_row(canvas, rx, rw, 1002, if wifi_on { Icon::WifiOn } else { Icon::WifiOff }, "无线网络", &wifi_label, 2, wifi_on);
        self.draw_settings_row(canvas, rx, rw, 1130, if bt_on { Icon::BluetoothOn } else { Icon::BluetoothOff }, "蓝牙", if bt_on { "已开启" } else { "已关闭" }, 2, bt_on);
        let proxy_label = match self.config.network_proxy_mode { 1 => "手动代理", 2 => "直连", _ => "跟随系统" };
        self.draw_settings_row(canvas, rx, rw, 1258, Icon::WifiOn, "网络设置", &format!("代理 · {}", proxy_label), 0, false);
        self.draw_settings_row(canvas, rx, rw, 1386, Icon::Info, "关于", &format!("v{}", APP_VERSION), 0, false);

        if !self.message.is_empty() {
            let m = truncate(&self.message, 28);
            let pw = (self.font.text_width(&m, 22) as i32 + 48).max(160).min(SCREEN_W as i32 - 80);
            let px = (SCREEN_W as i32 - pw) / 2;
            let py = NAV_Y - 64;
            canvas.fill_round_rect(px, py, pw, 48, 24, 255);
            canvas.stroke_round_rect(px, py, pw, 48, 24, 2.0, G_BORDER);
            let t = fit_text(&mut self.font, &m, 22, pw - 32);
            let tw2 = self.font.text_width(&t, 22) as i32;
            self.font.draw_text(canvas, px + (pw - tw2) / 2, py + 10, &t, 22, G_INK);
        }
        self.render_nav(canvas, 3);
    }

    fn reader_body_cache_key(&self, book_id: &str, chapter_idx: usize, page_idx: usize, chrome: bool, lines: &[String], justifies: &[bool], page_hl: &[Vec<HlSpan>], canvas: &Canvas) -> String {
        let c = &self.config;
        let mut s = format!(
            "{}|{}|{}|{}|{}|{}x{}|{:.4}|{:.3}|{:.3}|{}|{}|{}|{}|{}|{}|{}|{:.3}|{:.3}|{}|{}|{}|{}|{}|{}|{}|{}",
            book_id, chapter_idx, page_idx, chrome as u8, c.dark_mode as u8,
            canvas.phys_w, canvas.phys_h, canvas.scale,
            c.font_size, c.line_height, c.margin_h, c.margin_v,
            c.show_header as u8, c.show_footer as u8,
            c.font_path, c.font_family, c.indent as u8, c.indent_chars,
            c.paragraph_spacing, c.letter_spacing, c.text_weight, c.text_justify as u8,
            c.hanging_punctuation as u8, c.punct_compress, c.chinese_convert as u8,
            c.header_font_size, c.footer_font_size,
        );
        for line in lines { s.push('\u{1f}'); s.push_str(line); }
        for j in justifies { s.push(if *j { '1' } else { '0' }); }
        for hl in page_hl {
            s.push('\u{1e}');
            for sp in hl { s.push_str(&format!("{}:{}:{:?};", sp.start, sp.end, sp.style)); }
        }
        format!("{:016x}", Self::fnv_str(&s))
    }

    fn render_reader(&mut self, canvas: &mut Canvas) {
        let marked = self.is_page_bookmarked();
        let (chapter_title, book_id, chapter_idx, chapter_cnt, page_idx, page_cnt, lines, justifies, page_hl, menu) = match &self.reader {
            Some(r) => {
                let ct = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
                let (lines, justifies, hl) = r.pages.get(r.page).map(|p| (p.lines.clone(), p.justify.clone(), p.hl.clone())).unwrap_or_default();
                (ct, r.book_id.clone(), r.chapter, r.chapters.len(), r.page, r.pages.len(), lines, justifies, hl, r.menu)
            }
            None => return,
        };
        let chrome = self.reader_chrome;
        let show_header = !chrome && self.config.show_header;
        let show_footer = !chrome && self.config.show_footer;
        let (size, line_h, top, lines_per_page) = reader_metrics(&self.config, chrome);
        let margin_h = self.config.margin_h as i32;
        let max_w = (SCREEN_W as i32 - 2 * margin_h).max(100);
        let footer_h = if chrome { SCREEN_H as i32 - READER_BAR_Y } else if self.config.show_footer { PAGE_FOOTER_H } else { 0 };
        let area_bottom = SCREEN_H as i32 - footer_h - self.config.margin_v as i32;

        // ===== 正文静态缓存：正文不变时复用物理缓冲，仅重绘页眉/菜单/工具栏 =====
        let spacing_px = self.config.letter_spacing * size as f32;
        let para_gap_px = (size as f32 * self.config.paragraph_spacing.max(0.0)).round() as i32;
        let punct_mode = self.config.punct_mode();
        let weight = self.config.text_weight;
        let do_justify = self.config.text_justify;
        let body_key = self.reader_body_cache_key(&book_id, chapter_idx, page_idx, chrome, &lines, &justifies, &page_hl, canvas);
        let hit = self.reader_body_cache.as_ref().map(|(k, _)| k == &body_key).unwrap_or(false);
        if hit {
            if let Some((_, buf)) = &self.reader_body_cache { canvas.buf.copy_from_slice(buf); }
        } else {
            let mut tmp = Canvas {
                width: canvas.width, height: canvas.height,
                phys_w: canvas.phys_w, phys_h: canvas.phys_h,
                scale: canvas.scale, ox: canvas.ox, oy: canvas.oy,
                buf: vec![255u8; canvas.phys_w * canvas.phys_h],
            };
            let mut y = top;
            let page_avail_h = lines_per_page.max(1) as f32 * line_h as f32;
            let mut cacheable = true;
            for (i, line) in lines.iter().enumerate() {
                if y + line_h > area_bottom { break; }
                if let Some(mi) = image::parse_marker(line) {
                    let (dw, dh, _slots) = image::image_layout(mi.w, mi.h, max_w, page_avail_h, line_h);
                    let img_x = margin_h + (max_w - dw) / 2;
                    if !self.draw_chapter_image(&mut tmp, &book_id, mi.hash, img_x, y, dw, dh) { cacheable = false; }
                    y += line_h;
                    continue;
                }
                if line.is_empty() { y += line_h; continue; }
                let wrapped = justifies.get(i).copied().unwrap_or(false);
                let hl = page_hl.get(i).map(|v| v.as_slice()).unwrap_or(&[]);
                self.font.draw_reading_line(&mut tmp, margin_h, y, line, size, 0, max_w, do_justify && wrapped, wrapped, spacing_px, weight, punct_mode, hl);
                y += line_h;
                if !wrapped { y += para_gap_px; }
            }
            let buf = tmp.buf;
            canvas.buf.copy_from_slice(&buf);
            if cacheable { self.reader_body_cache = Some((body_key, buf)); }
        }

        if chrome {
        // ===== 顶部导航栏（96px）：大返回按钮 + 靠右排列的换源/缓存/书签 =====
        let (bm_x, bm_y, bm_w, bm_h) = self.reader_top_bookmark_rect();
        let (sw_r, cache_r) = self.reader_top_action_rects();
        draw_icon(canvas, Icon::Back, 54, 20, 56, 0);
        // 换源 / 离线缓存图标按钮：64×60，浅灰描边，小圆角（位于书签左侧，与书签按钮同规格，不用文字）
        for (r, icon) in [(sw_r, Icon::Swap), (cache_r, Icon::Download)] {
            canvas.fill_round_rect(r.0, r.1, r.2, r.3, 12, 255);
            canvas.stroke_round_rect(r.0, r.1, r.2, r.3, 12, 2.0, G_BORDER_SOFT);
            draw_icon(canvas, icon, r.0 + (r.2 - 34) / 2, r.1 + (r.3 - 34) / 2, 34, 0);
        }
        // 书签按钮：64×60，浅灰描边，小圆角
        canvas.fill_round_rect(bm_x, bm_y, bm_w, bm_h, 12, 255);
        canvas.stroke_round_rect(bm_x, bm_y, bm_w, bm_h, 12, 2.0, G_BORDER_SOFT);
        let bmi = if marked { Icon::BookmarkFilled } else { Icon::Bookmark };
        draw_icon(canvas, bmi, bm_x + (bm_w - 34) / 2, bm_y + (bm_h - 34) / 2, 34, 0);
        // 导航栏下方 2px 细线（左右留 56px 版心边距）
        canvas.fill_rect(56, READER_TOP - 2, SCREEN_W as i32 - 112, 2, G_SUNK);
        }

        // ===== 常显页眉（沉浸阅读时）：章名 + 右上角时间/蓝牙/WiFi/电量 =====
        if show_header {
            let cy = (PAGE_HEADER_H - 2) / 2;
            let right = SCREEN_W as i32 - margin_h;
            let sw = self.status_cluster_width();
            let hsize = self.config.header_size();
            let title_max = ((right - sw) - 20 - margin_h).max(80);
            let (ct, tspans) = self.title_hl_cached(chapter_idx, &chapter_title, hsize, title_max);
            if !ct.is_empty() {
                if tspans.is_empty() {
                    self.font.draw_text_ink_left_center_y(canvas, margin_h, cy, &ct, hsize, G_INK2);
                } else {
                    let (ink_left, _, mn, mx) = self.font.measure_ink_raw(&ct, hsize);
                    let baseline = cy - (mn + mx) / 2;
                    let line_top = baseline - hsize as i32;
                    self.font.draw_reading_line(canvas, margin_h - ink_left, line_top, &ct, hsize, G_INK2, 0, false, false, 0.0, 0, 0, &tspans);
                }
            }
            self.draw_status_cluster(canvas, right, cy);
            canvas.fill_rect(margin_h, PAGE_HEADER_H - 2, SCREEN_W as i32 - 2 * margin_h, 2, G_BORDER_SOFT);
        }

        if chrome {
        // ===== 底部常驻工具栏：8px 章节进度条 + 140px 信息/工具区 =====
        let chap_pct = if page_cnt > 0 { (((page_idx + 1) as f32 / page_cnt as f32) * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
        canvas.fill_rect(0, READER_BAR_Y, SCREEN_W as i32, 8, G_SUNK);
        let pfw = (SCREEN_W as f32 * chap_pct as f32 / 100.0).round() as i32;
        if pfw > 0 { canvas.fill_rect(0, READER_BAR_Y, pfw, 8, 0); }
        let row_center = (READER_BAR_Y + 8 + SCREEN_H as i32) / 2;
        if self.bright_toolbar {
            // 亮度模式：双行（亮度 / 暖光）+ 快关/开启 + 共享完成按钮
            let maxv = self.brightness_max.max(1);
            let row1_cy = BR_ROW1_Y + BR_ROW_H / 2;
            let row2_cy = BR_ROW2_Y + BR_ROW_H / 2;
            let btxt = format!("亮度 {} / {}", self.brightness, maxv);
            let atxt = if self.warm_available {
                format!("暖光 {} / {}", self.amber, self.amber_max.max(1))
            } else {
                "暖光 不可用".to_string()
            };
            self.ui_font.draw_text_ink_left_center_y(canvas, 56, row1_cy, &btxt, 26, G_INK2);
            self.ui_font.draw_text_ink_left_center_y(canvas, 56, row2_cy, &atxt, 26, if self.warm_available { G_INK2 } else { G_MUTED_SOFT });
            // 亮度进度条
            let bar_y1 = row1_cy - 5;
            canvas.fill_rect(BR_BAR_X, bar_y1, BR_BAR_W, 10, G_SUNK);
            let bw = (BR_BAR_W as f32 * self.brightness as f32 / maxv as f32).round() as i32;
            if bw > 0 { canvas.fill_rect(BR_BAR_X, bar_y1, bw, 10, 0); }
            // 暖光进度条
            let bar_y2 = row2_cy - 5;
            canvas.fill_rect(BR_BAR_X, bar_y2, BR_BAR_W, 10, G_SUNK);
            if self.warm_available {
                let amax = self.amber_max.max(1);
                let aw = (BR_BAR_W as f32 * self.amber as f32 / amax as f32).round() as i32;
                if aw > 0 { canvas.fill_rect(BR_BAR_X, bar_y2, aw, 10, 0); }
            }
            // 两行 - / + / 快关按钮；暖光不可用时置灰
            let bq = if self.brightness > 0 { "快关" } else { "开启" };
            let aq = if self.amber > 0 { "快关" } else { "开启" };
            for (row_y, enabled, quick) in [(BR_ROW1_Y, true, bq), (BR_ROW2_Y, self.warm_available, aq)] {
                if enabled {
                    self.draw_button(canvas, BR_MINUS_X, row_y, BR_STEP_W, BR_ROW_H, "-", 36, false);
                    self.draw_button(canvas, BR_PLUS_X, row_y, BR_STEP_W, BR_ROW_H, "+", 36, false);
                    self.draw_button(canvas, BR_QUICK_X, row_y, BR_QUICK_W, BR_ROW_H, quick, FS_BODY, false);
                } else {
                    for (bx, bw_, label, sz) in [
                        (BR_MINUS_X, BR_STEP_W, "-", 36u32),
                        (BR_PLUS_X, BR_STEP_W, "+", 36u32),
                        (BR_QUICK_X, BR_QUICK_W, "开启", FS_BODY),
                    ] {
                        canvas.fill_rect(bx, row_y, bw_, BR_ROW_H, G_SURFACE_ALT);
                        canvas.frame_rect(bx, row_y, bw_, BR_ROW_H, 2, G_BORDER_SOFT);
                        self.draw_centered_text(canvas, bx, row_y, bw_, BR_ROW_H, label, sz, G_MUTED_SOFT);
                    }
                }
            }
            self.draw_button(canvas, BR_DONE_X, BR_ROW1_Y, BR_DONE_W, BR_ROW2_Y + BR_ROW_H - BR_ROW1_Y, "完成", FS_BUTTON, true);
        } else {
            // 左侧不显示章节/页码信息；仅在有操作提示时显示提示
            if !self.message.is_empty() {
                let msg_s = truncate(&self.message, 30);
                let fsize = self.config.footer_size();
                let tail_max = (READER_TOOL_X0 - 56 - 12).max(40);
                let tail = fit_text(&mut self.ui_font, &msg_s, fsize, tail_max);
                let (_, _, mn, mx) = self.ui_font.measure_ink(&tail, fsize);
                let baseline = row_center - (mn + mx) / 2;
                self.ui_font.draw_text(canvas, 56, baseline - fsize as i32, &tail, fsize, G_MUTED_SOFT);
            }
            // 右侧 5 个工具按钮（138×96）：目录 / 书签 / 排版 / 亮度 / 更多
            let tools: [(Icon, &str, i32); 5] = [
                (Icon::List, "目录", 36),
                (Icon::Bookmark, "书签", 34),
                (Icon::Sliders, "排版", 36),
                (Icon::Sun, "亮度", 36),
                (Icon::More, "更多", 36),
            ];
            for (i, (icon, label, isz)) in tools.iter().enumerate() {
                let tx = READER_TOOL_X0 + i as i32 * READER_TOOL_W;
                if i > 0 { canvas.fill_rect(tx, READER_TOOL_Y, 2, READER_TOOL_H, G_SURFACE_ALT); }
                let lsize = 24u32;
                let (_, ink_w, lmin, lmax) = self.ui_font.measure_ink(label, lsize);
                let ih = (lmax - lmin).max(1);
                let total = *isz + 10 + ih;
                let top_y = READER_TOOL_Y + (READER_TOOL_H - total) / 2;
                draw_icon(canvas, *icon, tx + (READER_TOOL_W - *isz) / 2, top_y, *isz, 0);
                let label_center = top_y + *isz + 10 + ih / 2;
                self.ui_font.draw_text_ink_left_center_y(canvas, tx + (READER_TOOL_W - ink_w) / 2, label_center, label, lsize, G_INK2);
            }
        }

        if self.layout_panel {
            self.render_layout_panel(canvas);
            if self.font_picker { self.render_font_picker(canvas); }
        } else if self.sim_panel {
            self.render_sim_panel(canvas);
        } else if menu {
            self.render_reader_more_menu(canvas);
        }
        } else {
            if show_footer {
                let footer_top = SCREEN_H as i32 - PAGE_FOOTER_H;
                canvas.fill_rect(margin_h, footer_top + 2, SCREEN_W as i32 - 2 * margin_h, 2, G_BORDER_SOFT);
                let cy = footer_top + (PAGE_FOOTER_H + 4) / 2;
                let fsize = self.config.footer_size();
                let chap_pct = if page_cnt > 0 { (((page_idx + 1) as f32 / page_cnt as f32) * 100.0).round().clamp(0.0, 100.0) as i32 } else { 0 };
                let total_ch = chapter_cnt.max(1);
                let whole_pct = (((chapter_idx as f32 + ((page_idx + 1) as f32 / page_cnt.max(1) as f32)) / total_ch as f32) * 100.0).round().clamp(0.0, 100.0) as i32;
                let left_full = format!("第 {} / {} 页 · 本章 {}%", page_idx + 1, page_cnt.max(1), chap_pct);
                let right_s = format!("全书 {}%", whole_pct);
                let rw = self.ui_font.text_width(&right_s, fsize) as i32;
                let max_left = (SCREEN_W as i32 - 2 * margin_h - rw - 20).max(60);
                let left_s = fit_text(&mut self.ui_font, &left_full, fsize, max_left);
                let (_, _, lmn, lmx) = self.ui_font.measure_ink(&left_s, fsize);
                let lbase = cy - (lmn + lmx) / 2;
                self.ui_font.draw_text(canvas, margin_h, lbase - fsize as i32, &left_s, fsize, G_MUTED);
                let (_, _, rmn, rmx) = self.ui_font.measure_ink(&right_s, fsize);
                let rbase = cy - (rmn + rmx) / 2;
                self.ui_font.draw_text(canvas, SCREEN_W as i32 - margin_h - rw, rbase - fsize as i32, &right_s, fsize, G_MUTED_SOFT);
            }
            if !self.message.is_empty() {
                let m = truncate(&self.message, 30);
                let txt = fit_text(&mut self.font, &m, FS_META, SCREEN_W as i32 - 2 * margin_h - 64);
                if !txt.is_empty() {
                    let tw = self.font.text_width(&txt, FS_META) as i32;
                    let pw = (tw + 40).max(120).min(SCREEN_W as i32 - 40);
                    let px = (SCREEN_W as i32 - pw) / 2;
                    let py_lim = if show_footer { SCREEN_H as i32 - PAGE_FOOTER_H - 44 } else { SCREEN_H as i32 - 42 };
                    let py = (area_bottom + 4).min(py_lim);
                    canvas.fill_round_rect(px, py, pw, 38, 12, 255);
                    canvas.stroke_round_rect(px, py, pw, 38, 12, 2.0, G_BORDER_SOFT);
                    self.font.draw_text(canvas, px + (pw - tw) / 2, py + 7, &txt, FS_META, G_INK2);
                }
            }
        }
    }

    fn layout_card_values(&self) -> [String; 9] {
        let c = &self.config;
        [
            format!("{} px", c.font_size.round() as i32),
            format!("{:.2}", c.line_height),
            format!("{:.1} em", c.paragraph_spacing),
            format!("+{}%", c.text_weight / 10),
            format!("{:.2} em", c.letter_spacing),
            format!("{} px", c.margin_h),
            format!("{} px", c.margin_v),
            format!("{} px", c.header_size()),
            format!("{} px", c.footer_size()),
        ]
    }

    fn layout_card_fraction(&self, idx: usize) -> f32 {
        let c = &self.config;
        let f = match idx {
            0 => (c.font_size - 20.0) / 60.0,
            1 => (c.line_height - 1.1) / 1.3,
            2 => c.paragraph_spacing / 1.5,
            3 => c.text_weight as f32 / 300.0,
            4 => (c.letter_spacing + 0.05) / 0.35,
            5 => c.margin_h.saturating_sub(16) as f32 / 164.0,
            6 => c.margin_v.saturating_sub(8) as f32 / 152.0,
            7 => c.header_size().saturating_sub(20) as f32 / 20.0,
            8 => c.footer_size().saturating_sub(16) as f32 / 24.0,
            _ => 0.0,
        };
        f.clamp(0.0, 1.0)
    }

    fn draw_layout_chip(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, key: &str, value: &str, arrow: bool, pill: Option<bool>, value_body: bool) {
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 2.0);
        let kw = self.ui_font.text_width(key, 24) as i32;
        self.ui_font.draw_text(canvas, x + 18, y + 27, key, 24, G_MUTED);
        if let Some(on) = pill {
            self.draw_button(canvas, x + w - 16 - 64, y + (h - 40) / 2, 64, 40, value, 24, on);
        } else {
            let vx = x + 18 + kw + 10;
            if value_body {
                let max_w = (x + w - if arrow { 44 } else { 18 }) - vx;
                let fit = fit_text(&mut self.font, value, 30, max_w.max(20));
                self.font.draw_text(canvas, vx, y + 20, &fit, 30, 0);
            } else {
                self.ui_font.draw_text(canvas, vx, y + 22, value, 30, 0);
            }
            if arrow {
                let aw = self.ui_font.text_width(">", 28) as i32;
                self.ui_font.draw_text(canvas, x + w - 16 - aw, y + 24, ">", 28, G_MUTED_SOFT);
            }
        }
    }

    fn render_layout_panel(&mut self, canvas: &mut Canvas) {
        canvas.fill_rect(0, LP_TOP, SCREEN_W as i32, SCREEN_H as i32 - LP_TOP, 255);
        canvas.fill_rect(0, LP_TOP, SCREEN_W as i32, 3, 170);
        self.ui_font.draw_text(canvas, 56, 922, "排版", FS_H1, 0);
        let tw = self.ui_font.text_width("排版", FS_H1) as i32;
        self.ui_font.draw_text(canvas, 56 + tw + 18, 934, "正文实时重排", FS_META, 85);
        let (tx1, tx2) = self.layout_header_toggles();
        let hdr_on = self.config.show_header;
        let ftr_on = self.config.show_footer;
        self.draw_button(canvas, tx1, LP_HEADER_TOGGLE_Y, LP_HEADER_TOGGLE_W, LP_HEADER_TOGGLE_H, if hdr_on { "页眉 开" } else { "页眉 关" }, FS_BODY, hdr_on);
        self.draw_button(canvas, tx2, LP_HEADER_TOGGLE_Y, LP_HEADER_TOGGLE_W, LP_HEADER_TOGGLE_H, if ftr_on { "页脚 开" } else { "页脚 关" }, FS_BODY, ftr_on);
        self.draw_button(canvas, 1040, 920, 176, 62, "恢复默认", FS_BODY, false);
        let values = self.layout_card_values();
        for (i, label) in LP_CARDS.iter().enumerate() {
            let col = (i % 3) as i32;
            let row = (i / 3) as i32;
            let x = 56 + col * LP_COL_STEP;
            let y = LP_CARD_Y + row * LP_ROW_STEP;
            draw_ui_card(canvas, x, y, LP_CARD_W, LP_CARD_H, 170, 2.0);
            self.ui_font.draw_text(canvas, x + 16, y + 12, label, 24, G_MUTED);
            let vw = self.ui_font.text_width(&values[i], 28) as i32;
            self.ui_font.draw_text(canvas, x + LP_CARD_W - 16 - vw, y + 8, &values[i], 28, 0);
            self.draw_button(canvas, x + 14, y + 56, 58, 56, "-", 36, false);
            self.draw_button(canvas, x + LP_CARD_W - 14 - 58, y + 56, 58, 56, "+", 36, false);
            let tx1 = x + 84;
            let tx2 = x + LP_CARD_W - 84;
            let twd = tx2 - tx1;
            if twd > 10 {
                canvas.fill_rect(tx1, y + 82, twd, 12, G_SUNK);
                let fw = (twd as f32 * self.layout_card_fraction(i)).round() as i32;
                if fw > 0 { canvas.fill_rect(tx1, y + 82, fw, 12, 0); }
            }
        }
        // 选项行 1：字体 / 缩进 / 对齐 / 简繁
        let indent = self.config.effective_indent_chars();
        let indent_s = if indent == 0 { "关".to_string() } else { format!("{} 字", indent) };
        let font_s = self.current_font_name();
        let align_s = if self.config.text_justify { "两端" } else { "居左" };
        let conv_s = if self.config.chinese_convert { "简体" } else { "原字" };
        let row1 = [("字体", font_s.as_str()), ("缩进", indent_s.as_str()), ("对齐", align_s), ("简繁", conv_s)];
        for (i, (k, v)) in row1.iter().enumerate() {
            let x = 56 + i as i32 * 293;
            self.draw_layout_chip(canvas, x, LP_CHIP1_Y, 281, LP_CHIP_H, k, v, true, None, i == 0);
        }
        // 选项行 2：标点挤压 / 段首悬挂 / 夜间模式
        let punct_s = LP_PUNCT_MODES[self.config.punct_mode() as usize];
        let hang = self.config.hanging_punctuation;
        let dark = self.config.dark_mode;
        self.draw_layout_chip(canvas, 56, LP_CHIP2_Y, 378, LP_CHIP_H, "标点挤压", punct_s, true, None, false);
        self.draw_layout_chip(canvas, 446, LP_CHIP2_Y, 378, LP_CHIP_H, "段首悬挂", if hang { "开" } else { "关" }, false, Some(hang), false);
        self.draw_layout_chip(canvas, 836, LP_CHIP2_Y, 378, LP_CHIP_H, "夜间模式", if dark { "开" } else { "关" }, false, Some(dark), false);
        // 底部
        self.ui_font.draw_text(canvas, 56, 1628, "改动即时生效 · 正文自动重排", FS_META, 85);
        self.draw_button(canvas, 996, 1602, 220, 70, "完成", FS_BUTTON, true);
    }

    fn render_explore(&mut self, canvas: &mut Canvas) {
        let rows = 8usize;
        match self.explore_view {
            ExploreView::Kinds => {
                let title = format!("发现 · {}", truncate(&self.explore_source_name, 12));
                let info = format!("{} 个分类", self.explore_kinds.len());
                self.render_header(canvas, &title, &info);
                if self.explore_kinds.is_empty() {
                    let m = truncate(&self.message, 60);
                    self.draw_empty_state(canvas, 40, 130, SCREEN_W as i32 - 80, (SUB_BOTTOM_Y100 - 130 - 20).max(120), "没有发现分类", &m, 0, 85);
                } else {
                    let pages = (self.explore_kinds.len() + rows - 1) / rows;
                    if self.explore_kind_page >= pages { self.explore_kind_page = pages.saturating_sub(1); }
                    for i in 0..rows {
                        let idx = self.explore_kind_page * rows + i;
                        if idx >= self.explore_kinds.len() { break; }
                        let y = 130 + i as i32 * 150;
                        draw_ui_card(canvas, 40, y, SCREEN_W as i32 - 80, 142, 170, 2.0);
                        let name = truncate(&self.explore_kinds[idx].title, 28);
                        self.font.draw_text(canvas, 64, y + 44, &name, FS_ITEM, 0);
                    }
                }
                self.draw_button(canvas, 56, SUB_BOTTOM_Y100, 320, 100, "返回书源", FS_BUTTON, false);
                self.draw_button(canvas, 560, SUB_BOTTOM_Y100, 320, 100, "上一页", FS_BUTTON, false);
                self.draw_button(canvas, 896, SUB_BOTTOM_Y100, 320, 100, "下一页", FS_BUTTON, false);
                if !self.message.is_empty() && !self.explore_kinds.is_empty() {
                    let m = truncate(&self.message, 40);
                    self.font.draw_text(canvas, 48, SUB_BOTTOM_Y100 - 50, &m, FS_META, 68);
                }
            }
            ExploreView::Books => {
                let title = format!("发现 · {}", truncate(&self.explore_kind_title, 12));
                let info = format!("{} 本 · 第{}页", self.explore_books.len(), self.explore_page);
                self.render_header(canvas, &title, &info);
                if self.explore_books.is_empty() {
                    let m = truncate(&self.message, 60);
                    self.draw_empty_state(canvas, 40, 130, SCREEN_W as i32 - 80, (SUB_BOTTOM_Y100 - 130 - 20).max(120), "没有找到书籍", &m, 0, 85);
                } else {
                    let pages = (self.explore_books.len() + rows - 1) / rows;
                    if self.explore_book_page >= pages { self.explore_book_page = pages.saturating_sub(1); }
                    for i in 0..rows {
                        let idx = self.explore_book_page * rows + i;
                        if idx >= self.explore_books.len() { break; }
                        let (name, sub, intro) = {
                            let sb = &self.explore_books[idx];
                            let sub = if sb.author.trim().is_empty() { sb.last_chapter.clone().unwrap_or_default() } else { format!("{} · {}", truncate(&sb.author, 10), truncate(sb.last_chapter.as_deref().unwrap_or(""), 18)) };
                            (truncate(&sb.name, 24), truncate(&sub, 36), truncate(sb.intro.as_deref().unwrap_or(""), 40))
                        };
                        let y = 130 + i as i32 * 150;
                        draw_ui_card(canvas, 40, y, SCREEN_W as i32 - 80, 142, 170, 2.0);
                        self.font.draw_text(canvas, 64, y + 16, &name, FS_ITEM, 0);
                        self.font.draw_text(canvas, 64, y + 64, &sub, FS_META, 85);
                        self.font.draw_text(canvas, 64, y + 100, &intro, FS_META, 119);
                    }
                }
                self.draw_button(canvas, 56, SUB_BOTTOM_Y100, 320, 100, "返回分类", FS_BUTTON, false);
                self.draw_button(canvas, 560, SUB_BOTTOM_Y100, 320, 100, "上一页", FS_BUTTON, false);
                self.draw_button(canvas, 896, SUB_BOTTOM_Y100, 320, 100, "下一页", FS_BUTTON, false);
                if !self.message.is_empty() && !self.explore_books.is_empty() {
                    let m = truncate(&self.message, 40);
                    self.font.draw_text(canvas, 48, SUB_BOTTOM_Y100 - 50, &m, FS_META, 68);
                }
            }
        }
    }

    fn render_toc(&mut self, canvas: &mut Canvas) {
        let (chapter_idx, toc_page0, chapters) = match &self.reader {
            Some(r) => (r.chapter, r.toc_page, r.chapters.clone()),
            None => return,
        };
        let total = chapters.len();
        let pages = ((total + TOC_ROWS - 1) / TOC_ROWS).max(1);
        let toc_page = toc_page0.min(pages.saturating_sub(1));
        // 顶部导航：返回 + 目录 + 当前章节信息
        draw_icon(canvas, Icon::Back, 44 + (68 - 36) / 2, 14 + (68 - 36) / 2, 36, 0);
        self.ui_font.draw_text_ink_left_center_y(canvas, 120, READER_TOP / 2, "目录", 34, G_INK);
        let meta = if total == 0 { "暂无章节".to_string() } else { format!("共 {} 章 · 当前第 {} 章", total, (chapter_idx + 1).min(total)) };
        let mw = self.ui_font.text_width(&meta, 24) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, SCREEN_W as i32 - 56 - mw, READER_TOP / 2, &meta, 24, G_MUTED);
        canvas.fill_rect(56, READER_TOP - 2, SCREEN_W as i32 - 112, 2, G_SUNK);

        if total == 0 {
            self.ui_font.draw_text_box_centered(canvas, 56, READER_TOP + 10, SCREEN_W as i32 - 112, (TOC_PAGER_Y - READER_TOP - 20).max(120), "暂无章节", FS_H1, G_MUTED);
        } else {
            let title_max = 1136 - 16 - 132;
            for i in 0..TOC_ROWS {
                let idx = toc_page * TOC_ROWS + i;
                if idx >= total { break; }
                let y = TOC_TOP + i as i32 * TOC_ROW_H;
                let cur = idx == chapter_idx;
                if cur {
                    canvas.fill_round_rect(40, y + 4, SCREEN_W as i32 - 80, TOC_ROW_H - 8, 14, G_SURFACE_ALT);
                    canvas.fill_rect(40, y + 18, 6, TOC_ROW_H - 36, 0);
                } else if i + 1 < TOC_ROWS && idx + 1 < total {
                    canvas.fill_rect(56, y + TOC_ROW_H - 2, SCREEN_W as i32 - 112, 2, G_SURFACE_ALT);
                }
                let num = format!("{:03}", idx + 1);
                self.ui_font.draw_text_ink_left_center_y(canvas, 56, y + TOC_ROW_H / 2, &num, 24, if cur { G_INK } else { G_MUTED });
                let title = fit_text(&mut self.font, &chapters[idx].title, FS_ITEM, title_max);
                self.font.draw_text_ink_left_center_y(canvas, 132, y + TOC_ROW_H / 2, &title, FS_ITEM, G_INK);
                if cur {
                    let pill_w = 80; let pill_h = 40;
                    let px = SCREEN_W as i32 - 56 - pill_w;
                    let py = y + (TOC_ROW_H - pill_h) / 2;
                    canvas.fill_round_rect(px, py, pill_w, pill_h, 10, 0);
                    self.draw_centered_text(canvas, px, py, pill_w, pill_h, "当前", 22, 255);
                }
            }
        }

        // 底部分页条：页码 + 上一页 / 下一页
        canvas.fill_rect(56, TOC_RULE_Y, SCREEN_W as i32 - 112, 2, G_SUNK);
        let center_y = TOC_PAGER_Y + TOC_BTN_H / 2;
        let page_label = format!("第 {} / {} 页", toc_page + 1, pages);
        self.ui_font.draw_text_ink_left_center_y(canvas, 56, center_y, &page_label, 28, G_INK2);
        let prev_x = SCREEN_W as i32 - 56 - TOC_BTN_W * 2 - 16;
        let next_x = SCREEN_W as i32 - 56 - TOC_BTN_W;
        for (x, label, enabled) in [(prev_x, "上一页", toc_page > 0), (next_x, "下一页", toc_page + 1 < pages)] {
            if enabled {
                self.draw_button(canvas, x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, label, FS_BODY, false);
            } else {
                canvas.fill_rect(x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, G_SURFACE_ALT);
                canvas.frame_rect(x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, 2, G_BORDER_SOFT);
                self.draw_centered_text(canvas, x, TOC_PAGER_Y, TOC_BTN_W, TOC_BTN_H, label, FS_BODY, G_MUTED_SOFT);
            }
        }
    }

    pub(super) fn reader_more_style() -> u8 {
        std::env::var("LEGADO_MORE_STYLE").ok().and_then(|v| v.trim().parse::<u8>().ok()).unwrap_or(1)
    }

    fn reader_more_items(&mut self) -> Vec<(String, String, bool)> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let book = self.books.iter().find(|b| b.id == book_id).cloned();
        let online = book.as_ref().map(|b| b.is_online).unwrap_or(false);
        let marked = self.is_page_bookmarked();
        let auto_on = self.config.auto_page_turn;
        let auto_label = if auto_on { format!("自动翻页：{}秒", self.config.auto_page_interval.max(1)) } else { "自动翻页：关".to_string() };
        let auto_sub = if auto_on { format!("每 {} 秒自动翻页", self.config.auto_page_interval.max(1)) } else { "关闭自动翻页".to_string() };
        let anim_on = self.config.page_anim;
        let anim_label = if anim_on { "翻页动画：开".to_string() } else { "翻页动画：关".to_string() };
        let reseg_on = book.as_ref().map(|b| b.re_segment).unwrap_or(false);
        let reseg_label = if reseg_on { "重新分段：开".to_string() } else { "重新分段：关".to_string() };
        let sim_on = book.as_ref().map(|b| b.read_simulating).unwrap_or(false);
        let sim_sub = if let Some(b) = &book {
            if b.read_simulating { format!("推算至第 {} 章", simulated_chapters(b)) } else { "关闭".to_string() }
        } else { "关闭".to_string() };
        let rules_on = self.replace_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).count()
            + self.highlight_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).count()
            + self.dict_rules.iter().filter(|r| r.enabled).count()
            + self.txt_toc_rules.iter().filter(|r| r.enable).count();
        let mark_label = if marked { "移除书签" } else { "添加书签" };
        let mark_sub = if marked { "当前页已有书签" } else { "标记当前页" };
        let src_name = book.as_ref().and_then(|b| {
            self.sources.iter().find(|s| s.get("bookSourceUrl").and_then(|v| v.as_str()) == Some(b.source_url.as_str()))
                .and_then(|s| s.get("bookSourceName")).and_then(|v| v.as_str())
        }).unwrap_or("").to_string();
        vec![
            ("搜索内容".to_string(), "全书查找关键词".to_string(), false),
            (auto_label, auto_sub, auto_on),
            ("换源".to_string(), if online && !src_name.is_empty() { format!("当前书源：{}", truncate(&src_name, 10)) } else if online { "切换在线书源".to_string() } else { "仅在线书籍可用".to_string() }, false),
            ("刷新".to_string(), if online { "重新加载本章".to_string() } else { "重新读取本章".to_string() }, false),
            ("离线缓存".to_string(), if online { "缓存整本供离线阅读".to_string() } else { "仅在线书籍可用".to_string() }, false),
            (mark_label.to_string(), mark_sub.to_string(), marked),
            ("规则设置".to_string(), format!("4 类 · {} 条启用", rules_on), false),
            ("模拟追读".to_string(), sim_sub, sim_on),
            (reseg_label, "重排正文段落".to_string(), reseg_on),
            (anim_label, if anim_on { "翻页带过渡动画".to_string() } else { "翻页直接切换".to_string() }, anim_on),
        ]
    }

    fn render_reader_more_menu(&mut self, canvas: &mut Canvas) {
        let style = Self::reader_more_style();
        let items = self.reader_more_items();
        match style {
            2 => {
                let rows = (items.len() + 1) / 2;
                let h = 96 + rows as i32 * 96 + 24;
                canvas.fill_rect(0, 96, SCREEN_W as i32, h, 255);
                canvas.fill_rect(0, 96 + h, SCREEN_W as i32, 3, 170);
                self.ui_font.draw_text(canvas, 60, 120, "更多", FS_H1, G_INK);
                for (idx, (label, _sub, active)) in items.iter().enumerate() {
                    let col = idx % 2; let row = idx / 2;
                    let bx = 60 + col as i32 * 588;
                    let by = 190 + row as i32 * 96;
                    self.draw_button(canvas, bx, by, 564, 84, label, FS_BUTTON, *active);
                }
            }
            3 => {
                canvas.fill_rect(0, 880, SCREEN_W as i32, SCREEN_H as i32 - 880, 255);
                canvas.fill_rect(0, 880, SCREEN_W as i32, 3, 170);
                self.ui_font.draw_text(canvas, 60, 902, "更多", FS_H1, G_INK);
                for (idx, (label, sub, active)) in items.iter().enumerate() {
                    let col = idx % 2; let row = idx / 2;
                    let bx = 60 + col as i32 * 588;
                    let by = 970 + row as i32 * 92;
                    let (w, h) = (564, 84);
                    let r = Canvas::ui_radius(w, h);
                    if *active {
                        canvas.fill_round_rect(bx, by, w, h, r, 0);
                        self.ui_font.draw_text(canvas, bx + 24, by + 12, label, 30, 255);
                        self.ui_font.draw_text(canvas, bx + 24, by + 50, sub, 20, 221);
                    } else {
                        canvas.fill_round_rect(bx, by, w, h, r, G_SURFACE_ALT);
                        canvas.stroke_round_rect(bx, by, w, h, r, 2.0, G_BORDER);
                        self.ui_font.draw_text(canvas, bx + 24, by + 12, label, 30, G_INK);
                        self.ui_font.draw_text(canvas, bx + 24, by + 50, sub, 20, G_MUTED);
                    }
                }
            }
            _ => {
                canvas.fill_rect(0, 860, SCREEN_W as i32, SCREEN_H as i32 - 860, 255);
                canvas.fill_rect(0, 860, SCREEN_W as i32, 3, 170);
                self.ui_font.draw_text(canvas, 60, 882, "更多", FS_H1, G_INK);
                self.ui_font.draw_text(canvas, 60, 972, "阅读", 28, G_MUTED);
                for (idx, (label, _sub, active)) in items.iter().take(6).enumerate() {
                    let col = idx % 3; let row = idx / 3;
                    let bx = 60 + col as i32 * 384;
                    let by = 1022 + row as i32 * 96;
                    self.draw_button(canvas, bx, by, 368, 84, label, FS_BUTTON, *active);
                }
                self.ui_font.draw_text(canvas, 60, 1340, "规则与增强", 28, G_MUTED);
                for (j, (label, _sub, active)) in items.iter().skip(6).enumerate() {
                    let col = j % 2; let row = j / 2;
                    let bx = 60 + col as i32 * 588;
                    let by = 1390 + row as i32 * 96;
                    self.draw_button(canvas, bx, by, 564, 84, label, FS_BUTTON, *active);
                }
            }
        }
    }

    fn render_sim_panel(&mut self, canvas: &mut Canvas) {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        let book = match self.books.iter().find(|b| b.id == book_id).cloned() { Some(b) => b, None => return };
        canvas.fill_rect(0, 870, SCREEN_W as i32, SCREEN_H as i32 - 870, 255);
        canvas.fill_rect(0, 870, SCREEN_W as i32, 3, 170);
        self.ui_font.draw_text(canvas, 60, 894, "模拟追读", FS_H1, G_INK);
        self.ui_font.draw_text(canvas, 60, 954, "按起始章节 + 天数 × 每日章数推算追更进度", FS_META, G_MUTED);
        self.ui_font.draw_text(canvas, 60, 1030, "启用模拟追读", FS_BODY, G_INK);
        self.draw_button(canvas, 980, 1014, 232, 72, if book.read_simulating { "开" } else { "关" }, FS_BODY, book.read_simulating);
        let start_ch = book.sim_start_chapter.unwrap_or(0);
        self.ui_font.draw_text(canvas, 60, 1130, "起始章节", FS_BODY, G_INK);
        self.draw_button(canvas, 780, 1114, 96, 72, "-", 36, false);
        let s_val = format!("第 {} 章", start_ch + 1);
        let vw = self.ui_font.text_width(&s_val, FS_BODY) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 990 - vw / 2, 1150, &s_val, FS_BODY, G_INK);
        self.draw_button(canvas, 1116, 1114, 96, 72, "+", 36, false);
        self.ui_font.draw_text(canvas, 60, 1230, "每日章数", FS_BODY, G_INK);
        self.draw_button(canvas, 780, 1214, 96, 72, "-", 36, false);
        let d_val = format!("{} 章/天", book.sim_daily_chapters);
        let dw = self.ui_font.text_width(&d_val, FS_BODY) as i32;
        self.ui_font.draw_text_ink_left_center_y(canvas, 990 - dw / 2, 1250, &d_val, FS_BODY, G_INK);
        self.draw_button(canvas, 1116, 1214, 96, 72, "+", 36, false);
        let sim = simulated_chapters(&book);
        let mut info = format!("当前推算：第 {} 章 / 共 {} 章", sim, book.chapter_count);
        if book.read_simulating && !book.sim_start_date.trim().is_empty() {
            info.push_str(&format!("（起始日 {}）", book.sim_start_date));
        }
        let info = fit_text(&mut self.font, &info, FS_BODY, 1152);
        self.font.draw_text(canvas, 60, 1326, &info, FS_BODY, G_INK2);
        self.draw_button(canvas, 60, 1460, 1152, 88, "完成", FS_BUTTON, true);
    }

    fn render_reader_search(&mut self, canvas: &mut Canvas) {
        let info = format!("共 {} 条", self.reader_search_results.len());
        self.render_header_back(canvas, "搜索内容", &info);
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::ReaderSearch;
        let keyword = if editing || self.reader_search_keyword.is_empty() { self.ime.display() } else { self.reader_search_keyword.clone() };
        draw_ui_card(canvas, 40, 104, 904, 84, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        if keyword.trim().is_empty() {
            self.font.draw_text_ink_left_center_y(canvas, 68, 146, "输入关键词搜索本书内容", 30, 119);
        } else {
            let shown = fit_text(&mut self.font, &keyword, 32, 740);
            self.font.draw_text_ink_left_center_y(canvas, 68, 146, &shown, 32, G_INK);
            if !editing {
                let cw = self.font.text_width("清除", 22) as i32;
                self.font.draw_text_ink_left_center_y(canvas, 944 - 20 - cw, 146, "清除", 22, G_MUTED);
            }
        }
        self.draw_button(canvas, 976, 104, 256, 84, "搜索", 28, true);
        let results = self.reader_search_results.clone();
        let rows = RSEARCH_ROWS;
        let pages = ((results.len() + rows - 1) / rows).max(1);
        let page = self.reader_search_page.min(pages - 1);
        if results.is_empty() {
            let msg = if self.reader_search_ran && !self.reader_search_keyword.trim().is_empty() { "没有找到匹配内容" } else { "输入关键词搜索本书内容" };
            self.font.draw_text_box_centered(canvas, 40, RSEARCH_TOP, SCREEN_W as i32 - 80, SUB_BOTTOM_Y80 - RSEARCH_TOP, msg, 32, G_MUTED);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= results.len() { break; }
                let h = &results[idx];
                let y = RSEARCH_TOP + i as i32 * RSEARCH_STEP;
                draw_ui_card(canvas, 40, y, SCREEN_W as i32 - 80, RSEARCH_CARD_H, G_BORDER, 2.0);
                let title = fit_text(&mut self.font, &format!("第 {} 章 · {}", h.chapter + 1, h.chapter_title), FS_BODY, 1120);
                self.font.draw_text(canvas, 64, y + 22, &title, FS_BODY, G_INK);
                let ex = fit_text(&mut self.font, &h.excerpt, FS_META, 1120);
                self.font.draw_text(canvas, 64, y + 78, &ex, FS_META, G_MUTED);
            }
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        let ret_w = 260;
        self.draw_button(canvas, 56, py, ret_w, bh, "返回阅读", FS_BODY, false);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_BODY, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_BODY, false);
        let info2 = format!("第 {} / {} 页 · 共 {} 条", page + 1, pages, results.len());
        let iw = self.font.text_width(&info2, FS_META) as i32;
        self.font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - iw) / 2, py + bh / 2, &info2, FS_META, G_MUTED);
        if !self.message.is_empty() {
            let m = fit_text(&mut self.font, &truncate(&self.message, 40), FS_META, SCREEN_W as i32 - 112);
            let mw = self.font.text_width(&m, FS_META) as i32;
            self.font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - mw) / 2, py - 24, &m, FS_META, G_MUTED);
        }
    }

    fn render_bookmarks(&mut self, canvas: &mut Canvas) {
        let (book_id, bookmark_page) = match &self.reader { Some(r) => (r.book_id.clone(), r.bookmark_page), None => return };
        let marks = self.books.iter().find(|b| b.id == book_id).map(|b| b.bookmarks.clone()).unwrap_or_default();
        let chapter_titles: Vec<String> = self.reader.as_ref().map(|r| r.chapters.iter().map(|c| c.title.clone()).collect()).unwrap_or_default();
        self.render_header(canvas, "书签", &format!("共 {} 个", marks.len()));
        let rows = BOOKMARK_ROWS;
        let pages = ((marks.len() + rows - 1) / rows).max(1);
        let page = bookmark_page.min(pages - 1);
        if marks.is_empty() {
            let card_y = 96 + (SUB_BOTTOM_Y80 - 96 - 240) / 2;
            draw_ui_card(canvas, BOOKMARK_CARD_X, card_y, BOOKMARK_CARD_W, 240, G_BORDER, 2.0);
            self.draw_empty_state(canvas, BOOKMARK_CARD_X, card_y, BOOKMARK_CARD_W, 240, "暂无书签", "阅读时长按屏幕，即可为当前页添加书签", G_INK, G_MUTED);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= marks.len() { break; }
                let m = &marks[idx];
                let y = BOOKMARK_TOP + i as i32 * BOOKMARK_STEP;
                draw_ui_card(canvas, BOOKMARK_CARD_X, y, BOOKMARK_CARD_W, BOOKMARK_CARD_H, G_BORDER, 2.0);
                let ct = chapter_titles.get(m.chapter).cloned().unwrap_or_else(|| format!("第 {} 章", m.chapter + 1));
                let title = fit_text(&mut self.font, &format!("第 {} 章 · {}", m.chapter + 1, ct), FS_ITEM, 900);
                self.font.draw_text(canvas, BOOKMARK_CARD_X + 28, y + 22, &title, FS_ITEM, G_INK);
                let ex = if m.excerpt.trim().is_empty() { "（无摘录）".to_string() } else { truncate(m.excerpt.trim(), 36) };
                let ex = fit_text(&mut self.font, &ex, FS_META, 900);
                self.font.draw_text(canvas, BOOKMARK_CARD_X + 28, y + 82, &ex, FS_META, G_MUTED);
                let del_x = BOOKMARK_CARD_X + BOOKMARK_CARD_W - 24 - BOOKMARK_DEL_W;
                let del_y = y + (BOOKMARK_CARD_H - BOOKMARK_DEL_H) / 2;
                self.draw_button(canvas, del_x, del_y, BOOKMARK_DEL_W, BOOKMARK_DEL_H, "删除", FS_BODY, false);
            }
        }
        // 底部统一操作栏（无导航子页面，贴近屏幕底边）
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        let ret_w = 260;
        self.draw_button(canvas, 56, py, ret_w, bh, "返回阅读", FS_BODY, false);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_BODY, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_BODY, false);
        let info = format!("第 {} / {} 页 · 共 {} 个", page + 1, pages, marks.len());
        let iw = self.font.text_width(&info, FS_META) as i32;
        self.font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - iw) / 2, py + bh / 2, &info, FS_META, G_MUTED);
        if !self.message.is_empty() {
            let m = fit_text(&mut self.font, &truncate(&self.message, 40), FS_META, SCREEN_W as i32 - 112);
            let mw = self.font.text_width(&m, FS_META) as i32;
            self.font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - mw) / 2, py - 24, &m, FS_META, G_MUTED);
        }
    }

    fn render_keyboard(&mut self, canvas: &mut Canvas) {
        match self.keyboard_target {
            KeyboardTarget::Search => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索输入", "搜索", &status, hint);
            }
            KeyboardTarget::ReaderSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索内容", "搜索", &status, hint);
            }
            KeyboardTarget::ShelfSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索书库", "搜索", &status, hint);
            }
            KeyboardTarget::ShelfNewCat | KeyboardTarget::ShelfNewCol => {
                let title = if self.keyboard_target == KeyboardTarget::ShelfNewCat { "新建分类" } else { "新建收藏夹" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入名称后点确定" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, title, "确定", &status, hint);
            }
            KeyboardTarget::WebDav => {
                let title = match self.webdav_field { 0 => "WebDAV 地址", 1 => "账号", 2 => "密码", 3 => "目录", 4 => "设备名", _ => "输入" };
                let typed = self.webdav_ime.display();
                let status = if typed.is_empty() { "输入后点确定".to_string() } else { truncate(&typed, 40) };
                let hint = if self.webdav_ime.ascii { "英文直输模式" } else { "点左下可切换英文/符号" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.webdav_ime, title, "确定", &status, hint);
            }
            KeyboardTarget::SourceSearch => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入书源名称 / 网址 / 分组" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "搜索书源", "搜索", &status, hint);
            }
            KeyboardTarget::SourceField => {
                let title = if self.src_edit_path.is_empty() { "编辑字段".to_string() } else { format!("编辑 {}", truncate(&self.src_edit_path, 18)) };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "拼音输入：连打拼音后点候选字上屏" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, &title, "确定", &status, hint);
            }
            KeyboardTarget::SourceGroup => {
                let title = match self.src_group_ctx { 1 => "重命名分组", 2 => "加入分组", 3 => "移出分组", _ => "新增分组" };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "输入分组名称（多个用逗号分隔）";
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, title, "确定", &status, hint);
            }
            KeyboardTarget::SourceUrl => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "http:// 或 https:// 开头的书源 JSON 地址";
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "在线导入地址", "导入", &status, hint);
            }
            KeyboardTarget::SourceDebug => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = if self.ime.ascii { "英文直输模式" } else { "输入搜索关键词" };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "调试关键词", "确定", &status, hint);
            }
            KeyboardTarget::SourceCookie => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "粘贴登录后的 Cookie 字符串";
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "登录 Cookie", "保存", &status, hint);
            }
            KeyboardTarget::SourceCheckKey => {
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                let hint = "用于搜索校验的关键词";
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, "校验关键词", "开始校验", &status, hint);
            }
            KeyboardTarget::NetworkInput => {
                let (title, hint) = match self.net_input_field {
                    0 => ("代理地址", "如 http://127.0.0.1:7890；留空清除"),
                    1 => ("默认 User-Agent", "留空恢复内置默认 UA"),
                    _ => ("Web 访问密码", "留空清除密码并关闭 Web 认证"),
                };
                let status = if self.message.is_empty() { String::new() } else { truncate(&self.message, 26) };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.ime, title, "保存", &status, hint);
            }
            KeyboardTarget::CacheStart | KeyboardTarget::CacheEnd => {
                let title = if self.keyboard_target == KeyboardTarget::CacheStart { "起始章节" } else { "结束章节" };
                let typed: String = self.cache_ime.text.chars().filter(|c| c.is_ascii_digit()).collect();
                let status = if !self.message.is_empty() {
                    self.message.clone()
                } else if typed.is_empty() {
                    "请输入章节序号".to_string()
                } else {
                    format!("第 {} 章", typed)
                };
                keyboard::render(canvas, &mut self.ui_font, &mut self.font, &self.keyboard, &self.cache_ime, title, "确定", &status, "输入数字");
            }
        }
    }

    fn render_search(&mut self, canvas: &mut Canvas) {
        let enabled = self.sources.iter().filter(|s| s.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true)).count();
        self.render_header(canvas, "搜索", &format!("{} 个启用书源", enabled));
        // 顶部搜索栏
        let keyword = if self.keyboard.open {
            self.ime.display()
        } else if !self.search_keyword.is_empty() {
            self.search_keyword.clone()
        } else {
            self.ime.display()
        };
        let editing = self.keyboard.open;
        draw_ui_card(canvas, 40, 104, 904, 84, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        if keyword.trim().is_empty() {
            self.font.draw_text_ink_left_center_y(canvas, 68, 146, "输入书名或作者", 30, 119);
        } else {
            let shown = fit_text(&mut self.font, &keyword, 32, 740);
            self.font.draw_text_ink_left_center_y(canvas, 68, 146, &shown, 32, G_INK);
            let cw = self.font.text_width("清除", 22) as i32;
            self.font.draw_text_ink_left_center_y(canvas, 944 - 20 - cw, 146, "清除", 22, G_MUTED);
        }
        self.draw_button(canvas, 976, 104, 256, 84, "搜索", 28, true);

        // 左侧书源进度栏
        canvas.fill_rect(0, 200, 320, NAV_Y - 200, 244);
        canvas.fill_rect(318, 200, 2, NAV_Y - 200, G_BORDER_SOFT);
        let all_sel = self.search_filter_url.is_none();
        let all_y = 210i32;
        if all_sel {
            canvas.fill_round_rect(12, all_y, 296, 88, 12, G_INK);
        } else {
            draw_ui_card(canvas, 12, all_y, 296, 88, G_BORDER_SOFT, 2.0);
        }
        let col = if all_sel { 255 } else { G_INK };
        self.font.draw_text_ink_left_center_y(canvas, 32, all_y + 44, "全部书源", 26, col);
        let cnt = self.search_hits.len().to_string();
        let cw = self.font.text_width(&cnt, 20) as i32;
        self.font.draw_text_ink_left_center_y(canvas, 288 - cw, all_y + 44, &cnt, 20, if all_sel { 220 } else { G_MUTED });
        let states = self.search_source_states.clone();
        let per = 9usize;
        let pages = ((states.len() + per - 1) / per).max(1);
        if self.search_src_page >= pages { self.search_src_page = pages - 1; }
        let start = self.search_src_page * per;
        for i in 0..per {
            let idx = start + i;
            if idx >= states.len() { break; }
            let st = &states[idx];
            let y = 312 + i as i32 * 110;
            let selected = self.search_filter_url.as_deref() == Some(st.url.as_str());
            if selected {
                canvas.fill_round_rect(12, y, 296, 96, 12, G_INK);
            } else if st.status == 1 {
                draw_ui_card(canvas, 12, y, 296, 96, G_BORDER, 2.0);
                canvas.fill_round_rect(18, y + 16, 6, 64, 3, G_INK);
            }
            let name = fit_text(&mut self.font, &st.name, 24, 210);
            let main_col = if selected { 255 } else { G_INK };
            self.font.draw_text_ink_left_center_y(canvas, 36, y + 34, &name, 24, main_col);
            let status = match st.status {
                0 => "等待".to_string(),
                1 => "搜索中".to_string(),
                2 => format!("完成 {} 条", st.count),
                _ => "失败".to_string(),
            };
            self.font.draw_text_ink_left_center_y(canvas, 36, y + 70, &status, 19, if selected { 220 } else { G_MUTED });
            if st.status == 2 && !selected {
                let cs = st.count.to_string();
                let cw2 = self.font.text_width(&cs, 20) as i32;
                self.font.draw_text_ink_left_center_y(canvas, 288 - cw2, y + 34, &cs, 20, G_MUTED);
            }
        }
        if states.is_empty() {
            self.font.draw_text_box_centered(canvas, 12, 312, 296, (BOTTOM_ROW_Y - 312 - 20).max(120), "暂无可用书源", 26, G_MUTED);
        }
        if pages > 1 {
            // 左侧书源分页按钮下移到底部操作栏高度
            let py = BOTTOM_ROW_Y + (BOTTOM_ROW_H - 64) / 2;
            self.draw_button(canvas, 16, py, 130, 64, "上页", 22, false);
            self.draw_button(canvas, 174, py, 130, 64, "下页", 22, false);
            let info = format!("{}/{}", self.search_src_page + 1, pages);
            let iw = self.font.text_width(&info, 18) as i32;
            self.font.draw_text(canvas, 160 - iw / 2, py - 24, &info, 18, G_MUTED);
        }

        // 右侧进度卡
        let rx = 344i32;
        let rw = SCREEN_W as i32 - 40 - rx;
        draw_ui_card(canvas, rx, 200, rw, 96, G_BORDER, 2.0);
        let elapsed = self.search_started.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
        let left_status = if self.search_searching {
            let cur = if self.search_current.is_empty() { String::new() } else { format!(" · {}", truncate(&self.search_current, 14)) };
            format!("搜索中{}  {}/{} 书源", cur, self.search_done, self.search_total)
        } else if self.search_total > 0 {
            format!("{} 书源 · 成功 {} · 失败 {}", self.search_total, self.search_ok, self.search_fail)
        } else {
            "输入书名或作者".to_string()
        };
        let lf = fit_text(&mut self.font, &left_status, 24, rw - 260);
        self.font.draw_text_ink_left_center_y(canvas, rx + 24, 228, &lf, 24, G_INK);
        let right_s = if self.search_searching {
            format!("已找到 {} 条 · {:.1}s", self.search_hits.len(), elapsed)
        } else {
            format!("已找到 {} 条", self.search_hits.len())
        };
        let rw_t = self.font.text_width(&right_s, 20) as i32;
        self.font.draw_text_ink_left_center_y(canvas, rx + rw - 24 - rw_t, 228, &right_s, 20, G_MUTED);
        let bar_x = rx + 24; let bar_w = rw - 48; let bar_y = 264;
        canvas.fill_rect(bar_x, bar_y, bar_w, 10, G_SUNK);
        let pct = if self.search_total > 0 { (self.search_done as f32 / self.search_total as f32).clamp(0.0, 1.0) } else { 0.0 };
        let fw = (bar_w as f32 * pct).round() as i32;
        if fw > 0 { canvas.fill_rect(bar_x, bar_y, fw, 10, G_INK); }

        // 结果列表（按选中书源筛选）
        let filtered: Vec<SearchHit> = self.search_hits.iter()
            .filter(|h| self.search_filter_url.as_deref().map(|u| h.source_url == u).unwrap_or(true))
            .cloned().collect();
        let rows = 5usize;
        let pages_r = ((filtered.len() + rows - 1) / rows).max(1);
        if self.search_page >= pages_r { self.search_page = pages_r - 1; }
        if filtered.is_empty() {
            let msg = if self.search_searching {
                "正在搜索…".to_string()
            } else if !self.message.is_empty() {
                truncate(&self.message, 40)
            } else {
                "没有找到结果".to_string()
            };
            self.font.draw_text_box_centered(canvas, rx, 312, rw, BOTTOM_ROW_Y - 312, &msg, 32, if self.search_searching { G_MUTED } else { G_INK });
        } else {
            for i in 0..rows {
                let idx = self.search_page * rows + i;
                if idx >= filtered.len() { break; }
                let h = &filtered[idx];
                let y = 312 + i as i32 * 210;
                draw_ui_card(canvas, rx, y, rw, 196, G_BORDER, 2.0);
                let name = truncate(&h.book.name, 20);
                self.font.draw_text(canvas, rx + 24, y + 18, &name, 30, G_INK);
                let src = truncate(&h.source_name, 12);
                let sw = self.font.text_width(&src, 18) as i32 + 28;
                canvas.fill_round_rect(rx + rw - 24 - sw, y + 18, sw, 36, 18, 255);
                canvas.stroke_round_rect(rx + rw - 24 - sw, y + 18, sw, 36, 18, 2.0, G_BORDER_SOFT);
                self.font.draw_text_ink_left_center_y(canvas, rx + rw - 24 - sw + 14, y + 36, &src, 18, G_MUTED);
                let sub = if h.book.author.trim().is_empty() {
                    h.source_name.clone()
                } else {
                    format!("{} · {}", truncate(h.book.author.trim(), 16), truncate(&h.source_name, 16))
                };
                self.font.draw_text(canvas, rx + 24, y + 72, &sub, 22, G_MUTED);
                let last = truncate(h.book.last_chapter.as_deref().unwrap_or(""), 36);
                if !last.is_empty() {
                    self.font.draw_text(canvas, rx + 24, y + 118, &last, 20, G_MUTED_SOFT);
                }
            }
        }
        // 底部操作栏：搜索中显示取消搜索，上一页/下一页在最右，页码居中，统一距导航栏 24px
        let py = BOTTOM_ROW_Y;
        let bh = BOTTOM_ROW_H;
        if self.search_searching {
            self.draw_button(canvas, 40, py, 200, bh, "取消搜索", 24, false);
        }
        let next_x = SCREEN_W as i32 - 40 - 170;
        let prev_x = next_x - 16 - 170;
        self.draw_button(canvas, prev_x, py, 170, bh, "上一页", 24, false);
        self.draw_button(canvas, next_x, py, 170, bh, "下一页", 24, false);
        let info = format!("第 {} / {} 页 · {} 条", self.search_page + 1, pages_r, filtered.len());
        let iw = self.font.text_width(&info, 22) as i32;
        self.font.draw_text_ink_left_center_y(canvas, (SCREEN_W as i32 - iw) / 2, py + bh / 2, &info, 22, G_MUTED);
        self.render_nav(canvas, 2);
    }


    fn render_book_detail(&mut self, canvas: &mut Canvas) {
        let d = match self.detail.clone() { Some(d) => d, None => return };
        if d.switching {
            let rows = 6usize;
            let title = format!("换源 · {}", truncate(&d.title, 14));
            let info = format!("{} 个候选", d.switch_hits.len());
            self.render_header(canvas, &title, &info);
            if d.switch_hits.is_empty() {
                let m = truncate(&self.message, 60);
                self.draw_empty_state(canvas, 40, 110, SCREEN_W as i32 - 80, (SUB_BOTTOM_Y100 - 110 - 20).max(120), "没有可换的书源", &m, 0, 85);
            } else {
                let pages = (d.switch_hits.len() + rows - 1) / rows;
                let page = d.switch_page.min(pages.saturating_sub(1));
                for i in 0..rows {
                    let idx = page * rows + i;
                    if idx >= d.switch_hits.len() { break; }
                    let h = &d.switch_hits[idx];
                    let sub = if h.book.author.trim().is_empty() { h.source_name.clone() } else { format!("{} · {}", truncate(&h.book.author, 10), truncate(&h.source_name, 12)) };
                    let last = truncate(h.book.last_chapter.as_deref().unwrap_or(""), 34);
                    let name = truncate(&h.book.name, 24);
                    let y = 130 + i as i32 * 150;
                    draw_ui_card(canvas, 40, y, SCREEN_W as i32 - 80, 142, 170, 2.0);
                    self.font.draw_text(canvas, 64, y + 14, &name, FS_ITEM, 0);
                    self.font.draw_text(canvas, 64, y + 60, &sub, FS_META, 85);
                    self.font.draw_text(canvas, 64, y + 98, &last, FS_META, 119);
                }
            }
            self.draw_button(canvas, 56, SUB_BOTTOM_Y100, 320, 100, "取消换源", FS_BUTTON, false);
            self.draw_button(canvas, 560, SUB_BOTTOM_Y100, 320, 100, "上一页", FS_BUTTON, false);
            self.draw_button(canvas, 896, SUB_BOTTOM_Y100, 320, 100, "下一页", FS_BUTTON, false);
            if !self.message.is_empty() && !d.switch_hits.is_empty() {
                let m = truncate(&self.message, 40);
                self.font.draw_text(canvas, 48, SUB_BOTTOM_Y100 - 50, &m, FS_META, 68);
            }
            return;
        }
        self.render_header(canvas, "书籍详情", &truncate(&d.source_name, 14));
        let tlines = self.font.wrap_text(&d.title, FS_H1, 1140);
        let mut ty = 130;
        for line in tlines.iter().take(2) {
            self.font.draw_text(canvas, 56, ty, line, FS_H1, 0);
            ty += 58;
        }
        let meta = if d.author.trim().is_empty() { format!("书源：{}", d.source_name) } else { format!("作者：{} · 书源：{}", truncate(&d.author, 12), truncate(&d.source_name, 14)) };
        self.font.draw_text(canvas, 56, ty + 4, &meta, FS_BODY, 85);
        ty += 56;
        if !d.latest.trim().is_empty() {
            self.font.draw_text(canvas, 56, ty, &format!("最新：{}", truncate(&d.latest, 34)), FS_META, 102);
            ty += 46;
        }
        canvas.fill_rect(48, ty + 6, SCREEN_W as i32 - 96, 2, G_BORDER_SOFT);
        ty += 24;
        self.font.draw_text(canvas, 56, ty, "简介", FS_ITEM, 0);
        ty += 46;
        let intro = if d.intro.trim().is_empty() { "（暂无简介）".to_string() } else { d.intro.clone() };
        let ilines = self.font.wrap_text(&intro, FS_BODY, 1140);
        let max_lines = ((SUB_BOTTOM_Y100 - 70 - ty) / 46).max(1) as usize;
        for line in ilines.iter().take(max_lines) {
            self.font.draw_text(canvas, 56, ty, line, FS_BODY, 34);
            ty += 46;
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 40);
            self.font.draw_text(canvas, 48, SUB_BOTTOM_Y100 - 50, &m, FS_META, 68);
        }
        let read_label = if d.book_id.is_some() { "继续阅读" } else { "加入书架并阅读" };
        self.draw_button(canvas, 56, SUB_BOTTOM_Y100, 320, 100, "返回", FS_BUTTON, false);
        self.draw_button(canvas, 392, SUB_BOTTOM_Y100, 320, 100, "换源", FS_BUTTON, false);
        self.draw_button(canvas, 728, SUB_BOTTOM_Y100, 488, 100, read_label, FS_BUTTON, true);
    }

    fn draw_rule_card(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, name: &str, summary: &str, enabled: bool) {
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 2.0);
        let pill_w = 120i32;
        let pill_h = 44i32;
        let px = x + w - 24 - pill_w;
        let py = y + (h - pill_h) / 2;
        let max_w = (px - 24 - (x + 28)).max(120);
        let name_s = fit_text(&mut self.font, name, FS_ITEM, max_w);
        self.font.draw_text(canvas, x + 28, y + 22, &name_s, FS_ITEM, G_INK);
        let sum_s = fit_text(&mut self.font, summary, FS_META, max_w);
        self.font.draw_text(canvas, x + 28, y + 78, &sum_s, FS_META, G_MUTED);
        let label = if enabled { "已启用" } else { "已停用" };
        if enabled {
            canvas.fill_round_rect(px, py, pill_w, pill_h, 22, 0);
        } else {
            canvas.fill_round_rect(px, py, pill_w, pill_h, 22, G_SURFACE_ALT);
            canvas.stroke_round_rect(px, py, pill_w, pill_h, 22, 2.0, G_BORDER);
        }
        let lw = self.font.text_width(label, FS_META) as i32;
        self.font.draw_text_ink_left_center_y(canvas, px + (pill_w - lw) / 2, py + pill_h / 2, label, FS_META, if enabled { 255 } else { G_MUTED });
    }

    fn render_replace(&mut self, canvas: &mut Canvas) {
        let counts: [(usize, usize); 4] = [
            (self.replace_rules.len(), self.replace_rules.iter().filter(|r| r.is_enabled).count()),
            (self.highlight_rules.len(), self.highlight_rules.iter().filter(|r| r.is_enabled).count()),
            (self.dict_rules.len(), self.dict_rules.iter().filter(|r| r.enabled).count()),
            (self.txt_toc_rules.len(), self.txt_toc_rules.iter().filter(|r| r.enable).count()),
        ];
        let total_all: usize = counts.iter().map(|c| c.0).sum();
        self.render_header_back(canvas, "规则设置", &format!("4 类 · {} 条", total_all));
        let cats: [&str; 4] = ["替换净化", "高亮规则", "字典规则", "TXT目录"];
        canvas.fill_rect(0, 96, 300, SCREEN_H as i32 - 96, 244);
        canvas.fill_rect(298, 96, 2, SCREEN_H as i32 - 96, G_BORDER_SOFT);
        let cur = (self.replace_tab as usize).min(3);
        for (i, name) in cats.iter().enumerate() {
            let iy = 120 + i as i32 * 124;
            let on = i == cur;
            let r = Canvas::ui_radius(276, 112);
            if on {
                canvas.fill_round_rect(12, iy, 276, 112, r, 0);
            } else {
                canvas.fill_round_rect(12, iy, 276, 112, r, 255);
                canvas.stroke_round_rect(12, iy, 276, 112, r, 2.0, G_BORDER_SOFT);
            }
            let nm = fit_text(&mut self.font, name, FS_ITEM, 228);
            self.font.draw_text(canvas, 36, iy + 20, &nm, FS_ITEM, if on { 255 } else { G_INK });
            let sub = format!("{} 条 · {} 启用", counts[i].0, counts[i].1);
            self.font.draw_text(canvas, 36, iy + 68, &sub, FS_META, if on { 221 } else { G_MUTED });
        }
        let rx = 324i32;
        let rw = SCREEN_W as i32 - 40 - rx;
        for (i, label) in ["导入规则", "全部启用", "全部停用"].iter().enumerate() {
            self.draw_button(canvas, rx + i as i32 * 304, 116, 284, 80, label, FS_BUTTON, false);
        }
        self.font.draw_text(canvas, rx, 224, cats[cur], FS_H2, G_INK);
        let info = format!("共 {} 条 · 已启用 {}", counts[cur].0, counts[cur].1);
        let iw = self.font.text_width(&info, FS_META) as i32;
        self.font.draw_text_ink_left_center_y(canvas, rx + rw - iw, 244, &info, FS_META, G_MUTED);
        let rows = 7usize;
        let (total, page_raw) = match cur {
            0 => (self.replace_rules.len(), self.replace_page),
            1 => (self.highlight_rules.len(), self.highlight_page),
            2 => (self.dict_rules.len(), self.dict_page),
            _ => (self.txt_toc_rules.len(), self.txt_toc_page),
        };
        let pages = ((total + rows - 1) / rows).max(1);
        let page = page_raw.min(pages - 1);
        if total == 0 {
            let (msg, hint) = match cur {
                0 => ("暂无净化规则".to_string(), "把 Legado 导出的净化规则 JSON 放到\n/mnt/us/legado-kindle/import/replaces/ 后点导入规则"),
                1 => ("暂无高亮规则".to_string(), "把 Legado 导出的高亮规则 JSON 放到\n/mnt/us/legado-kindle/import/replaces/ 后点导入规则"),
                2 => ("暂无字典规则".to_string(), "把 Legado 导出的字典规则 JSON 放到\n/mnt/us/legado-kindle/import/replaces/ 后点导入规则"),
                _ => ("暂无 TXT 目录规则".to_string(), "把 Legado 导出的 TXT 目录规则 JSON 放到\n/mnt/us/legado-kindle/import/replaces/ 后点导入规则"),
            };
            self.draw_empty_state(canvas, rx, 210, rw, (SUB_BOTTOM_Y80 - 210 - 30).max(160), &msg, hint, 85, 85);
        } else {
            for i in 0..rows {
                let idx = page * rows + i;
                if idx >= total { break; }
                let y = 280 + i as i32 * 150;
                let (name, sum, en) = match cur {
                    0 => {
                        let r = &self.replace_rules[idx];
                        (r.name.clone(), format!("{} → {}", truncate(&r.pattern, 26), truncate(&r.replacement, 16)), r.is_enabled)
                    }
                    1 => {
                        let r = &self.highlight_rules[idx];
                        let st = crate::highlight::parse_style(r);
                        let summary = crate::highlight::style_summary(&st);
                        let scope = if r.apply_to_title && r.apply_to_body { "标题+正文" } else if r.apply_to_title { "标题" } else { "正文" };
                        (truncate(&r.display_name(), 24), format!("{} · {} · {}", truncate(&r.pattern, 22), summary, scope), r.is_enabled)
                    }
                    2 => {
                        let r = &self.dict_rules[idx];
                        let show = if r.show_rule.trim().is_empty() { "无显示规则".to_string() } else { truncate(&r.show_rule, 18) };
                        (truncate(&r.name, 24), format!("{} · {}", truncate(&r.url_rule, 36), show), r.enabled)
                    }
                    _ => {
                        let r = &self.txt_toc_rules[idx];
                        let sum = if r.example.trim().is_empty() { truncate(&r.rule, 48) } else { format!("{} · 示例：{}", truncate(&r.rule, 30), truncate(&r.example, 14)) };
                        (truncate(&r.name, 24), sum, r.enable)
                    }
                };
                self.draw_rule_card(canvas, rx, y, rw, 138, &name, &sum, en);
            }
        }
        let py = SUB_BOTTOM_Y80;
        let bh = BOTTOM_ROW_H;
        let ret_w = 260;
        let back_label = if self.replace_back == Screen::Reader { "返回阅读" } else { "返回设置" };
        self.draw_button(canvas, rx, py, ret_w, bh, back_label, FS_BODY, false);
        self.draw_button(canvas, 800, py, 200, bh, "上一页", FS_BODY, false);
        self.draw_button(canvas, 1016, py, 200, bh, "下一页", FS_BODY, false);
        let pinfo = format!("第 {} / {} 页 · 共 {} 条", page + 1, pages, total);
        let piw = self.font.text_width(&pinfo, FS_META) as i32;
        let center = rx + rw / 2;
        self.font.draw_text_ink_left_center_y(canvas, center - piw / 2, py - 22, &pinfo, FS_META, G_MUTED);
        if !self.message.is_empty() {
            let m = fit_text(&mut self.font, &truncate(&self.message, 44), FS_META, rw - 24);
            let mw = self.font.text_width(&m, FS_META) as i32;
            self.font.draw_text_ink_left_center_y(canvas, center - mw / 2, py - 54, &m, FS_META, G_MUTED_SOFT);
        }
    }

    fn render_cache(&mut self, canvas: &mut Canvas) {
        let (book_id, book_title, total, cached_cnt) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.title.clone(), r.chapters.len(), r.chapters.iter().filter(|c| !c.text.trim().is_empty()).count()),
            None => { self.screen = Screen::Shelf; return; }
        };
        let book_url = self.books.iter().find(|b| b.id == book_id).map(|b| b.book_url.clone()).unwrap_or_default();
        // ===== 顶部：返回 + 标题 + 已缓存 =====
        draw_icon(canvas, Icon::Back, CACHE_BACK.0 + (CACHE_BACK.2 - 36) / 2, CACHE_BACK.1 + (CACHE_BACK.3 - 36) / 2, 36, 0);
        self.ui_font.draw_text(canvas, 120, 22, "离线缓存", FS_H1, G_INK);
        let info = format!("已缓存 {}/{} 章", cached_cnt, total);
        let itw = self.ui_font.text_width(&info, FS_META) as i32;
        self.ui_font.draw_text(canvas, SCREEN_W as i32 - 56 - itw, 34, &info, FS_META, G_MUTED_SOFT);
        canvas.fill_rect(0, HEADER_H - 3, SCREEN_W as i32, 3, G_BORDER_SOFT);
        let bt = fit_text(&mut self.font, &format!("《{}》", book_title), FS_BODY, SCREEN_W as i32 - 80);
        self.font.draw_text(canvas, 40, 112, &bt, FS_BODY, G_MUTED);

        // ===== 缓存范围 =====
        self.ui_font.draw_text(canvas, 40, 160, "缓存范围", FS_ITEM, G_INK);
        draw_ui_card(canvas, CACHE_PAD_X, CACHE_RANGE_Y, CACHE_CARD_W, CACHE_RANGE_H, 170, 2.0);
        let label_x = 68;
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_START_Y + 16, "起始章", FS_BODY, G_INK2);
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_END_Y + 16, "结束章", FS_BODY, G_INK2);
        for (row_y, cur, is_end) in [(CACHE_ROW_START_Y, self.cache_start, false), (CACHE_ROW_END_Y, self.cache_end, true)] {
            let editing = self.keyboard.open && ((is_end && self.keyboard_target == KeyboardTarget::CacheEnd) || (!is_end && self.keyboard_target == KeyboardTarget::CacheStart));
            for k in 0..5usize {
                let bx = CACHE_STEP_X[k]; let bw = CACHE_STEP_W[k];
                if k == 2 {
                    canvas.fill_rect(bx, row_y, bw, CACHE_ROW_H, 255);
                    canvas.frame_rect(bx, row_y, bw, CACHE_ROW_H, if editing { 3 } else { 2 }, if editing { G_INK } else { G_BORDER });
                    let val = if editing {
                        let typed: String = self.cache_ime.text.chars().filter(|c| c.is_ascii_digit()).collect();
                        if typed.is_empty() { "…".to_string() } else { typed }
                    } else { format!("{}", cur + 1) };
                    self.draw_centered_text(canvas, bx, row_y, bw, CACHE_ROW_H, &val, FS_BUTTON, G_INK);
                } else {
                    let label = match k { 0 => "-10", 1 => "-1", 3 => "+1", _ => "+10" };
                    self.draw_button(canvas, bx, row_y, bw, CACHE_ROW_H, label, FS_BODY, false);
                }
            }
        }
        self.draw_button(canvas, 790, CACHE_ROW_START_Y, 140, CACHE_ROW_H, "当前章", FS_BODY, false);
        self.draw_button(canvas, 950, CACHE_ROW_START_Y, 160, CACHE_ROW_H, "从头开始", FS_BODY, false);
        self.draw_button(canvas, 790, CACHE_ROW_END_Y, 150, CACHE_ROW_H, "最后50章", FS_BODY, false);
        self.draw_button(canvas, 950, CACHE_ROW_END_Y, 120, CACHE_ROW_H, "末章", FS_BODY, false);
        self.ui_font.draw_text(canvas, label_x, CACHE_ROW_INT_Y + 16, "请求间隔", FS_BODY, G_INK2);
        for (i, (ms, label)) in CACHE_INTERVAL_OPTS.iter().enumerate() {
            let bx = CACHE_INT_X0 + i as i32 * (CACHE_INT_W + CACHE_INT_GAP);
            let on = self.config.cache_interval_ms == *ms;
            self.draw_button(canvas, bx, CACHE_ROW_INT_Y, CACHE_INT_W, CACHE_ROW_H, label, FS_BODY, on);
        }

        // ===== 缓存进度 =====
        self.ui_font.draw_text(canvas, 40, 508, "缓存进度", FS_ITEM, G_INK);
        draw_ui_card(canvas, CACHE_PAD_X, CACHE_PROG_Y, CACHE_CARD_W, CACHE_PROG_H, 170, 2.0);
        let (running, stopping, remaining, rec) = self.cache_display_record(&book_url, &book_title);
        let has_data = running || rec.planned > 0 || rec.success > 0 || rec.fail > 0 || rec.update_time > 0;
        let status = if running && stopping {
            "正在终止缓存…".to_string()
        } else if running {
            format!("正在缓存 · 剩余 {} 章", remaining)
        } else {
            "空闲".to_string()
        };
        self.ui_font.draw_text(canvas, 68, 570, &status, FS_ITEM, G_INK);
        if !running && rec.update_time > 0 {
            let t = format_mmdd_hhmm(rec.update_time);
            let tw = self.ui_font.text_width(&t, FS_META) as i32;
            self.ui_font.draw_text(canvas, CACHE_PAD_X + CACHE_CARD_W - 28 - tw, 576, &t, FS_META, G_MUTED_SOFT);
        }
        let counts = if !has_data {
            "暂无缓存记录".to_string()
        } else if rec.retrying > 0 {
            format!("成功 {} / 计划 {} · 失败 {} · 重试中 {}", rec.success, rec.planned, rec.fail, rec.retrying)
        } else {
            format!("成功 {} / 计划 {} · 失败 {}", rec.success, rec.planned, rec.fail)
        };
        self.font.draw_text(canvas, 68, 630, &counts, FS_BODY, G_INK2);
        let bar_x = 68; let bar_y = 686; let bar_w = CACHE_CARD_W - 56; let bar_h = 20;
        canvas.fill_round_rect(bar_x, bar_y, bar_w, bar_h, 10, G_SUNK);
        if rec.planned > 0 && rec.success > 0 {
            let pct = (rec.success as f32 / rec.planned as f32).clamp(0.0, 1.0);
            let fw = ((bar_w as f32) * pct).round() as i32;
            if fw > 0 { canvas.fill_round_rect(bar_x, bar_y, fw.max(8), bar_h, 10, 0); }
        }
        if !rec.fail_indexes.is_empty() {
            let shown: Vec<String> = rec.fail_indexes.iter().take(CACHE_FAIL_SHOW).map(|i| (i + 1).to_string()).collect();
            let more = if rec.fail_indexes.len() > CACHE_FAIL_SHOW { "…" } else { "" };
            let txt = format!("失败章节：{}{}", shown.join("、"), more);
            let txt = fit_text(&mut self.font, &txt, FS_BODY, CACHE_CARD_W - 56);
            self.font.draw_text(canvas, 68, 738, &txt, FS_BODY, 68);
        }
        if !rec.last_error.is_empty() && has_data && (rec.fail > 0 || rec.retrying > 0 || running) {
            let txt = format!("最近错误：{}", rec.last_error);
            let txt = fit_text(&mut self.font, &txt, FS_META, CACHE_CARD_W - 56);
            self.font.draw_text(canvas, 68, 792, &txt, FS_META, G_MUTED);
        }
        canvas.fill_rect(68, 846, CACHE_CARD_W - 56, 2, G_BORDER_SOFT);
        self.font.draw_text(canvas, 68, 868, "· 按所选范围顺序缓存，已缓存章节计入成功", FS_META, G_MUTED);
        self.font.draw_text(canvas, 68, 914, "· 同一书源串行 1 线程，请求间隔按上方设置限速", FS_META, G_MUTED);
        self.font.draw_text(canvas, 68, 960, "· 单章失败自动重排重试，最多尝试 3 次", FS_META, G_MUTED);
        self.font.draw_text(canvas, 68, 1006, "· 失败重试只重排上一轮失败章节；清空历史不打断运行", FS_META, G_MUTED);

        if !self.message.is_empty() {
            let m = fit_text(&mut self.font, &self.message, FS_META, SCREEN_W as i32 - 80);
            self.font.draw_text(canvas, 40, 1124, &m, FS_META, 68);
        }

        // ===== 四个操作按钮 =====
        let start_enabled = !running && total > 0;
        let retry_enabled = !running && !rec.fail_indexes.is_empty();
        let clear_enabled = has_data;
        let stop_enabled = running && !stopping;
        let actions: [(&str, bool); 4] = [
            ("开始缓存", start_enabled), ("失败重试", retry_enabled), ("清空历史", clear_enabled), ("终止下载", stop_enabled),
        ];
        for (i, (label, enabled)) in actions.iter().enumerate() {
            let bx = CACHE_PAD_X + i as i32 * (CACHE_ACT_W + CACHE_ACT_GAP);
            if *enabled {
                self.draw_button(canvas, bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, label, FS_BUTTON, i == 0);
            } else {
                canvas.fill_rect(bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, 255);
                canvas.frame_rect(bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, 2, G_BORDER_SOFT);
                self.draw_centered_text(canvas, bx, CACHE_ACT_Y, CACHE_ACT_W, CACHE_ACT_H, label, FS_BUTTON, G_BORDER);
            }
        }
        self.font.draw_text(canvas, 40, CACHE_ACT_Y - 48, "缓存期间请保持联网；返回阅读或切屏不会中断缓存任务", FS_META, G_MUTED_SOFT);
    }

    fn render_dialog(&mut self, canvas: &mut Canvas) {
        let (text, detail) = match &self.dialog { Some(d) => (d.text.clone(), d.detail.clone()), None => return };
        let x = 120; let y = 470; let w = 1032; let h = 700;
        draw_ui_card(canvas, x, y, w, h, 68, 4.0);
        canvas.stroke_round_rect(x + 12, y + 12, w - 24, h - 24, Canvas::ui_radius(w - 24, h - 24), 1.5, G_BORDER_SOFT);
        let lines = self.font.wrap_text(&text, FS_H2, (w - 140) as usize);
        let mut ty = y + 80;
        for line in lines.iter().take(3) {
            let tw = self.font.text_width(line, FS_H2) as i32;
            self.font.draw_text(canvas, x + (w - tw) / 2, ty, line, FS_H2, 0);
            ty += 56;
        }
        if !detail.is_empty() {
            let dlines = self.font.wrap_text(&detail, FS_META, (w - 160) as usize);
            let mut dy = y + 260;
            for line in dlines.iter().take(3) {
                let tw = self.font.text_width(line, FS_META) as i32;
                self.font.draw_text(canvas, x + (w - tw) / 2, dy, line, FS_META, 85);
                dy += 38;
            }
        }
        self.draw_button(canvas, 180, 980, 380, 120, "取消", FS_BUTTON, false);
        self.draw_button(canvas, 712, 980, 380, 120, "确定", FS_BUTTON, true);
    }
}
