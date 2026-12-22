//! HTML → 纯文本（主程序在线正文净化与解析库 EPUB/HTML 章节共用）。
use regex::Regex;
use std::sync::OnceLock;

struct HtmlTextRes {
    entities: Regex,
    comment: Regex,
    skip: Regex,
    br: Regex,
    block: Regex,
    tags: Regex,
    ruby_ann: Regex,
}

fn res() -> &'static HtmlTextRes {
    static R: OnceLock<HtmlTextRes> = OnceLock::new();
    R.get_or_init(|| HtmlTextRes {
        entities: Regex::new(r"&(#[xX][0-9a-fA-F]+|#[0-9]+|[a-zA-Z][a-zA-Z0-9]+);").unwrap(),
        comment: Regex::new(r"(?s)<!--.*?-->").unwrap(),
        skip: Regex::new(r"(?is)<(?:script|style|noscript|head|title)\b[^>]*>.*?</(?:script|style|noscript|head|title)\s*>").unwrap(),
        br: Regex::new(r"(?i)<\s*br\s*/?\s*>").unwrap(),
        block: Regex::new(r"(?i)</?\s*(?:p|div|h[1-6]|li|ul|ol|dl|dt|dd|tr|td|th|caption|table|blockquote|section|article|header|footer|figure|figcaption|pre|hr)\b[^>]*>").unwrap(),
        tags: Regex::new(r"(?s)<[^>]+>").unwrap(),
        ruby_ann: Regex::new(r"(?is)<(?:rt|rp)\b[^>]*>.*?</(?:rt|rp)\s*>").unwrap(),
    })
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    let re = &res().entities;
    let mut out = String::with_capacity(s.len());
    let mut last = 0usize;
    for m in re.find_iter(s) {
        out.push_str(&s[last..m.start()]);
        let body = &s[m.start() + 1..m.end() - 1];
        let decoded: Option<String> = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| c.to_string())
        } else if let Some(dec) = body.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string())
        } else {
            match body {
                "nbsp" => Some("\u{00A0}".to_string()),
                "amp" => Some("&".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" => Some("'".to_string()),
                "mdash" => Some("—".to_string()),
                "ndash" => Some("–".to_string()),
                "hellip" => Some("…".to_string()),
                "ldquo" => Some("“".to_string()),
                "rdquo" => Some("”".to_string()),
                "lsquo" => Some("‘".to_string()),
                "rsquo" => Some("’".to_string()),
                "middot" => Some("·".to_string()),
                "bull" => Some("•".to_string()),
                "copy" => Some("©".to_string()),
                "reg" => Some("®".to_string()),
                "trade" => Some("™".to_string()),
                "times" => Some("×".to_string()),
                "divide" => Some("÷".to_string()),
                "plusmn" => Some("±".to_string()),
                "deg" => Some("°".to_string()),
                "laquo" => Some("«".to_string()),
                "raquo" => Some("»".to_string()),
                "emsp" => Some(" ".to_string()),
                "ensp" => Some(" ".to_string()),
                "thinsp" => Some(" ".to_string()),
                _ => None,
            }
        };
        match decoded {
            Some(d) => out.push_str(&d),
            None => out.push_str(&s[m.start()..m.end()]),
        }
        last = m.end();
    }
    out.push_str(&s[last..]);
    out
}

fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x2E80..=0xA4CF | 0xAC00..=0xD7AF |
        0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x2000..=0x206F)
}

/// HTML → 纯文本：剥离脚本/样式，块级标签与 <br> 分段，保留段落层次；
/// 合并源码换行产生的空白，中文/全角标点之间的空白直接去掉，英文单词间保留单个空格。
pub fn html_to_text(html: &str) -> String {
    let r = res();
    let mut s = r.comment.replace_all(html, " ").into_owned();
    s = r.skip.replace_all(&s, " ").into_owned();
    s = r.ruby_ann.replace_all(&s, "").into_owned();
    s = r.br.replace_all(&s, "\u{0001}").into_owned();
    s = r.block.replace_all(&s, "\u{0001}").into_owned();
    s = r.tags.replace_all(&s, "").into_owned();
    s = decode_entities(&s);

    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut pending_space = false;
    let mut pending_newline = false;
    for ch in s.chars() {
        if ch == '\u{0001}' {
            if !cur.is_empty() { paras.push(std::mem::take(&mut cur)); }
            pending_space = false;
            pending_newline = false;
            continue;
        }
        if ch.is_whitespace() || ch == '\u{00A0}' {
            if !cur.is_empty() {
                pending_space = true;
                if ch == '\n' || ch == '\r' { pending_newline = true; }
            }
            continue;
        }
        if pending_space {
            let prev = cur.chars().last().unwrap_or(' ');
            // 源码换行造成的中文间空白去掉；显式空格（如“第一章 标题”）保留
            if !(is_wide(prev) && is_wide(ch) && pending_newline) { cur.push(' '); }
            pending_space = false;
            pending_newline = false;
        }
        cur.push(ch);
    }
    if !cur.is_empty() { paras.push(cur); }
    paras.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text_strips_tags_and_keeps_paragraphs() {
        let out = html_to_text("<div><p>第一段<b>加粗</b></p><p>第二段&amp;结尾</p></div>");
        assert_eq!(out, "第一段加粗\n第二段&结尾");
    }
}
