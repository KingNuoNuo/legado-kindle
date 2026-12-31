use super::*;

/// 首页「在读」书架样式编号（0 网格 / 1 列表为旧样式，2..=7 为新样式）
pub(super) const SHELF_STYLES: [(&str, u8); 9] = [
    ("网格封面", 0),
    ("列表", 1),
    ("微信读书", 2),
    ("Kindle", 3),
    ("Apple Books", 4),
    ("掌阅", 5),
    ("双列信息卡", 6),
    ("纸书目录", 7),
    ("可爱风", 8),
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
        8 => 3,  // 可爱风 3 列 × 1 行（上方为问候/在读卡/数据卡/每日书签）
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
        8 => ShelfGeom { hero_y: 322, hero_h: 460, grid_top: 1090, cols: 3, rows: 1, cell_w: 376, cell_h: 234, gap_x: 16, gap_y: 0 },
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
        2 | 4 | 7 | 8 => {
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
            2 | 4 | 7 | 8 => {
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
            8 => self.render_shelf_cute(canvas, hero, books, grid_books, max_page),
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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 380);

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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 338);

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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 762);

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
        let g5 = shelf_style_geom(5);
        let (hx, hy, hw, hh) = (56, g5.hero_y, sw() - 112, g5.hero_h);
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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 380);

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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 352);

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
        self.draw_shelf_section(canvas, "书桌上的书 · 最近阅读", &right, 372);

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

    // ======================= 样式 8 · 可爱风 =======================

    fn cute_cover_font_draw_centered(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, base: u32, color: u8) {
        if text.is_empty() { return; }
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        font.draw_text_box_centered(canvas, x, y, w, h, text, size, color);
        font.min_eff_px = saved;
    }

    /// 封面小角标用：按墨迹在矩形内严格居中，不附加 draw_text_box_centered 的内边距，避免文字被省略。
    fn cute_cover_draw_centered_tight(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, base: u32, color: u8) {
        if text.is_empty() { return; }
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let (ink_left, ink_w, mn, mx) = font.measure_ink(text, size);
        let tx = x + (w - ink_w) / 2 - ink_left;
        let baseline = y + h / 2 - (mn + mx) / 2;
        // measure_ink 按 eff(size) 取墨迹，draw_text 也按 eff(size) 栅格化；若再减 size 会把基线压低 (eff-size) 像素
        font.draw_text_baseline(canvas, tx, baseline, text, size, color);
        font.min_eff_px = saved;
    }

    fn cute_cover_text_width(&mut self, text: &str, base: u32) -> i32 {
        if text.is_empty() { return 0; }
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let w = font.text_width(text, size) as i32;
        font.min_eff_px = saved;
        w
    }

    fn cute_cover_wrap(&mut self, text: &str, base: u32, max_w: i32) -> Vec<String> {
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let lines = font.wrap_text(text, size, max_w.max(1) as usize);
        font.min_eff_px = saved;
        lines
    }

    fn cute_cover_fit(&mut self, text: &str, base: u32, max_w: i32) -> String {
        if text.is_empty() || max_w <= 0 { return String::new(); }
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let mut out = text.to_string();
        if font.text_width(&out, size) as i32 > max_w {
            let chars: Vec<char> = out.chars().collect();
            let mut n = chars.len();
            loop {
                if n == 0 { out.clear(); break; }
                n -= 1;
                let mut t: String = chars[..n].iter().collect();
                t.push('…');
                if font.text_width(&t, size) as i32 <= max_w { out = t; break; }
            }
        }
        font.min_eff_px = saved;
        out
    }

    fn cute_cover_ink(&mut self, text: &str, base: u32) -> (i32, i32, i32, i32) {
        let size = self.cover_size(base);
        let use_ui = self.ui_font.supports_all(text);
        let font: &mut FontCtx = if use_ui { &mut self.ui_font } else { &mut self.font };
        let saved = font.min_eff_px;
        font.min_eff_px = 0;
        let r = font.measure_ink(text, size);
        font.min_eff_px = saved;
        r
    }

    /// 可爱风动态封面：真实封面直接绘制；无封面按书名哈希选底板/贴纸并动态排书名作者；
    /// 统一左侧书脊封装条 + 右下角大号格式角标。
    fn draw_cute_cover(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, b: &Book) {
        let radius = if w >= 240 { 14 } else { 10 };
        let spine_w = ((w as f32 * 0.075).round() as i32).max(6);
        // 右下角大号格式角标：先算好尺寸，供占位封面的作者行避让
        let badge_label = book_type_label(b).trim().to_uppercase();
        let badge = if badge_label.is_empty() {
            None
        } else {
            let bbase = ((w as f32 * 0.095).round() as u32).clamp(15, 26);
            let tw = self.cute_cover_text_width(&badge_label, bbase);
            let (_, _, mn, mx) = self.cute_cover_ink(&badge_label, bbase);
            let th = (mx - mn).max(1);
            let padx = ((bbase as f32 * 0.40).round() as i32).max(6);
            let pady = ((bbase as f32 * 0.32).round() as i32).max(5);
            let bw = tw + padx * 2;
            let bh = th + pady * 2;
            let margin = if w >= 240 { 10 } else { 8 };
            Some((badge_label, bbase, bw, bh, x + w - margin - bw, y + h - margin - bh))
        };
        let has_img = self.cover_has_image(b);
        let title = clean_book_title(&b.title);
        let hsh = cute_hash(&title);
        if has_img {
            self.draw_cover_image(canvas, x, y, w, h, b, None);
        } else {
            let variant = (hsh % 4) as usize;
            let bg = match variant { 0 => 221u8, 1 => 238, 2 => 255, _ => 242 };
            canvas.fill_round_rect(x, y, w, h, radius, bg);
            let inner_x = x + spine_w;
            let inner_w = w - spine_w;
            match variant {
                0 => {
                    let px = inner_x + (inner_w as f32 * 0.08) as i32;
                    let pw = (inner_w as f32 * 0.82) as i32;
                    let py = y + (h as f32 * 0.06) as i32;
                    let ph = (h as f32 * 0.48) as i32;
                    canvas.fill_round_rect(px, py, pw, ph, 8, 255);
                    canvas.stroke_round_rect(px, py, pw, ph, 8, 2.0, 0);
                    let ly = y + (h as f32 * 0.72) as i32;
                    canvas.fill_rect(px, ly, pw, 2, 0);
                }
                1 => {
                    let px = inner_x + (inner_w as f32 * 0.07) as i32;
                    let pw = (inner_w as f32 * 0.84) as i32;
                    let py = y + (h as f32 * 0.06) as i32;
                    let ph = (h as f32 * 0.44) as i32;
                    canvas.fill_round_rect(px, py, pw, ph, 10, 255);
                    canvas.stroke_round_rect(px, py, pw, ph, 10, 2.0, 0);
                }
                2 => {
                    let lx = inner_x + (inner_w as f32 * 0.06) as i32;
                    let lw = (inner_w as f32 * 0.88) as i32;
                    canvas.fill_rect(lx, y + (h as f32 * 0.05) as i32, lw, 2, 0);
                    canvas.fill_rect(lx, y + h - (h as f32 * 0.05) as i32 - 2, lw, 2, 0);
                }
                _ => {
                    let fx = inner_x + (inner_w as f32 * 0.05) as i32;
                    let fw = (inner_w as f32 * 0.90) as i32;
                    let fy = y + (h as f32 * 0.035) as i32;
                    let fh = h - (h as f32 * 0.07) as i32;
                    cute_dashed_frame(canvas, fx, fy, fw, fh, 0);
                }
            }
            // 标题（最多 3 行，居中自适应）
            let pad = ((w as f32 * 0.055).round() as i32).max(4);
            let tx = x + spine_w + pad;
            let tw = (w - spine_w - pad * 2).max(20);
            let base = ((w as f32 * 0.18).round() as u32).clamp(14, 34);
            let max_lines = if w >= 240 { 3 } else { 2 };
            let mut lines = self.cute_cover_wrap(&title, base, tw);
            if lines.is_empty() { lines.push("无题".to_string()); }
            if lines.len() > max_lines {
                lines.truncate(max_lines);
                let last = lines.pop().unwrap_or_default();
                let mut chars: Vec<char> = last.chars().collect();
                let fitted = loop {
                    if chars.is_empty() { break "…".to_string(); }
                    let mut cand: String = chars.iter().collect();
                    cand.push('…');
                    if self.cute_cover_text_width(&cand, base) <= tw { break cand; }
                    chars.pop();
                };
                lines.push(fitted);
            }
            let mut hs: Vec<i32> = Vec::new();
            for l in &lines { let (_, _, mn, mx) = self.cute_cover_ink(l, base); hs.push((mx - mn).max(1)); }
            let gap = if w >= 240 { 6 } else { 4 };
            let total: i32 = hs.iter().sum::<i32>() + gap * (lines.len() as i32 - 1).max(0);
            let area_y = y + (h as f32 * 0.13) as i32;
            let area_h = (h as f32 * 0.46) as i32;
            let mut cy0 = area_y + ((area_h - total) / 2).max(0);
            for (i, l) in lines.iter().enumerate() {
                self.cute_cover_font_draw_centered(canvas, tx, cy0, tw, hs[i], l, base, 0);
                cy0 += hs[i] + gap;
            }
            // 装饰贴纸
            let ss = ((w as f32 * 0.27).round() as i32).max(24);
            let scx = x + (w + spine_w) / 2;
            let scy = y + (h as f32 * 0.72) as i32;
            super::cute_art::draw_sticker(canvas, (hsh % 5) as usize, scx - ss / 2, scy - ss / 2, ss, ss, bg);
            // 作者（左下留白，避开右下角格式角标）
            let author = clean_book_author(&b.author);
            let abase = ((w as f32 * 0.05).round() as u32).clamp(9, 16);
            let aw = if let Some((_, _, bw, _, bx, _)) = &badge {
                (*bx - tx - 8).max(20).min(tw)
            } else { tw };
            let afit = self.cute_cover_fit(&author, abase, aw);
            if !afit.is_empty() {
                let (_, _, mn, mx) = self.cute_cover_ink(&afit, abase);
                let ah = (mx - mn).max(1);
                let ay = y + h - ((h as f32 * 0.06) as i32) - ah;
                self.cute_cover_font_draw_centered(canvas, tx, ay, aw, ah, &afit, abase, 0);
            }
        }
        // 书脊封装条
        canvas.fill_round_rect(x + 2, y + 2, spine_w, h - 4, (radius - 3).max(3), 221);
        canvas.stroke_round_rect(x + 2, y + 2, spine_w, h - 4, (radius - 3).max(3), 1.6, 0);
        // 外描边
        canvas.stroke_round_rect(x, y, w, h, radius, 3.0, 0);
        // 右下角格式角标（大号，严格居中）
        if let Some((label, bbase, bw, bh, bx, by)) = badge {
            let br = (bh / 2).min(10).max(6);
            canvas.fill_round_rect(bx, by, bw, bh, br, 255);
            canvas.stroke_round_rect(bx, by, bw, bh, br, 2.0, 0);
            self.cute_cover_draw_centered_tight(canvas, bx, by, bw, bh, &label, bbase, 0);
        }
    }

    fn draw_cute_icon_btn(&mut self, canvas: &mut Canvas, r: (i32, i32, i32, i32), label: &str, kind: u8) {
        let (x, y, w, h) = r;
        canvas.fill_round_rect(x, y, w, h, 16, 255);
        canvas.stroke_round_rect(x, y, w, h, 16, 2.0, 0);
        let lw = self.ui_ink_width(label, FS_CONTROL);
        let (iw, ih) = if kind == 0 { (28, 28) } else { (24, 34) };
        let gap = 10;
        let total = iw + gap + lw;
        let sx = x + (w - total) / 2;
        let cy = y + h / 2;
        if kind == 0 {
            super::cute_art::draw_icon_pencil(canvas, sx, cy - ih / 2, iw);
        } else {
            super::cute_art::draw_icon_bookmark(canvas, sx, cy - ih / 2, ih, 221);
        }
        self.ui_draw_text_ink(canvas, sx + iw + gap, cy, label, FS_CONTROL, 0);
    }

    fn draw_cute_quote_btn(&mut self, canvas: &mut Canvas, r: (i32, i32, i32, i32), label: &str, kind: u8, filled: bool) {
        let (x, y, w, h) = r;
        canvas.fill_round_rect(x, y, w, h, 14, 255);
        canvas.stroke_round_rect(x, y, w, h, 14, 2.0, 0);
        let lw = self.ui_ink_width(label, FS_BODY);
        let iw = 28;
        let gap = 10;
        let total = iw + gap + lw;
        let sx = x + (w - total) / 2;
        let cy = y + h / 2;
        if kind == 0 {
            super::cute_art::draw_icon_refresh(canvas, sx, cy - iw / 2, iw);
        } else {
            super::cute_art::draw_icon_heart(canvas, sx, cy - iw / 2, iw, filled);
        }
        self.ui_draw_text_ink(canvas, sx + iw + gap, cy, label, FS_BODY, 0);
    }

    /// 从可爱风在读页进入阅读记录：按类型筛选并限定当前书，返回时回书架。
    fn cute_open_records(&mut self, book_id: &str, filter: u8) {
        self.records_filter = filter.min(4);
        self.records_page = 0;
        self.records_search.clear();
        self.records_book = Some(book_id.to_string());
        self.records_select = false;
        self.records_selected.clear();
        self.records_back = Screen::Shelf;
        self.screen = Screen::Records;
        self.message.clear();
        self.flash = true;
    }

    /// 样式 8 · 可爱风 v5：分时小熊问候 + 在读主卡 + 三列数据小卡 + 横向最近阅读卡 + 邮票边每日书签卡
    fn render_shelf_cute(&mut self, canvas: &mut Canvas, hero: &Book, books: &[Book], grid_books: &[Book], _max_page: usize) {
        let (yy, mm, dd, hour, wday) = cute_local_now();
        let (today_secs, streak, week_days, week_secs, total_days) = self.shelf_reading_stats();
        // 顶部虚线分隔（原有页签/菜单保留）
        let line_y = 104;
        let mut lx = 56;
        while lx < sw() - 56 {
            let w = 12.min(sw() - 56 - lx);
            canvas.fill_rect(lx, line_y, w, 2, 160);
            lx += 22;
        }
        // ---------- 分时问候区 ----------
        let hello = self.cute_greeting_text(hour, yy, mm, dd);
        super::cute_art::draw_bear_time_of_day(canvas, 16, 106, 196, 196, hour);
        let gx = 214;
        let hfit = self.ui_fit_text(&hello, 34, (sw() - gx - 110).max(200));
        let hw = self.cute_draw_bold(canvas, gx, 172, &hfit, 34, G_INK);
        super::cute_art::draw_icon_book_open(canvas, gx + hw + 46, 172, 42, G_INK);
        let wd_names = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
        let date_s = format!("{} 月 {} 日 · {}", mm, dd, wd_names[(wday as usize) % 7]);
        let days_s = format!("已读 {} 天", total_days);
        let mut px = gx;
        for s in [&date_s, &days_s] {
            let iw = self.ui_ink_width(s, 22);
            let pw = iw + 40;
            canvas.fill_round_rect(px, 228, pw, 48, 24, G_SURFACE_ALT);
            canvas.stroke_round_rect(px, 228, pw, 48, 24, 2.0, 120);
            self.ui_draw_text_ink(canvas, px + 20, 252, s, 22, G_MUTED);
            px += pw + 14;
        }

        // ---------- 正在阅读主卡 ----------
        let (hx, hy, hw_, hh_) = (56i32, 322i32, sw() - 112, 460i32);
        canvas.fill_round_rect(hx, hy, hw_, hh_, 24, 255);
        canvas.stroke_round_rect(hx, hy, hw_, hh_, 24, 2.6, G_INK);
        super::cute_art::draw_icon_bookmark(canvas, 1136, 310, 62, 224);
        super::cute_art::draw_icon_book_open(canvas, 112, 364, 40, G_INK);
        self.cute_draw_bold(canvas, 144, 364, "正在阅读中…", 25, G_INK);
        self.draw_cute_cover(canvas, 88, 406, 204, 286, hero);
        let tx = 324i32;
        let cat_x = 996i32;
        let text_w = (cat_x - 20 - tx).max(240);
        let (pct, _meta, _foot, _author) = self.shelf_hero_texts(hero);
        let title = self.ui_fit_text(&clean_book_title(&hero.title), 38, text_w);
        self.cute_draw_bold(canvas, tx, 440, &title, 38, G_INK);
        let author = self.ui_fit_text(&format!("作者：{}", clean_book_author(&hero.author)), 22, text_w);
        self.ui_draw_text_ink(canvas, tx, 500, &author, 22, G_MUTED);
        let cc = hero.chapter_count.max(1);
        let chap = hero.progress.chapter.min(hero.chapter_count.saturating_sub(1)) + 1;
        let prog_s = self.ui_fit_text(&format!("已读 {}% · 读到第 {} 章", pct, chap.min(cc)), 25, text_w);
        self.cute_draw_bold(canvas, tx, 558, &prog_s, 25, G_INK);
        // 点状进度条 + 豆芽节点
        let (bx0, bx1, by) = (tx, 972i32, 604i32);
        let fill_x = bx0 + ((bx1 - bx0) as f32 * pct as f32 / 100.0).round() as i32;
        let mut dx = bx0;
        while dx <= bx1 {
            let on = dx <= fill_x;
            canvas.fill_circle(dx as f32, by as f32, if on { 4.2 } else { 3.2 }, if on { G_INK } else { 178 });
            dx += 17;
        }
        super::cute_art::draw_progress_sprout(canvas, fill_x, by - 2, 42);
        let remain = self.cute_remaining_text(hero);
        let remain_fit = self.ui_fit_text(&remain, 21, text_w);
        self.ui_draw_text_ink(canvas, tx, 644, &remain_fit, 21, G_MUTED);
        super::cute_art::draw_cat_time_of_day(canvas, cat_x, 426, 196, 196, hour);
        let rects = cute_hero_buttons();
        self.cute_pill_btn(canvas, rects[0], "继续阅读", 24, true, 1, false);
        self.cute_pill_btn(canvas, rects[1], "记笔记", 24, false, 2, false);
        self.cute_pill_btn(canvas, rects[2], "书签", 24, false, 3, false);

        // ---------- 三列数据小卡 ----------
        let today_val = cute_today_text(today_secs);
        let streak_val = format!("{} 天连读", streak);
        let week_val = cute_week_hours_text(week_secs);
        let week_pct = ((week_days as f32) * 100.0 / 7.0).round() as i32;
        let cards: [(u8, String, String, &str); 3] = [
            (0, today_val, "目标 30 分".to_string(), "今日阅读"),
            (1, streak_val, "加油保持".to_string(), "连续打卡"),
            (2, week_val, format!("已完成 {}%", week_pct), "本周进度"),
        ];
        let (sy, shh, cgap) = (820i32, 150i32, 16i32);
        let cw = (sw() - 112 - cgap * 2) / 3;
        for (i, (icon, val, sub, label)) in cards.iter().enumerate() {
            let x = 56 + i as i32 * (cw + cgap);
            canvas.fill_round_rect(x, sy, cw, shh, 20, 255);
            canvas.stroke_round_rect(x, sy, cw, shh, 20, 2.4, G_INK);
            self.cute_draw_bold(canvas, x + 24, sy + 32, label, 22, G_INK);
            super::cute_art::draw_icon_arrow_right(canvas, x + cw - 38, sy + 32, 30, G_MUTED);
            let (ix, iy, isz) = (x + 25, sy + 67, 54);
            match icon {
                0 => super::cute_art::draw_icon_teacup(canvas, ix, iy, isz),
                1 => super::cute_art::draw_icon_sprout(canvas, ix, iy, isz),
                _ => super::cute_art::draw_icon_bookstack(canvas, ix, iy, isz),
            }
            let val_fit = self.ui_fit_text(val, 32, (cw - 112).max(80));
            self.cute_draw_bold(canvas, x + 96, sy + 82, &val_fit, 32, G_INK);
            let sub_fit = self.ui_fit_text(sub, 21, (cw - 112).max(80));
            self.ui_draw_text_ink(canvas, x + 96, sy + 122, &sub_fit, 21, G_MUTED);
        }

        // ---------- 书桌上的书 · 最近阅读 ----------
        let sec_cy = 1038i32;
        super::cute_art::draw_icon_bookstack(canvas, 56, sec_cy - 22, 44);
        let sec_title = "书桌上的书 · 最近阅读";
        let tkw = self.cute_draw_bold(canvas, 112, sec_cy, sec_title, 31, G_INK);
        super::cute_art::draw_icon_sparkle(canvas, 112 + tkw + 22, sec_cy - 6, 22, G_INK);
        super::cute_art::draw_icon_sparkle(canvas, 112 + tkw + 44, sec_cy + 8, 14, G_INK);
        let status = self.import_label().unwrap_or_default();
        let right = if status.is_empty() { format!("查看全部 ({}) ›", books.len()) } else { status };
        let rfit = self.ui_fit_text(&right, 24, 280);
        let rw = self.ui_ink_width(&rfit, 24);
        self.ui_draw_text_ink(canvas, sw() - 56 - rw, sec_cy, &rfit, 24, G_MUTED);

        if grid_books.is_empty() {
            if books.len() <= 1 { self.render_shelf_quick_cards(canvas, self.shelf_quick_y(books.len())); }
        } else {
            let g = shelf_style_geom(8);
            let per_page = shelf_style_per_page(8);
            let page_books: Vec<&Book> = grid_books.iter().skip(self.shelf_page * per_page).take(per_page).collect();
            for (i, b) in page_books.iter().enumerate() {
                let x = 56 + i as i32 * (g.cell_w + g.gap_x);
                let y = g.grid_top;
                canvas.fill_round_rect(x, y, g.cell_w, g.cell_h, 20, 255);
                canvas.stroke_round_rect(x, y, g.cell_w, g.cell_h, 20, 2.4, G_INK);
                self.draw_cute_cover(canvas, x + 16, y + 18, 122, 180, b);
                let tx2 = x + 152;
                let tw2 = (x + g.cell_w - 16 - tx2).max(80);
                let title = self.ui_fit_text(&clean_book_title(&b.title), 25, tw2);
                self.cute_draw_bold(canvas, tx2, y + 42, &title, 25, G_INK);
                let author = self.ui_fit_text(&clean_book_author(&b.author), 21, tw2);
                self.ui_draw_text_ink(canvas, tx2, y + 84, &author, 21, G_MUTED);
                let pctb = self.book_percent(b);
                let pct_s = self.ui_fit_text(&format!("已读 {}%", pctb), 22, tw2);
                self.cute_draw_bold(canvas, tx2, y + 122, &pct_s, 22, G_INK);
                canvas.fill_round_rect(tx2, y + 150, tw2, 10, 5, 230);
                let fw = (tw2 as f32 * pctb as f32 / 100.0).round() as i32;
                if fw > 0 { canvas.fill_round_rect(tx2, y + 150, fw.max(12), 10, 5, G_INK); }
                if b.chapter_count > 0 {
                    let chap_s = format!("第 {} 章", b.progress.chapter.min(b.chapter_count.saturating_sub(1)) + 1);
                    let chap_fit = self.ui_fit_text(&chap_s, 21, tw2);
                    self.ui_draw_text_ink(canvas, tx2, y + 180, &chap_fit, 21, G_MUTED);
                }
            }
        }

        // ---------- 每日书签卡（邮票边） ----------
        let (qy, qh) = (1362i32, 144i32);
        let (qx, qw) = (56i32, sw() - 112);
        canvas.fill_round_rect(qx, qy, qw, qh, 10, 255);
        // 丝带书签上移贴着卡片上边框（与主卡丝带一致，略跨在边框上）
        let q_icon_h = 56i32;
        let q_icon_x = qx + qw - 80;
        super::cute_art::draw_icon_bookmark(canvas, q_icon_x, qy - 10, q_icon_h, 224);
        let qidx = self.cute_quote_current_index();
        let (quote, source) = self.cute_quote_at(qidx);
        let quote_max_w = (q_icon_x - 24 - 88).max(240);
        let quote_s = self.ui_fit_text(&format!("「{}」", quote), 32, quote_max_w);
        self.cute_draw_bold(canvas, 88, qy + 46, &quote_s, 32, G_INK);
        let (r_change, r_fav) = cute_quote_buttons();
        // 出处行与右下角「换一句」按钮共用水平中心线
        let src_cy = r_change.1 + r_change.3 / 2;
        let src_max_w = (r_change.0 - 88 - 24).max(200);
        let src_fit = self.ui_fit_text(&source, 21, src_max_w);
        self.ui_draw_text_ink(canvas, 88, src_cy, &src_fit, 21, G_MUTED);
        self.cute_pill_btn(canvas, r_change, "换一句", 20, false, 4, false);
        let qfav = self.config.cute_quote_favs.contains(&(qidx as u16));
        let fav_label = if qfav { "已收藏" } else { "收藏" };
        self.cute_pill_btn(canvas, r_fav, fav_label, 20, false, 5, qfav);
        cute_scallop_rect(canvas, qx + 4, qy, qw - 8, qh, 26, 5, 3.0, G_INK);
    }

    /// 可爱风加粗文字（双绘 1px 偏移）
    fn cute_draw_bold(&mut self, canvas: &mut Canvas, x: i32, cy: i32, text: &str, size: u32, color: u8) -> i32 {
        if text.is_empty() { return 0; }
        self.ui_draw_text_ink(canvas, x, cy, text, size, color);
        self.ui_draw_text_ink(canvas, x + 1, cy, text, size, color);
        self.ui_ink_width(text, size)
    }

    fn cute_pill_btn(&mut self, canvas: &mut Canvas, r: (i32, i32, i32, i32), label: &str, size: u32, dark: bool, icon: u8, fav: bool) {
        let (x, y, w, h) = r;
        let fg = if dark { 255 } else { 0 };
        canvas.fill_round_rect(x, y, w, h, h / 2, if dark { 0 } else { 255 });
        canvas.stroke_round_rect(x, y, w, h, h / 2, 2.2, 0);
        let lw = self.ui_ink_width(label, size);
        let (iw, ih) = match icon { 1 => (24, 24), 2 => (26, 26), 3 => (18, 28), 4 => (24, 24), 5 => (24, 24), _ => (0, 0) };
        let gap = if icon == 0 { 0 } else { 10 };
        let total = iw + gap + lw;
        let sx = x + (w - total) / 2;
        let cy = y + h / 2;
        match icon {
            1 => super::cute_art::draw_icon_play(canvas, sx + iw / 2, cy, iw, fg),
            2 => super::cute_art::draw_icon_pencil(canvas, sx, cy - ih / 2, iw),
            3 => super::cute_art::draw_icon_bookmark(canvas, sx, cy - ih / 2, ih, 224),
            4 => super::cute_art::draw_icon_refresh(canvas, sx, cy - ih / 2, iw),
            5 => super::cute_art::draw_icon_heart(canvas, sx, cy - ih / 2, iw, fav),
            _ => {}
        }
        let tx = sx + iw + gap;
        if dark { self.cute_draw_bold(canvas, tx, cy, label, size, fg); }
        else { self.ui_draw_text_ink(canvas, tx, cy, label, size, fg); }
    }

    /// 分时问候语：0 早 / 1 午 / 2 下午 / 3 夜，按日期轮换
    fn cute_greeting_text(&self, hour: u32, year: i32, month: u32, day: u32) -> String {
        let slot = if (5..=10).contains(&hour) { 0 }
            else if (11..=13).contains(&hour) { 1 }
            else if (14..=17).contains(&hour) { 2 }
            else { 3 };
        let list = &self.cute_greeting_lists[slot];
        if list.is_empty() { return "今天也是读书的好天气！".to_string(); }
        let idx = (cute_day_index(year, month, day) + year.rem_euclid(366) as usize) % list.len();
        list[idx].clone()
    }

    fn cute_quote_current_index(&self) -> usize {
        let len = self.cute_quote_list.len().max(1);
        let day = (now_ts().max(0) / 86400) as usize;
        (day + self.cute_quote_idx) % len
    }

    fn cute_quote_at(&self, idx: usize) -> (String, String) {
        self.cute_quote_list.get(idx).cloned()
            .unwrap_or_else(|| ("纸上得来终觉浅，绝知此事要躬行。".to_string(), "—— 陆游《冬夜读书示子聿》".to_string()))
    }

    /// 预计还需多久读完：按该书已记录阅读时长与百分比的线性估算
    fn cute_remaining_text(&self, hero: &Book) -> String {
        let pct = self.book_percent(hero);
        if pct >= 100 { return "已读完 · 真棒".to_string(); }
        let total: u64 = self.read_sessions.iter().filter(|s| s.book_id == hero.id)
            .map(|s| (s.end - s.start).max(0) as u64).sum();
        if pct > 0 && total > 0 {
            let remain = total as f64 * (100 - pct) as f64 / pct as f64;
            let mins = (remain / 60.0).round() as u64;
            if mins >= 60 { format!("预计还需 {:.1} 小时读完", mins as f64 / 60.0) }
            else { format!("预计还需 {} 分钟读完", mins.max(1)) }
        } else if hero.chapter_count > 0 {
            format!("共 {} 章 · 慢慢读完", hero.chapter_count)
        } else {
            "继续阅读，慢慢读完".to_string()
        }
    }

    /// 可爱风在读页专属点击：主卡按钮 / 数据卡 / 查看全部 / 每日书签按钮；返回是否已消费
    pub(super) fn tap_shelf_cute(&mut self, x: i32, y: i32) -> bool {
        let books = self.shelf_books();
        let Some(hero) = books.first().cloned() else { return false; };
        let hit = |r: (i32, i32, i32, i32)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3;
        let rects = cute_hero_buttons();
        if hit(rects[0]) {
            self.open_book(&hero.id);
            return true;
        }
        if hit(rects[1]) {
            self.cute_open_records(&hero.id, 1);
            return true;
        }
        if hit(rects[2]) {
            self.cute_open_records(&hero.id, 3);
            return true;
        }
        // 三列数据卡 -> 阅读统计
        let (sy, shh, cgap) = (820i32, 150i32, 16i32);
        if y >= sy && y < sy + shh {
            let cw = (sw() - 112 - cgap * 2) / 3;
            for i in 0..3 {
                let cx = 56 + i * (cw + cgap);
                if x >= cx && x < cx + cw {
                    self.stats_back = Screen::Shelf;
                    self.open_stats_screen();
                    return true;
                }
            }
        }
        // 查看全部 -> 切到书库页签
        let status = self.import_label().unwrap_or_default();
        if status.is_empty() && y >= 1002 && y <= 1074 && x >= sw() - 56 - 280 && x <= sw() - 56 {
            self.shelf_filter = 0;
            self.shelf_page = 0;
            self.shelf_manage = false;
            self.shelf_selected.clear();
            self.message.clear();
            self.flash = true;
            return true;
        }
        // 每日书签卡右上角丝带 -> 当前书书签记录
        let (bx, by, bw) = (56i32, 1362i32, sw() - 112);
        if x >= bx + bw - 92 && x <= bx + bw - 20 && y >= by - 12 && y <= by + 60 {
            self.cute_open_records(&hero.id, 3);
            return true;
        }
        let (r_change, r_fav) = cute_quote_buttons();
        if hit(r_change) {
            let qlen = self.cute_quote_list.len().max(1);
            self.cute_quote_idx = (self.cute_quote_idx + 1) % qlen;
            self.flash = true;
            return true;
        }
        if hit(r_fav) {
            let qidx = self.cute_quote_current_index() as u16;
            if let Some(pos) = self.config.cute_quote_favs.iter().position(|&v| v == qidx) {
                self.config.cute_quote_favs.remove(pos);
            } else {
                self.config.cute_quote_favs.push(qidx);
            }
            self.store.save_config(&self.config);
            self.flash = true;
            return true;
        }
        false
    }
}

