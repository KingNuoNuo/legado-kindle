use crate::Chapter;
use encoding_rs::{BIG5, GB18030};
use regex::Regex;
use std::sync::OnceLock;

pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).to_string();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u16s);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.trim_start_matches('\u{feff}').to_string();
    }
    // Legado 用 ICU 探测编码；轻量版先识别 HTML/XHTML 声明的 Big5，其余走 GB18030（兼容 GBK/GB2312）
    if declares_big5(bytes) {
        return BIG5.decode(bytes).0.to_string();
    }
    GB18030.decode(bytes).0.to_string()
}

fn declares_big5(bytes: &[u8]) -> bool {
    let n = bytes.len().min(4096);
    let head = String::from_utf8_lossy(&bytes[..n]).to_ascii_lowercase();
    head.contains("charset=big5")
        || head.contains("charset=\"big5\"")
        || head.contains("charset='big5'")
        || head.contains("encoding=\"big5\"")
        || head.contains("encoding='big5'")
}

/// 统一空白：去掉行首缩进/行尾空格，全角空格和制表符转普通空格，连续空行最多保留一个。
fn normalize(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(text.len());
    let mut newlines = 0usize;
    let mut at_line_start = true;
    for ch in text.chars() {
        if ch == '\r' { continue; }
        if ch == '\n' {
            while out.ends_with(' ') { out.pop(); }
            newlines += 1;
            if newlines <= 2 && !out.is_empty() { out.push('\n'); }
            at_line_start = true;
            continue;
        }
        if at_line_start && (ch == ' ' || ch == '\u{3000}' || ch == '\t') { continue; }
        at_line_start = false;
        newlines = 0;
        if ch == '\u{3000}' || ch == '\t' { out.push(' '); } else { out.push(ch); }
    }
    out
}

/// 章节标题规则：参考 Legado txtTocRule.json 的启用规则，用 Rust regex 等价改写
/// （Rust regex 不支持前后瞻，因此统一按“整行匹配 + 额外语义过滤”实现）。
fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(
        r"(?i)^(?:[【〔〖「『〈［\[]\s*)?(?:第[ \t\u{3000}]{0,2}[0-9０-９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,12}[ \t\u{3000}]{0,2}[章卷节回篇部集话幕折]|(?:chapter|section|part|volume|episode)\s+(?:[0-9]+|[ivxlcdm]+|[a-z]+)\b|(?:楔子|序章|序言|自序|引子|引言|前言|后记|尾声|终章|结语|后序|完本感言|上架感言|作者的话|内容简介|简介|文案|番外[^\s：:]{0,8}|附录[^\s：:]{0,8})(?:\s|[：:、.．·\-—]|$|[】〕〗」』〉］\]])|卷[ \t\u{3000}]{0,2}[0-9０-９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,8}(?:\s|[：:、.．·\-—]|$)|正文(?:\s+\S.{0,20})?$|#{1,3}\s+\S|\d{1,5}[:：,.，、_—\- ]\S.{0,40}|[零一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,8}章?[ \u{3000}、_—\-]\S.{0,30}|[☆★✦✧].{1,40})",
    ).unwrap())
}

