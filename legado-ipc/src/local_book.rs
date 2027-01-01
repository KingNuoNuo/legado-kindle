//! 本地书籍共享类型与文件名解析辅助（主程序与 legado-engine 共用）。
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub url: String,
    /// 目录层级（0 顶层，向下递增；用于目录页缩进展示）
    #[serde(default)]
    pub level: u8,
}

/// legado-engine 本地导入完成后返回给主程序的书籍元数据。
/// PDF 内嵌书签/大纲条目（引擎导入时写入 pdf_toc.json，主程序阅读器目录使用）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PdfOutlineItem {
    #[serde(default)]
    pub title: String,
    /// 0 基页索引，与 PDF 页章节序号一致
    #[serde(default)]
    pub page: usize,
    /// 书签层级（0 为顶层，向下递增）
    #[serde(default)]
    pub level: u8,
}

/// 可重排 EPUB/MOBI 由 legado-doc 渲染整页图时的排版参数（主程序按当前阅读设置传入；旧请求缺省使用默认值）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocReflowOptions {
    pub width: u32,
    pub height: u32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub paragraph_spacing: f32,
    pub indent_chars: u8,
    pub justify: bool,
    /// true：图文混排（输出绘制指令由阅读器直接绘制文本/矢量）；false：整页位图输出。
    pub vector: bool,
    /// 正文优先字体文件路径（设备上由阅读设置传入；缺失时用引擎默认字体）。
    #[serde(default)]
    pub font_file: Option<String>,
}

impl Default for DocReflowOptions {
    fn default() -> Self {
        Self {
            width: 1272, height: 1696,
            margin_top: 72.0, margin_bottom: 72.0, margin_left: 72.0, margin_right: 72.0,
            font_size: 44.0, line_height: 1.7,
            letter_spacing: 0.0, paragraph_spacing: 0.0,
            indent_chars: 2, justify: true, vector: true, font_file: None,
        }
    }
}

/// PDF 页渲染参数（主程序按书籍排版设置传入引擎；旧请求缺省使用默认值）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfRenderOptions {
    pub crop_enabled: bool,
    pub crop_threshold: u8,
    pub crop_margin: u8,
    pub contrast: f32,
    pub brightness: i32,
    pub text_darken: u8,
    pub invert: bool,
    pub bg_remove: bool,
    pub sharpen: bool,
    pub binarize: bool,
    pub rotation: u16,
    /// 矢量文字层：提取文字块并把浅底文字抹白改由阅读器矢量化重绘；false 时整页位图渲染
    #[serde(default = "default_vector_text")]
    pub vector_text: bool,
    /// 渲染目标视口物理像素（0 表示未指定，按页规格基准尺寸渲染）；用于按屏幕实际像素渲染避免缩放发虚
    #[serde(default)]
    pub view_w: u32,
    #[serde(default)]
    pub view_h: u32,
}

fn default_vector_text() -> bool { true }

impl Default for PdfRenderOptions {
    fn default() -> Self {
        Self {
            crop_enabled: true,
            crop_threshold: 245,
            crop_margin: 4,
            contrast: 1.0,
            brightness: 0,
            text_darken: 0,
            invert: false,
            bg_remove: false,
            sharpen: false,
            binarize: false,
            rotation: 0,
            vector_text: true,
            view_w: 0,
            view_h: 0,
        }
    }
}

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
            let cand = stem[i + key.len()..].trim().trim_end_matches([')', '）']);
            if !cand.is_empty() && cand.chars().count() <= 20 { return cand.to_string(); }
        }
    }
    String::new()
}

/// 书名清洗：只去除首尾空白，保留「：」「（」后的副标题与备注（完整书名）。
pub fn clean_book_title(title: &str) -> String {
    title.trim().to_string()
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
            let author = author.trim_end_matches([')', '）']).trim();
            if !name.is_empty() && !author.is_empty() && author.chars().count() <= 20 {
                return (name.to_string(), author.to_string());
            }
        }
    }
    // 3) 默认：去掉书名后的括号备注/来源标记，作者从括号里取（保留冒号后的副标题）
    let stem = stem.trim_end_matches(".txt").trim_end_matches(".epub");
    let cut = [" (", "（", " [", "【"].iter().filter_map(|p| stem.find(p)).min().unwrap_or(stem.len());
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
        assert_eq!(analyze_name_author(Path::new("三体：黑暗森林.txt")), ("三体：黑暗森林".to_string(), "".to_string()));
        assert_eq!(analyze_name_author(Path::new("Book Title: Subtitle (Author).epub")), ("Book Title: Subtitle".to_string(), "Author".to_string()));
    }

    #[test]
    fn clean_title_keeps_full_name() {
        assert_eq!(clean_book_title("三体：黑暗森林"), "三体：黑暗森林");
        assert_eq!(clean_book_title("活着（余华）"), "活着（余华）");
        assert_eq!(clean_book_title("Dune: Messiah"), "Dune: Messiah");
        assert_eq!(clean_book_title("  三体：黑暗森林（精校版）  "), "三体：黑暗森林（精校版）");
        assert_eq!(clean_book_title("（测试）"), "（测试）");
    }
}
