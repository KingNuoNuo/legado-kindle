//! 原版 Legado 高亮规则：解析 HighlightStyle、匹配正文范围、按行生成样式区间。
use crate::model::{HlRange, HlSpan, HighlightRule, HighlightStyle};
use regex::RegexBuilder;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 编译后的正则缓存：避免每次重绘/重新分页都重新编译规则（尤其章名页眉每帧调用）。
fn cached_regex(pat: &str) -> Option<regex::Regex> {
    static CACHE: OnceLock<Mutex<HashMap<String, regex::Regex>>> = OnceLock::new();
    let cell = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(g) = cell.lock() {
        if let Some(re) = g.get(pat) { return Some(re.clone()); }
    }
    let re = match RegexBuilder::new(pat).size_limit(2 * 1024 * 1024).build() {
        Ok(r) => r,
        Err(e) => { eprintln!("highlight regex invalid: {}", e); return None; }
    };
    if let Ok(mut g) = cell.lock() {
        if g.len() >= 256 { g.clear(); }
        g.insert(pat.to_string(), re.clone());
    }
    Some(re)
}

/// 启动后在后台线程预编译全部启用的高亮规则正则：首次打开书分页时无需再等
/// regex 编译（实测单次编译在 ARM 上可达数百毫秒，会让第一章分页明显变慢）。
pub fn warm_cache(rules: &[HighlightRule]) {
    for r in rules {
        if r.is_enabled && !r.pattern.trim().is_empty() && (r.apply_to_title || r.apply_to_body) {
            let _ = cached_regex(&normalize_pattern(&r.pattern));
        }
    }
}

pub fn parse_style(rule: &HighlightRule) -> HighlightStyle {
    let mut st: HighlightStyle = serde_json::from_str(rule.style.trim()).unwrap_or_default();
    if let Some(u) = st.underline.as_mut() {
        if u.kind.as_deref().map(|k| k.trim().is_empty()).unwrap_or(true) {
            u.kind = Some("SOLID".to_string());
        }
        if !u.width.is_finite() || u.width <= 0.0 { u.width = 1.0; }
        if !u.distance.is_finite() || u.distance <= 0.0 { u.distance = 4.0; }
    }
    st
}

pub fn is_visible(s: &HighlightStyle) -> bool {
    s.fill != 0 || s.text_color != 0 || s.bold || s.italic
        || s.underline.is_some() || s.strike.is_some()
        || s.box_deco.is_some() || s.emphasis.is_some()
}

pub fn merge_style(base: Option<HighlightStyle>, other: &HighlightStyle) -> HighlightStyle {
    let mut cur = base.unwrap_or_default();
    if other.fill != 0 {
        cur.fill = other.fill;
        cur.fill_shape = other.fill_shape.clone();
    }
    if other.text_color != 0 { cur.text_color = other.text_color; }
    cur.bold |= other.bold;
    cur.italic |= other.italic;
    if other.underline.is_some() { cur.underline = other.underline.clone(); }
    if other.strike.is_some() { cur.strike = other.strike.clone(); }
    if other.box_deco.is_some() { cur.box_deco = other.box_deco.clone(); }
    if other.emphasis.is_some() { cur.emphasis = other.emphasis.clone(); }
    if !other.font_path.is_empty() { cur.font_path = other.font_path.clone(); }
    if other.font_size.is_some() { cur.font_size = other.font_size; }
    if other.letter_spacing.is_some() { cur.letter_spacing = other.letter_spacing; }
    cur
}

/// ARGB 颜色 → 墨水屏灰度（限制上限保证在浅底上可读）。
pub fn argb_gray(color: i64) -> u8 {
    let c = color as u32;
    let r = ((c >> 16) & 0xff) as f32;
    let g = ((c >> 8) & 0xff) as f32;
    let b = (c & 0xff) as f32;
    let luma = (0.299 * r + 0.587 * g + 0.114 * b).round() as i32;
    luma.clamp(0, 170) as u8
}

/// 高亮底色统一映射为浅灰，避免深色底把黑字盖住。
pub fn fill_gray(color: i64) -> u8 {
    let c = color as u32;
    let r = ((c >> 16) & 0xff) as f32;
    let g = ((c >> 8) & 0xff) as f32;
    let b = (c & 0xff) as f32;
    let luma = (0.299 * r + 0.587 * g + 0.114 * b).round() as i32;
    if luma < 110 { 170 } else { 221 }
}

fn normalize_pattern(pat: &str) -> String {
    // Java 正则的 \p{IsHan} 等写法在 Rust regex 中为 \p{Han}
    pat.replace("\\p{Is", "\\p{").replace("\\P{Is", "\\P{")
}