/// 可爱风书架样式专用小工具：时间、时长、每日书签、按钮几何。
/// 内置兜底：5000+ 条古诗词 + 读书名言，每行「名言\t出处」（运行期优先读取 data/cute_quotes.txt）
const CUTE_QUOTES_EMBEDDED: &str = include_str!("../../assets/cute_quotes.txt");

fn parse_cute_quotes(raw: &str) -> Vec<(String, String)> {
    raw.lines().filter_map(|l| {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') { return None; }
        let (q, s) = match l.split_once('\t') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (l, ""),
        };
        if q.is_empty() { None } else { Some((q.to_string(), s.to_string())) }
    }).collect()
}

/// 运行期加载每日书签：data/cute_quotes.txt，缺失或为空时回退内置
pub(super) fn load_cute_quotes(store: &Store) -> Vec<(String, String)> {
    let path = store.dir.join("cute_quotes.txt");
    if !path.exists() { let _ = std::fs::write(&path, CUTE_QUOTES_EMBEDDED); }
    let raw = std::fs::read_to_string(&path).ok().filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| CUTE_QUOTES_EMBEDDED.to_string());
    let mut out = parse_cute_quotes(&raw);
    if out.is_empty() { out = parse_cute_quotes(CUTE_QUOTES_EMBEDDED); }
    out
}

