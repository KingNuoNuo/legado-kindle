use std::collections::HashMap;
use std::sync::OnceLock;

static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

fn table() -> &'static HashMap<&'static str, &'static str> {
    TABLE.get_or_init(|| {
        let mut m = HashMap::new();
        for line in include_str!("../assets/pinyin.tsv").lines() {
            if let Some((py, chars)) = line.split_once('\t') {
                if !py.is_empty() && !chars.is_empty() {
                    m.insert(py, chars);
                }
            }
        }
        m
    })
}

/// 模糊音归一化：n/l 不分，前后鼻音 in=ing、en=eng、an=ang。
/// 先转成归一键再查表：例如「nan」与「lan」同键，「xin」与「xing」同键。
/// 规则：首字母 n→l；末尾 ing→in、eng→en、ang→an（只对真正带 g 韵尾的音节生效）。
fn fuzzy_key(py: &str) -> String {
    let mut s = py.to_string();
    if s.starts_with('n') { s.replace_range(0..1, "l"); }
    for suf in ["ing", "eng", "ang"] {
        if s.ends_with(suf) {
            s.pop();
            break;
        }
    }
    s
}

/// 判断两个音节是否属于同一模糊音组：n/l 声母互换，或前鼻/后鼻韵母互换。
fn fuzzy_variants(py: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: String| {
        if v != py && !out.contains(&v) { out.push(v); }
    };
    // n/l 声母互换
    if let Some(rest) = py.strip_prefix('n') {
        push(format!("l{}", rest));
    } else if let Some(rest) = py.strip_prefix('l') {
        push(format!("n{}", rest));
    }
    // 前鼻音 ↔ 后鼻音
    if let Some(base) = py.strip_suffix("in") {
        push(format!("{}ing", base));
    } else if let Some(base) = py.strip_suffix("ing") {
        push(format!("{}in", base));
    }
    if let Some(base) = py.strip_suffix("en") {
        push(format!("{}eng", base));
    } else if let Some(base) = py.strip_suffix("eng") {
        push(format!("{}en", base));
    }
    if let Some(base) = py.strip_suffix("an") {
        push(format!("{}ang", base));
    } else if let Some(base) = py.strip_suffix("ang") {
        push(format!("{}an", base));
    }
    out
}

/// 查询输入音节的精确 + 模糊候选字串列表（精确在前，同键音节交替合并）。
fn lookup_variants(py: &str) -> Vec<&'static str> {
    let tb = table();
    let mut out: Vec<&'static str> = Vec::new();
    if let Some(chars) = tb.get(py) { out.push(*chars); }
    for v in fuzzy_variants(py) {
        if let Some(chars) = tb.get(v.as_str()) {
            if !out.contains(chars) { out.push(*chars); }
        }
    }
    out
}

/// 查拼音表：精确音节优先；未命中时按 n/l、前后鼻音容错，同组音节候选交替合并（常用字两边都靠前）。
fn lookup_chars(py: &str) -> String {
    let variants = lookup_variants(py);
    if variants.is_empty() { return String::new(); }
    let iter_chars: Vec<Vec<char>> = variants.iter().map(|s| s.chars().collect()).collect();
    let mut out = String::new();
    let mut i = 0usize;
    loop {
        let mut any = false;
        for chars in iter_chars.iter() {
            if let Some(c) = chars.get(i) {
                if !out.contains(*c) { out.push(*c); }
                any = true;
            }
        }
        if !any { break; }
        i += 1;
    }
    out
}

/// 拼音串与词库拼音的模糊匹配（n/l、前后鼻音容错），用于整词/书名联想兜底。
/// 逐个音节比较：输入音节与词库对应音节允许互为模糊变体；最后一个输入音节允许只是词库音节的前缀。
fn fuzzy_match(input: &str, py: &str) -> bool {
    if input == py || py.starts_with(input) {
        return true;
    }
    let a = input.as_bytes();
    let b = py.as_bytes();
    if a.is_empty() || a.len() > b.len() { return false; }
    let same_or_variant = |x: &str, y: &str| -> bool {
        if x == y { return true; }
        fuzzy_variants(x).iter().any(|v| v == y) || fuzzy_variants(y).iter().any(|v| v == x)
    };
    // 按音节逐步推进；若剩余不足一个完整音节，按前缀匹配（允许 n/l 与前后鼻音变体）
    let mut pos = 0usize;
    while pos < a.len() {
        let rem = a.len() - pos;
        let rest = &input[pos..];
        // 剩余可能是词库从 pos 开始的前缀（含模糊变体）
        if b.len() >= pos + rem {
            let seg = &py[pos..pos + rem];
            if same_or_variant(rest, seg) { return true; }
            // 完整音节比较后再看前缀
            for v in fuzzy_variants(rest) {
                if v.len() == rem && py[pos..].starts_with(v.as_str()) { return true; }
            }
        }
        let mut matched = false;
        for n in (2..=6usize).rev() {
            if pos + n > a.len() { continue; }
            let x = &input[pos..pos + n];
            if pos + n == a.len() {
                if b.len() >= pos + n && same_or_variant(x, &py[pos..pos + n]) { return true; }
                if b.len() > pos && py[pos..].starts_with(x) { return true; }
                for v in fuzzy_variants(x) {
                    if py[pos..].starts_with(v.as_str()) { return true; }
                }
            }
            if pos + n <= b.len() && same_or_variant(x, &py[pos..pos + n]) {
                pos += n;
                matched = true;
                break;
            }
        }
        if !matched { return false; }
    }
    true
}

