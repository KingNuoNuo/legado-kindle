use crate::Chapter;
use encoding_rs::{BIG5, GB18030, WINDOWS_1252};
use regex::Regex;
use std::sync::OnceLock;

/// 常见中文高频字（简繁合并），用于在 GB18030 / Big5 之间做统计判别。
const COMMON_HAN: &str = "的一是了我不人在他有這这个個们們中来到來上大为為和国國地到以说說时時要就出会會可也你对對生能而子那得于於着著下自之年过過发發后後作里裡用道行所然家种種事成方多经經么麼去法学學如都同现現当當没沒动動面起看定天分还還进進好小部其些主样樣理心她它们它之与與及等被把让讓给給但而或又才再已从從向比更最很太只刚剛正每边邊手年月日时分秒点點儿兒吗嗎呢吧啊嗯哦哈呀非可能应该應該需想知觉覺得候什怎为什么為因所虽雖然如但只不已经經始現自己别別大家";

/// 常用汉字位图（BMP 65536 位 = 8KB）：把 COMMON_HAN 的单字成员判断
/// 从“每次线性扫描 ~300 字字符串”降为 O(1) 位测试；大文件编码打分要判 3 万字。
fn common_han_bits() -> &'static [u64; 1024] {
    static BITS: OnceLock<[u64; 1024]> = OnceLock::new();
    BITS.get_or_init(|| {
        let mut bits = [0u64; 1024];
        for ch in COMMON_HAN.chars() {
            let c = ch as usize;
            if c < 65536 {
                bits[c >> 6] |= 1u64 << (c & 63);
            }
        }
        bits
    })
}

#[inline]
fn is_common_han(ch: char, bits: &[u64; 1024]) -> bool {
    let c = ch as usize;
    c < 65536 && (bits[c >> 6] >> (c & 63)) & 1 != 0
}

/// 统计用：越像正常中文得分越高；乱码替代符、生僻区、控制符扣分。
fn cjk_score(text: &str) -> i64 {
    let mut score = 0i64;
    let bits = common_han_bits();
    for ch in text.chars().take(30_000) {
        match ch as u32 {
            0xFFFD => score -= 30,
            0x4E00..=0x9FFF => {
                if is_common_han(ch, bits) { score += 4; }
                else if (0x3400..=0x4DBF).contains(&(ch as u32)) { score -= 2; }
            }
            0x3000..=0x303F | 0xFF00..=0xFFEF => score += 2,
            0x2000..=0x206F => score += 1,
            0x01..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F => score -= 10,
            _ => {}
        }
    }
    score
}

fn latin_score(text: &str) -> i64 {
    let mut score = 0i64;
    for ch in text.chars().take(30_000) {
        match ch as u32 {
            0xFFFD => score -= 20,
            0x09 | 0x0A | 0x0D => score += 1,
            0x20..=0x7E => score += 1,
            0xA0..=0xFF => score += 1,
            0x01..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F => score -= 10,
            _ => score -= 3,
        }
    }
    score
}

