//! 进程级有界正则缓存。
//!
//! 书源规则里的正则在搜索结果列表 / 目录 / 正文解析中会被反复使用（每个书目、每个
//! 字段都会调用一次提取或替换函数）。每次 `Regex::new` 都要重新解析与编译 HIR/DFA，
//! 在慢 CPU 上开销远大于一次匹配。这里按 pattern 字符串缓存已编译的 `Regex`，
//! 以 `Arc` 共享；非法 pattern 也缓存 `None`，避免重复解析报错。
use regex::Regex;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 缓存条目上限：书源规则数量有限，超过后整体清空（简单有界，避免无限增长）。
const MAX_ENTRIES: usize = 1024;

fn cache() -> &'static Mutex<HashMap<String, Option<Arc<Regex>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<Regex>>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 获取缓存中的正则（pattern 非法时返回 `None`）。
pub(crate) fn cached_regex(pattern: &str) -> Option<Arc<Regex>> {
    if let Ok(map) = cache().lock() {
        if let Some(hit) = map.get(pattern) {
            return hit.clone();
        }
    }
    let compiled = Regex::new(pattern).ok().map(Arc::new);
    let mut map = cache().lock().unwrap_or_else(|e| e.into_inner());
    if map.len() >= MAX_ENTRIES {
        map.clear();
    }
    map.insert(pattern.to_string(), compiled.clone());
    compiled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_valid_and_invalid_patterns() {
        let a = cached_regex(r"\d+").expect("valid regex");
        let b = cached_regex(r"\d+").expect("valid regex");
        assert!(Arc::ptr_eq(&a, &b), "同一 pattern 应复用同一份编译结果");
        assert!(cached_regex("(").is_none());
        assert!(cached_regex("(").is_none());
    }
}