/// 运行期加载分时问候语：data/cute_greetings_*.txt，缺失或为空时回退内置
pub(super) fn load_cute_greetings(store: &Store) -> [Vec<String>; 4] {
    fn load_one(dir: &std::path::Path, name: &str, embedded: &str) -> Vec<String> {
        let path = dir.join(name);
        if !path.exists() { let _ = std::fs::write(&path, embedded); }
        let raw = std::fs::read_to_string(&path).ok().filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| embedded.to_string());
        let mut v: Vec<String> = raw.lines().map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if v.is_empty() {
            v = embedded.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        }
        v
    }
    [
        load_one(&store.dir, "cute_greetings_morning.txt", CUTE_GREET_MORNING),
        load_one(&store.dir, "cute_greetings_noon.txt", CUTE_GREET_NOON),
        load_one(&store.dir, "cute_greetings_afternoon.txt", CUTE_GREET_AFTERNOON),
        load_one(&store.dir, "cute_greetings_night.txt", CUTE_GREET_NIGHT),
    ]
}

fn cute_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn cute_local_now() -> (i32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok {
        (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_wday as u32)
    } else {
        (2026, 1, 1, 8, 0)
    }
}

/// 内置兜底：三时段各 366 条不重样问候语（运行期优先读取 data/cute_greetings_*.txt）
const CUTE_GREET_MORNING: &str = include_str!("../../assets/cute_greetings_morning.txt");
const CUTE_GREET_NOON: &str = include_str!("../../assets/cute_greetings_noon.txt");
const CUTE_GREET_AFTERNOON: &str = include_str!("../../assets/cute_greetings_afternoon.txt");
const CUTE_GREET_NIGHT: &str = include_str!("../../assets/cute_greetings_night.txt");

