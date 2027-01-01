use super::*;

const SR_SIDE_W: i32 = 320;
const SR_FILTER_N: usize = 7;
const SR_FILTER_Y0: i32 = 124;
const SR_FILTER_STEP: i32 = 90;
const SR_GROUP_Y0: i32 = 818;
const SR_GROUP_MAX: usize = 6;
const SR_MAIN_X: i32 = 344;
const SR_MAIN_W: i32 = 872;
const SR_ROW_Y0: i32 = 308;
const SR_ROW_H: i32 = 152;
const SR_ROW_STEP: i32 = 164;
const SR_ROWS: usize = 7;
const SR_BOTTOM_Y: i32 = SUB_BOTTOM_Y80;
const SR_BTN_H: i32 = 80;
/// 底部「更多…」批量操作弹窗：贴近底栏上方，中间留 16px 间隙
const SR_BATCH_POPUP_GAP: i32 = 16;
const SR_BATCH_POPUP_H: i32 = 80 + 8 * 86 + 16;
const SR_BATCH_POPUP_Y: i32 = SR_BOTTOM_Y - SR_BATCH_POPUP_GAP - SR_BATCH_POPUP_H;
const SR_SORT_NAMES: [&str; 7] = ["手动", "智能", "名称", "网址", "更新时间", "响应时间", "启用状态"];
const SR_BATCH_ACTIONS: [&str; 16] = ["全选", "反选", "区间选择", "启用选中", "停用选中", "加入分组", "移出分组", "开启发现", "关闭发现", "置顶选中", "置底选中", "导出选中", "分享选中", "校验选中", "删除选中", "关闭"];
const SR_TABS: [&str; 7] = ["源", "搜索", "发现", "详情", "目录", "正文", "评论"];
const SR_EDIT_PER_PAGE: usize = 8;
const SR_IMPORT_PER_PAGE: usize = 7;
const SR_GROUP_PER_PAGE: usize = 10;

fn sv(v: &serde_json::Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn sb(v: &serde_json::Value, k: &str, def: bool) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(def)
}
fn si(v: &serde_json::Value, k: &str, def: i64) -> i64 {
    v.get(k).and_then(|x| x.as_i64())
        .or_else(|| v.get(k).and_then(|x| x.as_str()).and_then(|s| s.trim().parse::<i64>().ok()))
        .unwrap_or(def)
}
fn set_str(v: &mut serde_json::Value, k: &str, s: &str) {
    if let Some(o) = v.as_object_mut() { o.insert(k.to_string(), serde_json::Value::String(s.to_string())); }
}
fn set_bool(v: &mut serde_json::Value, k: &str, b: bool) {
    if let Some(o) = v.as_object_mut() { o.insert(k.to_string(), serde_json::Value::Bool(b)); }
}
fn url_of(v: &serde_json::Value) -> String { sv(v, "bookSourceUrl") }
fn name_of(v: &serde_json::Value) -> String {
    let n = sv(v, "bookSourceName");
    if n.trim().is_empty() { "未命名书源".to_string() } else { n }
}
fn groups_of(v: &serde_json::Value) -> Vec<String> {
    sv(v, "bookSourceGroup").split(|c| matches!(c, ',' | '，' | ';' | '；'))
        .map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}
fn has_group(v: &serde_json::Value, g: &str) -> bool { groups_of(v).iter().any(|x| x == g) }
fn set_groups(v: &mut serde_json::Value, groups: &[String]) {
    let mut uniq: Vec<String> = Vec::new();
    for g in groups { let g = g.trim(); if !g.is_empty() && !uniq.iter().any(|x| x == g) { uniq.push(g.to_string()); } }
    set_str(v, "bookSourceGroup", &uniq.join(", "));
}
fn add_groups(v: &mut serde_json::Value, add: &[String]) {
    let mut g = groups_of(v);
    for x in add { if !g.iter().any(|y| y == x) { g.push(x.clone()); } }
    set_groups(v, &g);
}
fn remove_groups(v: &mut serde_json::Value, rem: &[String]) {
    let mut g = groups_of(v);
    g.retain(|x| !rem.iter().any(|r| r == x));
    set_groups(v, &g);
}
fn has_login(v: &serde_json::Value) -> bool { !sv(v, "loginUrl").trim().is_empty() }
fn has_explore(v: &serde_json::Value) -> bool { !sv(v, "exploreUrl").trim().is_empty() }
fn normalize_source(v: &mut serde_json::Value) {
    if !v.is_object() { *v = serde_json::Value::Object(serde_json::Map::new()); }
    if v.get("enabled").and_then(|x| x.as_bool()).is_none() { set_bool(v, "enabled", true); }
    if v.get("enabledExplore").and_then(|x| x.as_bool()).is_none() { set_bool(v, "enabledExplore", false); }
    if v.get("bookSourceType").is_none() { if let Some(o) = v.as_object_mut() { o.insert("bookSourceType".to_string(), serde_json::Value::from(0)); } }
}
fn split_groups(s: &str) -> Vec<String> {
    s.split(|c| matches!(c, ',' | '，' | ';' | '；')).map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}
fn extra_groups_path(dir: &std::path::Path) -> std::path::PathBuf { dir.join("source_groups.json") }
fn failed_sources_path(dir: &std::path::Path) -> std::path::PathBuf { dir.join("source_check_failed.json") }
fn load_failed_sources(dir: &std::path::Path) -> HashSet<String> {
    fs::read_to_string(failed_sources_path(dir)).ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}
pub(super) fn load_extra_groups(dir: &std::path::Path) -> Vec<String> {
    fs::read_to_string(extra_groups_path(dir)).ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .map(|v| { let mut out = Vec::new(); for g in v { let g = g.trim().to_string(); if !g.is_empty() && !out.contains(&g) { out.push(g); } } out })
        .unwrap_or_default()
}
fn header_map(v: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    let raw = sv(v, "header");
    serde_json::from_str::<serde_json::Value>(raw.trim()).ok()
        .and_then(|x| x.as_object().cloned()).unwrap_or_default()
}
fn header_cookie(v: &serde_json::Value) -> String {
    header_map(v).iter().find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        .and_then(|(_, val)| val.as_str().map(str::to_string)).unwrap_or_default()
}
fn set_header_cookie(v: &mut serde_json::Value, cookie: &str) {
    let mut map = header_map(v);
    map.retain(|k, _| !k.eq_ignore_ascii_case("cookie"));
    if !cookie.trim().is_empty() { map.insert("Cookie".to_string(), serde_json::Value::String(cookie.trim().to_string())); }
    let s = if map.is_empty() { String::new() } else { serde_json::to_string(&serde_json::Value::Object(map)).unwrap_or_default() };
    set_str(v, "header", &s);
}

fn fields_for_tab(tab: usize) -> &'static [(&'static str, &'static str)] {
    const F0: [(&str, &str); 13] = [
        ("书源 URL (bookSourceUrl)", "bookSourceUrl"), ("书源名称 (bookSourceName)", "bookSourceName"),
        ("书源分组 (bookSourceGroup)", "bookSourceGroup"), ("书源注释 (bookSourceComment)", "bookSourceComment"),
        ("登录 URL (loginUrl)", "loginUrl"), ("登录 UI (loginUi)", "loginUi"),
        ("登录校验 JS (loginCheckJs)", "loginCheckJs"), ("封面解码 JS (coverDecodeJs)", "coverDecodeJs"),
        ("详情 URL 正则 (bookUrlPattern)", "bookUrlPattern"), ("请求头 (header)", "header"),
        ("变量说明 (variableComment)", "variableComment"), ("并发率 (concurrentRate)", "concurrentRate"),
        ("JS 库 (jsLib)", "jsLib"),
    ];
    const F1: [(&str, &str); 11] = [
        ("搜索 URL (searchUrl)", "searchUrl"), ("校验关键词 (checkKeyWord)", "ruleSearch.checkKeyWord"),
        ("列表规则 (bookList)", "ruleSearch.bookList"), ("书名规则 (name)", "ruleSearch.name"),
        ("作者规则 (author)", "ruleSearch.author"), ("分类规则 (kind)", "ruleSearch.kind"),
        ("字数规则 (wordCount)", "ruleSearch.wordCount"), ("最新章节规则 (lastChapter)", "ruleSearch.lastChapter"),
        ("简介规则 (intro)", "ruleSearch.intro"), ("封面规则 (coverUrl)", "ruleSearch.coverUrl"),
        ("详情 URL 规则 (bookUrl)", "ruleSearch.bookUrl"),
    ];
    const F2: [(&str, &str); 10] = [
        ("发现 URL (exploreUrl)", "exploreUrl"), ("列表规则 (bookList)", "ruleExplore.bookList"),
        ("书名规则 (name)", "ruleExplore.name"), ("作者规则 (author)", "ruleExplore.author"),
        ("分类规则 (kind)", "ruleExplore.kind"), ("字数规则 (wordCount)", "ruleExplore.wordCount"),
        ("最新章节规则 (lastChapter)", "ruleExplore.lastChapter"), ("简介规则 (intro)", "ruleExplore.intro"),
        ("封面规则 (coverUrl)", "ruleExplore.coverUrl"), ("详情 URL 规则 (bookUrl)", "ruleExplore.bookUrl"),
    ];
    const F3: [(&str, &str); 11] = [
        ("初始化规则 (init)", "ruleBookInfo.init"), ("书名规则 (name)", "ruleBookInfo.name"),
        ("作者规则 (author)", "ruleBookInfo.author"), ("分类规则 (kind)", "ruleBookInfo.kind"),
        ("字数规则 (wordCount)", "ruleBookInfo.wordCount"), ("最新章节规则 (lastChapter)", "ruleBookInfo.lastChapter"),
        ("简介规则 (intro)", "ruleBookInfo.intro"), ("封面规则 (coverUrl)", "ruleBookInfo.coverUrl"),
        ("目录 URL 规则 (tocUrl)", "ruleBookInfo.tocUrl"), ("可改名 (canReName)", "ruleBookInfo.canReName"),
        ("下载地址 (downloadUrls)", "ruleBookInfo.downloadUrls"),
    ];
    const F4: [(&str, &str); 10] = [
        ("更新前 JS (preUpdateJs)", "ruleToc.preUpdateJs"), ("章节列表 (chapterList)", "ruleToc.chapterList"),
        ("章节名 (chapterName)", "ruleToc.chapterName"), ("章节 URL (chapterUrl)", "ruleToc.chapterUrl"),
        ("格式化 JS (formatJs)", "ruleToc.formatJs"), ("卷名规则 (isVolume)", "ruleToc.isVolume"),
        ("更新时间 (updateTime)", "ruleToc.updateTime"), ("VIP (isVip)", "ruleToc.isVip"),
        ("付费 (isPay)", "ruleToc.isPay"), ("下一页目录 (nextTocUrl)", "ruleToc.nextTocUrl"),
    ];
    const F5: [(&str, &str); 9] = [
        ("正文规则 (content)", "ruleContent.content"), ("标题规则 (title)", "ruleContent.title"),
        ("下一页正文 (nextContentUrl)", "ruleContent.nextContentUrl"), ("网页 JS (webJs)", "ruleContent.webJs"),
        ("来源正则 (sourceRegex)", "ruleContent.sourceRegex"), ("替换正则 (replaceRegex)", "ruleContent.replaceRegex"),
        ("图片样式 (imageStyle)", "ruleContent.imageStyle"), ("图片解码 (imageDecode)", "ruleContent.imageDecode"),
        ("付费操作 (payAction)", "ruleContent.payAction"),
    ];
    const F6: [(&str, &str); 10] = [
        ("评论 URL (reviewUrl)", "ruleReview.reviewUrl"), ("头像规则 (avatarRule)", "ruleReview.avatarRule"),
        ("评论内容 (contentRule)", "ruleReview.contentRule"), ("发表时间 (postTimeRule)", "ruleReview.postTimeRule"),
        ("引用 URL (reviewQuoteUrl)", "ruleReview.reviewQuoteUrl"), ("点赞 (voteUpUrl)", "ruleReview.voteUpUrl"),
        ("点踩 (voteDownUrl)", "ruleReview.voteDownUrl"), ("发表评论 (postReviewUrl)", "ruleReview.postReviewUrl"),
        ("回复 (postQuoteUrl)", "ruleReview.postQuoteUrl"), ("删除评论 (deleteUrl)", "ruleReview.deleteUrl"),
    ];
    match tab { 1 => &F1, 2 => &F2, 3 => &F3, 4 => &F4, 5 => &F5, 6 => &F6, _ => &F0 }
}

