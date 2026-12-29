use crate::crawler::fetcher::FetchResponse;
use crate::crawler::http_client::{HttpClient, ProxyMode};
use crate::crawler::source_session::SourceHttpContext;
use crate::crawler::url_analyzer::{absolute_url, analyze_url};
use crate::model::book::Book;
use crate::model::book_chapter::BookChapter;
use crate::model::book_source::{BookSource, ExploreKind};
use crate::model::search::SearchBook;
use crate::parser::js::{self, JsBookContext};
use crate::parser::rule_engine::RuleEngine;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::Duration;

/// 阻塞式 Legado 书源客户端：在原生单线程 UI 里直接调用。
/// Runtime 用 Arc 共享并支持 Clone，供 search_all 多线程并发复用同一套 HTTP 客户端与运行时。
#[derive(Clone)]
pub struct LegadoClient {
    http: HttpClient,
    parser: RuleEngine,
    rt: std::sync::Arc<tokio::runtime::Runtime>,
    user_ns: String,
}

impl LegadoClient {
    pub fn new(root_dir: &Path) -> anyhow::Result<Self> {
        let data_dir = root_dir.join("data");
        let state_dir = root_dir.join("cache").join("source-state");
        let _ = std::fs::create_dir_all(&state_dir);
        crate::crawler::webview_bridge::configure_root(root_dir);
        js::set_js_storage_dir(&state_dir);
        let http = HttpClient::new(20, None)?;
        // 读取主程序写入的网络设置（代理 / User-Agent），让首次启动的 worker 与后台预取/封面线程也使用同一配置。
        if let Ok(text) = std::fs::read_to_string(data_dir.join("network.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let mode_s = v.get("proxy_mode").and_then(|x| x.as_str()).unwrap_or("system");
                let mode = match mode_s {
                    "manual" => ProxyMode::Manual,
                    "direct" => ProxyMode::Direct,
                    _ => ProxyMode::System,
                };
                let proxy = v.get("proxy").and_then(|x| x.as_str()).unwrap_or("");
                let ua = v.get("user_agent").and_then(|x| x.as_str()).map(|s| s.to_string());
                let rp_mode = v.get("reverse_proxy_mode").and_then(|x| x.as_str()).unwrap_or("");
                let rp_strategy = v.get("reverse_proxy_strategy").and_then(|x| x.as_str()).unwrap_or("fixed");
                let rp = v.get("reverse_proxy").and_then(|x| x.as_str()).unwrap_or("");
                let rpk = v.get("reverse_proxy_key").and_then(|x| x.as_str()).unwrap_or("");
                let cfp = v.get("cf_proxy").and_then(|x| x.as_str()).unwrap_or("");
                let cfk = v.get("cf_proxy_key").and_then(|x| x.as_str()).unwrap_or("");
                // 旧 network.json 没有 enabled 字段：mode 非 off 视为启用
                let rp_enabled = v.get("reverse_proxy_enabled").and_then(|x| x.as_bool()).unwrap_or(rp_mode != "off");
                crate::crawler::reverse_proxy::set_from_mode(rp_enabled, rp_strategy == "auto", rp_mode, rp, rpk, cfp, cfk);
                if http.configure_network(mode, if proxy.trim().is_empty() { None } else { Some(proxy) }, ua.clone()).is_err() {
                    let _ = http.configure_network(ProxyMode::System, None, ua);
                }
            }
        }
        http.set_source_storage_dir(state_dir);
        js::set_js_http_client(http.clone());
        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()?,
        );
        Ok(Self { http, parser: RuleEngine::new()?, rt, user_ns: "local".to_string() })
    }

    /// 应用网络设置（代理模式/地址、默认 User-Agent、通用反代服务器与 key）。
    pub fn configure_network(
        &self,
        proxy_mode: &str,
        proxy: &str,
        user_agent: Option<String>,
        reverse_proxy_mode: &str,
        reverse_proxy_enabled: bool,
        reverse_proxy: &str,
        reverse_proxy_key: &str,
        cf_proxy: &str,
        cf_proxy_key: &str,
        reverse_proxy_strategy: &str,
    ) -> anyhow::Result<serde_json::Value> {
        let mode = match proxy_mode {
            "manual" => ProxyMode::Manual,
            "direct" => ProxyMode::Direct,
            _ => ProxyMode::System,
        };
        let proxy_opt = if proxy.trim().is_empty() { None } else { Some(proxy) };
        let status = self.http.configure_network(mode, proxy_opt, user_agent)?;
        crate::crawler::reverse_proxy::set_from_mode(
            reverse_proxy_enabled,
            reverse_proxy_strategy == "auto",
            reverse_proxy_mode,
            reverse_proxy,
            reverse_proxy_key,
            cf_proxy,
            cf_proxy_key,
        );
        Ok(json!({
            "proxy_active": status.active,
            "proxy_address": status.address,
            "user_agent": crate::crawler::http_client::current_user_agent(),
            "reverse_proxy_active": crate::crawler::reverse_proxy::reverse_proxy_config().is_some(),
            "reverse_proxy_enabled": reverse_proxy_enabled,
            "reverse_proxy_auto": reverse_proxy_strategy == "auto",
            "reverse_proxy_kind": crate::crawler::reverse_proxy::active_kind(),
        }))
    }

    fn source_ctx(&self, source: &BookSource) -> anyhow::Result<SourceHttpContext> {
        self.http.source_context(&self.user_ns, &source.book_source_url, None)
    }


    /// 执行书源 `loginCheckJs`：legado 在每次拿到响应后运行脚本，允许脚本
    /// 返回新的 StrResponse 替换当前响应（过验证/刷新 token/换线路）。
    fn apply_login_check(&self, source: &BookSource, res: FetchResponse, key: &str, page: i32) -> FetchResponse {
        let Some(script) = source.login_check_js.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return res;
        };
        let headers_obj: serde_json::Map<String, Value> = res
            .headers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), Value::String(v.clone())))
            .collect();
        let envelope = json!({
            "body": res.body.clone(),
            "url": res.url.clone(),
            "code": res.status,
            "headers": headers_obj,
            "isSuccessful": res.is_successful,
            "call_time": 0,
        });
        let envelope_text = envelope.to_string();
        let mut bindings = HashMap::new();
        bindings.insert("result".to_string(), js::resp_binding(&envelope));
        let Ok(ctx) = self.source_ctx(source) else { return res; };
        let output = js::with_http_context(ctx, || {
            js::with_source(source, || {
                js::with_search_context(key, page, || {
                    js::with_base_response(&envelope_text, || {
                        js::set_last_response(&envelope_text);
                        js::eval_js_with_bindings(script, &res.body, &res.url, &bindings)
                    })
                })
            })
        });
        self.drain_logs();
        let Ok(text) = output else { return res; };
        let trimmed = text.trim();
        if trimmed.is_empty() { return res; }
        let Ok(parsed) = serde_json::from_str::<Value>(trimmed) else { return res; };
        let is_envelope = parsed.get("__respEnvelope").and_then(|v| v.as_bool()).unwrap_or(false)
            || (parsed.get("body").is_some() && parsed.get("code").is_some());
        if !is_envelope { return res; }
        let body = parsed.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let url = parsed.get("url").and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty()).unwrap_or(&res.url).to_string();
        let status = parsed.get("code").and_then(|v| v.as_u64()).unwrap_or(res.status as u64) as u16;
        let headers: Vec<(String, String)> = parsed.get("headers").and_then(|v| v.as_object())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect())
            .unwrap_or_else(|| res.headers.clone());
        let is_successful = parsed.get("isSuccessful").and_then(|v| v.as_bool())
            .unwrap_or(status >= 200 && status < 300);
        FetchResponse { body, url, status, headers, is_successful, ..res }
    }
    fn fetch_rule(&self, source: &BookSource, rule: &str, key: &str, page: i32, base: &str) -> anyhow::Result<FetchResponse> {
        let ctx = self.source_ctx(source)?;
        let request_ctx = ctx.clone();
        let mut spec = js::with_http_context(ctx, || {
            js::with_source(source, || {
                js::with_search_context(key, page, || analyze_url(rule, key, page, base, source))
            })
        })?;
        if source.reverse_proxy.unwrap_or(false) {
            spec.url = crate::crawler::reverse_proxy::rewrite_url(&spec.url);
        }
        // 书源规则带 webView:true：由电脑端一隅助手用 WebView2 渲染页面后回填 HTML/URL/Cookie。
        if spec.web_view {
            return crate::crawler::webview_bridge::render(&spec, &request_ctx.session.cookies);
        }
        // 正常书源请求也必须走源级客户端：与 JS fetch/XHR 共用同一个 cookie jar，
        // 否则脚本里 `document.cookie`/fetch 建立的会话在下一次规则请求时丢失。
        let custom_proxy = spec
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .filter(|value| Some(*value) != request_ctx.proxy.as_deref());
        let body_js = spec.body_js.clone();
        let dns_ip = spec.dns_ip.clone();
        let client = if let Some(ip_str) = dns_ip.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            match (ip_str.parse::<std::net::IpAddr>(), url::Url::parse(&spec.url)) {
                (Ok(ip), Ok(parsed)) => {
                    let host = parsed.host_str().unwrap_or("").to_string();
                    let port = parsed.port_or_known_default().unwrap_or(443);
                    if host.is_empty() {
                        request_ctx.client.clone()
                    } else {
                        crate::crawler::http_client::build_source_client_with_dns(
                            request_ctx.timeout_secs,
                            request_ctx.proxy.as_deref(),
                            request_ctx.session.cookies.clone(),
                            &host, ip, port,
                        )?
                    }
                }
                _ => request_ctx.client.clone(),
            }
        } else if let Some(proxy) = custom_proxy {
            if spec.follow_redirects {
                crate::crawler::http_client::build_source_client(
                    request_ctx.timeout_secs,
                    Some(proxy),
                    request_ctx.session.cookies.clone(),
                )?
            } else {
                crate::crawler::http_client::build_source_client_no_redirect(
                    request_ctx.timeout_secs,
                    Some(proxy),
                    request_ctx.session.cookies.clone(),
                )?
            }
        } else if spec.follow_redirects {
            request_ctx.client.clone()
        } else {
            request_ctx.client_no_redirect.clone()
        };
        let mut res = self.rt.block_on(request_ctx.session.request(&client, spec, source.concurrent_rate.as_deref()))?;
        let target_url = crate::crawler::reverse_proxy::unwrap_url_str(&res.url);
        if target_url != res.url {
            res.url = target_url;
            res.body = crate::crawler::reverse_proxy::normalize_proxied_html(&res.body);
        }
        if let Some(script) = body_js.as_deref() {
            let ctx = self.source_ctx(source)?;
            let out = js::with_http_context(ctx, || {
                js::with_source(source, || {
                    js::with_search_context(key, page, || {
                        js::eval_js_url(script, &res.body, key, page, &source.book_source_url, &res.url)
                    })
                })
            });
            self.drain_logs();
            if let Ok(body) = out { res.body = body; }
        }
        Ok(self.apply_login_check(source, res, key, page))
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
        // 分页目录最多解析的页数。仅作防失控保护：正常目录靠 visited_pages 去重，
        // 不再像旧实现那样固定 20 页（50 章/页时会把 1000 章以上的书截断）。
        const MAX_TOC_PAGES: usize = 200;
        let mut all: Vec<BookChapter> = Vec::new();
        let mut seen_urls: HashSet<String> = HashSet::new();
        // 分页目录必须按页顺序合并：nextTocUrl 返回的是按页码升序的地址列表，
        // 用栈（pop 尾部）会把最后一页最先处理，整本目录倒序。
        let mut queue: VecDeque<String> = VecDeque::from([toc_url.to_string()]);
        let mut visited_pages: HashSet<String> = HashSet::new();
        // chapterList 规则以 - 开头（站点目录倒序）时，整份目录合并完成后统一反转一次，
        // 与 legado BookChapterList 一致；不能每页各自反转。
        let mut reverse_all = false;
        for _ in 0..MAX_TOC_PAGES {
            let current = match queue.pop_front() { Some(u) if !u.trim().is_empty() => u, _ => break };
            if !visited_pages.insert(current.clone()) { continue; }
            let res = self.fetch_rule(source, &current, "", 1, &source.book_source_url)?;
            if res.body.trim().is_empty() { break; }
            let http_ctx = self.source_ctx(source)?;
            let book_ctx = JsBookContext {
                book: json!({ "bookUrl": book_url, "tocUrl": toc_url }),
                chapter: json!({}),
            };
            let (chapters, next_urls, reverse) = js::with_http_context(http_ctx, || {
                js::with_book_context(Some(book_ctx), || {
                    js::with_source(source, || {
                        js::with_book_url(Some(book_url), || self.parser.chapter_list_page(source, &res.body, &res.url, Some(book_url)))
                    })
                })
            });
            self.drain_logs();
            if reverse { reverse_all = true; }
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
                    queue.push_back(abs);
                }
            }
        }
        if reverse_all {
            all.reverse();
            for (index, c) in all.iter_mut().enumerate() {
                c.index = index as i32;
            }
        }
        Ok(all)
    }

    pub fn content(&self, source: &BookSource, chapter_url: &str, book_url: &str, book_name: &str, chapter_title: &str, chapter_index: i32) -> anyhow::Result<String> {
        let mut all = String::new();
        let mut current = chapter_url.to_string();
        let mut visited: HashSet<String> = HashSet::new();
        let mut last_status: u16 = 0;
        for _ in 0..10 {
            if !visited.insert(current.clone()) { break; }
            let res = self.fetch_rule(source, &current, "", 1, &source.book_source_url)?;
            last_status = res.status;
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
            if last_status >= 400 {
                anyhow::bail!("正文请求失败（HTTP {}）", last_status);
            }
            anyhow::bail!("正文解析为空");
        }
        Ok(all)
    }
    /// 通用 HTTP GET 原始字节（Web 端封面/正文图片与书源 JSON 导入用）。
    /// 已带反代前缀且开启自动切换时，失败后换另一条线路重试一次。
    pub fn fetch_bytes(&self, url: &str, referer: Option<&str>, timeout_secs: u64) -> anyhow::Result<Vec<u8>> {
        self.fetch_bytes_ex(url, referer, timeout_secs, false)
    }

    /// 与 fetch_bytes 相同；use_reverse_proxy=true 时先按当前反代配置改写 URL（受总开关与策略控制）。
    pub fn fetch_bytes_ex(&self, url: &str, referer: Option<&str>, timeout_secs: u64, use_reverse_proxy: bool) -> anyhow::Result<Vec<u8>> {
        let client = self.http.client();
        let mut current = if use_reverse_proxy {
            crate::crawler::reverse_proxy::rewrite_url(url)
        } else {
            url.to_string()
        };
        let mut switched = false;
        loop {
            let mut req = client.get(&current).timeout(Duration::from_secs(timeout_secs.clamp(1, 60)));
            if let Some(r) = referer.filter(|s| !s.trim().is_empty()) {
                req = req.header("Referer", r);
            }
            let result = self.rt.block_on(async move {
                let resp = req.send().await?;
                if !resp.status().is_success() {
                    anyhow::bail!("HTTP {}", resp.status());
                }
                let b = resp.bytes().await?;
                if b.len() > 16 * 1024 * 1024 {
                    anyhow::bail!("响应过大（{} 字节）", b.len());
                }
                Ok::<Vec<u8>, anyhow::Error>(b.to_vec())
            });
            match result {
                Ok(bytes) => return Ok(bytes),
                Err(e) => {
                    if !switched {
                        if let Some(next) = crate::crawler::reverse_proxy::retry_url_on_failure(&current) {
                            current = next;
                            switched = true;
                            continue;
                        }
                    }
                    return Err(e);
                }
            }
        }
    }

    pub fn fetch_text(&self, url: &str, referer: Option<&str>, timeout_secs: u64) -> anyhow::Result<String> {
        let bytes = self.fetch_bytes(url, referer, timeout_secs)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// 应用内更新清单请求：DNS 解析 IPv4 优先（IPv6 仅作回退）。
    pub fn fetch_text_update(&self, url: &str, timeout_secs: u64) -> anyhow::Result<String> {
        let client = self.http.update_client(timeout_secs).map_err(|e| anyhow::anyhow!("创建更新连接失败: {}", e))?;
        let req = client.get(url).timeout(Duration::from_secs(timeout_secs.clamp(1, 60)));
        let bytes = self.rt.block_on(async move {
            let resp = req.send().await?;
            if !resp.status().is_success() {
                anyhow::bail!("HTTP {}", resp.status());
            }
            let b = resp.bytes().await?;
            if b.len() > 16 * 1024 * 1024 {
                anyhow::bail!("响应过大（{} 字节）", b.len());
            }
            Ok::<Vec<u8>, anyhow::Error>(b.to_vec())
        })?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// 流式下载到本地文件（应用内自更新用）：返回 (字节数, SHA-256 十六进制小写)。
    /// 超过 `max_bytes` 立即中止；`progress(已下载, 总长度提示)` 在每个分块后回调。
    /// 显式发送 `Accept-Encoding: identity`，避免压缩包被 HTTP 层透明解压。
    pub fn download_to_file(
        &self,
        url: &str,
        dest: &Path,
        max_bytes: u64,
        timeout_secs: u64,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> anyhow::Result<(u64, String)> {
        let client = self.http.client();
        self.download_with_client(client, url, dest, max_bytes, timeout_secs, progress)
    }

    /// 应用内更新包下载：与 download_to_file 相同，但 DNS 解析 IPv4 优先（IPv6 仅作回退）。
    pub fn download_to_file_update(
        &self,
        url: &str,
        dest: &Path,
        max_bytes: u64,
        timeout_secs: u64,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> anyhow::Result<(u64, String)> {
        let client = self.http.update_client(timeout_secs).map_err(|e| anyhow::anyhow!("创建更新连接失败: {}", e))?;
        self.download_with_client(client, url, dest, max_bytes, timeout_secs, progress)
    }

    fn download_with_client(
        &self,
        client: reqwest::Client,
        url: &str,
        dest: &Path,
        max_bytes: u64,
        timeout_secs: u64,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> anyhow::Result<(u64, String)> {
        use sha2::{Digest as _, Sha256};
        use std::io::Write as _;
        let req = client
            .get(url)
            .timeout(Duration::from_secs(timeout_secs.clamp(10, 600)))
            .header("Accept-Encoding", "identity");
        let mut file = std::fs::File::create(dest)?;
        let mut hasher = Sha256::new();
        let mut written = 0u64;
        self.rt.block_on(async {
            let mut resp = req.send().await?;
            if !resp.status().is_success() {
                anyhow::bail!("HTTP {}", resp.status());
            }
            let total = resp.content_length();
            progress(0, total);
            while let Some(chunk) = resp.chunk().await? {
                written += chunk.len() as u64;
                if written > max_bytes {
                    anyhow::bail!("响应过大（超过 {} 字节）", max_bytes);
                }
                file.write_all(&chunk)?;
                hasher.update(&chunk);
                progress(written, total);
            }
            Ok::<(), anyhow::Error>(())
        })?;
        file.flush()?;
        Ok((written, hex::encode(hasher.finalize())))
    }

    /// WebDAV 请求（备份/恢复，对齐 legado-eink AppWebDav）：method 为 PROPFIND/MKCOL/PUT/GET/DELETE，
    /// 返回 (状态码, 响应体)。
    pub fn webdav_request(&self, method: &str, url: &str, account: &str, password: &str, body: Option<Vec<u8>>, depth: &str, timeout_secs: u64) -> anyhow::Result<(u16, Vec<u8>)> {
        use base64::Engine as _;
        let client = self.http.client();
        let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| anyhow::anyhow!("bad method: {}", e))?;
        let mut req = client.request(m, url).timeout(Duration::from_secs(timeout_secs.clamp(1, 120)));
        if !account.is_empty() || !password.is_empty() {
            let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", account, password));
            req = req.header("Authorization", format!("Basic {}", token));
        }
        if !depth.is_empty() { req = req.header("Depth", depth); }
        if let Some(b) = body { req = req.body(b); }
        let (status, bytes) = self.rt.block_on(async move {
            let resp = req.send().await?;
            let st = resp.status().as_u16();
            let b = resp.bytes().await?;
            Ok::<(u16, Vec<u8>), anyhow::Error>((st, b.to_vec()))
        })?;
        Ok((status, bytes))
    }

    /// 反馈服务端请求代理（提交/查询）：复用引擎 HTTP 栈与代理/UA 设置。
    /// 返回 (HTTP 状态码, 响应文本)，非 2xx 也返回状态码交给调用方处理。
    pub fn feedback_request(
        &self,
        method: &str,
        url: &str,
        device_id: &str,
        token: &str,
        body: Option<String>,
        timeout_secs: u64,
    ) -> anyhow::Result<(u16, String)> {
        let client = self.http.client();
        let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| anyhow::anyhow!("bad method: {}", e))?;
        let mut req = client.request(m, url).timeout(Duration::from_secs(timeout_secs.clamp(1, 60)));
        req = req.header("Content-Type", "application/json");
        if !device_id.trim().is_empty() {
            req = req.header("X-Feedback-Device", device_id.trim());
        }
        if !token.trim().is_empty() {
            req = req.header("X-Feedback-Token", token.trim());
        }
        if let Some(b) = body {
            req = req.body(b);
        }
        let (st, text) = self.rt.block_on(async move {
            let resp = req.send().await?;
            let st = resp.status().as_u16();
            let bytes = resp.bytes().await?;
            if bytes.len() > 2 * 1024 * 1024 {
                anyhow::bail!("反馈服务端响应过大（{} 字节）", bytes.len());
            }
            Ok::<(u16, String), anyhow::Error>((st, String::from_utf8_lossy(&bytes).into_owned()))
        })?;
        Ok((st, text))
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
    let splitter = crate::util::regex_cache::cached_regex(r"&{2,}|\r?\n|<br\s*/?>").expect("固定正则");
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// 5xx 错误页不是空响应：不能丢给 #nr1 解析后报「正文解析为空」，要报出 HTTP 状态。
    #[test]
    fn content_reports_http_status_instead_of_empty_parse() {
        let _guard = crate::crawler::reverse_proxy::TEST_STATE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut sock) = stream else { break };
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let body = "error code: 502";
                let resp = format!(
                    "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                let _ = sock.write_all(resp.as_bytes());
                let _ = sock.flush();
            }
        });
        let dir = std::env::temp_dir().join(format!("legado-content-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // 不调用 LegadoClient::new：它会用 OnceLock 设置 webview 桥的全局根目录，
        // 并行跑测试时会干扰 webview_bridge 的队列测试。
        let http = HttpClient::new(20, None).unwrap();
        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(),
        );
        let client = LegadoClient { http, parser: RuleEngine::new().unwrap(), rt, user_ns: "local".to_string() };
        let source: BookSource = serde_json::from_value(json!({
            "bookSourceName": "Mock",
            "bookSourceUrl": format!("http://{addr}"),
            "ruleContent": {"content": "@css:#nr1@html"}
        })).unwrap();
        let err = client.content(
            &source,
            &format!("http://{addr}/ch1.html"),
            &format!("http://{addr}/b"),
            "B",
            "C1",
            0,
        ).unwrap_err().to_string();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(err.contains("HTTP 502"), "应报 HTTP 状态而不是解析为空，实际: {err}");
    }

    /// 分页目录要按页码顺序合并（1 → 2 → 3），不能把后续页倒着拼到前面。
    #[test]
    fn chapter_list_merges_paginated_toc_in_page_order() {
        let _guard = crate::crawler::reverse_proxy::TEST_STATE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crawler::reverse_proxy::set_reverse_proxy(None, None);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let pages = [
                ("/toc/", vec![("第1章", "/c/1.html"), ("第2章", "/c/2.html")]),
                ("/toc/2/", vec![("第3章", "/c/3.html"), ("第4章", "/c/4.html")]),
                ("/toc/3/", vec![("第5章", "/c/5.html"), ("第6章", "/c/6.html")]),
            ];
            for stream in listener.incoming() {
                let Ok(mut sock) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let items = pages.iter().find(|(p, _)| *p == path).map(|(_, v)| v.clone()).unwrap_or_default();
                let mut html = String::from("<html><body><div id=\"alllist\"><ul class=\"last9\"><li class=\"title\">x</li>");
                for (t, u) in items {
                    html.push_str(&format!("<li><a href=\"{u}\">{t}</a></li>"));
                }
                html.push_str("</ul></div><select id=\"indexselect\"><option value=\"/toc/\">1</option><option value=\"/toc/2/\">2</option><option value=\"/toc/3/\">3</option></select></body></html>");
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = sock.write_all(resp.as_bytes());
                let _ = sock.flush();
            }
        });
        let http = HttpClient::new(20, None).unwrap();
        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(),
        );
        let client = LegadoClient { http, parser: RuleEngine::new().unwrap(), rt, user_ns: "local".to_string() };
        let source: BookSource = serde_json::from_value(json!({
            "bookSourceName": "Mock",
            "bookSourceUrl": format!("http://{addr}"),
            "ruleToc": {
                "chapterList": "@css:ul.last9>li:not(.title)",
                "chapterName": "@css:a@text",
                "chapterUrl": "@css:a@href",
                "nextTocUrl": "@css:select#indexselect>option@value"
            }
        })).unwrap();
        let chapters = client.chapter_list(&source, &format!("http://{addr}/toc/"), &format!("http://{addr}/book")).unwrap();
        let titles: Vec<String> = chapters.iter().map(|c| c.title.clone()).collect();
        assert_eq!(titles, vec!["第1章", "第2章", "第3章", "第4章", "第5章", "第6章"], "分页目录顺序错误: {titles:?}");
        let urls: Vec<String> = chapters.iter().map(|c| c.url.clone()).collect();
        assert_eq!(urls, vec![
            format!("http://{addr}/c/1.html"), format!("http://{addr}/c/2.html"),
            format!("http://{addr}/c/3.html"), format!("http://{addr}/c/4.html"),
            format!("http://{addr}/c/5.html"), format!("http://{addr}/c/6.html"),
        ]);
    }

    /// chapterList 以 - 开头（站点目录倒序）时：先按页合并，最后整表反转一次，
    /// 而不是每页各自反转（否则页顺序仍是反的）。
    #[test]
    fn chapter_list_reverses_whole_toc_for_minus_prefix() {
        let _guard = crate::crawler::reverse_proxy::TEST_STATE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crawler::reverse_proxy::set_reverse_proxy(None, None);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let pages = [
                ("/toc/", vec![("第6章", "/c/6.html"), ("第5章", "/c/5.html")]),
                ("/toc/2/", vec![("第4章", "/c/4.html"), ("第3章", "/c/3.html")]),
                ("/toc/3/", vec![("第2章", "/c/2.html"), ("第1章", "/c/1.html")]),
            ];
            for stream in listener.incoming() {
                let Ok(mut sock) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let items = pages.iter().find(|(p, _)| *p == path).map(|(_, v)| v.clone()).unwrap_or_default();
                let mut html = String::from("<html><body><div id=\"alllist\"><ul class=\"last9\"><li class=\"title\">x</li>");
                for (t, u) in items {
                    html.push_str(&format!("<li><a href=\"{u}\">{t}</a></li>"));
                }
                html.push_str("</ul></div><select id=\"indexselect\"><option value=\"/toc/\">1</option><option value=\"/toc/2/\">2</option><option value=\"/toc/3/\">3</option></select></body></html>");
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = sock.write_all(resp.as_bytes());
                let _ = sock.flush();
            }
        });
        let http = HttpClient::new(20, None).unwrap();
        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(),
        );
        let client = LegadoClient { http, parser: RuleEngine::new().unwrap(), rt, user_ns: "local".to_string() };
        let source: BookSource = serde_json::from_value(json!({
            "bookSourceName": "MockMinus",
            "bookSourceUrl": format!("http://{addr}"),
            "ruleToc": {
                "chapterList": "-@css:ul.last9>li:not(.title)",
                "chapterName": "@css:a@text",
                "chapterUrl": "@css:a@href",
                "nextTocUrl": "@css:select#indexselect>option@value"
            }
        })).unwrap();
        let chapters = client.chapter_list(&source, &format!("http://{addr}/toc/"), &format!("http://{addr}/book")).unwrap();
        let titles: Vec<String> = chapters.iter().map(|c| c.title.clone()).collect();
        assert_eq!(titles, vec!["第1章", "第2章", "第3章", "第4章", "第5章", "第6章"], "整表反转顺序错误: {titles:?}");
        assert!(chapters.iter().enumerate().all(|(i, c)| c.index == i as i32), "index 应重新编号");
    }

    /// 分页目录超过 20 页也要全部解析（旧实现固定 20 页会把 1000 章以上的书截断）。
    #[test]
    fn chapter_list_reads_more_than_twenty_pages() {
        let _guard = crate::crawler::reverse_proxy::TEST_STATE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crawler::reverse_proxy::set_reverse_proxy(None, None);
        const PAGES: usize = 25;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut sock) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let page = path.trim_matches('/').strip_prefix("toc").and_then(|r| r.strip_prefix('/')).and_then(|r| r.parse::<usize>().ok()).unwrap_or(1);
                let mut html = String::from("<html><body><div id=\"alllist\"><ul class=\"last9\"><li class=\"title\">x</li>");
                for k in 0..2 {
                    let num = (page - 1) * 2 + k + 1;
                    html.push_str(&format!("<li><a href=\"/c/{num}.html\">第{num}章</a></li>"));
                }
                html.push_str("</ul></div><select id=\"indexselect\">");
                for p in 1..=PAGES {
                    let v = if p == 1 { "/toc/".to_string() } else { format!("/toc/{p}/") };
                    html.push_str(&format!("<option value=\"{v}\">{p}</option>"));
                }
                html.push_str("</select></body></html>");
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = sock.write_all(resp.as_bytes());
                let _ = sock.flush();
            }
        });
        let http = HttpClient::new(20, None).unwrap();
        let rt = std::sync::Arc::new(
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(),
        );
        let client = LegadoClient { http, parser: RuleEngine::new().unwrap(), rt, user_ns: "local".to_string() };
        let source: BookSource = serde_json::from_value(json!({
            "bookSourceName": "MockManyPages",
            "bookSourceUrl": format!("http://{addr}"),
            "ruleToc": {
                "chapterList": "@css:ul.last9>li:not(.title)",
                "chapterName": "@css:a@text",
                "chapterUrl": "@css:a@href",
                "nextTocUrl": "@css:select#indexselect>option@value"
            }
        })).unwrap();
        let chapters = client.chapter_list(&source, &format!("http://{addr}/toc/"), &format!("http://{addr}/book")).unwrap();
        assert_eq!(chapters.len(), PAGES * 2, "超过 20 页的目录不能被截断");
        assert_eq!(chapters.first().map(|c| c.title.as_str()), Some("第1章"));
        assert_eq!(chapters.last().map(|c| c.title.as_str()), Some("第50章"));
    }
}