/// 按日期取当年第几天（0..366），闰年 2 月按 29 天计
fn cute_day_index(year: i32, month: u32, day: u32) -> usize {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let mut doy = day.saturating_sub(1) as usize;
    for m in 1..month.max(1) {
        doy += match m {
            2 => if leap { 29 } else { 28 },
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        } as usize;
    }
    doy
}

fn cute_today_text(secs: u64) -> String {
    let mins = ((secs as f64) / 60.0).round() as u64;
    if mins < 60 { format!("{} 分钟", mins) }
    else { format!("{:.1} 小时", mins as f64 / 60.0) }
}

fn cute_week_hours_text(secs: u64) -> String {
    format!("{:.1} 小时", secs as f64 / 3600.0)
}

/// 在读主卡底部三按钮：继续阅读 / 记笔记 / 书签
fn cute_hero_buttons() -> [(i32, i32, i32, i32); 3] {
    [(88, 702, 306, 68), (410, 702, 212, 68), (638, 702, 184, 68)]
}

/// 每日书签卡右下角两按钮：换一句 / 收藏
fn cute_quote_buttons() -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let bw = sw() - 112;
    let y = 1362 + 82;
    let x2 = 56 + bw - 28 - 156;
    let x1 = x2 - 14 - 164;
    ((x1, y, 164, 44), (x2, y, 156, 44))
}