/// 联想词库：小说名 / 书名（pinyin<TAB>书名），由 tools/build_word_dict.py 生成。
struct WordDict {
    /// 全拼精确匹配（同拼音保持文件里的优先级）
    exact: HashMap<&'static str, Vec<&'static str>>,
    /// 全拼前 5 个字母 -> [(全拼, 书名)]，保持文件优先级，用于拼音前缀联想
    head: HashMap<&'static str, Vec<(&'static str, &'static str)>>,
    /// 书名开头 2–4 个汉字 -> 书名列表（用于上屏后的联想补全）
    char_prefix: HashMap<&'static str, Vec<&'static str>>,
}

static WORDS: OnceLock<WordDict> = OnceLock::new();

fn word_dict() -> &'static WordDict {
    WORDS.get_or_init(|| {
        let mut exact: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        let mut head: HashMap<&'static str, Vec<(&'static str, &'static str)>> = HashMap::new();
        let mut char_prefix: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        for line in include_str!("../assets/word_dict.tsv").lines() {
            let Some((py, word)) = line.split_once('\t') else { continue; };
            let py = py.trim();
            let word = word.trim();
            if py.len() < 2 || word.is_empty() || !py.bytes().all(|b| b.is_ascii_lowercase()) {
                continue;
            }
            let e = exact.entry(py).or_default();
            if e.len() < 12 { e.push(word); }
            if py.len() >= 5 {
                let list = head.entry(&py[..5]).or_default();
                if list.len() < 16 { list.push((py, word)); }
            }
            let chars: Vec<char> = word.chars().collect();
            let max_p = chars.len().saturating_sub(1).min(4);
            for plen in 2..=max_p {
                let byte_len: usize = chars[..plen].iter().map(|c| c.len_utf8()).sum();
                let prefix = &word[..byte_len];
                let list = char_prefix.entry(prefix).or_default();
                if list.len() < 9 { list.push(word); }
            }
        }
        WordDict { exact, head, char_prefix }
    })
}

/// 通用中英文联想词库：由 tools/build_ime_assoc.py 生成。
struct ImeDict {
    /// 全拼 -> 中文词（按词频排序）
    zh_words: HashMap<&'static str, Vec<&'static str>>,
    /// (全拼, 中文词) 按词频降序，用于拼音前缀联想
    zh_words_list: Vec<(&'static str, &'static str)>,
    /// 上文后缀 -> 后续词（中文词序联想）
    zh_assoc: HashMap<&'static str, Vec<&'static str>>,
    /// 英文高频词，按词频降序，用于前缀补全
    en_words: Vec<&'static str>,
    /// 前一个英文词 -> 下一个词（英文词序联想）
    en_assoc: HashMap<&'static str, Vec<&'static str>>,
}

static IME_DICT: OnceLock<ImeDict> = OnceLock::new();

fn ime_dict() -> &'static ImeDict {
    IME_DICT.get_or_init(|| {
        let mut zh_words: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        let mut zh_words_list: Vec<(&'static str, &'static str)> = Vec::new();
        for line in include_str!("../assets/ime_zh_words.tsv").lines() {
            let Some((py, word)) = line.split_once('\t') else { continue; };
            let py = py.trim();
            let word = word.trim();
            if py.is_empty() || word.is_empty() || !py.bytes().all(|b| b.is_ascii_lowercase()) {
                continue;
            }
            zh_words_list.push((py, word));
            let e = zh_words.entry(py).or_default();
            if e.len() < 8 && !e.contains(&word) {
                e.push(word);
            }
        }
        let mut zh_assoc: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        for line in include_str!("../assets/ime_zh_assoc.tsv").lines() {
            let Some((trig, rest)) = line.split_once('\t') else { continue; };
            let trig = trig.trim();
            if trig.is_empty() || trig.chars().count() > 6 { continue; }
            let list = zh_assoc.entry(trig).or_default();
            for w in rest.split(',') {
                let w = w.trim();
                if !w.is_empty() && list.len() < 8 && !list.contains(&w) {
                    list.push(w);
                }
            }
        }
        let en_words: Vec<&'static str> = include_str!("../assets/ime_en_words.tsv")
            .lines()
            .map(str::trim)
            .filter(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
            .collect();
        let mut en_assoc: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        for line in include_str!("../assets/ime_en_assoc.tsv").lines() {
            let Some((trig, rest)) = line.split_once('\t') else { continue; };
            let trig = trig.trim();
            if trig.is_empty() { continue; }
            let list = en_assoc.entry(trig).or_default();
            for w in rest.split(',') {
                let w = w.trim();
                if !w.is_empty() && list.len() < 8 && !list.contains(&w) {
                    list.push(w);
                }
            }
        }
        ImeDict { zh_words, zh_words_list, zh_assoc, en_words, en_assoc }
    })
}

