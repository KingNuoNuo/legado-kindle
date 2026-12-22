//! 本地书籍共享类型与文件名解析辅助（主程序与 legado-engine 共用）。
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub url: String,
}

/// legado-engine 本地导入完成后返回给主程序的书籍元数据。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportedBook {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    pub format: String,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub chapter_count: usize,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub last_read: i64,
}

/// EPUB 缺少 dc:creator 时，从常见文件名格式“书名 (作者) ...”里提取作者
pub fn author_from_stem(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    for (o, c) in [('(', ')'), ('（', '）'), ('[', ']'), ('【', '】')] {
        if let Some(pos) = stem.find(o) {
            let rest = &stem[pos + o.len_utf8()..];
            if let Some(end) = rest.find(c) {
                let cand = rest[..end].trim();
                let n = cand.chars().count();
                let low = cand.to_ascii_lowercase();
                if (1..=20).contains(&n) && !low.contains("lib") && !low.contains("z-") && !low.contains("http") && !cand.contains('：') {
                    return cand.to_string();
                }
            }
        }
    }
    for key in ["作者：", "作者:"] {
        if let Some(i) = stem.find(key) {
            let cand = stem[i + key.len()..].trim().trim_end_matches(|c: char| c == ')' || c == '）');
            if !cand.is_empty() && cand.chars().count() <= 20 { return cand.to_string(); }
        }
    }
    String::new()
}

/// 书名只保留「：」或「（」之前的主标题（含半角冒号/括号），避免副标题和版本备注挤占书架。
pub fn clean_book_title(title: &str) -> String {
    let t = title.trim();
    let cut = ["：", ":", "（", "("].iter().filter_map(|p| t.find(p)).min().unwrap_or(t.len());
    let name = t[..cut].trim();
    if name.is_empty() { t.to_string() } else { name.to_string() }
}

/// 参考 Legado LocalBook.analyzeNameAuthor：从常见文件名格式提取书名（与作者）
pub fn analyze_name_author(path: &Path) -> (String, String) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("未命名").trim();
    // 1) 《书名》...（作者：xxx / by xxx / 括号作者）
    if let Some(a) = stem.find('《') {
        let inner_start = a + '《'.len_utf8();
        if let Some(rel) = stem[inner_start..].find('》') {
            let b = inner_start + rel;
            let name = stem[inner_start..b].trim().to_string();
            if !name.is_empty() {
                let rest = format!("{}{}", &stem[..a], &stem[b + '》'.len_utf8()..]);
                let rest = rest.trim();
                let mut author = String::new();
                for key in ["作者：", "作者:", "作者", "by ", "BY ", "By "] {
                    if let Some(i) = rest.find(key) {
                        let cand = rest[i + key.len()..].trim();
                        let cand = cand.trim_matches(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '（' | '）' | '[' | ']' | '【' | '】' | '-' | '—' | '·'));
                        if !cand.is_empty() && cand.chars().count() <= 20 { author = cand.to_string(); break; }
                    }
                }
                if author.is_empty() { author = author_from_stem(path); }
                return (name, author);
            }
        }
    }
    // 2) 书名 作者：xxx / 书名 by xxx
    for key in ["作者：", "作者:", " by ", " BY "] {
        if let Some(i) = stem.find(key) {
            let name = stem[..i].trim();
            let author = stem[i + key.len()..].trim();
            let author = author.trim_end_matches(|c: char| c == ')' || c == '）').trim();
            if !name.is_empty() && !author.is_empty() && author.chars().count() <= 20 {
                return (name.to_string(), author.to_string());
            }
        }
    }
    // 3) 默认：去掉书名后的括号备注/来源标记，作者从括号里取
    let stem = stem.trim_end_matches(".txt").trim_end_matches(".epub");
    let cut = [" (", "(", "（", " [", "【", "：", ":"].iter().filter_map(|p| stem.find(p)).min().unwrap_or(stem.len());
    let name = stem[..cut].trim();
    let title = if name.is_empty() { stem.to_string() } else { name.to_string() };
    (title, author_from_stem(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_from_filename() {
        assert_eq!(author_from_stem(Path::new("极品公子 (烽火戏诸侯) (z-library.sk, 1lib.sk, z-lib.sk).epub")), "烽火戏诸侯");
        assert_eq!(author_from_stem(Path::new("某书（作者甲）.epub")), "作者甲");
        assert_eq!(author_from_stem(Path::new("sample.epub")), "");
    }

    #[test]
    fn name_author_from_filename() {
        assert_eq!(analyze_name_author(Path::new("《极品公子》作者：烽火戏诸侯.txt")), ("极品公子".to_string(), "烽火戏诸侯".to_string()));
        assert_eq!(analyze_name_author(Path::new("极品公子 by 烽火戏诸侯.epub")), ("极品公子".to_string(), "烽火戏诸侯".to_string()));
        assert_eq!(analyze_name_author(Path::new("极品公子 (烽火戏诸侯) (z-library.sk, 1lib.sk, z-lib.sk).epub")), ("极品公子".to_string(), "烽火戏诸侯".to_string()));
        assert_eq!(analyze_name_author(Path::new("sample.txt")), ("sample".to_string(), "".to_string()));
        assert_eq!(analyze_name_author(Path::new("三体：黑暗森林.txt")), ("三体".to_string(), "".to_string()));
        assert_eq!(analyze_name_author(Path::new("Book Title: Subtitle (Author).epub")), ("Book Title".to_string(), "Author".to_string()));
    }

    #[test]
    fn clean_title_cuts_at_colon_or_paren() {
        assert_eq!(clean_book_title("三体：黑暗森林"), "三体");
        assert_eq!(clean_book_title("活着（余华）"), "活着");
        assert_eq!(clean_book_title("Dune: Messiah"), "Dune");
        assert_eq!(clean_book_title("Pride and Prejudice"), "Pride and Prejudice");
        assert_eq!(clean_book_title("（测试）"), "（测试）");
    }
}