/// 邮票波浪边（顺时针四边小半圆凸起，与设计稿一致）
fn cute_scallop_rect(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, bump: i32, depth: i32, width: f32, gray: u8) {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let bump = bump.max(8) as f32;
    let depth = depth as f32;
    let mut add_edge = |x0: f32, y0: f32, x1: f32, y1: f32, nx: f32, ny: f32| {
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let nb = ((len / bump).round() as i32).max(1);
        for k in 0..nb {
            for j in 0..8 {
                let t = j as f32 / 8.0;
                let px = x0 + (x1 - x0) * (k as f32 + t) / nb as f32;
                let py = y0 + (y1 - y0) * (k as f32 + t) / nb as f32;
                let s = (std::f32::consts::PI * t).sin();
                pts.push((px + nx * depth * s, py + ny * depth * s));
            }
        }
    };
    let (xf, yf, wf, hf) = (x as f32, y as f32, w as f32, h as f32);
    add_edge(xf, yf, xf + wf, yf, 0.0, -1.0);
    add_edge(xf + wf, yf, xf + wf, yf + hf, 1.0, 0.0);
    add_edge(xf + wf, yf + hf, xf, yf + hf, 0.0, 1.0);
    add_edge(xf, yf + hf, xf, yf, -1.0, 0.0);
    if let Some(&first) = pts.first() { pts.push(first); }
    canvas.stroke_polyline(&pts, width, gray, false);
}

