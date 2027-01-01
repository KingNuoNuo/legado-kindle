//! 阅读页「更多」菜单（方案 B：2 列分组 + 胶囊开关）与下级页面。
//!
//! 布局：非全屏弹层，右缘对齐底部工具栏「更多」按钮右缘 `sw()-56`，
//! 底边贴工具栏上沿上方 8px；左列开关项用 92×48 胶囊开关，右列操作项带 › 或状态值。
//! 设计稿见 design/reader-more-subpages.html / .png。
use super::*;

/// 弹层边距与尺寸（与设计稿一致，按屏幕右下角锚定，兼容不同分辨率）
const POP_PAD: i32 = 12;
const POP_COL_GAP: i32 = 16;
const POP_HEAD_H: i32 = 30;
const POP_ROW_H: i32 = 72;
const POP_ROW_GAP: i32 = 8;
/// 列宽 380：左列最长标签「去除相同标题」+ 开关之间保留足够空隙（原 356 时文字贴到开关上）
const POP_COL_W: i32 = 380;
/// 胶囊开关尺寸（与设置页 / 书源页统一）
const SW: i32 = 92;
const SW_H: i32 = 48;

/// 弹层矩形：(x, y, w, h)。右缘 = sw()-56，底边 = READER_BAR_Y()-8。
fn popup_rect(rows_left: usize, rows_right: usize) -> (i32, i32, i32, i32) {
    let rows = rows_left.max(rows_right) as i32;
    let body_h = POP_HEAD_H + rows * POP_ROW_H + (rows - 1).max(0) * POP_ROW_GAP;
    let h = POP_PAD * 2 + body_h;
    let w = POP_PAD * 2 + POP_COL_W * 2 + POP_COL_GAP;
    let x = sw() - 56 - w;
    let y = READER_BAR_Y() - 8 - h;
    (x.max(12), y, w, h)
}

/// 「更多」菜单中的开关项标识
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MoreSwitch {
    AutoTurn,
    Compress,
    Resegment,
    SimRead,
    SameTitle,
    Reverse,
    DarkMode,
    Wifi,
    Bluetooth,
    DocVector,
}

/// 「更多」菜单中的操作项标识
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MoreAction {
    Rules,
    Charset,
    EditContent,
    ClickRegion,
    GetProgress,
    UpdateToc,
    EffectiveReplace,
    Log,
    Exit,
    PdfBitmap,
}

/// 操作项显示条件与状态标签
pub(super) struct MoreActionItem {
    pub kind: MoreAction,
    pub label: String,
    pub value: String,
    pub chev: bool,
}

/// 整屏页面底部按钮位置（与「备份与恢复」整屏页同布局：左下 260×80，右下主操作）
const PAGE_BTN_Y: i32 = BACK_BTN_Y;
const PAGE_BTN_H: i32 = BACK_BTN_H;
const PAGE_BTN_W: i32 = 260;
/// 运行日志整屏页：日志行起始 y / 行高 / 每页行数（32 行 × 40 = 1280，底部让出翻页按钮行）
const LOG_ROW_Y0: i32 = 164;
const LOG_ROW_H: i32 = 40;
const LOG_ROWS_PER_PAGE: usize = 32;
/// 运行日志翻页按钮行（与「查看生效替换」页翻页按钮同坐标）
const LOG_PAGE_BTN_Y: i32 = BACK_BTN_Y - 96;
/// 运行日志右下角「刷新」按钮 x
const LOG_REFRESH_X: i32 = SCREEN_W as i32 - 56 - 260;

impl App {
    fn more_book(&self) -> Option<Book> {
        let book_id = self.reader.as_ref().map(|r| r.book_id.clone()).unwrap_or_default();
        self.books.iter().find(|b| b.id == book_id).cloned()
    }

    /// 是否本地 TXT（设置编码仅对本地 TXT 显示）
    fn more_is_local_txt(&self) -> bool {
        self.more_book().map(|b| !b.is_online && b.format.eq_ignore_ascii_case("txt")).unwrap_or(false)
    }

    fn more_is_online_or_epub(&self) -> bool {
        self.more_book().map(|b| b.is_online || b.format.eq_ignore_ascii_case("epub")).unwrap_or(false)
    }

    fn more_charset_label(&self) -> String {
        let b = self.more_book();
        let cs = b.as_ref().map(|b| b.charset.trim().to_string()).unwrap_or_default();
        if cs.is_empty() { "自动".to_string() } else { cs }
    }

    /// 开关项列表（顺序：自动翻页、压缩空行、重新分段、模拟追读、去除相同标题、倒序内容、无线网络、蓝牙）
    pub(super) fn more_switch_items(&mut self) -> Vec<(MoreSwitch, &'static str, bool)> {
        let book = self.more_book();
        let reseg = book.as_ref().map(|b| b.re_segment).unwrap_or(false);
        let sim = book.as_ref().map(|b| b.read_simulating).unwrap_or(false);
        let (wifi_on, _) = self.wifi_status_cached();
        let bt_on = self.bluetooth_enabled();
        let doc_book = book.as_ref().map(|b| !b.is_online
            && (b.format.eq_ignore_ascii_case("epub") || b.format.eq_ignore_ascii_case("mobi") || b.format.eq_ignore_ascii_case("azw3")))
            .unwrap_or(false);
        let mut items = vec![
            (MoreSwitch::AutoTurn, "自动翻页", self.config.auto_page_turn),
            (MoreSwitch::Compress, "压缩空行", self.config.compress_empty_lines),
            (MoreSwitch::Resegment, "重新分段", reseg),
            (MoreSwitch::SimRead, "模拟追读", sim),
            (MoreSwitch::SameTitle, "去除相同标题", self.config.same_title_removed),
            (MoreSwitch::Reverse, "倒序内容", self.config.reverse_content),
            (MoreSwitch::DarkMode, "夜间模式", self.config.dark_mode),
            (MoreSwitch::Wifi, "无线网络", wifi_on),
            (MoreSwitch::Bluetooth, "蓝牙", bt_on),
        ];
        if doc_book { items.push((MoreSwitch::DocVector, "图文混排", self.config.doc_reflow_vector)); }
        items
    }

