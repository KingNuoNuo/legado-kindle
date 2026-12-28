//! 通用前缀反代（gh-proxy 风格）的客户端改写逻辑。
//!
//! 服务器地址 / key 来自 APP 网络设置：`{base}/p/{key}/{scheme}/{host}{path}?{query}`。
//! 只有网络设置里填了 base 和 key、且当前书源勾选了「反代」时才改写请求 URL。
//! 选择方式支持固定选择（按模式卡选一套）与自动选择（两套候选按请求失败自动切换）。

use regex::Regex;
use std::net::IpAddr;
use std::sync::{OnceLock, RwLock};
use url::Url;

#[derive(Clone, Debug)]
pub struct ReverseProxyConfig {
    pub base: String,
    pub key: String,
}

#[derive(Clone, Default)]
struct State {
    /// 反代总开关；关闭时不改写任何请求。
    enabled: bool,
    /// true = 自动选择；false = 固定选择（按 mode 决定）。
    auto: bool,
    /// 当前生效候选：0 无，1 自建服务器，2 Cloudflare Worker。
    active_kind: u8,
    active: Option<ReverseProxyConfig>,
    self_cfg: Option<ReverseProxyConfig>,
    cf_cfg: Option<ReverseProxyConfig>,
}

static STATE: OnceLock<RwLock<State>> = OnceLock::new();

fn state() -> &'static RwLock<State> {
    STATE.get_or_init(|| RwLock::new(State::default()))
}

fn kind_name(kind: u8) -> &'static str {
    match kind { 1 => "self", 2 => "cf", _ => "off" }
}

fn endpoint(base: &str, key: &str) -> Option<ReverseProxyConfig> {
    let base = base.trim().trim_end_matches('/').to_string();
    let key = key.trim().to_string();
    let valid = !base.is_empty()
        && !key.is_empty()
        && (base.starts_with("http://") || base.starts_with("https://"));
    if valid { Some(ReverseProxyConfig { base, key }) } else { None }
}

/// 仅设置当前生效的一套反代（测试与旧调用使用）；关闭时传 None。
pub fn set_reverse_proxy(base: Option<String>, key: Option<String>) {
    let cfg = match (base.as_deref(), key.as_deref()) {
        (Some(b), Some(k)) => endpoint(b, k),
        _ => None,
    };
    let mut st = state().write().unwrap_or_else(|e| e.into_inner());
    st.enabled = cfg.is_some();
    st.auto = false;
    st.self_cfg = None;
    st.cf_cfg = None;
    st.active_kind = if cfg.is_some() { 1 } else { 0 };
    st.active = cfg;
}

/// 按总开关 + 选择方式应用。
/// - `enabled=false`：不改写任何请求（保留两套配置，切回开启后恢复）。
/// - `enabled=true, auto=true`：两套都作为候选，mode=cf 优先 Worker、否则优先自建，首选未配置则退到另一套。
/// - `enabled=true, auto=false`：只用首选线路（mode=self / cf，off 与未知值沿用旧兼容逻辑）。
pub fn set_from_mode(enabled: bool, auto: bool, mode: &str, self_base: &str, self_key: &str, cf_base: &str, cf_key: &str) {
    let self_cfg = endpoint(self_base, self_key);
    let cf_cfg = endpoint(cf_base, cf_key);
    let (active_kind, active) = if !enabled {
        (0, None)
    } else if auto {
        let prefer_cf = mode.trim() == "cf";
        if prefer_cf && cf_cfg.is_some() {
            (2, cf_cfg.clone())
        } else if !prefer_cf && self_cfg.is_some() {
            (1, self_cfg.clone())
        } else if cf_cfg.is_some() {
            (2, cf_cfg.clone())
        } else if self_cfg.is_some() {
            (1, self_cfg.clone())
        } else {
            (0, None)
        }
    } else {
        match mode.trim() {
            "self" => (1, self_cfg.clone()),
            "cf" => (2, cf_cfg.clone()),
            "off" => (0, None),
            _ => {
                if self_cfg.is_some() { (1, self_cfg.clone()) }
                else if cf_cfg.is_some() { (2, cf_cfg.clone()) }
                else { (0, None) }
            }
        }
    };
    let mut st = state().write().unwrap_or_else(|e| e.into_inner());
    st.enabled = enabled;
    st.auto = auto;
    st.self_cfg = self_cfg;
    st.cf_cfg = cf_cfg;
    st.active_kind = active_kind;
    st.active = active;
}

pub fn reverse_proxy_config() -> Option<ReverseProxyConfig> {
    state().read().unwrap_or_else(|e| e.into_inner()).active.clone()
}

/// 当前生效的反代候选类型：0 无，1 自建服务器，2 Cloudflare Worker。
pub fn active_kind() -> u8 {
    state().read().unwrap_or_else(|e| e.into_inner()).active_kind
}

