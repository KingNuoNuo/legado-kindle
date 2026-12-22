use crate::crawler::fetcher::{fetch, FetchResponse};
use crate::crawler::http_client::HttpClient;
use crate::crawler::source_session::SourceHttpContext;
use crate::crawler::url_analyzer::{absolute_url, analyze_url};
use crate::model::book::Book;
use crate::model::book_chapter::BookChapter;
use crate::model::book_source::{BookSource, ExploreKind};
use crate::model::search::SearchBook;
use crate::parser::js::{self, JsBookContext};
use crate::parser::rule_engine::RuleEngine;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// 阻塞式 Legado 书源客户端：在原生单线程 UI 里直接调用。
pub struct LegadoClient {
    http: HttpClient,
    parser: RuleEngine,
    rt: tokio::runtime::Runtime,
    user_ns: String,
}

impl LegadoClient {
    pub fn new(data_dir: &Path) -> anyhow::Result<Self> {
        let state_dir = data_dir.join("source-state");
        let _ = std::fs::create_dir_all(&state_dir);
        js::set_js_storage_dir(&state_dir);
        let http = HttpClient::new(20, None)?;
        http.set_source_storage_dir(state_dir);
        js::set_js_http_client(http.clone());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        Ok(Self { http, parser: RuleEngine::new()?, rt, user_ns: "local".to_string() })
    }

    fn source_ctx(&self, source: &BookSource) -> anyhow::Result<SourceHttpContext> {
        self.http.source_context(&self.user_ns, &source.book_source_url, None)
    }

    fn fetch_rule(&self, source: &BookSource, rule: &str, key: &str, page: i32, base: &str) -> anyhow::Result<FetchResponse> {
        let ctx = self.source_ctx(source)?;
        let spec = js::with_http_context(ctx, || {
            js::with_source(source, || {
                js::with_search_context(key, page, || analyze_url(rule, key, page, base, source))
            })
        })?;
        self.rt.block_on(fetch(&self.http, spec))
    }

    fn drain_logs(&self) -> Vec<String> {
        let logs = js::take_js_logs();
        for line in &logs { eprintln!("[js] {}", line); }
        logs
    }

    pub fn search(&self, source: &BookSource, key: &str, page: i32) -> anyhow::Result<Vec<SearchBook>> {
        let rule = source.search_url.clone().ok_or_else(|| anyhow::anyhow!("书源缺少 searchUrl"))?;
        let res = self.fetch_rule(source, &rule, key, page, &source.book_source_url)?;
        if res.body.trim().is_empty() {
            anyhow::bail!("搜索响应为空（HTTP {}）", res.status);
        }
        let ctx = self.source_ctx(source)?;
        let books = js::with_http_context(ctx, || {
            js::with_source(source, || {
                js::with_search_context(key, page, || self.parser.search_books(source, &res.body, &res.url))
            })
        });
        self.drain_logs();
        Ok(books)
    }

    pub fn explore(&self, source: &BookSource, url_rule: &str, page: i32) -> anyhow::Result<Vec<SearchBook>> {
        let res = self.fetch_rule(source, url_rule, "", page, &source.book_source_url)?;
        if res.body.trim().is_empty() {
            anyhow::bail!("发现页响应为空（HTTP {}）", res.status);
        }
        let ctx = self.source_ctx(source)?;
        let books = js::with_http_context(ctx, || {
            js::with_source(source, || {
                js::with_search_context("", page, || self.parser.explore_books(source, &res.body, &res.url))
            })
        });
        self.drain_logs();
        Ok(books)
    }

    pub fn book_info(&self, source: &BookSource, book_url: &str) -> anyhow::Result<Book> {
        let res = self.fetch_rule(source, book_url, "", 1, &source.book_source_url)?;
        if res.body.trim().is_empty() {
            anyhow::bail!("详情页响应为空（HTTP {}）", res.status);
        }
        let http_ctx = self.source_ctx(source)?;
        let book_ctx = JsBookContext {
            book: json!({ "bookUrl": book_url, "tocUrl": book_url }),
            chapter: json!({}),
        };
        let mut book = js::with_http_context(http_ctx, || {
            js::with_book_context(Some(book_ctx), || {
                js::with_source(source, || {
                    js::with_book_url(Some(book_url), || self.parser.book_info(source, &res.body, &res.url, book_url))
                })
            })
        });
        self.drain_logs();
        if book.book_url.trim().is_empty() { book.book_url = book_url.to_string(); }
        if book.origin.trim().is_empty() { book.origin = source.book_source_url.clone(); }
        if book.origin_name.is_none() { book.origin_name = Some(source.book_source_name.clone()); }
        if book.toc_url.as_deref().unwrap_or("").trim().is_empty() { book.toc_url = Some(book_url.to_string()); }
        Ok(book)
    }