/// 尾部连续 ASCII 字母的起始字节位置。
fn trailing_alpha_start(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_alphabetic() {
        i -= 1;
    }
    i
}

fn cap_first(s: &str) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(c) => {
            let mut out = c.to_ascii_uppercase().to_string();
            out.push_str(it.as_str());
            out
        }
        None => String::new(),
    }
}

fn match_prefix_case(prefix: &str, word: &str) -> String {
    if !prefix.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) {
        return word.to_string();
    }
    // 大写锁定下连续输入多个大写字母时，补全保持全大写
    if prefix.chars().count() > 1 && prefix.chars().all(|c| c.is_ascii_uppercase()) {
        word.to_ascii_uppercase()
    } else {
        cap_first(word)
    }
}

/// 英文下一词预测：仅在刚输入空格/句末标点后取前一个英文词作上下文。
/// 返回（前一个词, 下一词是否为新句开头）。
fn prev_word_before(before: &str) -> Option<(&str, bool)> {
    let last = before.chars().last()?;
    if !last.is_ascii_whitespace() {
        return None;
    }
    let trimmed = before.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let new_sentence = trimmed.ends_with('.') || trimmed.ends_with('!') || trimmed.ends_with('?') || trimmed.ends_with('。');
    let core = trimmed.trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '。' | '，' | '！' | '？' | '；' | '：'));
    let bytes = core.as_bytes();
    let mut start = bytes.len();
    while start > 0 && bytes[start - 1].is_ascii_alphabetic() {
        start -= 1;
    }
    if start == bytes.len() {
        return None;
    }
    Some((&core[start..], new_sentence))
}

fn push_unique(out: &mut Vec<String>, s: &str) {
    if !out.iter().any(|x| x == s) {
        out.push(s.to_string());
    }
}

/// 联想补全：只返回「当前文本后缀之后」的部分，避免重复已输入的前缀。
fn assoc_suffix<'a>(text: &str, word: &'a str) -> &'a str {
    let chars: Vec<char> = text.chars().collect();
    let max_len = chars.len().min(4);
    for len in (2..=max_len).rev() {
        let start = chars.len() - len;
        let byte_start: usize = chars[..start].iter().map(|c| c.len_utf8()).sum();
        let tail = &text[byte_start..];
        if word.starts_with(tail) && word.len() > tail.len() {
            return &word[tail.len()..];
        }
    }
    word
}

/// 极简拼音/英文输入法状态：拼音按「最长合法音节前缀」出候选字，并带书名联想。
pub struct Ime {
    /// 已上屏文本
    pub text: String,
    /// 未上屏的拼音字母（始终插在光标处）
    pub pinyin: String,
    /// true = 英文直输
    pub ascii: bool,
    /// 单字候选翻页
    pub cand_page: usize,
    /// 联想推荐翻页
    pub assoc_page: usize,
    /// 文本内光标位置（字符下标 0..=text 字符数）
    pub cursor: usize,
}

impl Ime {
    pub fn new() -> Self {
        Self { text: String::new(), pinyin: String::new(), ascii: false, cand_page: 0, assoc_page: 0, cursor: 0 }
    }

    /// 用外部已有文本重置输入框（打开编辑时用）：光标置于末尾。
    pub fn set_text(&mut self, s: impl Into<String>) {
        self.text = s.into();
        self.pinyin.clear();
        self.cand_page = 0;
        self.assoc_page = 0;
        self.cursor = self.text.chars().count();
    }

    pub fn char_len(&self) -> usize { self.text.chars().count() }

    fn byte_at(&self, char_idx: usize) -> usize {
        let ci = char_idx.min(self.char_len());
        self.text.char_indices().nth(ci).map(|(i, _)| i).unwrap_or(self.text.len())
    }

    fn text_before_cursor(&self) -> &str {
        let b = self.byte_at(self.cursor);
        &self.text[..b]
    }

    /// 在当前光标处插入并推进光标；未上屏拼音仍紧跟光标之后。
    pub fn insert_at_cursor(&mut self, s: &str) {
        if s.is_empty() { return; }
        let ci = self.cursor.min(self.char_len());
        let b = self.byte_at(ci);
        self.text.insert_str(b, s);
        self.cursor = ci + s.chars().count();
        self.cand_page = 0;
        self.assoc_page = 0;
    }

    /// 光标移动（左/右移动一个字符）；未上屏拼音先落到光标处再移动。
    pub fn cursor_left(&mut self) {
        if !self.pinyin.is_empty() { self.flush_pinyin(); }
        let ci = self.cursor.min(self.char_len());
        if ci > 0 { self.cursor = ci - 1; }
    }