fn cute_dashed_frame(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, gray: u8) {
    let (dash, gap, t) = (10i32, 8i32, 2i32);
    if w <= dash * 2 || h <= dash * 2 { return; }
    let mut xx = x;
    while xx < x + w {
        let ww = (x + w - xx).min(dash);
        canvas.fill_rect(xx, y, ww, t, gray);
        canvas.fill_rect(xx, y + h - t, ww, t, gray);
        xx += dash + gap;
    }
    let mut yy = y + dash + gap;
    while yy < y + h - dash {
        let hh = (y + h - dash - yy).min(dash);
        canvas.fill_rect(x, yy, t, hh, gray);
        canvas.fill_rect(x + w - t, yy, t, hh, gray);
        yy += dash + gap;
    }
}



// ======================= 书架样式选择：示例图卡片 =======================

const STYLE_GRID_TOP: i32 = SHELF_SHEET_TOP + SHELF_SHEET_HEAD + 12;
const STYLE_CARD_H: i32 = 310;
const STYLE_CARD_GAP: i32 = 16;
const STYLE_GRID_COLS: i32 = 3;

fn style_card_w() -> i32 { (sw() - 112 - STYLE_CARD_GAP * (STYLE_GRID_COLS - 1)) / STYLE_GRID_COLS }

/// 书架样式选择表：3 列 × 3 行示例图卡片（idx 对应 SHELF_STYLES 下标）
pub(super) fn shelf_style_card_rect(idx: usize) -> (i32, i32, i32, i32) {
    let cw = style_card_w();
    let col = idx as i32 % STYLE_GRID_COLS;
    let row = idx as i32 / STYLE_GRID_COLS;
    (56 + col * (cw + STYLE_CARD_GAP), STYLE_GRID_TOP + row * (STYLE_CARD_H + STYLE_CARD_GAP), cw, STYLE_CARD_H)
}

pub(super) fn shelf_style_card_at(x: i32, y: i32) -> Option<usize> {
    if y < STYLE_GRID_TOP || x < 56 || x >= sw() - 56 { return None; }
    let cw = style_card_w();
    let col = ((x - 56) / (cw + STYLE_CARD_GAP)) as usize;
    let row = ((y - STYLE_GRID_TOP) / (STYLE_CARD_H + STYLE_CARD_GAP)) as usize;
    if col >= STYLE_GRID_COLS as usize || row >= 3 { return None; }
    let rx = 56 + col as i32 * (cw + STYLE_CARD_GAP);
    let ry = STYLE_GRID_TOP + row as i32 * (STYLE_CARD_H + STYLE_CARD_GAP);
    if x >= rx + cw || y >= ry + STYLE_CARD_H { return None; }
    let idx = row * STYLE_GRID_COLS as usize + col;
    if idx < SHELF_STYLES.len() { Some(idx) } else { None }
}

fn pv_box(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, fill: u8, stroke: Option<u8>) {
    if w <= 0 || h <= 0 { return; }
    canvas.fill_round_rect(x, y, w, h, 5, fill);
    if let Some(g) = stroke { canvas.stroke_round_rect(x, y, w, h, 5, 1.6, g); }
}

fn pv_bar(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, gray: u8) {
    if w <= 0 || h <= 0 { return; }
    canvas.fill_rect(x, y, w, h, gray);
}

fn pv_menu(canvas: &mut Canvas, ix: i32, iw: i32, iy: i32) {
    for k in 0..3 { pv_bar(canvas, ix + iw - 18, iy + 2 + k * 5, 18, 2, 0); }
}