/// 自动选择模式下请求失败时调用：把当前生效候选切到另一套，并返回替换前缀后的重试地址。
/// 固定选择模式、当前 URL 不走反代、或另一套未配置时返回 None，不改变状态。
pub fn retry_url_on_failure(url: &str) -> Option<String> {
    let mut st = state().write().unwrap_or_else(|e| e.into_inner());
    if !st.enabled || !st.auto { return None; }
    let active = st.active.clone()?;
    let prefix = format!("{}/p/{}/", active.base, active.key);
    if !url.starts_with(&prefix) { return None; }
    let (next_kind, next_cfg) = match st.active_kind {
        1 => (2u8, st.cf_cfg.clone()),
        2 => (1u8, st.self_cfg.clone()),
        _ => return None,
    };
    let next = next_cfg?;
    if next.base == active.base && next.key == active.key { return None; }
    let new_prefix = format!("{}/p/{}/", next.base, next.key);
    let new_url = format!("{}{}", new_prefix, &url[prefix.len()..]);
    let from_kind = st.active_kind;
    st.active_kind = next_kind;
    st.active = Some(next);
    eprintln!("[reverse_proxy] auto switch {} -> {}", kind_name(from_kind), kind_name(next_kind));
    Some(new_url)
}

pub fn rewrite_url(raw: &str) -> String {
    let Some(cfg) = reverse_proxy_config() else { return raw.to_string() };
    let Ok(url) = Url::parse(raw) else { return raw.to_string() };
    let scheme = url.scheme();
    if scheme != "http" && scheme != "https" { return raw.to_string(); }
    let Some(host) = url.host_str() else { return raw.to_string() };
    if host.is_empty() || is_local_host(host) { return raw.to_string(); }
    // 已经是反代地址：不再二次加前缀
    let prefix = format!("{}/p/{}/", cfg.base, cfg.key);
    if raw.starts_with(&prefix) { return raw.to_string(); }
    // 目标就是反代服务器本身（例如同机部署的书库站）：直连
    if let Ok(base_url) = Url::parse(&cfg.base) {
        if base_url.host_str() == Some(host)
            && base_url.port_or_known_default() == url.port_or_known_default()
        {
            return raw.to_string();
        }
    }
    let mut hostport = host.to_string();
    if let Some(port) = url.port() {
        hostport = format!("{}:{}", host, port);
    }
    let mut out = format!("{}/p/{}/{}/{}", cfg.base, cfg.key, scheme, hostport);
    out.push_str(url.path());
    if let Some(q) = url.query() {
        out.push('?');
        out.push_str(q);
    }
    out
}

/// 识别 {base}/p/{key}/{scheme}/{hostport}{path}?{query} 形式并还原为
/// {scheme}://{hostport}{path}?{query}；不是反代地址时返回 None。
pub(crate) fn unwrap_proxy_url(url: &Url) -> Option<Url> {
    let scheme = url.scheme();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let path = url.path();
    let mut cursor = 0usize;
    while let Some(found) = path[cursor..].find("/p/") {
        let start = cursor + found + 3;
        if let Some(target) = parse_proxy_path(&path[start..], url.query()) {
            return Some(target);
        }
        cursor = start;
    }
    None
}

fn parse_proxy_path(rest: &str, query: Option<&str>) -> Option<Url> {
    let (key, rest) = rest.split_once('/')?;
    if key.is_empty() {
        return None;
    }
    let (scheme, rest) = rest.split_once('/')?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let (hostport, target_path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if hostport.is_empty() || hostport.contains('@') || hostport.contains('#') || hostport.contains('?') {
        return None;
    }
    let mut target = format!("{scheme}://{hostport}{target_path}");
    if let Some(query) = query {
        target.push('?');
        target.push_str(query);
    }
    let parsed = Url::parse(&target).ok()?;
    match parsed.host_str() {
        Some(host) if !host.is_empty() => Some(parsed),
        _ => None,
    }
}

/// 把反代 URL 还原为目标站点 URL；不是反代 URL 时原样返回。
pub(crate) fn unwrap_url_str(raw: &str) -> String {
    let Ok(url) = Url::parse(raw) else { return raw.to_string(); };
    unwrap_proxy_url(&url).map(|u| u.to_string()).unwrap_or_else(|| raw.to_string())
}

/// 还原响应正文里的反代相对路径（自建反代会把 HTML/CSS 中的链接改写成
/// /p/<key>/<scheme>/<host>/...）。不改写则书源规则拿到的 href/src 会是
/// 代理路径，拼上站点地址后得到失效链接，且 CF 线路不重写正文，两条线路行为不一致。
pub(crate) fn normalize_proxied_html(body: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r#"(?i)/p/[^/\s"'<>]+/(https?)/([^/\s"'<>]+)"#).unwrap()
    });
    re.replace_all(body, "$1://$2").into_owned()
}

fn is_local_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".local") || h.ends_with(".localhost") || h.ends_with(".internal") {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified(),
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
    }
    false
}