    /// 操作项列表（编码设置始终显示：本地 TXT 显示当前编码，其余显示「仅本地TXT」；更新目录始终显示，本地书按源文件重解析目录；获取进度仅 WebDAV 已配置）
    pub(super) fn more_action_items(&mut self) -> Vec<MoreActionItem> {
        let rules_on = self.replace_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).count()
            + self.highlight_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).count()
            + self.dict_rules.iter().filter(|r| r.enabled).count()
            + self.txt_toc_rules.iter().filter(|r| r.enable).count();
        let eff_n = self.replace_rules.iter().filter(|r| r.is_enabled && !r.pattern.is_empty()).count();
        let charset_value = if self.more_is_local_txt() { self.more_charset_label() } else { "仅本地TXT".to_string() };
        let mut out = Vec::new();
        out.push(MoreActionItem { kind: MoreAction::Rules, label: "规则设置".to_string(), value: format!("{} 条启用", rules_on), chev: true });
        out.push(MoreActionItem { kind: MoreAction::Charset, label: "编码设置".to_string(), value: charset_value, chev: false });
        out.push(MoreActionItem { kind: MoreAction::EditContent, label: "编辑内容".to_string(), value: String::new(), chev: true });
        out.push(MoreActionItem { kind: MoreAction::ClickRegion, label: "点击区域设置".to_string(), value: String::new(), chev: true });
        if self.webdav_configured() {
            out.push(MoreActionItem { kind: MoreAction::GetProgress, label: "获取进度".to_string(), value: String::new(), chev: true });
        }
        if self.more_book().map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf") && self.pdf_cfg.reflow).unwrap_or(false) {
            out.push(MoreActionItem { kind: MoreAction::PdfBitmap, label: "切回 PDF 整页".to_string(), value: String::new(), chev: true });
        }
        out.push(MoreActionItem { kind: MoreAction::UpdateToc, label: "更新目录".to_string(), value: String::new(), chev: true });
        out.push(MoreActionItem { kind: MoreAction::EffectiveReplace, label: "查看生效替换".to_string(), value: format!("{} 条", eff_n), chev: true });
        out.push(MoreActionItem { kind: MoreAction::Log, label: "运行日志".to_string(), value: String::new(), chev: true });
        out.push(MoreActionItem { kind: MoreAction::Exit, label: "退出软件".to_string(), value: String::new(), chev: true });
        out
    }

    /// 当前弹层实际分段几何：返回 (面板矩形, 左列项矩形, 右列项矩形)
    pub(super) fn more_popup_layout(&mut self) -> ((i32, i32, i32, i32), Vec<(i32, i32, i32, i32)>, Vec<(i32, i32, i32, i32)>) {
        if self.reader_book_is_pdf() {
            return (self.pdf_more_rect(), Vec::new(), Vec::new());
        }
        let n_left = self.more_switch_items().len();
        let n_right = self.more_action_items().len();
        let (px, py, pw, ph) = popup_rect(n_left, n_right);
        let col_y0 = py + POP_PAD + POP_HEAD_H;
        let col_x1 = px + POP_PAD;
        let col_x2 = px + POP_PAD + POP_COL_W + POP_COL_GAP;
        let mut left = Vec::new();
        for i in 0..n_left {
            let y = col_y0 + i as i32 * (POP_ROW_H + POP_ROW_GAP);
            left.push((col_x1, y, POP_COL_W, POP_ROW_H));
        }
        let mut right = Vec::new();
        for i in 0..n_right {
            let y = col_y0 + i as i32 * (POP_ROW_H + POP_ROW_GAP);
            right.push((col_x2, y, POP_COL_W, POP_ROW_H));
        }
        ((px, py, pw, ph), left, right)
    }

    /// 渲染新版「更多」弹层（非全屏，覆盖在正文右下角不重排正文）
    pub(super) fn render_reader_more_popup(&mut self, canvas: &mut Canvas) {
        if self.reader_book_is_pdf() {
            self.render_pdf_more_popup(canvas);
            return;
        }
        let ((px, py, pw, ph), left_rects, right_rects) = self.more_popup_layout();
        let switches = self.more_switch_items();
        let actions = self.more_action_items();
        canvas.fill_round_rect(px, py, pw, ph, 18, 255);
        canvas.stroke_round_rect(px, py, pw, ph, 18, 2.0, G_BORDER);
        // 标题在独立标题带内按字形墨迹垂直居中，避免被首行卡片裁切遮挡
        let head_cy = py + POP_PAD + POP_HEAD_H / 2;
        self.ui_draw_text_ink(canvas, px + POP_PAD + 4, head_cy, "开关", FS_META, G_MUTED);
        self.ui_draw_text_ink(canvas, px + POP_PAD + POP_COL_W + POP_COL_GAP + 4, head_cy, "操作", FS_META, G_MUTED);
        for (i, (_, label, on)) in switches.iter().enumerate() {
            let Some(&(rx, ry, rw, rh)) = left_rects.get(i) else { continue; };
            draw_ui_card(canvas, rx, ry, rw, rh, G_BORDER_SOFT, 2.0);
            // 文案按「开关左侧留 10px」的可用宽度裁剪，避免长标签（如「去除相同标题」）贴到开关
            let sw_x = rx + rw - 14 - SW;
            let label_max = (sw_x - 10 - (rx + 20)).max(40);
            let label_fit = self.ui_fit_text(label, FS_BODY, label_max);
            self.ui_draw_text(canvas, rx + 20, ry + (rh - 24) / 2, &label_fit, FS_BODY, G_INK);
            self.draw_toggle_switch(canvas, sw_x, ry + (rh - SW_H) / 2, *on);
        }
        for (i, item) in actions.iter().enumerate() {
            let Some(&(rx, ry, rw, rh)) = right_rects.get(i) else { continue; };
            draw_ui_card(canvas, rx, ry, rw, rh, G_BORDER_SOFT, 2.0);
            // 右列：文案不能压到右侧箭头/取值
            let aw = self.ui_text_width(">", FS_CONTROL ) as i32;
            let label_max = if item.chev { rw - 22 - aw - 12 - 20 } else { rw - 20 - 20 };
            let label_fit = self.ui_fit_text(&item.label, FS_BODY, label_max.max(60));
            self.ui_draw_text(canvas, rx + 20, ry + (rh - 24) / 2, &label_fit, FS_BODY, G_INK);
            if item.chev {
                self.ui_draw_text(canvas, rx + rw - 22 - aw, ry + (rh - 36) / 2, ">", FS_CONTROL, G_MUTED_SOFT);
            } else if !item.value.is_empty() {
                let vw = self.ui_text_width(&item.value, FS_META) as i32;
                let vx = rx + rw - 20 - vw;
                let lw = self.ui_text_width(&label_fit, FS_BODY) as i32;
                if vx > rx + 20 + lw + 8 {
                    self.ui_draw_text(canvas, vx, ry + (rh - 22) / 2, &item.value, FS_META, G_MUTED);
                }
            }
        }
    }

    /// 弹层命中：点在弹层内走对应项动作，点在弹层外关闭菜单（返回 true 已消费）
    pub(super) fn tap_reader_more_popup(&mut self, x: i32, y: i32) -> bool {
        if self.reader_book_is_pdf() {
            if self.tap_pdf_more_popup(x, y) { return true; }
        }
        if self.reader_book_is_pdf() { return false; }
        let ((px, py, pw, ph), left_rects, right_rects) = self.more_popup_layout();
        let in_popup = x >= px && x < px + pw && y >= py && y < py + ph;
        if in_popup {
            for (i, &(rx, ry, rw, rh)) in left_rects.iter().enumerate() {
                if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                    let switches = self.more_switch_items();
                    if let Some(&(kind, _, _)) = switches.get(i) {
                        self.more_switch_action(kind);
                    }
                    return true;
                }
            }
            for (i, &(rx, ry, rw, rh)) in right_rects.iter().enumerate() {
                if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                    let actions = self.more_action_items();
                    if let Some(item) = actions.get(i) {
                        let kind = item.kind;
                        self.more_action_dispatch(kind);
                    }
                    return true;
                }
            }
            return true; // 点在弹层空白处，消费事件不关闭
        }
        // 点击弹层外：关闭菜单，不触发翻页（保持与旧版一致）
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.message.clear();
        self.flash = true;
        true
    }

    /// 开关项动作（选中立即生效并刷新阅读分页）
    pub(super) fn more_switch_action(&mut self, kind: MoreSwitch) {
        match kind {
            MoreSwitch::AutoTurn => {
                self.open_auto_turn_panel();
                return;
            }
            MoreSwitch::Compress => {
                self.config.compress_empty_lines = !self.config.compress_empty_lines;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("压缩空行：{}", if self.config.compress_empty_lines { "开" } else { "关" });
            }
            MoreSwitch::Resegment => {
                self.reader_toggle_resegment();
            }
            MoreSwitch::SimRead => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_sim_panel();
                self.flash = true;
                return;
            }
            MoreSwitch::SameTitle => {
                self.config.same_title_removed = !self.config.same_title_removed;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("去除相同标题：{}", if self.config.same_title_removed { "开" } else { "关" });
            }
            MoreSwitch::Reverse => {
                self.config.reverse_content = !self.config.reverse_content;
                self.store.save_config(&self.config);
                if self.reader.is_some() { self.layout_keep_offset(None); }
                self.message = format!("倒序内容：{}", if self.config.reverse_content { "开" } else { "关" });
            }
            MoreSwitch::DarkMode => {
                self.config.dark_mode = !self.config.dark_mode;
                self.store.save_config(&self.config);
                self.message = format!("夜间模式：{}", if self.config.dark_mode { "开" } else { "关" });
            }
            MoreSwitch::Wifi => {
                self.toggle_wifi();
            }
            MoreSwitch::Bluetooth => {
                self.toggle_bt();
            }
            MoreSwitch::DocVector => {
                self.config.doc_reflow_vector = !self.config.doc_reflow_vector;
                // 同步落盘：紧接着的重导入需要立刻读到新模式
                self.store.save_config_now(&self.config);
                self.apply_doc_reflow_mode();
                return;
            }
        }
        self.flash = false;
    }

    /// 切换 legado-doc 重排输出模式：关闭菜单、落盘进度，交给后台升级流程重导入并显示加载弹窗，避免阻塞界面。
    fn apply_doc_reflow_mode(&mut self) {
        let Some(book) = self.more_book() else { return; };
        let is_doc = !book.is_online
            && (book.format.eq_ignore_ascii_case("epub") || book.format.eq_ignore_ascii_case("mobi") || book.format.eq_ignore_ascii_case("azw3"));
        if !is_doc || book.source_path.is_empty() || !std::path::Path::new(&book.source_path).is_file() {
            self.message = format!("图文混排：{}（仅本地 EPUB/MOBI 重排生效）", if self.config.doc_reflow_vector { "开" } else { "关" });
            self.flash = true;
            return;
        }
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.save_progress();
        self.open_book_inner(&book.id, true);
        self.message = format!("正在重新排版：{}…", if self.config.doc_reflow_vector { "图文混排" } else { "位图输出" });
        self.flash = true;
    }

    /// 操作项分发
    pub(super) fn more_action_dispatch(&mut self, kind: MoreAction) {
        match kind {
            MoreAction::Rules => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_replace_screen(0, Screen::Reader);
            }
            MoreAction::Charset => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_charset();
            }
            MoreAction::EditContent => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_edit();
            }
            MoreAction::ClickRegion => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_click_region();
            }
            MoreAction::GetProgress => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_get_progress();
            }
            MoreAction::UpdateToc => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_update_toc();
            }
            MoreAction::EffectiveReplace => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_effective_replace();
            }
            MoreAction::Log => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.open_reader_log();
            }
            MoreAction::Exit => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                self.dialog = Some(Dialog {
                    text: "退出软件？".to_string(),
                    detail: "退出后会回到系统界面，阅读进度已自动保存".to_string(),
                    action: DialogAction::Exit,
                });
            }
            MoreAction::PdfBitmap => {
                if let Some(r) = self.reader.as_mut() { r.menu = false; }
                if let Some(b) = self.more_book() {
                    let src = b.source_path.clone();
                    if !src.is_empty() && std::path::Path::new(&src).is_file() {
                        self.start_pdf_reflow_job(&b.id, &src, false);
                    } else {
                        self.message = "源 PDF 文件不存在，无法切回整页".to_string();
                        self.flash = true;
                    }
                }
            }
        }
        self.flash = true;
    }

    // ===== 下级页面：① 编码设置 =====
    pub(super) fn open_reader_charset(&mut self) {
        let book = self.more_book();
        let cs = book.as_ref().map(|b| b.charset.trim().to_string()).unwrap_or_default();
        self.reader_charset_sel = match cs.as_str() { "UTF-8" => 1, "GBK" => 2, "Big5" => 3, _ => 0 };
        self.message.clear();
        self.screen = Screen::ReaderCharset;
        self.flash = true;
    }

    fn charset_options() -> [(&'static str, &'static str, &'static str); 4] {
        [
            ("自动", "", "按文件头与内容猜测：UTF-8 / GB18030 / Big5"),
            ("UTF-8", "UTF-8", "最常用，现代 TXT 多为 UTF-8"),
            ("GBK", "GBK", "简体中文老文件常用 GBK / GB18030"),
            ("Big5", "Big5", "繁体中文老文件常用 Big5"),
        ]
    }

    pub(super) fn render_reader_charset(&mut self, canvas: &mut Canvas) {
        let book_t = self.more_book().map(|b| truncate(&b.title, 18)).unwrap_or_default();
        self.ui_font.draw_text(canvas, 56, 22, "编码设置", FS_TITLE, G_INK);
        let meta = format!("当前选择：{}", Self::charset_options().get(self.reader_charset_sel as usize).map(|x| x.0).unwrap_or("自动"));
        let mw = self.ui_text_width(&meta, FS_META) as i32;
        self.ui_draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);
        // 书籍信息
        self.ui_draw_text(canvas, 72, 124, &format!("本书：{}", if book_t.is_empty() { "（未打开书籍）" } else { &book_t }), FS_BODY, G_INK2);
        self.ui_draw_text(canvas, 72, 168, "重选编码后会按新编码重新读取本地 TXT 并重新分页；仅对本地 TXT 有效。", FS_META, G_MUTED);
        let opts = Self::charset_options();
        for (i, (name, _, desc)) in opts.iter().enumerate() {
            let y = 220 + i as i32 * 112;
            let selected = self.reader_charset_sel as usize == i;
            draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, 100, if selected { G_INK } else { G_BORDER }, if selected { 3.0 } else { 2.0 });
            self.ui_draw_text(canvas, 84, y + 18, name, FS_CONTROL, G_INK);
            let d = self.ui_fit_text(desc, FS_META, SCREEN_W as i32 - 112 - 120);
            self.ui_draw_text(canvas, 84, y + 62, &d, FS_META, G_MUTED);
            if selected {
                let tag = "当前";
                let tw = self.ui_text_width(tag, FS_META) as i32 + 28;
                canvas.fill_round_rect(SCREEN_W as i32 - 56 - 24 - tw, y + 32, tw, 40, 20, G_INK);
                self.ui_draw_text_centered(canvas, SCREEN_W as i32 - 56 - 24 - tw, y + 32, tw, 40, tag, FS_META, 255);
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 56);
            self.ui_draw_text_centered(canvas, 56, PAGE_BTN_Y - 48, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        let hint = "点击一种编码立即重读本章；返回保留当前正文";
        self.ui_font.draw_text_ink_left_center_y(canvas, 336, BACK_BTN_Y + 40, hint, FS_META, G_MUTED);
    }

    pub(super) fn tap_reader_charset(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.message.clear();
            self.flash = true;
            return;
        }
        for i in 0..4usize {
            let ry = 220 + i as i32 * 112;
            if x >= 56 && x < SCREEN_W as i32 - 56 && y >= ry && y < ry + 100 {
                self.reader_charset_sel = i as u8;
                self.apply_reader_charset(i as u8);
                self.flash = true;
                return;
            }
        }
    }

    /// 应用编码选择：仅本地 TXT 按新编码重新解析并覆盖章节缓存；保持当前章位置
    fn apply_reader_charset(&mut self, sel: u8) {
        let Some(book) = self.more_book() else { return };
        if book.is_online || !book.format.eq_ignore_ascii_case("txt") {
            self.message = "编码设置仅对本地 TXT 有效".to_string();
            return;
        }
        let cs = match sel { 1 => "UTF-8", 2 => "GBK", 3 => "Big5", _ => "" };
        // 先把新编码写入书籍记录（下次打开/重解析也沿用）
        let mut books = self.books.clone();
        books.iter_mut().for_each(|b| if b.id == book.id { b.charset = cs.to_string(); });
        self.books = books;
        self.store.save_library(&self.books);
        self.with_busy("正在按新编码重读", "正在解析正文并重新分页，请稍候…", |me| {
            match me.store.reimport_with_charset(&book, cs) {
                Ok(chapters) if !chapters.is_empty() => {
                    // 保持当前章号（越界时回退到最后一章）
                    let cur = me.reader.as_ref().map(|r| r.chapter).unwrap_or(0).min(chapters.len() - 1);
                    if let Some(r) = me.reader.as_mut() {
                        r.chapter = cur;
                        r.chapters = chapters;
                    }
                    if me.reader.is_some() { me.layout_keep_offset(None); }
                    me.message = format!("已按 {} 重读本书（{} 章）",
                        if cs.is_empty() { "自动" } else { cs },
                        me.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0));
                }
                Ok(_) => { me.message = "重读结果为空".to_string(); }
                Err(e) => { me.message = format!("重读失败：{}", truncate(&e, 22)); }
            }
        });
    }

    // ===== 下级页面：② 编辑内容 =====
    pub(super) fn open_reader_edit(&mut self) {
        let (book_id, chapter, text) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.chapter, r.chapters.get(r.chapter).map(|c| c.text.clone()).unwrap_or_default()),
            None => { self.message = "当前没有打开的书".to_string(); self.flash = true; return; }
        };
        let mut text = text;
        if text.trim().is_empty() {
            if let Some(t) = self.store.load_chapter_text(&book_id, chapter) { text = t; }
        }
        self.reader_edit_ime.clear();
        self.reader_edit_ime.set_text(text);
        self.reader_edit_scroll = 0;
        self.reader_edit_focus = false;
        self.keyboard.close();
        self.message.clear();
        self.screen = Screen::ReaderEdit;
        self.flash = true;
    }

    /// 当前编辑文本（行拆分缓存：按 \n 切成行，用于整屏编辑器滚动）
    fn reader_edit_lines(&self) -> Vec<String> {
        self.reader_edit_ime.text.split('\n').map(|s| s.to_string()).collect()
    }

    /// 编辑内容渲染：顶部章节信息 + 整屏可编辑正文区 + 底部取消/保存
    pub(super) fn render_reader_edit(&mut self, canvas: &mut Canvas) {
        let (chapter, ch_title) = match &self.reader {
            Some(r) => {
                let t = r.chapters.get(r.chapter).map(|c| c.title.clone()).unwrap_or_default();
                (r.chapter, t)
            }
            None => { self.screen = Screen::Reader; return; }
        };
        self.ui_font.draw_text(canvas, 56, 22, "编辑内容", FS_TITLE, G_INK);
        let meta = format!("第 {} 章 · {}", chapter + 1, truncate(&ch_title, 20));
        let mw = self.ui_text_width(&meta, FS_META) as i32;
        self.ui_draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);
        // 正文区：整屏滚动文本框（按行绘制，支持键盘打开时呈现输入态）
        let box_x = 56; let box_y = 112; let box_w = SCREEN_W as i32 - 112; let box_h = 1412;
        canvas.fill_round_rect(box_x, box_y, box_w, box_h, 16, 255);
        canvas.stroke_round_rect(box_x, box_y, box_w, box_h, 16, 2.0, if self.keyboard.open { G_INK } else { G_BORDER });
        let pad_x = 36; let pad_y = 28;
        let fs = FS_ITEM_TITLE;
        let line_h = (self.ui_font.line_height(fs) + 8).max(56);
        let text_w = box_w - pad_x * 2;
        // 用 ui_font 折行：每段按宽度折行，段落间加小间距；滚动到光标所在位置
        let lines: Vec<(String, bool)> = {
            let raw: String = if self.reader_edit_focus { self.reader_edit_ime.display() } else { self.reader_edit_ime.text.clone() };
            let mut out = Vec::new();
            for para in raw.split('\n') {
                if para.trim().is_empty() { out.push((String::new(), false)); continue; }
                let wrapped = self.ui_font.wrap_text(para, fs, text_w.max(100) as usize);
                let last = wrapped.len().saturating_sub(1);
                for (i, l) in wrapped.into_iter().enumerate() { out.push((l, i == last)); }
            }
            if out.is_empty() { out.push((String::new(), false)); }
            out
        };
        let total = lines.len();
        // 可视行数
        let vis = ((box_h - pad_y * 2) / line_h).max(1) as usize;
        // 光标所在行号（用于滚动）
        let mut cursor_line = 0usize;
        if self.reader_edit_focus {
            let cur_c = self.reader_edit_ime.display_cursor();
            // 简化：按文本前缀中换行数估算光标行（但折行后行号会偏移，这里只按段落 + 近似折行）
            let shown = self.reader_edit_ime.display();
            let mut acc = 0usize;
            for (i, p) in shown.split('\n').enumerate() {
                let cnt = if p.trim().is_empty() { 1 } else { self.ui_font.wrap_text(p, fs, text_w.max(100) as usize).len().max(1) };
                acc += cnt;
                let upto: String = shown.chars().take(cur_c).collect();
                if upto.matches('\n').count() <= i { cursor_line = acc.saturating_sub(1); break; }
            }
        }
        let max_scroll = total.saturating_sub(vis);
        if self.reader_edit_scroll > max_scroll { self.reader_edit_scroll = max_scroll; }
        if self.reader_edit_focus {
            // 让光标行落在视口内
            if cursor_line < self.reader_edit_scroll { self.reader_edit_scroll = cursor_line; }
            else if cursor_line >= self.reader_edit_scroll + vis { self.reader_edit_scroll = cursor_line + 1 - vis; }
        }
        let start = self.reader_edit_scroll.min(max_scroll);
        let mut y = box_y + pad_y;
        for i in start..(start + vis).min(total) {
            let (ref l, _) = lines[i];
            if !l.is_empty() {
                let color = if self.keyboard.open && self.reader_edit_focus { G_INK } else { G_INK };
                self.ui_font.draw_text(canvas, box_x + pad_x, y, l, fs, color);
            }
            y += line_h;
        }
        // 编辑态光标：在可视区域光标行绘制竖线（简化在行尾/行首用竖线表示）
        if self.keyboard.open && self.reader_edit_focus {
            let cur_c = self.reader_edit_ime.display_cursor();
            let shown = self.reader_edit_ime.display();
            let up_to: String = shown.chars().take(cur_c).collect();
            let line_no = up_to.matches('\n').count();
            let line_text: String = up_to.rsplit('\n').next().unwrap_or("").to_string();
            let wrapped = self.ui_font.wrap_text(&line_text, fs, text_w.max(100) as usize);
            let last_w = wrapped.last().map(|s| self.ui_text_width(s, fs) as i32).unwrap_or(0);
            // 定位该段落首行在全局行中的 index
            let para_base: usize = {
                let mut idx0 = 0usize;
                for (i, p) in shown.split('\n').enumerate() {
                    if i == line_no { break; }
                    idx0 += if p.trim().is_empty() { 1 } else { self.ui_font.wrap_text(p, fs, text_w.max(100) as usize).len().max(1) };
                }
                idx0
            };
            let sub_line = wrapped.len().saturating_sub(1);
            let row = para_base + sub_line;
            if row >= start && row < start + vis {
                let cy = box_y + pad_y + (row - start) as i32 * line_h;
                canvas.fill_rect(box_x + pad_x + last_w + 2, cy + 4, 4, fs as i32 + 6, G_INK);
            }
        }
        // 底部信息/按钮：取消 / 保存
        if !self.message.is_empty() {
            let m = truncate(&self.message, 56);
            self.ui_draw_text_centered(canvas, 56, PAGE_BTN_Y - 48, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
        self.draw_button(canvas, 56, PAGE_BTN_Y, PAGE_BTN_W, PAGE_BTN_H, "取消", FS_CONTROL, false);
        self.draw_button(canvas, SCREEN_W as i32 - 56 - PAGE_BTN_W, PAGE_BTN_Y, PAGE_BTN_W, PAGE_BTN_H, "保存", FS_CONTROL, true);
        let hint = if self.keyboard.open { "点击正文移动光标 · 点键盘收起" } else { "点击正文进入编辑 · 只保存本章到本机" };
        self.ui_font.draw_text_ink_left_center_y(canvas, 340, PAGE_BTN_Y + PAGE_BTN_H / 2, hint, FS_META, G_MUTED);
    }

    pub(super) fn tap_reader_edit(&mut self, x: i32, y: i32) {
        // 底部按钮
        if y >= PAGE_BTN_Y && y < PAGE_BTN_Y + PAGE_BTN_H {
            if x >= 56 && x < 56 + PAGE_BTN_W {
                self.reader_edit_focus = false;
                self.keyboard.close();
                self.screen = Screen::Reader;
                self.message.clear();
                self.flash = true;
                return;
            }
            if x >= SCREEN_W as i32 - 56 - PAGE_BTN_W && x < SCREEN_W as i32 - 56 {
                self.save_reader_edit();
                return;
            }
            return;
        }
        // 正文区
        let box_x = 56; let box_y = 112; let box_w = SCREEN_W as i32 - 112; let box_h = 1412;
        if x >= box_x && x < box_x + box_w && y >= box_y && y < box_y + box_h {
            if !self.keyboard.open {
                // 打开键盘进入编辑态（创建/复用 Ime 文本）
                self.reader_edit_focus = true;
                self.open_keyboard(KeyboardTarget::ReaderEdit);
                // 把光标放到点击位置附近（简化：不做精确命中，放末尾）
            }
            return;
        }
    }

    /// 键盘 "完成"：收起键盘但保留编辑态，内容仍在 reader_edit_ime 里
    pub(super) fn submit_reader_edit(&mut self) {
        self.reader_edit_ime.flush_pinyin();
        self.keyboard.close();
        self.reader_edit_focus = false;
        self.flash = true;
    }

    /// 保存编辑结果：写回当前章正文到 chapters.txt / toc.json 并刷新分页
    pub(super) fn save_reader_edit(&mut self) {
        let (book_id, chapter_code) = match &self.reader {
            Some(r) => (r.book_id.clone(), r.chapter),
            None => { self.screen = Screen::Reader; return; }
        };
        if self.reader_edit_ime.pinyin.is_empty() {
            // 有未上屏拼音时先上屏再保存
        } else {
            self.reader_edit_ime.flush_pinyin();
        }
        let new_text = self.reader_edit_ime.text.clone();
        // 更新内存中的当前章正文
        if let Some(r) = self.reader.as_mut() {
            if let Some(c) = r.chapters.get_mut(chapter_code) { c.text = new_text.clone(); }
            r.menu = false;
        }
        // 写回整本章节缓存（只改当前章，其它章保持原文本）
        let mut all = self.store.load_chapters(&book_id).unwrap_or_default();
        if let Some(c) = all.get_mut(chapter_code) { c.text = new_text; }
        let ok = if all.is_empty() { true } else { self.store.save_chapters(&book_id, &all).is_ok() };
        // 刷新分页
        if self.reader.is_some() { self.layout_keep_offset(None); }
        self.message = if ok { "已保存本章正文".to_string() } else { "保存失败".to_string() };
        self.reader_edit_focus = false;
        self.keyboard.close();
        self.screen = Screen::Reader;
        self.flash = true;
    }

    // ===== 下级页面：③ 获取进度 =====
    pub(super) fn open_reader_get_progress(&mut self) {
        let (book_id, cur_chapter, cur_pct) = match &self.reader {
            Some(r) => {
                let pct = if !r.chapters.is_empty() { ((r.chapter + 1) * 100 / r.chapters.len()).min(100) as u32 } else { 0 };
                (r.book_id.clone(), r.chapter + 1, pct)
            }
            None => { self.message = "当前没有打开的书".to_string(); self.flash = true; return; }
        };
        self.reader_progress_remote = None;
        self.reader_progress_status = "正在从 WebDAV 读取进度…".to_string();
        self.flash = true;
        // 尝试从 WebDAV 读取本书进度文件（progress/<bookid>.json）
        let root = self.webdav_root();
        let dir = format!("{}progress/", root);
        let fname = format!("{}.json", book_id);
        let url = format!("{}{}", dir, fname);
        let tmp_dir = crate::backup::backup_dir(&self.store);
        let _ = fs::create_dir_all(&tmp_dir);
        let tmp = tmp_dir.join(".webdav-progress.json");
        match self.webdav_call("download", &url, Some(&tmp.display().to_string()), 15) {
            Ok(_) => {
                match fs::read_to_string(&tmp) {
                    Ok(s) => {
                        let v: serde_json::Value = serde_json::from_str(&s).unwrap_or(serde_json::Value::Null);
                        let ch = v.get("chapter").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                        let pct = v.get("percent").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                        let at = v.get("updated_at").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        self.reader_progress_remote = Some((ch + 1, pct, at));
                        self.reader_progress_status.clear();
                        // 弹确认对话框：应用云端进度
                        self.dialog = Some(Dialog {
                            text: format!("从 WebDAV 获取进度：第 {} 章 · {}%", ch + 1, pct),
                            detail: format!("本机进度：第 {} 章 · {}% · 应用后跳转到云端进度", cur_chapter, cur_pct),
                            action: DialogAction::ReaderApplyProgress(ch, 0),
                        });
                    }
                    Err(e) => { self.reader_progress_status = format!("进度文件读取失败：{}", truncate(&e.to_string(), 20)); }
                }
                let _ = fs::remove_file(&tmp);
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                self.reader_progress_status = format!("云端没有本书进度：{}", truncate(&e, 24));
                self.message = format!("获取进度失败：{}", truncate(&e, 22));
            }
        }
        self.flash = true;
    }

    /// 应用云端进度：跳转到指定章
    pub(super) fn apply_reader_progress(&mut self, chapter: usize) {
        let total = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
        if total == 0 { return; }
        let ch = chapter.min(total - 1);
        self.load_chapter_at(ch, 0);
        self.message = format!("已应用云端进度：第 {} 章", ch + 1);
        self.flash = true;
    }

    // ===== 下级页面：④ 更新目录 =====
    pub(super) fn open_reader_update_toc(&mut self) {
        let (book_title, src_name, chapters_n, is_online) = match &self.reader {
            Some(r) => {
                let b = self.books.iter().find(|b| b.id == r.book_id);
                let t = b.map(|b| b.title.clone()).unwrap_or_else(|| r.title.clone());
                let s = b.map(|b| {
                    if b.is_online {
                        self.sources.iter().find(|x| x.get("bookSourceUrl").and_then(|v| v.as_str()) == Some(&b.source_url))
                            .and_then(|x| x.get("bookSourceName").and_then(|v| v.as_str()))
                            .unwrap_or("在线书源").to_string()
                    } else { format!("本地{}", b.format.to_uppercase()) }
                }).unwrap_or_else(|| "未知书源".to_string());
                let n = if b.as_ref().map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf")).unwrap_or(false) {
                    r.outline.len()
                } else {
                    r.chapters.len()
                };
                (t, s, n, b.map(|b| b.is_online).unwrap_or(false))
            }
            None => { self.message = "当前没有打开的书".to_string(); self.flash = true; return; }
        };
        let is_pdf = match &self.reader {
            Some(r) => self.books.iter().find(|b| b.id == r.book_id)
                .map(|b| !b.is_online && b.format.eq_ignore_ascii_case("pdf")).unwrap_or(false),
            None => false,
        };
        self.reader_update_toc_status = if is_pdf { format!("{} 项", chapters_n) } else { format!("{} 章", chapters_n) };
        let detail = if is_online {
            format!("《{}》· 书源：{} · 当前 {} 章。将从书源重新拉取目录，已缓存正文不受影响。", truncate(&book_title, 14), truncate(&src_name, 14), chapters_n)
        } else if is_pdf {
            format!("《{}》· PDF · 当前 {} 项书签。将重新解析源文件书签大纲，替换当前目录。", truncate(&book_title, 14), chapters_n)
        } else {
            format!("《{}》· {} · 当前 {} 章。将按当前编码重新解析源文件目录，已缓存正文不受影响。", truncate(&book_title, 14), truncate(&src_name, 14), chapters_n)
        };
        self.dialog = Some(Dialog {
            text: "更新目录".to_string(),
            detail,
            action: DialogAction::ReaderUpdateToc,
        });
        self.flash = true;
    }

    /// 重新拉取在线目录（本地书：重解析 TXT/EPUB 目录）
    pub(super) fn do_reader_update_toc(&mut self) {
        let book = match &self.reader {
            Some(r) => match self.books.iter().find(|b| b.id == r.book_id).cloned() {
                Some(b) => b,
                None => { self.message = "书籍不存在".to_string(); self.flash = true; return; }
            },
            None => return,
        };
        let book_id = book.id.clone();
        let is_online = book.is_online;
        let source_url = book.source_url.clone();
        let book_url = book.book_url.clone();
        let toc_url = book.toc_url.clone();
        let is_pdf = !is_online && book.format.eq_ignore_ascii_case("pdf");
        self.message = "正在更新目录…".to_string();
        self.flash = true;
        // PDF 目录来自书签大纲（pdf_toc.json），必须清掉旧缓存并刷新 r.outline，
        // 否则目录页仍显示旧大纲，且章节重解析会破坏 PDF 的页索引阅读状态。
        if is_pdf {
            let src = book.source_path.clone();
            self.store.remove_pdf_outline_cache(&book_id);
            let req = WorkerRequest::ExtractPdfOutline { path: src, book_id: book_id.clone() };
            match crate::worker::pooled_request(&self.store.root, req, Duration::from_secs(60)) {
                Ok(_) => {
                    let outline = self.store.load_pdf_outline(&book_id);
                    let n = outline.len();
                    if let Some(r) = self.reader.as_mut() {
                        r.outline = outline;
                        r.toc_page = 0;
                    }
                    if let Some(b) = self.books.iter_mut().find(|b| b.id == book_id) { b.chapter_count = n; }
                    self.store.save_library(&self.books);
                    self.message = if n > 0 {
                        format!("目录已更新：共 {} 项", n)
                    } else {
                        "目录已更新：源文件无书签大纲".to_string()
                    };
                }
                Err(e) => { self.message = format!("更新目录失败：{}", truncate(&e, 24)); }
            }
            self.flash = true;
            return;
        }
        if is_online {
            let source = self.source_from_json(&source_url);
            if let Some(src) = source {
                let req = WorkerRequest::ChapterList { source: self.source_value(&src), toc_url, book_url };
                let res = match self.client.as_mut() {
                    Some(c) => c.request_sync(req, Duration::from_secs(40)),
                    None => Err("网络模块未初始化".to_string()),
                };
                match res {
                    Ok(v) => {
                        let toc_lite: Vec<BookChapterLite> = v.get("chapters").cloned().and_then(|c| serde_json::from_value(c).ok()).unwrap_or_default();
                        let chapters: Vec<Chapter> = Self::chapters_from_toc(toc_lite);
                        if chapters.is_empty() {
                            self.message = "更新目录失败：未获取到章节".to_string();
                        } else {
                            let n = chapters.len();
                            let _ = self.store.save_chapters(&book_id, &chapters);
                            if let Some(b) = self.books.iter_mut().find(|b| b.id == book_id) { b.chapter_count = n; }
                            self.store.save_library(&self.books);
                            // 完整替换内存目录并丢弃旧页缓存，按新目录重新加载当前章（否则读到旧页/空白页）
                            let keep = self.reader.as_ref().and_then(|r| r.pages.get(r.page)).map(|p| p.start_char).unwrap_or(0);
                            let cur = self.reader.as_ref().map(|r| r.chapter.min(n.saturating_sub(1))).unwrap_or(0);
                            if let Some(r) = self.reader.as_mut() {
                                r.chapters = chapters.into_iter().map(|c| Chapter { title: c.title, text: String::new(), url: c.url, level: c.level }).collect();
                                r.pages.clear();
                                r.alt_pages = None;
                                r.page = 0;
                                r.toc_page = 0;
                            }
                            self.ensure_chapter(cur, ChapterLoad::At { char_offset: keep });
                            self.message = format!("目录已更新：共 {} 章", n);
                        }
                    }
                    Err(e) => { self.message = format!("更新目录失败：{}", truncate(&e, 24)); }
                }
            } else {
                self.message = "未找到书源，无法更新目录".to_string();
            }
        } else {
            // 本地书：按源文件重解析（沿用当前编码）
            let book = self.books.iter().find(|b| b.id == book_id).cloned();
            if let Some(book) = book {
                let cs = book.charset.clone();
                self.with_busy("正在更新目录", "正在重新解析目录并分页，请稍候…", |me| {
                    match me.store.reimport_with_charset(&book, &cs) {
                        Ok(chapters) if !chapters.is_empty() => {
                            let n = chapters.len();
                            let keep = me.reader.as_ref().and_then(|r| r.pages.get(r.page)).map(|p| p.start_char).unwrap_or(0);
                            let cur = me.reader.as_ref().map(|r| r.chapter).unwrap_or(0).min(n - 1);
                            if let Some(r) = me.reader.as_mut() {
                                r.chapter = cur;
                                r.chapters = chapters;
                                r.pages.clear();
                                r.alt_pages = None;
                                r.page = 0;
                                r.toc_page = 0;
                            }
                            if let Some(b) = me.books.iter_mut().find(|b| b.id == book_id) { b.chapter_count = n; }
                            me.store.save_library(&me.books);
                            // 新目录生效后必须按新章节重新取正文并分页，不能只复用旧页缓存
                            me.ensure_chapter(cur, ChapterLoad::At { char_offset: keep });
                            me.message = format!("目录已更新：共 {} 章", n);
                        }
                        Ok(_) => { me.message = "更新目录失败：解析结果为空".to_string(); }
                        Err(e) => { me.message = format!("更新目录失败：{}", truncate(&e, 24)); }
                    }
                });
            }
        }
        self.flash = true;
    }

    // ===== 下级页面：⑤ 查看生效替换 =====
    pub(super) fn open_reader_effective_replace(&mut self) {
        self.reader_eff_page = 0;
        self.message.clear();
        self.screen = Screen::ReaderEffectiveReplace;
        self.flash = true;
    }

    fn effective_replace_rules(&self) -> Vec<usize> {
        if !self.config.replace_enabled { return Vec::new(); }
        let mut idxs: Vec<usize> = self.replace_rules.iter().enumerate()
            .filter(|(_, r)| r.is_enabled && !r.pattern.is_empty())
            .map(|(i, _)| i)
            .collect();
        idxs.sort_by_key(|&i| self.replace_rules[i].order);
        idxs
    }

    pub(super) fn render_reader_effective_replace(&mut self, canvas: &mut Canvas) {
        let idxs = self.effective_replace_rules();
        let total = idxs.len();
        self.ui_font.draw_text(canvas, 56, 22, "生效的替换规则", FS_TITLE, G_INK);
        let meta = format!("{} 条生效", total);
        let mw = self.ui_text_width(&meta, FS_META) as i32;
        self.ui_draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);
        let per = 9usize;
        let pages = ((total + per - 1) / per).max(1);
        if self.reader_eff_page >= pages { self.reader_eff_page = pages - 1; }
        const ROW_Y0: i32 = 124; const ROW_H: i32 = 100; const ROW_STEP: i32 = 108;
        if total == 0 {
            let empty = if self.config.replace_enabled { "当前没有启用的净化规则" } else { "替换净化已关闭" };
            self.ui_draw_text_centered(canvas, 56, ROW_Y0, SCREEN_W as i32 - 112, 240, empty, FS_BODY, G_MUTED);
        }
        for i in 0..per {
            let idx = self.reader_eff_page * per + i;
            if idx >= total { break; }
            let rule_i = idxs[idx];
            let (r_name, r_is_regex, r_pattern, r_replacement) = {
                let r = &self.replace_rules[rule_i];
                (r.name.clone(), r.is_regex, r.pattern.clone(), r.replacement.clone())
            };
            let y = ROW_Y0 + i as i32 * ROW_STEP;
            draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, ROW_H, G_BORDER, 2.0);
            let name = if r_name.trim().is_empty() { "（未命名规则）".to_string() } else { truncate(&r_name, 24) };
            self.ui_draw_text(canvas, 84, y + 18, &name, FS_BODY, G_INK);
            let kind = if r_is_regex { "正则" } else { "普通" };
            let repl: String = if r_replacement.trim().is_empty() { "（空）".to_string() } else { truncate(r_replacement.trim(), 14) };
            let sub = format!("{} · {} → {}", kind, truncate(r_pattern.trim(), 28), repl);
            let s = self.ui_fit_text(&sub, FS_META, SCREEN_W as i32 - 112 - 120);
            self.ui_draw_text(canvas, 84, y + 58, &s, FS_META, G_MUTED);
            let aw = self.ui_text_width(">", FS_BODY ) as i32;
            self.ui_draw_text(canvas, SCREEN_W as i32 - 56 - 28 - aw, y + (ROW_H - 34) / 2, ">", FS_BODY, G_MUTED_SOFT);
        }
        if pages > 1 {
            let py = BACK_BTN_Y - 96;
            self.draw_button(canvas, 800, py, 200, 72, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, 1016, py, 200, 72, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页 · 共 {} 条", self.reader_eff_page + 1, pages, total);
            let info_fit = self.ui_fit_text(&info, FS_BODY, 720);
            self.ui_draw_text_ink(canvas, 56, py + 36, &info_fit, FS_BODY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        let hint = "只列出当前启用的净化规则 · 点一条去编辑";
        self.ui_font.draw_text_ink_left_center_y(canvas, 336, BACK_BTN_Y + 40, hint, FS_META, G_MUTED);
    }

    pub(super) fn tap_reader_effective_replace(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.flash = true;
            return;
        }
        let idxs = self.effective_replace_rules();
        let total = idxs.len();
        let per = 9usize;
        let pages = ((total + per - 1) / per).max(1);
        if pages > 1 && y >= BACK_BTN_Y - 96 && y < BACK_BTN_Y - 96 + 72 {
            if x >= 800 && x < 1000 {
                if self.reader_eff_page > 0 { self.reader_eff_page -= 1; self.flash = true; }
                return;
            }
            if x >= 1016 && x < 1216 {
                if self.reader_eff_page + 1 < pages { self.reader_eff_page += 1; self.flash = true; }
                return;
            }
        }
        const ROW_Y0: i32 = 124; const ROW_H: i32 = 100; const ROW_STEP: i32 = 108;
        if y >= ROW_Y0 {
            let i = ((y - ROW_Y0) / ROW_STEP) as usize;
            let ry = ROW_Y0 + i as i32 * ROW_STEP;
            if i < per && y < ry + ROW_H && x >= 56 && x < SCREEN_W as i32 - 56 {
                let idx = self.reader_eff_page * per + i;
                if idx < total {
                    let rule_i = idxs[idx];
                    // 打开规则编辑页（规则设置页）编辑这条替换规则；返回后回到生效替换列表
                    self.open_rule_edit(0, rule_i);
                }
            }
        }
    }

    // ===== 下级页面：⑥ 运行日志 =====
    pub(super) fn open_reader_log(&mut self) {
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.message.clear();
        self.reload_reader_log(true);
        self.screen = Screen::ReaderLog;
        self.flash = true;
    }

    /// 重新读取日志尾部（最近 200 行，自动脱敏）并定位到最新一页
    fn reload_reader_log(&mut self, goto_last: bool) {
        self.reader_log_lines = crate::feedback::read_log_lines(&self.store, 200);
        let pages = ((self.reader_log_lines.len() + LOG_ROWS_PER_PAGE - 1) / LOG_ROWS_PER_PAGE).max(1);
        if goto_last || self.reader_log_page >= pages {
            self.reader_log_page = pages - 1;
        }
    }

    pub(super) fn render_reader_log(&mut self, canvas: &mut Canvas) {
        let total = self.reader_log_lines.len();
        self.ui_font.draw_text(canvas, 56, 22, "运行日志", FS_TITLE, G_INK);
        let meta = format!("最近 {} 行", total);
        let mw = self.ui_text_width(&meta, FS_META) as i32;
        self.ui_draw_text(canvas, SCREEN_W as i32 - 56 - mw, 32, &meta, FS_META, G_MUTED);
        canvas.fill_rect(56, 94, SCREEN_W as i32 - 112, 2, G_SUNK);
        let path = self.store.root.join("logs").join("legado.log").display().to_string();
        let path_s = self.ui_fit_text(&format!("日志文件：{}", path), FS_META, SCREEN_W as i32 - 112);
        self.ui_draw_text(canvas, 72, 120, &path_s, FS_META, G_MUTED);
        let per = LOG_ROWS_PER_PAGE;
        let pages = ((total + per - 1) / per).max(1);
        if self.reader_log_page >= pages { self.reader_log_page = pages - 1; }
        if total == 0 {
            self.ui_draw_text_centered(canvas, 56, 360, SCREEN_W as i32 - 112, 80, "暂无运行日志", FS_BODY, G_MUTED);
            self.ui_draw_text_centered(canvas, 56, 460, SCREEN_W as i32 - 112, 60, "程序运行写入的日志会显示在这里", FS_META, G_MUTED);
        } else {
            let start = self.reader_log_page * per;
            let max_w = SCREEN_W as i32 - 112 - 32;
            for row in 0..per {
                let idx = start + row;
                if idx >= total { break; }
                let raw = self.reader_log_lines[idx].replace('\t', "    ");
                if raw.trim().is_empty() { continue; }
                let s = self.ui_fit_text(&raw, FS_META, max_w);
                let is_err = raw.contains("ERROR") || raw.contains("panic") || raw.to_lowercase().contains("error:");
                self.ui_draw_text(canvas, 72, LOG_ROW_Y0 + row as i32 * LOG_ROW_H, &s, FS_META, if is_err { G_INK } else { G_INK2 });
            }
        }
        if pages > 1 {
            let py = LOG_PAGE_BTN_Y;
            self.draw_button(canvas, 800, py, 200, 72, "上一页", FS_CONTROL, false);
            self.draw_button(canvas, 1016, py, 200, 72, "下一页", FS_CONTROL, false);
            let info = format!("第 {} / {} 页 · 共 {} 行", self.reader_log_page + 1, pages, total);
            let info_fit = self.ui_fit_text(&info, FS_BODY, 720);
            self.ui_draw_text_ink(canvas, 56, py + 36, &info_fit, FS_BODY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, LOG_REFRESH_X, BACK_BTN_Y, 260, PAGE_BTN_H, "刷新", FS_CONTROL, false);
        let hint = "只读最近 200 行 · 已自动脱敏";
        self.ui_font.draw_text_ink_left_center_y(canvas, 336, BACK_BTN_Y + 40, hint, FS_META, G_MUTED);
    }

    pub(super) fn tap_reader_log(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = Screen::Reader;
            self.message.clear();
            self.flash = true;
            return;
        }
        if y >= BACK_BTN_Y && y < BACK_BTN_Y + PAGE_BTN_H && x >= LOG_REFRESH_X && x < LOG_REFRESH_X + PAGE_BTN_W {
            self.reload_reader_log(true);
            self.flash = true;
            return;
        }
        let total = self.reader_log_lines.len();
        let pages = ((total + LOG_ROWS_PER_PAGE - 1) / LOG_ROWS_PER_PAGE).max(1);
        if pages > 1 && y >= LOG_PAGE_BTN_Y && y < LOG_PAGE_BTN_Y + 72 {
            if x >= 800 && x < 1000 {
                if self.reader_log_page > 0 { self.reader_log_page -= 1; self.flash = true; }
            } else if x >= 1016 && x < 1216 {
                if self.reader_log_page + 1 < pages { self.reader_log_page += 1; self.flash = true; }
            }
        }
    }
}