fn validate_heading(t: &str) -> Option<String> {
    let n = t.chars().count();
    if n == 0 || n > 42 { return None; }
    let last = t.chars().last().unwrap();
    if matches!(last, '。' | '！' | '？' | '；' | '，' | '、' | '.' | '!' | '?' | ';' | ',') { return None; }
    if t.contains('。') { return None; }
    // 避免把“第三部分”“第一部电影”“第一节课”等正文误判为标题（对应 Legado 规则里的负向前瞻）
    if let Some(rest) = t.strip_prefix('第') {
        let mut seen_number = false;
        for (bi, ch) in rest.char_indices() {
            if "0123456789０１２３４５６７８９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟".contains(ch) {
                seen_number = true;
                continue;
            }
            if seen_number {
                let tail = rest[bi + ch.len_utf8()..].trim_start();
                let bad = match ch {
                    '部' | '篇' | '卷' => tail.starts_with('分') || tail.starts_with('门'),
                    '集' => tail.starts_with('合') || tail.starts_with('和'),
                    '节' => tail.starts_with('课'),
                    '回' => tail.starts_with('合') || tail.starts_with('来') || tail.starts_with('事') || tail.starts_with('去'),
                    '场' => tail.starts_with('和') || tail.starts_with('合') || tail.starts_with('比') || tail.starts_with('电') || tail.starts_with('是'),
                    _ => false,
                };
                if bad { return None; }
            }
            break;
        }
    }
    // Legado 的“正文(?!完|结)”语义
    if let Some(tail) = t.strip_prefix("正文") {
        let tail = tail.trim_start();
        if tail.starts_with('完') || tail.starts_with('结') { return None; }
    }
    if !heading_re().is_match(t) { return None; }
    let cleaned = t.trim_start_matches('#').trim();
    if cleaned.is_empty() { None } else { Some(cleaned.to_string()) }
}

/// 供 EPUB 等模块判断一行文本是否是章节标题
pub fn heading_title_line(line: &str) -> Option<String> {
    validate_heading(line.trim())
}

fn split_at_boundary(text: &str, max_chars: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = Vec::new();
    let mut start = 0usize;
    while start < chars.len() {
        let mut end = (start + max_chars).min(chars.len());
        if end < chars.len() {
            // 优先在换行处切；找不到再往前找句末标点；都没有就硬切
            let mut cut = None;
            for i in (start + max_chars / 2..end).rev() {
                if chars[i] == '\n' { cut = Some(i + 1); break; }
            }
            if cut.is_none() {
                for i in (start + max_chars / 2..end).rev() {
                    if matches!(chars[i], '。' | '！' | '？' | '”' | '…') { cut = Some(i + 1); break; }
                }
            }
            if let Some(c) = cut { end = c; }
        }
        let s: String = chars[start..end].iter().collect();
        let trimmed = s.trim();
        if !trimmed.is_empty() { parts.push(trimmed.to_string()); }
        start = end;
    }
    parts
}

/// 无标题大文件的兜底分块（对应 Legado maxLengthWithNoToc=10KB 与 512KB block 编号）
fn split_by_size(text: &str) -> Vec<Chapter> {
    const BLOCK_CHARS: usize = 160_000;
    const CHUNK_CHARS: usize = 10_240;
    let mut chapters = Vec::new();
    let mut total = 0usize;
    let mut block = 1usize;
    let mut sub = 0usize;
    for part in split_at_boundary(text, CHUNK_CHARS) {
        sub += 1;
        chapters.push(Chapter { title: format!("第{}章({})", block, sub), text: part.clone(), url: String::new() });
        total += part.chars().count();
        let nb = total / BLOCK_CHARS + 1;
        if nb != block {
            block = nb;
            sub = 0;
        }
    }
    chapters
}

/// 仅按行首章节标题切分（不启用大文件兜底），供 EPUB 等判断纯文本里是否藏有多个标题。
/// 标题不足 2 个时返回空；include_preface 决定第一个标题前的内容是否作为“序章”保留。
pub fn parse_heading_chapters(text: &str, include_preface: bool) -> Vec<Chapter> {
    let text = normalize(text);
    split_heading_chapters(&text, include_preface)
}

fn validate_heading_extra(t: &str, extras: &[Regex]) -> Option<String> {
    if let Some(h) = validate_heading(t) { return Some(h); }
    if extras.is_empty() { return None; }
    let n = t.chars().count();
    if n == 0 || n > 60 { return None; }
    let last = t.chars().last().unwrap();
    if matches!(last, '。' | '！' | '？' | '；' | '，' | '、' | '.' | '!' | '?' | ';' | ',') { return None; }
    if t.contains('。') { return None; }
    if extras.iter().any(|re| re.is_match(t)) { Some(t.trim().to_string()) } else { None }
}

