use super::*;
use legado_ipc::WorkerRequest;

impl App {
    /// 可用于发现页的书源下标（启用 + 文本源 + 配置了 exploreUrl）。
    pub(super) fn discover_sources(&self) -> Vec<usize> {
        self.sources.iter().enumerate().filter(|(_, v)| {
            let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
            if !enabled { return false; }
            let st = v.get("bookSourceType").and_then(|x| x.as_i64()).unwrap_or(0);
            if st != 0 { return false; }
            v.get("exploreUrl").and_then(|x| x.as_str()).map(|u| !u.trim().is_empty()).unwrap_or(false)
        }).map(|(i, _)| i).collect()
    }

    /// 进入发现页时确保有当前书源：优先保留上次的书源，否则自动选第一个可用书源。
    pub(super) fn ensure_discover_source(&mut self) {
        let list = self.discover_sources();
        if list.is_empty() {
            self.explore_source_url.clear();
            self.explore_source_name.clear();
            self.explore_kinds.clear();
            self.explore_books.clear();
            self.explore_kind_title.clear();
            self.explore_kind_url.clear();
            self.explore_cover_inflight = None;
            self.discover_need_load = false;
            self.message = "没有可用的发现书源，请到「我的 → 书源管理」导入或启用带发现页的书源".to_string();
            self.flash = true;
            return;
        }
        let cur = list.iter().copied().find(|&i| {
            self.sources.get(i).and_then(|v| v.get("bookSourceUrl")).and_then(|u| u.as_str()) == Some(self.explore_source_url.as_str())
        });
        match cur {
            Some(idx) => {
                if self.explore_kinds.is_empty() && self.explore_books.is_empty() {
                    self.open_explore_source(idx);
                } else if self.explore_books.is_empty() && !self.explore_kind_url.trim().is_empty() {
                    // 上次分类加载失败或为空：重新进入发现页时重试当前分类
                    let url = self.explore_kind_url.clone();
                    let title = self.explore_kind_title.clone();
                    self.load_explore_books(&url, &title, 1);
                }
            }
            None => { self.open_explore_source(list[0]); }
        }
    }

    pub(super) fn open_explore_source(&mut self, idx: usize) {
        let v = match self.sources.get(idx) { Some(v) => v.clone(), None => return };
        let source: BookSource = match serde_json::from_value(v.clone()) { Ok(s) => s, Err(e) => { self.message = format!("书源格式错误: {}", e); self.flash = true; return; } };
        self.explore_source_url = source.book_source_url.clone();
        self.explore_source_name = source.book_source_name.clone();
        if self.config.discover_source_url != self.explore_source_url {
            self.config.discover_source_url = self.explore_source_url.clone();
            self.store.save_config_now(&self.config);
        }
        self.explore_kinds.clear();
        self.explore_books.clear();
        self.explore_kind_title.clear();
        self.explore_kind_url.clear();
        self.explore_kind_page = 0;
        self.explore_book_page = 0;
        self.explore_page = 1;
        self.explore_view = ExploreView::Books;
        self.discover_source_picker = false;
        self.discover_kind_picker = false;
        self.discover_src_page = 0;
        self.discover_cat_page = 0;
        self.explore_covers.clear();
        self.explore_cover_tried.clear();
        self.explore_cover_inflight = None;
        self.screen = Screen::Discover;
        self.message = "正在加载发现分类...".to_string();
        self.flash = true;
        let started = self.send_job(PendingJob::ExploreKinds, WorkerRequest::ExploreKinds { source: v }, Duration::from_secs(30));
        self.discover_need_load = !started;
    }

    pub(super) fn load_explore_books(&mut self, url_rule: &str, title: &str, page: i32) {
        let source = match self.source_from_json(&self.explore_source_url) { Some(s) => s, None => { self.message = "找不到书源".to_string(); self.flash = true; return; } };
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        self.message = "正在加载书籍...".to_string();
        self.flash = true;
        let req = WorkerRequest::Explore {
            source: self.source_value(&source),
            url_rule: url_rule.to_string(),
            page,
        };
        self.send_job(PendingJob::ExploreBooks { url_rule: url_rule.to_string(), title: title.to_string(), page }, req, Duration::from_secs(35));
    }

    pub(super) fn request_save_online_book(&mut self, source_url: &str, sb: &OnlineSearchBook, open_after: bool) {
        let source = match self.source_from_json(source_url) { Some(s) => s, None => { self.message = "找不到书源".to_string(); self.flash = true; return; } };
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let book_url = absolute_url(&source.book_source_url, &sb.book_url);
        self.message = "正在加载书籍信息与目录...".to_string();
        self.flash = true;
        let req = WorkerRequest::BookBundle { source: self.source_value(&source), book_url: book_url.clone() };
        self.send_job(
            PendingJob::BookBundle { purpose: BundlePurpose::SaveOnline { source_url: source_url.to_string(), sb: sb.clone(), open_after }, book_url, origin: self.screen },
            req,
            Duration::from_secs(45),
        );
    }

    pub(super) fn finish_save_online(&mut self, source_url: &str, sb: &OnlineSearchBook, open_after: bool, info: BookInfo, toc_url: String, toc: Vec<BookChapterLite>) {
        let source = match self.source_from_json(source_url) { Some(s) => s, None => { self.message = "找不到书源".to_string(); self.flash = true; return; } };
        let source_reverse_proxy = self.source_reverse_proxy(source_url);
        let book_url = absolute_url(&source.book_source_url, &sb.book_url);
        let title = if !info.name.trim().is_empty() { info.name.clone() } else { sb.name.clone() };
        let author = if !info.author.trim().is_empty() { info.author.clone() } else { sb.author.clone() };
        let id = Self::fnv_id(&format!("online|{}|{}", source.book_source_url, book_url));
        let chapters: Vec<Chapter> = Self::chapters_from_toc(toc);
        if let Err(e) = self.store.save_chapters(&id, &chapters) { self.message = format!("保存失败: {}", e); self.flash = true; return; }
        let intro = info.intro.clone().or_else(|| sb.intro.clone()).unwrap_or_default();
        let latest = info.latest_chapter_title.clone().or_else(|| sb.last_chapter.clone()).unwrap_or_default();
        let now = now_ts();
        let mut books = self.store.load_library();
        let book = if let Some(existing) = books.iter_mut().find(|b| b.id == id) {
            existing.title = title.clone(); existing.author = author.clone(); existing.format = "online".to_string();
            existing.chapter_count = chapters.len(); existing.last_read = now;
            existing.is_online = true; existing.book_url = book_url.clone(); existing.toc_url = toc_url.clone();
            existing.source_url = source.book_source_url.clone(); existing.intro = intro.clone();
            existing.cover_url = info.cover_url.clone().unwrap_or_default();
            existing.latest_chapter = latest.clone();
            existing.id.clone()
        } else {
            let b = Book { id: id.clone(), title: title.clone(), author: author.clone(), format: "online".to_string(), source_path: String::new(), chapter_count: chapters.len(), added_at: now, last_read: now, progress: ReadingProgress::default(), bookmarks: Vec::new(), is_online: true, book_url: book_url.clone(), toc_url: toc_url.clone(), source_url: source.book_source_url.clone(), intro: intro.clone(), cover_url: info.cover_url.clone().unwrap_or_default(), latest_chapter: latest.clone(), favorite: false, collection: String::new(), category: String::new(), category_manual: true, re_segment: false, read_simulating: false, sim_start_date: String::new(), sim_start_chapter: None, sim_daily_chapters: 2, charset: String::new() };
            books.push(b.clone()); b.id
        };
        self.store.save_library(&books);
        self.books = books;
        if let Some(d) = self.detail.as_mut() {
            if d.source_url == source.book_source_url && absolute_url(&source.book_source_url, &d.book_url) == book_url {
                d.book_id = Some(book.clone());
                if let Some(c) = info.cover_url.clone().filter(|s| !s.trim().is_empty()) { d.cover_url = c; }
                d.toc_url = toc_url.clone();
                d.intro = intro.clone();
                d.latest = latest.clone();
            }
        }
        // 在线书封面走独立后台线程下载，不阻塞当前加书/打开书籍流程
        if let Some(cu) = info.cover_url.as_deref() {
            crate::web::download_cover_in_background(self.store.root.clone(), id.clone(), cu.to_string(), source.book_source_url.clone(), source_reverse_proxy);
        }
        self.message.clear();
        if open_after {
            if let Some(d) = self.detail.as_mut() { d.book_id = Some(book.clone()); }
            self.open_book(&book);
        } else {
            self.message = "已加入书架".to_string();
            self.flash = true;
        }
    }

    pub(super) fn enabled_source_values(&self) -> Vec<serde_json::Value> {
        self.sources.iter().filter(|v| {
            let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
            if !enabled { return false; }
            let st = v.get("bookSourceType").and_then(|x| x.as_i64()).unwrap_or(0);
            if st != 0 { return false; }
            v.get("searchUrl").and_then(|x| x.as_str()).map(|u| !u.trim().is_empty()).unwrap_or(false)
        }).cloned().collect()
    }

    pub(super) fn start_search_all(&mut self, key: String, switch: Option<SwitchSearchCtx>) {
        let key = key.trim().to_string();
        if key.is_empty() {
            if switch.is_none() { self.message = "请输入搜索关键词".to_string(); self.flash = true; }
            return;
        }
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let sources = self.enabled_source_values();
        self.message = if switch.is_some() { "正在搜索可换书源...".to_string() } else { "正在搜索...".to_string() };
        self.flash = true;
        let req = WorkerRequest::SearchAll { sources, key: key.clone(), threads: self.config.search_threads.clamp(1, 16) };
        let origin = self.screen;
        self.send_job(PendingJob::SearchAll { key, switch, origin }, req, Duration::from_secs(75));
    }

    pub(super) fn run_search(&mut self) {
        let key = self.ime.keyword();
        if key.is_empty() { self.message = "请输入搜索关键词".to_string(); self.flash = false; return; }
        self.start_search_progress(key);
    }