fn decode_utf16_pairs(bytes: &[u8], le: bool) -> String {
    // 直接由 UTF-16 码元流写入 String，省掉中间的 Vec<u16> 分配与一次遍历。
    let units = bytes.chunks_exact(2).map(|c| {
        if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }
    });
    let mut out = String::with_capacity(bytes.len());
    for r in char::decode_utf16(units) {
        out.push(r.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    out
}

/// 无 BOM 的 UTF-16：只有出现重复且方向一致的换行字节模式才认定为 UTF-16。
fn detect_utf16_no_bom(bytes: &[u8]) -> Option<bool> {
    if bytes.len() < 8 || !bytes.len().is_multiple_of(2) || !bytes.contains(&0) { return None; }
    let n = bytes.len().min(65_536) & !1;
    let mut le = 0usize;
    let mut be = 0usize;
    for pair in bytes[..n].chunks_exact(2) {
        match pair {
            [b'\r' | b'\n', 0] => le += 1,
            [0, b'\r' | b'\n'] => be += 1,
            _ => {}
        }
    }
    if le >= 2 && be == 0 { Some(true) }
    else if be >= 2 && le == 0 { Some(false) }
    else { None }
}

/// 从头部的 XML 声明 / meta charset 里读出声明的编码名。
fn declared_charset(bytes: &[u8]) -> Option<String> {
    let n = bytes.len().min(4096);
    let head = String::from_utf8_lossy(&bytes[..n]).to_ascii_lowercase();
    for key in ["charset=", "encoding="] {
        let mut idx = 0usize;
        while let Some(pos) = head[idx..].find(key) {
            let abs = idx + pos + key.len();
            let rest = head[abs..].trim_start_matches([' ', '\t']);
            let label: String = if let Some(s) = rest.strip_prefix('"') {
                s.split('"').next().unwrap_or("").to_string()
            } else if let Some(s) = rest.strip_prefix('\'') {
                s.split('\'').next().unwrap_or("").to_string()
            } else {
                rest.split(|c: char| c.is_whitespace() || matches!(c, '>' | ';' | '?' | '"' | '\''))
                    .next().unwrap_or("").to_string()
            };
            if !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return Some(label);
            }
            idx = abs;
        }
    }
    None
}

/// 只处理能明确识别的编码标签；utf-8 由调用方在更前面处理。
fn decode_labeled(bytes: &[u8], label: &str) -> Option<String> {
    let cs = label.trim().to_ascii_lowercase();
    let enc = match cs.as_str() {
        "gbk" | "gb2312" | "gb18030" | "x-gbk" | "gb_2312-80" => GB18030,
        "big5" | "big5-hkscs" | "big5hkscs" => BIG5,
        "utf-16" | "utf-16le" | "utf16le" => return Some(decode_utf16_pairs(bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes), true)),
        "utf-16be" | "utf16be" => return Some(decode_utf16_pairs(bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes), false)),
        "shift_jis" | "shift-jis" | "sjis" | "x-sjis" => encoding_rs::SHIFT_JIS,
        "euc-kr" => encoding_rs::EUC_KR,
        "windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "latin-1" => WINDOWS_1252,
        "windows-1251" | "cp1251" => encoding_rs::WINDOWS_1251,
        _ => return None,
    };
    Some(enc.decode(bytes).0.into_owned())
}

pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).to_string();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16_pairs(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16_pairs(&bytes[2..], false);
    }
    if let Some(le) = detect_utf16_no_bom(bytes) {
        return decode_utf16_pairs(bytes, le);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.trim_start_matches('\u{feff}').to_string();
    }
    if let Some(label) = declared_charset(bytes) {
        if let Some(s) = decode_labeled(bytes, &label) { return s; }
    }
    pick_legacy_encoding(bytes)
}

/// Legado 用 ICU 探测编码；这里用统计打分在 GB18030 / Big5 / Windows-1252 间择优。
///
/// 打分只看前 30_000 字符，因此先只解码前 128 KiB 样本（GB18030 单字符最多 4 字节，
/// 128 KiB 保证不少于 32_768 字符，样本得分与整本解码后取前 30_000 字符一致），
/// 选定编码后再整本解码一次 —— 避免大文件同时持有 GB18030 与 Big5 两份完整解码结果。
fn pick_legacy_encoding(bytes: &[u8]) -> String {
    const SCORE_CHARS: usize = 30_000;
    const SCORE_BYTES: usize = 128 * 1024;
    let head = &bytes[..bytes.len().min(SCORE_BYTES)];
    let (gb_head, _, _) = GB18030.decode(head);
    let (b5_head, _, _) = BIG5.decode(head);
    let gb_score = cjk_score(&gb_head);
    let b5_score = cjk_score(&b5_head);
    drop(gb_head);
    drop(b5_head);
    if b5_score > gb_score + 20 && b5_score > gb_score * 5 / 4 {
        return BIG5.decode(bytes).0.into_owned();
    }
    // 高字节占比很低时更像西文单字节编码（不要按 GB18030 解成生僻汉字）
    let sample = bytes.len().clamp(1, 65_536);
    let high = bytes.iter().take(65_536).filter(|&&b| b >= 0x80).count();
    if high * 100 < sample * 3 {
        // Windows-1252 为单字节编码：前 SCORE_CHARS 字节即可解出前 30_000 字符
        let (latin_head, _, _) = WINDOWS_1252.decode(&bytes[..bytes.len().min(SCORE_CHARS)]);
        let l_score = latin_score(&latin_head);
        let cjk_best = gb_score.max(b5_score);
        if l_score > cjk_best && cjk_best < (sample as i64) / 20 + 50 {
            return WINDOWS_1252.decode(bytes).0.into_owned();
        }
    }
    GB18030.decode(bytes).0.into_owned()
}