fn json_get_path(v: &serde_json::Value, path: &str) -> String {
    let mut cur = v;
    for part in path.split('.') {
        cur = match cur.get(part) { Some(x) => x, None => return String::new() };
    }
    match cur {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
fn json_set_path(v: &mut serde_json::Value, path: &str, val: &str) {
    if !v.is_object() { *v = serde_json::Value::Object(serde_json::Map::new()); }
    let parts: Vec<&str> = path.split('.').collect();
    let mut cur = v;
    for (i, part) in parts.iter().enumerate() {
        if i + 1 == parts.len() {
            if let Some(o) = cur.as_object_mut() { o.insert((*part).to_string(), serde_json::Value::String(val.to_string())); }
            return;
        }
        if !cur.get(*part).map(|x| x.is_object()).unwrap_or(false) {
            if let Some(o) = cur.as_object_mut() { o.insert((*part).to_string(), serde_json::Value::Object(serde_json::Map::new())); }
        }
        cur = cur.get_mut(*part).unwrap();
    }
}

impl App {
    pub(super) fn open_sources_screen(&mut self) {
        self.sources = self.store.load_sources();
        self.src_extra_groups = load_extra_groups(&self.store.dir);
        self.src_failed = load_failed_sources(&self.store.dir);
        let known: HashSet<String> = self.sources.iter().map(url_of).collect();
        self.src_failed.retain(|u| known.contains(u));
        self.src_filter = SourceFilter::All;
        self.src_search.clear();
        self.src_sort = 0;
        self.src_sort_asc = true;
        self.src_page = 0;
        self.src_select.clear();
        self.src_sheet = None;
        self.src_more = None;
        self.message.clear();
        self.screen = Screen::Sources;
        self.flash = true;
    }

    fn src_save(&mut self) { self.store.save_sources(&self.sources); }
    fn src_save_groups(&mut self) {
        let _ = fs::create_dir_all(&self.store.dir);
        let _ = fs::write(extra_groups_path(&self.store.dir), serde_json::to_string_pretty(&self.src_extra_groups).unwrap_or_default());
    }
    fn src_save_failed(&self) {
        let _ = fs::create_dir_all(&self.store.dir);
        let mut list: Vec<String> = self.src_failed.iter().cloned().collect();
        list.sort();
        let _ = fs::write(failed_sources_path(&self.store.dir), serde_json::to_string_pretty(&list).unwrap_or_default());
    }
    fn src_all_groups(&self) -> Vec<String> {
        let mut out = self.src_extra_groups.clone();
        for v in &self.sources {
            for g in groups_of(v) { if !out.contains(&g) { out.push(g); } }
        }
        out
    }
    fn src_count_for(&self, filter: &SourceFilter) -> usize {
        self.sources.iter().filter(|v| match filter {
            SourceFilter::All => true,
            SourceFilter::Enabled => sb(v, "enabled", true),
            SourceFilter::Disabled => !sb(v, "enabled", true),
            SourceFilter::Login => has_login(v),
            SourceFilter::NoGroup => groups_of(v).is_empty(),
            SourceFilter::Explore => has_explore(v),
            SourceFilter::CheckFailed => self.src_failed.contains(&url_of(v)),
            SourceFilter::Group(g) => has_group(v, g),
        }).count()
    }
    fn src_filtered_indices(&self) -> Vec<usize> {
        let q = self.src_search.trim().to_lowercase();
        let mut idxs: Vec<usize> = self.sources.iter().enumerate().filter(|(_, v)| {
            let okf = match &self.src_filter {
                SourceFilter::All => true,
                SourceFilter::Enabled => sb(v, "enabled", true),
                SourceFilter::Disabled => !sb(v, "enabled", true),
                SourceFilter::Login => has_login(v),
                SourceFilter::NoGroup => groups_of(v).is_empty(),
                SourceFilter::Explore => has_explore(v),
                SourceFilter::CheckFailed => self.src_failed.contains(&url_of(v)),
                SourceFilter::Group(g) => has_group(v, g),
            };
            if !okf { return false; }
            if q.is_empty() { return true; }
            let hay = format!("{} {} {}", name_of(v), url_of(v), sv(v, "bookSourceGroup")).to_lowercase();
            hay.contains(&q)
        }).map(|(i, _)| i).collect();
        let asc = self.src_sort_asc;
        match self.src_sort {
            0 => { if !asc { idxs.reverse(); } }
            sort => {
                idxs.sort_by(|&a, &b| {
                    let va = &self.sources[a];
                    let vb = &self.sources[b];
                    let ord = match sort {
                        1 => si(va, "weight", 0).cmp(&si(vb, "weight", 0)),
                        2 => name_of(va).to_lowercase().cmp(&name_of(vb).to_lowercase()),
                        3 => url_of(va).cmp(&url_of(vb)),
                        4 => si(va, "lastUpdateTime", 0).cmp(&si(vb, "lastUpdateTime", 0)),
                        5 => si(va, "respondTime", i64::MAX).cmp(&si(vb, "respondTime", i64::MAX)),
                        6 => {
                            let ea = sb(va, "enabled", true);
                            let eb = sb(vb, "enabled", true);
                            if ea == eb { name_of(va).to_lowercase().cmp(&name_of(vb).to_lowercase()) }
                            else if ea { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater }
                        }
                        _ => std::cmp::Ordering::Equal,
                    };
                    if asc { ord } else { ord.reverse() }
                });
            }
        }
        idxs
    }
    fn src_selected_urls(&self) -> Vec<String> {
        self.sources.iter().map(url_of).filter(|u| self.src_select.contains(u)).collect()
    }
    fn src_set_filter(&mut self, f: SourceFilter) {
        if self.src_filter != f { self.src_filter = f; self.src_page = 0; }
        self.src_sheet = None;
        self.message.clear();
        self.flash = true;
    }
    fn src_toggle_select(&mut self, url: &str) {
        if self.src_select.contains(url) { self.src_select.remove(url); } else { self.src_select.insert(url.to_string()); }
        self.message.clear();
        self.flash = true;
    }
    fn src_select_page_all(&mut self) {
        let filtered = self.src_filtered_indices();
        let start = self.src_page * SR_ROWS;
        for &i in filtered.iter().skip(start).take(SR_ROWS) {
            if let Some(v) = self.sources.get(i) { self.src_select.insert(url_of(v)); }
        }
        self.src_sheet = None;
        self.message.clear();
        self.flash = true;
    }
    fn src_select_all(&mut self, filtered: &[usize]) {
        for &i in filtered { if let Some(v) = self.sources.get(i) { self.src_select.insert(url_of(v)); } }
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_select_invert(&mut self, filtered: &[usize]) {
        for &i in filtered {
            if let Some(v) = self.sources.get(i) {
                let u = url_of(v);
                if self.src_select.contains(&u) { self.src_select.remove(&u); } else { self.src_select.insert(u); }
            }
        }
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_select_range(&mut self, filtered: &[usize]) {
        let pos: Vec<usize> = filtered.iter().enumerate().filter(|(_, &i)| self.sources.get(i).map(|v| self.src_select.contains(&url_of(v))).unwrap_or(false)).map(|(p, _)| p).collect();
        if pos.len() < 2 {
            self.message = "请先勾选起点和终点书源，再点区间".to_string();
            self.src_sheet = None;
            self.flash = true;
            return;
        }
        let (a, b) = (pos[0], *pos.last().unwrap());
        for &i in filtered.iter().take(b + 1).skip(a) {
            if let Some(v) = self.sources.get(i) { self.src_select.insert(url_of(v)); }
        }
        self.src_sheet = None;
        self.message.clear();
        self.flash = true;
    }
    fn src_set_selected_enabled(&mut self, on: bool) {
        let urls = self.src_selected_urls();
        if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; return; }
        for v in self.sources.iter_mut() {
            if urls.iter().any(|u| u == &url_of(v)) { set_bool(v, "enabled", on); }
        }
        self.src_save();
        self.message = format!("已{} {} 个书源", if on { "启用" } else { "停用" }, urls.len());
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_set_selected_explore(&mut self, on: bool) {
        let urls = self.src_selected_urls();
        if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; return; }
        for v in self.sources.iter_mut() {
            if urls.iter().any(|u| u == &url_of(v)) { set_bool(v, "enabledExplore", on); }
        }
        self.src_save();
        self.message = format!("已{} {} 个书源的发现", if on { "开启" } else { "关闭" }, urls.len());
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_move_selected(&mut self, top: bool) {
        let urls = self.src_selected_urls();
        if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; return; }
        let mut picked: Vec<serde_json::Value> = Vec::new();
        let mut rest: Vec<serde_json::Value> = Vec::new();
        for v in self.sources.drain(..) {
            if urls.iter().any(|u| u == &url_of(&v)) { picked.push(v); } else { rest.push(v); }
        }
        if top { picked.extend(rest); self.sources = picked; } else { rest.extend(picked); self.sources = rest; }
        self.src_save();
        self.src_sort = 0;
        self.src_page = 0;
        self.message = format!("已将 {} 个书源{}", urls.len(), if top { "置顶" } else { "置底" });
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_export(&mut self, urls: Option<Vec<String>>, name: &str) {
        let list: Vec<serde_json::Value> = match urls {
            Some(u) => self.sources.iter().filter(|v| u.iter().any(|x| x == &url_of(v))).cloned().collect(),
            None => self.sources.clone(),
        };
        let dir = "/mnt/us/legado-kindle/import/booksources";
        let _ = fs::create_dir_all(dir);
        let path = format!("{}/{}", dir, name);
        match serde_json::to_string_pretty(&list) {
            Ok(s) => match fs::write(&path, s) {
                Ok(_) => self.message = format!("已导出 {} 个书源到 {}", list.len(), path),
                Err(e) => self.message = format!("导出失败：{}", e),
            },
            Err(e) => self.message = format!("导出失败：{}", e),
        }
        self.src_sheet = None;
        self.flash = true;
    }
    fn src_begin_group_input(&mut self, ctx: u8, old: &str) {
        self.src_group_ctx = ctx;
        self.src_group_old = old.to_string();
        self.ime.clear();
        self.ime.ascii = false;
        if ctx == 1 { self.ime.set_text(old); }
        self.open_keyboard(KeyboardTarget::SourceGroup);
    }
    fn src_begin_batch_group(&mut self, add: bool) {
        if self.src_selected_urls().is_empty() {
            self.message = "请先勾选书源".to_string();
            self.src_sheet = None;
            self.flash = true;
            return;
        }
        self.src_sheet = None;
        self.src_begin_group_input(if add { 2 } else { 3 }, "");
    }
    pub(super) fn submit_source_group(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        let raw = self.ime.keyword();
        let names = split_groups(&raw);
        if names.is_empty() {
            self.message = "请输入分组名称".to_string();
            self.flash = true;
            return;
        }
        match self.src_group_ctx {
            1 => {
                let old = self.src_group_old.clone();
                if old == raw.trim() { self.keyboard.close(); self.flash = true; return; }
                let mut extra = self.src_extra_groups.clone();
                extra.retain(|g| g != &old);
                for g in &names { if !extra.contains(g) { extra.push(g.clone()); } }
                self.src_extra_groups = extra;
                for v in self.sources.iter_mut() {
                    if has_group(v, &old) {
                        let gs: Vec<String> = groups_of(v).into_iter().map(|g| if g == old { names[0].clone() } else { g }).collect();
                        set_groups(v, &gs);
                    }
                }
                if self.src_filter == SourceFilter::Group(old.clone()) { self.src_filter = SourceFilter::Group(names[0].clone()); }
                self.src_save();
                self.src_save_groups();
                self.message = format!("分组已重命名为 {}", names[0]);
            }
            2 => {
                let urls = self.src_selected_urls();
                if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.keyboard.close(); self.flash = true; return; }
                for v in self.sources.iter_mut() {
                    if urls.iter().any(|u| u == &url_of(v)) { add_groups(v, &names); }
                }
                for g in &names { if !self.src_extra_groups.contains(g) { self.src_extra_groups.push(g.clone()); } }
                self.src_save();
                self.src_save_groups();
                self.message = format!("已把 {} 个书源加入分组 {}", urls.len(), names.join("、"));
            }
            3 => {
                let urls = self.src_selected_urls();
                if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.keyboard.close(); self.flash = true; return; }
                for v in self.sources.iter_mut() {
                    if urls.iter().any(|u| u == &url_of(v)) { remove_groups(v, &names); }
                }
                self.src_save();
                self.message = format!("已从 {} 个书源移出分组 {}", urls.len(), names.join("、"));
            }
            _ => {
                for g in &names { if !self.src_extra_groups.contains(g) { self.src_extra_groups.push(g.clone()); } }
                self.src_save_groups();
                self.message = format!("已新增分组 {}", names.join("、"));
            }
        }
        self.ime.clear();
        self.keyboard.close();
        self.flash = true;
    }
    pub(super) fn delete_source_by_url(&mut self, url: &str) {
        let name = self.sources.iter().find(|v| url_of(v) == url).map(|v| name_of(v)).unwrap_or_default();
        self.sources.retain(|v| url_of(v) != url);
        self.src_select.remove(url);
        if self.src_more.as_deref() == Some(url) { self.src_more = None; }
        self.src_save();
        self.message = format!("已删除书源 {}", truncate(&name, 16));
        self.flash = true;
    }
    pub(super) fn delete_selected_sources(&mut self) {
        let urls = self.src_selected_urls();
        if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; return; }
        self.sources.retain(|v| !urls.iter().any(|u| u == &url_of(v)));
        self.src_select.clear();
        self.src_save();
        self.message = format!("已删除 {} 个书源", urls.len());
        self.src_sheet = None;
        self.flash = true;
    }
    pub(super) fn delete_source_group(&mut self, g: &str) {
        self.src_extra_groups.retain(|x| x != g);
        for v in self.sources.iter_mut() {
            if has_group(v, g) { let rem = vec![g.to_string()]; remove_groups(v, &rem); }
        }
        if self.src_filter == SourceFilter::Group(g.to_string()) { self.src_filter = SourceFilter::All; }
        self.src_save();
        self.src_save_groups();
        self.message = format!("已删除分组 {}", g);
        self.flash = true;
    }
    fn open_source_groups(&mut self) {
        self.src_group_page = 0;
        self.message.clear();
        self.screen = Screen::SourceGroups;
        self.flash = true;
    }
    fn src_sort_label(&self) -> String {
        format!("{} {}", SR_SORT_NAMES[(self.src_sort as usize).min(6)], if self.src_sort_asc { "↑" } else { "↓" })
    }
    fn src_filter_label(&self) -> String {
        match &self.src_filter {
            SourceFilter::All => "全部".to_string(),
            SourceFilter::Enabled => "启用".to_string(),
            SourceFilter::Disabled => "禁用".to_string(),
            SourceFilter::Login => "需登录".to_string(),
            SourceFilter::NoGroup => "未分组".to_string(),
            SourceFilter::Explore => "有发现".to_string(),
            SourceFilter::CheckFailed => "校验失败".to_string(),
            SourceFilter::Group(g) => g.clone(),
        }
    }
    fn draw_src_tag(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, dark: bool, font_size: u32) -> i32 {
        let tw = self.ui_font.text_width(text, font_size) as i32;
        let w = tw + 22;
        let h = (self.ui_font.line_height(font_size) + 10).max(30);
        if dark {
            canvas.fill_round_rect(x, y, w, h, h / 2, 0);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, text, font_size, 255);
        } else {
            canvas.fill_round_rect(x, y, w, h, h / 2, 255);
            canvas.stroke_round_rect(x, y, w, h, h / 2, 2.0, G_BORDER_SOFT);
            self.ui_font.draw_text_box_centered(canvas, x, y, w, h, text, font_size, G_MUTED);
        }
        w
    }
    /// 书源行内小标签：style 0 白底描边 / 1 黑底白字 / 2 浅灰
    fn draw_src_row_tag(&mut self, canvas: &mut Canvas, x: i32, y: i32, text: &str, style: u8) -> i32 {
        let tw = self.ui_ink_width(text, FS_META);
        let w = tw + 24;
        let h = self.src_tag_h();
        match style {
            1 => {
                canvas.fill_round_rect(x, y, w, h, h / 2, 0);
                self.draw_centered_text(canvas, x, y, w, h, text, FS_META, 255);
            }
            2 => {
                canvas.fill_round_rect(x, y, w, h, h / 2, G_SURFACE_ALT);
                canvas.stroke_round_rect(x, y, w, h, h / 2, 2.0, 224);
                self.draw_centered_text(canvas, x, y, w, h, text, FS_META, G_MUTED);
            }
            _ => {
                canvas.fill_round_rect(x, y, w, h, h / 2, 255);
                canvas.stroke_round_rect(x, y, w, h, h / 2, 2.0, G_BORDER_SOFT);
                self.draw_centered_text(canvas, x, y, w, h, text, FS_META, G_MUTED);
            }
        }
        w
    }
    fn src_pager_x(&mut self, pages: usize) -> (i32, i32, i32) {
        let pages = pages.max(1);
        let cur = self.src_page.min(pages - 1) + 1;
        let label = format!("第 {} / {} 页", cur, pages);
        let tw = self.ui_ink_width(&label, FS_BODY);
        let next_x = SR_MAIN_X + SR_MAIN_W - 54;
        let info_x = next_x - 14 - tw;
        let prev_x = info_x - 14 - 54;
        (prev_x, info_x, next_x)
    }
    fn draw_src_pager_btn(&self, canvas: &mut Canvas, x: i32, y: i32, right: bool, enabled: bool) {
        let (w, h, r) = (54, 54, 10);
        if enabled {
            canvas.fill_round_rect(x, y, w, h, r, 255);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER);
        } else {
            canvas.fill_round_rect(x, y, w, h, r, G_SURFACE_ALT);
            canvas.stroke_round_rect(x, y, w, h, r, 2.0, G_BORDER_SOFT);
        }
        let icon = if right { Icon::ChevronRight } else { Icon::ChevronLeft };
        draw_icon(canvas, icon, x + (w - 26) / 2, y + (h - 26) / 2, 26, if enabled { G_INK } else { G_BORDER });
    }
    fn draw_src_switch(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        // 胶囊开关统一尺寸 92×48，与设置页 / 排版面板一致
        self.draw_toggle_switch(canvas, x, y, on);
    }
    fn draw_src_checkbox(&self, canvas: &mut Canvas, x: i32, y: i32, on: bool) {
        if on {
            canvas.fill_round_rect(x, y, 38, 38, 8, 0);
            draw_icon(canvas, Icon::Check, x + 6, y + 6, 26, 255);
        } else {
            canvas.stroke_round_rect(x, y, 38, 38, 8, 3.0, G_BORDER);
        }
    }

    fn back_to_sources(&mut self) {
        self.sources = self.store.load_sources();
        self.src_extra_groups = load_extra_groups(&self.store.dir);
        self.src_sheet = None;
        self.src_more = None;
        self.message.clear();
        self.screen = Screen::Sources;
        self.flash = true;
    }

    fn src_tag_h(&self) -> i32 {
        (self.ui_line_box(FS_META).height + 10).max(34)
    }

    fn src_sheet_btn_h(&self) -> i32 {
        (self.ui_line_box(FS_CONTROL).height + 20).max(78)
    }

    fn src_sheet_geom(&self, y: i32, rows: usize) -> (i32, i32, i32, i32, i32) {
        let lb_title = self.ui_line_box(FS_TITLE);
        let btn_h = self.src_sheet_btn_h();
        let step = btn_h + 8;
        let pad = 20i32;
        let title_cy = y + pad + lb_title.height / 2;
        let first_y = y + pad + lb_title.height + 12;
        let h = pad + lb_title.height + 12 + rows as i32 * step - 8 + pad;
        (h, title_cy, first_y, btn_h, step)
    }

    fn src_bottom_btn_rects(&mut self) -> (i32, i32, i32, i32) {
        let w1 = (self.ui_ink_width("导入书源", FS_CONTROL) + 48).max(204);
        let w2 = (self.ui_ink_width("＋ 新建书源", FS_CONTROL) + 48).max(204);
        let gap = 16i32;
        let right = SR_MAIN_X + SR_MAIN_W;
        let new_x = right - w2;
        let import_x = (new_x - gap - w1).max(332);
        (import_x, w1, new_x, w2)
    }

    pub(super) fn render_sources(&mut self, canvas: &mut Canvas) {
        let total = self.sources.len();
        let enabled = self.sources.iter().filter(|s| sb(s, "enabled", true)).count();
        let filtered = self.src_filtered_indices();
        let pages = ((filtered.len() + SR_ROWS - 1) / SR_ROWS).max(1);
        if self.src_page >= pages { self.src_page = pages - 1; }
        let page = self.src_page;
        let meta = if self.src_select.is_empty() {
            format!("{} 启用 / {} 个", enabled, total)
        } else {
            format!("已选 {} 项", self.src_select.len())
        };
        self.render_header(canvas, "书源管理", &meta);

        // ===== 左侧筛选/分组栏 =====
        canvas.fill_rect(0, 110, SR_SIDE_W, 1466, 244);
        canvas.fill_rect(SR_SIDE_W - 2, 110, 2, 1466, G_BORDER_SOFT);
        let filters: [(SourceFilter, &str); SR_FILTER_N] = [
            (SourceFilter::All, "全部"), (SourceFilter::Enabled, "启用"), (SourceFilter::Disabled, "禁用"),
            (SourceFilter::Login, "需要登录"), (SourceFilter::NoGroup, "未分组"), (SourceFilter::Explore, "有发现"),
            (SourceFilter::CheckFailed, "校验失败"),
        ];
        let lb_sec_s = self.ui_line_box(FS_META);
        for (i, (f, label)) in filters.iter().enumerate() {
            let y = SR_FILTER_Y0 + i as i32 * SR_FILTER_STEP;
            let on = self.src_filter == *f;
            if on { canvas.fill_rect(0, y, SR_SIDE_W, 86, 0); }
            let col = if on { 255 } else { G_INK };
            self.ui_draw_text_ink(canvas, 32, y + 43, label, FS_BODY, col);
            let cnt = self.src_count_for(f).to_string();
            self.ui_draw_text_ink_right(canvas, SR_SIDE_W - 28, y + 43, &cnt, FS_META, if on { 225 } else { G_MUTED });
        }
        canvas.fill_rect(24, 766, SR_SIDE_W - 48, 2, G_SUNK);
        self.ui_draw_text_ink(canvas, 32, 780 + lb_sec_s.height / 2, "分组", FS_META, G_MUTED);
        let group_y0 = 780 + lb_sec_s.height + 10;
        let groups = self.src_all_groups();
        let max_groups = SR_GROUP_MAX;
        let show = groups.len().min(max_groups);
        for i in 0..show {
            let g = &groups[i];
            let y = group_y0 + i as i32 * 86;
            let on = self.src_filter == SourceFilter::Group(g.clone());
            if on { canvas.fill_rect(0, y, SR_SIDE_W, 86, 0); }
            let col = if on { 255 } else { G_INK };
            let label = self.ui_fit_text(g, FS_BODY, 190);
            self.ui_draw_text_ink(canvas, 32, y + 43, &label, FS_BODY, col);
            let cnt = self.src_count_for(&SourceFilter::Group(g.clone())).to_string();
            self.ui_draw_text_ink_right(canvas, SR_SIDE_W - 28, y + 43, &cnt, FS_META, if on { 225 } else { G_MUTED });
        }
        if groups.len() > max_groups {
            let y = group_y0 + max_groups as i32 * 86;
            self.ui_draw_text_ink(canvas, 32, y + 43, "更多分组…", FS_META, G_MUTED);
        }
        self.ui_draw_text_ink(canvas, 32, 1520, "管理分组…", FS_CONTROL, G_MUTED);

        // ===== 搜索框 =====
        let editing_search = self.keyboard.open && self.keyboard_target == KeyboardTarget::SourceSearch;
        draw_ui_card(canvas, SR_MAIN_X, 112, SR_MAIN_W, 84, if editing_search { G_INK } else { G_BORDER_SOFT }, if editing_search { 3.0 } else { 2.0 });
        draw_icon(canvas, Icon::Search, 364, 138, 32, G_MUTED);
        let shown_search = if editing_search { self.ime.display() } else { self.src_search.clone() };
        if shown_search.trim().is_empty() {
            self.ui_draw_text_ink(canvas, 412, 154, "搜索书源名称 / 网址 / 分组", FS_BODY, 119);
            if editing_search { self.ui_draw_input_text(canvas, 412, 154, "", 0, FS_CONTROL, 650, G_INK); }
        } else {
            if editing_search {
                let cur = self.ime.display_cursor();
                self.ui_draw_input_text(canvas, 412, 154, &shown_search, cur, FS_CONTROL, 650, G_INK);
            } else {
                let shown = self.ui_fit_text(&shown_search, FS_BODY, 650);
                self.ui_draw_text_ink(canvas, 412, 154, &shown, FS_BODY, G_INK);
            }
            self.ui_draw_text_ink_right(canvas, SR_MAIN_X + SR_MAIN_W - 24, 154, "清除", FS_META, G_MUTED);
        }

        // ===== 排序（分组筛选在左栏，批量由勾选触发） =====
        self.draw_button(canvas, SR_MAIN_X, 212, 280, 76, &format!("排序：{}", self.src_sort_label()), FS_CONTROL, false);
        self.ui_draw_text_ink(canvas, 648, 250, &format!("共 {} 个 · 启用 {}", total, enabled), FS_META, G_MUTED);

        // ===== 书源列表 =====
        if filtered.is_empty() {
            let (t, s) = if total == 0 {
                ("书源列表为空", "点菜单「本地导入」浏览 /mnt/us 选择书源文件\n也可把书源 JSON 放到 /mnt/us/legado-kindle/import/booksources")
            } else {
                ("没有找到书源", "调整搜索关键词或左侧筛选条件")
            };
            self.draw_empty_state(canvas, SR_MAIN_X, SR_ROW_Y0, SR_MAIN_W, 1444 - SR_ROW_Y0, t, s, G_MUTED, G_MUTED_SOFT);
        } else {
            for i in 0..SR_ROWS {
                let idx = page * SR_ROWS + i;
                if idx >= filtered.len() { break; }
                let src_idx = filtered[idx];
                let v = self.sources[src_idx].clone();
                let url = url_of(&v);
                let name = name_of(&v);
                let grp = groups_of(&v);
                let on = sb(&v, "enabled", true);
                let exp_on = sb(&v, "enabledExplore", false);
                let exp = has_explore(&v);
                let login = has_login(&v);
                let chk = self.src_check.get(&url).cloned();
                let selected = self.src_select.contains(&url);
                let y = SR_ROW_Y0 + i as i32 * SR_ROW_STEP;
                if selected {
                    draw_ui_card(canvas, SR_MAIN_X, y, SR_MAIN_W, SR_ROW_H, G_INK, 3.0);
                } else {
                    draw_ui_card(canvas, SR_MAIN_X, y, SR_MAIN_W, SR_ROW_H, G_BORDER, 2.0);
                }
                let lb_body = self.ui_line_box(FS_BODY);
                let lb_sec = self.ui_line_box(FS_META);
                let lb_cap = self.ui_line_box(FS_META);
                let tag_h = self.src_tag_h();
                let msg_opt = chk.as_ref().map(|st| {
                    let msg = truncate(&st.msg, 40);
                    let col = if st.status == 3 { G_MUTED } else if st.status == 2 { G_INK2 } else { G_MUTED_SOFT };
                    (self.ui_fit_text(&msg, FS_META, 540), col)
                });
                let total3 = lb_body.height + 4 + lb_sec.height + 4 + lb_sec.height;
                let three = msg_opt.is_some() && total3 <= SR_ROW_H - 8;
                let row_cy = y + SR_ROW_H / 2;
                self.draw_src_checkbox(canvas, 362, row_cy - 19, selected);
                let main_x = 422;
                let name_fit = self.ui_fit_text(&name, FS_BODY, 250);
                let nw = self.ui_ink_width(&name_fit, FS_BODY);
                let (line2_text, line2_col) = if let Some((ref m, col)) = msg_opt {
                    if !three { (m.clone(), col) } else {
                        let url_fit = self.ui_fit_text(&url, FS_META, 540);
                        (url_fit, G_MUTED)
                    }
                } else {
                    let url_fit = self.ui_fit_text(&url, FS_META, 540);
                    (url_fit, G_MUTED)
                };
                let name_h = self.ui_ink_height(&name_fit, FS_BODY);
                let line2_h = self.ui_ink_height(&line2_text, FS_META);
                let line3_h = if three {
                    msg_opt.as_ref().map(|(m, _)| self.ui_ink_height(m, FS_META)).unwrap_or(0)
                } else { 0 };
                let gap2 = Self::UI_TEXT_PAIR_GAP;
                let total = name_h + gap2 + line2_h + if three { gap2 + line3_h } else { 0 };
                let top = y + ((SR_ROW_H - total) / 2).max(4);
                let name_cy = top + name_h / 2;
                self.ui_draw_text_ink(canvas, main_x, name_cy, &name_fit, FS_BODY, G_INK);
                let mut tx = main_x + nw + 10;
                let tag_cy = name_cy;
                let tag_y = tag_cy - tag_h / 2;
                let tag_max = SR_MAIN_X + SR_MAIN_W - 250;
                let (gtxt, gstyle) = if grp.is_empty() {
                    ("未分组".to_string(), 2u8)
                } else if grp.len() > 1 {
                    (format!("{} +{}", grp[0], grp.len() - 1), 0u8)
                } else {
                    (grp[0].clone(), 0u8)
                };
                if tx < tag_max {
                    let w_est = self.ui_ink_width(&gtxt, FS_META) + 24;
                    if tx + w_est <= tag_max {
                        tx += self.draw_src_row_tag(canvas, tx, tag_y, &gtxt, gstyle) + 8;
                    }
                }
                if exp && tx < tag_max {
                    let text = if exp_on { "发现 开" } else { "发现 关" };
                    let w_est = self.ui_ink_width(text, FS_META) + 24;
                    if tx + w_est <= tag_max {
                        tx += self.draw_src_row_tag(canvas, tx, tag_y, text, if exp_on { 1 } else { 2 }) + 8;
                    }
                }
                if login && tx < tag_max {
                    let w_est = self.ui_ink_width("需登录", FS_META) + 24;
                    if tx + w_est <= tag_max {
                        self.draw_src_row_tag(canvas, tx, tag_y, "需登录", 0);
                    }
                }
                let line2_cy = top + name_h + gap2 + line2_h / 2;
                self.ui_draw_text_ink(canvas, main_x, line2_cy, &line2_text, FS_META, line2_col);
                if three {
                    if let Some((ref m, col)) = msg_opt {
                        let line3_cy = top + name_h + gap2 + line2_h + gap2 + line3_h / 2;
                        self.ui_draw_text_ink(canvas, main_x, line3_cy, m, FS_META, col);
                    }
                }
                self.draw_src_switch(canvas, 956, row_cy - 24, on);
                for (bx, icon) in [(1060i32, Icon::Edit), (1132i32, Icon::More)] {
                    canvas.fill_round_rect(bx, row_cy - 27, 60, 54, 10, 255);
                    canvas.stroke_round_rect(bx, row_cy - 27, 60, 54, 10, 2.0, G_BORDER_SOFT);
                    draw_icon(canvas, icon, bx + 16, row_cy - 27 + 13, 28, G_INK);
                }
            }
        }

        // ===== 列表下方信息行 + 分页 =====
        canvas.fill_rect(SR_MAIN_X, 1452, SR_MAIN_W, 2, G_SUNK);
        let (prev_x, info_x, next_x) = self.src_pager_x(pages);
        let py = 1469;
        let pcy = 1496;
        let (hint, hint_col) = if self.message.is_empty() {
            (format!("勾选左侧方框进入批量操作 · 共 {} 个书源", filtered.len()), G_MUTED)
        } else {
            (truncate(&self.message, 64), G_INK2)
        };
        let hint_fit = self.ui_fit_text(&hint, FS_META, (info_x - 20 - SR_MAIN_X).max(120));
        self.ui_draw_text_ink(canvas, SR_MAIN_X, pcy, &hint_fit, FS_META, hint_col);
        self.draw_src_pager_btn(canvas, prev_x, py, false, page > 0);
        let pager_label = format!("第 {} / {} 页", page + 1, pages);
        self.ui_draw_text_ink(canvas, info_x, pcy, &pager_label, FS_BODY, G_INK2);
        self.draw_src_pager_btn(canvas, next_x, py, true, page + 1 < pages);

        // ===== 底部操作栏：未勾选=普通操作，勾选后=批量操作 =====
        if self.src_select.is_empty() {
            self.draw_bottom_back(canvas);
            let (ix, iw, nx, nw) = self.src_bottom_btn_rects();
            self.draw_button(canvas, ix, SR_BOTTOM_Y, iw, SR_BTN_H, "导入书源", FS_CONTROL, false);
            self.draw_button(canvas, nx, SR_BOTTOM_Y, nw, SR_BTN_H, "＋ 新建书源", FS_CONTROL, true);
        } else {
            let cnt = format!("已选 {} 项", self.src_select.len());
            self.ui_draw_text_ink(canvas, 56, SR_BOTTOM_Y + SR_BTN_H / 2, &cnt, FS_BODY, G_INK);
            self.draw_button(canvas, 316, SR_BOTTOM_Y, 150, SR_BTN_H, "全选", FS_CONTROL, false);
            self.draw_button(canvas, 476, SR_BOTTOM_Y, 130, SR_BTN_H, "启用", FS_CONTROL, false);
            self.draw_button(canvas, 616, SR_BOTTOM_Y, 130, SR_BTN_H, "禁用", FS_CONTROL, false);
            self.draw_button(canvas, 756, SR_BOTTOM_Y, 130, SR_BTN_H, "分组", FS_CONTROL, false);
            self.draw_button(canvas, 896, SR_BOTTOM_Y, 150, SR_BTN_H, "更多…", FS_CONTROL, false);
            self.draw_button(canvas, 1056, SR_BOTTOM_Y, 160, SR_BTN_H, "完成", FS_CONTROL, true);
        }

        if let Some(sheet) = self.src_sheet { self.render_source_sheet(canvas, sheet); }
        if let Some(url) = self.src_more.clone() { self.render_source_more(canvas, &url); }
    }

    fn render_source_sheet(&mut self, canvas: &mut Canvas, sheet: SourceSheet) {
        match sheet {
            SourceSheet::Sort => {
                let (x, y, w) = (SR_MAIN_X, 240, SR_MAIN_W);
                let rows = 9usize;
                let (h, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, rows);
                draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
                self.ui_draw_text_ink(canvas, x + 24, title_cy, "排序方式", FS_TITLE, G_INK);
                for i in 0..7 {
                    self.draw_button(canvas, x + 24, first_y + i as i32 * step, w - 48, btn_h, SR_SORT_NAMES[i], FS_CONTROL, self.src_sort as usize == i);
                }
                let asc_label = format!("顺序：{}", if self.src_sort_asc { "升序 ↑" } else { "降序 ↓" });
                self.draw_button(canvas, x + 24, first_y + 7 * step, w - 48, btn_h, &asc_label, FS_CONTROL, false);
                self.draw_button(canvas, x + 24, first_y + 8 * step, w - 48, btn_h, "关闭", FS_CONTROL, false);
            }
            SourceSheet::GroupPick => {
                let (x, y, w) = (SR_MAIN_X, 240, SR_MAIN_W);
                let groups = self.src_all_groups();
                let show = groups.len().min(8);
                let mut labels: Vec<(String, bool)> = Vec::new();
                labels.push(("全部".to_string(), self.src_filter == SourceFilter::All));
                labels.push(("未分组".to_string(), self.src_filter == SourceFilter::NoGroup));
                labels.push(("校验失败".to_string(), self.src_filter == SourceFilter::CheckFailed));
                for g in groups.iter().take(show) {
                    labels.push((format!("分组：{}", g), self.src_filter == SourceFilter::Group(g.clone())));
                }
                let rows = labels.len() + 2;
                let (h, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, rows);
                draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
                self.ui_draw_text_ink(canvas, x + 24, title_cy, "筛选分组", FS_TITLE, G_INK);
                for (i, (label, on)) in labels.iter().enumerate() {
                    let fit = self.ui_fit_text(label, FS_CONTROL, w - 48 - 24);
                    self.draw_button(canvas, x + 24, first_y + i as i32 * step, w - 48, btn_h, &fit, FS_CONTROL, *on);
                }
                let base = first_y + labels.len() as i32 * step;
                self.draw_button(canvas, x + 24, base, w - 48, btn_h, "管理分组…", FS_CONTROL, false);
                self.draw_button(canvas, x + 24, base + step, w - 48, btn_h, "关闭", FS_CONTROL, false);
            }
            SourceSheet::ImportMenu => {
                let (x, y, w) = (760, 240, 456);
                let (h, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, 4);
                draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
                self.ui_draw_text_ink(canvas, x + 24, title_cy, "导入 / 导出书源", FS_TITLE, G_INK);
                for (i, label) in ["本地导入", "在线导入", "导出全部书源", "关闭"].iter().enumerate() {
                    self.draw_button(canvas, x + 24, first_y + i as i32 * step, w - 48, btn_h, label, FS_CONTROL, i == 0);
                }
            }
            SourceSheet::BatchGroup => {
                let (x, y, w) = (760, 240, 456);
                let (h, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, 4);
                draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
                let title = format!("批量分组 · 已选 {} 项", self.src_select.len());
                let tf = self.ui_fit_text(&title, FS_TITLE, w - 48);
                self.ui_draw_text_ink(canvas, x + 24, title_cy, &tf, FS_TITLE, G_INK);
                for (i, label) in ["加入分组", "移出分组", "管理分组…", "关闭"].iter().enumerate() {
                    self.draw_button(canvas, x + 24, first_y + i as i32 * step, w - 48, btn_h, label, FS_CONTROL, i == 3);
                }
            }
            SourceSheet::Batch => {
                let (x, _, w) = (SR_MAIN_X, 0, SR_MAIN_W);
                let (h, _, _, _, _) = self.src_sheet_geom(0, 8);
                let y = SR_BOTTOM_Y - SR_BATCH_POPUP_GAP - h;
                let (_, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, 8);
                draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
                let title = format!("批量操作 · 已选 {} 项", self.src_select.len());
                self.ui_draw_text_ink(canvas, x + 24, title_cy, &title, FS_TITLE, G_INK);
                for (i, label) in SR_BATCH_ACTIONS.iter().enumerate() {
                    let col = (i % 2) as i32;
                    let row = (i / 2) as i32;
                    let bx = x + 24 + col * 420;
                    let by = first_y + row * step;
                    self.draw_button(canvas, bx, by, 404, btn_h, label, FS_CONTROL, i == 15);
                }
            }
        }
    }

    fn render_source_more(&mut self, canvas: &mut Canvas, url: &str) {
        let actions = self.src_item_actions(url);
        let (x, y, w) = (760, 280, 456);
        let rows = actions.len();
        let (h, title_cy, first_y, btn_h, step) = self.src_sheet_geom(y, rows);
        draw_ui_card(canvas, x, y, w, h, G_BORDER, 3.0);
        let name = self.sources.iter().find(|v| url_of(v) == url).map(name_of).unwrap_or_else(|| "书源操作".to_string());
        let tf = self.ui_fit_text(&truncate(&name, 14), FS_TITLE, w - 48);
        self.ui_draw_text_ink(canvas, x + 24, title_cy, &tf, FS_TITLE, G_INK);
        for (i, (_, label)) in actions.iter().enumerate() {
            let active = label == "取消";
            self.draw_button(canvas, x + 24, first_y + i as i32 * step, w - 48, btn_h, label, FS_CONTROL, active);
        }
    }

    fn src_item_actions(&self, url: &str) -> Vec<(u8, String)> {
        let v = match self.sources.iter().find(|v| url_of(v) == url) { Some(v) => v, None => return vec![(0, "取消".to_string())] };
        let mut a = vec![(1, "置顶".to_string()), (2, "置底".to_string())];
        if has_login(v) { a.push((3, "登录".to_string())); }
        a.push((4, "搜索".to_string()));
        a.push((5, "调试".to_string()));
        if has_explore(v) {
            a.push((7, if sb(v, "enabledExplore", false) { "关闭发现".to_string() } else { "开启发现".to_string() }));
        }
        a.push((6, "删除".to_string()));
        a.push((0, "取消".to_string()));
        a
    }

    fn src_batch_action(&mut self, a: u8) {
        match a {
            0 => { let f = self.src_filtered_indices(); self.src_select_all(&f); }
            1 => { let f = self.src_filtered_indices(); self.src_select_invert(&f); }
            2 => { let f = self.src_filtered_indices(); self.src_select_range(&f); }
            3 => self.src_set_selected_enabled(true),
            4 => self.src_set_selected_enabled(false),
            5 => self.src_begin_batch_group(true),
            6 => self.src_begin_batch_group(false),
            7 => self.src_set_selected_explore(true),
            8 => self.src_set_selected_explore(false),
            9 => self.src_move_selected(true),
            10 => self.src_move_selected(false),
            11 => {
                let u = self.src_selected_urls();
                if u.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; }
                else { self.src_export(Some(u), "export_bookSource.json"); }
            }
            12 => {
                let u = self.src_selected_urls();
                if u.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; }
                else { self.src_export(Some(u), "share_bookSource.json"); }
            }
            13 => {
                let u = self.src_selected_urls();
                if u.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; }
                else {
                    self.src_sheet = None;
                    self.ime.clear();
                    self.ime.ascii = false;
                    self.ime.set_text(self.src_check_keyword.clone());
                    self.open_keyboard(KeyboardTarget::SourceCheckKey);
                }
            }
            14 => {
                let u = self.src_selected_urls();
                if u.is_empty() { self.message = "请先勾选书源".to_string(); self.src_sheet = None; self.flash = true; }
                else {
                    self.src_sheet = None;
                    self.dialog = Some(Dialog {
                        text: format!("删除选中的 {} 个书源？", u.len()),
                        detail: "从本地书源列表移除，删除后不可恢复".to_string(),
                        action: DialogAction::DeleteSourceSelected,
                    });
                    self.flash = true;
                }
            }
            15 => { self.src_sheet = None; self.flash = true; }
            _ => {}
        }
    }

    fn src_move_url(&mut self, url: &str, top: bool) {
        let mut picked: Option<serde_json::Value> = None;
        let mut rest: Vec<serde_json::Value> = Vec::new();
        for v in self.sources.drain(..) {
            if picked.is_none() && url_of(&v) == url { picked = Some(v); } else { rest.push(v); }
        }
        if let Some(p) = picked {
            if top { rest.insert(0, p); } else { rest.push(p); }
            self.sources = rest;
            self.src_save();
            self.src_sort = 0;
            self.src_page = 0;
            self.message = format!("已{}", if top { "置顶" } else { "置底" });
        }
        self.src_more = None;
        self.flash = true;
    }

    fn src_item_action(&mut self, url: &str, action: u8) {
        match action {
            1 => self.src_move_url(url, true),
            2 => self.src_move_url(url, false),
            3 => { self.src_more = None; self.open_source_login(url, Screen::Sources); }
            4 => {
                self.src_more = None;
                self.search_scope_url = Some(url.to_string());
                self.search_keyword.clear();
                self.ime.clear();
                self.screen = Screen::Search;
                self.open_keyboard(KeyboardTarget::Search);
                self.message = "输入关键词搜索该书源".to_string();
                self.flash = true;
            }
            5 => { self.src_more = None; self.open_source_debug(url); }
            6 => {
                self.src_more = None;
                let name = self.sources.iter().find(|v| url_of(v) == url).map(name_of).unwrap_or_default();
                self.dialog = Some(Dialog {
                    text: format!("删除书源 {}？", truncate(&name, 16)),
                    detail: "从本地书源列表移除".to_string(),
                    action: DialogAction::DeleteSourceByUrl(url.to_string()),
                });
                self.flash = true;
            }
            7 => {
                let mut new_state = false;
                if let Some(v) = self.sources.iter_mut().find(|v| url_of(v) == url) {
                    new_state = !sb(v, "enabledExplore", false);
                    set_bool(v, "enabledExplore", new_state);
                }
                self.src_save();
                self.src_more = None;
                self.message = format!("发现已{}", if new_state { "开启" } else { "关闭" });
                self.flash = true;
            }
            _ => { self.src_more = None; self.flash = true; }
        }
    }

    pub(super) fn tap_sources(&mut self, x: i32, y: i32) {
        // 弹层优先
        if let Some(sheet) = self.src_sheet {
            match sheet {
                SourceSheet::Sort => {
                    let (px, py, pw) = (SR_MAIN_X, 240, SR_MAIN_W);
                    let (h, _, first_y, _, step) = self.src_sheet_geom(py, 9);
                    if x >= px && x < px + pw && y >= py && y < py + h {
                        if y >= first_y {
                            let row = ((y - first_y) / step) as usize;
                            if row < 7 { self.src_sort = row as u8; self.src_page = 0; self.src_sheet = None; }
                            else if row == 7 { self.src_sort_asc = !self.src_sort_asc; self.src_page = 0; self.src_sheet = None; }
                            else { self.src_sheet = None; }
                        } else { self.src_sheet = None; }
                    } else { self.src_sheet = None; }
                    self.flash = true;
                    return;
                }
                SourceSheet::GroupPick => {
                    let (px, py, pw) = (SR_MAIN_X, 240, SR_MAIN_W);
                    let groups = self.src_all_groups();
                    let show = groups.len().min(8);
                    let rows = 3 + show + 2;
                    let (h, _, first_y, _, step) = self.src_sheet_geom(py, rows);
                    if x >= px && x < px + pw && y >= py && y < py + h {
                        if y >= first_y {
                            let row = ((y - first_y) / step) as usize;
                            if row == 0 { self.src_set_filter(SourceFilter::All); }
                            else if row == 1 { self.src_set_filter(SourceFilter::NoGroup); }
                            else if row == 2 { self.src_set_filter(SourceFilter::CheckFailed); }
                            else if row < 3 + show { self.src_set_filter(SourceFilter::Group(groups[row - 3].clone())); }
                            else if row == 3 + show { self.src_sheet = None; self.open_source_groups(); }
                            else { self.src_sheet = None; self.flash = true; }
                        } else { self.src_sheet = None; self.flash = true; }
                    } else { self.src_sheet = None; self.flash = true; }
                    return;
                }
                SourceSheet::ImportMenu => {
                    let (px, py, pw) = (760, 240, 456);
                    let (h, _, first_y, _, step) = self.src_sheet_geom(py, 4);
                    if x >= px && x < px + pw && y >= py && y < py + h {
                        let row = if y >= first_y { ((y - first_y) / step) as usize } else { 99 };
                        self.src_sheet = None;
                        match row {
                            0 => self.open_file_picker(PickKind::Source, Screen::Sources),
                            1 => { self.ime.clear(); self.ime.ascii = true; self.open_keyboard(KeyboardTarget::SourceUrl); }
                            2 => self.src_export(None, "export_all_bookSource.json"),
                            _ => { self.flash = true; }
                        }
                    } else { self.src_sheet = None; self.flash = true; }
                    return;
                }
                SourceSheet::Batch => {
                    let (px, _, pw) = (SR_MAIN_X, 0, SR_MAIN_W);
                    let (h, _, _, _, _) = self.src_sheet_geom(0, 8);
                    let py = SR_BOTTOM_Y - SR_BATCH_POPUP_GAP - h;
                    let (_, _, first_y, _, step) = self.src_sheet_geom(py, 8);
                    if x >= px && x < px + pw && y >= py && y < py + h {
                        if y >= first_y {
                            let row = ((y - first_y) / step) as usize;
                            let col = if x >= px + 24 + 420 { 1usize } else if x >= px + 24 { 0usize } else { return; };
                            if row < 8 { self.src_batch_action((row * 2 + col) as u8); }
                        }
                    } else { self.src_sheet = None; self.flash = true; }
                    return;
                }
                SourceSheet::BatchGroup => {
                    let (px, py, pw) = (760, 240, 456);
                    let (h, _, first_y, _, step) = self.src_sheet_geom(py, 4);
                    if x >= px && x < px + pw && y >= py && y < py + h {
                        let row = if y >= first_y { ((y - first_y) / step) as usize } else { 99 };
                        match row {
                            0 => self.src_begin_batch_group(true),
                            1 => self.src_begin_batch_group(false),
                            2 => { self.src_sheet = None; self.open_source_groups(); }
                            _ => { self.src_sheet = None; self.flash = true; }
                        }
                    } else { self.src_sheet = None; self.flash = true; }
                    return;
                }
            }
        }
        if let Some(url) = self.src_more.clone() {
            let actions = self.src_item_actions(&url);
            let (px, py, pw) = (760, 280, 456);
            let (h, _, first_y, _, step) = self.src_sheet_geom(py, actions.len());
            if x >= px && x < px + pw && y >= py && y < py + h {
                if y >= first_y {
                    let row = ((y - first_y) / step) as usize;
                    if row < actions.len() { let (a, _) = actions[row]; self.src_item_action(&url, a); }
                }
            } else { self.src_more = None; self.flash = true; }
            return;
        }
        // 底部返回（勾选后的批量栏不显示返回按钮）
        if self.src_select.is_empty() && self.bottom_back_hit(x, y) { self.screen = Screen::Settings; self.flash = true; return; }
        // 左侧筛选 / 分组
        if x < SR_SIDE_W {
            for i in 0..SR_FILTER_N {
                let y0 = SR_FILTER_Y0 + i as i32 * SR_FILTER_STEP;
                if y >= y0 && y < y0 + 86 {
                    let f = match i { 0 => SourceFilter::All, 1 => SourceFilter::Enabled, 2 => SourceFilter::Disabled, 3 => SourceFilter::Login, 4 => SourceFilter::NoGroup, 5 => SourceFilter::Explore, _ => SourceFilter::CheckFailed };
                    self.src_set_filter(f);
                    return;
                }
            }
            let groups = self.src_all_groups();
            let max_groups = SR_GROUP_MAX;
            let show = groups.len().min(max_groups);
            let group_y0 = 780 + self.ui_line_box(FS_META).height + 10;
            for i in 0..show {
                let y0 = group_y0 + i as i32 * 86;
                if y >= y0 && y < y0 + 86 { self.src_set_filter(SourceFilter::Group(groups[i].clone())); return; }
            }
            if groups.len() > max_groups {
                let y0 = group_y0 + max_groups as i32 * 86;
                if y >= y0 && y < y0 + 86 { self.open_source_groups(); return; }
            }
            if y >= 1470 && y < 1560 { self.open_source_groups(); return; }
            return;
        }
        // 搜索框
        if y >= 112 && y < 196 && x >= SR_MAIN_X && x < SR_MAIN_X + SR_MAIN_W {
            if x >= SR_MAIN_X + SR_MAIN_W - 140 && !self.src_search.is_empty() {
                self.src_search.clear();
                self.src_page = 0;
                self.message.clear();
                self.flash = true;
            } else {
                self.ime.clear();
                self.ime.set_text(self.src_search.clone());
                self.ime.ascii = false;
                self.open_keyboard(KeyboardTarget::SourceSearch);
            }
            return;
        }
        // 排序按钮
        if y >= 212 && y < 288 && x >= SR_MAIN_X && x < SR_MAIN_X + 280 {
            self.src_sheet = Some(SourceSheet::Sort);
            self.flash = true;
            return;
        }
        // 列表行
        if y >= SR_ROW_Y0 && y < SR_ROW_Y0 + SR_ROWS as i32 * SR_ROW_STEP && x >= SR_MAIN_X && x < SR_MAIN_X + SR_MAIN_W {
            let i = ((y - SR_ROW_Y0) / SR_ROW_STEP) as usize;
            let ry = SR_ROW_Y0 + i as i32 * SR_ROW_STEP;
            if i < SR_ROWS && y < ry + SR_ROW_H {
                let filtered = self.src_filtered_indices();
                let idx = self.src_page * SR_ROWS + i;
                if let Some(&src_idx) = filtered.get(idx) {
                    let url = url_of(&self.sources[src_idx]);
                    if x >= 352 && x < 416 {
                        self.src_toggle_select(&url);
                    } else if x >= 944 && x < 1052 {
                        let mut cur = true;
                        if let Some(v) = self.sources.get_mut(src_idx) { cur = sb(v, "enabled", true); set_bool(v, "enabled", !cur); }
                        self.src_save();
                        self.message = format!("已{}书源", if cur { "停用" } else { "启用" });
                        self.flash = true;
                    } else if x >= 1052 && x < 1126 {
                        self.open_source_edit(Some(&url));
                    } else if x >= 1126 && x < 1204 {
                        self.src_more = Some(url);
                        self.flash = true;
                    } else {
                        self.open_source_edit(Some(&url));
                    }
                }
                return;
            }
        }
        // 列表下方分页
        if y >= 1466 && y < 1526 && x >= SR_MAIN_X && x < SR_MAIN_X + SR_MAIN_W {
            let filtered = self.src_filtered_indices();
            let pages = ((filtered.len() + SR_ROWS - 1) / SR_ROWS).max(1);
            let (prev_x, _, next_x) = self.src_pager_x(pages);
            let py = 1469;
            if y >= py && y < py + 54 {
                if x >= prev_x && x < prev_x + 54 {
                    if self.src_page > 0 { self.src_page -= 1; self.message.clear(); self.flash = true; }
                    return;
                }
                if x >= next_x && x < next_x + 54 {
                    if self.src_page + 1 < pages { self.src_page += 1; self.message.clear(); self.flash = true; }
                    return;
                }
            }
            return;
        }
        // 底部操作栏
        if y >= SR_BOTTOM_Y && y < SR_BOTTOM_Y + SR_BTN_H {
            if self.src_select.is_empty() {
                let (ix, iw, nx, nw) = self.src_bottom_btn_rects();
                if x >= ix && x < ix + iw { self.src_sheet = Some(SourceSheet::ImportMenu); self.flash = true; }
                else if x >= nx && x < nx + nw { self.open_source_edit(None); }
            } else {
                if x >= 316 && x < 466 { self.src_select_page_all(); }
                else if x >= 476 && x < 606 { self.src_set_selected_enabled(true); }
                else if x >= 616 && x < 746 { self.src_set_selected_enabled(false); }
                else if x >= 756 && x < 886 { self.src_sheet = Some(SourceSheet::BatchGroup); self.flash = true; }
                else if x >= 896 && x < 1046 { self.src_sheet = Some(SourceSheet::Batch); self.flash = true; }
                else if x >= 1056 && x < 1216 { self.src_select.clear(); self.src_sheet = None; self.src_more = None; self.message.clear(); self.flash = true; }
            }
        }
    }

    pub(super) fn tap_source_longpress(&mut self, x: i32, y: i32) {
        if self.src_sheet.is_some() || self.src_more.is_some() { return; }
        if x >= SR_MAIN_X && x < SR_MAIN_X + SR_MAIN_W && y >= SR_ROW_Y0 && y < SR_ROW_Y0 + SR_ROWS as i32 * SR_ROW_STEP {
            let i = ((y - SR_ROW_Y0) / SR_ROW_STEP) as usize;
            let ry = SR_ROW_Y0 + i as i32 * SR_ROW_STEP;
            if i < SR_ROWS && y < ry + SR_ROW_H {
                let filtered = self.src_filtered_indices();
                let idx = self.src_page * SR_ROWS + i;
                if let Some(&src_idx) = filtered.get(idx) {
                    let url = url_of(&self.sources[src_idx]);
                    self.src_toggle_select(&url);
                }
            }
        }
    }

    pub(super) fn submit_source_search(&mut self) {
        if !self.ime.pinyin.is_empty() {
            self.message = "请先选择候选字".to_string();
            self.flash = true;
            return;
        }
        self.src_search = self.ime.keyword();
        self.src_page = 0;
        self.ime.clear();
        self.keyboard.close();
        self.message.clear();
        self.flash = true;
    }

    // ===== 分组管理页 =====
    pub(super) fn render_source_groups(&mut self, canvas: &mut Canvas) {
        let groups = self.src_all_groups();
        let meta = format!("{} 个分组", groups.len());
        self.render_header(canvas, "分组管理", &meta);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_META);
        let lb_ctl = self.ui_line_box(FS_CONTROL);
        let top_btn_h = (lb_ctl.height + 20).max(76);
        self.draw_button(canvas, 56, 112, 240, top_btn_h, "＋ 新增分组", FS_CONTROL, true);
        self.ui_draw_text_ink(canvas, 320, 112 + top_btn_h / 2, "点分组可重命名，右侧按钮可删除", FS_CONTROL, G_MUTED);
        let row_h = (lb_item.height + 4 + lb_sec.height + 16).max(100);
        let step = row_h + 12;
        let list_top = 212;
        let pages = ((groups.len() + SR_GROUP_PER_PAGE - 1) / SR_GROUP_PER_PAGE).max(1);
        if self.src_group_page >= pages { self.src_group_page = pages - 1; }
        if groups.is_empty() {
            self.draw_empty_state(canvas, 56, list_top, SCREEN_W as i32 - 112, (1560 - list_top) as i32, "暂无分组", "点击上方「新增分组」创建分组，或在书源编辑中填写分组", G_MUTED, G_MUTED_SOFT);
        } else {
            let del_w = 150i32;
            let btn_h = (lb_ctl.height + 16).max(64);
            let del_x = sw() - 56 - 20 - del_w;
            for i in 0..SR_GROUP_PER_PAGE {
                let idx = self.src_group_page * SR_GROUP_PER_PAGE + i;
                if idx >= groups.len() { break; }
                let g = &groups[idx];
                let y = list_top + i as i32 * step;
                draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, row_h, G_BORDER, 2.0);
                let name_max = del_x - 24 - 84;
                let name = self.ui_fit_text(g, FS_ITEM_TITLE, name_max);
                let cnt = self.src_count_for(&SourceFilter::Group(g.clone()));
                let meta = format!("{} 个书源", cnt);
                self.ui_draw_pair_lines(canvas, 84, y, row_h, &name, FS_ITEM_TITLE, G_INK, &meta, FS_META, G_MUTED);
                let by = y + (row_h - btn_h) / 2;
                self.draw_button(canvas, del_x, by, del_w, btn_h, "删除", FS_CONTROL, false);
            }
        }
        let info = format!("第 {} / {} 页 · 共 {} 个分组", self.src_group_page + 1, pages, groups.len());
        self.draw_bottom_back(canvas);
        self.draw_bottom_info(canvas, &info, FS_BODY, G_MUTED, 316, 880, SR_BOTTOM_Y, SR_BTN_H);
        self.draw_button(canvas, 880, SR_BOTTOM_Y, 160, SR_BTN_H, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 1056, SR_BOTTOM_Y, 160, SR_BTN_H, "下一页", FS_CONTROL, false);
        if !self.message.is_empty() {
            let m = truncate(&self.message, 50);
            self.ui_draw_text_centered(canvas, 56, 1550, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
    }

    pub(super) fn tap_source_groups(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) { self.back_to_sources(); return; }
        let lb_ctl = self.ui_line_box(FS_CONTROL);
        let top_btn_h = (lb_ctl.height + 20).max(76);
        if y >= 112 && y < 112 + top_btn_h && x >= 56 && x < 296 { self.src_begin_group_input(0, ""); return; }
        let groups = self.src_all_groups();
        let pages = ((groups.len() + SR_GROUP_PER_PAGE - 1) / SR_GROUP_PER_PAGE).max(1);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_META);
        let row_h = (lb_item.height + 4 + lb_sec.height + 16).max(100);
        let step = row_h + 12;
        let list_top = 212;
        if y >= list_top && y < list_top + SR_GROUP_PER_PAGE as i32 * step && x >= 56 && x < SCREEN_W as i32 - 56 {
            let i = ((y - list_top) / step) as usize;
            let ry = list_top + i as i32 * step;
            if i < SR_GROUP_PER_PAGE && y < ry + row_h {
                let idx = self.src_group_page * SR_GROUP_PER_PAGE + i;
                if let Some(g) = groups.get(idx).cloned() {
                    let del_w = 150i32;
                    let btn_h = (lb_ctl.height + 16).max(64);
                    let del_x = sw() - 56 - 20 - del_w;
                    let by = ry + (row_h - btn_h) / 2;
                    if x >= del_x && x < del_x + del_w && y >= by && y < by + btn_h {
                        self.dialog = Some(Dialog {
                            text: format!("删除分组 {}？", truncate(&g, 16)),
                            detail: "只删除分组，不会删除书源".to_string(),
                            action: DialogAction::DeleteSourceGroup(g),
                        });
                        self.flash = true;
                    } else {
                        self.src_begin_group_input(1, &g);
                    }
                }
                return;
            }
        }
        if y >= SR_BOTTOM_Y && y < SR_BOTTOM_Y + SR_BTN_H {
            if x >= 880 && x < 1040 { if self.src_group_page > 0 { self.src_group_page -= 1; self.flash = true; } }
            else if x >= 1056 && x < 1216 { if self.src_group_page + 1 < pages { self.src_group_page += 1; self.flash = true; } }
        }
    }

    // ===== 新建 / 编辑书源 =====
    fn open_source_edit(&mut self, url: Option<&str>) {
        let (value, is_new, orig_url) = match url {
            Some(u) => match self.sources.iter().find(|v| url_of(v) == u) {
                Some(v) => (v.clone(), false, u.to_string()),
                None => return,
            },
            None => {
                let mut v = serde_json::json!({
                    "bookSourceUrl": "", "bookSourceName": "", "bookSourceGroup": "",
                    "enabled": true, "enabledExplore": false, "bookSourceType": 0
                });
                normalize_source(&mut v);
                (v, true, String::new())
            }
        };
        self.src_edit = Some(SourceEditState { value, is_new, orig_url, tab: 0, page: 0 });
        self.src_edit_path.clear();
        self.message.clear();
        self.screen = Screen::SourceEdit;
        self.flash = true;
    }

    fn save_source_edit(&mut self) -> Option<String> {
        let state = self.src_edit.clone()?;
        let mut v = state.value.clone();
        normalize_source(&mut v);
        let url = url_of(&v);
        let name = sv(&v, "bookSourceName");
        if url.trim().is_empty() { self.message = "请填写书源 URL".to_string(); self.flash = true; return None; }
        if name.trim().is_empty() { self.message = "请填写书源名称".to_string(); self.flash = true; return None; }
        if state.is_new {
            if self.sources.iter().any(|x| url_of(x) == url) {
                self.message = "已存在相同 URL 的书源".to_string(); self.flash = true; return None;
            }
            self.sources.push(v);
        } else {
            let pos = self.sources.iter().position(|x| url_of(x) == state.orig_url)
                .or_else(|| self.sources.iter().position(|x| url_of(x) == url));
            if let Some(pos) = pos { self.sources[pos] = v; } else { self.sources.push(v); }
        }
        self.src_save();
        if let Some(st) = self.src_edit.as_mut() { st.is_new = false; st.orig_url = url.clone(); }
        self.message = format!("已保存书源 {}", truncate(&name, 16));
        Some(url)
    }

    fn open_source_field(&mut self, path: &str) {
        let Some(st) = self.src_edit.as_ref() else { return };
        let val = json_get_path(&st.value, path);
        self.src_edit_path = path.to_string();
        self.ime.clear();
        self.ime.set_text(val);
        self.ime.ascii = path.contains("Url") || path == "header" || path.contains("Js") || path.contains("js")
            || path.contains("Regex") || path == "jsLib" || path == "concurrentRate" || path == "loginUi";
        self.open_keyboard(KeyboardTarget::SourceField);
    }

    pub(super) fn submit_source_field(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let val = self.ime.keyword();
        let path = self.src_edit_path.clone();
        if let Some(st) = self.src_edit.as_mut() { json_set_path(&mut st.value, &path, &val); }
        self.ime.clear();
        self.keyboard.close();
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn render_source_edit(&mut self, canvas: &mut Canvas) {
        let Some(st) = self.src_edit.clone() else { return };
        let lb_title = self.ui_line_box(FS_TITLE);
        let head_h = lb_title.height.max(64);
        let head_cy = HEADER_H / 2;
        self.ui_draw_text_ink(canvas, 56, head_cy, if st.is_new { "新建书源" } else { "编辑书源" }, FS_TITLE, G_INK);
        self.draw_button(canvas, 890, head_cy - 32, 150, 64, "调试", FS_CONTROL, false);
        self.draw_button(canvas, 1056, head_cy - 32, 160, 64, "保存", FS_CONTROL, true);
        canvas.fill_rect(56, HEADER_H - 2, SCREEN_W as i32 - 112, 2, G_SUNK);

        let enabled = sb(&st.value, "enabled", true);
        let explore = sb(&st.value, "enabledExplore", false);
        let cookie = sb(&st.value, "enabledCookieJar", false);
        let reverse_proxy = sb(&st.value, "reverseProxy", false);
        let typ = si(&st.value, "bookSourceType", 0);
        let type_names = ["文本", "音频", "图片", "文件"];
        let toggles = [
            (format!("启用:{}", if enabled { "开" } else { "关" }), enabled),
            (format!("发现:{}", if explore { "开" } else { "关" }), explore),
            (format!("Cookie:{}", if cookie { "开" } else { "关" }), cookie),
            (format!("类型:{}", type_names[(typ.clamp(0, 3)) as usize]), false),
            (format!("反代:{}", if reverse_proxy { "开" } else { "关" }), reverse_proxy),
        ];
        let lb_ctl_e = self.ui_line_box(FS_CONTROL);
        let toggle_h = (lb_ctl_e.height + 20).max(78);
        for (i, (label, on)) in toggles.iter().enumerate() {
            self.draw_button(canvas, 56 + i as i32 * 234, 112, 222, toggle_h, label, FS_CONTROL, *on);
        }
        for (i, tab) in SR_TABS.iter().enumerate() {
            let x = 56 + i as i32 * (TAB_BTN_W + 6);
            self.draw_button(canvas, x, 210, TAB_BTN_W, TAB_BTN_H, tab, TAB_BTN_FONT, i == st.tab);
        }
        let fields = fields_for_tab(st.tab);
        let pages = ((fields.len() + SR_EDIT_PER_PAGE - 1) / SR_EDIT_PER_PAGE).max(1);
        let page = st.page.min(pages - 1);
        if let Some(s) = self.src_edit.as_mut() { s.page = page; }
        for i in 0..SR_EDIT_PER_PAGE {
            let idx = page * SR_EDIT_PER_PAGE + i;
            if idx >= fields.len() { break; }
            let (label, path) = fields[idx];
            let val = json_get_path(&st.value, path);
            let y = 304 + i as i32 * 142;
            draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, 128, G_BORDER, 2.0);
            let label_fit = self.ui_fit_text(label, FS_META, SCREEN_W as i32 - 112 - 48);
            let (shown, col) = if val.trim().is_empty() {
                ("（未设置）".to_string(), 119u8)
            } else {
                (self.ui_fit_text(&val, FS_BODY, SCREEN_W as i32 - 112 - 48), G_INK)
            };
            self.ui_draw_pair_lines(canvas, 80, y, 128, &label_fit, FS_META, G_MUTED, &shown, FS_BODY, col);
        }
        let lb_body_b = self.ui_line_box(FS_BODY);
        let info_cy = SR_BOTTOM_Y - 8 - lb_body_b.height / 2;
        if !self.message.is_empty() {
            let m = self.ui_fit_text(&truncate(&self.message, 54), FS_META, 268);
            self.ui_draw_text_ink(canvas, 56, info_cy, &m, FS_META, G_MUTED);
        } else {
            let info = format!("第 {} / {} 页 · 共 {} 项", page + 1, pages, fields.len());
            let info_fit = self.ui_fit_text(&info, FS_BODY, 268);
            self.ui_draw_text_ink(canvas, 56, info_cy, &info_fit, FS_BODY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 340, SR_BOTTOM_Y, 150, SR_BTN_H, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 504, SR_BOTTOM_Y, 150, SR_BTN_H, "下一页", FS_CONTROL, false);
        self.draw_button(canvas, 668, SR_BOTTOM_Y, 180, SR_BTN_H, "清 Cookie", FS_CONTROL, false);
        self.draw_button(canvas, 862, SR_BOTTOM_Y, 140, SR_BTN_H, "登录", FS_CONTROL, false);
        self.draw_button(canvas, 1016, SR_BOTTOM_Y, 200, SR_BTN_H, "校验书源", FS_CONTROL, false);
    }

    pub(super) fn tap_source_edit(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) { self.src_edit = None; self.back_to_sources(); return; }
        if y >= 16 && y < 80 {
            if x >= 890 && x < 1040 {
                if let Some(url) = self.save_source_edit() { self.open_source_debug(&url); }
                return;
            }
            if x >= 1056 && x < 1216 {
                if self.save_source_edit().is_some() { self.src_edit = None; self.screen = Screen::Sources; self.flash = true; }
                return;
            }
        }
        let toggle_h = (self.ui_line_box(FS_CONTROL).height + 20).max(78);
        if y >= 112 && y < 112 + toggle_h {
            if x < 56 { return; }
            let idx = ((x - 56) / 234) as usize;
            if idx > 4 { return; }
            if let Some(st) = self.src_edit.as_mut() {
                match idx {
                    0 => { let v = sb(&st.value, "enabled", true); set_bool(&mut st.value, "enabled", !v); }
                    1 => { let v = sb(&st.value, "enabledExplore", false); set_bool(&mut st.value, "enabledExplore", !v); }
                    2 => { let v = sb(&st.value, "enabledCookieJar", false); set_bool(&mut st.value, "enabledCookieJar", !v); }
                    3 => { let v = si(&st.value, "bookSourceType", 0); if let Some(o) = st.value.as_object_mut() { o.insert("bookSourceType".to_string(), serde_json::Value::from((v + 1) % 4)); } }
                    _ => { let v = sb(&st.value, "reverseProxy", false); set_bool(&mut st.value, "reverseProxy", !v); }
                }
            }
            self.message.clear();
            self.flash = true;
            return;
        }
        if y >= 210 && y < 210 + TAB_BTN_H {
            for i in 0..7usize {
                let tx = 56 + i as i32 * (TAB_BTN_W + 6);
                if x >= tx && x < tx + TAB_BTN_W {
                    if let Some(st) = self.src_edit.as_mut() { st.tab = i; st.page = 0; }
                    self.message.clear();
                    self.flash = true;
                    return;
                }
            }
        }
        if y >= 304 && y < 304 + SR_EDIT_PER_PAGE as i32 * 142 && x >= 56 && x < SCREEN_W as i32 - 56 {
            let i = ((y - 304) / 142) as usize;
            let ry = 304 + i as i32 * 142;
            if i < SR_EDIT_PER_PAGE && y < ry + 128 {
                let Some(st) = self.src_edit.as_ref() else { return };
                let fields = fields_for_tab(st.tab);
                let idx = st.page * SR_EDIT_PER_PAGE + i;
                if let Some((_, path)) = fields.get(idx) {
                    let path = path.to_string();
                    self.open_source_field(&path);
                }
                return;
            }
        }
        if y >= SR_BOTTOM_Y && y < SR_BOTTOM_Y + SR_BTN_H {
            if x >= 340 && x < 490 {
                if let Some(st) = self.src_edit.as_mut() { if st.page > 0 { st.page -= 1; self.flash = true; } }
            } else if x >= 504 && x < 654 {
                if let Some(st) = self.src_edit.as_mut() {
                    let pages = ((fields_for_tab(st.tab).len() + SR_EDIT_PER_PAGE - 1) / SR_EDIT_PER_PAGE).max(1);
                    if st.page + 1 < pages { st.page += 1; self.flash = true; }
                }
            } else if x >= 668 && x < 848 {
                if let Some(st) = self.src_edit.as_mut() { set_header_cookie(&mut st.value, ""); }
                self.message = "已清除 Cookie".to_string();
                self.flash = true;
            } else if x >= 862 && x < 1002 {
                let url = self.src_edit.as_ref().map(|st| url_of(&st.value)).unwrap_or_default();
                if !url.trim().is_empty() && self.sources.iter().any(|v| url_of(v) == url) {
                    self.open_source_login(&url, Screen::SourceEdit);
                } else {
                    self.message = "请先保存书源再登录".to_string();
                    self.flash = true;
                }
            } else if x >= 1016 && x < 1216 {
                if let Some(url) = self.save_source_edit() {
                    self.src_edit = None;
                    self.screen = Screen::Sources;
                    self.start_source_check(vec![url], "我的".to_string());
                }
            }
        }
    }

    // ===== 导入书源（本地 / 在线预览） =====
    pub(super) fn parse_source_payload(text: &str) -> Result<Vec<serde_json::Value>, String> {
        let s = text.trim_start_matches('\u{feff}').trim();
        let parsed: serde_json::Value = serde_json::from_str(s).map_err(|e| format!("JSON 解析失败：{}", e))?;
        let arr = match parsed {
            serde_json::Value::Array(a) => a,
            serde_json::Value::Object(_) => vec![parsed],
            _ => return Err("内容不是 JSON 对象或数组".to_string()),
        };
        let mut out = Vec::new();
        for mut v in arr {
            if !v.is_object() { continue; }
            normalize_source(&mut v);
            if url_of(&v).trim().is_empty() && sv(&v, "bookSourceName").trim().is_empty() { continue; }
            out.push(v);
        }
        if out.is_empty() { Err("未解析到任何书源".to_string()) } else { Ok(out) }
    }

    pub(super) fn build_source_import(&mut self, items: Vec<serde_json::Value>) {
        let mut out = Vec::new();
        for mut v in items {
            normalize_source(&mut v);
            let url = url_of(&v);
            if url.trim().is_empty() && sv(&v, "bookSourceName").trim().is_empty() { continue; }
            let state = if let Some(old) = self.sources.iter().find(|x| url_of(x) == url) {
                if si(&v, "lastUpdateTime", 0) > si(old, "lastUpdateTime", 0) { 1 } else { 2 }
            } else { 0 };
            out.push(SourceImportItem { value: v, state, selected: state != 2 });
        }
        if out.is_empty() { self.message = "未解析到任何书源".to_string(); self.flash = true; return; }
        self.src_import_items = out;
        self.src_import_page = 0;
        self.message.clear();
        self.screen = Screen::SourceImport;
        self.flash = true;
    }

    /// 解析选中的本地书源文件并进入导入预览；未解析到书源时返回 false 并保留当前页面
    pub(super) fn import_source_files(&mut self, files: &[std::path::PathBuf]) -> bool {
        self.with_busy("正在解析书源", "正在读取书源文件，请稍候…", |me| {
            let mut items = Vec::new();
            for p in files {
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                if ext != "json" && ext != "txt" { continue; }
                if let Ok(s) = fs::read_to_string(p) {
                    if let Ok(mut v) = Self::parse_source_payload(&s) { items.append(&mut v); }
                }
            }
            if items.is_empty() {
                me.message = format!("未从 {} 个文件中解析到书源", files.len());
                me.flash = true;
                return false;
            }
            me.build_source_import(items);
            true
        })
    }

    pub(super) fn submit_source_url(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let url = self.ime.keyword();
        if url.trim().is_empty() { self.message = "请输入书源地址".to_string(); self.flash = true; return; }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.message = "地址需以 http:// 或 https:// 开头".to_string();
            self.flash = true;
            return;
        }
        self.ime.clear();
        self.keyboard.close();
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        self.message = "正在下载书源…".to_string();
        self.flash = true;
        let req = WorkerRequest::HttpGet { url: url.trim().to_string(), timeout: 20 };
        self.send_job(PendingJob::SourceImportUrl, req, Duration::from_secs(30));
    }

    pub(super) fn finish_source_import_url(&mut self, res: Result<serde_json::Value, String>) {
        match res {
            Ok(v) => {
                let text = v.as_str().unwrap_or("").to_string();
                match Self::parse_source_payload(&text) {
                    Ok(items) => self.build_source_import(items),
                    Err(e) => { self.message = format!("导入失败：{}", truncate(&e, 34)); self.flash = true; }
                }
            }
            Err(e) => { self.message = format!("下载失败：{}", truncate(&e, 34)); self.flash = true; }
        }
    }

    pub(super) fn render_source_import(&mut self, canvas: &mut Canvas) {
        let items = self.src_import_items.clone();
        let n_new = items.iter().filter(|x| x.state == 0).count();
        let n_upd = items.iter().filter(|x| x.state == 1).count();
        let n_old = items.iter().filter(|x| x.state == 2).count();
        let meta = format!("新增 {} / 更新 {} / 已有 {}", n_new, n_upd, n_old);
        self.render_header(canvas, "导入书源", &meta);
        let lb_ctl = self.ui_line_box(FS_CONTROL);
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_META);
        let top_h = (lb_ctl.height + 20).max(72);
        let toggles = [
            (format!("原名:{}", if self.src_import_keep_name { "开" } else { "关" }), self.src_import_keep_name),
            (format!("分组:{}", if self.src_import_keep_group { "开" } else { "关" }), self.src_import_keep_group),
            (format!("启用:{}", if self.src_import_keep_enable { "开" } else { "关" }), self.src_import_keep_enable),
        ];
        let xs = [56, 286, 516];
        for (i, (label, on)) in toggles.iter().enumerate() {
            self.draw_button(canvas, xs[i], 112, 220, top_h, label, FS_CONTROL, *on);
        }
        self.draw_button(canvas, 746, 112, 230, top_h, "全选新增", FS_CONTROL, false);
        self.draw_button(canvas, 986, 112, 230, top_h, "全选更新", FS_CONTROL, false);
        let list_top = 112 + top_h + 16;
        let pages = ((items.len() + SR_IMPORT_PER_PAGE - 1) / SR_IMPORT_PER_PAGE).max(1);
        if self.src_import_page >= pages { self.src_import_page = pages - 1; }
        if items.is_empty() {
            self.draw_empty_state(canvas, 56, list_top, SCREEN_W as i32 - 112, (1540 - list_top).max(200), "没有可导入的书源", "请选择本地或在线书源文件", G_MUTED, G_MUTED_SOFT);
        } else {
            for i in 0..SR_IMPORT_PER_PAGE {
                let idx = self.src_import_page * SR_IMPORT_PER_PAGE + i;
                if idx >= items.len() { break; }
                let it = &items[idx];
                let name = name_of(&it.value);
                let url = url_of(&it.value);
                let group = sv(&it.value, "bookSourceGroup");
                let y = list_top + i as i32 * 190;
                draw_ui_card(canvas, 56, y, SCREEN_W as i32 - 112, 176, if it.selected { G_INK } else { G_BORDER }, if it.selected { 3.0 } else { 2.0 });
                let row_cy = y + 88;
                self.draw_src_checkbox(canvas, 76, row_cy - 19, it.selected);
                let tag_h = self.src_tag_h();
                let state_label = match it.state { 0 => "新增", 1 => "更新", _ => "已有" };
                let tag_w = self.ui_ink_width(state_label, FS_META) + 24;
                let tag_x = sw() - 56 - 24 - tag_w;
                let name_fit = self.ui_fit_text(&name, FS_ITEM_TITLE, (tag_x - 16 - 132).max(200));
                let meta = if group.trim().is_empty() { "未分组".to_string() } else { group };
                let meta_line = self.ui_fit_text(&format!("分组：{}", truncate(&meta, 20)), FS_META, sw() - 112 - 76);
                let url_fit = self.ui_fit_text(&url, FS_META, sw() - 112 - 76);
                let name_h = self.ui_ink_height(&name_fit, FS_ITEM_TITLE);
                let meta_h = self.ui_ink_height(&meta_line, FS_META);
                let url_h = self.ui_ink_height(&url_fit, FS_META);
                let gap_imp = Self::UI_TEXT_PAIR_GAP;
                let total = name_h + gap_imp + meta_h + 4 + url_h;
                let top = y + ((176 - total) / 2).max(4);
                let name_cy = top + name_h / 2;
                self.ui_draw_text_ink(canvas, 132, name_cy, &name_fit, FS_ITEM_TITLE, G_INK);
                self.draw_src_tag(canvas, tag_x, name_cy - tag_h / 2, state_label, it.state == 0, FS_META);
                let meta_cy = top + name_h + gap_imp + meta_h / 2;
                self.ui_draw_text_ink(canvas, 132, meta_cy, &meta_line, FS_META, G_MUTED);
                let url_cy = meta_cy + meta_h / 2 + 4 + url_h / 2;
                self.ui_draw_text_ink(canvas, 132, url_cy, &url_fit, FS_META, G_MUTED);
            }
        }
        let info = format!("第 {} / {} 页 · 共 {} 个", self.src_import_page + 1, pages, items.len());
        let info_cy = SR_BOTTOM_Y - 8 - lb_sec.height / 2;
        if !self.message.is_empty() {
            let m = self.ui_fit_text(&truncate(&self.message, 54), FS_META, 422);
            self.ui_draw_text_ink(canvas, 56, info_cy, &m, FS_META, G_MUTED);
        } else {
            let info_fit = self.ui_fit_text(&info, FS_BODY, 422);
            self.ui_draw_text_ink(canvas, 56, info_cy, &info_fit, FS_BODY, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.draw_button(canvas, 494, SR_BOTTOM_Y, 150, SR_BTN_H, "上一页", FS_CONTROL, false);
        self.draw_button(canvas, 658, SR_BOTTOM_Y, 150, SR_BTN_H, "下一页", FS_CONTROL, false);
        self.draw_button(canvas, 822, SR_BOTTOM_Y, 160, SR_BTN_H, "取消", FS_CONTROL, false);
        self.draw_button(canvas, 996, SR_BOTTOM_Y, 220, SR_BTN_H, "导入选中", FS_CONTROL, true);
    }

    pub(super) fn tap_source_import(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.src_import_items.clear();
            self.back_to_sources();
            self.message = "已取消导入".to_string();
            self.flash = true;
            return;
        }
        let top_h = (self.ui_line_box(FS_CONTROL).height + 20).max(72);
        if y >= 112 && y < 112 + top_h {
            if x >= 56 && x < 276 { self.src_import_keep_name = !self.src_import_keep_name; self.flash = true; }
            else if x >= 286 && x < 506 { self.src_import_keep_group = !self.src_import_keep_group; self.flash = true; }
            else if x >= 516 && x < 736 { self.src_import_keep_enable = !self.src_import_keep_enable; self.flash = true; }
            else if x >= 746 && x < 976 {
                for it in self.src_import_items.iter_mut() { if it.state == 0 { it.selected = true; } }
                self.flash = true;
            } else if x >= 986 && x < 1216 {
                for it in self.src_import_items.iter_mut() { if it.state == 1 { it.selected = true; } }
                self.flash = true;
            }
            return;
        }
        let list_top = 112 + top_h + 16;
        if y >= list_top && y < list_top + SR_IMPORT_PER_PAGE as i32 * 190 && x >= 56 && x < SCREEN_W as i32 - 56 {
            let i = ((y - list_top) / 190) as usize;
            let ry = list_top + i as i32 * 190;
            if i < SR_IMPORT_PER_PAGE && y < ry + 176 {
                let idx = self.src_import_page * SR_IMPORT_PER_PAGE + i;
                if let Some(it) = self.src_import_items.get_mut(idx) { it.selected = !it.selected; self.flash = true; }
                return;
            }
        }
        if y >= SR_BOTTOM_Y && y < SR_BOTTOM_Y + SR_BTN_H {
            let pages = ((self.src_import_items.len() + SR_IMPORT_PER_PAGE - 1) / SR_IMPORT_PER_PAGE).max(1);
            if x >= 494 && x < 644 { if self.src_import_page > 0 { self.src_import_page -= 1; self.flash = true; } }
            else if x >= 658 && x < 808 { if self.src_import_page + 1 < pages { self.src_import_page += 1; self.flash = true; } }
            else if x >= 822 && x < 982 {
                self.src_import_items.clear();
                self.back_to_sources();
                self.message = "已取消导入".to_string();
                self.flash = true;
            } else if x >= 996 && x < 1216 { self.apply_source_import(); }
        }
    }

    fn apply_source_import(&mut self) {
        let items = std::mem::take(&mut self.src_import_items);
        if !items.iter().any(|x| x.selected) {
            self.src_import_items = items;
            self.message = "请先勾选要导入的书源".to_string();
            self.flash = true;
            return;
        }
        self.with_busy("正在导入书源", "正在写入书源列表，请稍候…", |me| {
            let mut added = 0usize;
            let mut updated = 0usize;
            for it in items {
                if !it.selected { continue; }
                let mut v = it.value;
                let url = url_of(&v);
                if let Some(pos) = me.sources.iter().position(|x| url_of(x) == url) {
                    if me.src_import_keep_name {
                        let old = sv(&me.sources[pos], "bookSourceName");
                        if !old.trim().is_empty() { set_str(&mut v, "bookSourceName", &old); }
                    }
                    if me.src_import_keep_group {
                        let old = sv(&me.sources[pos], "bookSourceGroup");
                        set_str(&mut v, "bookSourceGroup", &old);
                    }
                    if me.src_import_keep_enable {
                        let old = sb(&me.sources[pos], "enabled", true);
                        set_bool(&mut v, "enabled", old);
                    }
                    me.sources[pos] = v;
                    updated += 1;
                } else {
                    me.sources.push(v);
                    added += 1;
                }
            }
            me.src_save();
            me.screen = Screen::Sources;
            me.message = format!("导入完成：新增 {}，更新 {}", added, updated);
            me.flash = true;
        });
    }

    // ===== 书源调试 =====
    fn open_source_debug(&mut self, url: &str) {
        let v = match self.sources.iter().find(|v| url_of(v) == url) { Some(v) => v.clone(), None => { self.message = "书源不存在".to_string(); self.flash = true; return; } };
        self.src_debug_url = url.to_string();
        self.src_debug_logs.clear();
        self.src_debug_logs.push(format!("调试书源：{}", name_of(&v)));
        self.src_debug_logs.push(format!("地址：{}", url));
        self.message.clear();
        self.screen = Screen::SourceDebug;
        self.flash = true;
    }

    pub(super) fn render_source_debug(&mut self, canvas: &mut Canvas) {
        let name = self.sources.iter().find(|v| url_of(v) == self.src_debug_url).map(name_of).unwrap_or_else(|| "书源".to_string());
        let title = format!("调试 · {}", truncate(&name, 16));
        self.render_header(canvas, &title, "书源调试");
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_ctl = self.ui_line_box(FS_CONTROL);
        let card_h = (lb_body.height + 24).max(80);
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::SourceDebug;
        draw_ui_card(canvas, 56, 112, 860, card_h, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        let input_cy = 112 + card_h / 2;
        let kw = if editing { self.ime.display() } else { self.src_debug_keyword.clone() };
        if kw.trim().is_empty() {
            self.ui_draw_text_ink(canvas, 84, input_cy, "输入搜索关键词", FS_BODY, 119);
            if editing { self.ui_draw_input_text(canvas, 84, input_cy, "", 0, FS_CONTROL, 780, G_INK); }
        } else if editing {
            let cur = self.ime.display_cursor();
            self.ui_draw_input_text(canvas, 84, input_cy, &kw, cur, FS_CONTROL, 780, G_INK);
        } else {
            let shown = self.ui_fit_text(&kw, FS_BODY, 780);
            self.ui_draw_text_ink(canvas, 84, input_cy, &shown, FS_BODY, G_INK);
        }
        self.draw_button(canvas, 932, 112, 284, card_h, "搜索测试", FS_CONTROL, true);
        let btn_h = (lb_ctl.height + 20).max(72);
        let btn_y = 112 + card_h + 16;
        self.draw_button(canvas, 56, btn_y, 280, btn_h, "发现测试", FS_CONTROL, false);
        self.draw_button(canvas, 352, btn_y, 280, btn_h, "清空日志", FS_CONTROL, false);
        let log_y = btn_y + btn_h + 16;
        let log_h = (SR_BOTTOM_Y - 16 - log_y).max(240);
        draw_ui_card(canvas, 56, log_y, SCREEN_W as i32 - 112, log_h, G_BORDER_SOFT, 2.0);
        if self.src_debug_logs.is_empty() {
            self.ui_draw_text_centered(canvas, 56, log_y, SCREEN_W as i32 - 112, log_h, "点击「搜索测试」开始调试", FS_BODY, G_MUTED);
        } else {
            let step = lb_body.height + 6;
            let lines_top = log_y + 20;
            let max_lines = ((log_y + log_h - 16 - lines_top) / step).max(1) as usize;
            let total = self.src_debug_logs.len();
            let start = total.saturating_sub(max_lines);
            let mut y = lines_top;
            for i in start..total {
                let raw = self.src_debug_logs[i].clone();
                let t = self.ui_fit_text(&raw, FS_BODY, SCREEN_W as i32 - 112 - 56);
                self.ui_draw_text_baseline(canvas, 84, y + lb_body.ascent, &t, FS_BODY, G_INK2);
                y += step;
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 50);
            self.ui_draw_text_centered(canvas, 56, SR_BOTTOM_Y - 44, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
        self.draw_bottom_back(canvas);
    }

    pub(super) fn tap_source_debug(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) { self.back_to_sources(); return; }
        let lb_body = self.ui_line_box(FS_BODY);
        let lb_ctl = self.ui_line_box(FS_CONTROL);
        let card_h = (lb_body.height + 24).max(80);
        if y >= 112 && y < 112 + card_h && x >= 56 && x < 916 {
            self.ime.clear();
            self.ime.set_text(self.src_debug_keyword.clone());
            self.ime.ascii = false;
            self.open_keyboard(KeyboardTarget::SourceDebug);
            return;
        }
        if y >= 112 && y < 112 + card_h && x >= 932 && x < 1216 { self.run_debug_search(); return; }
        let btn_h = (lb_ctl.height + 20).max(72);
        let btn_y = 112 + card_h + 16;
        if y >= btn_y && y < btn_y + btn_h {
            if x >= 56 && x < 336 { self.run_debug_explore(); }
            else if x >= 352 && x < 632 { self.src_debug_logs.clear(); self.message.clear(); self.flash = true; }
        }
    }

    pub(super) fn submit_source_debug(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let k = self.ime.keyword();
        if k.trim().is_empty() { self.message = "请输入关键词".to_string(); self.flash = true; return; }
        self.src_debug_keyword = k;
        self.ime.clear();
        self.keyboard.close();
        self.message = "关键词已更新，点「搜索测试」开始".to_string();
        self.flash = true;
    }

    fn run_debug_search(&mut self) {
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let url = self.src_debug_url.clone();
        let source = match self.sources.iter().find(|v| url_of(v) == url).cloned() { Some(v) => v, None => { self.message = "书源不存在".to_string(); self.flash = true; return; } };
        let key = if self.src_debug_keyword.trim().is_empty() { "我的".to_string() } else { self.src_debug_keyword.trim().to_string() };
        self.src_debug_logs.push(format!("搜索测试：关键词「{}」", key));
        self.message = "正在搜索测试…".to_string();
        self.flash = true;
        let req = WorkerRequest::Search { source, key: key.clone(), page: 1 };
        self.send_job(PendingJob::SourceDebugSearch { url, keyword: key }, req, Duration::from_secs(25));
    }

    fn run_debug_explore(&mut self) {
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        let url = self.src_debug_url.clone();
        let source = match self.sources.iter().find(|v| url_of(v) == url).cloned() { Some(v) => v, None => { self.message = "书源不存在".to_string(); self.flash = true; return; } };
        if !has_explore(&source) { self.message = "该书源未配置发现地址".to_string(); self.flash = true; return; }
        self.src_debug_logs.push("发现测试：开始加载发现分类".to_string());
        self.message = "正在发现测试…".to_string();
        self.flash = true;
        let req = WorkerRequest::ExploreKinds { source };
        self.send_job(PendingJob::SourceDebugExplore { url }, req, Duration::from_secs(30));
    }

    pub(super) fn finish_source_debug_search(&mut self, _url: &str, _keyword: &str, res: Result<serde_json::Value, String>) {
        match res {
            Ok(v) => {
                let arr = v.as_array().cloned().unwrap_or_default();
                self.src_debug_logs.push(format!("搜索完成：返回 {} 条结果", arr.len()));
                for item in arr.iter().take(3) {
                    let n = item.get("name").and_then(|x| x.as_str()).unwrap_or("");
                    let a = item.get("author").and_then(|x| x.as_str()).unwrap_or("");
                    self.src_debug_logs.push(format!("  · {} {}", truncate(n, 20), truncate(a, 12)));
                }
                if arr.is_empty() { self.src_debug_logs.push("  未返回书籍，请检查搜索规则或关键词".to_string()); }
            }
            Err(e) => self.src_debug_logs.push(format!("搜索失败：{}", truncate(&e, 60))),
        }
        if self.src_debug_logs.len() > 200 { let cut = self.src_debug_logs.len() - 200; self.src_debug_logs.drain(0..cut); }
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn finish_source_debug_explore(&mut self, _url: &str, res: Result<serde_json::Value, String>) {
        match res {
            Ok(v) => {
                let kinds: Vec<ExploreKind> = serde_json::from_value(v).unwrap_or_default();
                self.src_debug_logs.push(format!("发现分类：{} 个", kinds.len()));
                for k in kinds.iter().take(4) {
                    self.src_debug_logs.push(format!("  · {}", truncate(&k.title, 24)));
                }
                if kinds.is_empty() { self.src_debug_logs.push("  未解析到发现分类".to_string()); }
            }
            Err(e) => self.src_debug_logs.push(format!("发现测试失败：{}", truncate(&e, 60))),
        }
        if self.src_debug_logs.len() > 200 { let cut = self.src_debug_logs.len() - 200; self.src_debug_logs.drain(0..cut); }
        self.message.clear();
        self.flash = true;
    }

    // ===== 登录 / Cookie =====
    fn open_source_login(&mut self, url: &str, back: Screen) {
        let v = match self.sources.iter().find(|v| url_of(v) == url) { Some(v) => v.clone(), None => { self.message = "书源不存在".to_string(); self.flash = true; return; } };
        if !has_login(&v) { self.message = "该书源未配置登录地址".to_string(); self.flash = true; return; }
        self.src_login_url = url.to_string();
        self.src_login_cookie = header_cookie(&v);
        self.src_login_back = back;
        self.message.clear();
        self.screen = Screen::SourceLogin;
        self.flash = true;
    }

    fn source_login_geom(&mut self) -> (i32, i32, i32, i32) {
        let lb_sec = self.ui_line_box(FS_META);
        let lb_body = self.ui_line_box(FS_BODY);
        let pad = 20i32;
        let card1_y = 112i32;
        let card1_h = pad * 2 + lb_sec.height + 6 + lb_body.height;
        let card2_y = card1_y + card1_h + 16;
        let cookie = self.src_login_cookie.clone();
        let n = if cookie.trim().is_empty() { 1 } else { self.ui_wrap_text(&cookie, FS_BODY, (sw() - 160) as usize).len().clamp(1, 3) as i32 };
        let content2 = lb_sec.height + 8 + n * lb_body.height + (n - 1) * 4;
        let card2_h = pad * 2 + content2;
        (card1_y, card1_h, card2_y, card2_h)
    }

    pub(super) fn render_source_login(&mut self, canvas: &mut Canvas) {
        let v = self.sources.iter().find(|v| url_of(v) == self.src_login_url).cloned();
        let name = v.as_ref().map(name_of).unwrap_or_else(|| "书源".to_string());
        let login_url = v.as_ref().map(|v| sv(v, "loginUrl")).unwrap_or_default();
        let title = format!("登录 · {}", truncate(&name, 16));
        self.render_header(canvas, &title, "书源 Cookie");
        let lb_sec = self.ui_line_box(FS_META);
        let lb_body = self.ui_line_box(FS_BODY);
        let (card1_y, card1_h, card2_y, card2_h) = self.source_login_geom();
        let pad = 20i32;
        draw_ui_card(canvas, 56, card1_y, SCREEN_W as i32 - 112, card1_h, G_BORDER, 2.0);
        let (val_shown, val_col) = if login_url.trim().is_empty() {
            ("（未配置登录地址）".to_string(), 119u8)
        } else {
            (self.ui_fit_text(&login_url, FS_BODY, SCREEN_W as i32 - 160), G_INK)
        };
        self.ui_draw_pair_lines(canvas, 80, card1_y, card1_h, "登录地址", FS_META, G_MUTED, &val_shown, FS_BODY, val_col);
        let editing = self.keyboard.open && self.keyboard_target == KeyboardTarget::SourceCookie;
        draw_ui_card(canvas, 56, card2_y, SCREEN_W as i32 - 112, card2_h, if editing { G_INK } else { G_BORDER_SOFT }, if editing { 3.0 } else { 2.0 });
        let cookie = if editing { self.ime.display() } else { self.src_login_cookie.clone() };
        let cookie_title = "Cookie（点此输入 / 粘贴）";
        let cookie_lines: Vec<String> = if cookie.trim().is_empty() {
            vec!["（未设置）".to_string()]
        } else {
            let lines = self.ui_wrap_text(&cookie, FS_BODY, (SCREEN_W as i32 - 160) as usize);
            lines.iter().take(3).map(|line| self.ui_fit_text(line, FS_BODY, SCREEN_W as i32 - 160)).collect()
        };
        let title_h = self.ui_ink_height(cookie_title, FS_META);
        let line_hs: Vec<i32> = cookie_lines.iter().map(|l| self.ui_ink_height(l, FS_BODY)).collect();
        let line_gap = crate::draw::MIN_UI_LINE_GAP;
        let body_total: i32 = line_hs.iter().sum::<i32>() + line_gap * (line_hs.len() as i32 - 1).max(0);
        let total2 = title_h + Self::UI_TEXT_PAIR_GAP + body_total;
        let top2 = card2_y + ((card2_h - total2) / 2).max(4);
        self.ui_draw_text_ink(canvas, 80, top2 + title_h / 2, cookie_title, FS_META, G_MUTED);
        let mut cy = top2 + title_h + Self::UI_TEXT_PAIR_GAP;
        let cookie_col = if cookie.trim().is_empty() { 119u8 } else { G_INK };
        for (i, line) in cookie_lines.iter().enumerate() {
            let lh = line_hs[i];
            self.ui_draw_text_ink(canvas, 80, cy + lh / 2, line, FS_BODY, cookie_col);
            cy += lh + line_gap;
        }
        let hint = "在浏览器登录该书源后复制 Cookie 粘贴到上方；保存后写入书源请求头 Cookie。";
        let hlines = self.ui_wrap_text(hint, FS_META, (SCREEN_W as i32 - 112) as usize);
        let mut hy = card2_y + card2_h + 20;
        let hstep = lb_sec.height + 4;
        for line in hlines.iter().take(2) {
            let t = self.ui_fit_text(line, FS_META, SCREEN_W as i32 - 112);
            self.ui_draw_text_baseline(canvas, 56, hy + lb_sec.ascent, &t, FS_META, G_MUTED);
            hy += hstep;
        }
        let header_y = hy + 16;
        let header_bottom = 1480i32;
        let header_h = (header_bottom - header_y).max(240);
        draw_ui_card(canvas, 56, header_y, SCREEN_W as i32 - 112, header_h, G_BORDER_SOFT, 2.0);
        let htop = header_y + pad;
        self.ui_draw_text_baseline(canvas, 80, htop + lb_sec.ascent, "当前请求头（header）", FS_META, G_MUTED);
        let header_raw = v.as_ref().map(|x| sv(x, "header")).unwrap_or_default();
        let hlines_top = htop + lb_sec.height + 10;
        if header_raw.trim().is_empty() {
            self.ui_draw_text_baseline(canvas, 80, hlines_top + lb_body.ascent, "（空）", FS_META, 119);
        } else {
            let lines = self.ui_wrap_text(&header_raw, FS_BODY, (SCREEN_W as i32 - 160) as usize);
            let lstep = lb_body.height + 4;
            let max_lines = ((header_y + header_h - 16 - hlines_top) / lstep).max(1) as usize;
            for (i, line) in lines.iter().take(max_lines).enumerate() {
                let t = self.ui_fit_text(line, FS_BODY, SCREEN_W as i32 - 160);
                self.ui_draw_text_baseline(canvas, 80, hlines_top + i as i32 * lstep + lb_body.ascent, &t, FS_BODY, G_INK2);
            }
        }
        if !self.message.is_empty() {
            let m = truncate(&self.message, 50);
            self.draw_centered_text(canvas, 56, 1504, SCREEN_W as i32 - 112, 40, &m, FS_META, G_MUTED);
        }
        self.draw_bottom_back(canvas);
        self.ui_draw_text_ink(canvas, 56, SR_BOTTOM_Y - 24, "Cookie 会写入请求头", FS_META, G_MUTED);
        self.draw_button(canvas, 548, SR_BOTTOM_Y, 220, SR_BTN_H, "清除 Cookie", FS_CONTROL, false);
        self.draw_button(canvas, 782, SR_BOTTOM_Y, 240, SR_BTN_H, "保存 Cookie", FS_CONTROL, true);
    }

    pub(super) fn tap_source_login(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            self.screen = self.src_login_back;
            self.message.clear();
            self.flash = true;
            return;
        }
        let (_, _, card2_y, card2_h) = self.source_login_geom();
        if y >= card2_y && y < card2_y + card2_h && x >= 56 && x < SCREEN_W as i32 - 56 {
            self.ime.clear();
            self.ime.set_text(self.src_login_cookie.clone());
            self.ime.ascii = true;
            self.open_keyboard(KeyboardTarget::SourceCookie);
            return;
        }
        if y >= SR_BOTTOM_Y && y < SR_BOTTOM_Y + SR_BTN_H {
            if x >= 548 && x < 768 {
                self.apply_login_cookie("");
            } else if x >= 782 && x < 1022 {
                let c = self.src_login_cookie.clone();
                self.apply_login_cookie(&c);
            }
        }
    }

    fn apply_login_cookie(&mut self, cookie: &str) {
        let url = self.src_login_url.clone();
        if let Some(v) = self.sources.iter_mut().find(|v| url_of(v) == url) {
            set_header_cookie(v, cookie);
        }
        self.src_save();
        if let Some(st) = self.src_edit.as_mut() {
            if url_of(&st.value) == url { set_header_cookie(&mut st.value, cookie); }
        }
        if cookie.trim().is_empty() {
            self.src_login_cookie.clear();
            self.message = "Cookie 已清除".to_string();
        } else {
            self.src_login_cookie = cookie.trim().to_string();
            self.message = "Cookie 已保存到书源请求头".to_string();
        }
        self.flash = true;
    }

    pub(super) fn submit_source_cookie(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        self.src_login_cookie = self.ime.keyword();
        self.ime.clear();
        self.keyboard.close();
        self.message = "已输入 Cookie，点「保存 Cookie」生效".to_string();
        self.flash = true;
    }

    // ===== 校验书源 =====
    fn start_source_check(&mut self, urls: Vec<String>, keyword: String) {
        if self.pending.is_some() { self.message = "正在处理中，请稍候...".to_string(); self.flash = true; return; }
        if urls.is_empty() { self.message = "请先勾选书源".to_string(); self.flash = true; return; }
        let key = if keyword.trim().is_empty() { "我的".to_string() } else { keyword.trim().to_string() };
        self.src_check_keyword = key.clone();
        for u in &urls { self.src_check.insert(u.clone(), SourceCheckState { status: 1, msg: "校验中…".to_string() }); }
        self.message = format!("开始校验 {} 个书源…", urls.len());
        self.flash = true;
        self.send_source_check_next(urls, 0, key, 0, 0);
    }

    fn send_source_check_next(&mut self, urls: Vec<String>, idx: usize, keyword: String, ok: usize, fail: usize) {
        if idx >= urls.len() {
            self.message = format!("校验完成：成功 {}，失败 {}（失败项已归入校验失败）", ok, fail);
            self.flash = true;
            return;
        }
        let url = urls[idx].clone();
        let source = match self.sources.iter().find(|v| url_of(v) == url).cloned() {
            Some(v) => v,
            None => { self.send_source_check_next(urls, idx + 1, keyword, ok, fail); return; }
        };
        self.src_check.insert(url.clone(), SourceCheckState { status: 1, msg: "校验中…".to_string() });
        let req = WorkerRequest::Search { source, key: keyword.clone(), page: 1 };
        let timeout = self.config.source_check_timeout_secs.clamp(5, 120);
        let started = self.send_job(PendingJob::SourceCheck { keyword: keyword.clone(), queue: urls.clone(), idx, ok, fail }, req, Duration::from_secs(timeout));
        if !started {
            self.src_check.insert(url.clone(), SourceCheckState { status: 3, msg: "校验失败：后台任务启动失败".to_string() });
            self.src_failed.insert(url);
            self.src_save_failed();
            self.send_source_check_next(urls, idx + 1, keyword, ok, fail + 1);
        }
    }

    pub(super) fn finish_source_check(&mut self, keyword: &str, queue: Vec<String>, idx: usize, mut ok: usize, mut fail: usize, res: Result<serde_json::Value, String>) {
        let url = queue.get(idx).cloned().unwrap_or_default();
        let (success, msg) = match res {
            Ok(v) => {
                let arr = v.as_array().cloned().unwrap_or_default();
                let cnt = arr.iter().filter(|b| b.get("name").and_then(|x| x.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false)).count();
                if cnt > 0 { (true, format!("校验成功 · {} 条结果", cnt)) }
                else { (false, "校验失败：无搜索结果".to_string()) }
            }
            Err(e) => (false, format!("校验失败：{}", truncate(&e, 36))),
        };
        if success { ok += 1; } else { fail += 1; }
        if !url.is_empty() {
            if success { self.src_failed.remove(&url); } else { self.src_failed.insert(url.clone()); }
            self.src_save_failed();
            self.src_check.insert(url, SourceCheckState { status: if success { 2 } else { 3 }, msg });
        }
        self.flash = true;
        self.send_source_check_next(queue, idx + 1, keyword.to_string(), ok, fail);
    }

    pub(super) fn submit_source_check_key(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let key = self.ime.keyword();
        let key = if key.trim().is_empty() { "我的".to_string() } else { key.trim().to_string() };
        self.ime.clear();
        self.keyboard.close();
        let urls = self.src_selected_urls();
        self.start_source_check(urls, key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_more_popup_anchors_above_bottom_bar_with_small_gap() {
        assert_eq!(SR_BATCH_POPUP_Y + SR_BATCH_POPUP_H, SR_BOTTOM_Y - SR_BATCH_POPUP_GAP);
        assert!(SR_BATCH_POPUP_GAP > 0 && SR_BATCH_POPUP_GAP <= 24);
        assert!(SR_BATCH_POPUP_Y >= 110, "弹窗顶部不能越出内容区");
    }
}