/// 按规则顺序匹配章节正文，返回字符下标范围（半开区间）。
pub fn compute_ranges(text: &str, rules: &[HighlightRule]) -> Vec<HlRange> {
    if text.is_empty() || rules.is_empty() { return Vec::new(); }
    let mut sorted: Vec<&HighlightRule> = rules.iter()
        .filter(|r| r.is_enabled && !r.pattern.trim().is_empty() && (r.apply_to_title || r.apply_to_body))
        .collect();
    sorted.sort_by_key(|r| r.order);
    let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    bounds.push(text.len());
    let byte_to_char = |b: usize| -> usize {
        match bounds.binary_search(&b) { Ok(i) => i, Err(i) => i }
    };
    let mut out: Vec<HlRange> = Vec::new();
    const MAX_MATCHES: usize = 10_000;
    for r in sorted {
        let style = parse_style(r);
        if !is_visible(&style) { continue; }
        if r.is_regex {
            let pat = normalize_pattern(&r.pattern);
            let Some(re) = cached_regex(&pat) else { continue; };
            for m in re.find_iter(text) {
                if out.len() >= MAX_MATCHES { break; }
                if m.end() > m.start() {
                    out.push(HlRange {
                        start: byte_to_char(m.start()), end: byte_to_char(m.end()),
                        style: style.clone(), apply_to_title: r.apply_to_title, apply_to_body: r.apply_to_body,
                    });
                }
            }
        } else {
            let pat = r.pattern.as_str();
            let mut from = 0usize;
            while from <= text.len() {
                let Some(pos) = text[from..].find(pat) else { break; };
                let s = from + pos;
                let e = s + pat.len();
                if out.len() >= MAX_MATCHES { break; }
                out.push(HlRange {
                    start: byte_to_char(s), end: byte_to_char(e),
                    style: style.clone(), apply_to_title: r.apply_to_title, apply_to_body: r.apply_to_body,
                });
                if e <= from { break; }
                from = e;
            }
        }
    }
    out
}

/// 把一行的字符列映射到章节正文下标，计算并合并该行的样式区间。
/// indent 为行首自动缩进占用的字符数（不参与高亮）。
pub fn line_spans(line: &str, src_start: usize, indent: u16, ranges: &[HlRange]) -> Vec<HlSpan> {
    let n = line.chars().count();
    if n == 0 || ranges.is_empty() { return Vec::new(); }
    let start_col = (indent as usize).min(n);
    let mut spans: Vec<HlSpan> = Vec::new();
    let mut cur: Option<(usize, usize, HighlightStyle)> = None;
    for col in 0..n {
        let style: Option<HighlightStyle> = if col < start_col { None } else {
            let idx = src_start + (col - start_col);
            let mut st: Option<HighlightStyle> = None;
            for r in ranges {
                if !r.apply_to_body { continue; }
                if idx >= r.start && idx < r.end { st = Some(merge_style(st, &r.style)); }
            }
            st.filter(is_visible)
        };
        match (cur.take(), style) {
            (Some((s, e, cst)), Some(nst)) if cst == nst && e == col => { cur = Some((s, col + 1, cst)); }
            (Some((s, e, cst)), Some(nst)) => {
                spans.push(HlSpan { start: s, end: e, style: cst });
                cur = Some((col, col + 1, nst));
            }
            (Some((s, e, cst)), None) => { spans.push(HlSpan { start: s, end: e, style: cst }); }
            (None, Some(nst)) => { cur = Some((col, col + 1, nst)); }
            (None, None) => {}
        }
    }
    if let Some((s, e, cst)) = cur { spans.push(HlSpan { start: s, end: e, style: cst }); }
    spans
}

/// 标题行（章名）高亮：只取 applyToTitle 规则，字符下标从 0 开始。
pub fn title_spans(line: &str, ranges: &[HlRange]) -> Vec<HlSpan> {
    let n = line.chars().count();
    if n == 0 || ranges.is_empty() { return Vec::new(); }
    let mut spans: Vec<HlSpan> = Vec::new();
    let mut cur: Option<(usize, usize, HighlightStyle)> = None;
    for col in 0..n {
        let mut st: Option<HighlightStyle> = None;
        for r in ranges {
            if !r.apply_to_title { continue; }
            if col >= r.start && col < r.end { st = Some(merge_style(st, &r.style)); }
        }
        let style = st.filter(is_visible);
        match (cur.take(), style) {
            (Some((s, e, cst)), Some(nst)) if cst == nst && e == col => { cur = Some((s, col + 1, cst)); }
            (Some((s, e, cst)), Some(nst)) => {
                spans.push(HlSpan { start: s, end: e, style: cst });
                cur = Some((col, col + 1, nst));
            }
            (Some((s, e, cst)), None) => { spans.push(HlSpan { start: s, end: e, style: cst }); }
            (None, Some(nst)) => { cur = Some((col, col + 1, nst)); }
            (None, None) => {}
        }
    }
    if let Some((s, e, cst)) = cur { spans.push(HlSpan { start: s, end: e, style: cst }); }
    spans
}