    pub fn cursor_right(&mut self) {
        if !self.pinyin.is_empty() { self.flush_pinyin(); }
        let ci = self.cursor.min(self.char_len());
        if ci < self.char_len() { self.cursor = ci + 1; }
    }

    pub fn can_cursor_left(&self) -> bool { self.cursor > 0 || !self.pinyin.is_empty() }
    pub fn can_cursor_right(&self) -> bool { self.cursor < self.char_len() || !self.pinyin.is_empty() }

    /// 设置光标位置（字符下标）；若存在未上屏拼音先上屏。
    pub fn set_cursor(&mut self, char_idx: usize) {
        if !self.pinyin.is_empty() { self.flush_pinyin(); }
        self.cursor = char_idx.min(self.char_len());
    }

    /// 显示文本中的光标字符下标（未上屏拼音在光标后，所以光标画在拼音之后）。
    pub fn display_cursor(&self) -> usize {
        self.cursor.min(self.char_len()) + self.pinyin.chars().count()
    }

    pub fn push_letter(&mut self, ch: char) {
        if self.ascii {
            let mut buf = [0u8; 4];
            self.insert_at_cursor(ch.encode_utf8(&mut buf));
        } else {
            self.pinyin.push(ch);
            self.cand_page = 0;
            self.assoc_page = 0;
        }
    }

