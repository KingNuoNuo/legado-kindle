//! 主程序与 legado-worker 之间的轻量共享类型。
//! 只依赖 serde/url，不引入 tokio、reqwest、rquickjs 等重依赖。
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub mod html;
pub mod image;
pub mod local_book;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct BookSource {
    pub book_source_name: String,
    pub book_source_url: String,
    pub book_source_type: Option<i32>,
    pub search_url: Option<String>,
    pub explore_url: Option<String>,
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchBook {
    pub name: String,
    pub author: String,
    pub book_url: String,
    pub origin: String,
    pub cover_url: Option<String>,
    pub intro: Option<String>,
    pub kind: Option<String>,
    pub last_chapter: Option<String>,
    pub update_time: Option<String>,
    pub word_count: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book_source_urls: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ExploreKind {
    #[serde(alias = "name")]
    pub title: String,
    pub url: Option<String>,
    #[serde(rename = "type")]
    pub kind_type: Option<String>,
    pub action: Option<String>,
    pub chars: Option<Vec<Option<String>>>,
    pub default: Option<String>,
    pub view_name: Option<String>,
    pub style: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExploreKindType {
    Url,
    Text,
    Button,
    Toggle,
    Select,
}

impl ExploreKind {
    pub fn kind_type(&self) -> ExploreKindType {
        match self.kind_type.as_deref().map(str::trim) {
            Some("text") => ExploreKindType::Text,
            Some("button") => ExploreKindType::Button,
            Some("toggle") => ExploreKindType::Toggle,
            Some("select") => ExploreKindType::Select,
            _ => ExploreKindType::Url,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct BookInfo {
    pub name: String,
    pub author: String,
    pub intro: Option<String>,
    pub cover_url: Option<String>,
    pub latest_chapter_title: Option<String>,
    pub toc_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct BookChapterLite {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceRuleStep {
    pub pattern: String,
    pub flags: String,
    pub replacement: String,
    #[serde(default)]
    pub is_script: bool,
}

fn normalize_source_url(input: &str) -> String {
    input
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\r' | '\t'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// 与 legado-core 的 absolute_url 语义保持一致的精简实现。
pub fn absolute_url(base: &str, url: &str) -> String {
    let base = normalize_source_url(base);
    let url = normalize_source_url(url);
    if url.trim().is_empty() {
        return base;
    }
    if url.starts_with("javascript") {
        return String::new();
    }
    if url.starts_with("data:") || url.starts_with("http://") || url.starts_with("https://") {
        return url;
    }
    if url.starts_with("//") {
        return format!("https:{}", url);
    }
    if let Ok(mut parsed) = url::Url::parse(&base) {
        parsed.set_query(None);
        parsed.set_fragment(None);
        if let Ok(joined) = parsed.join(&url) {
            return joined.to_string();
        }
    }
    url
}

/// 主程序发往 worker 的类型化请求；序列化后仍保持原有 JSON 行协议字段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WorkerRequest {
    ApplyReplaceJs { text: String, steps: Vec<ReplaceRuleStep> },
    FetchImage { url: String, #[serde(default)] referer: String, timeout: u32 },
    ChapterList { source: Value, toc_url: String, book_url: String },
    BookBundle { source: Value, book_url: String },
    Content {
        source: Value,
        chapter_url: String,
        book_url: String,
        book_name: String,
        chapter_title: String,
        chapter_index: i32,
    },
    HttpGet { url: String, timeout: u32 },
    Search { source: Value, key: String, page: i32 },
    Explore { source: Value, url_rule: String, page: i32 },
    ExploreKinds { source: Value },
    SearchAll { sources: Vec<Value>, key: String },
    PrefetchContent {
        source: Value,
        chapter_url: String,
        book_url: String,
        book_name: String,
        chapter_title: String,
        chapter_index: i32,
        book_id: String,
    },
    FetchImageCache { url: String, referer: String, timeout: u32, hash: String },
    Webdav {
        action: String,
        url: String,
        account: String,
        password: String,
        #[serde(default)]
        file: String,
        timeout: u64,
    },
    Configure {
        #[serde(default)]
        proxy_mode: String,
        #[serde(default)]
        proxy: String,
        #[serde(default)]
        user_agent: String,
    },
    /// 本地书籍导入/解析：worker 读取原文件并写入 chapters/toc/images/cover 缓存。
    ImportBook {
        path: String,
        #[serde(default)]
        txt_rules: Vec<String>,
    },
    /// 旧 EPUB 懒升级：有正文图片时重导入，否则只标记图片缓存已完成。
    UpgradeLocalBook {
        path: String,
        book_id: String,
    },
    /// 懒提取旧 EPUB 封面并写入 cover.bin / cover.v2。
    ExtractEpubCover {
        path: String,
        book_id: String,
    },
    /// 远程封面：下载并解码缩放后直接写入 cover.bin / cover.v2。
    CoverFromUrl {
        book_id: String,
        url: String,
        #[serde(default)]
        referer: String,
        timeout: u32,
    },
    /// 将灰度 raw 缓存（YDR1）编码为 PNG，返回 base64（Web 封面接口使用）。
    ImagePng {
        path: String,
    },
    /// 备份：把 data_dir 下的指定文件打包为 zip（target 为完整输出路径）。
    BackupCreate {
        target: String,
        #[serde(default)]
        files: Vec<String>,
    },
    /// 恢复备份：解包非 config.json 文件并返回 config.json 原文供主程序合并。
    BackupRestore {
        zip_path: String,
        #[serde(default)]
        files: Vec<String>,
    },
}

impl WorkerRequest {
    pub fn op(&self) -> &'static str {
        match self {
            WorkerRequest::ApplyReplaceJs { .. } => "apply_replace_js",
            WorkerRequest::FetchImage { .. } => "fetch_image",
            WorkerRequest::ChapterList { .. } => "chapter_list",
            WorkerRequest::BookBundle { .. } => "book_bundle",
            WorkerRequest::Content { .. } => "content",
            WorkerRequest::HttpGet { .. } => "http_get",
            WorkerRequest::Search { .. } => "search",
            WorkerRequest::Explore { .. } => "explore",
            WorkerRequest::ExploreKinds { .. } => "explore_kinds",
            WorkerRequest::SearchAll { .. } => "search_all",
            WorkerRequest::PrefetchContent { .. } => "prefetch_content",
            WorkerRequest::FetchImageCache { .. } => "fetch_image_cache",
            WorkerRequest::Webdav { .. } => "webdav",
            WorkerRequest::Configure { .. } => "configure",
            WorkerRequest::ImportBook { .. } => "import_book",
            WorkerRequest::UpgradeLocalBook { .. } => "upgrade_local_book",
            WorkerRequest::ExtractEpubCover { .. } => "extract_epub_cover",
            WorkerRequest::CoverFromUrl { .. } => "cover_from_url",
            WorkerRequest::ImagePng { .. } => "image_png",
            WorkerRequest::BackupCreate { .. } => "backup_create",
            WorkerRequest::BackupRestore { .. } => "backup_restore",
        }
    }

    pub fn fields(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(obj) = v.as_object_mut() {
            obj.remove("op");
        }
        v
    }
}