    pub fn chapter_list(&self, source: &BookSource, toc_url: &str, book_url: &str) -> anyhow::Result<Vec<BookChapter>> {
        let mut all: Vec<BookChapter> = Vec::new();
        let mut seen_urls: HashSet<String> = HashSet::new();
        let mut queue: Vec<String> = vec![toc_url.to_string()];
        let mut visited_pages: HashSet<String> = HashSet::new();
        for _ in 0..20 {
            let current = match queue.pop() { Some(u) if !u.trim().is_empty() => u, _ => break };
            if !visited_pages.insert(current.clone()) { continue; }
            let res = self.fetch_rule(source, &current, "", 1, &source.book_source_url)?;
            if res.body.trim().is_empty() { break; }
            let http_ctx = self.source_ctx(source)?;
            let book_ctx = JsBookContext {
                book: json!({ "bookUrl": book_url, "tocUrl": toc_url }),
                chapter: json!({}),
            };
            let (chapters, next_urls) = js::with_http_context(http_ctx, || {
                js::with_book_context(Some(book_ctx), || {
                    js::with_source(source, || {
                        js::with_book_url(Some(book_url), || self.parser.chapter_list(source, &res.body, &res.url, Some(book_url)))
                    })
                })
            });
            self.drain_logs();
            for ch in chapters {
                let key = if ch.url.trim().is_empty() { format!("{}#{}", current, ch.index) } else { ch.url.clone() };
                if seen_urls.insert(key) {
                    let mut c = ch;
                    c.index = all.len() as i32;
                    all.push(c);
                }
            }
            for n in next_urls {
                let abs = absolute_url(&res.url, &n);
                if !abs.trim().is_empty() && !visited_pages.contains(&abs) {
                    queue.push(abs);
                }
            }
        }
        Ok(all)
    }

    pub fn content(&self, source: &BookSource, chapter_url: &str, book_url: &str, book_name: &str, chapter_title: &str, chapter_index: i32) -> anyhow::Result<String> {
        let mut all = String::new();
        let mut current = chapter_url.to_string();
        let mut visited: HashSet<String> = HashSet::new();
        for _ in 0..10 {
            if !visited.insert(current.clone()) { break; }
            let res = self.fetch_rule(source, &current, "", 1, &source.book_source_url)?;
            if res.body.trim().is_empty() {
                anyhow::bail!("正文响应为空（HTTP {}）", res.status);
            }
            let http_ctx = self.source_ctx(source)?;
            let book_ctx = JsBookContext {
                book: json!({ "bookUrl": book_url, "name": book_name }),
                chapter: json!({ "url": current, "title": chapter_title, "index": chapter_index }),
            };
            let base = current.clone();
            let part = js::with_http_context(http_ctx, || {
                js::with_book_context(Some(book_ctx), || {
                    js::with_source(source, || {
                        js::with_book_url(Some(book_url), || self.parser.content(source, &res.body, &base, Some(book_url)))
                    })
                })
            });
            self.drain_logs();
            if !part.is_empty() {
                if !all.is_empty() { all.push_str("\n"); }
                all.push_str(&part);
            }
            match self.parser.next_content_url(source, &res.body, &res.url) {
                Some(next) if !next.trim().is_empty() => {
                    let abs = absolute_url(&res.url, next.trim());
                    if abs.trim().is_empty() || visited.contains(&abs) { break; }
                    current = abs;
                }
                _ => break,
            }
        }
        if all.trim().is_empty() {
            anyhow::bail!("正文解析为空");
        }
        Ok(all)
    }
    pub fn explore_kinds(&self, source: &BookSource) -> anyhow::Result<Vec<ExploreKind>> {
        let ctx = self.source_ctx(source)?;
        let info_map = HashMap::new();
        let kinds = js::with_http_context(ctx, || {
            js::with_source(source, || parse_explore_kinds(source, &info_map))
        })?;
        self.drain_logs();
        Ok(kinds)
    }

}