fn pv_text_tabs(canvas: &mut Canvas, ix: i32, iy: i32) {
    pv_bar(canvas, ix, iy + 3, 26, 7, 0);
    pv_bar(canvas, ix + 42, iy + 3, 26, 7, 160);
    pv_bar(canvas, ix, iy + 13, 26, 2, 0);
}

fn pv_chips(canvas: &mut Canvas, ix: i32, iy: i32) {
    pv_box(canvas, ix, iy, 46, 18, 0, None);
    pv_box(canvas, ix + 52, iy, 46, 18, 236, Some(175));
}

fn pv_covers_row(canvas: &mut Canvas, ix: i32, iy: i32, iw: i32, cols: i32, top: i32, bottom: i32, bordered: bool, badge: bool) {
    let gap = 8;
    let cw = (iw - gap * (cols - 1)) / cols;
    let ch = (bottom - top).max(10);
    for c in 0..cols {
        let x = ix + c * (cw + gap);
        if bordered {
            pv_box(canvas, x, top, cw, ch, 255, Some(170));
            pv_box(canvas, x + 5, top + 5, cw - 10, (ch - 32).max(8), 185, None);
        } else {
            pv_box(canvas, x, top, cw, (ch - 14).max(8), 170, None);
            pv_box(canvas, x + 3, top + 3, cw - 6, (ch - 20).max(6), 226, None);
        }
        if badge { pv_box(canvas, x + 6, top + ch - 26, 20, 10, 0, None); }
        pv_bar(canvas, x + 2, top + ch - 12, cw * 3 / 4, 4, 0);
        pv_bar(canvas, x + 2, top + ch - 5, cw / 2, 3, 170);
    }
}