pub fn style_summary(s: &HighlightStyle) -> String {
    let mut parts: Vec<String> = Vec::new();
    if s.bold { parts.push("粗体".to_string()); }
    if s.italic { parts.push("斜体".to_string()); }
    if s.text_color != 0 { parts.push("字色".to_string()); }
    if let Some(u) = &s.underline {
        let kind = u.kind.as_deref().unwrap_or("SOLID").to_uppercase();
        let label = match kind.as_str() {
            "DOUBLE" => "双下划线", "WAVY" => "波浪线", "DASHED" => "虚线", "DOTTED" => "点线", _ => "下划线",
        };
        parts.push(label.to_string());
    }
    if s.strike.is_some() { parts.push("删除线".to_string()); }
    if s.box_deco.is_some() { parts.push("边框".to_string()); }
    if s.emphasis.is_some() { parts.push("着重".to_string()); }
    if s.fill != 0 { parts.push("底色".to_string()); }
    if parts.is_empty() { "无样式".to_string() } else { parts.join("·") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::HighlightRule;

    fn default_rules() -> Vec<HighlightRule> {
        serde_json::from_str(include_str!("../assets/highlight_rules.json")).unwrap()
    }

    #[test]
    fn parses_default_rules_and_matches() {
        let rules = default_rules();
        assert_eq!(rules.len(), 12);
        assert!(rules.iter().filter(|r| r.is_enabled).count() >= 4);
        let text = "第1章 初入江湖\n“你好”，他说道，《凡人修仙传》真好看。";
        let ranges = compute_ranges(text, &rules);
        assert!(ranges.iter().any(|r| r.apply_to_body && r.style.underline.as_ref().and_then(|u| u.kind.as_deref()) == Some("DOTTED")));
        assert!(ranges.iter().any(|r| r.apply_to_body && r.style.underline.as_ref().and_then(|u| u.kind.as_deref()) == Some("WAVY")));
        assert!(ranges.iter().any(|r| r.apply_to_title && r.style.bold));
    }

    #[test]
    fn line_spans_skips_indent_and_maps_offsets() {
        let rules = default_rules();
        let text = "“你好”";
        let ranges = compute_ranges(text, &rules);
        // 行首两个全角空格缩进，不参与高亮；正文从字符下标 0 开始
        let line = "\u{3000}\u{3000}“你好”";
        let spans = line_spans(line, 0, 2, &ranges);
        assert!(!spans.is_empty());
        assert_eq!(spans[0].start, 2);
        assert_eq!(spans[0].end, 6);
        assert_eq!(spans[0].style.underline.as_ref().unwrap().kind.as_deref(), Some("DOTTED"));
    }

    #[test]
    fn normalizes_java_han_class_and_literal_rules() {
        let mut r1: HighlightRule = Default::default();
        r1.name = "汉字".into();
        r1.pattern = r"(?m)^[\p{IsHan}，。]{2,}$".into();
        r1.is_regex = true;
        r1.style = r#"{"underline":{"kind":"SOLID","color":0,"width":1.0,"distance":4.0}}"#.into();
        let mut r2: HighlightRule = Default::default();
        r2.name = "字面".into();
        r2.pattern = "关键词".into();
        r2.is_regex = false;
        r2.style = r#"{"bold":true}"#.into();
        let text = "你好，世界\n这是关键词测试";
        let ranges = compute_ranges(text, &[r1, r2]);
        assert!(ranges.iter().any(|r| r.start == 0 && r.end == 5));
        assert!(ranges.iter().any(|r| r.end - r.start == 3));
    }

    #[test]
    fn merges_overlapping_styles_and_title_spans() {
        let rules = default_rules();
        let title = "第12章 风云再起";
        let ranges = compute_ranges(title, &rules);
        let spans = title_spans(title, &ranges);
        assert!(!spans.is_empty());
        assert!(spans[0].style.bold);
        assert_eq!(spans[0].style.underline.as_ref().unwrap().kind.as_deref(), Some("DOUBLE"));
    }
}

/// 第三方简写格式（textColor/underlineMode/targetScope/sampleText）→ HighlightRule。
pub fn legacy_rule_from_json(obj: &serde_json::Value) -> Option<HighlightRule> {
    let pattern = obj.get("pattern").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if pattern.trim().is_empty() { return None; }
    let text_color = obj.get("textColor").and_then(|v| v.as_i64()).unwrap_or(0);
    let mode = obj.get("underlineMode").and_then(|v| v.as_i64()).unwrap_or(0);
    let kind = match mode { 1 => Some("SOLID"), 2 => Some("DASHED"), 3 => Some("DOTTED"), 4 => Some("DOUBLE"), 5 => Some("WAVY"), 6 => Some("DOUBLE"), _ => None };
    let mut style = serde_json::Map::new();
    if text_color != 0 { style.insert("textColor".to_string(), serde_json::json!(text_color)); }
    if let Some(k) = kind {
        let mut u = serde_json::Map::new();
        u.insert("kind".to_string(), serde_json::json!(k));
        u.insert("color".to_string(), serde_json::json!(obj.get("underlineColor").and_then(|v| v.as_i64()).unwrap_or(0)));
        u.insert("width".to_string(), serde_json::json!(obj.get("underlineWidth").and_then(|v| v.as_f64()).unwrap_or(1.0)));
        u.insert("distance".to_string(), serde_json::json!(obj.get("underlineDistance").and_then(|v| v.as_f64()).unwrap_or(4.0)));
        style.insert("underline".to_string(), serde_json::Value::Object(u));
    }
    let scope = obj.get("targetScope").and_then(|v| v.as_i64()).unwrap_or(0);
    let is_regex = obj.get("isRegex").and_then(|v| v.as_bool()).unwrap_or(true);
    let enabled = obj.get("enabled").and_then(|v| v.as_bool())
        .or_else(|| obj.get("isEnabled").and_then(|v| v.as_bool())).unwrap_or(true);
    let id = obj.get("id").and_then(|v| v.as_str())
        .or_else(|| obj.get("uuid").and_then(|v| v.as_str())).unwrap_or("").to_string();
    Some(HighlightRule {
        uuid: id,
        name: obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        pattern, is_regex,
        scope: obj.get("scope").and_then(|v| v.as_str()).map(|s| s.to_string()),
        is_enabled: enabled,
        style: serde_json::Value::Object(style).to_string(),
        order: obj.get("order").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        timeout_millisecond: 1000,
        group: obj.get("group").and_then(|v| v.as_str()).map(|s| s.to_string()),
        apply_to_title: scope == 1,
        apply_to_body: scope != 1,
    })
}

/// 解析原版高亮规则 JSON：支持导出包 {"type":"highlightRule","rules":[...]}、纯数组、
/// 以及第三方简写格式（textColor/underlineMode/targetScope/sampleText）。
pub fn parse_rules_json(s: &str) -> Vec<HighlightRule> {
    let trimmed = s.trim().trim_start_matches('\u{feff}');
    let v: serde_json::Value = match serde_json::from_str(trimmed) { Ok(v) => v, Err(_) => return Vec::new() };
    let arr: Vec<serde_json::Value> = match &v {
        serde_json::Value::Array(a) => a.clone(),
        serde_json::Value::Object(o) => match o.get("rules") {
            Some(serde_json::Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    if arr.is_empty() { return Vec::new(); }
    if arr.iter().any(|it| it.get("bookSourceName").is_some()) { return Vec::new(); }
    let legacy = arr[0].get("style").is_none()
        && ["textColor", "underlineMode", "targetScope", "sampleText"].iter().any(|k| arr[0].get(*k).is_some());
    let mut out: Vec<HighlightRule> = Vec::new();
    for it in arr {
        let mut r = if legacy {
            match legacy_rule_from_json(&it) { Some(r) => r, None => continue }
        } else {
            if it.get("style").is_none() { continue; }
            match serde_json::from_value::<HighlightRule>(it.clone()) { Ok(r) => r, Err(_) => continue }
        };
        if r.pattern.trim().is_empty() { continue; }
        if r.style.trim().is_empty() { r.style = "{}".to_string(); }
        if r.uuid.trim().is_empty() {
            let mut h: u64 = 0xcbf29ce484222325;
            for b in format!("{}|{}", r.name, r.pattern).as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
            r.uuid = format!("{:016x}", h);
        }
        out.push(r);
    }
    out
}