    pub(super) fn start_search_progress(&mut self, key: String) {
        let key = key.trim().to_string();
        if key.is_empty() { self.message = "请输入搜索关键词".to_string(); self.flash = true; return; }
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let mut sources = self.enabled_source_values();
        if let Some(u) = self.search_scope_url.take() {
            sources.retain(|v| v.get("bookSourceUrl").and_then(|x| x.as_str()) == Some(u.as_str()));
        }
        if sources.is_empty() { self.message = "没有可用书源".to_string(); self.flash = true; return; }
        self.search_source_states = sources.iter().map(|v| SearchSourceState {
            url: v.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            name: v.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            status: 0, count: 0,
        }).collect();
        self.search_total = sources.len();
        self.search_done = 0; self.search_ok = 0; self.search_fail = 0;
        self.search_searching = true; self.search_cancel = false;
        self.search_started = Some(std::time::Instant::now());
        self.search_current = self.search_source_states.first().map(|s| s.name.clone()).unwrap_or_default();
        self.search_hits.clear();
        self.search_keyword = key.clone();
        self.search_page = 0;
        self.search_filter_url = None;
        self.search_src_page = 0;
        self.message.clear();
        if let Some(s0) = self.search_source_states.first_mut() { s0.status = 1; }
        self.search_progress_sig = (0, 0, 0, 0);
        let _ = std::fs::remove_file(self.store.root.join("cache").join("search-progress.json"));
        self.message = "正在搜索...".to_string();
        let req = WorkerRequest::SearchAll { sources, key: key.clone(), threads: self.config.search_threads.clamp(1, 16) };
        let origin = self.screen;
        let started = self.send_job(PendingJob::SearchAll { key, switch: None, origin }, req, Duration::from_secs(45));
        if !started { self.search_searching = false; }
        self.flash = true;
    }

    pub(super) fn send_search_one(&mut self, key: String, sources: Vec<serde_json::Value>, idx: usize, ok: usize, fail: usize, hits: Vec<SearchHit>) {
        if idx >= sources.len() {
            self.finish_search_progress(key, ok, fail, hits);
            return;
        }
        let source = sources[idx].clone();
        let req = WorkerRequest::Search { source, key: key.clone(), page: 1 };
        let started = self.send_job(PendingJob::SearchOne { key: key.clone(), sources, idx, ok, fail, hits }, req, Duration::from_secs(25));
        if !started {
            self.search_searching = false;
        }
    }

    /// 立即打断当前搜索：杀掉后台任务并立刻结束搜索态
    pub(super) fn cancel_search_now(&mut self) {
        if matches!(self.pending, Some(PendingJob::SearchOne { .. }) | Some(PendingJob::SearchAll { switch: None, .. })) {
            if let Some(c) = self.client.as_mut() { c.cancel_async(); }
            self.pending = None;
        }
        self.search_cancel = true;
        self.search_searching = false;
        self.search_current.clear();
        self.message = "已取消搜索".to_string();
        self.flash = true;
    }

    pub(super) fn finish_search_one(&mut self, key: String, sources: Vec<serde_json::Value>, idx: usize, mut ok: usize, mut fail: usize, mut hits: Vec<SearchHit>, res: Result<serde_json::Value, String>) {
        if self.search_cancel || !self.search_searching || key != self.search_keyword {
            self.search_cancel = false;
            return;
        }
        let source = &sources[idx];
        let surl = source.get("bookSourceUrl").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let sname = source.get("bookSourceName").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let mut got = 0usize;
        let mut success = false;
        match res {
            Ok(v) => {
                let arr = v.as_array().cloned().unwrap_or_default();
                for item in arr {
                    if let Ok(mut book) = serde_json::from_value::<OnlineSearchBook>(item) {
                        if book.name.trim().is_empty() { continue; }
                        book.book_url = absolute_url(&surl, &book.book_url);
                        hits.push(SearchHit { source_url: surl.clone(), source_name: sname.clone(), book });
                        got += 1;
                    }
                }
                ok += 1;
                success = true;
            }
            Err(_) => { fail += 1; }
        }
        if let Some(st) = self.search_source_states.get_mut(idx) {
            st.status = if success { 2 } else { 3 };
            st.count = got;
        }
        self.search_done = idx + 1;
        self.search_ok = ok;
        self.search_fail = fail;
        let cancel = self.search_cancel;
        if cancel || idx + 1 >= sources.len() {
            self.finish_search_progress(key, ok, fail, hits);
            self.search_cancel = false;
            return;
        }
        let next = idx + 1;
        if let Some(st) = self.search_source_states.get_mut(next) {
            st.status = 1;
            self.search_current = st.name.clone();
        }
        self.flash = true;
        self.send_search_one(key, sources, next, ok, fail, hits);
    }

    pub(super) fn finish_search_progress(&mut self, key: String, ok: usize, fail: usize, mut hits: Vec<SearchHit>) {
        let needle = key.trim().to_lowercase();
        hits.sort_by_key(|h| {
            let n = h.book.name.trim().to_lowercase();
            if n == needle { 0 } else if n.contains(&needle) { 1 } else { 2 }
        });
        let n = hits.len();
        self.search_hits = hits;
        self.search_keyword = key;
        self.search_page = 0;
        self.search_searching = false;
        self.search_current.clear();
        self.search_ok = ok;
        self.search_fail = fail;
        self.search_done = (ok + fail).min(self.search_total);
        eprintln!("search progress finished: key={} hits={} ok={} fail={}", self.search_keyword, n, ok, fail);
        self.message = if n == 0 {
            if fail > 0 && ok == 0 { format!("搜索失败（{} 个书源出错）", fail) } else { "没有搜索到书籍".to_string() }
        } else {
            format!("找到 {} 条结果（{} 源成功，{} 源失败）", n, ok, fail)
        };
        self.flash = true;
    }

    /// 左侧书源列表显示顺序：有结果的源优先（条数多的在前），其次搜索中、等待、
    /// 失败/超时；同组内保持原书源顺序。进度文件仍按原始索引更新 search_source_states。
    pub fn sorted_search_source_states(&self) -> Vec<SearchSourceState> {
        let mut indexed: Vec<(usize, SearchSourceState)> = self.search_source_states.iter().cloned().enumerate().collect();
        indexed.sort_by_key(|(idx, st)| {
            let group = if st.count > 0 {
                0
            } else if st.status == 1 {
                1
            } else if st.status == 0 {
                2
            } else {
                3
            };
            let count_key = if st.count > 0 { -(st.count as i64) } else { 0 };
            (group, count_key, *idx)
        });
        indexed.into_iter().map(|(_, st)| st).collect()
    }

    /// 搜索页批量任务进行中（用于主循环缩短 poll 超时、定时读进度文件）。
    pub fn search_progress_active(&self) -> bool {
        self.search_searching && matches!(self.pending, Some(PendingJob::SearchAll { switch: None, .. }))
    }

    /// 主循环每轮调用：读取引擎写入的 `cache/search-progress.json`，增量更新搜索结果。
    pub fn tick_search_progress(&mut self) {
        if !self.search_progress_active() { return; }
        let path = self.store.root.join("cache").join("search-progress.json");
        let Ok(text) = std::fs::read_to_string(&path) else { return; };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return; };
        if v.get("key").and_then(|x| x.as_str()) != Some(self.search_keyword.as_str()) { return; }
        let done = v.get("done").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let ok = v.get("ok").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let fail = v.get("fail").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let hits_len = v.get("hits").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let sig = (done, ok, fail, hits_len);
        if sig == self.search_progress_sig { return; }
        self.search_progress_sig = sig;
        self.search_done = done.min(self.search_total);
        self.search_ok = ok;
        self.search_fail = fail;
        if let Some(arr) = v.get("sources").and_then(|x| x.as_array()) {
            let mut current = String::new();
            for (i, s) in arr.iter().enumerate() {
                if let Some(st) = self.search_source_states.get_mut(i) {
                    st.status = s.get("status").and_then(|x| x.as_u64()).unwrap_or(0) as u8;
                    st.count = s.get("count").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                    if st.status == 1 && current.is_empty() { current = st.name.clone(); }
                }
            }
            if !current.is_empty() { self.search_current = current; }
        }
        if let Some(arr) = v.get("hits").and_then(|x| x.as_array()) {
            let mut hits = Vec::with_capacity(arr.len());
            for item in arr {
                let source_url = item.get("source_url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let source_name = item.get("source_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let book_val = item.get("book").cloned().unwrap_or(serde_json::Value::Null);
                if let Ok(mut book) = serde_json::from_value::<OnlineSearchBook>(book_val) {
                    if book.name.trim().is_empty() { continue; }
                    book.book_url = absolute_url(&source_url, &book.book_url);
                    hits.push(SearchHit { source_url, source_name, book });
                }
            }
            self.search_hits = hits;
        }
        self.flash = true;
    }