/// 测试里会改写反代全局状态，跨模块的测试用它串行化。
#[cfg(test)]
pub(crate) static TEST_STATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_rules() {
        let _guard = TEST_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_reverse_proxy(Some("http://proxy.example:18080/".into()), Some("k1".into()));
        assert_eq!(rewrite_url("https://www.biqug5.com/sort/1/1/"), "http://proxy.example:18080/p/k1/https/www.biqug5.com/sort/1/1/");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "http://proxy.example:18080/p/k1/https/www.biqug5.com/");
        // already proxied
        let p = "http://proxy.example:18080/p/k1/https/www.biqug5.com/x";
        assert_eq!(rewrite_url(p), p);
        // proxy server itself
        assert_eq!(rewrite_url("http://proxy.example:18080/book/1"), "http://proxy.example:18080/book/1");
        // local host untouched
        assert_eq!(rewrite_url("http://127.0.0.1:8080/a"), "http://127.0.0.1:8080/a");
        // disabled when key empty
        set_reverse_proxy(Some("http://proxy.example:18080".into()), Some("".into()));
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "https://www.biqug5.com/");
        set_reverse_proxy(None, None);

        // 总开关关闭：两套配置保留但不改写请求，也不触发切换
        set_from_mode(false, true, "self", "http://proxy.example:18080", "k1", "https://cf.example.workers.dev", "k2");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "https://www.biqug5.com/");
        assert_eq!(retry_url_on_failure("http://proxy.example:18080/p/k1/https/www.biqug5.com/"), None);
        // 自动选择：自建首选，失败切到 Worker，再失败切回自建
        set_from_mode(true, true, "self", "http://proxy.example:18080", "k1", "https://cf.example.workers.dev", "k2");
        let u = rewrite_url("https://www.biqug5.com/sort/1/1/");
        assert_eq!(u, "http://proxy.example:18080/p/k1/https/www.biqug5.com/sort/1/1/");
        let u2 = retry_url_on_failure(&u).expect("switch to cf");
        assert_eq!(u2, "https://cf.example.workers.dev/p/k2/https/www.biqug5.com/sort/1/1/");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "https://cf.example.workers.dev/p/k2/https/www.biqug5.com/");
        let u3 = retry_url_on_failure(&u2).expect("switch back to self");
        assert_eq!(u3, u);
        // 非反代地址 / 固定模式不切换
        assert_eq!(retry_url_on_failure("https://www.biqug5.com/"), None);
        set_from_mode(true, false, "self", "http://proxy.example:18080", "k1", "https://cf.example.workers.dev", "k2");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "http://proxy.example:18080/p/k1/https/www.biqug5.com/");
        assert_eq!(retry_url_on_failure(&u), None);
        // 固定选择只走首选：首选 Worker 时用 Worker
        set_from_mode(true, false, "cf", "http://proxy.example:18080", "k1", "https://cf.example.workers.dev", "k2");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "https://cf.example.workers.dev/p/k2/https/www.biqug5.com/");
        // 自动选择首选 Worker
        set_from_mode(true, true, "cf", "http://proxy.example:18080", "k1", "https://cf.example.workers.dev", "k2");
        assert_eq!(rewrite_url("https://www.biqug5.com/"), "https://cf.example.workers.dev/p/k2/https/www.biqug5.com/");
        // 自动选择但备用未配置：切换返回 None 且保持首选
        set_from_mode(true, true, "self", "http://proxy.example:18080", "k1", "", "");
        let only = rewrite_url("https://www.biqug5.com/");
        assert_eq!(only, "http://proxy.example:18080/p/k1/https/www.biqug5.com/");
        assert_eq!(retry_url_on_failure(&only), None);
        set_reverse_proxy(None, None);
    }

    #[test]
    fn unwrap_proxy_url_roundtrip_and_html_normalize() {
        let direct = Url::parse("https://www.example.com:8443/search?q=a%20b&page=2").unwrap();
        let proxied = Url::parse(
            "https://cf.example.workers.dev/p/secret/https/www.example.com:8443/search?q=a%20b&page=2",
        ).unwrap();
        assert_eq!(unwrap_proxy_url(&proxied).as_ref(), Some(&direct));
        let prefixed = Url::parse("http://proxy.example/base/p/secret/http/www.example.com/").unwrap();
        assert_eq!(unwrap_proxy_url(&prefixed).unwrap().as_str(), "http://www.example.com/");
        assert!(unwrap_proxy_url(&Url::parse("https://www.example.com/article/1").unwrap()).is_none());
        assert_eq!(
            unwrap_url_str("https://cf.example.workers.dev/p/k2/https/www.example.com/list?p=2"),
            "https://www.example.com/list?p=2"
        );
        assert_eq!(unwrap_url_str("https://www.example.com/list"), "https://www.example.com/list");
        let html = r#"<a href="/p/k1/https/www.biqug5.com/xiaoshuo/1.html">x</a>
<img src="/p/k1/https/img.example.com/a.jpg"><a href="/sort/2/1/">y</a>"#;
        let out = normalize_proxied_html(html);
        assert!(out.contains(r#"href="https://www.biqug5.com/xiaoshuo/1.html""#));
        assert!(out.contains(r#"src="https://img.example.com/a.jpg""#));
        assert!(out.contains(r#"href="/sort/2/1/""#));
    }
}
