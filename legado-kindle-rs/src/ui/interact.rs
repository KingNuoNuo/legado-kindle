use super::*;

impl App {
    pub(super) fn tap_explore(&mut self, x: i32, y: i32) {
        let rows = 8usize;
        match self.explore_view {
            ExploreView::Kinds => {
                for i in 0..rows {
                    let ry = 130 + i as i32 * 150;
                    if y >= ry && y < ry + 142 && x >= 40 && x < SCREEN_W as i32 - 40 {
                        let idx = self.explore_kind_page * rows + i;
                        if let Some(k) = self.explore_kinds.get(idx).cloned() {
                            if let Some(url) = k.url.clone().filter(|u| !u.trim().is_empty()) {
                                self.load_explore_books(&url, &k.title, 1);
                            } else {
                                self.message = "该分类不是链接类型".to_string();
                                self.flash = false;
                            }
                        }
                        return;
                    }
                }
                if y >= SUB_BOTTOM_Y100 && y <= SUB_BOTTOM_Y100 + 100 {
                    let pages = (self.explore_kinds.len() + rows - 1) / rows;
                    if x >= 56 && x <= 376 {
                        self.open_sources_screen();
                    } else if x >= 560 && x <= 880 {
                        if self.explore_kind_page > 0 { self.explore_kind_page -= 1; self.flash = false; }
                    } else if x >= 896 && x <= 1216 {
                        if self.explore_kind_page + 1 < pages { self.explore_kind_page += 1; self.flash = false; }
                    }
                }
            }
            ExploreView::Books => {
                for i in 0..rows {
                    let ry = 130 + i as i32 * 150;
                    if y >= ry && y < ry + 142 && x >= 40 && x < SCREEN_W as i32 - 40 {
                        let idx = self.explore_book_page * rows + i;
                        if let Some(sb) = self.explore_books.get(idx).cloned() {
                            let base = self.explore_source_url.clone();
                            let mut sb2 = sb;
                            sb2.book_url = absolute_url(&base, &sb2.book_url);
                            let hit = SearchHit { source_url: base, source_name: self.explore_source_name.clone(), book: sb2 };
                            self.open_detail_from_hit(&hit, Screen::Explore);
                        }
                        return;
                    }
                }
                if y >= SUB_BOTTOM_Y100 && y <= SUB_BOTTOM_Y100 + 100 {
                    if x >= 56 && x <= 376 {
                        self.explore_view = ExploreView::Kinds; self.flash = false;
                    } else if x >= 560 && x <= 880 {
                        if self.explore_page > 1 {
                            let url = self.explore_kind_url.clone();
                            let title = self.explore_kind_title.clone();
                            self.load_explore_books(&url, &title, self.explore_page - 1);
                        }
                    } else if x >= 896 && x <= 1216 {
                        let url = self.explore_kind_url.clone();
                        let title = self.explore_kind_title.clone();
                        self.load_explore_books(&url, &title, self.explore_page + 1);
                    }
                }
            }
        }
    }

    /// 打开弹出键盘（供当前及后续其他输入框复用）
    pub fn open_keyboard(&mut self, target: KeyboardTarget) {
        self.keyboard_target = target;
        self.keyboard.open();
        self.message.clear();
        self.flash = false;
    }

    pub(super) fn close_keyboard(&mut self) {
        self.keyboard.close();
        self.search_scope_url = None;
        self.flash = false;
    }