/// 统一空白：去掉行首缩进/行尾空格，全角空格和制表符转普通空格，连续空行最多保留一个。
fn normalize(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(text.len());
    let mut newlines = 0usize;
    let mut at_line_start = true;
    let mut it = text.chars().peekable();
    while let Some(ch) = it.next() {
        // 老 Mac 纯 CR 换行与 CRLF 都归一为 LF
        if ch == '\r' && it.peek() == Some(&'\n') { it.next(); }
        if ch == '\r' || ch == '\n' {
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

/// 章节标题规则：逐条移植 Legado txtTocRule.json 的默认启用规则，每条单独编译、单独打分；
/// Rust regex 不支持前后瞻，统一用整行锚定 + generic_heading_title 的后置语义校验等价实现。
fn builtin_candidates() -> &'static [Regex] {
    static RULES: OnceLock<Vec<Regex>> = OnceLock::new();
    RULES.get_or_init(|| {
        [
            // 目录：第X章/卷/节/集/部/篇… + 序章/楔子/正文/终章/后记/尾声/番外 等
            r"^(?:序章|楔子|正文|终章|終章|后记|後記|尾声|尾聲|番外|第[ \t\u{3000}]{0,4}[0-9０-９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,12}[ \t\u{3000}]{0,4}[章卷节節回篇部集话話幕折]).{0,30}$",
            // 数字 分隔符 标题名称
            r"^\d{1,5}[:：,.， 、_—\-].{1,30}$",
            // 大写数字 分隔符 标题名称
            r"^(?:序章|楔子|正文|终章|后记|尾声|番外|[零一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,8}章?)[ 、_—\-].{1,30}$",
            // 正文 标题/序号
            r"^正文(?:[ \t\u{3000}].{0,20})?$",
            // Chapter/Section/Part/Episode 序号 标题（含简介/前言等前缀）
            r"^(?:[Cc]hapter|[Ss]ection|[Pp]art|ＰＡＲＴ|[Nn][oO][.、]|[Ee]pisode|(?:内容|文章)?简介|文案|前言|序章|楔子|正文|终章|后记|尾声|番外)[ \t\u{3000}]{0,4}\d{1,4}.{0,30}$",
            // 英文标题
            r"(?i)^(?:(?:chapter|section|part|volume|episode)\s+(?:[0-9]+|[ivxlcdm]+|[a-z]+)\b|(?:prologue|epilogue|interlude|afterword|foreword)\b).{0,30}$",
            // 特殊符号 序号 标题
            r"^[【〔〖「『〈［\[][ \t\u{3000}]*(?:第|[Cc]hapter)[0-9０-９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,10}[章节節].{0,20}$",
            // 特殊符号 标题(单个)
            r"^(?:[☆★✦✧].{1,30}|(?:内容|文章)?简介|文案|前言|序章|楔子|正文|终章|后记|尾声|番外)$",
            // 章/卷 序号 标题
            r"^(?:(?:内容|文章)?简介|文案|前言|序章|楔子|正文|终章|后记|尾声|番外|[卷章][0-9０-９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟]{1,8})[ \t\u{3000}]{0,4}.{0,30}$",
            // 字数分割 分节阅读
            r"^(?:.{0,15}分[页节章段]阅读[-_ ]|第[ \t\u{3000}]{0,4}[0-9０-９零〇一二两三四五六七八九十百千万]{1,6}[ \t\u{3000}]{0,4}[页节]).{0,30}$",
            // Markdown 标题
            r"^#{1,3}[ \t\u{3000}]+\S.{0,40}$",
            // 前言/作者的话/序/后记/番外/附录等卷前结构标题
            r"^(?:楔子|序章|序言|自序|序|引子|引言|前言|后记|後記|后序|後序|尾声|尾聲|终章|終章|结语|結語|完本感言|上架感言|作者的话|内容简介|简介|文案|番外|附录)(?:[ \t\u{3000}：:、.．·\-—].{0,20})?$",
        ]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect()
    })
}

const FRONT_MATTER_RULE_INDEX: usize = 11;

/// 章节标题规则可能的首字符集合（保守超集）：绝大多数正文段落首字符不在此列，
/// 可跳过对整行的锚定正则匹配。
#[inline]
fn heading_first_char_ok(c: char) -> bool {
    if c.is_ascii_alphabetic() || c.is_numeric() {
        return true;
    }
    matches!(c,
        '【' | '〔' | '〖' | '「' | '『' | '〈' | '［' | '[' |
        '第' | '卷' | '正' | '楔' | '序' | '自' | '引' | '前' | '后' | '後' | '尾' | '终' | '終' |
        '结' | '結' | '完' | '上' | '作' | '内' | '简' | '文' | '番' | '附' | '#' | 'Ｐ' |
        '☆' | '★' | '✦' | '✧' |
        '零' | '〇' | '一' | '二' | '两' | '三' | '四' | '五' | '六' | '七' | '八' | '九' |
        '十' | '百' | '千' | '万' | '壹' | '贰' | '叁' | '肆' | '伍' | '陆' | '柒' | '捌' |
        '玖' | '拾' | '佰' | '仟')
}

/// 不依赖具体规则的标题行基础校验：返回去掉 Markdown '#' 后的标题。
fn generic_heading_title(t: &str) -> Option<String> {
    let mut chars = t.chars();
    let first = chars.next()?;
    if !heading_first_char_ok(first) { return None; }
    let mut n = 1usize;
    let mut last = first;
    for c in chars {
        n += 1;
        if n > 42 { return None; }
        last = c;
    }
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
                    '部' | '篇' | '卷' => tail.starts_with('分') || tail.starts_with('门') || tail.starts_with('张'),
                    '集' => tail.starts_with('合') || tail.starts_with('和'),
                    '节' => tail.starts_with('课') || tail.starts_with('課'),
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
    let cleaned = t.trim_start_matches('#').trim();
    if cleaned.is_empty() { None } else { Some(cleaned.to_string()) }
}

fn validate_heading(t: &str) -> Option<String> {
    let cleaned = generic_heading_title(t)?;
    if builtin_candidates().iter().any(|re| re.is_match(t)) { Some(cleaned) } else { None }
}

/// 自定义规则的前置校验（不限首字符，与旧版 validate_heading_extra 行为一致）。
fn extra_heading_checks(t: &str) -> bool {
    let n = t.chars().count();
    if n == 0 || n > 60 { return false; }
    let last = t.chars().last().unwrap();
    if matches!(last, '。' | '！' | '？' | '；' | '，' | '、' | '.' | '!' | '?' | ';' | ',') { return false; }
    if t.contains('。') { return false; }
    true
}

/// 供 EPUB 等模块判断一行文本是否是章节标题
pub fn heading_title_line(line: &str) -> Option<String> {
    validate_heading(line.trim())
}

/// 从 start_byte 起数 chars 个字符后的字节边界；不足 chars 个字符时返回 None。
fn char_boundary_after(text: &str, start_byte: usize, chars: usize) -> Option<usize> {
    text[start_byte..]
        .char_indices()
        .nth(chars)
        .map(|(i, _)| start_byte + i)
}

fn split_at_boundary(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut parts = Vec::new();
    let mut start = 0usize;
    while start < text.len() {
        let mut end = char_boundary_after(text, start, max_chars).unwrap_or(text.len());
        if end < text.len() {
            // 优先在换行处切；找不到再往前找句末标点；都没有就硬切
            // 窗口 = 字符下标 [start + max/2, start + max)，直接在 UTF-8 字节串上回溯。
            let mid = char_boundary_after(text, start, max_chars / 2).unwrap_or(end);
            let window = &text[mid..end];
            if let Some(pos) = window.rfind('\n') {
                end = mid + pos + 1;
            } else if let Some((pos, ch)) =
                window.char_indices().rev().find(|(_, c)| matches!(c, '。' | '！' | '？' | '”' | '…'))
            {
                end = mid + pos + ch.len_utf8();
            }
        }
        let trimmed = text[start..end].trim();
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
        let chars = part.chars().count();
        sub += 1;
        chapters.push(Chapter { title: format!("第{}章({})", block, sub), text: part, url: String::new(), level: 0 });
        total += chars;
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

/// 判断标题是否为卷/部/篇/集级（“第三部分”“第一部电影”等正文短语已在 generic_heading_title 排除）。
/// 同时支持“第X卷/部/篇/集”与“卷X”两种写法。
fn is_volume_heading(title: &str) -> bool {
    let t = title.trim();
    if let Some(rest) = t.strip_prefix('第') {
        let mut seen_number = false;
        for (bi, ch) in rest.char_indices() {
            if "0123456789０１２３４５６７８９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟".contains(ch) {
                seen_number = true;
                continue;
            }
            if seen_number && matches!(ch, '卷' | '部' | '篇' | '集') {
                let tail = rest[bi + ch.len_utf8()..].trim_start();
                return !(tail.starts_with('分') || tail.starts_with('门') || tail.starts_with('合'));
            }
            return false;
        }
        return false;
    }
    if let Some(rest) = t.strip_prefix('卷') {
        let mut seen_number = false;
        for (bi, ch) in rest.char_indices() {
            if "0123456789０１２３４５６７８９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟".contains(ch) {
                seen_number = true;
                continue;
            }
            if !seen_number { return false; }
            let tail = rest[bi..].trim_start();
            let next = tail.chars().next();
            return next.map_or(true, |c| c.is_whitespace() || matches!(c, '：' | ':' | '、' | '.' | '．' | '·' | '-' | '—'));
        }
        return seen_number;
    }
    false
}

/// 判断标题是否为“第X节/節”级（用于在卷/章之下再细分一级）。
fn is_section_heading(title: &str) -> bool {
    let t = title.trim();
    let Some(rest) = t.strip_prefix('第') else { return false };
    let mut seen_number = false;
    for (bi, ch) in rest.char_indices() {
        if "0123456789０１２３４５６７８９零〇一二两三四五六七八九十百千万壹贰叁肆伍陆柒捌玖拾佰仟".contains(ch) {
            seen_number = true;
            continue;
        }
        if seen_number && matches!(ch, '节' | '節') {
            let tail = rest[bi + ch.len_utf8()..].trim_start();
            return !(tail.starts_with('课') || tail.starts_with('課'));
        }
        return false;
    }
    false
}

/// 按 Legado 思路切分：先对每条启用规则单独统计命中数，选出命中最多的一条作为全书目录规则
/// （平手取列表靠前；0 命中走无标题分块）；再按选中规则切章，并保留卷/前言等结构条目。
fn split_heading_chapters_with(text: &str, include_preface: bool, extras: &[Regex]) -> Vec<Chapter> {
    let builtins = builtin_candidates();
    // 1) 逐条规则打分：原版 TextFile.getTocRule 只扫描首个 512KB 块
    const SAMPLE_BYTES: usize = 512_000;
    let mut counts = vec![0usize; builtins.len() + extras.len()];
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        if offset >= SAMPLE_BYTES { break; }
        let line = raw.trim_end_matches(['\r', '\n']);
        let t = line.trim();
        if !t.is_empty() {
            if generic_heading_title(t).is_some() {
                for (i, re) in builtins.iter().enumerate() {
                    if re.is_match(t) { counts[i] += 1; }
                }
            }
            if extra_heading_checks(t) {
                for (j, re) in extras.iter().enumerate() {
                    if re.is_match(t) { counts[builtins.len() + j] += 1; }
                }
            }
        }
        offset += raw.len();
    }
    let mut best_idx: Option<usize> = None;
    let mut best_count = 0usize;
    for (i, &c) in counts.iter().enumerate() {
        if c > best_count {
            best_count = c;
            best_idx = Some(i);
        }
    }
    let Some(best_idx) = best_idx else { return Vec::new(); };

    // 2) 全书按选中规则切分，同时保留卷/前言等结构条目（卷条目即使正文为空也保留）
    let mut matches: Vec<(usize, usize, String)> = Vec::new();
    let mut structure: Vec<(usize, usize, String)> = Vec::new();
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\r', '\n']);
        let t = line.trim();
        if !t.is_empty() {
            let lead = line.len() - line.trim_start().len();
            let s = offset + lead;
            let e = s + t.len();
            let generic = generic_heading_title(t);
            let matched = if best_idx < builtins.len() {
                if generic.is_some() && builtins[best_idx].is_match(t) { generic.clone() } else { None }
            } else {
                let re = &extras[best_idx - builtins.len()];
                if extra_heading_checks(t) && re.is_match(t) { Some(t.trim().to_string()) } else { None }
            };
            if let Some(title) = matched {
                matches.push((s, e, title));
            }
            if let Some(cleaned) = generic {
                if is_volume_heading(t) || builtins[FRONT_MATTER_RULE_INDEX].is_match(t) {
                    structure.push((s, e, cleaned));
                }
            }
        }
        offset += raw.len();
    }
    matches.extend(structure);
    matches.sort_by_key(|m| m.0);
    matches.dedup_by_key(|m| m.0);
    if matches.len() < 2 { return Vec::new(); }

    let mut chapters = Vec::new();
    if include_preface {
        let pre = text[..matches[0].0].trim();
        if !pre.is_empty() {
            chapters.push(Chapter { title: "序章".to_string(), text: pre.to_string(), url: String::new(), level: 0 });
        }
    }
    let has_volumes = matches.iter().any(|m| is_volume_heading(&m.2));
    let has_sections = matches.iter().any(|m| is_section_heading(&m.2));
    let mut in_volume = false;
    for i in 0..matches.len() {
        let start = matches[i].1;
        let end = if i + 1 < matches.len() { matches[i + 1].0 } else { text.len() };
        let body = text[start..end].trim().to_string();
        let title = matches[i].2.clone();
        let is_vol = is_volume_heading(&title);
        if body.is_empty() && !is_vol { continue; }
        // 按出现顺序计算层级：卷前与卷本身 level 0，卷后章节 level 1，节再深一级；
        // 不再用全局 has_volumes 把卷前的前言也缩进。
        let level = if is_vol {
            in_volume = true;
            0
        } else if is_section_heading(&title) {
            if in_volume && has_volumes { 2 } else if has_sections { 1 } else { 0 }
        } else if in_volume && has_volumes {
            1
        } else {
            0
        };
        // 超长章节按 Legado maxLengthWithToc 思路拆成 title(1)/title(2)…
        if body.chars().count() > 40_000 {
            let parts = split_at_boundary(&body, 32_000);
            if parts.len() > 1 {
                for (pi, part) in parts.into_iter().enumerate() {
                    chapters.push(Chapter { title: format!("{}({})", title, pi + 1), text: part, url: String::new(), level });
                }
                continue;
            }
        }
        chapters.push(Chapter { title, text: body, url: String::new(), level });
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

/// 带额外目录正则规则的纯文本切分：逐条规则打分选出命中最多的一条作为全书目录规则；
/// 未命中时按大文件分块兜底。
pub fn parse_text_with_rules(text: &str, rules: &[String]) -> Vec<Chapter> {
    let text = normalize(text);
    let extras: Vec<Regex> = rules.iter().filter_map(|r| Regex::new(r.trim()).ok()).collect();
    let chapters = split_heading_chapters_with(&text, true, &extras);
    if !chapters.is_empty() { return chapters; }
    if text.chars().count() > 12_000 {
        let chunks = split_by_size(&text);
        if chunks.len() > 1 { return chunks; }
    }
    vec![Chapter { title: "正文".to_string(), text: text.trim().to_string(), url: String::new(), level: 0 }]
}

pub fn parse_txt(bytes: &[u8]) -> Vec<Chapter> {
    parse_text(&decode_text(bytes))
}

pub fn parse_txt_with_rules(bytes: &[u8], rules: &[String]) -> Vec<Chapter> {
    parse_text_with_rules(&decode_text(bytes), rules)
}

/// 按指定编码解码（空/自动走 decode_text）：UTF-8 / GBK / GB18030 / Big5 / UTF-16 / Shift-JIS 等（大小写不敏感）。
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
        _ => decode_labeled(bytes, &cs).unwrap_or_else(|| decode_text(bytes)),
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
    fn toc_levels_from_volume_chapter_section() {
        let text = "第一卷 少年游\n卷首小引。\n第一章 山门\n正文一。\n第一节 驿站\n正文二。\n第二卷 江湖远\n卷首小引。\n第一章 渡口\n正文三。\n";
        let ch = parse_text(text);
        let pairs: Vec<(&str, u8)> = ch.iter().map(|c| (c.title.as_str(), c.level)).collect();
        assert_eq!(pairs, vec![
            ("第一卷 少年游", 0),
            ("第一章 山门", 1),
            ("第一节 驿站", 2),
            ("第二卷 江湖远", 0),
            ("第一章 渡口", 1),
        ]);
        // 没有卷时章节为顶层；有节时章节仍为顶层、节缩进一级
        let plain = parse_text("第一章 山门\n正文一。\n第二章 试剑\n正文二。\n");
        assert!(plain.iter().all(|c| c.level == 0));
        let with_sec = parse_text("第一章 山门\n正文一。\n第一节 驿站\n正文二。\n第二章 试剑\n正文三。\n");
        let lv: Vec<u8> = with_sec.iter().map(|c| c.level).collect();
        assert_eq!(lv, vec![0, 1, 0]);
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
        let cases = [
            ("1、数字分隔标题", "2、数字分隔第二"),
            ("二十四章 我瞎编的标题", "二十五章 第二标题"),
            ("☆、晋江作者最喜欢的格式", "☆、晋江第二格式"),
            ("正文 番外小记", "正文 番外第二"),
        ];
        for (a, b) in cases {
            let text = format!("{a}\n正文内容一。\n{b}\n正文内容二。\n");
            let ch = parse_text(&text);
            let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
            assert_eq!(titles, vec![a, b], "case {a}");
            assert_eq!(ch[0].text, "正文内容一。");
        }
    }

    #[test]
    fn score_picks_single_best_rule() {
        // 第X章命中 3 条、数字分隔符仅 1 条：应选命中最多的第X章规则，数字行并入正文
        let text = "第一章 甲\n正文一。\n第二章 乙\n正文二。\n第三章 丙\n1、不是章节\n正文三。\n";
        let ch = parse_text(text);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["第一章 甲", "第二章 乙", "第三章 丙"]);
        assert!(ch[2].text.contains("1、不是章节"));
    }

    #[test]
    fn keeps_empty_volume_and_sequential_levels() {
        // 卷标题后紧跟章标题（卷正文为空）且卷前有前言/作者的话：卷项要保留，层级按出现顺序算
        let text = "前言\n这是序言正文。\n\n作者的话\n这是作者的话正文。\n\n第一卷 一个家庭的历史\n一 费多尔·巴夫洛维奇\n正文一。\n二 被扔在一边的长子\n正文二。\n第二卷 不适当的聚会\n一 来到修道院\n正文三。\n二 老丑角\n正文四。\n";
        let ch = parse_text(text);
        let pairs: Vec<(&str, u8)> = ch.iter().map(|c| (c.title.as_str(), c.level)).collect();
        assert_eq!(pairs, vec![
            ("前言", 0),
            ("作者的话", 0),
            ("第一卷 一个家庭的历史", 0),
            ("一 费多尔·巴夫洛维奇", 1),
            ("二 被扔在一边的长子", 1),
            ("第二卷 不适当的聚会", 0),
            ("一 来到修道院", 1),
            ("二 老丑角", 1),
        ]);
        assert_eq!(ch[2].text, "", "空正文卷条目也要保留");
        assert_eq!(ch[3].text, "正文一。");
        assert_eq!(ch[6].text, "正文三。");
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
    fn gbk_auto_detect_without_declaration() {
        let text = "第一章 初见\n深夜的图书馆里，只有一束灯光照在旧书架上，空气里有一股淡淡的纸墨味道，让人觉得安静又踏实。\n第二章 远行\n第二天清晨，他们收拾好行装，沿着河边的小路慢慢走向远方，谁也没有开口说话。\n";
        let (encoded, _, _) = encoding_rs::GB18030.encode(text);
        assert_eq!(decode_text(&encoded), text);
    }

    #[test]
    fn big5_auto_detect_without_declaration() {
        let text = "第一章 初見\n深夜的圖書館裡，只有一束燈光照在舊書架上，空氣裡有一股淡淡的紙墨味道，讓人覺得安靜又踏實。\n第二章 遠行\n第二天清晨，他們收拾好行裝，沿著河邊的小路慢慢走向遠方，誰也沒有開口說話。\n";
        let (encoded, _, _) = encoding_rs::BIG5.encode(text);
        assert_eq!(decode_text(&encoded).replace('\u{FFFD}', ""), text);
    }

    #[test]
    fn utf16le_without_bom_is_detected() {
        let text = "第一章 编码\n正文内容。\n第二章 继续\n更多正文。";
        let mut bytes = Vec::new();
        for u in text.encode_utf16() { bytes.extend_from_slice(&u.to_le_bytes()); }
        assert_eq!(decode_text(&bytes), text);
    }

    #[test]
    fn cr_only_line_endings_split_chapters() {
        let text = "第一章 开始\r正文一。\r第二章 继续\r正文二。\r";
        let ch = parse_text(text);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["第一章 开始", "第二章 继续"]);
        assert_eq!(ch[0].text, "正文一。");
    }

    #[test]
    fn traditional_and_english_headings() {
        let text = "序\n开场白。\n第一章 開始\n正文一。\n後記\n结束语。\n";
        let ch = parse_text(text);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["序", "第一章 開始", "後記"]);
        let en = parse_text("Prologue\nOpening.\nChapter One\nBody.\nEpilogue\nEnd.\n");
        let et: Vec<&str> = en.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(et, vec!["Prologue", "Chapter One", "Epilogue"]);
    }

    #[test]
    fn custom_toc_rule_headings() {
        let text = "◆ 星标一 ◆\n内容一。\n◆ 星标二 ◆\n内容二。\n";
        let ch = parse_text_with_rules(text, &["^◆.*◆$".to_string()]);
        let titles: Vec<&str> = ch.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["◆ 星标一 ◆", "◆ 星标二 ◆"]);
    }

    #[test]
    fn heading_prefilter_never_rejects_regex_match() {
        for cp in (0u32..0x3000).filter_map(char::from_u32) {
            if heading_first_char_ok(cp) { continue; }
            for suffix in ["", "章 标题", "abc 1", " 2", "作者的话"] {
                let line = format!("{cp}{suffix}");
                let hit = builtin_candidates().iter().any(|re| re.is_match(&line));
                assert!(!hit, "prefilter 拒绝过严: {line:?}");
            }
        }
    }

    #[test]
    fn split_at_boundary_matches_char_reference() {
        fn reference(text: &str, max_chars: usize) -> Vec<String> {
            let chars: Vec<char> = text.chars().collect();
            let mut parts = Vec::new();
            let mut start = 0usize;
            while start < chars.len() {
                let mut end = (start + max_chars).min(chars.len());
                if end < chars.len() {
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
        let samples = [
            "第一段文字没有标点一直写下去很长很长",
            "开头\n第二行内容。第三句！第四句？后面还有",
            "a”b…c。d！e？f\n\ng",
            "   \n  \n  ",
            "",
            "混合 mixed 内容 with ASCII 和中文标点。测试换行\n结尾",
        ];
        for s in samples {
            for max in [1usize, 2, 3, 5, 8, 13, 32] {
                assert_eq!(split_at_boundary(s, max), reference(s, max), "text={s:?} max={max}");
            }
        }
    }
}