    pub(super) fn parse_search_hits(v: &serde_json::Value) -> (Vec<SearchHit>, usize, usize) {
        let mut hits: Vec<SearchHit> = Vec::new();
        if let Some(arr) = v.get("hits").and_then(|x| x.as_array()) {
            for item in arr {
                let source_url = item.get("source_url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let source_name = item.get("source_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let book_val = item.get("book").cloned().unwrap_or(serde_json::Value::Null);
                if let Ok(mut book) = serde_json::from_value::<OnlineSearchBook>(book_val) {
                    if book.name.trim().is_empty() { continue; }
                    book.book_url = absolute_url(&source_url, &book.book_url);
                    hits.push(SearchHit { source_url, source_name, book });
                }
            }
        }
        let ok = v.get("ok").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let fail = v.get("fail").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        (hits, ok, fail)
    }

    pub(super) fn finish_search_all(&mut self, key: &str, switch: Option<SwitchSearchCtx>, origin: Screen, res: Result<serde_json::Value, String>) {
        let on_origin = self.screen == origin;
        match switch {
            None => {
                let (mut hits, ok, fail, unfinished, err_msg) = match res {
                    Ok(v) => {
                        let unfinished = v.get("unfinished").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                        let (h, o, f) = Self::parse_search_hits(&v);
                        (h, o, f, unfinished, None)
                    }
                    Err(e) => (Vec::new(), 0usize, 1usize, 0usize, Some(e)),
                };
                let needle = key.trim().to_lowercase();
                hits.sort_by_key(|h| {
                    let n = h.book.name.trim().to_lowercase();
                    if n == needle { 0 } else if n.contains(&needle) { 1 } else { 2 }
                });
                let n = hits.len();
                self.search_hits = hits;
                self.search_keyword = key.to_string();
                self.search_page = 0;
                self.search_done = ok + fail + unfinished;
                self.search_ok = ok;
                self.search_fail = fail;
                self.search_current.clear();
                for st in self.search_source_states.iter_mut() {
                    if st.status < 2 { st.status = 4; }
                }
                if on_origin {
                    self.screen = Screen::Search;
                    self.search_searching = false;
                    self.message = if let Some(e) = err_msg {
                        format!("搜索失败: {}", e)
                    } else if n == 0 {
                        if fail > 0 && ok == 0 { format!("搜索失败（{} 个书源出错）", fail) } else { "没有搜索到书籍".to_string() }
                    } else {
                        let extra = if unfinished > 0 { format!("，{} 源超时未完成", unfinished) } else { String::new() };
                        format!("找到 {} 条结果（{} 源成功，{} 源失败{}）", n, ok, fail, extra)
                    };
                    self.flash = true;
                } else if let Some(e) = err_msg {
                    eprintln!("background search finished after leaving page: {}", e);
                }
            }
            Some(ctx) => {
                if !on_origin { return; }
                let (mut hits, fail, err_msg) = match res {
                    Ok(v) => { let (h, _o, f) = Self::parse_search_hits(&v); (h, f, None) }
                    Err(e) => (Vec::new(), 1usize, Some(e)),
                };
                hits.retain(|h| !(h.source_url == ctx.cur_source && h.book.book_url == ctx.cur_book) && h.source_url != ctx.cur_source);
                let author_key = ctx.author.trim().to_lowercase();
                hits.sort_by_key(|h| if !author_key.is_empty() && h.book.author.trim().to_lowercase() == author_key { 0 } else { 1 });
                let n = hits.len();
                if let Some(d) = self.detail.as_mut() {
                    d.switch_hits = hits;
                    d.switch_page = 0;
                    d.switching = true;
                }
                self.message = if let Some(e) = err_msg {
                    format!("换源搜索失败: {}", e)
                } else if n == 0 {
                    if fail > 0 { "没有找到可换的书源（部分书源搜索失败）".to_string() } else { "没有找到可换的书源".to_string() }
                } else {
                    format!("找到 {} 个可换书源，点击切换", n)
                };
                self.flash = true;
            }
        }
    }

    /// 在线目录转章节：书源标记的卷项（is_volume）作为一级标题，其后的章节缩进一级；
    /// 没有卷项的普通目录保持平铺。
    pub(super) fn chapters_from_toc(toc: Vec<BookChapterLite>) -> Vec<Chapter> {
        let has_volume = toc.iter().any(|c| c.is_volume);
        let mut in_volume = false;
        toc.into_iter().map(|c| {
            let level = if c.is_volume { in_volume = true; 0 } else if has_volume && in_volume { 1 } else { 0 };
            Chapter { title: c.title, text: String::new(), url: c.url, level }
        }).collect()
    }

    fn detail_toc_from_store(&self, book: &Book) -> Vec<BookChapterLite> {
        let chs = if book.is_online {
            self.store.load_chapters(&book.id).unwrap_or_default()
        } else {
            self.store.load_chapters_lazy(&book.id).unwrap_or_default()
        };
        chs.into_iter().map(|c| BookChapterLite { title: c.title, url: c.url, is_volume: false }).collect()
    }

    pub(super) fn open_detail_from_hit(&mut self, hit: &SearchHit, back: Screen) {
        let existing = self.books.iter().find(|b| b.is_online && b.source_url == hit.source_url && b.book_url == hit.book.book_url).map(|b| b.id.clone());
        let toc = existing.as_deref().and_then(|id| self.books.iter().find(|b| b.id == id)).map(|b| self.detail_toc_from_store(b)).unwrap_or_default();
        let toc_loaded = !toc.is_empty();
        self.detail = Some(BookDetailState {
            source_url: hit.source_url.clone(),
            source_name: hit.source_name.clone(),
            book_url: hit.book.book_url.clone(),
            toc_url: hit.book.book_url.clone(),
            title: hit.book.name.clone(),
            author: hit.book.author.clone(),
            intro: hit.book.intro.clone().unwrap_or_default(),
            latest: hit.book.last_chapter.clone().unwrap_or_default(),
            cover_url: hit.book.cover_url.clone().unwrap_or_default(),
            book_id: existing,
            toc,
            toc_loaded,
            toc_loading: false,
            toc_error: String::new(),
            chapter_page: 0,
            chapter_desc: false,
            switching: false,
            switch_hits: Vec::new(),
            switch_page: 0,
            back,
        });
        self.screen = Screen::BookDetail;
        self.message.clear();
        self.flash = false;
        if !toc_loaded { self.request_detail_toc(); }
    }

    pub(super) fn open_detail_for_book(&mut self, book_id: &str, back: Screen) {
        let book = match self.books.iter().find(|b| b.id == book_id) { Some(b) => b.clone(), None => return };
        let source_name = self.sources.iter().find(|s| s.get("bookSourceUrl").and_then(|v| v.as_str()) == Some(book.source_url.as_str()))
            .and_then(|s| s.get("bookSourceName")).and_then(|v| v.as_str()).unwrap_or("未知书源").to_string();
        let toc = self.detail_toc_from_store(&book);
        let latest = if book.latest_chapter.trim().is_empty() { toc.last().map(|c| c.title.clone()).unwrap_or_default() } else { book.latest_chapter.clone() };
        let toc_loaded = !toc.is_empty() || !book.is_online;
        let need_load = book.is_online && toc.is_empty();
        self.detail = Some(BookDetailState {
            source_url: book.source_url.clone(), source_name,
            book_url: book.book_url.clone(), toc_url: book.toc_url.clone(),
            title: book.title.clone(), author: book.author.clone(), intro: book.intro.clone(), latest,
            cover_url: book.cover_url.clone(),
            book_id: Some(book.id.clone()), toc, toc_loaded, toc_loading: false, toc_error: String::new(),
            chapter_page: 0, chapter_desc: false, switching: false, switch_hits: Vec::new(), switch_page: 0, back,
        });
        self.screen = Screen::BookDetail;
        self.message.clear();
        self.flash = false;
        if need_load { self.request_detail_toc(); }
    }

    /// 详情页从书源拉取简介与完整目录（方案 A 加载态）
    pub(super) fn request_detail_toc(&mut self) {
        let Some(d) = self.detail.clone() else { return };
        if d.source_url.trim().is_empty() { return; }
        let source = match self.source_from_json(&d.source_url) {
            Some(s) => s,
            None => {
                if let Some(dd) = self.detail.as_mut() { dd.toc_loading = false; dd.toc_error = "找不到对应书源".to_string(); }
                self.flash = true;
                return;
            }
        };
        if self.pending.is_some() {
            if let Some(dd) = self.detail.as_mut() { dd.toc_loading = false; dd.toc_error = "正在处理其他任务，请稍后重试".to_string(); }
            self.flash = true;
            return;
        }
        let book_url = absolute_url(&source.book_source_url, &d.book_url);
        let key = format!("{}|{}", d.source_url, absolute_url(&d.source_url, &d.book_url));
        if let Some(dd) = self.detail.as_mut() { dd.toc_loading = true; dd.toc_error.clear(); }
        let req = WorkerRequest::BookBundle { source: self.source_value(&source), book_url: book_url.clone() };
        let started = self.send_job(
            PendingJob::BookBundle { purpose: BundlePurpose::DetailLoad { key }, book_url, origin: Screen::BookDetail },
            req,
            Duration::from_secs(45),
        );
        if !started {
            if let Some(dd) = self.detail.as_mut() {
                dd.toc_loading = false;
                if dd.toc_error.is_empty() { dd.toc_error = "无法启动后台任务".to_string(); }
            }
            self.flash = true;
        }
    }

    /// 详情页「开始阅读」：已在书架直接打开；未入架则先保存再打开；目录未就绪时触发/等待加载
    pub(super) fn read_from_detail(&mut self) {
        let Some(d) = self.detail.clone() else { return };
        if let Some(id) = d.book_id.clone() {
            self.open_book(&id);
            return;
        }
        if d.toc_loading {
            self.message = "目录加载中，请稍候".to_string();
            self.flash = true;
            return;
        }
        if !d.toc_loaded || d.toc.is_empty() {
            self.request_detail_toc();
            return;
        }
        self.save_detail_book(true);
    }

    /// 详情页点击章节：已入架直接跳章，未入架先保存再跳到该章
    pub(super) fn open_detail_chapter(&mut self, chapter: usize) {
        let Some(d) = self.detail.clone() else { return };
        let id = match d.book_id.clone() {
            Some(id) => id,
            None => match self.save_detail_book(false) { Some(id) => id, None => return },
        };
        self.open_book_at(&id, chapter);
    }

    /// 详情页「加入书架 / 开始阅读」：目录已加载时直接落盘，避免重复请求书源
    pub(super) fn save_detail_book(&mut self, open_after: bool) -> Option<String> {
        let d = self.detail.clone()?;
        if d.toc.is_empty() { self.message = "目录为空，暂不能加入书架".to_string(); self.flash = true; return None; }
        let cover = if d.cover_url.trim().is_empty() { None } else { Some(d.cover_url.clone()) };
        let sb = OnlineSearchBook {
            name: d.title.clone(), author: d.author.clone(), book_url: d.book_url.clone(), origin: d.source_url.clone(),
            cover_url: cover.clone(), intro: Some(d.intro.clone()), kind: None,
            last_chapter: Some(d.latest.clone()), update_time: None, word_count: None, book_source_urls: None,
        };
        let info = BookInfo {
            name: d.title.clone(), author: d.author.clone(), intro: Some(d.intro.clone()),
            cover_url: cover, latest_chapter_title: Some(d.latest.clone()), toc_url: Some(d.toc_url.clone()),
        };
        self.finish_save_online(&d.source_url, &sb, open_after, info, d.toc_url.clone(), d.toc.clone());
        self.detail.as_ref().and_then(|x| x.book_id.clone())
    }

    pub(super) fn run_switch_search(&mut self) {
        let (title, author, cur_source, cur_book) = match &self.detail { Some(d) => (d.title.clone(), d.author.clone(), d.source_url.clone(), d.book_url.clone()), None => return };
        if title.trim().is_empty() { self.message = "书名为空，无法换源".to_string(); self.flash = false; return; }
        self.start_search_all(title, Some(SwitchSearchCtx { cur_source, cur_book, author }));
    }

    pub(super) fn switch_to_hit(&mut self, hit: &SearchHit) {
        let (book_id, cur_title) = match &self.detail { Some(d) => (d.book_id.clone(), d.title.clone()), None => return };
        let source = match self.source_from_json(&hit.source_url) { Some(s) => s, None => { self.message = "找不到书源".to_string(); self.flash = true; return; } };
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let book_url = absolute_url(&source.book_source_url, &hit.book.book_url);
        self.message = "正在切换书源...".to_string();
        self.flash = true;
        let req = WorkerRequest::BookBundle { source: self.source_value(&source), book_url: book_url.clone() };
        self.send_job(
            PendingJob::BookBundle { purpose: BundlePurpose::Switch { hit: hit.clone(), book_id, cur_title }, book_url, origin: self.screen },
            req,
            Duration::from_secs(45),
        );
    }

    pub(super) fn finish_switch_source(&mut self, hit: &SearchHit, book_id: Option<String>, cur_title: String, info: BookInfo, toc_url: String, toc: Vec<BookChapterLite>) {
        let source = match self.source_from_json(&hit.source_url) { Some(s) => s, None => { self.message = "找不到书源".to_string(); self.flash = true; return; } };
        let book_url = absolute_url(&source.book_source_url, &hit.book.book_url);
        let title = if !info.name.trim().is_empty() { info.name.clone() } else { cur_title };
        let author = if !info.author.trim().is_empty() { info.author.clone() } else { hit.book.author.clone() };
        let intro = info.intro.clone().or_else(|| hit.book.intro.clone()).unwrap_or_default();
        let latest = info.latest_chapter_title.clone().or_else(|| hit.book.last_chapter.clone()).unwrap_or_default();
        if let Some(id) = book_id {
            let old_titles: Vec<String> = if let Some(r) = &self.reader {
                if r.book_id == id { r.chapters.iter().map(|c| c.title.clone()).collect() } else { self.store.load_chapters(&id).map(|v| v.iter().map(|c| c.title.clone()).collect()).unwrap_or_default() }
            } else { self.store.load_chapters(&id).map(|v| v.iter().map(|c| c.title.clone()).collect()).unwrap_or_default() };
            let old_progress = self.books.iter().find(|b| b.id == id).map(|b| b.progress.clone()).unwrap_or_default();
            let new_chapters: Vec<Chapter> = Self::chapters_from_toc(toc);
            let old_title = old_titles.get(old_progress.chapter).cloned().unwrap_or_default();
            let new_idx = new_chapters.iter().position(|c| !old_title.is_empty() && c.title == old_title)
                .unwrap_or_else(|| old_progress.chapter.min(new_chapters.len().saturating_sub(1)));
            if let Err(e) = self.store.save_chapters(&id, &new_chapters) { self.message = format!("保存失败: {}", e); self.flash = false; return; }
            let mut books = self.store.load_library();
            if let Some(b) = books.iter_mut().find(|b| b.id == id) {
                b.title = title.clone(); b.author = author.clone();
                b.chapter_count = new_chapters.len(); b.last_read = now_ts();
                b.is_online = true; b.book_url = book_url.clone(); b.toc_url = toc_url.clone();
                b.source_url = source.book_source_url.clone(); b.intro = intro.clone(); b.latest_chapter = latest.clone();
                b.progress = ReadingProgress { chapter: new_idx, char_offset: 0, percent: if new_chapters.is_empty() { 0 } else { ((new_idx as f32 / new_chapters.len() as f32) * 100.0).floor().clamp(0.0, 99.0) as u8 } };
            }
            self.store.save_library(&books);
            self.books = books;
            self.detail = None;
            self.message = "已切换书源".to_string();
            self.open_book(&id);
        } else {
            if let Some(d) = self.detail.as_mut() {
                d.source_url = source.book_source_url.clone(); d.source_name = source.book_source_name.clone();
                d.book_url = book_url; d.toc_url = toc_url; d.title = title; d.author = author; d.intro = intro; d.latest = latest;
                d.cover_url = info.cover_url.clone().unwrap_or_default();
                d.toc = toc; d.toc_loaded = true; d.toc_loading = false; d.toc_error.clear();
                d.chapter_page = 0; d.chapter_desc = false;
                d.switching = false; d.switch_hits.clear(); d.switch_page = 0;
            }
            self.message = "已切换书源".to_string();
            self.screen = Screen::BookDetail;
            self.flash = true;
        }
    }

    pub(super) fn open_cache_screen(&mut self) {
        let (book_id, total) = match &self.reader { Some(r) => (r.book_id.clone(), r.chapters.len()), None => return };
        let book = match self.books.iter().find(|b| b.id == book_id) { Some(b) => b.clone(), None => return };
        if !book.is_online { self.message = "本地书籍无需缓存".to_string(); self.flash = true; return; }
        if total == 0 { self.message = "目录为空，无法缓存".to_string(); self.flash = true; return; }
        if let Some(r) = self.reader.as_mut() { r.menu = false; }
        self.layout_panel = false;
        self.bright_toolbar = false;
        self.cache_start = 0;
        self.cache_end = total - 1;
        self.message.clear();
        self.screen = Screen::Cache;
        self.flash = true;
    }

    pub(super) fn current_book_url(&self) -> Option<String> {
        let id = self.reader.as_ref()?.book_id.as_str();
        self.books.iter().find(|b| b.id == id).map(|b| b.book_url.clone())
    }

    pub(super) fn cache_running(&self) -> bool { self.cache.is_some() }

    /// 开始一轮离线缓存：retry_failed=true 只重排上一轮失败章节（对齐 legado StartIndexes）。
    pub(super) fn start_cache(&mut self, retry_failed: bool) {
        let (book_id, total) = match &self.reader { Some(r) => (r.book_id.clone(), r.chapters.len()), None => { self.message = "未打开书籍".to_string(); self.flash = true; return; } };
        if self.cache.is_some() { self.message = "正在缓存中，请先终止下载".to_string(); self.flash = true; return; }
        if self.client.is_none() { self.message = "网络模块未初始化".to_string(); self.flash = true; return; }
        let book = match self.books.iter().find(|b| b.id == book_id) { Some(b) => b.clone(), None => return };
        if !book.is_online { self.message = "本地书籍无需缓存".to_string(); self.flash = true; return; }
        let source = match self.source_from_json(&book.source_url) { Some(s) => s, None => { self.message = "未找到对应书源".to_string(); self.flash = true; return; } };
        if total == 0 { self.message = "目录为空，无法缓存".to_string(); self.flash = true; return; }
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let indices: Vec<usize> = if retry_failed {
            let mut v: Vec<usize> = self.cache_records.get(&book.book_url).map(|r| r.fail_indexes.clone()).unwrap_or_default();
            v.retain(|&i| i < total);
            v.sort_unstable();
            v.dedup();
            if v.is_empty() { self.message = "没有失败章节需要重试".to_string(); self.flash = true; return; }
            v
        } else {
            let s = self.cache_start.min(total - 1);
            let e = self.cache_end.min(total - 1);
            if s > e { self.message = "章节范围无效".to_string(); self.flash = true; return; }
            (s..=e).collect()
        };
        let planned = indices.len();
        let mut success = 0usize;
        let mut queue: Vec<usize> = Vec::new();
        if let Some(r) = self.reader.as_ref() {
            for &i in &indices {
                let cached = r.chapters.get(i).map(|c| !c.text.trim().is_empty()).unwrap_or(false);
                if cached { success += 1; } else { queue.push(i); }
            }
        }
        let interval_ms = self.config.cache_interval_ms;
        let now = now_ts();
        self.cache = Some(CacheState {
            source, book_id, book_url: book.book_url.clone(), book_title: book.title.clone(), total,
            queue, planned, success, fail: 0, fail_indexes: Vec::new(), retrying: 0, retrying_indexes: Vec::new(),
            attempts: HashMap::new(), last_error: String::new(), current: None, interval_ms,
            next_at: std::time::Instant::now(), stopping: false, update_time: now, last_save: std::time::Instant::now(),
        });
        self.cache_sync_record(true);
        if self.cache.as_ref().map(|c| c.queue.is_empty()).unwrap_or(false) {
            self.finish_cache(false);
            return;
        }
        self.message = if retry_failed {
            format!("开始重试 {} 章失败章节", planned)
        } else {
            format!("开始缓存 {} 章（已缓存 {} 章）", planned, success)
        };
        self.flash = true;
        self.drive_cache();
    }

    /// 推进缓存队列：间隔到期且 worker 空闲时发出下一章请求；终止/队列空时收尾。
    pub fn drive_cache(&mut self) {
        let (stopping, has_current, empty_queue) = match self.cache.as_ref() {
            Some(c) => (c.stopping, c.current.is_some(), c.queue.is_empty()),
            None => return,
        };
        if stopping {
            if !has_current && self.pending.is_none() { self.finish_cache(true); }
            return;
        }
        if has_current { return; }
        if empty_queue {
            if self.pending.is_none() { self.finish_cache(false); }
            return;
        }
        if self.pending.is_some() { return; }
        let (next_at, book_id) = {
            let c = self.cache.as_ref().unwrap();
            (c.next_at, c.book_id.clone())
        };
        if std::time::Instant::now() < next_at { return; }
        let same_book = self.reader.as_ref().map(|r| r.book_id == book_id).unwrap_or(false);
        if !same_book {
            if let Some(c) = self.cache.as_mut() { c.stopping = true; c.queue.clear(); }
            self.finish_cache(true);
            self.message = "离线缓存已中止（已切换书籍）".to_string();
            return;
        }
        let (idx, ch_title, ch_url) = {
            let c = self.cache.as_ref().unwrap();
            let idx = c.queue[0];
            let (t, u) = self.reader.as_ref().and_then(|r| r.chapters.get(idx)).map(|ch| (ch.title.clone(), ch.url.clone())).unwrap_or((String::new(), String::new()));
            (idx, t, u)
        };
        let (source_val, book_url, book_title) = {
            let c = self.cache.as_ref().unwrap();
            (serde_json::to_value(&c.source).unwrap_or(serde_json::Value::Null), c.book_url.clone(), c.book_title.clone())
        };
        let req = WorkerRequest::Content {
            source: source_val, chapter_url: ch_url, book_url,
            book_name: book_title, chapter_title: ch_title.clone(), chapter_index: idx as i32,
        };
        let started = match self.client.as_mut() {
            Some(client) => client.start_async(req, Duration::from_secs(35)),
            None => Err("网络模块未初始化".to_string()),
        };
        match started {
            Ok(()) => {
                if let Some(c) = self.cache.as_mut() {
                    c.queue.remove(0);
                    c.current = Some(idx);
                }
                self.pending = Some(PendingJob::CacheAll);
            }
            Err(e) => {
                if let Some(c) = self.cache.as_mut() { c.queue.retain(|&x| x != idx); }
                self.cache_apply_failure(idx, &ch_title, &e);
                if let Some(c) = self.cache.as_mut() {
                    c.next_at = std::time::Instant::now() + Duration::from_millis(c.interval_ms.max(300));
                }
                let done = self.cache.as_ref().map(|c| c.queue.is_empty()).unwrap_or(false);
                if done { self.finish_cache(false); }
            }
        }
    }

    /// 主循环轮询唤醒：缓存等待间隔时按 next_at 唤醒，避免整段阻塞或空转。
    pub fn next_cache_wake_ms(&self) -> Option<i32> {
        let c = self.cache.as_ref()?;
        if c.stopping || c.queue.is_empty() {
            if self.pending.is_none() && c.current.is_none() { return Some(30); }
            return None;
        }
        if c.current.is_some() || self.pending.is_some() { return None; }
        let now = std::time::Instant::now();
        if c.next_at <= now { return Some(20); }
        let ms = c.next_at.duration_since(now).as_millis().min(1000) as i32;
        Some(ms.max(10))
    }

    pub(super) fn cache_save_chapters_for(&mut self, book_id: &str) {
        if let Some(r) = self.reader.as_ref() {
            if r.book_id == book_id {
                if let Err(e) = self.store.save_chapters(&r.book_id, &r.chapters) {
                    eprintln!("cache save chapters failed: {}", e);
                }
            }
        }
    }

    pub(super) fn cache_apply_success(&mut self, idx: usize, text: String) {
        let book_id = match self.cache.as_ref() { Some(c) => c.book_id.clone(), None => return };
        if let Some(r) = self.reader.as_mut() {
            if r.book_id == book_id && idx < r.chapters.len() { r.chapters[idx].text = text; }
        }
        let mut save_due = false;
        if let Some(c) = self.cache.as_mut() {
            c.success += 1;
            c.retrying_indexes.retain(|&x| x != idx);
            c.retrying = c.retrying_indexes.len();
            c.fail_indexes.retain(|&x| x != idx);
            c.fail = c.fail_indexes.len();
            c.update_time = now_ts();
            c.next_at = std::time::Instant::now() + Duration::from_millis(c.interval_ms);
            save_due = c.success % 5 == 0;
        }
        if save_due { self.cache_save_chapters_for(&book_id); }
        self.cache_sync_record(false);
        if self.screen == Screen::Cache { self.flash = true; }
    }

    /// 单章失败：前 3 次重排回队尾并计入「重试中」；重试用尽计入失败章节。
    pub(super) fn cache_apply_failure(&mut self, idx: usize, title: &str, err: &str) {
        if let Some(c) = self.cache.as_mut() {
            let reason = format!("{}：{}", truncate(title, 12), truncate(err, 50));
            c.last_error = truncate(&reason, 120);
            c.update_time = now_ts();
            c.next_at = std::time::Instant::now() + Duration::from_millis(c.interval_ms);
            if c.stopping {
                c.retrying_indexes.retain(|&x| x != idx);
                c.retrying = c.retrying_indexes.len();
            } else {
                let n = { let a = c.attempts.entry(idx).or_insert(0); *a = a.saturating_add(1); *a };
                if n < 3 {
                    if !c.queue.contains(&idx) { c.queue.push(idx); }
                    if !c.retrying_indexes.contains(&idx) { c.retrying_indexes.push(idx); }
                    c.retrying = c.retrying_indexes.len();
                } else {
                    c.retrying_indexes.retain(|&x| x != idx);
                    if !c.fail_indexes.contains(&idx) { c.fail_indexes.push(idx); }
                    c.retrying = c.retrying_indexes.len();
                    c.fail = c.fail_indexes.len();
                }
            }
        }
        self.cache_sync_record(false);
        if self.screen == Screen::Cache { self.flash = true; }
    }

    /// 内存记录立即更新，落盘按 3s 节流（对齐 CacheStats.report）。
    pub(super) fn cache_sync_record(&mut self, force: bool) {
        let (rec, due) = match self.cache.as_ref() {
            Some(c) => {
                let planned = if c.total > 0 { c.planned.min(c.total) } else { c.planned };
                let rec = CacheRecord {
                    book_url: c.book_url.clone(), book_name: c.book_title.clone(), planned,
                    success: c.success, fail: c.fail, fail_indexes: c.fail_indexes.clone(),
                    retrying: if c.stopping { 0 } else { c.retrying },
                    last_error: c.last_error.clone(), update_time: c.update_time,
                };
                (rec, force || c.last_save.elapsed() >= Duration::from_secs(3))
            }
            None => return,
        };
        self.cache_records.insert(rec.book_url.clone(), rec.clone());
        if due {
            self.store.save_cache_record(&rec);
            if let Some(c) = self.cache.as_mut() { c.last_save = std::time::Instant::now(); }
        }
    }

    pub(super) fn cache_on_result(&mut self, res: Result<serde_json::Value, String>) {
        let idx = match self.cache.as_mut().and_then(|c| c.current.take()) { Some(i) => i, None => return };
        let (book_id, stopping) = match self.cache.as_ref() { Some(c) => (c.book_id.clone(), c.stopping), None => return };
        let same_book = self.reader.as_ref().map(|r| r.book_id == book_id).unwrap_or(false);
        if !same_book {
            self.finish_cache(true);
            self.message = "离线缓存已中止（已切换书籍）".to_string();
            if self.screen == Screen::Cache { self.flash = true; }
            return;
        }
        let title = self.reader.as_ref().and_then(|r| r.chapters.get(idx)).map(|ch| ch.title.clone()).unwrap_or_default();
        let mut text_ok: Option<String> = None;
        let mut err_msg: Option<String> = None;
        match res {
            Ok(v) => {
                let raw = v.as_str().map(Self::sanitize_online_text).unwrap_or_default();
                if raw.trim().is_empty() { err_msg = Some("返回空内容".to_string()); } else { text_ok = Some(raw); }
            }
            Err(e) => err_msg = Some(e),
        }
        if let Some(text) = text_ok {
            self.cache_apply_success(idx, text);
        } else if let Some(e) = err_msg {
            if stopping {
                if let Some(c) = self.cache.as_mut() { c.update_time = now_ts(); c.current = None; }
                self.cache_sync_record(true);
            } else {
                self.cache_apply_failure(idx, &title, &e);
            }
        }
        if self.cache.as_ref().map(|c| c.stopping).unwrap_or(false) {
            self.finish_cache(true);
            return;
        }
        let done = self.cache.as_ref().map(|c| c.queue.is_empty() && c.current.is_none()).unwrap_or(false);
        if done { self.finish_cache(false); return; }
        if self.screen == Screen::Cache { self.flash = true; }
        self.drive_cache();
    }

    /// 一轮缓存收尾：保存章节、强制落盘进度记录、更新提示。
    pub(super) fn finish_cache(&mut self, stopped: bool) {
        let c = match self.cache.take() { Some(c) => c, None => return };
        let same_book = self.reader.as_ref().map(|r| r.book_id == c.book_id).unwrap_or(false);
        if same_book && c.success > 0 { self.cache_save_chapters_for(&c.book_id); }
        let planned = if c.total > 0 { c.planned.min(c.total) } else { c.planned };
        let rec = CacheRecord {
            book_url: c.book_url.clone(), book_name: c.book_title.clone(), planned,
            success: c.success, fail: c.fail, fail_indexes: c.fail_indexes.clone(),
            retrying: if stopped { 0 } else { c.retrying },
            last_error: c.last_error.clone(), update_time: now_ts(),
        };
        self.cache_records.insert(rec.book_url.clone(), rec.clone());
        self.store.save_cache_record(&rec);
        let (s, f, p) = (rec.success, rec.fail, rec.planned);
        self.message = if stopped {
            if f > 0 { format!("已终止缓存：成功 {}/{} 章，失败 {} 章", s, p, f) } else { format!("已终止缓存：成功 {}/{} 章", s, p) }
        } else if f == 0 {
            format!("离线缓存完成：成功 {}/{} 章", s, p)
        } else if s == 0 {
            format!("离线缓存失败：{} 章未成功（{}）", f, truncate(&rec.last_error, 30))
        } else {
            format!("缓存完成：成功 {}/{} 章，失败 {} 章", s, p, f)
        };
        if self.screen == Screen::Cache { self.flash = true; }
    }

    pub(super) fn stop_cache(&mut self) {
        if self.cache.is_none() {
            self.message = "当前没有正在运行的缓存任务".to_string();
            if self.screen == Screen::Cache { self.flash = true; }
            return;
        }
        if let Some(c) = self.cache.as_mut() { c.stopping = true; c.queue.clear(); }
        let idle = self.cache.as_ref().map(|c| c.current.is_none()).unwrap_or(true) && self.pending.is_none();
        if idle {
            self.finish_cache(true);
        } else {
            self.message = "正在终止缓存…".to_string();
            if self.screen == Screen::Cache { self.flash = true; }
        }
    }

    pub(super) fn clear_cache_history(&mut self) {
        let book_url = match self.current_book_url() { Some(u) => u, None => return };
        let running = self.cache.as_ref().map(|c| c.book_url == book_url).unwrap_or(false);
        self.cache_records.remove(&book_url);
        self.store.remove_cache_record(&book_url);
        self.message = if running { "已清空历史记录（当前任务继续运行）".to_string() } else { "已清空本书缓存历史".to_string() };
        if self.screen == Screen::Cache { self.flash = true; }
    }

    /// 界面显示用：优先当前运行态，其次磁盘历史记录。
    pub(super) fn cache_display_record(&self, book_url: &str, book_name: &str) -> (bool, bool, usize, CacheRecord) {
        if let Some(c) = self.cache.as_ref() {
            if c.book_url == book_url {
                let planned = if c.total > 0 { c.planned.min(c.total) } else { c.planned };
                return (true, c.stopping, c.remaining(), CacheRecord {
                    book_url: c.book_url.clone(), book_name: c.book_title.clone(), planned,
                    success: c.success, fail: c.fail, fail_indexes: c.fail_indexes.clone(),
                    retrying: if c.stopping { 0 } else { c.retrying },
                    last_error: c.last_error.clone(), update_time: c.update_time,
                });
            }
        }
        if let Some(r) = self.cache_records.get(book_url) { return (false, false, 0, r.clone()); }
        (false, false, 0, CacheRecord { book_url: book_url.to_string(), book_name: book_name.to_string(), ..Default::default() })
    }

    pub fn on_worker_result(&mut self, res: Result<serde_json::Value, String>) {
        let pending = match self.pending.take() { Some(p) => p, None => return };
        // 任何后台任务返回即收起远程书籍加载弹窗（成功进入下一步 / 失败改走提示）
        self.load_modal = None;
        match pending {
            PendingJob::SearchAll { key, switch, origin } => self.finish_search_all(&key, switch, origin, res),
            PendingJob::SearchOne { key, sources, idx, ok, fail, hits } => self.finish_search_one(key, sources, idx, ok, fail, hits, res),
            PendingJob::ExploreKinds => {
                match res {
                    Ok(v) => {
                        let kinds: Vec<ExploreKind> = serde_json::from_value(v).unwrap_or_default();
                        self.explore_kinds = kinds.into_iter().filter(|k| k.kind_type() == ExploreKindType::Url && k.url.as_deref().map(|u| !u.trim().is_empty()).unwrap_or(false)).collect();
                        if self.explore_kinds.is_empty() {
                            self.explore_books.clear();
                            self.explore_kind_title.clear();
                            self.explore_kind_url.clear();
                            self.message = "该书源没有可用的发现分类".to_string();
                        } else {
                            let first = self.explore_kinds[0].clone();
                            let url = first.url.clone().unwrap_or_default();
                            self.explore_kind_title = first.title.clone();
                            self.explore_kind_url = url.clone();
                            self.load_explore_books(&url, &first.title, 1);
                        }
                    }
                    Err(e) => {
                        self.explore_kinds.clear();
                        self.explore_books.clear();
                        self.message = format!("发现页加载失败: {}", e);
                    }
                }
                self.flash = true;
            }
            PendingJob::ExploreBooks { url_rule, title, page } => {
                let (books, err) = match res {
                    Ok(v) => (serde_json::from_value::<Vec<OnlineSearchBook>>(v).unwrap_or_default(), None),
                    Err(e) => (Vec::new(), Some(e)),
                };
                let empty = books.is_empty();
                let prev_page = self.explore_page;
                if empty {
                    if page != prev_page || prev_page > 1 {
                        // 翻页没有更多或失败：保留当前页书籍，只在分页条提示
                        self.message = if let Some(e) = err { format!("加载失败: {}", e) } else { "没有更多了".to_string() };
                    } else {
                        self.explore_books.clear();
                        self.explore_kind_title = title;
                        self.explore_kind_url = url_rule;
                        self.explore_page = page;
                        self.explore_book_page = 0;
                        self.message = if let Some(e) = err { format!("加载失败: {}", e) } else { "没有找到书籍".to_string() };
                    }
                } else {
                    self.explore_books = books;
                    self.explore_kind_title = title;
                    self.explore_kind_url = url_rule;
                    self.explore_page = page;
                    self.explore_book_page = 0;
                    self.explore_view = ExploreView::Books;
                    self.message.clear();
                }
                self.flash = true;
            }
            PendingJob::BookBundle { purpose, book_url, origin } => {
                // 用户已经离开了发起请求的页面：丢弃结果，避免搜索/加书完成后强行跳转
                if self.screen != origin {
                    eprintln!("book_bundle finished after leaving origin screen; result ignored");
                    return;
                }
                match res {
                    Err(e) => {
                        self.message = match &purpose {
                            BundlePurpose::SaveOnline { .. } => format!("加载书籍信息失败: {}", e),
                            BundlePurpose::Switch { .. } => format!("切换失败: {}", e),
                            BundlePurpose::DetailLoad { .. } => format!("目录加载失败: {}", e),
                            BundlePurpose::OpenBook { .. } => format!("加载目录失败: {}", e),
                        };
                        if let BundlePurpose::DetailLoad { key } = &purpose {
                            if let Some(d) = self.detail.as_mut() {
                                let cur_key = format!("{}|{}", d.source_url, absolute_url(&d.source_url, &d.book_url));
                                if &cur_key == key {
                                    d.toc_loading = false;
                                    d.toc_error = e;
                                }
                            }
                        }
                        self.flash = true;
                    }
                    Ok(v) => {
                        let info: BookInfo = serde_json::from_value(v.get("info").cloned().unwrap_or(serde_json::Value::Null)).unwrap_or_default();
                        let toc_url = v.get("toc_url").and_then(|x| x.as_str()).map(str::to_string).filter(|u| !u.trim().is_empty()).unwrap_or_else(|| book_url.clone());
                        let toc_err = v.get("toc_error").and_then(|x| x.as_str()).map(str::to_string).filter(|s| !s.is_empty());
                        let toc: Vec<BookChapterLite> = serde_json::from_value(v.get("chapters").cloned().unwrap_or(serde_json::Value::Array(Vec::new()))).unwrap_or_default();
                        match purpose {
                            BundlePurpose::SaveOnline { source_url, sb, open_after } => {
                                if let Some(e) = toc_err { self.message = format!("加载目录失败: {}", e); self.flash = true; return; }
                                if toc.is_empty() { self.message = "目录为空".to_string(); self.flash = true; return; }
                                self.finish_save_online(&source_url, &sb, open_after, info, toc_url, toc);
                            }
                            BundlePurpose::OpenBook { book_id } => {
                                if let Some(e) = toc_err { self.message = format!("加载目录失败: {}", truncate(&e, 30)); self.flash = true; return; }
                                if toc.is_empty() { self.message = "目录为空".to_string(); self.flash = true; return; }
                                let chapters: Vec<Chapter> = Self::chapters_from_toc(toc);
                                if let Err(e) = self.store.save_chapters(&book_id, &chapters) {
                                    self.message = format!("保存目录失败: {}", truncate(&e, 30));
                                    self.flash = true;
                                    return;
                                }
                                // 目录落盘后刷新书目元数据（章节数 / 最新章节 / toc_url / 封面 / 简介）
                                let mut lib = self.store.load_library();
                                if let Some(b) = lib.iter_mut().find(|b| b.id == book_id) {
                                    b.chapter_count = chapters.len();
                                    if !toc_url.trim().is_empty() { b.toc_url = toc_url.clone(); }
                                    if let Some(l) = info.latest_chapter_title.clone().filter(|s| !s.trim().is_empty()) {
                                        b.latest_chapter = l;
                                    } else if b.latest_chapter.trim().is_empty() {
                                        if let Some(last) = chapters.last() { b.latest_chapter = last.title.clone(); }
                                    }
                                    if let Some(c) = info.cover_url.clone().filter(|s| !s.trim().is_empty()) {
                                        if b.cover_url.trim().is_empty() { b.cover_url = c; }
                                    }
                                    if let Some(i) = info.intro.clone().filter(|s| !s.trim().is_empty()) {
                                        if b.intro.trim().is_empty() { b.intro = i; }
                                    }
                                }
                                self.store.save_library(&lib);
                                self.books = lib;
                                self.message.clear();
                                self.open_book(&book_id);
                            }
                            BundlePurpose::Switch { hit, book_id, cur_title } => {
                                if let Some(e) = toc_err { self.message = format!("切换失败: {}", e); self.flash = true; return; }
                                if toc.is_empty() { self.message = "新书源目录为空".to_string(); self.flash = true; return; }
                                self.finish_switch_source(&hit, book_id, cur_title, info, toc_url, toc);
                            }
                            BundlePurpose::DetailLoad { key } => {
                                let stale = self.detail.as_ref().map(|d| format!("{}|{}", d.source_url, absolute_url(&d.source_url, &d.book_url)) != key).unwrap_or(true);
                                if stale { return; }
                                let mut ok = false;
                                if let Some(d) = self.detail.as_mut() {
                                    d.toc_loading = false;
                                    if let Some(e) = toc_err {
                                        d.toc_error = e;
                                    } else if toc.is_empty() {
                                        d.toc_error = "目录为空".to_string();
                                    } else {
                                        if !info.name.trim().is_empty() { d.title = info.name.clone(); }
                                        if !info.author.trim().is_empty() { d.author = info.author.clone(); }
                                        if let Some(intro) = info.intro.clone().filter(|s| !s.trim().is_empty()) { d.intro = intro; }
                                        if let Some(c) = info.cover_url.clone().filter(|s| !s.trim().is_empty()) { d.cover_url = c; }
                                        if let Some(l) = info.latest_chapter_title.clone().filter(|s| !s.trim().is_empty()) { d.latest = l; }
                                        d.toc_url = toc_url;
                                        if d.latest.trim().is_empty() { if let Some(last) = toc.last() { d.latest = last.title.clone(); } }
                                        d.toc = toc;
                                        d.toc_loaded = true;
                                        d.toc_error.clear();
                                        d.chapter_page = 0;
                                        ok = true;
                                    }
                                }
                                if !ok {
                                    if let Some(d) = self.detail.as_ref() {
                                        self.message = format!("目录加载失败: {}", truncate(&d.toc_error, 30));
                                    }
                                }
                                self.flash = true;
                            }
                        }
                    }
                }
            }
            PendingJob::Chapter { chapter, target, prev } => {
                match res {
                    Ok(v) => {
                        let text = v.as_str().map(Self::sanitize_online_text).unwrap_or_default();
                        let mut stored = false;
                        if let Some(r) = self.reader.as_mut() {
                            if chapter < r.chapters.len() { r.chapters[chapter].text = text.clone(); stored = true; }
                        }
                        if stored { if let Some(r) = &self.reader { let _ = self.store.save_chapters(&r.book_id, &r.chapters); } }
                        if stored { if let Some(r) = &self.reader { self.store.clear_prefetch(&r.book_id, chapter); } }
                        self.finish_chapter_load(chapter, &text, target);
                    }
                    Err(e) => {
                        self.message = format!("加载正文失败: {}", e);
                        if matches!(target, ChapterLoad::Open { .. }) {
                            if let Some(r) = self.reader.as_mut() {
                                r.pages = vec![Page { lines: vec!["（加载失败）".to_string()], start_char: 0, justify: vec![false], hl: Vec::new(), drop_lines: vec![false] }];
                                r.page = 0;
                            }
                        } else if let Some((pc, pp)) = prev {
                            // 翻页/换章请求网络失败时退回上一章原页，而不是停在“加载中”占位
                            let can_restore = self.reader.as_ref()
                                .and_then(|r| r.chapters.get(pc))
                                .map(|ch| !ch.text.trim().is_empty())
                                .unwrap_or(false);
                            if can_restore { self.load_chapter_pages(pc, pp); }
                        }
                        self.flash = true;
                    }
                }
            }
            PendingJob::Prefetch { book_id, chapter } => {
                match res {
                    Ok(v) => { eprintln!("prefetch queued book={} chapter={} resp={}", book_id, chapter, v); }
                    Err(e) => { eprintln!("prefetch request failed book={} chapter={}: {}", book_id, chapter, e); }
                }
            }
            PendingJob::ExploreCover { hash } => {
                match res {
                    Ok(v) => { eprintln!("explore cover queued hash={} resp={}", hash, v); }
                    Err(e) => {
                        eprintln!("explore cover request failed hash={}: {}", hash, e);
                        if self.explore_cover_inflight.as_ref().map(|(h, _)| h == &hash).unwrap_or(false) {
                            self.explore_cover_inflight = None;
                        }
                    }
                }
            }
            PendingJob::LocalCover { book_id } => {
                match res {
                    Ok(v) => {
                        if v.as_bool().unwrap_or(false) {
                            self.cover_cache_remove(&book_id);
                            self.flash = true;
                        }
                    }
                    Err(e) => eprintln!("local cover extract failed {}: {}", book_id, e),
                }
            }
            PendingJob::CacheAll => { self.cache_on_result(res); }
            PendingJob::SourceImportUrl => self.finish_source_import_url(res),
            PendingJob::SourceDebugSearch { url, keyword } => self.finish_source_debug_search(&url, &keyword, res),
            PendingJob::SourceDebugExplore { url } => self.finish_source_debug_explore(&url, res),
            PendingJob::SourceCheck { keyword, queue, idx, ok, fail } => self.finish_source_check(&keyword, queue, idx, ok, fail, res),
            PendingJob::NetTest { started } => self.finish_net_test(started, res),
            PendingJob::ProxyTest { started } => self.finish_proxy_test(started, res),
            PendingJob::FnReaderShelf { started } => self.finish_fnreader_shelf(started, res),
            PendingJob::FnReaderTest { started } => self.finish_fnreader_test(started, res),
            PendingJob::OpdsShelf { started } => self.finish_opds_shelf(started, res),
            PendingJob::OpdsTest { started } => self.finish_opds_test(started, res),
            PendingJob::OpdsDownload { book_id, started } => self.finish_opds_download(&book_id, started, res),
            PendingJob::BookOrbitShelf { started } => self.finish_bookorbit_shelf(started, res),
            PendingJob::BookOrbitTest { started } => self.finish_bookorbit_test(started, res),
            PendingJob::BookOrbitDownload { book_id, started } => self.finish_bookorbit_download(&book_id, started, res),
            PendingJob::BookOrbitCover { book_id } => self.finish_bookorbit_cover(&book_id, res),
            PendingJob::BookOrbitProgressGet { book_id, started, open_after } => self.finish_bookorbit_progress_get(&book_id, started, open_after, res),
            PendingJob::CoverChange { book_id, started } => self.finish_cover_change(&book_id, started, res),
            PendingJob::CoverExtract { book_id, started } => self.finish_cover_extract(&book_id, started, res),
            PendingJob::CoverCandidates { started } => self.finish_cover_candidates(started, res),
            PendingJob::DictLookup { token, rule_idx } => self.finish_dict_lookup(token, rule_idx, res),
            PendingJob::UpdateCheck { manifest_url } => self.finish_update_check(&manifest_url, res),
            PendingJob::UpdateInstall { version } => self.finish_update_install(&version, res),
            PendingJob::FeedbackOpen => self.finish_feedback_open(res),
        }
    }

    fn collect_rule_files() -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        for dir in ["/mnt/us/legado-kindle/import/replaces", "/mnt/us/legado-kindle/import/booksources"] {
            let rd = match fs::read_dir(dir) { Ok(r) => r, Err(_) => continue };
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase() == "json" { files.push(p); }
            }
        }
        files.sort();
        files
    }

    pub(super) fn import_replace_rules(&mut self) {
        let files = Self::collect_rule_files();
        if files.is_empty() {
            self.message = "没有找到规则文件（放到 /mnt/us/legado-kindle/import/replaces/ 后重试）".to_string();
            self.flash = true;
            return;
        }
        self.import_replace_files(&files);
    }

    pub(super) fn import_replace_files(&mut self, files: &[std::path::PathBuf]) {
        let mut added = 0usize;
        let mut updated = 0usize;
        for p in files {
            let s = match fs::read_to_string(p) { Ok(s) => s, Err(_) => continue };
            let v: serde_json::Value = match serde_json::from_str(s.trim_start_matches('\u{feff}')) { Ok(v) => v, Err(_) => continue };
            let items: Vec<serde_json::Value> = match v { serde_json::Value::Array(a) => a, serde_json::Value::Object(_) => vec![v], _ => continue };
            for it in items {
                if it.get("bookSourceName").is_some() { continue; }
                let pattern = it.get("pattern").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if pattern.is_empty() { continue; }
                let replacement = it.get("replacement").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let mut rule = ReplaceRule {
                    name: it.get("name").and_then(|x| x.as_str()).unwrap_or("未命名规则").to_string(),
                    group: it.get("group").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    pattern, replacement,
                    is_regex: it.get("isRegex").and_then(|x| x.as_bool()).unwrap_or(false),
                    is_enabled: it.get("isEnabled").and_then(|x| x.as_bool()).unwrap_or(true),
                    order: it.get("order").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                };
                if let Some(pos) = self.replace_rules.iter().position(|r| r.pattern == rule.pattern && r.name == rule.name) {
                    let old_order = self.replace_rules[pos].order;
                    rule.order = old_order;
                    self.replace_rules[pos] = rule;
                    updated += 1;
                } else {
                    if rule.order == 0 { rule.order = (self.replace_rules.len() as i32) + 1; }
                    self.replace_rules.push(rule);
                    added += 1;
                }
            }
        }
        self.replace_rules.sort_by_key(|r| r.order);
        self.store.save_replace_rules(&self.replace_rules);
        self.message = if added == 0 && updated == 0 {
            format!("未从 {} 个文件中识别到净化规则", files.len())
        } else {
            format!("净化规则：新增 {}，更新 {}（共 {} 条）", added, updated, self.replace_rules.len())
        };
        self.flash = true;
    }

    pub(super) fn parse_highlight_rules_json(s: &str) -> Vec<HighlightRule> {
        crate::highlight::parse_rules_json(s)
    }

    pub(super) fn import_highlight_rules(&mut self) {
        let files = Self::collect_rule_files();
        if files.is_empty() {
            self.message = "没有找到高亮规则文件（放到 /mnt/us/legado-kindle/import/replaces/ 后重试）".to_string();
            self.flash = true;
            return;
        }
        self.import_highlight_files(&files);
    }

    pub(super) fn import_highlight_files(&mut self, files: &[std::path::PathBuf]) {
        let mut added = 0usize;
        let mut updated = 0usize;
        for p in files {
            let s = match fs::read_to_string(p) { Ok(s) => s, Err(_) => continue };
            for rule in Self::parse_highlight_rules_json(&s) {
                let pos = self.highlight_rules.iter().position(|r| {
                    (!rule.uuid.is_empty() && r.uuid == rule.uuid) || (r.name == rule.name && r.pattern == rule.pattern)
                });
                if let Some(pos) = pos {
                    let old_order = self.highlight_rules[pos].order;
                    let mut r = rule;
                    if r.order == 0 { r.order = old_order; }
                    self.highlight_rules[pos] = r;
                    updated += 1;
                } else {
                    let mut r = rule;
                    if r.order == 0 { r.order = (self.highlight_rules.len() as i32) + 1; }
                    self.highlight_rules.push(r);
                    added += 1;
                }
            }
        }
        self.highlight_rules.sort_by_key(|r| r.order);
        self.store.save_highlight_rules(&self.highlight_rules);
        self.message = if added == 0 && updated == 0 {
            format!("未从 {} 个文件中识别到高亮规则", files.len())
        } else {
            format!("高亮规则：新增 {}，更新 {}（共 {} 条）", added, updated, self.highlight_rules.len())
        };
        self.flash = true;
    }

    pub(super) fn import_dict_rules(&mut self) {
        let files = Self::collect_rule_files();
        if files.is_empty() {
            self.message = "没有找到字典规则文件（放到 /mnt/us/legado-kindle/import/replaces/ 后重试）".to_string();
            self.flash = true;
            return;
        }
        self.import_dict_files(&files);
    }

    pub(super) fn import_dict_files(&mut self, files: &[std::path::PathBuf]) {
        let mut added = 0usize;
        let mut updated = 0usize;
        for p in files {
            let s = match fs::read_to_string(p) { Ok(s) => s, Err(_) => continue };
            let v: serde_json::Value = match serde_json::from_str(s.trim_start_matches('\u{feff}')) { Ok(v) => v, Err(_) => continue };
            let items: Vec<serde_json::Value> = match v {
                serde_json::Value::Array(a) => a,
                serde_json::Value::Object(o) => {
                    if let Some(serde_json::Value::Array(a)) = o.get("rules") { a.clone() } else { vec![serde_json::Value::Object(o)] }
                }
                _ => continue,
            };
            for it in items {
                if it.get("urlRule").is_none() && it.get("showRule").is_none() { continue; }
                let rule: DictRule = match serde_json::from_value(it) { Ok(r) => r, Err(_) => continue };
                if rule.name.trim().is_empty() || (rule.url_rule.trim().is_empty() && rule.show_rule.trim().is_empty()) { continue; }
                if let Some(pos) = self.dict_rules.iter().position(|r| r.name == rule.name) {
                    let old_sort = self.dict_rules[pos].sort_number;
                    let mut r = rule;
                    if r.sort_number == 0 { r.sort_number = old_sort; }
                    self.dict_rules[pos] = r;
                    updated += 1;
                } else {
                    let mut r = rule;
                    if r.sort_number == 0 { r.sort_number = self.dict_rules.len() as i32; }
                    self.dict_rules.push(r);
                    added += 1;
                }
            }
        }
        self.dict_rules.sort_by_key(|r| r.sort_number);
        self.store.save_dict_rules(&self.dict_rules);
        self.message = if added == 0 && updated == 0 {
            format!("未从 {} 个文件中识别到字典规则", files.len())
        } else {
            format!("字典规则：新增 {}，更新 {}（共 {} 条）", added, updated, self.dict_rules.len())
        };
        self.flash = true;
    }


    fn local_dict_meaning(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::String(s) => !s.trim().is_empty(),
            serde_json::Value::Array(a) => !a.is_empty(),
            serde_json::Value::Object(o) => !o.is_empty(),
            _ => false,
        }
    }

    fn local_dict_json_entry(it: &serde_json::Value) -> bool {
        match it {
            serde_json::Value::Object(o) => {
                let word = o.get("word").or_else(|| o.get("key")).or_else(|| o.get("name")).and_then(|x| x.as_str()).unwrap_or("");
                let meaning = o.get("meaning").or_else(|| o.get("value")).or_else(|| o.get("definition"))
                    .or_else(|| o.get("translation")).or_else(|| o.get("explain")).or_else(|| o.get("explanation"));
                !word.trim().is_empty() && meaning.map(Self::local_dict_meaning).unwrap_or(false)
            }
            serde_json::Value::Array(pair) => pair.len() >= 2,
            _ => false,
        }
    }

    fn local_dict_count(v: &serde_json::Value) -> usize {
        match v {
            serde_json::Value::Array(a) => a.iter().filter(|it| Self::local_dict_json_entry(it)).count(),
            serde_json::Value::Object(o) => {
                const META: [&str; 7] = ["name", "title", "description", "author", "version", "count", "language"];
                o.iter().filter(|(k, v)| !META.contains(&k.as_str()) && Self::local_dict_meaning(v)).count()
            }
            _ => 0,
        }
    }

    /// 识别本地词典文件并返回 (可选词典名, 词条数)。支持 JSON 词表 / JSON 数组 / TXT / TSV。
    pub(super) fn parse_local_dict_text(text: &str, ext: &str) -> Result<(String, usize), String> {
        let trimmed = text.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() { return Err("文件内容为空".to_string()); }
        if ext == "json" || trimmed.starts_with('{') || trimmed.starts_with('[') {
            let v: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| format!("JSON 解析失败：{}", e))?;
            if let Some(obj) = v.as_object() {
                let name = obj.get("name").or_else(|| obj.get("title")).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                for key in ["entries", "words", "dict", "data", "items"] {
                    if let Some(ev) = obj.get(key) {
                        let n = Self::local_dict_count(ev);
                        if n > 0 { return Ok((name, n)); }
                    }
                }
                let n = Self::local_dict_count(&v);
                if n > 0 { return Ok((name, n)); }
            } else {
                let n = Self::local_dict_count(&v);
                if n > 0 { return Ok((String::new(), n)); }
            }
            return Err("JSON 中未识别到词条（支持 {\"词\":\"释义\"}、词条数组或含 entries 的对象）".to_string());
        }
        let mut count = 0usize;
        for line in trimmed.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("//") { continue; }
            let pair: Option<(&str, &str)> = if let Some((a, b)) = l.split_once('\t') {
                Some((a, b))
            } else if let Some((a, b)) = l.split_once('：').or_else(|| l.split_once(':')) {
                Some((a, b))
            } else if let Some((a, b)) = l.split_once(char::is_whitespace) {
                Some((a, b))
            } else { None };
            if let Some((w, m)) = pair {
                if !w.trim().is_empty() && !m.trim().is_empty() { count += 1; }
            }
        }
        if count == 0 { Err("未识别到词条（每行格式：词语 + 分隔符 + 释义）".to_string()) } else { Ok((String::new(), count)) }
    }

    fn sanitize_dict_filename(name: &str) -> String {
        let cleaned: String = name.chars().map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }
        }).collect();
        let cleaned = cleaned.trim_matches('.').to_string();
        if cleaned.is_empty() { "local_dict.txt".to_string() } else { cleaned }
    }

    /// 导入本地词典文件：校验词条后复制到数据目录 dicts/ 并新增/更新本地词典规则。
    pub(super) fn import_local_dict_files(&mut self, files: &[std::path::PathBuf]) {
        let mut added = 0usize;
        let mut updated = 0usize;
        let mut last_err = String::new();
        let dir = self.store.dicts_dir();
        for p in files {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let kindle = matches!(ext.as_str(), "mobi" | "azw" | "azw3" | "prc");
            let (parsed_name, _count) = if kindle {
                // Kindle 字典（MOBI/AZW/PRC）：交给后台引擎用与查词相同的解析器校验并取词典名/词条数
                let req = WorkerRequest::DictLocal { path: p.display().to_string(), key: String::new() };
                match crate::worker::pooled_request(&self.store.root, req, std::time::Duration::from_secs(90)) {
                    Ok(v) => {
                        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let count = v.get("count").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                        if count == 0 { last_err = "词典里没有可查词条".to_string(); continue; }
                        (name, count)
                    }
                    Err(e) => { last_err = format!("解析 Kindle 字典失败：{}", e); continue; }
                }
            } else if matches!(ext.as_str(), "json" | "txt" | "tsv") {
                let text = match fs::read_to_string(p) { Ok(s) => s, Err(e) => { last_err = format!("读取失败：{}", e); continue; } };
                match Self::parse_local_dict_text(&text, &ext) {
                    Ok(v) => v,
                    Err(e) => { last_err = e; continue; }
                }
            } else {
                last_err = "仅支持 .mobi / .azw / .azw3 / .prc（Kindle 字典）与 .json / .txt / .tsv".to_string();
                continue;
            };
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("dict.txt");
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("本地词典").to_string();
            let rule_name = if parsed_name.trim().is_empty() { stem } else { parsed_name };
            if let Err(e) = fs::create_dir_all(&dir) { last_err = format!("创建词典目录失败：{}", e); continue; }
            let dst = dir.join(Self::sanitize_dict_filename(fname));
            let copied = if p == &dst { Ok(0) } else { fs::copy(p, &dst) };
            if let Err(e) = copied { last_err = format!("保存词典失败：{}", e); continue; }
            let dst_s = dst.display().to_string();
            if let Some(pos) = self.dict_rules.iter().position(|r| r.is_local() && (r.local_path == dst_s || r.name == rule_name)) {
                let old_sort = self.dict_rules[pos].sort_number;
                let mut r = self.dict_rules[pos].clone();
                r.name = rule_name.clone();
                r.local_path = dst_s;
                r.url_rule.clear();
                r.show_rule.clear();
                r.sort_number = old_sort;
                self.dict_rules[pos] = r;
                updated += 1;
            } else {
                let sort_number = self.dict_rules.iter().map(|r| r.sort_number).max().unwrap_or(-1) + 1;
                self.dict_rules.push(DictRule {
                    name: rule_name,
                    url_rule: String::new(),
                    show_rule: String::new(),
                    enabled: true,
                    sort_number,
                    local_path: dst_s,
                });
                added += 1;
            }
        }
        self.dict_rules.sort_by_key(|r| r.sort_number);
        if added > 0 || updated > 0 {
            self.store.save_dict_rules(&self.dict_rules);
            self.dict_page = 0;
            self.message = format!("本地词典：新增 {}，更新 {}（共 {} 个）", added, updated, self.dict_rules.len());
        } else if !last_err.is_empty() {
            self.message = format!("本地词典导入失败：{}", truncate(&last_err, 40));
        } else {
            self.message = "未选择本地词典文件".to_string();
        }
        self.replace_tab = 2;
        self.flash = true;
    }

    pub(super) fn import_txt_toc_rules(&mut self) {
        let files = Self::collect_rule_files();
        if files.is_empty() {
            self.message = "没有找到 TXT 目录规则文件（放到 /mnt/us/legado-kindle/import/replaces/ 后重试）".to_string();
            self.flash = true;
            return;
        }
        self.import_txt_toc_files(&files);
    }

    pub(super) fn import_txt_toc_files(&mut self, files: &[std::path::PathBuf]) {
        let mut added = 0usize;
        let mut updated = 0usize;
        for p in files {
            let s = match fs::read_to_string(p) { Ok(s) => s, Err(_) => continue };
            let v: serde_json::Value = match serde_json::from_str(s.trim_start_matches('\u{feff}')) { Ok(v) => v, Err(_) => continue };
            let items: Vec<serde_json::Value> = match v {
                serde_json::Value::Array(a) => a,
                serde_json::Value::Object(o) => {
                    if let Some(serde_json::Value::Array(a)) = o.get("rules") { a.clone() } else { vec![serde_json::Value::Object(o)] }
                }
                _ => continue,
            };
            for it in items {
                if it.get("rule").is_none() || it.get("urlRule").is_some() || it.get("pattern").is_some() || it.get("bookSourceName").is_some() { continue; }
                let mut rule: TxtTocRule = match serde_json::from_value(it) { Ok(r) => r, Err(_) => continue };
                if rule.name.trim().is_empty() || rule.rule.trim().is_empty() { continue; }
                if rule.id == 0 { rule.id = -(self.txt_toc_rules.len() as i64 + 100); }
                if let Some(pos) = self.txt_toc_rules.iter().position(|r| r.name == rule.name && r.rule == rule.rule) {
                    let old_serial = self.txt_toc_rules[pos].serial_number;
                    if rule.serial_number < 0 { rule.serial_number = old_serial; }
                    self.txt_toc_rules[pos] = rule;
                    updated += 1;
                } else {
                    if rule.serial_number < 0 { rule.serial_number = self.txt_toc_rules.len() as i32; }
                    self.txt_toc_rules.push(rule);
                    added += 1;
                }
            }
        }
        self.txt_toc_rules.sort_by_key(|r| (r.serial_number, r.id));
        self.store.save_txt_toc_rules(&self.txt_toc_rules);
        self.message = if added == 0 && updated == 0 {
            format!("未从 {} 个文件中识别到 TXT 目录规则", files.len())
        } else {
            format!("TXT 目录规则：新增 {}，更新 {}（共 {} 条）", added, updated, self.txt_toc_rules.len())
        };
        self.flash = true;
    }
}
