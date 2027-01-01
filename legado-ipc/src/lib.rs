//! 主程序与 legado-worker 之间的轻量共享类型。
//! 只依赖 serde/url，不引入 tokio、reqwest、rquickjs 等重依赖。
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub mod html;
pub mod image;
pub mod local_book;

fn default_search_threads() -> u8 { 2 }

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
    /// 书源目录规则标记的卷/分卷项，用于生成目录层级
    #[serde(default)]
    pub is_volume: bool,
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
    // 绝大多数 URL 不含控制字符：直接 trim 拷贝一次，省掉中间的过滤 String。
    if input
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        input
            .chars()
            .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\r' | '\t'))
            .collect::<String>()
            .trim()
            .to_string()
    } else {
        input.trim().to_string()
    }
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
    /// 应用内更新检查（引擎侧 DNS 解析 IPv4 优先，IPv6 仅作回退）
    UpdateCheck { url: String, timeout: u32 },
    /// 应用内自更新：下载更新包到安装目录，校验 SHA-256 与包内校验清单后原子替换程序文件。
    /// `version` 为更新清单声明的版本号，用于核对包内 manifest.json。
    UpdateInstall {
        url: String,
        #[serde(default)]
        sha256: String,
        #[serde(default)]
        size: u64,
        #[serde(default)]
        version: Vec<u32>,
        #[serde(default)]
        timeout: u32,
    },
    Search { source: Value, key: String, page: i32 },
    Explore { source: Value, url_rule: String, page: i32 },
    ExploreKinds { source: Value },
    SearchAll { sources: Vec<Value>, key: String, #[serde(default = "default_search_threads")] threads: u8 },
    PrefetchContent {
        source: Value,
        chapter_url: String,
        book_url: String,
        book_name: String,
        chapter_title: String,
        chapter_index: i32,
        book_id: String,
    },
    FetchImageCache {
        url: String,
        referer: String,
        timeout: u32,
        hash: String,
        #[serde(default)]
        reverse_proxy: bool,
    },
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
        #[serde(default)]
        reverse_proxy_mode: String,
        #[serde(default)]
        reverse_proxy_enabled: Option<bool>,
        #[serde(default)]
        reverse_proxy: String,
        #[serde(default)]
        reverse_proxy_key: String,
        #[serde(default)]
        cf_proxy: String,
        #[serde(default)]
        cf_proxy_key: String,
        #[serde(default)]
        reverse_proxy_strategy: String,
    },
    /// 本地书籍导入/解析：worker 读取原文件并写入 chapters/toc/images/cover 缓存。
    ImportBook {
        path: String,
        #[serde(default)]
        txt_rules: Vec<String>,
        /// 本地 TXT 指定编码："" 自动，"UTF-8" / "GBK" / "Big5"
        #[serde(default)]
        charset: String,
        /// 重解析/更新目录时指定目标书籍缓存 ID；空则按文件内容生成新 ID
        #[serde(default)]
        target_id: String,
        /// 可重排 EPUB/MOBI 整页渲染参数（当前阅读视口/字号/边距）
        #[serde(default)]
        reflow: Option<local_book::DocReflowOptions>,
    },
    /// 懒排版可重排文档：按需生成某章的页标记与每页起始字符（章节首次打开时调用）。
    ReflowChapterPages {
        path: String,
        book_id: String,
        chapter: usize,
        #[serde(default)]
        reflow: Option<local_book::DocReflowOptions>,
    },
    /// 旧 EPUB 懒升级：有正文图片时重导入，否则只标记图片缓存已完成。
    UpgradeLocalBook {
        path: String,
        book_id: String,
        #[serde(default)]
        reflow: Option<local_book::DocReflowOptions>,
    },
    /// 懒提取旧 EPUB 封面并写入 cover.bin / cover.v2。
    ExtractEpubCover {
        path: String,
        book_id: String,
    },
    /// 按需提取本地 EPUB 正文图片：按 images.idx 索引解码指定 hash 的图片写入
    /// cache/books/<book_id>/images/<hash>.bin，返回实际写出的 hash 列表。
    ExtractBookImages {
        path: String,
        book_id: String,
        #[serde(default)]
        hashes: Vec<String>,
        /// 当前章节已引用的全部 hash：缓存淘汰时保护它们不被误删
        #[serde(default)]
        protect: Vec<String>,
        /// PDF 页渲染选项（裁边/画面调整/旋转）；非 PDF 忽略
        #[serde(default)]
        pdf_options: Option<local_book::PdfRenderOptions>,
        /// 可重排页渲染参数（字体文件等需与 reflow_chapter_pages 一致，命中排版缓存）
        #[serde(default)]
        reflow: Option<local_book::DocReflowOptions>,
    },
    /// 按目标视口像素尺寸重渲染 PDF 单页（沿用 images.idx 中已缓存的裁剪框），
    /// 覆盖 cache/books/<book_id>/images/<hash>.bin，返回实际渲染宽高。
    RenderPdfPage {
        path: String,
        book_id: String,
        hash: String,
        width: u32,
        height: u32,
        /// PDF 页渲染选项（裁边/画面调整/旋转）
        #[serde(default)]
        pdf_options: Option<local_book::PdfRenderOptions>,
    },
    /// 旧 PDF 懒补内嵌大纲目录：解析源 PDF 书签并写入 cache/books/<book_id>/pdf_toc.json。
    ExtractPdfOutline {
        path: String,
        book_id: String,
    },
    /// 切换 PDF 阅读模式：enable=true 生成按页文字重排章节；false 还原整页图片索引章节。
    PdfSetReflow {
        path: String,
        book_id: String,
        enable: bool,
    },
    /// 远程封面：下载并解码缩放后直接写入 cover.bin / cover.v2。
    CoverFromUrl {
        book_id: String,
        url: String,
        #[serde(default)]
        referer: String,
        timeout: u32,
        #[serde(default)]
        reverse_proxy: bool,
    },
    /// 本地图片更换封面：读取图片文件并写入 cover.bin / cover.v2。
    CoverFromFile {
        book_id: String,
        path: String,
    },
    /// 网络封面搜索：按书名/作者搜索 Google Books / 豆瓣读书 / Open Library 并写入 cover.bin。
    CoverOnline {
        book_id: String,
        title: String,
        #[serde(default)]
        author: String,
        timeout: u32,
    },
    /// 封面候选：收集网络候选与本地图片候选，并生成预览图（explore-covers/<hash>.bin）。
    CoverCandidates {
        title: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        cover_url: String,
        #[serde(default)]
        cover_referer: String,
        #[serde(default)]
        cover_reverse_proxy: bool,
        #[serde(default)]
        timeout: u32,
    },
    /// 将灰度 raw 缓存（YDR1）编码为 PNG，返回 base64（Web 封面接口使用）。
    ImagePng {
        path: String,
    },
    /// 词典查询：url_rule 中的 {{key}} 替换为关键词后抓取页面，再按 show_rule 解析。
    DictLookup {
        url_rule: String,
        #[serde(default)]
        show_rule: String,
        key: String,
        timeout: u32,
    },
    /// 本地词典（Kindle MOBI/AZW 字典、JSON/TXT/TSV 词表）：key 非空时查词返回 { values }，
    /// key 为空时检查词典文件返回 { name, count }。
    DictLocal {
        path: String,
        #[serde(default)]
        key: String,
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
    /// 反馈提交代理：POST JSON 到反馈服务端，返回 {status, body}。
    FeedbackSubmit {
        url: String,
        body: String,
        #[serde(default)]
        device_id: String,
        timeout: u32,
    },
    /// 反馈查询代理：GET 反馈服务端（历史/单条状态），返回 {status, body}。
    FeedbackQuery {
        url: String,
        #[serde(default)]
        device_id: String,
        #[serde(default)]
        token: String,
        timeout: u32,
    },
    /// 反馈删除代理：DELETE 反馈服务端（软删除），返回 {status, body}。
    FeedbackDelete {
        url: String,
        #[serde(default)]
        device_id: String,
        #[serde(default)]
        token: String,
        timeout: u32,
    },
    /// 飞牛书库（FnReader）客户端：`action` = `info` | `shelf` | `progress`。
    /// `params` 透传动作参数（`progress` 传 `{bookUrl, index, pos, title}`）。
    #[serde(rename = "fnreader")]
    FnReader {
        action: String,
        base: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        params: Value,
        #[serde(default)]
        timeout: u32,
    },
    /// BookOrbit 书库：`action` = `info` | `shelf` | `download` | `cover` | `progress_get` | `progress_put`。
    #[serde(rename = "bookorbit")]
    BookOrbit {
        action: String,
        base: String,
        #[serde(default)]
        api_key: String,
        #[serde(default)]
        koreader_user: String,
        #[serde(default)]
        koreader_key: String,
        #[serde(default)]
        params: Value,
        #[serde(default)]
        timeout: u32,
    },
    /// OPDS 书库（Atom 目录）：`action` = `info` | `shelf` | `download`。
    /// `params`：`download` 传 `{url, name}`（文件名，落盘到 import/opds/）。
    #[serde(rename = "opds")]
    Opds {
        action: String,
        base: String,
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
        #[serde(default)]
        params: Value,
        #[serde(default)]
        timeout: u32,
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
            WorkerRequest::UpdateCheck { .. } => "update_check",
            WorkerRequest::UpdateInstall { .. } => "update_install",
            WorkerRequest::Search { .. } => "search",
            WorkerRequest::Explore { .. } => "explore",
            WorkerRequest::ExploreKinds { .. } => "explore_kinds",
            WorkerRequest::SearchAll { .. } => "search_all",
            WorkerRequest::PrefetchContent { .. } => "prefetch_content",
            WorkerRequest::FetchImageCache { .. } => "fetch_image_cache",
            WorkerRequest::Webdav { .. } => "webdav",
            WorkerRequest::Configure { .. } => "configure",
            WorkerRequest::ImportBook { .. } => "import_book",
            WorkerRequest::ReflowChapterPages { .. } => "reflow_chapter_pages",
            WorkerRequest::UpgradeLocalBook { .. } => "upgrade_local_book",
            WorkerRequest::ExtractEpubCover { .. } => "extract_epub_cover",
            WorkerRequest::ExtractBookImages { .. } => "extract_book_images",
            WorkerRequest::RenderPdfPage { .. } => "render_pdf_page",
            WorkerRequest::ExtractPdfOutline { .. } => "extract_pdf_outline",
            WorkerRequest::PdfSetReflow { .. } => "pdf_set_reflow",
            WorkerRequest::CoverFromUrl { .. } => "cover_from_url",
            WorkerRequest::CoverFromFile { .. } => "cover_from_file",
            WorkerRequest::CoverOnline { .. } => "cover_online",
            WorkerRequest::CoverCandidates { .. } => "cover_candidates",
            WorkerRequest::ImagePng { .. } => "image_png",
            WorkerRequest::DictLookup { .. } => "dict_lookup",
            WorkerRequest::DictLocal { .. } => "dict_local",
            WorkerRequest::BackupCreate { .. } => "backup_create",
            WorkerRequest::BackupRestore { .. } => "backup_restore",
            WorkerRequest::FeedbackSubmit { .. } => "feedback_submit",
            WorkerRequest::FeedbackQuery { .. } => "feedback_query",
            WorkerRequest::FeedbackDelete { .. } => "feedback_delete",
            WorkerRequest::FnReader { .. } => "fnreader",
            WorkerRequest::Opds { .. } => "opds",
            WorkerRequest::BookOrbit { .. } => "bookorbit",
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fnreader_op_is_fnreader_and_fields_drop_op() {
        let req = WorkerRequest::FnReader {
            action: "shelf".to_string(),
            base: "http://192.168.1.10:1122".to_string(),
            token: "tok-123".to_string(),
            params: json!({"bookUrl": "https://example.com/b/1", "index": 3}),
            timeout: 20,
        };
        assert_eq!(req.op(), "fnreader");
        let fields = req.fields();
        assert!(fields.get("op").is_none(), "fields 不应带 op：{fields}");
        assert_eq!(fields["action"], "shelf");
        assert_eq!(fields["base"], "http://192.168.1.10:1122");
        assert_eq!(fields["token"], "tok-123");
        assert_eq!(fields["params"]["index"], 3);
        assert_eq!(fields["timeout"], 20);
    }

    #[test]
    fn bookorbit_op_is_bookorbit_and_defaults() {
        let v = json!({"op": "bookorbit", "action": "shelf", "base": "http://h:3000", "api_key": "bok_x"});
        let req: WorkerRequest = serde_json::from_value(v).expect("反序列化 BookOrbit");
        assert_eq!(req.op(), "bookorbit");
        let fields = req.fields();
        assert_eq!(fields["action"], "shelf");
        assert_eq!(fields["api_key"], "bok_x");
        assert_eq!(fields["timeout"], 0);
        assert_eq!(fields["koreader_user"], "");
        assert!(fields.get("op").is_none());
    }

    #[test]
    fn opds_op_is_opds_and_defaults() {
        let v = json!({"op": "opds", "action": "shelf", "base": "http://h:8080/opds"});
        let req: WorkerRequest = serde_json::from_value(v).expect("反序列化 Opds");
        assert_eq!(req.op(), "opds");
        let fields = req.fields();
        assert!(fields.get("op").is_none());
        match req {
            WorkerRequest::Opds { action, base, username, password, params, timeout } => {
                assert_eq!(action, "shelf");
                assert_eq!(base, "http://h:8080/opds");
                assert_eq!(username, "");
                assert_eq!(password, "");
                assert!(params.is_null());
                assert_eq!(timeout, 0);
            }
            other => panic!("期望 Opds，实际 {other:?}"),
        }
    }

    #[test]
    fn fnreader_deserializes_with_defaults() {
        let v = json!({"op": "fnreader", "action": "info", "base": "http://192.168.1.10:1122"});
        let req: WorkerRequest = serde_json::from_value(v).expect("反序列化 FnReader");
        match req {
            WorkerRequest::FnReader { action, base, token, params, timeout } => {
                assert_eq!(action, "info");
                assert_eq!(base, "http://192.168.1.10:1122");
                assert_eq!(token, "");
                assert!(params.is_null());
                assert_eq!(timeout, 0);
            }
            other => panic!("期望 FnReader，实际 {other:?}"),
        }
    }

    #[test]
    fn update_install_op_and_defaults() {
        let v = json!({"op": "update_install", "url": "https://example.com/a.kpkg"});
        let req: WorkerRequest = serde_json::from_value(v).expect("反序列化 UpdateInstall");
        assert_eq!(req.op(), "update_install");
        let fields = req.fields();
        assert!(fields.get("op").is_none());
        assert_eq!(fields["url"], "https://example.com/a.kpkg");
        assert_eq!(fields["sha256"], "");
        assert_eq!(fields["size"], 0);
        assert!(fields["version"].as_array().map(|a| a.is_empty()).unwrap_or(false));
        assert_eq!(fields["timeout"], 0);
    }
}