    pub(super) fn submit_search(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = if self.ime.split_prefix().0 == 0 { "请检查拼音，退格或切英文".to_string() } else { "请先选择候选字".to_string() };
            self.flash = true;
            return;
        }
        let key = self.ime.keyword();
        if key.is_empty() {
            self.message = "请输入搜索关键词".to_string();
            self.flash = true;
            return;
        }
        self.keyboard.close();
        self.run_search();
    }

    /// 打开纯数字键盘（章节号输入），复用同一弹出组件
    pub(super) fn open_cache_num_keyboard(&mut self, target: KeyboardTarget) {
        self.keyboard_target = target;
        self.keyboard.open_digits();
        self.cache_ime.clear();
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn submit_keyboard(&mut self) {
        match self.keyboard_target {
            KeyboardTarget::Search => self.submit_search(),
            KeyboardTarget::ReaderSearch => self.submit_reader_search(),
            KeyboardTarget::CacheStart => self.submit_cache_num(false),
            KeyboardTarget::CacheEnd => self.submit_cache_num(true),
            KeyboardTarget::ShelfSearch => self.submit_shelf_search(),
            KeyboardTarget::ShelfNewCat => self.submit_shelf_new_name(true),
            KeyboardTarget::ShelfNewCol => self.submit_shelf_new_name(false),
            KeyboardTarget::WebDav => self.submit_webdav_field(),
            KeyboardTarget::SourceSearch => self.submit_source_search(),
            KeyboardTarget::SourceField => self.submit_source_field(),
            KeyboardTarget::SourceGroup => self.submit_source_group(),
            KeyboardTarget::SourceUrl => self.submit_source_url(),
            KeyboardTarget::SourceDebug => self.submit_source_debug(),
            KeyboardTarget::SourceCookie => self.submit_source_cookie(),
            KeyboardTarget::SourceCheckKey => self.submit_source_check_key(),
            KeyboardTarget::NetworkInput => self.submit_network_input(),
        }
    }

    pub(super) fn submit_cache_num(&mut self, is_end: bool) {
        let s: String = self.cache_ime.text.chars().filter(|c| c.is_ascii_digit()).collect();
        let total = self.reader.as_ref().map(|r| r.chapters.len()).unwrap_or(0);
        if total == 0 { self.close_keyboard(); return; }
        let n: i32 = match s.parse::<i32>() { Ok(v) => v, Err(_) => { self.message = "请输入数字章节号".to_string(); self.flash = true; return; } };
        let idx = (n - 1).clamp(0, total as i32 - 1) as usize;
        if is_end {
            if idx < self.cache_start { self.cache_start = idx; }
            self.cache_end = idx;
            self.message = format!("结束章节设为第 {} 章", idx + 1);
        } else {
            if idx > self.cache_end { self.cache_end = idx; }
            self.cache_start = idx;
            self.message = format!("起始章节设为第 {} 章", idx + 1);
        }
        self.cache_ime.clear();
        self.keyboard.close();
        self.flash = true;
    }

    pub(super) fn tap_keyboard_popup(&mut self, x: i32, y: i32) {
        self.message.clear();
        let action = match self.keyboard_target {
            KeyboardTarget::Search | KeyboardTarget::ReaderSearch | KeyboardTarget::ShelfSearch | KeyboardTarget::ShelfNewCat | KeyboardTarget::ShelfNewCol
            | KeyboardTarget::SourceSearch | KeyboardTarget::SourceField | KeyboardTarget::SourceGroup | KeyboardTarget::SourceUrl
            | KeyboardTarget::SourceDebug | KeyboardTarget::SourceCookie | KeyboardTarget::SourceCheckKey | KeyboardTarget::NetworkInput => keyboard::tap(x, y, &mut self.keyboard, &mut self.ime),
            KeyboardTarget::CacheStart | KeyboardTarget::CacheEnd => keyboard::tap(x, y, &mut self.keyboard, &mut self.cache_ime),
            KeyboardTarget::WebDav => keyboard::tap(x, y, &mut self.keyboard, &mut self.webdav_ime),
        };
        match action {
            KeyboardAction::Close => self.close_keyboard(),
            KeyboardAction::Submit => self.submit_keyboard(),
            KeyboardAction::None => { self.flash = false; }
        }
    }

    pub(super) fn tap_search(&mut self, x: i32, y: i32) {
        // 顶部搜索框 / 清除 / 搜索按钮
        if y >= 104 && y <= 188 && x >= 40 && x <= 944 {
            let kw = if !self.search_keyword.is_empty() { self.search_keyword.clone() } else { self.ime.display() };
            if !kw.trim().is_empty() && x >= 820 && x <= 936 {
                self.ime.clear();
                self.search_keyword.clear();
                self.search_hits.clear();
                self.search_filter_url = None;
                self.search_page = 0;
                self.search_total = 0;
                self.search_done = 0;
                self.search_ok = 0;
                self.search_fail = 0;
                if self.search_searching { self.search_cancel = true; }
                self.search_searching = false;
                self.search_source_states = self.enabled_source_values().iter().map(|v| SearchSourceState {
                    url: v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    name: v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    status: 0, count: 0,
                }).collect();
                self.search_src_page = 0;
                self.message.clear();
                self.flash = true;
                return;
            }
            self.ime.clear();
            if !self.search_keyword.is_empty() { self.ime.text = self.search_keyword.clone(); }
            self.open_keyboard(KeyboardTarget::Search);
            return;
        }
        if y >= 104 && y <= 188 && x >= 976 && x <= 1232 {
            self.submit_search();
            return;
        }
        // 底部操作栏：搜索中可取消，上一页/下一页在最右
        if y >= BOTTOM_ROW_Y && y < BOTTOM_ROW_Y + BOTTOM_ROW_H {
            let filtered: Vec<SearchHit> = self.search_hits.iter()
                .filter(|h| self.search_filter_url.as_deref().map(|u| h.source_url == u).unwrap_or(true))
                .cloned().collect();
            let pages = ((filtered.len() + 5 - 1) / 5).max(1);
            if self.search_searching && x >= 40 && x < 240 {
                self.search_cancel = true;
                self.message = "正在取消搜索…".to_string();
                self.flash = true;
                return;
            }
            let next_x = SCREEN_W as i32 - 40 - 170;
            let prev_x = next_x - 16 - 170;
            if x >= prev_x && x < prev_x + 170 {
                if self.search_page > 0 { self.search_page -= 1; self.flash = false; }
                return;
            }
            if x >= next_x && x < next_x + 170 {
                if self.search_page + 1 < pages { self.search_page += 1; self.flash = false; }
                return;
            }
            return;
        }
        // 左侧书源栏
        if x < 320 && y >= 200 {
            if y >= 210 && y < 300 {
                self.search_filter_url = None;
                self.search_page = 0;
                self.flash = true;
                return;
            }
            let states = self.search_source_states.clone();
            let per = 9usize;
            let pages = ((states.len() + per - 1) / per).max(1);
            let py = BOTTOM_ROW_Y + (BOTTOM_ROW_H - 64) / 2;
            if pages > 1 && y >= py && y <= py + 64 {
                if x >= 16 && x <= 146 {
                    if self.search_src_page > 0 { self.search_src_page -= 1; self.flash = true; }
                    return;
                }
                if x >= 174 && x <= 304 {
                    if self.search_src_page + 1 < pages { self.search_src_page += 1; self.flash = true; }
                    return;
                }
            }
            if y >= 312 && y < 312 + 9 * 110 {
                let row = ((y - 312) / 110) as usize;
                let idx = self.search_src_page * per + row;
                if let Some(st) = states.get(idx) {
                    self.search_filter_url = Some(st.url.clone());
                    self.search_page = 0;
                    self.flash = true;
                }
            }
            return;
        }
        // 右侧结果列表
        if x >= 344 && x <= SCREEN_W as i32 - 40 {
            let filtered: Vec<SearchHit> = self.search_hits.iter()
                .filter(|h| self.search_filter_url.as_deref().map(|u| h.source_url == u).unwrap_or(true))
                .cloned().collect();
            for i in 0..5usize {
                let ry = 312 + i as i32 * 210;
                if y >= ry && y < ry + 196 {
                    let idx = self.search_page * 5 + i;
                    if let Some(hit) = filtered.get(idx).cloned() {
                        self.open_detail_from_hit(&hit, Screen::Search);
                    }
                    return;
                }
            }
        }
    }


    pub(super) fn tap_book_detail(&mut self, x: i32, y: i32) {
        let (switching, back) = match &self.detail { Some(d) => (d.switching, d.back), None => { self.screen = Screen::Shelf; return; } };
        if switching {
            let rows = 6usize;
            for i in 0..rows {
                let ry = 130 + i as i32 * 150;
                if y >= ry && y < ry + 142 && x >= 40 && x < SCREEN_W as i32 - 40 {
                    let idx = self.detail.as_ref().map(|d| d.switch_page * rows + i).unwrap_or(0);
                    if let Some(hit) = self.detail.as_ref().and_then(|d| d.switch_hits.get(idx)).cloned() {
                        self.switch_to_hit(&hit);
                    }
                    return;
                }
            }
            if y >= SUB_BOTTOM_Y100 && y <= SUB_BOTTOM_Y100 + 100 {
                let pages = self.detail.as_ref().map(|d| (d.switch_hits.len() + rows - 1) / rows).unwrap_or(1);
                if x >= 56 && x <= 376 {
                    if let Some(d) = self.detail.as_mut() { d.switching = false; d.switch_hits.clear(); }
                    self.flash = false;
                } else if x >= 560 && x <= 880 {
                    if let Some(d) = self.detail.as_mut() { if d.switch_page > 0 { d.switch_page -= 1; } }
                    self.flash = false;
                } else if x >= 896 && x <= 1216 {
                    if let Some(d) = self.detail.as_mut() { if d.switch_page + 1 < pages { d.switch_page += 1; } }
                    self.flash = false;
                }
            }
            return;
        }
        if y >= SUB_BOTTOM_Y100 && y <= SUB_BOTTOM_Y100 + 100 {
            if x >= 728 && x <= 1216 {
                let d = match self.detail.clone() { Some(d) => d, None => return };
                if let Some(id) = d.book_id.clone() {
                    self.open_book(&id);
                } else {
                    let sb = OnlineSearchBook { name: d.title.clone(), author: d.author.clone(), book_url: d.book_url.clone(), origin: d.source_url.clone(), cover_url: None, intro: Some(d.intro.clone()), kind: None, last_chapter: Some(d.latest.clone()), update_time: None, word_count: None, book_source_urls: None };
                    self.request_save_online_book(&d.source_url, &sb, true);
                }
            } else if x >= 392 && x <= 712 {
                if let Some(d) = self.detail.as_mut() { d.switching = true; d.switch_hits.clear(); d.switch_page = 0; }
                self.run_switch_search();
            } else if x >= 56 && x <= 376 {
                self.detail = None;
                self.screen = back;
                self.flash = false;
            }
        }
    }

    pub(super) fn open_replace_screen(&mut self, tab: u8, back: Screen) {
        self.replace_rules = self.store.load_replace_rules();
        self.highlight_rules = self.store.load_highlight_rules();
        self.dict_rules = self.store.load_dict_rules();
        self.txt_toc_rules = self.store.load_txt_toc_rules();
        self.replace_tab = tab.min(3);
        self.replace_back = back;
        self.replace_page = 0;
        self.highlight_page = 0;
        self.dict_page = 0;
        self.txt_toc_page = 0;
        self.message.clear();
        self.screen = Screen::Replace;
        self.flash = true;
    }

    pub(super) fn tap_replace(&mut self, x: i32, y: i32) {
        if y < 96 && x < 130 { self.screen = self.replace_back; self.flash = true; return; }
        let tab = (self.replace_tab as usize).min(3);
        // 左侧分类栏
        if x >= 12 && x < 288 && y >= 120 && y < 120 + 4 * 124 {
            let i = ((y - 120) / 124) as usize;
            if i < 4 && y < 120 + i as i32 * 124 + 112 {
                self.replace_tab = i as u8;
                self.message.clear();
                self.flash = true;
            }
            return;
        }
        let rx = 324i32;
        let rw = SCREEN_W as i32 - 40 - rx;
        // 右侧顶部操作按钮
        if y >= 116 && y < 196 {
            if x >= rx && x < rx + 284 {
                match tab {
                    0 => self.import_replace_rules(),
                    1 => self.import_highlight_rules(),
                    2 => self.import_dict_rules(),
                    _ => self.import_txt_toc_rules(),
                }
                return;
            }
            if x >= rx + 304 && x < rx + 588 {
                match tab {
                    0 => { for r in self.replace_rules.iter_mut() { r.is_enabled = true; } self.store.save_replace_rules(&self.replace_rules); }
                    1 => { for r in self.highlight_rules.iter_mut() { r.is_enabled = true; } self.store.save_highlight_rules(&self.highlight_rules); }
                    2 => { for r in self.dict_rules.iter_mut() { r.enabled = true; } self.store.save_dict_rules(&self.dict_rules); }
                    _ => { for r in self.txt_toc_rules.iter_mut() { r.enable = true; } self.store.save_txt_toc_rules(&self.txt_toc_rules); }
                }
                self.message = "已全部启用".to_string();
                self.flash = true;
                return;
            }
            if x >= rx + 608 && x < rx + 892 {
                match tab {
                    0 => { for r in self.replace_rules.iter_mut() { r.is_enabled = false; } self.store.save_replace_rules(&self.replace_rules); }
                    1 => { for r in self.highlight_rules.iter_mut() { r.is_enabled = false; } self.store.save_highlight_rules(&self.highlight_rules); }
                    2 => { for r in self.dict_rules.iter_mut() { r.enabled = false; } self.store.save_dict_rules(&self.dict_rules); }
                    _ => { for r in self.txt_toc_rules.iter_mut() { r.enable = false; } self.store.save_txt_toc_rules(&self.txt_toc_rules); }
                }
                self.message = "已全部停用".to_string();
                self.flash = true;
                return;
            }
        }
        let rows = 7usize;
        let (total, page) = match tab {
            0 => (self.replace_rules.len(), self.replace_page),
            1 => (self.highlight_rules.len(), self.highlight_page),
            2 => (self.dict_rules.len(), self.dict_page),
            _ => (self.txt_toc_rules.len(), self.txt_toc_page),
        };
        let pages = ((total + rows - 1) / rows).max(1);
        let page = page.min(pages - 1);
        // 规则卡片：点右侧状态胶囊切换启用/停用
        if y >= 280 && y < 280 + rows as i32 * 150 && x >= rx && x < rx + rw {
            let i = ((y - 280) / 150) as usize;
            let ry = 280 + i as i32 * 150;
            if i < rows && y < ry + 138 {
                let idx = page * rows + i;
                if idx >= total { return; }
                let pill_x = rx + rw - 24 - 120;
                if x >= pill_x && x < rx + rw - 24 {
                    match tab {
                        0 => { self.replace_rules[idx].is_enabled = !self.replace_rules[idx].is_enabled; self.store.save_replace_rules(&self.replace_rules); }
                        1 => { self.highlight_rules[idx].is_enabled = !self.highlight_rules[idx].is_enabled; self.store.save_highlight_rules(&self.highlight_rules); }
                        2 => { self.dict_rules[idx].enabled = !self.dict_rules[idx].enabled; self.store.save_dict_rules(&self.dict_rules); }
                        _ => { self.txt_toc_rules[idx].enable = !self.txt_toc_rules[idx].enable; self.store.save_txt_toc_rules(&self.txt_toc_rules); }
                    }
                    self.message.clear();
                    self.flash = true;
                }
                return;
            }
        }
        // 底部操作栏：返回设置靠左，上一页/下一页靠右
        if y >= SUB_BOTTOM_Y80 && y < SUB_BOTTOM_Y80 + BOTTOM_ROW_H {
            if x >= rx && x < rx + 260 {
                self.screen = self.replace_back;
                self.flash = true;
            } else if x >= 800 && x < 1000 {
                let p = match tab { 0 => &mut self.replace_page, 1 => &mut self.highlight_page, 2 => &mut self.dict_page, _ => &mut self.txt_toc_page };
                if *p > 0 { *p -= 1; self.flash = true; }
            } else if x >= 1016 && x < 1216 {
                let p = match tab { 0 => &mut self.replace_page, 1 => &mut self.highlight_page, 2 => &mut self.dict_page, _ => &mut self.txt_toc_page };
                if *p + 1 < pages { *p += 1; self.flash = true; }
            }
        }
    }

    pub fn handle_event(&mut self, ev: UiEvent) {
        if self.font_picker {
            if let UiEvent::Tap(x, y) = &ev { self.tap_font_picker(*x, *y); }
            return;
        }
        match ev {
            UiEvent::Tap(x, y) => self.handle_tap(x, y),
            UiEvent::LongPress(x, y) => self.handle_longpress(x, y),
            UiEvent::SwipeLeft => {
                if self.screen == Screen::Reader {
                    if self.reader.as_ref().map(|r| r.menu).unwrap_or(false) || self.layout_panel || self.bright_toolbar { return; }
                    self.next_page();
                } else if self.screen == Screen::Shelf {
                    self.shelf_change_page(1);
                }
            }
            UiEvent::SwipeRight => {
                if self.screen == Screen::Reader {
                    if self.reader.as_ref().map(|r| r.menu).unwrap_or(false) || self.layout_panel || self.bright_toolbar { return; }
                    self.prev_page();
                } else if self.screen == Screen::Shelf {
                    self.shelf_change_page(-1);
                }
            }
            UiEvent::PageNext => {
                if self.screen == Screen::Reader {
                    if self.reader.as_ref().map(|r| r.menu).unwrap_or(false) || self.layout_panel || self.bright_toolbar { return; }
                    self.next_page();
                } else if self.screen == Screen::Shelf {
                    self.shelf_change_page(1);
                }
            }
            UiEvent::PagePrev => {
                if self.screen == Screen::Reader {
                    if self.reader.as_ref().map(|r| r.menu).unwrap_or(false) || self.layout_panel || self.bright_toolbar { return; }
                    self.prev_page();
                } else if self.screen == Screen::Shelf {
                    self.shelf_change_page(-1);
                }
            }
        }
    }

    pub(super) fn nav_tap(&mut self, x: i32) -> bool {
        match self.screen {
            Screen::Shelf | Screen::Discover | Screen::Search | Screen::Library | Screen::Settings => {}
            _ => return false,
        }
        let prev = self.screen;
        self.keyboard.close();
        self.shelf_menu = false;
        let w = SCREEN_W as i32 / 4;
        let idx = (x / w).clamp(0, 3) as usize;
        self.screen = match idx { 0 => Screen::Shelf, 1 => Screen::Discover, 2 => Screen::Search, _ => Screen::Settings };
        if self.screen == Screen::Settings { self.refresh_frontlight(); }
        let enter_discover = self.screen == Screen::Discover && prev != Screen::Discover;
        if enter_discover {
            self.sources = self.store.load_sources();
            self.source_page = 0;
        }
        if self.screen == Screen::Search && prev != Screen::Search {
            self.search_scope_url = None;
            self.ime.clear();
            self.sources = self.store.load_sources();
            if !self.search_searching && self.search_source_states.is_empty() {
                self.search_source_states = self.enabled_source_values().iter().map(|v| SearchSourceState {
                    url: v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    name: v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    status: 0, count: 0,
                }).collect();
                self.search_src_page = 0;
            }
        }
        if self.screen == Screen::Shelf { self.detail = None; }
        self.message.clear();
        self.flash = true;
        if self.screen == Screen::Discover {
            if enter_discover {
                self.discover_source_picker = false;
                self.discover_kind_picker = false;
                self.discover_src_page = 0;
                self.discover_cat_page = 0;
                self.ensure_discover_source();
            } else {
                // 再次点「发现」：关闭选择浮层回到列表
                self.discover_source_picker = false;
                self.discover_kind_picker = false;
            }
        } else {
            self.discover_source_picker = false;
            self.discover_kind_picker = false;
        }
        true
    }

    pub(super) fn handle_tap(&mut self, x: i32, y: i32) {
        if self.keyboard.open {
            if y >= keyboard::PANEL_TOP && y < SCREEN_H as i32 {
                self.tap_keyboard_popup(x, y);
                return;
            }
            // 点弹层外区域先收起键盘，后续页面逻辑照常处理（如重点输入框会再次弹出）
            self.keyboard.close();
            self.message.clear();
        }
        if self.dialog.is_some() { self.handle_dialog_tap(x, y); return; }
        if self.shelf_sheet.is_some() {
            if y >= NAV_Y {
                self.shelf_sheet = None;
            } else {
                self.tap_shelf_sheet(x, y);
                return;
            }
        }
        if self.settings_panel.is_some() {
            if y >= NAV_Y {
                self.settings_panel = None;
            } else {
                self.tap_settings_panel(x, y);
                return;
            }
        }
        if self.shelf_menu {
            self.tap_shelf_menu(x, y);
            return;
        }
        if y >= NAV_Y && self.nav_tap(x) { return; }
        match self.screen {
            Screen::Shelf => self.tap_shelf(x, y),
            Screen::Discover => self.tap_discover(x, y),
            Screen::Search => self.tap_search(x, y),
            Screen::Library => self.tap_library(x, y),
            Screen::Sources => self.tap_sources(x, y),
            Screen::Settings => self.tap_settings(x, y),
            Screen::Reader => self.tap_reader(x, y),
            Screen::Toc => self.tap_toc(x, y),
            Screen::Bookmarks => self.tap_bookmarks(x, y),
            Screen::ReaderSearch => self.tap_reader_search(x, y),
            Screen::Explore => self.tap_explore(x, y),
            Screen::BookDetail => self.tap_book_detail(x, y),
            Screen::Replace => self.tap_replace(x, y),
            Screen::Cache => self.tap_cache(x, y),
            Screen::SourceEdit => self.tap_source_edit(x, y),
            Screen::SourceGroups => self.tap_source_groups(x, y),
            Screen::SourceImport => self.tap_source_import(x, y),
            Screen::SourceDebug => self.tap_source_debug(x, y),
            Screen::SourceLogin => self.tap_source_login(x, y),
            Screen::NetworkSettings => self.tap_network_settings(x, y),
        }
    }

    pub(super) fn handle_longpress(&mut self, x: i32, y: i32) {
        if self.dialog.is_some() || self.shelf_menu { return; }
        match self.screen {
            Screen::Shelf => {
                if let Some(b) = self.shelf_card_at(x, y) {
                    if self.shelf_filter == 0 {
                        self.shelf_sheet = Some(ShelfSheet::Actions(b.id));
                        self.flash = true;
                    } else {
                        self.dialog = Some(Dialog {
                            text: format!("删除《{}》？", truncate(&b.title, 18)),
                            detail: "仅从书架移除，不会删除原文件".to_string(),
                            action: DialogAction::DeleteBook(b.id),
                        });
                        self.flash = true;
                    }
                }
            }
            Screen::Library => {
                if self.lib_manage { return; }
                if self.import_job.is_some() {
                    self.message = "正在后台导入中，暂不可删除文件".to_string();
                    self.flash = true;
                    return;
                }
                if y >= LIB_LIST_TOP && y < LIB_LIST_TOP + LIB_ROWS as i32 * LIB_ROW_STEP && x >= 40 && x < SCREEN_W as i32 - 40 {
                    let row = ((y - LIB_LIST_TOP) / LIB_ROW_STEP) as usize;
                    let ry = LIB_LIST_TOP + row as i32 * LIB_ROW_STEP;
                    if row < LIB_ROWS && y < ry + LIB_ROW_H {
                        let entries = self.lib_entries();
                        let idx = self.lib_page * LIB_ROWS + row;
                        if let Some((p, _)) = entries.get(idx).cloned() {
                            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
                            self.dialog = Some(Dialog {
                                text: format!("删除文件 {}？", truncate(&name, 18)),
                                detail: "同时移出书架，删除后不可恢复".to_string(),
                                action: DialogAction::DeleteFile(p.display().to_string()),
                            });
                            self.flash = true;
                        }
                    }
                }
            }
            Screen::Sources => self.tap_source_longpress(x, y),
            Screen::Reader => {
                let menu = self.reader.as_ref().map(|r| r.menu).unwrap_or(false);
                let (top, bot) = if self.reader_chrome { (READER_TOP, READER_BAR_Y) } else { (0, SCREEN_H as i32) };
                if !menu && !self.layout_panel && !self.bright_toolbar && y >= top && y < bot {
                    self.toggle_bookmark();
                }
            }
            Screen::Replace => {
                let rx = 324i32;
                let rw = SCREEN_W as i32 - 40 - rx;
                let rows = 7usize;
                if y >= 280 && y < 280 + rows as i32 * 150 && x >= rx && x < rx + rw {
                    let i = ((y - 280) / 150) as usize;
                    let ry = 280 + i as i32 * 150;
                    if i < rows && y < ry + 138 {
                        let tab = (self.replace_tab as usize).min(3);
                        let (total, page) = match tab {
                            0 => (self.replace_rules.len(), self.replace_page),
                            1 => (self.highlight_rules.len(), self.highlight_page),
                            2 => (self.dict_rules.len(), self.dict_page),
                            _ => (self.txt_toc_rules.len(), self.txt_toc_page),
                        };
                        let idx = page * rows + i;
                        if idx < total {
                            let (kind, name) = match tab {
                                0 => ("净化规则", self.replace_rules[idx].name.clone()),
                                1 => ("高亮规则", self.highlight_rules[idx].display_name()),
                                2 => ("字典规则", self.dict_rules[idx].name.clone()),
                                _ => ("TXT 目录规则", self.txt_toc_rules[idx].name.clone()),
                            };
                            let action = match tab {
                                0 => DialogAction::DeleteReplace(idx),
                                1 => DialogAction::DeleteHighlight(idx),
                                2 => DialogAction::DeleteDictRule(idx),
                                _ => DialogAction::DeleteTxtRule(idx),
                            };
                            self.dialog = Some(Dialog {
                                text: format!("删除{} {}？", kind, truncate(&name, 16)),
                                detail: "从本地规则列表移除".to_string(),
                                action,
                            });
                            self.flash = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_dialog_tap(&mut self, x: i32, y: i32) {
        if y >= 980 && y <= 1100 {
            if x >= 180 && x <= 560 {
                self.dialog = None;
                self.flash = true;
            } else if x >= 712 && x <= 1092 {
                let action = match self.dialog.take() { Some(d) => d.action, None => return };
                self.execute_dialog(action);
            }
            return;
        }
    }

    pub(super) fn execute_dialog(&mut self, action: DialogAction) {
        match action {
            DialogAction::DeleteBook(id) => {
                let title = self.books.iter().find(|b| b.id == id).map(|b| b.title.clone()).unwrap_or_default();
                self.store.delete_book(&id);
                self.books = self.store.load_library();
                if self.reader.as_ref().map(|r| r.book_id == id).unwrap_or(false) {
                    self.reader = None;
                    self.screen = Screen::Shelf;
                }
                self.message = format!("已删除《{}》", truncate(&title, 16));
            }
            DialogAction::DeleteFile(path) => {
                let p = std::path::PathBuf::from(&path);
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
                match fs::remove_file(&p) {
                    Ok(_) => {
                        if let Some(b) = self.books.iter().find(|b| b.source_path == path).cloned() {
                            self.store.delete_book(&b.id);
                        }
                        self.books = self.store.load_library();
                        self.message = format!("已删除文件 {}", truncate(&name, 20));
                    }
                    Err(e) => self.message = format!("删除失败: {}", e),
                }
            }
            DialogAction::DeleteSource(idx) => {
                if idx < self.sources.len() {
                    let name = self.sources[idx].get("bookSourceName").and_then(|v| v.as_str()).unwrap_or("?").to_string();
                    self.sources.remove(idx);
                    self.store.save_sources(&self.sources);
                    self.message = format!("已删除书源 {}", truncate(&name, 16));
                }
            }
            DialogAction::DeleteSourceByUrl(url) => { self.delete_source_by_url(&url); }
            DialogAction::DeleteSourceSelected => { self.delete_selected_sources(); }
            DialogAction::DeleteSourceGroup(g) => { self.delete_source_group(&g); }
            DialogAction::ResetNetworkSettings => { self.reset_network_settings(); }
            DialogAction::DeleteHighlight(idx) => {
                if idx < self.highlight_rules.len() {
                    let name = self.highlight_rules[idx].display_name();
                    self.highlight_rules.remove(idx);
                    self.store.save_highlight_rules(&self.highlight_rules);
                    self.message = format!("已删除高亮规则 {}", truncate(&name, 16));
                    let max_page = self.highlight_rules.len().saturating_sub(1) / 7;
                    if self.highlight_page > max_page { self.highlight_page = max_page; }
                }
            }
            DialogAction::DeleteReplace(idx) => {
                if idx < self.replace_rules.len() {
                    let name = self.replace_rules[idx].name.clone();
                    self.replace_rules.remove(idx);
                    self.store.save_replace_rules(&self.replace_rules);
                    self.message = format!("已删除净化规则 {}", truncate(&name, 16));
                    let max_page = self.replace_rules.len().saturating_sub(1) / 7;
                    if self.replace_page > max_page { self.replace_page = max_page; }
                }
            }
            DialogAction::DeleteDictRule(idx) => {
                if idx < self.dict_rules.len() {
                    let name = self.dict_rules[idx].name.clone();
                    self.dict_rules.remove(idx);
                    self.store.save_dict_rules(&self.dict_rules);
                    self.message = format!("已删除字典规则 {}", truncate(&name, 16));
                    let max_page = self.dict_rules.len().saturating_sub(1) / 7;
                    if self.dict_page > max_page { self.dict_page = max_page; }
                }
            }
            DialogAction::DeleteTxtRule(idx) => {
                if idx < self.txt_toc_rules.len() {
                    let name = self.txt_toc_rules[idx].name.clone();
                    self.txt_toc_rules.remove(idx);
                    self.store.save_txt_toc_rules(&self.txt_toc_rules);
                    self.message = format!("已删除 TXT 目录规则 {}", truncate(&name, 16));
                    let max_page = self.txt_toc_rules.len().saturating_sub(1) / 7;
                    if self.txt_toc_page > max_page { self.txt_toc_page = max_page; }
                }
            }
            DialogAction::RemoveBooks(ids) => {
                let n = ids.len();
                for id in &ids { self.store.delete_book(id); }
                self.books = self.store.load_library();
                self.cover_cache_clear();
                self.lib_selected.clear();
                if self.reader.as_ref().map(|r| ids.contains(&r.book_id)).unwrap_or(false) { self.reader = None; self.screen = Screen::Library; }
                let pages = self.lib_page_count();
                if self.lib_page >= pages { self.lib_page = pages.saturating_sub(1); }
                self.message = format!("已移出书架 {} 本", n);
            }
            DialogAction::DeleteFiles(paths) => {
                let mut ok = 0usize;
                let mut fail = 0usize;
                let mut removed_ids: Vec<String> = Vec::new();
                for ps in &paths {
                    match fs::remove_file(ps) {
                        Ok(_) => {
                            ok += 1;
                            if let Some(b) = self.books.iter().find(|b| b.source_path == *ps).cloned() { removed_ids.push(b.id); }
                        }
                        Err(_) => { fail += 1; }
                    }
                    self.lib_selected.remove(ps);
                }
                for id in &removed_ids { self.store.delete_book(id); }
                self.books = self.store.load_library();
                self.lib_files = None;
                self.cover_cache_clear();
                if self.reader.as_ref().map(|r| removed_ids.contains(&r.book_id)).unwrap_or(false) { self.reader = None; self.screen = Screen::Library; }
                let pages = self.lib_page_count();
                if self.lib_page >= pages { self.lib_page = pages.saturating_sub(1); }
                self.message = if fail == 0 { format!("已删除 {} 个文件", ok) } else { format!("已删除 {} 个，失败 {} 个", ok, fail) };
            }
            DialogAction::RestoreBackup(path) => {
                self.settings_do_restore(std::path::Path::new(&path));
            }
            DialogAction::RestoreWebDav(name) => {
                let root = self.webdav_root();
                let url = format!("{}{}", root, name);
                let dir = crate::backup::backup_dir(&self.store);
                let _ = fs::create_dir_all(&dir);
                let tmp = dir.join(".webdav-restore.zip");
                match self.webdav_call("download", &url, Some(&tmp.display().to_string()), 30) {
                    Ok(_) => {
                        self.settings_do_restore(&tmp);
                        let _ = fs::remove_file(&tmp);
                    }
                    Err(e) => {
                        self.message = format!("WebDAV 下载失败：{}", truncate(&e, 24));
                        self.flash = true;
                    }
                }
            }
            DialogAction::Exit => { self.save_progress(); self.store.save_config_now(&self.config); self.quit = true; return; }
        }
        self.dialog = None;
        self.flash = true;
    }

    pub(super) fn shelf_card_at(&self, x: i32, y: i32) -> Option<Book> {
        if self.shelf_filter == 0 {
            let row = self.shelf_lib_row_at(x, y)?;
            let books = self.shelf_lib_books();
            let idx = self.shelf_page * SHELF_LIB_ROWS + row;
            return books.get(idx).cloned();
        }
        let books = self.shelf_books();
        if books.is_empty() { return None; }
        if self.config.shelf_style == 1 {
            if y < SHELF_LIST_TOP || x < 56 || x > SCREEN_W as i32 - 56 { return None; }
            let row = ((y - SHELF_LIST_TOP) / SHELF_LIST_STEP) as usize;
            if row >= SHELF_PER_PAGE { return None; }
            let top = SHELF_LIST_TOP + row as i32 * SHELF_LIST_STEP;
            if y > top + SHELF_LIST_ROW_H { return None; }
            let idx = self.shelf_page * SHELF_PER_PAGE + row;
            return books.get(idx).cloned();
        }
        // 继续阅读大卡片整块可点
        if x >= 56 && x <= SCREEN_W as i32 - 56 && y >= SHELF_HERO_Y && y <= SHELF_HERO_Y + SHELF_HERO_H {
            return books.get(0).cloned();
        }
        if y < SHELF_GRID_TOP || y >= NAV_Y { return None; }
        let grid_w = SHELF_COLS as i32 * SHELF_COVER_W + (SHELF_COLS as i32 - 1) * SHELF_GAP_X;
        if x < SHELF_MARGIN_X || x >= SHELF_MARGIN_X + grid_w { return None; }
        let row = ((y - SHELF_GRID_TOP) / SHELF_ROW_H) as usize;
        if row >= SHELF_ROWS { return None; }
        let col = ((x - SHELF_MARGIN_X) / (SHELF_COVER_W + SHELF_GAP_X)) as usize;
        if col >= SHELF_COLS { return None; }
        let cx = SHELF_MARGIN_X + col as i32 * (SHELF_COVER_W + SHELF_GAP_X);
        if x > cx + SHELF_COVER_W { return None; }
        let row_top = SHELF_GRID_TOP + row as i32 * SHELF_ROW_H;
        if y < row_top || y > row_top + SHELF_CARD_H { return None; }
        let grid_books = if books.len() > 1 { &books[1..] } else { &books[books.len()..] };
        let idx = self.shelf_page * SHELF_PER_PAGE + row * SHELF_COLS + col;
        grid_books.get(idx).cloned()
    }

    pub(super) fn tap_shelf(&mut self, x: i32, y: i32) {
        // 顶部右侧菜单按钮
        if y >= 20 && y <= 104 && x >= SCREEN_W as i32 - 56 - 132 && x <= SCREEN_W as i32 - 56 {
            self.shelf_menu = !self.shelf_menu;
            self.message.clear();
            self.flash = false;
            return;
        }
        // 筛选胶囊：在读 / 书库
        if y >= SHELF_CHIP_Y - 6 && y <= SHELF_CHIP_Y + SHELF_CHIP_H + 6 {
            let mut cx = 56i32;
            for (label, filter) in SHELF_FILTERS.iter() {
                let tw = self.ui_font.text_width(label, FS_ITEM) as i32;
                let cw = tw + 56;
                if x >= cx && x <= cx + cw {
                    self.shelf_filter = *filter;
                    self.shelf_page = 0;
                    self.message.clear();
                    self.flash = true;
                    return;
                }
                cx += cw + 14;
            }
        }
        if self.shelf_filter == 0 {
            self.tap_shelf_lib(x, y);
            return;
        }
        let quick_n = self.shelf_books().len();
        if quick_n <= 1 {
            let qy = self.shelf_quick_y(quick_n);
            if y >= qy && y <= qy + SHELF_QUICK_H {
                if x >= SHELF_QUICK_X1 && x <= SHELF_QUICK_X1 + SHELF_QUICK_W {
                    self.open_library();
                    return;
                }
                if x >= SHELF_QUICK_X2 && x <= SHELF_QUICK_X2 + SHELF_QUICK_W {
                    self.toggle_web_service();
                    self.flash = true;
                    return;
                }
            }
        }
        if let Some(b) = self.shelf_card_at(x, y) {
            self.open_book(&b.id);
        }
    }

    pub(super) fn lib_chip_at(&mut self, labels: &[(&str, u8)], y0: i32, x: i32, y: i32) -> Option<u8> {
        if y < y0 || y > y0 + LIB_CHIP_H { return None; }
        let mut cx = 56i32;
        for (label, val) in labels.iter() {
            let tw = self.ui_font.text_width(label, FS_ITEM) as i32;
            let cw = tw + 48;
            if x >= cx && x < cx + cw { return Some(*val); }
            cx += cw + LIB_CHIP_GAP;
        }
        None
    }

    pub(super) fn draw_lib_chips(&mut self, canvas: &mut Canvas, labels: &[(&str, u8)], y: i32, active: u8) {
        let mut cx = 56i32;
        for (label, val) in labels.iter() {
            let tw = self.ui_font.text_width(label, FS_ITEM) as i32;
            let cw = tw + 48;
            let on = active == *val;
            let cr = Canvas::ui_radius(cw, LIB_CHIP_H);
            if on {
                canvas.fill_round_rect(cx, y, cw, LIB_CHIP_H, cr, 0);
                self.draw_centered_text(canvas, cx, y, cw, LIB_CHIP_H, label, FS_BUTTON, 255);
            } else {
                canvas.fill_round_rect(cx, y, cw, LIB_CHIP_H, cr, G_SURFACE_ALT);
                canvas.stroke_round_rect(cx, y, cw, LIB_CHIP_H, cr, 2.0, G_BORDER_SOFT);
                self.draw_centered_text(canvas, cx, y, cw, LIB_CHIP_H, label, FS_BUTTON, 68);
            }
            cx += cw + LIB_CHIP_GAP;
        }
    }

    pub(super) fn tap_library(&mut self, x: i32, y: i32) {
        if y < 96 && x < 130 { self.screen = self.library_back; self.flash = true; return; }
        // 第一行：状态筛选 + 管理开关
        if let Some(f) = self.lib_chip_at(&LIB_STATUS_FILTERS, LIB_STATUS_Y, x, y) {
            if self.lib_status != f {
                self.lib_status = f;
                self.lib_page = 0;
                self.message.clear();
                self.flash = true;
            }
            return;
        }
        if y >= LIB_STATUS_Y && y <= LIB_STATUS_Y + LIB_CHIP_H && x >= SCREEN_W as i32 - 56 - 168 && x <= SCREEN_W as i32 - 56 {
            self.lib_manage = !self.lib_manage;
            if !self.lib_manage { self.lib_selected.clear(); }
            self.message.clear();
            self.flash = true;
            return;
        }
        // 第二行：格式筛选 + 导入全部 / 全选本页
        if let Some(f) = self.lib_chip_at(&LIB_FORMAT_FILTERS, LIB_FORMAT_Y, x, y) {
            if self.lib_format != f {
                self.lib_format = f;
                self.lib_page = 0;
                self.message.clear();
                self.flash = true;
            }
            return;
        }
        if y >= LIB_FORMAT_Y && y <= LIB_FORMAT_Y + LIB_CHIP_H && x >= SCREEN_W as i32 - 56 - 224 && x <= SCREEN_W as i32 - 56 {
            if self.lib_manage {
                let entries = self.lib_entries();
                let start = self.lib_page * LIB_ROWS;
                let page_paths: Vec<String> = entries.iter().skip(start).take(LIB_ROWS).map(|(p, _)| p.display().to_string()).collect();
                let all_sel = !page_paths.is_empty() && page_paths.iter().all(|p| self.lib_selected.contains(p));
                if all_sel {
                    for p in page_paths { self.lib_selected.remove(&p); }
                } else {
                    for p in page_paths { self.lib_selected.insert(p); }
                }
                self.message.clear();
                self.flash = true;
            } else {
                self.scan_import_async(false, true);
            }
            return;
        }
        // 翻页
        if y >= LIB_PAGER_Y && y <= LIB_PAGER_Y + 88 {
            let pages = self.lib_page_count();
            if x >= 520 && x <= 860 {
                if self.lib_page > 0 { self.lib_page -= 1; self.message.clear(); self.flash = true; }
                return;
            }
            if x >= 876 && x <= 1216 {
                if self.lib_page + 1 < pages { self.lib_page += 1; self.message.clear(); self.flash = true; }
                return;
            }
        }
        // 底部操作区
        if y >= LIB_ACTION_Y && y <= LIB_ACTION_Y + LIB_ACTION_H {
            if self.lib_manage {
                let n = self.lib_selected.len();
                if n == 0 {
                    self.message = "请先勾选要操作的文件".to_string();
                    self.flash = true;
                    return;
                }
                if x >= 56 && x <= 616 {
                    let ids: Vec<String> = self.books.iter().filter(|b| self.lib_selected.contains(&b.source_path)).map(|b| b.id.clone()).collect();
                    if ids.is_empty() {
                        self.message = "所选文件都还没导入书架".to_string();
                        self.flash = true;
                        return;
                    }
                    self.dialog = Some(Dialog {
                        text: format!("移出书架所选 {} 项？", ids.len()),
                        detail: "保留 /mnt/us/books 原文件，仅从书架移除".to_string(),
                        action: DialogAction::RemoveBooks(ids),
                    });
                    self.flash = false;
                    return;
                }
                if x >= 656 && x <= 1216 {
                    let paths: Vec<String> = self.lib_selected.iter().cloned().collect();
                    self.dialog = Some(Dialog {
                        text: format!("删除所选 {} 个文件？", paths.len()),
                        detail: "同时移出书架，删除后不可恢复".to_string(),
                        action: DialogAction::DeleteFiles(paths),
                    });
                    self.flash = false;
                    return;
                }
            } else if x >= 56 && x <= 416 {
                let stale: Vec<String> = self.books.iter().filter(|b| !b.is_online && b.source_path.starts_with("/mnt/us/books/") && !std::path::Path::new(&b.source_path).is_file()).map(|b| b.id.clone()).collect();
                if stale.is_empty() {
                    self.message = "没有失效的书架记录".to_string();
                    self.flash = true;
                } else {
                    self.dialog = Some(Dialog {
                        text: format!("清理失效书架 {} 本？", stale.len()),
                        detail: "原文件已不在 /mnt/us/books，仅移出书架".to_string(),
                        action: DialogAction::RemoveBooks(stale),
                    });
                    self.flash = false;
                }
                return;
            }
        }
        // 文件行
        if y >= LIB_LIST_TOP && y < LIB_LIST_TOP + LIB_ROWS as i32 * LIB_ROW_STEP && x >= 40 && x <= SCREEN_W as i32 - 40 {
            let row = ((y - LIB_LIST_TOP) / LIB_ROW_STEP) as usize;
            let ry = LIB_LIST_TOP + row as i32 * LIB_ROW_STEP;
            if row < LIB_ROWS && y < ry + LIB_ROW_H {
                let entries = self.lib_entries();
                let idx = self.lib_page * LIB_ROWS + row;
                if let Some((p, done)) = entries.get(idx).cloned() {
                    let ps = p.display().to_string();
                    if self.lib_manage {
                        if self.lib_selected.contains(&ps) { self.lib_selected.remove(&ps); } else { self.lib_selected.insert(ps); }
                        self.message.clear();
                        self.flash = true;
                    } else if done {
                        if let Some(b) = self.books.iter().find(|b| b.source_path == ps).cloned() {
                            self.open_book(&b.id);
                        }
                    } else if self.import_job.is_some() {
                        self.message = "正在后台导入中，请稍候…".to_string();
                        self.flash = true;
                    } else {
                        self.start_import_paths(vec![p], false);
                        self.flash = true;
                    }
                }
                return;
            }
        }
    }

    pub(super) fn import_sources_dir(&mut self) {
        let dir = "/mnt/us/legado-kindle/import/booksources";
        let rd = match fs::read_dir(dir) { Ok(r) => r, Err(_) => { self.message = format!("未找到目录 {}", dir); return; } };
        let mut added = 0usize;
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase() != "json" { continue; }
            let s = match fs::read_to_string(&p) { Ok(s) => s, Err(_) => continue };
            let s = s.trim_start_matches('\u{feff}');
            let v: serde_json::Value = match serde_json::from_str(s) { Ok(v) => v, Err(_) => continue };
            let items: Vec<serde_json::Value> = match v { serde_json::Value::Array(a) => a, serde_json::Value::Object(_) => vec![v], _ => continue };
            for it in items {
                if it.get("bookSourceName").is_none() { continue; }
                let url = it.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if url.is_empty() { continue; }
                if let Some(pos) = self.sources.iter().position(|x| x.get("bookSourceUrl").and_then(|u| u.as_str()) == Some(url.as_str())) {
                    self.sources[pos] = it;
                } else { self.sources.push(it); added += 1; }
            }
        }
        self.store.save_sources(&self.sources);
        self.message = format!("书源导入完成，新增 {} 个，共 {} 个", added, self.sources.len());
    }

    pub(super) fn tap_discover(&mut self, x: i32, y: i32) {
        if self.discover_source_picker { self.tap_discover_source_picker(x, y); return; }
        if self.discover_kind_picker { self.tap_discover_kind_picker(x, y); return; }
        // 右上角书源胶囊
        let (px, py, pw, ph) = self.discover_source_pill_rect();
        if x >= px && x < px + pw && y >= py && y < py + ph {
            self.open_discover_source_picker();
            return;
        }
        // 分类 chips
        if y >= DISC_CHIP_Y && y < DISC_CHIP_Y + DISC_CHIP_H {
            let bar = self.discover_chip_bar();
            for item in bar.items.iter() {
                if x >= item.x && x < item.x + item.w {
                    if let Some(k) = self.explore_kinds.get(item.idx).cloned() {
                        if let Some(url) = k.url.clone().filter(|u| !u.trim().is_empty()) {
                            if self.explore_kind_url == url && !self.explore_books.is_empty() { return; }
                            self.explore_page = 1;
                            self.explore_book_page = 0;
                            self.load_explore_books(&url, &k.title, 1);
                        }
                    }
                    return;
                }
            }
            if let Some((mx, mw)) = bar.more {
                if x >= mx && x < mx + mw {
                    self.open_discover_kind_picker();
                    return;
                }
            }
        }
        // 主推书操作按钮 / 换一批 / 主推书卡片 / 推荐小卡
        if !self.explore_books.is_empty() {
            let start = self.explore_book_page * DISC_PER_PAGE;
            if let Some(hero) = self.explore_books.get(start).cloned() {
                let bx = DISC_HERO_TEXT_X;
                let by = DISC_HERO_BTN_Y;
                if y >= by && y < by + DISC_HERO_BTN_H {
                    if x >= bx && x < bx + DISC_HERO_PRIMARY_W {
                        self.discover_start_hero(hero);
                        return;
                    }
                    let sx = bx + DISC_HERO_PRIMARY_W + DISC_HERO_BTN_GAP;
                    if x >= sx && x < sx + DISC_HERO_SECONDARY_W {
                        self.discover_add_hero(hero);
                        return;
                    }
                }
                if y >= 636 && y <= 704 && x >= DISC_REFRESH_HIT_X {
                    self.discover_refresh_batch();
                    return;
                }
                if x >= DISC_CARD_X && x < DISC_CARD_X + DISC_CARD_W && y >= DISC_HERO_Y && y < DISC_HERO_Y + DISC_HERO_H {
                    self.open_discover_book_detail(hero);
                    return;
                }
            } else if y >= 636 && y <= 704 && x >= DISC_REFRESH_HIT_X {
                self.discover_refresh_batch();
                return;
            }
            for i in 1..DISC_PER_PAGE {
                let idx = start + i;
                if idx >= self.explore_books.len() { break; }
                let k = i - 1;
                let col = k % DISC_GRID_COLS;
                let row = k / DISC_GRID_COLS;
                let cx = DISC_CARD_X + col as i32 * (DISC_GRID_CARD_W + DISC_GRID_GAP_X);
                let cy = DISC_GRID_Y + row as i32 * DISC_GRID_STEP_Y;
                if x >= cx && x < cx + DISC_GRID_CARD_W && y >= cy && y < cy + DISC_GRID_CARD_H {
                    let sb = self.explore_books[idx].clone();
                    self.open_discover_book_detail(sb);
                    return;
                }
            }
        } else if y >= 636 && y <= 704 && x >= DISC_REFRESH_HIT_X {
            self.discover_refresh_batch();
            return;
        }
        // 底部分页
        if y >= DISC_PAGER_BTN_Y - 10 && y < DISC_PAGER_BTN_Y + DISC_PAGER_BTN_H + 14 {
            let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
            let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
            if x >= prev_x && x < prev_x + DISC_PAGER_BTN_W {
                self.discover_prev_page();
            } else if x >= next_x && x < next_x + DISC_PAGER_BTN_W {
                self.discover_next_page();
            }
        }
    }

    fn open_discover_book_detail(&mut self, sb: OnlineSearchBook) {
        let base = self.explore_source_url.clone();
        let mut sb2 = sb;
        sb2.book_url = absolute_url(&base, &sb2.book_url);
        let hit = SearchHit { source_url: base, source_name: self.explore_source_name.clone(), book: sb2 };
        self.open_detail_from_hit(&hit, Screen::Discover);
    }

    pub(super) fn discover_existing_book_id(&self, sb: &OnlineSearchBook) -> Option<String> {
        let abs = absolute_url(&self.explore_source_url, &sb.book_url);
        self.books.iter().find(|b| b.is_online && b.source_url == self.explore_source_url && b.book_url == abs).map(|b| b.id.clone())
    }

    fn discover_start_hero(&mut self, sb: OnlineSearchBook) {
        if let Some(id) = self.discover_existing_book_id(&sb) {
            self.open_book(&id);
            return;
        }
        let src = self.explore_source_url.clone();
        self.request_save_online_book(&src, &sb, true);
    }

    fn discover_add_hero(&mut self, sb: OnlineSearchBook) {
        if self.discover_existing_book_id(&sb).is_some() {
            self.message = "已在书架".to_string();
            self.flash = true;
            return;
        }
        let src = self.explore_source_url.clone();
        self.request_save_online_book(&src, &sb, false);
    }

    fn discover_refresh_batch(&mut self) {
        if self.pending.is_some() {
            self.message = "正在处理中，请稍候...".to_string();
            self.flash = true;
            return;
        }
        if self.explore_kind_url.trim().is_empty() {
            self.message = "请先选择分类".to_string();
            self.flash = true;
            return;
        }
        let url = self.explore_kind_url.clone();
        let title = self.explore_kind_title.clone();
        let next_page = self.explore_page + 1;
        self.load_explore_books(&url, &title, next_page);
    }

    pub(super) fn discover_local_pages(&self) -> usize {
        ((self.explore_books.len() + DISC_PER_PAGE - 1) / DISC_PER_PAGE).max(1)
    }

    /// 底部分页只翻当前这一批书籍的本地页；取新一批由「换一批」负责，避免源不支持 page 参数时重复/错序。
    pub(super) fn discover_prev_page(&mut self) {
        if self.explore_book_page > 0 {
            self.explore_book_page -= 1;
            self.message.clear();
            self.flash = true;
        }
    }

    pub(super) fn discover_next_page(&mut self) {
        if self.explore_book_page + 1 < self.discover_local_pages() {
            self.explore_book_page += 1;
            self.message.clear();
            self.flash = true;
        }
    }

    pub(super) fn open_discover_source_picker(&mut self) {
        let list = self.discover_sources();
        if list.is_empty() {
            self.message = "没有可用的发现书源，请到「我的 → 书源管理」导入或启用带发现页的书源".to_string();
            self.flash = true;
            return;
        }
        let cur = list.iter().position(|&i| {
            self.sources.get(i).and_then(|v| v.get("bookSourceUrl")).and_then(|u| u.as_str()) == Some(self.explore_source_url.as_str())
        }).unwrap_or(0);
        self.discover_src_page = cur / PICK_ROWS;
        self.discover_source_picker = true;
        self.discover_kind_picker = false;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn open_discover_kind_picker(&mut self) {
        if self.explore_kinds.is_empty() {
            self.message = "该书源没有可用的发现分类".to_string();
            self.flash = true;
            return;
        }
        let cur = self.explore_kinds.iter().position(|k| {
            k.url.as_deref().map(|u| u.trim()) == Some(self.explore_kind_url.trim())
        }).unwrap_or(0);
        self.discover_cat_page = cur / PICK_ROWS;
        self.discover_kind_picker = true;
        self.discover_source_picker = false;
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn tap_discover_source_picker(&mut self, x: i32, y: i32) {
        if y < 96 && x >= 30 && x < 140 { self.discover_source_picker = false; self.message.clear(); self.flash = true; return; }
        let list = self.discover_sources();
        let pages = ((list.len() + PICK_ROWS - 1) / PICK_ROWS).max(1);
        if y >= PICK_LIST_Y && x >= 40 && x < SCREEN_W as i32 - 40 {
            let i = ((y - PICK_LIST_Y) / PICK_ROW_STEP) as usize;
            if i < PICK_ROWS {
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                if y < ry + PICK_ROW_H {
                    let idx = self.discover_src_page * PICK_ROWS + i;
                    if let Some(&src_idx) = list.get(idx) {
                        self.open_explore_source(src_idx);
                    }
                    return;
                }
            }
        }
        if y >= DISC_PAGER_Y && y < DISC_PAGER_Y + DISC_PAGER_BTN_H + 14 {
            let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
            let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
            if x >= prev_x && x < prev_x + DISC_PAGER_BTN_W {
                if self.discover_src_page > 0 { self.discover_src_page -= 1; self.flash = true; }
            } else if x >= next_x && x < next_x + DISC_PAGER_BTN_W {
                if self.discover_src_page + 1 < pages { self.discover_src_page += 1; self.flash = true; }
            }
        }
    }

    pub(super) fn tap_discover_kind_picker(&mut self, x: i32, y: i32) {
        if y < 96 && x >= 30 && x < 140 { self.discover_kind_picker = false; self.message.clear(); self.flash = true; return; }
        let total = self.explore_kinds.len();
        let pages = ((total + PICK_ROWS - 1) / PICK_ROWS).max(1);
        if y >= PICK_LIST_Y && x >= 40 && x < SCREEN_W as i32 - 40 {
            let i = ((y - PICK_LIST_Y) / PICK_ROW_STEP) as usize;
            if i < PICK_ROWS {
                let ry = PICK_LIST_Y + i as i32 * PICK_ROW_STEP;
                if y < ry + PICK_ROW_H {
                    let idx = self.discover_cat_page * PICK_ROWS + i;
                    if let Some(k) = self.explore_kinds.get(idx).cloned() {
                        let url = k.url.clone().unwrap_or_default();
                        self.discover_kind_picker = false;
                        self.message.clear();
                        self.flash = true;
                        if !url.trim().is_empty() && (url != self.explore_kind_url || self.explore_books.is_empty()) {
                            self.explore_page = 1;
                            self.explore_book_page = 0;
                            self.load_explore_books(&url, &k.title, 1);
                        }
                    }
                    return;
                }
            }
        }
        if y >= DISC_PAGER_Y && y < DISC_PAGER_Y + DISC_PAGER_BTN_H + 14 {
            let prev_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W * 2 - DISC_PAGER_BTN_GAP;
            let next_x = DISC_CARD_X + DISC_CARD_W - DISC_PAGER_BTN_W;
            if x >= prev_x && x < prev_x + DISC_PAGER_BTN_W {
                if self.discover_cat_page > 0 { self.discover_cat_page -= 1; self.flash = true; }
            } else if x >= next_x && x < next_x + DISC_PAGER_BTN_W {
                if self.discover_cat_page + 1 < pages { self.discover_cat_page += 1; self.flash = true; }
            }
        }
    }

}
