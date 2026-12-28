//! 通用前缀反代（gh-proxy 风格）的客户端改写逻辑。
//!
//! 服务器地址 / key 来自 APP 网络设置：`{base}/p/{key}/{scheme}/{host}{path}?{query}`。
//! 只有网络设置里填了 base 和 key、且当前书源勾选了「反代」时才改写请求 URL。

use std::net::IpAddr;
use std::sync::{OnceLock, RwLock};
use url::Url;

#[derive(Clone, Debug)]
pub struct ReverseProxyConfig {
    pub base: String,
    pub key: String,
}

static CONFIG: OnceLock<RwLock<Option<ReverseProxyConfig>>> = OnceLock::new();

fn cell() -> &'static RwLock<Option<ReverseProxyConfig>> {
    CONFIG.get_or_init(|| RwLock::new(None))
}

/// 设置反代配置；base 或 key 为空、base 不是 http(s) 链接时关闭反代。
pub fn set_reverse_proxy(base: Option<String>, key: Option<String>) {
    let base = base.unwrap_or_default().trim().trim_end_matches('/').to_string();
    let key = key.unwrap_or_default().trim().to_string();
    let valid = !base.is_empty()
        && !key.is_empty()
        && (base.starts_with("http://") || base.starts_with("https://"));
    let cfg = if valid { Some(ReverseProxyConfig { base, key }) } else { None };
    *cell().write().unwrap_or_else(|e| e.into_inner()) = cfg;
}

/// 按模式应用：mode = "self"（自建服务器）| "cf"（Cloudflare Worker）| "off"。
/// 空或未知值按旧版配置兼容：哪组有地址就启用哪组（自建优先）。
pub fn set_from_mode(mode: &str, self_base: &str, self_key: &str, cf_base: &str, cf_key: &str) {
    match mode.trim() {
        "self" => set_reverse_proxy(Some(self_base.to_string()), Some(self_key.to_string())),
        "cf" => set_reverse_proxy(Some(cf_base.to_string()), Some(cf_key.to_string())),
        "off" => set_reverse_proxy(None, None),
        _ => {
            if !self_base.trim().is_empty() {
                set_reverse_proxy(Some(self_base.to_string()), Some(self_key.to_string()));
            } else if !cf_base.trim().is_empty() {
                set_reverse_proxy(Some(cf_base.to_string()), Some(cf_key.to_string()));
            } else {
                set_reverse_proxy(None, None);
            }
        }
    }
}

pub fn reverse_proxy_config() -> Option<ReverseProxyConfig> {
    cell().read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// 把原始绝对 URL 改写为反代地址；未启用或无需改写时原样返回。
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_rules() {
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
    }
}
