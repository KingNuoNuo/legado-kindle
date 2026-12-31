use super::*;

/// 首页「在读」书架样式编号（0 网格 / 1 列表为旧样式，2..=7 为新样式）
pub(super) const SHELF_STYLES: [(&str, u8); 8] = [
    ("网格封面", 0),
    ("列表", 1),
    ("微信读书", 2),
    ("Kindle", 3),
    ("Apple Books", 4),
    ("掌阅", 5),
    ("双列信息卡", 6),
    ("纸书目录", 7),
];

pub(super) fn shelf_style_name(style: u8) -> &'static str {
    SHELF_STYLES.iter().find(|(_, id)| *id == style).map(|(n, _)| *n).unwrap_or("网格封面")
}

/// 各样式每页可展示的书籍数量（不含顶部续读卡）
pub(super) fn shelf_style_per_page(style: u8) -> usize {
    match style {
        2 => 6,  // 微信读书 3 列 × 2 行
        3 => 6,  // Kindle 单列 6 行
        4 => 4,  // Apple Books 4 列 × 1 行
        5 => 8,  // 掌阅 4 列 × 2 行
        6 => 8,  // 双列信息卡 2 列 × 4 行
        7 => 8,  // 纸书目录 4 列 × 2 行
        _ => SHELF_PER_PAGE,
    }
}

/// 新样式网格 / 列表几何（逻辑像素，与设计稿一致）
pub(super) struct ShelfGeom {
    pub hero_y: i32,
    pub hero_h: i32,
    pub grid_top: i32,
    pub cols: i32,
    pub rows: i32,
    pub cell_w: i32,
    pub cell_h: i32,
    pub gap_x: i32,
    pub gap_y: i32,
}

pub(super) fn shelf_style_geom(style: u8) -> ShelfGeom {
    match style {
        2 => ShelfGeom { hero_y: 118, hero_h: 212, grid_top: 424, cols: 3, rows: 2, cell_w: 370, cell_h: 532, gap_x: 25, gap_y: 16 },
        3 => ShelfGeom { hero_y: 116, hero_h: 170, grid_top: 372, cols: 1, rows: 6, cell_w: 1160, cell_h: 186, gap_x: 0, gap_y: 0 },
        4 => ShelfGeom { hero_y: 118, hero_h: 600, grid_top: 790, cols: 4, rows: 1, cell_w: 272, cell_h: 496, gap_x: 24, gap_y: 0 },
        5 => ShelfGeom { hero_y: 118, hero_h: 224, grid_top: 424, cols: 4, rows: 2, cell_w: 272, cell_h: 548, gap_x: 24, gap_y: 12 },
        6 => ShelfGeom { hero_y: 118, hero_h: 190, grid_top: 386, cols: 2, rows: 4, cell_w: 568, cell_h: 278, gap_x: 24, gap_y: 12 },
        7 => ShelfGeom { hero_y: 118, hero_h: 208, grid_top: 416, cols: 4, rows: 2, cell_w: 272, cell_h: 496, gap_x: 24, gap_y: 20 },
        _ => ShelfGeom { hero_y: SHELF_HERO_Y, hero_h: SHELF_HERO_H, grid_top: SHELF_GRID_TOP, cols: SHELF_COLS as i32, rows: SHELF_ROWS as i32, cell_w: SHELF_COVER_W, cell_h: SHELF_CARD_H, gap_x: SHELF_GAP_X, gap_y: SHELF_ROW_GAP },
    }
}

/// 顶部筛选胶囊 / 文字标签 / 分段开关的统一布局：(文案, 筛选值, x, y, w, h)
/// 绘制与点击热区共用，保证不同字号档位下两者一致。
pub(super) fn shelf_tabs_layout(ui_font: &mut FontCtx, style: u8) -> Vec<(&'static str, u8, i32, i32, i32, i32)> {
    let mut out = Vec::with_capacity(2);
    match style {
        3 => {
            let cw = 124;
            for (i, (label, filter)) in SHELF_FILTERS.iter().enumerate() {
                out.push((*label, *filter, 56 + i as i32 * cw, 30, cw, 64));
            }
        }
        2 | 4 | 7 => {
            let mut x = 56;
            for (label, filter) in SHELF_FILTERS.iter() {
                let w = if ui_font.supports_all(label) { ui_font.text_width(label, FS_ITEM_TITLE) as i32 } else { FS_ITEM_TITLE as i32 * label.chars().count() as i32 };
                out.push((*label, *filter, x, 24, w, 76));
                x += w + 52;
            }
        }
        _ => {
            let mut x = 56;
            for (label, filter) in SHELF_FILTERS.iter() {
                let tw = if ui_font.supports_all(label) { ui_font.text_width(label, FS_ITEM_TITLE) as i32 } else { FS_ITEM_TITLE as i32 * label.chars().count() as i32 };
                let w = tw + 56;
                out.push((*label, *filter, x, SHELF_CHIP_Y, w, SHELF_CHIP_H));
                x += w + 14;
            }
        }
    }
    out
}

// ===== 动态排版辅助 =====

