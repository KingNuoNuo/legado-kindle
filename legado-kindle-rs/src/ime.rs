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

/// 极简拼音/英文输入法状态：拼音按「最长合法音节前缀」出候选字。
pub struct Ime {
    /// 已上屏文本
    pub text: String,
    /// 未上屏的拼音字母
    pub pinyin: String,
    /// true = 英文直输
    pub ascii: bool,
    /// 候选字翻页
    pub cand_page: usize,
}

impl Ime {
    pub fn new() -> Self {
        Self { text: String::new(), pinyin: String::new(), ascii: false, cand_page: 0 }
    }

    pub fn push_letter(&mut self, ch: char) {
        if self.ascii {
            self.text.push(ch);
        } else {
            self.pinyin.push(ch);
            self.cand_page = 0;
        }
    }

    pub fn backspace(&mut self) {
        if !self.pinyin.is_empty() {
            self.pinyin.pop();
            self.cand_page = 0;
        } else {
            self.text.pop();
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.pinyin.clear();
        self.cand_page = 0;
    }

    pub fn toggle_mode(&mut self) {
        if !self.pinyin.is_empty() {
            let p = std::mem::take(&mut self.pinyin);
            self.text.push_str(&p);
        }
        self.ascii = !self.ascii;
        self.cand_page = 0;
    }

    /// 返回（最长合法前缀字节数, 该音节对应的候选字串）
    pub fn split_prefix(&self) -> (usize, &'static str) {
        if self.ascii || self.pinyin.is_empty() {
            return (0, "");
        }
        let tb = table();
        let bytes = self.pinyin.as_bytes();
        let max = bytes.len().min(6);
        for n in (1..=max).rev() {
            if let Ok(s) = std::str::from_utf8(&bytes[..n]) {
                if s.is_ascii() {
                    if let Some(chars) = tb.get(s) {
                        return (n, *chars);
                    }
                }
            }
        }
        (0, "")
    }

    pub fn candidates(&self) -> Vec<char> {
        let (_, chars) = self.split_prefix();
        chars.chars().collect()
    }

    pub fn commit(&mut self, ch: char) {
        let (n, _) = self.split_prefix();
        if n > 0 {
            self.pinyin.drain(..n);
        }
        self.text.push(ch);
        self.cand_page = 0;
    }

    pub fn commit_first(&mut self) -> bool {
        let (n, chars) = self.split_prefix();
        if n == 0 {
            return false;
        }
        if let Some(ch) = chars.chars().next() {
            self.pinyin.drain(..n);
            self.text.push(ch);
            self.cand_page = 0;
            return true;
        }
        false
    }

    /// 插入字面 ASCII 字符（数字/符号页），不进入拼音组合串
    pub fn push_char(&mut self, ch: char) {
        self.text.push(ch);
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
            self.text.push(' ');
        }
    }

    pub fn flush_pinyin(&mut self) {
        if !self.pinyin.is_empty() {
            let p = std::mem::take(&mut self.pinyin);
            self.text.push_str(&p);
        }
        self.cand_page = 0;
    }

    pub fn keyword(&self) -> String {
        format!("{}{}", self.text, self.pinyin).trim().to_string()
    }

    pub fn display(&self) -> String {
        format!("{}{}", self.text, self.pinyin)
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
        assert!(ime.candidates().iter().any(|&c| c == '修'));
        ime.commit('修');
        assert_eq!(ime.pinyin, "xian");
        assert!(ime.candidates().iter().any(|&c| c == '仙'));
        ime.commit('仙');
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
}