fn split_heading_chapters_with(text: &str, include_preface: bool, extras: &[Regex]) -> Vec<Chapter> {
    let mut matches: Vec<(usize, usize, String)> = Vec::new();
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if let Some(title) = validate_heading_extra(trimmed, extras) {
                let lead = line.len() - line.trim_start().len();
                let s = offset + lead;
                let e = s + trimmed.len();
                matches.push((s, e, title));
            }
        }
        offset += raw.len();
    }
    if matches.len() < 2 { return Vec::new(); }
    let mut chapters = Vec::new();
    if include_preface {
        let pre = text[..matches[0].0].trim();
        if !pre.is_empty() {
            chapters.push(Chapter { title: "序章".to_string(), text: pre.to_string(), url: String::new() });
        }
    }
    for i in 0..matches.len() {
        let start = matches[i].1;
        let end = if i + 1 < matches.len() { matches[i + 1].0 } else { text.len() };
        let body = text[start..end].trim().to_string();
        if body.is_empty() { continue; }
        let title = matches[i].2.clone();
        // 超长章节按 Legado maxLengthWithToc 思路拆成 title(1)/title(2)…
        if body.chars().count() > 40_000 {
            let parts = split_at_boundary(&body, 32_000);
            if parts.len() > 1 {
                for (pi, part) in parts.into_iter().enumerate() {
                    chapters.push(Chapter { title: format!("{}({})", title, pi + 1), text: part, url: String::new() });
                }
                continue;
            }
        }
        chapters.push(Chapter { title, text: body, url: String::new() });
    }
    chapters
}

fn split_heading_chapters(text: &str, include_preface: bool) -> Vec<Chapter> {
    split_heading_chapters_with(text, include_preface, &[])
}

/// 把已经解码好的纯文本按章节标题切分。
/// 标题不足 2 个时：短文本整本作为“正文”；大文件按 Legado 的方式分块。
pub fn parse_text(text: &str) -> Vec<Chapter> {
    parse_text_with_rules(text, &[])
}

/// 带额外目录正则规则的纯文本切分：内置规则优先，未命中时再尝试启用的自定义规则。
pub fn parse_text_with_rules(text: &str, rules: &[String]) -> Vec<Chapter> {
    let text = normalize(text);
    let extras: Vec<Regex> = rules.iter().filter_map(|r| Regex::new(r.trim()).ok()).collect();
    let chapters = split_heading_chapters_with(&text, true, &extras);
    if !chapters.is_empty() { return chapters; }
    if text.chars().count() > 12_000 {
        let chunks = split_by_size(&text);
        if chunks.len() > 1 { return chunks; }
    }
    vec![Chapter { title: "正文".to_string(), text: text.trim().to_string(), url: String::new() }]
}

pub fn parse_txt(bytes: &[u8]) -> Vec<Chapter> {
    parse_text(&decode_text(bytes))
}

pub fn parse_txt_with_rules(bytes: &[u8], rules: &[String]) -> Vec<Chapter> {
    parse_text_with_rules(&decode_text(bytes), rules)
}

/// 按指定编码解码（空/自动走 decode_text）："UTF-8" / "GBK" / "Big5"（大小写不敏感）。
pub fn decode_text_charset(bytes: &[u8], charset: &str) -> String {
    let cs = charset.trim().to_ascii_lowercase();
    match cs.as_str() {
        "" | "auto" => decode_text(bytes),
        "utf-8" | "utf8" => {
            if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                String::from_utf8_lossy(&bytes[3..]).to_string()
            } else {
                String::from_utf8_lossy(bytes).to_string()
            }
        }
        "gbk" | "gb18030" | "gb2312" => GB18030.decode(bytes).0.to_string(),
        "big5" => BIG5.decode(bytes).0.to_string(),
        _ => decode_text(bytes),
    }
}