/// 顺序堆叠文字带：items = [(墨迹高度, 该项之前间距)]，在 [top, bottom] 内尽量保持间距，
/// 空间不足时从后往前压缩间距（下限 2px，仍不足再降到 0），返回每项墨迹中心 y。
/// 空文本高度为 0 的项会被跳过。
pub(super) fn stack_bands(top: i32, bottom: i32, items: &[(i32, i32)]) -> Vec<i32> {
    let mut hs: Vec<i32> = Vec::new();
    let mut gs: Vec<i32> = Vec::new();
    for &(h, g) in items {
        if h <= 0 { continue; }
        hs.push(h);
        gs.push(g.max(0));
    }
    let n = hs.len();
    if n == 0 { return Vec::new(); }
    let avail = (bottom - top).max(0);
    let mut total: i32 = hs.iter().sum::<i32>() + gs.iter().sum::<i32>();
    if total > avail {
        let mut excess = total - avail;
        for floor in [2i32, 0i32] {
            if excess <= 0 { break; }
            for i in (0..n).rev() {
                if excess <= 0 { break; }
                let cut = (gs[i] - floor).max(0).min(excess);
                if cut > 0 { gs[i] -= cut; excess -= cut; }
            }
        }
        total = hs.iter().sum::<i32>() + gs.iter().sum::<i32>();
        let _ = total;
    }
    let mut y = top + gs[0];
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 { y += gs[i]; }
        out.push(y + hs[i] / 2);
        y += hs[i];
    }
    out
}

/// stack_bands 的总高度（用于垂直居中估算）
pub(super) fn stack_total(items: &[(i32, i32)]) -> i32 {
    items.iter().filter(|(h, _)| *h > 0).map(|(h, g)| *h + (*g).max(0)).sum()
}

impl App {
    fn draw_shelf_progress(&self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, pct: i32, rounded: bool) {
        if w <= 0 || h <= 0 { return; }
        let pct = pct.clamp(0, 100);
        let fw = (w as f32 * pct as f32 / 100.0).round() as i32;
        if rounded {
            canvas.fill_round_rect(x, y, w, h, h / 2, G_SUNK);
            if fw > 0 { canvas.fill_round_rect(x, y, fw.max(h).min(w), h, h / 2, G_INK); }
        } else {
            canvas.fill_rect(x, y, w, h, G_SUNK);
            if fw > 0 { canvas.fill_rect(x, y, fw, h, G_INK); }
        }
    }

    fn draw_shelf_pill_btn(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, label: &str) {
        canvas.fill_round_rect(x, y, w, h, h / 2, 0);
        self.draw_centered_text(canvas, x, y, w, h, label, FS_CONTROL, 255);
    }

    fn shelf_status_text(&self) -> String {
        self.import_label().unwrap_or_else(|| if self.message.is_empty() { String::new() } else { truncate(&self.message, 40) })
    }

    /// 续读卡片文案：(百分比, 作者·读至章节·总章数, 已读百分比·总章数, 作者)
    fn shelf_hero_texts(&self, hero: &Book) -> (i32, String, String, String) {
        let pct = self.book_percent(hero);
        let cc = hero.chapter_count.max(1);
        let chap = hero.progress.chapter.min(hero.chapter_count.saturating_sub(1));
        let author = truncate(&clean_book_author(&hero.author), 12);
        let meta = format!("{} · 读至 第 {} 章 · 共 {} 章", author, chap + 1, cc);
        let foot = format!("已读 {}% · 共 {} 章", pct, cc);
        (pct, meta, foot, author)
    }

    fn shelf_book_chapter(&self, b: &Book) -> String {
        let cc = b.chapter_count.max(1);
        let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
        format!("第 {} / {} 章", chap + 1, cc)
    }

    fn draw_shelf_section(&mut self, canvas: &mut Canvas, left: &str, right: &str, cy: i32) {
        self.ui_draw_text_ink(canvas, 56, cy, left, FS_ITEM_TITLE, G_INK);
        let lw = self.ui_ink_width(left, FS_ITEM_TITLE);
        let max_r = (sw() - 112 - lw - 24).max(80);
        let r = self.ui_fit_text(right, FS_META, max_r);
        self.ui_draw_text_ink_right(canvas, sw() - 56, cy, &r, FS_META, G_MUTED_SOFT);
    }