fn resolve_explore_view_names(source: &BookSource, kinds: &mut [ExploreKind], info_map: &HashMap<String, String>) {
    for kind in kinds.iter_mut() {
        if kind.kind_type() == crate::model::book_source::ExploreKindType::Url { continue; }
        let Some(raw) = kind.view_name.as_deref().filter(|v| !v.trim().is_empty()) else { continue; };
        kind.view_name = crate::parser::js::eval_explore_view_name(raw, &source.book_source_url, info_map);
    }
}

fn looks_like_js_array_literal(text: &str) -> bool {
    let trimmed = text.trim();
    if !(trimmed.starts_with('[') && trimmed.ends_with(']')) { return false; }
    let head = &trimmed[1..trimmed.len().min(64)];
    let Some(open) = head.find('{') else { return false; };
    let after = head[open + 1..].trim_start();
    let Some(quote) = after.chars().next() else { return false; };
    if quote != '\'' && quote != '"' { return false; }
    after[quote.len_utf8()..].contains(quote)
}

fn normalize_relaxed_explore_json(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut in_string = false;
    let mut quote = '\0';
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            if escaped { escaped = false; normalized.push(ch); continue; }
            match ch {
                '\\' => { escaped = true; normalized.push(ch); }
                '\n' => normalized.push_str("\\n"),
                '\r' => normalized.push_str("\\r"),
                '\t' => normalized.push_str("\\t"),
                c if (c as u32) < 0x20 => normalized.push_str(&format!("\\u{:04x}", c as u32)),
                _ => { if ch == quote { in_string = false; } normalized.push(ch); }
            }
            continue;
        }
        match ch {
            '"' | '\'' => { in_string = true; quote = ch; normalized.push(ch); }
            '<' => normalized.push('{'),
            '>' => normalized.push('}'),
            _ => normalized.push(ch),
        }
    }
    normalized
}

fn parse_explore_kinds(source: &BookSource, info_map: &HashMap<String, String>) -> anyhow::Result<Vec<ExploreKind>> {
    let Some(raw) = source.explore_url.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(Vec::new());
    };
    let text = if let Some(script) = raw.strip_prefix("@js:") {
        crate::parser::js::eval_explore_kinds(script, &source.book_source_url, info_map)?
    } else if let Some(script) = raw.strip_prefix("<js>").and_then(|v| v.strip_suffix("</js>")) {
        crate::parser::js::eval_explore_kinds(script, &source.book_source_url, info_map)?
    } else {
        raw.to_string()
    };
    for json_text in [&text, &normalize_relaxed_explore_json(&text)] {
        if let Ok(kinds) = serde_json::from_str::<Vec<ExploreKind>>(json_text) {
            let mut kinds: Vec<ExploreKind> = kinds.into_iter().filter(|k| !k.title.trim().is_empty()).collect();
            resolve_explore_view_names(source, &mut kinds, info_map);
            return Ok(kinds);
        }
    }
    if looks_like_js_array_literal(&text) {
        if let Ok(escaped) = crate::parser::js::eval_explore_kinds(&text, &source.book_source_url, info_map) {
            if let Ok(kinds) = serde_json::from_str::<Vec<ExploreKind>>(escaped.trim()) {
                let mut kinds: Vec<ExploreKind> = kinds.into_iter().filter(|k| !k.title.trim().is_empty()).collect();
                if !kinds.is_empty() {
                    resolve_explore_view_names(source, &mut kinds, info_map);
                    return Ok(kinds);
                }
            }
        }
    }
    let splitter = regex::Regex::new(r"&{2,}|\r?\n|<br\s*/?>").unwrap();
    Ok(splitter.split(&text).filter_map(|item| {
        let item = item.trim();
        if item.is_empty() { return None; }
        let mut parts = item.splitn(2, "::");
        let title = parts.next().unwrap_or_default().trim();
        if title.is_empty() { return None; }
        let url = parts.next().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        Some(ExploreKind { title: title.to_string(), url, ..ExploreKind::default() })
    }).collect())
}