/// 按指定编码解码后切分章节（空 charset 等价 parse_txt_with_rules）。
pub fn parse_txt_with_rules_charset(bytes: &[u8], rules: &[String], charset: &str) -> Vec<Chapter> {
    parse_text_with_rules(&decode_text_charset(bytes, charset), rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_split() {
        let text = "楔子\n楔子正文。\n\n第一章 初见\n正文一。\n第二章 远航\n正文二。\n番外 后日谈\n正文三。\n";
        let ch = parse_text(text);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["楔子", "第一章 初见", "第二章 远航", "番外 后日谈"]);
        assert_eq!(ch[0].text, "楔子正文。");
        assert_eq!(ch[3].text, "正文三。");
    }

    #[test]
    fn false_positive_paragraphs() {
        let text = "第三部分内容介绍\n第一部电影很好看。\nDay one was ordinary.\nChapter 1\n真正的开始。\nChapter 2\n继续。\n";
        let ch = parse_text(text);
        assert_eq!(ch.len(), 3, "titles={:?}", ch.iter().map(|c| &c.title).collect::<Vec<_>>());
        assert!(ch[0].text.contains("第三部分内容介绍"));
        assert_eq!(ch[1].title, "Chapter 1");
        assert_eq!(ch[2].title, "Chapter 2");
    }

    #[test]
    fn legado_style_headings() {
        let text = "第一段正文，不算标题。\n1、数字分隔标题\n正文内容一。\n二十四章 我瞎编的标题\n正文内容二。\n☆、晋江作者最喜欢的格式\n内容三。\n正文 番外小记\n内容四。\n";
        let ch = parse_text(text);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["序章", "1、数字分隔标题", "二十四章 我瞎编的标题", "☆、晋江作者最喜欢的格式", "正文 番外小记"]);
    }

    #[test]
    fn fallback_chunks_large_no_toc_text() {
        let mut text = String::new();
        for i in 0..3000 { text.push_str(&format!("这是第{}段没有任何章节标题的普通正文内容，用来测试大文件兜底分块是否正确。\n", i)); }
        assert!(text.chars().count() > 12_000);
        let ch = parse_text(&text);
        assert!(ch.len() > 3, "chunks={}", ch.len());
        assert!(ch[0].title.starts_with("第1章("), "title={}", ch[0].title);
        let max_len = ch.iter().map(|c| c.text.chars().count()).max().unwrap_or(0);
        assert!(max_len <= 10_240, "max chunk={}", max_len);
        let joined: String = ch.iter().map(|c| c.text.as_str()).collect();
        assert!(joined.contains("第0段") && joined.contains("第2999段"));
    }

    #[test]
    fn split_overlong_chapter() {
        let mut text = String::from("第一章 很长的一章\n");
        for i in 0..3000 { text.push_str(&format!("这是超长章节里的第{}段正文，用来验证会不会按 Legado 规则拆成带序号的小章节。\n", i)); }
        text.push_str("第二章 短章\n结束。\n");
        let ch = parse_text(&text);
        assert!(ch.len() >= 3, "len={}", ch.len());
        assert!(ch[0].title.ends_with("(1)"), "title={}", ch[0].title);
        assert!(ch[1].title.ends_with("(2)"), "title={}", ch[1].title);
        assert_eq!(ch.last().unwrap().title, "第二章 短章");
    }

    #[test]
    fn gbk_decode() {
        let s = "第一章 编码";
        let (encoded, _, _) = encoding_rs::GB18030.encode(s);
        let decoded = decode_text(&encoded);
        assert_eq!(decoded, s);
    }

    #[test]
    fn big5_decode_when_declared() {
        let (encoded, _, _) = encoding_rs::BIG5.encode("第一章 中文");
        let mut bytes = b"<meta charset=big5>".to_vec();
        bytes.extend_from_slice(&encoded);
        assert!(decode_text(&bytes).contains("第一章 中文"));
    }

    #[test]
    fn custom_toc_rule_headings() {
        let text = "◆ 星标一 ◆\n内容一。\n◆ 星标二 ◆\n内容二。\n";
        let ch = parse_text_with_rules(text, &["^◆.*◆$".to_string()]);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["◆ 星标一 ◆", "◆ 星标二 ◆"]);
    }
}