/// 书架样式选择卡的示例图：用线框小图直观展示每种在读页的布局结构。
pub(super) fn draw_style_preview(canvas: &mut Canvas, style: u8, x: i32, y: i32, w: i32, h: i32) {
    let (ix, iy, iw, ih) = (x + 12, y + 12, w - 24, h - 24);
    match style {
        0 => {
            pv_chips(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            let hy = iy + 30;
            let hh = (ih * 26 / 100).max(28);
            pv_box(canvas, ix, hy, iw, hh, 238, Some(175));
            pv_box(canvas, ix + 10, hy + 7, (hh * 60 / 100).max(20), hh - 14, 175, None);
            let tx = ix + 10 + (hh * 60 / 100).max(20) + 12;
            pv_bar(canvas, tx, hy + 8, iw / 2, 6, 0);
            pv_bar(canvas, tx, hy + 20, iw / 3, 4, 150);
            pv_box(canvas, ix + iw - 62, hy + hh / 2 - 9, 52, 18, 0, None);
            let gy = hy + hh + 12;
            let chh = (iy + ih - gy - 10) / 2;
            for r in 0..2 {
                for c in 0..4 {
                    let cw = (iw - 9 * 3) / 4;
                    let cx = ix + c * (cw + 9);
                    let cy = gy + r * chh;
                    pv_box(canvas, cx, cy, cw, chh - 14, 175, None);
                    pv_bar(canvas, cx, cy + chh - 10, cw * 2 / 3, 4, 60);
                }
            }
        }
        1 => {
            pv_chips(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            let top = iy + 30;
            let rh = (iy + ih - top - 24) / 5;
            for i in 0..5 {
                let ry = top + i * (rh + 6);
                pv_box(canvas, ix, ry, 40, rh, 200, None);
                pv_bar(canvas, ix + 50, ry + 5, iw / 2, 6, 0);
                pv_bar(canvas, ix + 50, ry + 16, iw / 3, 4, 150);
                pv_bar(canvas, ix + 50, ry + rh - 6, iw - 94, 3, 0);
            }
        }
        2 => {
            pv_text_tabs(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            let hy = iy + 26;
            let hh = (ih * 30 / 100).max(34);
            pv_box(canvas, ix, hy, iw, hh, 255, Some(165));
            let cov_w = (hh * 55 / 100).max(20);
            pv_box(canvas, ix + 10, hy + 6, cov_w, hh - 12, 175, None);
            let tx = ix + 10 + cov_w + 12;
            pv_bar(canvas, tx, hy + 8, iw / 2, 6, 0);
            pv_bar(canvas, tx, hy + 20, iw / 3, 4, 150);
            pv_bar(canvas, tx, hy + hh - 14, iw / 3, 3, 0);
            pv_box(canvas, ix + iw - 60, hy + hh / 2 - 8, 50, 16, 0, None);
            let sy = hy + hh + 10;
            pv_bar(canvas, ix, sy, 44, 6, 0); pv_bar(canvas, ix + iw - 38, sy, 38, 4, 160);
            pv_covers_row(canvas, ix, iy, iw, 3, sy + 14, iy + ih, false, false);
        }
        3 => {
            pv_box(canvas, ix, iy, 78, 18, 255, Some(165));
            pv_box(canvas, ix + 2, iy + 2, 36, 14, 0, None);
            pv_menu(canvas, ix, iw, iy);
            let hy = iy + 26;
            let hh = (ih * 25 / 100).max(28);
            pv_box(canvas, ix, hy, 32, hh, 180, None);
            pv_bar(canvas, ix + 40, hy + 5, iw / 2, 6, 0);
            pv_bar(canvas, ix + 40, hy + 18, iw / 3, 4, 150);
            pv_bar(canvas, ix + 40, hy + hh - 10, iw / 2, 3, 0);
            pv_bar(canvas, ix + iw - 48, hy + 3, 48, 5, 0);
            pv_bar(canvas, ix, hy + hh + 8, iw, 2, 0);
            let sy = hy + hh + 14;
            pv_bar(canvas, ix, sy, 44, 6, 0);
            let ry0 = sy + 14;
            let rh = (iy + ih - ry0 - 6) / 3;
            for i in 0..3 {
                let ry = ry0 + i * rh;
                pv_box(canvas, ix + 6, ry + 2, 26, rh - 8, 180, None);
                pv_bar(canvas, ix + 40, ry + 5, iw / 2, 5, 0);
                pv_bar(canvas, ix + 40, ry + rh - 12, iw - 58, 3, 0);
            }
        }
        4 => {
            pv_text_tabs(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            let cw = 52;
            let ch = (ih * 44 / 100).max(46);
            let cx = ix + (iw - cw) / 2;
            let cy = iy + 26;
            pv_box(canvas, cx, cy, cw, ch, 175, None);
            pv_box(canvas, cx + 4, cy + 4, cw - 8, ch - 8, 226, None);
            let sy = cy + ch + 8;
            pv_bar(canvas, cx + cw / 2 - iw / 6, sy, iw / 3, 6, 0);
            pv_bar(canvas, cx + cw / 2 - iw / 8, sy + 12, iw / 4, 4, 150);
            pv_box(canvas, ix + iw / 2 - 26, sy + 22, 52, 15, 0, None);
            pv_covers_row(canvas, ix, iy, iw, 4, sy + 44, iy + ih, false, false);
        }
        5 => {
            pv_box(canvas, ix, iy, 44, 18, 255, Some(165));
            pv_box(canvas, ix + 50, iy, 44, 18, 236, Some(175));
            pv_menu(canvas, ix, iw, iy);
            let hy = iy + 26;
            let hh = (ih * 34 / 100).max(38);
            pv_box(canvas, ix, hy, iw, hh, 242, Some(160));
            pv_box(canvas, ix + 8, hy + 7, 30, hh - 14, 175, None);
            pv_bar(canvas, ix + 46, hy + 7, iw / 2, 6, 0);
            pv_bar(canvas, ix + 46, hy + 19, iw / 3, 4, 150);
            pv_bar(canvas, ix + 46, hy + hh - 12, iw / 2, 3, 0);
            let rcx = fx(ix + iw - 32); let rcy = fx(hy + hh / 2 - 4);
            canvas.stroke_circle(rcx, rcy, 13.0, 2.0, 150);
            canvas.stroke_arc(rcx, rcy, 13.0, -90.0, 90.0, 2.4, 0);
            pv_box(canvas, ix + iw - 58, hy + hh - 24, 50, 14, 0, None);
            pv_covers_row(canvas, ix, iy, iw, 4, hy + hh + 12, iy + ih, true, true);
        }
        6 => {
            pv_box(canvas, ix, iy, 44, 18, 255, Some(165));
            pv_box(canvas, ix + 50, iy, 44, 18, 236, Some(175));
            pv_menu(canvas, ix, iw, iy);
            let hy = iy + 26;
            let hh = (ih * 22 / 100).max(26);
            pv_box(canvas, ix, hy, iw, hh, 242, Some(165));
            let cov_w = (hh * 60 / 100).max(16);
            pv_box(canvas, ix + 8, hy + 4, cov_w, hh - 8, 175, None);
            pv_bar(canvas, ix + 8 + cov_w + 10, hy + 5, iw / 3, 5, 0);
            pv_bar(canvas, ix + 8 + cov_w + 10, hy + hh - 11, iw / 3, 3, 0);
            pv_box(canvas, ix + iw - 54, hy + hh / 2 - 8, 46, 15, 0, None);
            let sy = hy + hh + 8;
            pv_bar(canvas, ix, sy, 44, 6, 0);
            let gy = sy + 12;
            let gap = 7;
            let cw = (iw - gap) / 2;
            let rh = (iy + ih - gy - gap * 2) / 3;
            for r in 0..3 {
                for c in 0..2 {
                    let cx = ix + c * (cw + gap);
                    let cy = gy + r * (rh + gap);
                    if rh < 14 { continue; }
                    pv_box(canvas, cx, cy, cw, rh, 255, Some(170));
                    pv_box(canvas, cx + 5, cy + 5, 20, rh - 10, 180, None);
                    pv_bar(canvas, cx + 30, cy + 6, cw - 42, 5, 0);
                    pv_bar(canvas, cx + 30, cy + rh - 10, cw - 42, 3, 0);
                }
            }
        }
        7 => {
            pv_text_tabs(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            let hy = iy + 24;
            let hh = (ih * 22 / 100).max(26);
            pv_box(canvas, ix, hy, 26, hh, 180, None);
            pv_bar(canvas, ix + 36, hy + 5, iw / 2, 6, 0);
            pv_bar(canvas, ix + 36, hy + 18, iw / 3, 4, 150);
            pv_bar(canvas, ix + iw - 44, hy + 3, 44, 4, 0);
            pv_bar(canvas, ix, hy + hh + 4, iw, 3, 0);
            pv_bar(canvas, ix, hy + hh + 10, iw, 1, 165);
            let sy = hy + hh + 16;
            pv_bar(canvas, ix, sy, 44, 6, 0);
            pv_covers_row(canvas, ix, iy, iw, 4, sy + 14, iy + ih - 12, false, false);
            pv_bar(canvas, ix, iy + ih - 5, iw, 2, 190);
        }
        _ => {
            pv_text_tabs(canvas, ix, iy); pv_menu(canvas, ix, iw, iy);
            // 问候区
            let gy = iy + 20;
            let (bx, by) = (fx(ix + 10), fx(gy + 9));
            canvas.fill_circle(bx, by, 9.0, 221);
            canvas.stroke_circle(bx, by, 9.0, 1.6, 0);
            pv_bar(canvas, ix + 26, gy + 1, 40, 6, 0);
            pv_bar(canvas, ix + 26, gy + 10, 56, 4, 160);
            // 在读主卡
            let hy = gy + 24;
            let hh = 56;
            pv_box(canvas, ix, hy, iw, hh, 255, Some(0));
            pv_box(canvas, ix + 8, hy + 6, 24, hh - 12, 180, None);
            pv_bar(canvas, ix + 40, hy + 7, iw / 2, 6, 0);
            pv_bar(canvas, ix + 40, hy + 18, iw / 3, 4, 150);
            pv_bar(canvas, ix + 40, hy + hh - 16, iw / 2, 3, 0);
            let (ccx, ccy) = (fx(ix + iw - 24), fx(hy + hh / 2));
            canvas.fill_circle(ccx, ccy, 12.0, 232);
            canvas.stroke_circle(ccx, ccy, 12.0, 1.6, 0);
            // 三列数据卡
            let sy = hy + hh + 8;
            let gap = 6;
            let scw = (iw - gap * 2) / 3;
            for c in 0..3 {
                let sx = ix + c * (scw + gap);
                pv_box(canvas, sx, sy, scw, 20, 255, Some(0));
                let (icx, icy) = (fx(sx + 10), fx(sy + 10));
                canvas.fill_circle(icx, icy, 5.0, 220);
                pv_bar(canvas, sx + 20, sy + 5, scw - 26, 4, 0);
                pv_bar(canvas, sx + 20, sy + 12, scw - 32, 3, 160);
            }
            // 分区标题 + 三列封面
            let ty = sy + 28;
            pv_bar(canvas, ix, ty, 64, 6, 0);
            pv_bar(canvas, ix + iw - 36, ty + 1, 36, 4, 150);
            let cgy = ty + 12;
            let cgap = 8;
            let ccw = (iw - cgap * 2) / 3;
            let cch = 30;
            for c in 0..3 {
                let cx = ix + c * (ccw + cgap);
                pv_box(canvas, cx, cgy, ccw, cch, 175, None);
                pv_box(canvas, cx + 3, cgy + 3, ccw - 6, cch - 6, 226, None);
                pv_bar(canvas, cx, cgy + cch + 3, ccw * 3 / 4, 4, 0);
            }
            // 每日书签卡
            let qy = iy + ih - 20;
            pv_box(canvas, ix, qy, iw, 20, 255, Some(0));
            pv_bar(canvas, ix + 8, qy + 7, iw / 2, 5, 0);
            pv_box(canvas, ix + iw - 34, qy + 5, 26, 10, 0, None);
        }
    }
}

fn fx(v: i32) -> f32 { v as f32 }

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