    fn draw_shelf_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, b: &Book) {
        self.draw_cover_image(canvas, x, y, w, h, b, Some(153));
        self.draw_format_tile(canvas, x, y, w, h, b);
    }

    /// 顶部「在读 / 书库」切换：按样式绘制胶囊 / 文字下划线 / 分段开关
    pub(super) fn render_shelf_tabs(&mut self, canvas: &mut Canvas, style: u8) {
        let tabs = shelf_tabs_layout(&mut self.ui_font, style);
        match style {
            3 => {
                let (x, y, w, h) = (56, 30, 248, 64);
                canvas.fill_round_rect(x, y, w, h, 14, 255);
                for (label, filter, tx, ty, tw, th) in tabs {
                    let on = self.shelf_filter == filter;
                    if on {
                        canvas.fill_round_rect(tx + 2, ty + 2, tw - 4, th - 4, 11, 0);
                        self.draw_centered_text(canvas, tx, ty, tw, th, label, FS_CONTROL, 255);
                    } else {
                        self.draw_centered_text(canvas, tx, ty, tw, th, label, FS_CONTROL, G_MUTED);
                    }
                }
                canvas.stroke_round_rect(x, y, w, h, 14, 2.0, G_BORDER);
            }
            2 | 4 | 7 => {
                for (label, filter, tx, ty, tw, th) in tabs {
                    let on = self.shelf_filter == filter;
                    let color = if on { G_INK } else { G_MUTED_SOFT };
                    self.ui_draw_text_ink(canvas, tx, ty + 34, label, FS_ITEM_TITLE, color);
                    if on {
                        canvas.fill_rect(tx, ty + th - 10, tw.max(44), 6, G_INK);
                    }
                }
            }
            _ => {
                for (label, filter, tx, ty, tw, th) in tabs {
                    let on = self.shelf_filter == filter;
                    let cr = Canvas::ui_radius(tw, th);
                    if on {
                        canvas.fill_round_rect(tx, ty, tw, th, cr, 0);
                        self.draw_centered_text(canvas, tx, ty, tw, th, label, FS_CONTROL, 255);
                    } else {
                        canvas.fill_round_rect(tx, ty, tw, th, cr, G_SURFACE_ALT);
                        canvas.stroke_round_rect(tx, ty, tw, th, cr, 3.0, 170);
                        self.draw_centered_text(canvas, tx, ty, tw, th, label, FS_CONTROL, 68);
                    }
                }
            }
        }
    }

    /// 新样式入口：按当前样式渲染续读卡 + 分区标题 + 网格/列表
    pub(super) fn render_shelf_styled(&mut self, canvas: &mut Canvas, books: &[Book], style: u8) {
        let hero = &books[0];
        let grid_books = &books[1..];
        let per_page = shelf_style_per_page(style);
        let max_page = if grid_books.is_empty() { 0 } else { (grid_books.len() - 1) / per_page };
        if self.shelf_page > max_page { self.shelf_page = max_page; }
        match style {
            2 => self.render_shelf_weread(canvas, hero, books, grid_books, max_page),
            3 => self.render_shelf_kindle(canvas, hero, books, grid_books, max_page),
            4 => self.render_shelf_apple(canvas, hero, books, grid_books, max_page),
            5 => self.render_shelf_ireader(canvas, hero, books, grid_books, max_page),
            6 => self.render_shelf_duocan(canvas, hero, books, grid_books, max_page),
            7 => self.render_shelf_paper(canvas, hero, books, grid_books, max_page),
            _ => {}
        }
    }

    /// 样式 2 · 微信读书：文字标签 + 白底续读条 + 3 列大封面
    fn render_shelf_weread(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, meta, foot, _) = self.shelf_hero_texts(hero);
        let cov_w = 112; let cov_h = 158;
        let cov_y = SHELF_HERO_Y + (SHELF_HERO_H - cov_h) / 2;
        self.draw_shelf_cover(canvas, 56, cov_y, cov_w, cov_h, hero);
        let tx = 56 + cov_w + 24;
        let btn_w = 228; let btn_h = 68;
        let btn_x = sw() - 56 - btn_w;
        let btn_y = SHELF_HERO_Y + (SHELF_HERO_H - btn_h) / 2;
        let text_w = (btn_x - 24 - tx).max(200);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, text_w);
        let meta_fit = self.ui_fit_text(&meta, FS_META, text_w);
        let foot_fit = self.ui_fit_text(&foot, FS_META, text_w);
        let th = self.ui_ink_height(&title, FS_TITLE);
        let mh = self.ui_ink_height(&meta_fit, FS_META);
        let fh = self.ui_ink_height(&foot_fit, FS_META);
        let cs = stack_bands(SHELF_HERO_Y, SHELF_HERO_Y + SHELF_HERO_H, &[(th, 12), (mh, 12), (8, 14), (fh, 12)]);
        if cs.len() == 4 {
            self.ui_draw_text_ink(canvas, tx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink(canvas, tx, cs[1], &meta_fit, FS_META, G_MUTED);
            let bar_w = 540.min(text_w);
            self.draw_shelf_progress(canvas, tx, cs[2] - 4, bar_w, 8, pct, true);
            self.ui_draw_text_ink(canvas, tx, cs[3], &foot_fit, FS_META, G_MUTED_SOFT);
        }
        self.draw_shelf_pill_btn(canvas, btn_x, btn_y, btn_w, btn_h, "继续阅读");
        canvas.fill_rect(56, 344, sw() - 112, 2, G_SUNK);

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else {
            let page = format!("共 {} 本 · {}/{}", books.len(), self.shelf_page + 1, max_page + 1);
            page
        };
        self.draw_shelf_section(canvas, "最近阅读", &right, 380);

        let g = shelf_style_geom(2);
        let per_page = shelf_style_per_page(2);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let col = (i as i32) % g.cols; let row = (i as i32) / g.cols;
            let x = 56 + col * (g.cell_w + g.gap_x);
            let y = g.grid_top + row * (g.cell_h + g.gap_y);
            let cw2 = 306; let ch2 = 432;
            let cx = x + (g.cell_w - cw2) / 2;
            self.draw_shelf_cover(canvas, cx, y, cw2, ch2, b);
            let pctb = self.book_percent(b);
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_ITEM_TITLE, g.cell_w - 28);
            let th = self.ui_ink_height(&title, FS_ITEM_TITLE);
            let pct_s = format!("{}%", pctb);
            let pw = self.ui_ink_width(&pct_s, FS_META);
            let author = self.ui_fit_text(&clean_book_author(&b.author), FS_META, (g.cell_w - 28 - pw - 12).max(40));
            let mh = self.ui_ink_height(&author, FS_META).max(self.ui_ink_height(&pct_s, FS_META));
            let cs = stack_bands(y + ch2, y + g.cell_h, &[(th, 10), (mh, 4), (6, 8)]);
            if cs.len() == 3 {
                self.ui_draw_text_ink_center(canvas, x + g.cell_w / 2, cs[0], &title, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink(canvas, x + 14, cs[1], &author, FS_META, G_MUTED);
                self.ui_draw_text_ink_right(canvas, x + g.cell_w - 14, cs[1], &pct_s, FS_META, G_INK);
                self.draw_shelf_progress(canvas, x + 14, cs[2] - 3, g.cell_w - 28, 6, pctb, true);
            }
        }
    }

    /// 样式 3 · Kindle：分段开关 + 文字链接续读 + 单列列表（细分隔线）
    fn render_shelf_kindle(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, meta, foot, _) = self.shelf_hero_texts(hero);
        let _ = foot;
        let cov_w = 104; let cov_h = 146;
        let cov_y = 116 + (170 - cov_h) / 2;
        self.draw_shelf_cover(canvas, 56, cov_y, cov_w, cov_h, hero);
        let tx = 56 + cov_w + 28;
        let link = "继续阅读 ›";
        let link_w = self.ui_ink_width(link, FS_CONTROL);
        let link_x = sw() - 56 - link_w;
        let link_cy = 116 + 85;
        let link_h = self.ui_ink_height(link, FS_CONTROL);
        self.ui_draw_text_ink(canvas, link_x, link_cy, link, FS_CONTROL, G_INK);
        canvas.fill_rect(link_x, link_cy + link_h / 2 + 8, link_w, 3, G_INK);
        let text_w = (link_x - 28 - tx).max(240);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, text_w);
        let meta_fit = self.ui_fit_text(&meta, FS_META, text_w);
        let th = self.ui_ink_height(&title, FS_TITLE);
        let mh = self.ui_ink_height(&meta_fit, FS_META);
        let cs = stack_bands(116, 116 + 170, &[(th, 10), (mh, 10), (6, 14)]);
        if cs.len() == 3 {
            self.ui_draw_text_ink(canvas, tx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink(canvas, tx, cs[1], &meta_fit, FS_META, G_MUTED);
            let pct_s = format!("{}%", pct);
            let pct_w = self.ui_ink_width(&pct_s, FS_META);
            let bar_w = 480.min((text_w - pct_w - 24).max(180));
            self.draw_shelf_progress(canvas, tx, cs[2] - 3, bar_w, 6, pct, false);
            self.ui_draw_text_ink(canvas, tx + bar_w + 20, cs[2], &pct_s, FS_META, G_INK);
        }
        canvas.fill_rect(56, 300, sw() - 112, 2, G_INK);

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else { format!("{} / {} 页", self.shelf_page + 1, max_page + 1) };
        self.draw_shelf_section(canvas, "最近阅读", &right, 338);

        let g = shelf_style_geom(3);
        let per_page = shelf_style_per_page(3);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let row_top = g.grid_top + i as i32 * g.cell_h;
            let cw2 = 88; let ch2 = 124;
            self.draw_shelf_cover(canvas, 56, row_top + (g.cell_h - ch2) / 2, cw2, ch2, b);
            let tx2 = 56 + cw2 + 28;
            let pctb = self.book_percent(b);
            let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
            let meta_b = format!("{} · 读至 第 {} 章", truncate(&clean_book_author(&b.author), 12), chap + 1);
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_ITEM_TITLE, 900);
            let meta_fit = self.ui_fit_text(&meta_b, FS_META, 900);
            let th = self.ui_ink_height(&title, FS_ITEM_TITLE);
            let mh = self.ui_ink_height(&meta_fit, FS_META);
            let items = [(th, 0), (mh, 10), (6, 14)];
            let total = stack_total(&items);
            let top = row_top + ((g.cell_h - total) / 2).max(10);
            let cs = stack_bands(top, row_top + g.cell_h, &items);
            if cs.len() == 3 {
                self.ui_draw_text_ink(canvas, tx2, cs[0], &title, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink(canvas, tx2, cs[1], &meta_fit, FS_META, G_MUTED);
                let pct_s = format!("{}%", pctb);
                let pct_w = self.ui_ink_width(&pct_s, FS_META);
                let bar_w = 560.min((sw() - 56 - 80 - tx2 - pct_w - 24).max(200));
                self.draw_shelf_progress(canvas, tx2, cs[2] - 3, bar_w, 6, pctb, false);
                self.ui_draw_text_ink(canvas, tx2 + bar_w + 20, cs[2], &pct_s, FS_META, G_INK);
            }
            draw_icon(canvas, Icon::ChevronRight, sw() - 56 - 28, row_top + g.cell_h / 2 - 14, 28, 153);
            canvas.fill_rect(56, row_top + g.cell_h - 2, sw() - 112, 2, G_SUNK);
        }
    }

    /// 样式 4 · Apple Books：居中大封面续读 + 4 列最近封面 + 底部书架概览卡
    fn render_shelf_apple(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, meta, foot, _) = self.shelf_hero_texts(hero);
        let cx = sw() / 2;
        let cov_w = 220; let cov_h = 310;
        let cov_y = 122;
        self.draw_shelf_cover(canvas, cx - cov_w / 2, cov_y, cov_w, cov_h, hero);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, sw() - 240);
        let meta_fit = self.ui_fit_text(&meta, FS_META, sw() - 240);
        let foot_fit = self.ui_fit_text(&format!("已读 {}%", pct), FS_META, sw() - 240);
        let _ = foot;
        let th = self.ui_ink_height(&title, FS_TITLE);
        let mh = self.ui_ink_height(&meta_fit, FS_META);
        let fh = self.ui_ink_height(&foot_fit, FS_META);
        let items = [(th, 0), (mh, 10), (8, 14), (fh, 12), (68, 14)];
        let total = stack_total(&items);
        let top = cov_y + cov_h + ((740 - (cov_y + cov_h) - total) / 2).max(12);
        let cs = stack_bands(top, 740, &items);
        if cs.len() == 5 {
            self.ui_draw_text_ink_center(canvas, cx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink_center(canvas, cx, cs[1], &meta_fit, FS_META, G_MUTED);
            self.draw_shelf_progress(canvas, cx - 200, cs[2] - 4, 400, 8, pct, true);
            self.ui_draw_text_ink_center(canvas, cx, cs[3], &foot_fit, FS_META, G_MUTED_SOFT);
            self.draw_shelf_pill_btn(canvas, cx - 130, cs[4] - 34, 260, 68, "继续阅读");
        }

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else { format!("共 {} 本 · {}/{}", books.len(), self.shelf_page + 1, max_page + 1) };
        self.draw_shelf_section(canvas, "最近阅读", &right, 762);

        let g = shelf_style_geom(4);
        let per_page = shelf_style_per_page(4);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let x = 56 + i as i32 * (g.cell_w + g.gap_x);
            let y = g.grid_top;
            self.draw_shelf_cover(canvas, x, y, g.cell_w, 382, b);
            let pctb = self.book_percent(b);
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_ITEM_TITLE, g.cell_w);
            let pct_s = format!("{}%", pctb);
            let pw = self.ui_ink_width(&pct_s, FS_META);
            let author = self.ui_fit_text(&clean_book_author(&b.author), FS_META, (g.cell_w - pw - 12).max(40));
            let th = self.ui_ink_height(&title, FS_ITEM_TITLE);
            let mh = self.ui_ink_height(&author, FS_META).max(self.ui_ink_height(&pct_s, FS_META));
            let cs = stack_bands(y + 382, y + g.cell_h, &[(th, 12), (mh, 6)]);
            if cs.len() == 2 {
                self.ui_draw_text_ink(canvas, x, cs[0], &title, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink(canvas, x, cs[1], &author, FS_META, G_MUTED);
                self.ui_draw_text_ink_right(canvas, x + g.cell_w, cs[1], &pct_s, FS_META, G_INK);
            }
        }

        // 底部书架概览卡（真实数据：总数 / 在读 / 已读完 + 各书进度柱）
        let cx0 = 56; let cw0 = sw() - 112;
        let cy0 = 1310; let ch0 = 170;
        canvas.fill_round_rect(cx0, cy0, cw0, ch0, 18, 255);
        canvas.stroke_round_rect(cx0, cy0, cw0, ch0, 18, 2.0, G_BORDER_SOFT);
        let pcts: Vec<i32> = books.iter().map(|b| self.book_percent(b)).collect();
        let reading = pcts.iter().filter(|p| **p > 0 && **p < 100).count();
        let finished = pcts.iter().filter(|p| **p >= 100).count();
        let t1 = "书架概览".to_string();
        let t2 = format!("共 {} 本 · 在读 {} 本 · 已读完 {} 本", books.len(), reading, finished);
        let th = self.ui_ink_height(&t1, FS_ITEM_TITLE);
        let mh = self.ui_ink_height(&t2, FS_META);
        let cs = stack_bands(cy0, cy0 + ch0, &[(th, 24), (mh, 12)]);
        if cs.len() == 2 {
            self.ui_draw_text_ink(canvas, cx0 + 28, cs[0], &t1, FS_ITEM_TITLE, G_INK);
            let mf = self.ui_fit_text(&t2, FS_META, cw0 - 28 - 360);
            self.ui_draw_text_ink(canvas, cx0 + 28, cs[1], &mf, FS_META, G_MUTED);
        }
        let n = books.len().min(7);
        if n > 0 {
            let bw = 30; let gap = 14;
            let bars_w = n as i32 * bw + (n as i32 - 1) * gap;
            let bx0 = cx0 + cw0 - 32 - bars_w;
            let base = cy0 + ch0 - 30;
            for i in 0..n {
                let pctb = pcts.get(i).copied().unwrap_or(0).clamp(0, 100);
                let bh = 12 + (pctb as f32 * 0.84).round() as i32;
                let bx = bx0 + i as i32 * (bw + gap);
                let color = if i == 0 { G_INK } else { G_BORDER };
                canvas.fill_rect(bx, base - bh, bw, bh, color);
            }
        }
    }

    /// 样式 5 · 掌阅 iReader：进度环续读卡 + 4 列描边卡片（百分比压角徽标 + 章数落底）
    fn render_shelf_ireader(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, meta, foot, _) = self.shelf_hero_texts(hero);
        let (hx, hy, hw, hh) = (56, SHELF_HERO_Y, sw() - 112, SHELF_HERO_H);
        canvas.fill_round_rect(hx, hy, hw, hh, 20, G_SURFACE_ALT);
        canvas.stroke_round_rect(hx, hy, hw, hh, 20, 3.0, 170);
        let cov_w = 136; let cov_h = 192;
        self.draw_shelf_cover(canvas, hx + 16, hy + 16, cov_w, cov_h, hero);
        let tx = hx + 16 + cov_w + 24;
        let btn_x = hx + hw - 280; let btn_w = 240; let btn_h = 62;
        let text_w = (btn_x - 24 - tx).max(220);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, text_w);
        let meta_fit = self.ui_fit_text(&meta, FS_META, text_w);
        let foot_fit = self.ui_fit_text(&foot, FS_META, text_w);
        let th = self.ui_ink_height(&title, FS_TITLE);
        let mh = self.ui_ink_height(&meta_fit, FS_META);
        let fh = self.ui_ink_height(&foot_fit, FS_META);
        let cs = stack_bands(hy, hy + hh, &[(th, 14), (mh, 10), (8, 14), (fh, 12)]);
        if cs.len() == 4 {
            self.ui_draw_text_ink(canvas, tx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink(canvas, tx, cs[1], &meta_fit, FS_META, G_MUTED);
            let bar_w = 600.min(text_w);
            self.draw_shelf_progress(canvas, tx, cs[2] - 4, bar_w, 8, pct, false);
            self.ui_draw_text_ink(canvas, tx, cs[3], &foot_fit, FS_META, G_MUTED_SOFT);
        }
        // 圆形进度环（与续读按钮中心对齐）
        let ring_cx = btn_x + btn_w / 2;
        let ring_cy = hy + 72;
        canvas.stroke_arc(ring_cx as f32, ring_cy as f32, 44.0, 0.0, 360.0, 10.0, G_SUNK);
        if pct > 0 {
            canvas.stroke_arc(ring_cx as f32, ring_cy as f32, 44.0, -90.0, -90.0 + 360.0 * pct as f32 / 100.0, 10.0, G_INK);
        }
        let pct_s = format!("{}%", pct);
        self.ui_draw_text_ink_center(canvas, ring_cx, ring_cy, &pct_s, FS_BODY, G_INK);
        self.draw_shelf_pill_btn(canvas, btn_x, hy + 140, btn_w, btn_h, "继续阅读");

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else { format!("在读 {} 本", books.len()) };
        self.draw_shelf_section(canvas, "最近阅读", &right, 380);

        let g = shelf_style_geom(5);
        let per_page = shelf_style_per_page(5);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let col = (i as i32) % g.cols; let row = (i as i32) / g.cols;
            let x = 56 + col * (g.cell_w + g.gap_x);
            let y = g.grid_top + row * (g.cell_h + g.gap_y);
            canvas.fill_round_rect(x, y, g.cell_w, g.cell_h, 16, 255);
            canvas.stroke_round_rect(x, y, g.cell_w, g.cell_h, 16, 2.0, 197);
            let cw2 = 240; let ch2 = 360;
            let cx = x + (g.cell_w - cw2) / 2;
            self.draw_shelf_cover(canvas, cx, y + 14, cw2, ch2, b);
            let pctb = self.book_percent(b);
            // 封面左下角百分比徽标
            let pct_s = format!("{}%", pctb);
            let pw = self.ui_ink_width(&pct_s, FS_META);
            let ph = self.ui_ink_height(&pct_s, FS_META);
            let bw = pw + 18; let bh = ph + 12;
            let bx = cx + 8; let by = y + 14 + ch2 - 8 - bh;
            canvas.fill_round_rect(bx, by, bw, bh, 6, 255);
            canvas.stroke_round_rect(bx, by, bw, bh, 6, 2.0, G_INK);
            self.ui_draw_text_ink_center(canvas, bx + bw / 2, by + bh / 2, &pct_s, FS_META, G_INK);
            // 底部信息自下而上排布：章数 -> 进度条 -> 作者 -> 书名（单行）
            let chap_s = self.shelf_book_chapter(b);
            let ch_s = self.ui_fit_text(&chap_s, FS_META, cw2);
            let author = self.ui_fit_text(&clean_book_author(&b.author), FS_META, cw2);
            let ch_h = self.ui_ink_height(&ch_s, FS_META);
            let a_h = self.ui_ink_height(&author, FS_META);
            let bottom = y + g.cell_h;
            let ch_cy = bottom - 16 - ch_h / 2;
            let bar_y = bottom - 16 - ch_h - 14 - 8;
            let a_cy = bar_y - 14 - a_h / 2;
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_BODY, cw2);
            let th = self.ui_ink_height(&title, FS_BODY);
            let title_cy = (y + 14 + ch2 + 8 + th / 2).min(a_cy - a_h / 2 - 6 - th / 2).max(y + 14 + ch2 + 4 + th / 2);
            self.ui_draw_text_ink(canvas, cx, title_cy, &title, FS_BODY, G_INK);
            self.ui_draw_text_ink(canvas, cx, a_cy, &author, FS_META, G_MUTED);
            self.draw_shelf_progress(canvas, cx, bar_y, cw2, 8, pctb, false);
            self.ui_draw_text_ink(canvas, cx, ch_cy, &ch_s, FS_META, G_MUTED_SOFT);
        }
    }

    /// 样式 6 · 豆瓣/多看：紧凑续读条 + 2 列横向信息卡（一屏 8 本）
    fn render_shelf_duocan(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, meta, foot, _) = self.shelf_hero_texts(hero);
        let _ = foot;
        let (hx, hy, hw, hh) = (56, SHELF_HERO_Y, sw() - 112, 190);
        canvas.fill_round_rect(hx, hy, hw, hh, 18, G_SURFACE_ALT);
        canvas.stroke_round_rect(hx, hy, hw, hh, 18, 2.0, 170);
        let cov_w = 100; let cov_h = 140;
        self.draw_shelf_cover(canvas, hx + 16, hy + (hh - cov_h) / 2, cov_w, cov_h, hero);
        let tx = hx + 16 + cov_w + 24;
        let btn_w = 210; let btn_h = 60;
        let btn_x = hx + hw - 24 - btn_w;
        let btn_y = hy + (hh - btn_h) / 2;
        let text_w = (btn_x - 24 - tx).max(220);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, text_w);
        let meta_fit = self.ui_fit_text(&meta, FS_META, text_w);
        let th = self.ui_ink_height(&title, FS_TITLE);
        let mh = self.ui_ink_height(&meta_fit, FS_META);
        let foot_fit = self.ui_fit_text(&format!("已读 {}%", pct), FS_META, text_w);
        let fh = self.ui_ink_height(&foot_fit, FS_META);
        let cs = stack_bands(hy, hy + hh, &[(th, 12), (mh, 8), (8, 12), (fh, 10)]);
        if cs.len() == 4 {
            self.ui_draw_text_ink(canvas, tx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink(canvas, tx, cs[1], &meta_fit, FS_META, G_MUTED);
            let bar_w = 520.min(text_w);
            self.draw_shelf_progress(canvas, tx, cs[2] - 4, bar_w, 8, pct, false);
            self.ui_draw_text_ink(canvas, tx, cs[3], &foot_fit, FS_META, G_MUTED_SOFT);
        }
        self.draw_shelf_pill_btn(canvas, btn_x, btn_y, btn_w, btn_h, "继续阅读");

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else { format!("共 {} 本", books.len()) };
        self.draw_shelf_section(canvas, "最近阅读", &right, 352);

        let g = shelf_style_geom(6);
        let per_page = shelf_style_per_page(6);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let col = (i as i32) % g.cols; let row = (i as i32) / g.cols;
            let x = 56 + col * (g.cell_w + g.gap_x);
            let y = g.grid_top + row * (g.cell_h + g.gap_y);
            canvas.fill_round_rect(x, y, g.cell_w, g.cell_h, 16, 255);
            canvas.stroke_round_rect(x, y, g.cell_w, g.cell_h, 16, 2.0, 200);
            let cw2 = 120; let ch2 = 170;
            self.draw_shelf_cover(canvas, x + 16, y + (g.cell_h - ch2) / 2, cw2, ch2, b);
            let tx2 = x + 152;
            let pctb = self.book_percent(b);
            let pct_s = format!("{}%", pctb);
            let pw = self.ui_ink_width(&pct_s, FS_ITEM_TITLE);
            let title_max = (x + g.cell_w - 28 - pw - 16 - tx2).max(120);
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_ITEM_TITLE, title_max);
            let cc = b.chapter_count.max(1);
            let chap = b.progress.chapter.min(b.chapter_count.saturating_sub(1));
            let ch_s = format!("读至 第 {} 章 · 共 {} 章", chap + 1, cc);
            let ch_fit = self.ui_fit_text(&ch_s, FS_META, g.cell_w - 152 - 28);
            let author = self.ui_fit_text(&clean_book_author(&b.author), FS_META, g.cell_w - 152 - 28);
            let th = self.ui_ink_height(&title, FS_ITEM_TITLE);
            let mh = self.ui_ink_height(&author, FS_META);
            let ch_h = self.ui_ink_height(&ch_fit, FS_META);
            let foot_fit = self.ui_fit_text(&format!("已读 {}%", pctb), FS_META, g.cell_w - 152 - 28);
            let fh = self.ui_ink_height(&foot_fit, FS_META);
            let items = [(th, 0), (mh, 10), (ch_h, 10)];
            let total = th + 10 + mh + 10 + ch_h + 16 + 8 + 12 + fh;
            let top = y + ((g.cell_h - total) / 2).max(18);
            let cs = stack_bands(top, y + g.cell_h, &items);
            if cs.len() == 3 {
                self.ui_draw_text_ink(canvas, tx2, cs[0], &title, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink_right(canvas, x + g.cell_w - 28, cs[0], &pct_s, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink(canvas, tx2, cs[1], &author, FS_META, G_MUTED);
                self.ui_draw_text_ink(canvas, tx2, cs[2], &ch_fit, FS_META, G_MUTED_SOFT);
                let bar_y = cs[2] + ch_h / 2 + 16;
                self.draw_shelf_progress(canvas, tx2, bar_y, 340, 8, pctb, false);
                self.ui_draw_text_ink(canvas, tx2, bar_y + 8 + 12 + fh / 2, &foot_fit, FS_META, G_MUTED_SOFT);
            }
        }
    }

    /// 样式 7 · 纸书目录：衬线感文字标签 + 双细线 + 无卡片 4 列封面
    fn render_shelf_paper(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], max_page: usize) {
        let (pct, _, _, author) = self.shelf_hero_texts(hero);
        let cov_w = 116; let cov_h = 164;
        self.draw_shelf_cover(canvas, 56, 122, cov_w, cov_h, hero);
        let tx = 56 + cov_w + 24;
        let link = "继续阅读 →";
        let link_w = self.ui_ink_width(link, FS_CONTROL);
        let link_x = sw() - 56 - link_w;
        let link_cy = 118 + 58;
        let link_h = self.ui_ink_height(link, FS_CONTROL);
        self.ui_draw_text_ink(canvas, link_x, link_cy, link, FS_CONTROL, G_INK);
        canvas.fill_rect(link_x, link_cy + link_h / 2 + 8, link_w, 2, G_INK);
        let text_w = (link_x - 28 - tx).max(240);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), FS_TITLE, text_w);
        let cc = hero.chapter_count.max(1);
        let chap = hero.progress.chapter.min(hero.chapter_count.saturating_sub(1));
        let m1 = format!("{} · 读至 第 {} 章", author, chap + 1);
        let m2 = format!("已读 {}% · 共 {} 章", pct, cc);
        let m1_fit = self.ui_fit_text(&m1, FS_META, text_w);
        let m2_fit = self.ui_fit_text(&m2, FS_META, text_w);
        let th = self.ui_ink_height(&title, FS_TITLE);
        let m1h = self.ui_ink_height(&m1_fit, FS_META);
        let m2h = self.ui_ink_height(&m2_fit, FS_META);
        let cs = stack_bands(118, 326, &[(th, 6), (m1h, 12), (m2h, 8), (4, 14)]);
        if cs.len() == 4 {
            self.ui_draw_text_ink(canvas, tx, cs[0], &title, FS_TITLE, G_INK);
            self.ui_draw_text_ink(canvas, tx, cs[1], &m1_fit, FS_META, G_MUTED);
            self.ui_draw_text_ink(canvas, tx, cs[2], &m2_fit, FS_META, G_MUTED_SOFT);
            let bar_w = 520.min(text_w);
            self.draw_shelf_progress(canvas, tx, cs[3] - 2, bar_w, 4, pct, false);
        }
        canvas.fill_rect(56, 326, sw() - 112, 4, G_INK);
        canvas.fill_rect(56, 336, sw() - 112, 2, G_BORDER);

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
            return;
        }
        let status = self.shelf_status_text();
        let right = if !status.is_empty() { status } else { format!("第 {} / {} 页", self.shelf_page + 1, max_page + 1) };
        self.draw_shelf_section(canvas, "最近在读", &right, 372);

        let g = shelf_style_geom(7);
        let per_page = shelf_style_per_page(7);
        let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
        for (i, b) in page_books.iter().enumerate() {
            let col = (i as i32) % g.cols; let row = (i as i32) / g.cols;
            let x = 56 + col * (g.cell_w + g.gap_x);
            let y = g.grid_top + row * (g.cell_h + g.gap_y);
            self.draw_shelf_cover(canvas, x, y, g.cell_w, 382, b);
            let pctb = self.book_percent(b);
            let title = self.ui_fit_text(&clean_book_title(&b.title), FS_ITEM_TITLE, g.cell_w);
            let pct_s = format!("{}%", pctb);
            let pw = self.ui_ink_width(&pct_s, FS_META);
            let author = self.ui_fit_text(&clean_book_author(&b.author), FS_META, (g.cell_w - pw - 12).max(40));
            let th = self.ui_ink_height(&title, FS_ITEM_TITLE);
            let mh = self.ui_ink_height(&author, FS_META).max(self.ui_ink_height(&pct_s, FS_META));
            let cs = stack_bands(y + 382, y + g.cell_h, &[(th, 14), (mh, 6), (4, 10)]);
            if cs.len() == 3 {
                self.ui_draw_text_ink(canvas, x, cs[0], &title, FS_ITEM_TITLE, G_INK);
                self.ui_draw_text_ink(canvas, x, cs[1], &author, FS_META, G_MUTED);
                self.ui_draw_text_ink_right(canvas, x + g.cell_w, cs[1], &pct_s, FS_META, G_INK);
                self.draw_shelf_progress(canvas, x, cs[2] - 2, g.cell_w, 4, pctb, false);
            }
        }
        let foot_l = format!("共 {} 本 · 按最近阅读排序", books.len());
        let foot_r = format!("第 {} / {} 页", self.shelf_page + 1, max_page + 1);
        self.ui_draw_text_ink(canvas, 56, 1462, &foot_l, FS_META, G_MUTED_SOFT);
        self.ui_draw_text_ink_right(canvas, sw() - 56, 1462, &foot_r, FS_META, G_MUTED_SOFT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_bands_keeps_order_and_no_overlap() {
        let items = [(46, 14), (30, 12), (8, 14), (30, 12)];
        let cs = stack_bands(118, 330, &items);
        assert_eq!(cs.len(), 4);
        // 每项墨迹区间不重叠
        let hs = [46, 30, 8, 30];
        for i in 0..3 {
            let bottom_i = cs[i] + hs[i] / 2;
            let top_next = cs[i + 1] - hs[i + 1] / 2;
            assert!(top_next >= bottom_i, "band {i} overlaps next");
        }
        assert!(cs[3] + hs[3] / 2 <= 330);
    }

    #[test]
    fn stack_bands_compresses_gaps_when_tight() {
        let items = [(44, 10), (35, 10), (35, 10)];
        let cs = stack_bands(0, 120, &items);
        assert_eq!(cs.len(), 3);
        for i in 0..2 {
            let bottom_i = cs[i] + [44, 35, 35][i] / 2;
            let top_next = cs[i + 1] - [44, 35, 35][i + 1] / 2;
            assert!(top_next >= bottom_i, "compressed bands must not overlap");
        }
    }

    #[test]
    fn style_page_sizes() {
        assert_eq!(shelf_style_per_page(2), 6);
        assert_eq!(shelf_style_per_page(3), 6);
        assert_eq!(shelf_style_per_page(4), 4);
        assert_eq!(shelf_style_per_page(5), 8);
        assert_eq!(shelf_style_per_page(6), 8);
        assert_eq!(shelf_style_per_page(7), 8);
        assert_eq!(shelf_style_name(2), "微信读书");
        assert_eq!(shelf_style_name(7), "纸书目录");
    }
}