    pub fn backspace(&mut self) {
        if !self.pinyin.is_empty() {
            self.pinyin.pop();
            self.cand_page = 0;
        } else {
            let ci = self.cursor.min(self.char_len());
            if ci == 0 { return; }
            let start = self.byte_at(ci - 1);
            let end = self.byte_at(ci);
            self.text.replace_range(start..end, "");
            self.cursor = ci - 1;
            self.cand_page = 0;
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.pinyin.clear();
        self.cursor = 0;
        self.cand_page = 0;
        self.assoc_page = 0;
    }

    pub fn toggle_mode(&mut self) {
        if !self.pinyin.is_empty() {
            let p = std::mem::take(&mut self.pinyin);
            self.insert_at_cursor(&p);
        }
        self.ascii = !self.ascii;
        self.cand_page = 0;
    }

    /// 返回（最长合法前缀字节数, 该音节对应的候选字串）；支持 n/l 与前后鼻音容错。
    pub fn split_prefix(&self) -> (usize, String) {
        if self.ascii || self.pinyin.is_empty() {
            return (0, String::new());
        }
        let bytes = self.pinyin.as_bytes();
        let max = bytes.len().min(6);
        for n in (1..=max).rev() {
            if let Ok(s) = std::str::from_utf8(&bytes[..n]) {
                if s.is_ascii() {
                    let chars = lookup_chars(s);
                    if !chars.is_empty() {
                        return (n, chars);
                    }
                }
            }
        }
        (0, String::new())
    }

    /// 英文模式：拼词时给前缀补全；空格/标点后按前一个词给下一个词预测。
    fn english_candidates(&self) -> Vec<String> {
        let before = self.text_before_cursor();
        let dict = ime_dict();
        let start = trailing_alpha_start(before);
        let prefix = &before[start..];
        let mut out: Vec<String> = Vec::new();
        if !prefix.is_empty() {
            let lower = prefix.to_ascii_lowercase();
            for &w in dict.en_words.iter() {
                if w.len() > lower.len() && w.starts_with(lower.as_str()) {
                    let cand = match_prefix_case(prefix, w);
                    if !out.iter().any(|x| x.eq_ignore_ascii_case(&cand)) {
                        out.push(cand);
                    }
                    if out.len() >= 8 {
                        break;
                    }
                }
            }
            return out;
        }
        let Some((prev, new_sentence)) = prev_word_before(before) else {
            return out;
        };
        let key = prev.to_ascii_lowercase();
        if let Some(list) = dict.en_assoc.get(key.as_str()) {
            for &w in list.iter().take(8) {
                out.push(if new_sentence { cap_first(w) } else { w.to_string() });
            }
        }
        out
    }

    /// 上屏后的联想：书名前缀优先，再按上文最长后缀查通用中文续写（含单字起联）。
    fn assoc_by_text(&self) -> Vec<String> {
        let before = self.text_before_cursor();
        let chars: Vec<char> = before.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        let dict = word_dict();
        if chars.len() >= 2 {
            let max_len = chars.len().min(4);
            for len in (2..=max_len).rev() {
                let start = chars.len() - len;
                let byte_start: usize = chars[..start].iter().map(|c| c.len_utf8()).sum();
                let prefix = &before[byte_start..];
                if let Some(list) = dict.char_prefix.get(prefix) {
                    for w in list.iter() {
                        if *w != prefix && w.len() > prefix.len() {
                            push_unique(&mut out, w);
                            if out.len() >= 6 {
                                break;
                            }
                        }
                    }
                    if !out.is_empty() {
                        break;
                    }
                }
            }
        }
        let idict = ime_dict();
        let max_sfx = chars.len().min(6);
        for len in (1..=max_sfx).rev() {
            let start = chars.len() - len;
            let byte_start: usize = chars[..start].iter().map(|c| c.len_utf8()).sum();
            let suffix = &before[byte_start..];
            if let Some(list) = idict.zh_assoc.get(suffix) {
                for &w in list {
                    if out.len() >= 8 {
                        break;
                    }
                    push_unique(&mut out, w);
                }
                break;
            }
        }
        out
    }

    /// 联想推荐（显示在候选栏第一行）：中文为多字词/书名，英文为补全或下一词。
    pub fn assoc_candidates(&self) -> Vec<String> {
        if self.ascii {
            return self.english_candidates();
        }
        if self.pinyin.is_empty() {
            return self.assoc_by_text();
        }
        let dict = word_dict();
        let idict = ime_dict();
        let mut out: Vec<String> = Vec::new();
        // 书名精确匹配优先，其次通用中文词
        if let Some(list) = dict.exact.get(self.pinyin.as_str()) {
            for &w in list.iter().take(3) {
                push_unique(&mut out, w);
            }
        }
        if let Some(list) = idict.zh_words.get(self.pinyin.as_str()) {
            for &w in list.iter().take(3) {
                push_unique(&mut out, w);
            }
        }
        // 书名拼音前缀
        if self.pinyin.len() >= 5 {
            if let Some(list) = dict.head.get(&self.pinyin[..5]) {
                let mut added = 0;
                for &(py, w) in list.iter() {
                    if !py.starts_with(self.pinyin.as_str()) || out.iter().any(|x| x == w) {
                        continue;
                    }
                    push_unique(&mut out, w);
                    added += 1;
                    if added >= 2 {
                        break;
                    }
                }
            }
        }
        // 通用中文词拼音前缀（高频词优先）
        if self.pinyin.len() >= 2 && out.len() < 8 {
            let mut added = 0;
            for &(py, w) in idict.zh_words_list.iter() {
                if !py.starts_with(self.pinyin.as_str()) || out.iter().any(|x| x == w) {
                    continue;
                }
                push_unique(&mut out, w);
                added += 1;
                if added >= 3 || out.len() >= 8 {
                    break;
                }
            }
        }
        if out.is_empty() {
            // 模糊音兜底：整词/书名精确优先，其余按音节变体匹配；再不够用当前音节候选组合补足。
            let mut added = 0;
            for line in include_str!("../assets/word_dict.tsv").lines() {
                let Some((py, w)) = line.split_once('\t') else { continue; };
                let py = py.trim();
                let w = w.trim();
                if py.len() < 2 || w.is_empty() || w.chars().count() < 2 {
                    continue;
                }
                if !fuzzy_match(&self.pinyin, py) {
                    continue;
                }
                push_unique(&mut out, w);
                added += 1;
                if added >= 3 {
                    break;
                }
            }
            if out.is_empty() {
                let cands = self.char_candidates();
                if cands.len() >= 2 {
                    let pair = format!("{}{}", cands[0], cands[1]);
                    if !pair.is_empty() {
                        out.push(pair);
                    }
                }
            }
        }
        out
    }

    /// 单字候选（当前音节，含模糊音命中的同键音节字），显示在候选栏第二行。
    pub fn char_candidates(&self) -> Vec<String> {
        if self.ascii || self.pinyin.is_empty() {
            return Vec::new();
        }
        let (n, chars) = self.split_prefix();
        if n == 0 {
            return Vec::new();
        }
        chars.chars().map(|c| c.to_string()).collect()
    }

    /// 当前候选列表（字符串）：书名联想 + 单字候选（供空格首选与测试）。
    pub fn candidates(&self) -> Vec<String> {
        let mut out = self.assoc_candidates();
        for c in self.char_candidates() {
            push_unique(&mut out, &c);
        }
        out
    }

    /// 英文候选上屏：补全当前半截词（替换已输入前缀）或插入下一个词，统一补一个空格。
    fn commit_ascii(&mut self, s: &str) {
        let ci = self.cursor.min(self.char_len());
        let cb = self.byte_at(ci);
        let before = &self.text[..cb];
        let start = trailing_alpha_start(before);
        let prefix = before[start..].to_string();
        let mut insert = String::with_capacity(s.len() + 1);
        insert.push_str(s);
        insert.push(' ');
        if !prefix.is_empty()
            && s.len() >= prefix.len()
            && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
        {
            self.text.replace_range(start..cb, &insert);
            self.cursor = self.text[..start].chars().count() + insert.chars().count();
        } else {
            let b = self.byte_at(ci);
            self.text.insert_str(b, &insert);
            self.cursor = ci + insert.chars().count();
        }
        self.cand_page = 0;
        self.assoc_page = 0;
    }

    /// 上屏候选：单字只消耗当前音节；书名候选（多字）清空整段拼音；
    /// 拼音为空时是联想补全，只追加匹配后缀之后的部分。
    pub fn commit(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        if self.ascii {
            self.commit_ascii(s);
            return;
        }
        if self.pinyin.is_empty() {
            let before = self.text_before_cursor().to_string();
            let suffix = assoc_suffix(&before, s).to_string();
            self.insert_at_cursor(&suffix);
            self.cand_page = 0;
            return;
        }
        if s.chars().count() > 1 {
            self.pinyin.clear();
        } else {
            let (n, _) = self.split_prefix();
            if n > 0 {
                self.pinyin.drain(..n);
            }
        }
        self.insert_at_cursor(s);
        self.cand_page = 0;
    }

    /// 空格首选：有拼音时选第一行联想词或当前音节第一字，优先单字（符合空格出字习惯）。
    pub fn commit_first(&mut self) -> bool {
        let first = if !self.pinyin.is_empty() {
            self.char_candidates().into_iter().next().or_else(|| self.assoc_candidates().into_iter().next())
        } else {
            self.assoc_candidates().into_iter().next()
        };
        if let Some(s) = first {
            self.commit(&s);
            return true;
        }
        false
    }

    /// 插入字面 ASCII 字符（数字/符号页），不进入拼音组合串
    pub fn push_char(&mut self, ch: char) {
        if !self.pinyin.is_empty() { self.flush_pinyin(); }
        let mut buf = [0u8; 4];
        self.insert_at_cursor(ch.encode_utf8(&mut buf));
    }

    pub fn push_space(&mut self) {
        if !self.pinyin.is_empty() {
            if !self.commit_first() {
                self.flush_pinyin();
            }
            if !self.pinyin.is_empty() && self.split_prefix().0 == 0 {
                self.flush_pinyin();
            }
        } else {
            self.insert_at_cursor(" ");
        }
    }

    pub fn flush_pinyin(&mut self) {
        if !self.pinyin.is_empty() {
            let p = std::mem::take(&mut self.pinyin);
            self.insert_at_cursor(&p);
        }
        self.cand_page = 0;
        self.assoc_page = 0;
    }

    pub fn keyword(&self) -> String {
        self.display().trim().to_string()
    }

    /// 完整显示文本：未上屏拼音插在光标处（拼音之后仍是光标右侧文本）。
    pub fn display(&self) -> String {
        let b = self.byte_at(self.cursor.min(self.char_len()));
        let mut s = String::with_capacity(self.text.len() + self.pinyin.len());
        s.push_str(&self.text[..b]);
        s.push_str(&self.pinyin);
        s.push_str(&self.text[b..]);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_415_syllables() {
        let tb = table();
        assert_eq!(tb.len(), 415, "必须覆盖 415 个无调拼音音节");
        for py in ["a", "zhuang", "lv", "lve", "nv", "nve", "cen", "zhei", "ng", "m"] {
            assert!(tb.contains_key(py), "缺少音节 {}", py);
            assert!(tb.get(py).map(|s| !s.is_empty()).unwrap_or(false), "音节 {} 候选为空", py);
        }
        assert!(tb.keys().all(|k| k.chars().all(|c| c.is_ascii_lowercase())), "音节键只能是小写 ASCII 字母");
    }

    #[test]
    fn split_prefix_uses_longest_syllable() {
        let mut ime = Ime::new();
        for ch in "xiuxian".chars() { ime.push_letter(ch); }
        let (n, chars) = ime.split_prefix();
        assert_eq!(&ime.pinyin[..n], "xiu");
        assert!(chars.contains('修'));
        assert!(ime.keyword().starts_with("xiu"));
    }

    #[test]
    fn commit_candidates_builds_chinese_text() {
        let mut ime = Ime::new();
        for ch in "xiuxian".chars() { ime.push_letter(ch); }
        assert!(ime.candidates().iter().any(|c| c == "修"));
        ime.commit("修");
        assert_eq!(ime.pinyin, "xian");
        assert!(ime.candidates().iter().any(|c| c == "仙"));
        ime.commit("仙");
        assert_eq!(ime.text, "修仙");
        assert!(ime.pinyin.is_empty());
        assert_eq!(ime.keyword(), "修仙");
    }

    #[test]
    fn space_commits_or_separates() {
        let mut ime = Ime::new();
        for ch in "ren".chars() { ime.push_letter(ch); }
        ime.push_space();
        assert_eq!(ime.text, "人");
        assert!(ime.pinyin.is_empty());
        ime.push_space();
        assert_eq!(ime.text, "人 ");
        ime.push_letter('a');
        ime.push_space();
        assert_eq!(ime.text, "人 啊");
    }

    #[test]
    fn ascii_mode_and_backspace() {
        let mut ime = Ime::new();
        ime.push_letter('a');
        ime.push_letter('b');
        ime.toggle_mode();
        assert!(ime.ascii);
        assert_eq!(ime.text, "ab");
        assert!(ime.pinyin.is_empty());
        ime.push_letter('C');
        ime.push_letter('d');
        ime.backspace();
        assert_eq!(ime.text, "abC");
        ime.backspace();
        ime.backspace();
        assert_eq!(ime.text, "a");
        ime.clear();
        assert_eq!(ime.text, "");
    }

    #[test]
    fn word_dict_suggests_exact_title_by_pinyin() {
        let mut ime = Ime::new();
        for ch in "santi".chars() { ime.push_letter(ch); }
        let c = ime.candidates();
        assert_eq!(c.first().map(|s| s.as_str()), Some("三体"), "candidates={:?}", c);
        ime.commit("三体");
        assert_eq!(ime.text, "三体");
        assert!(ime.pinyin.is_empty());
    }

    #[test]
    fn word_dict_prefix_pinyin_suggests_long_title() {
        let mut ime = Ime::new();
        for ch in "guimi".chars() { ime.push_letter(ch); }
        let c = ime.candidates();
        assert!(c.iter().any(|s| s == "诡秘之主"), "candidates={:?}", c);
        ime.commit("诡秘之主");
        assert_eq!(ime.text, "诡秘之主");
        assert!(ime.pinyin.is_empty());
    }

    #[test]
    fn associative_suggestion_appends_only_suffix() {
        let mut ime = Ime::new();
        ime.push_char('诡');
        ime.push_char('秘');
        let c = ime.candidates();
        assert!(c.iter().any(|s| s == "诡秘之主"), "candidates={:?}", c);
        ime.commit("诡秘之主");
        assert_eq!(ime.text, "诡秘之主");
        assert!(ime.pinyin.is_empty());
        // 已输入完整书名后不再重复联想
        let c2 = ime.candidates();
        assert!(!c2.iter().any(|s| s == "诡秘之主"), "candidates={:?}", c2);
    }

    #[test]
    fn word_dict_contains_expected_titles() {
        let dict = word_dict();
        assert!(dict.exact.get("guimizhizhu").map(|v| v.contains(&"诡秘之主")).unwrap_or(false));
        assert!(dict.exact.get("fanrenxiuxianzhuan").map(|v| v.contains(&"凡人修仙传")).unwrap_or(false));
        assert!(dict.exact.get("qingyunian").map(|v| v.contains(&"庆余年")).unwrap_or(false));
    }

    #[test]
    fn cursor_inserts_and_deletes_in_middle() {
        let mut ime = Ime::new();
        ime.set_text("abcd");
        assert_eq!(ime.cursor, 4);
        ime.set_cursor(2);
        ime.insert_at_cursor("X");
        assert_eq!(ime.text, "abXcd");
        assert_eq!(ime.cursor, 3);
        ime.backspace();
        assert_eq!(ime.text, "abcd");
        assert_eq!(ime.cursor, 2);
        ime.cursor_left();
        assert_eq!(ime.cursor, 1);
        ime.cursor_right();
        ime.cursor_right();
        assert_eq!(ime.cursor, 3);
    }

    #[test]
    fn pinyin_shows_at_cursor_and_commits_there() {
        let mut ime = Ime::new();
        ime.set_text("你好");
        ime.set_cursor(1);
        for ch in "xiu".chars() { ime.push_letter(ch); }
        assert_eq!(ime.display(), "你xiu好");
        assert_eq!(ime.display_cursor(), 4);
        ime.commit("修");
        assert_eq!(ime.text, "你修好");
        assert_eq!(ime.cursor, 2);
        assert_eq!(ime.display(), "你修好");
        ime.push_space();
        assert_eq!(ime.text, "你修 好");
        assert_eq!(ime.cursor, 3);
    }

    #[test]
    fn word_dict_contains_book_categories() {
        let dict = word_dict();
        for (py, w) in [("xuanhuan", "玄幻"), ("dushi", "都市"), ("yanqing", "言情"), ("kehuan", "科幻"), ("gudaiyanqing", "古代言情"), ("xianxia", "仙侠")] {
            let hit = dict.exact.get(py).map(|v| v.iter().take(3).any(|x| *x == w)).unwrap_or(false);
            assert!(hit, "分类 {} ({}) 应在候选前列", w, py);
        }
        let mut ime = Ime::new();
        for ch in "xuanhuan".chars() { ime.push_letter(ch); }
        assert_eq!(ime.assoc_candidates().first().map(|s| s.as_str()), Some("玄幻"));
    }

    #[test]
    fn fuzzy_n_l_and_nasal_candidates() {
        // 精确音节优先：nan 为南/男/难，lan 为兰/蓝/懒 等
        let mut ime = Ime::new();
        for ch in "nan".chars() { ime.push_letter(ch); }
        let (n, chars) = ime.split_prefix();
        assert_eq!(n, 3);
        assert!(chars.contains('男'), "nan chars={}", chars);
        let cc = ime.char_candidates();
        assert!(cc.iter().any(|s| s == "男"));
        // nan 与 lan 归一键不同（la/na 不合并），只有 lan 输入才混入 lan 候选
        ime.clear();
        for ch in "lan".chars() { ime.push_letter(ch); }
        let chars = ime.split_prefix().1;
        assert!(chars.contains('兰'), "lan chars={}", chars);
        // 前后鼻音：xin 合并 xing，feng 合并 fen
        ime.clear();
        for ch in "xin".chars() { ime.push_letter(ch); }
        let (n, chars) = ime.split_prefix();
        assert_eq!(n, 3);
        assert!(chars.contains('新') && chars.contains('兴'), "xin chars={}", chars);
        ime.clear();
        for ch in "feng".chars() { ime.push_letter(ch); }
        let (n, chars) = ime.split_prefix();
        assert_eq!(n, 4);
        assert!(chars.contains('风') && chars.contains('分'), "feng chars={}", chars);
        ime.clear();
        for ch in "fen".chars() { ime.push_letter(ch); }
        let chars = ime.split_prefix().1;
        assert!(chars.contains('分') && chars.contains('风'), "fen chars={}", chars);
        // 联想兜底：模糊输入也能给出联想词（n/l 或前后鼻音容错），且不混入精确输入的误配
        ime.clear();
        for ch in "santi".chars() { ime.push_letter(ch); }
        assert_eq!(ime.assoc_candidates().first().map(|s| s.as_str()), Some("三体"));
        ime.clear();
        for ch in "xianxia".chars() { ime.push_letter(ch); }
        assert!(ime.assoc_candidates().iter().any(|s| s == "仙侠"), "assoc={:?}", ime.assoc_candidates());
        ime.clear();
        for ch in "xianxi".chars() { ime.push_letter(ch); }
        assert!(!ime.assoc_candidates().is_empty(), "xianxi 应有模糊联想");
    }

    #[test]
    fn assoc_and_char_lists_are_separated() {
        let mut ime = Ime::new();
        for ch in "santi".chars() { ime.push_letter(ch); }
        assert_eq!(ime.assoc_candidates().first().map(|s| s.as_str()), Some("三体"));
        assert!(ime.assoc_candidates().iter().all(|s| s.chars().count() > 1));
        assert!(ime.char_candidates().iter().all(|s| s.chars().count() == 1));
        assert!(ime.candidates().iter().any(|s| s == "三体"));
    }

    #[test]
    fn general_zh_word_and_text_associations() {
        let mut ime = Ime::new();
        for ch in "nihao".chars() { ime.push_letter(ch); }
        let c = ime.assoc_candidates();
        assert!(c.iter().any(|s| s == "你好"), "candidates={:?}", c);
        ime.commit("你好");
        assert_eq!(ime.text, "你好");
        assert!(ime.pinyin.is_empty());
        let after = ime.candidates();
        assert!(after.iter().any(|s| s == "吗" || s == "我"), "after={:?}", after);
        // 单字起联：输入「我」后也应给出后续词
        ime.clear();
        ime.push_char('我');
        let one = ime.assoc_candidates();
        assert!(one.iter().any(|s| s == "的" || s == "是" || s == "在"), "one={:?}", one);
    }

    #[test]
    fn general_zh_pinyin_prefix_suggests_words() {
        let mut ime = Ime::new();
        for ch in "xian".chars() { ime.push_letter(ch); }
        let c = ime.assoc_candidates();
        assert!(c.iter().any(|s| s == "现在"), "candidates={:?}", c);
        ime.clear();
        for ch in "zhongguo".chars() { ime.push_letter(ch); }
        assert!(ime.assoc_candidates().iter().any(|s| s == "中国"));
    }

    #[test]
    fn english_completion_and_next_word() {
        let mut ime = Ime::new();
        ime.toggle_mode();
        assert!(ime.ascii);
        for ch in "hel".chars() { ime.push_letter(ch); }
        let c = ime.assoc_candidates();
        assert!(c.iter().any(|s| s == "hello"), "candidates={:?}", c);
        ime.commit("hello");
        assert_eq!(ime.text, "hello ");
        assert_eq!(ime.cursor, 6);
        // 大写锁定输入「HEL」时补全保持全大写
        ime.clear();
        for ch in "HEL".chars() { ime.push_letter(ch); }
        let caps_c = ime.assoc_candidates();
        assert!(caps_c.iter().any(|s| s == "HELLO"), "caps candidates={:?}", caps_c);
        // 下一个词：thank 之后应能联想 you
        ime.clear();
        for ch in "thank ".chars() { ime.push_letter(ch); }
        let n = ime.assoc_candidates();
        assert!(n.iter().any(|s| s == "you"), "next={:?}", n);
        ime.commit("you");
        assert_eq!(ime.text, "thank you ");
        // 手工键入完整单词不误加空格
        ime.clear();
        for ch in "abc".chars() { ime.push_letter(ch); }
        assert_eq!(ime.text, "abc");
        // 句首大写
        ime.clear();
        for ch in "good. ".chars() { ime.push_letter(ch); }
        let sent = ime.assoc_candidates();
        assert!(sent.iter().all(|s| s.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)), "sent={:?}", sent);
    }
}
