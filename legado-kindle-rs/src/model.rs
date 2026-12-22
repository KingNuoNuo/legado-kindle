use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bookmark {
    pub chapter: usize,
    pub char_offset: usize,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Book {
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
    pub added_at: i64,
    #[serde(default)]
    pub last_read: i64,
    #[serde(default)]
    pub progress: ReadingProgress,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default)]
    pub book_url: String,
    #[serde(default)]
    pub toc_url: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub intro: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub latest_chapter: String,
    /// 喜爱（★ 星标）
    #[serde(default)]
    pub favorite: bool,
    /// 收藏夹名称（空字符串表示未收藏）
    #[serde(default)]
    pub collection: String,
    /// 手动分类名称（空字符串表示未分类）
    #[serde(default)]
    pub category: String,
    /// 重新分段（正文段落重排）
    #[serde(default)]
    pub re_segment: bool,
    /// 模拟追读：按起始日期与每日章数推算追更进度
    #[serde(default)]
    pub read_simulating: bool,
    #[serde(default)]
    pub sim_start_date: String,
    #[serde(default)]
    pub sim_start_chapter: Option<usize>,
    #[serde(default = "default_sim_daily")]
    pub sim_daily_chapters: u32,
}

fn default_sim_daily() -> u32 { 2 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ReadingProgress {
    #[serde(default)]
    pub chapter: usize,
    #[serde(default)]
    pub char_offset: usize,
}

pub use legado_ipc::local_book::Chapter;

impl From<legado_ipc::local_book::ImportedBook> for Book {
    fn from(b: legado_ipc::local_book::ImportedBook) -> Self {
        Book {
            id: b.id,
            title: b.title,
            author: b.author,
            format: b.format,
            source_path: b.source_path,
            chapter_count: b.chapter_count,
            added_at: b.added_at,
            last_read: b.last_read,
            progress: ReadingProgress::default(),
            bookmarks: Vec::new(),
            is_online: false,
            book_url: String::new(),
            toc_url: String::new(),
            source_url: String::new(),
            intro: String::new(),
            cover_url: b.cover_url,
            latest_chapter: String::new(),
            favorite: false,
            collection: String::new(),
            category: String::new(),
            re_segment: false,
            read_simulating: false,
            sim_start_date: String::new(),
            sim_start_chapter: None,
            sim_daily_chapters: 2,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReadConfig {
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_line_height")]
    pub line_height: f32,
    #[serde(default = "default_margin_h")]
    pub margin_h: u32,
    #[serde(default = "default_margin_v")]
    pub margin_v: u32,
    #[serde(default = "default_font_path")]
    pub font_path: String,
    #[serde(default)]
    pub partial_refresh: bool,
    /// 0=Kindle清晰(GC16局部) 1=均衡(GL16) 2=极速(DU) 3=每次全刷
    #[serde(default)]
    pub refresh_mode: u8,
    /// 0=黑体 1=粗黑 2=宋体 3=粗宋
    #[serde(default)]
    pub font_family: u8,
    #[serde(default = "default_indent")]
    pub indent: bool,
    /// 首行缩进全角字符数（1..=4）；indent=false 时关闭，兼容旧配置
    #[serde(default = "default_indent_chars")]
    pub indent_chars: u8,
    /// 段间距（单位 em，0 为不额外增加）
    #[serde(default = "default_paragraph_spacing")]
    pub paragraph_spacing: f32,
    /// 字间距（单位 em，可负）
    #[serde(default)]
    pub letter_spacing: f32,
    /// 字重偏移（千分比 0..=300，即 +0%..+30%，用于仿粗体加粗）
    #[serde(default)]
    pub text_weight: i32,
    /// 正文行两端对齐（false 为居左）
    #[serde(default = "default_text_justify")]
    pub text_justify: bool,
    /// 段首标点悬挂
    #[serde(default = "default_text_justify")]
    pub hanging_punctuation: bool,
    /// 标点挤压：0 不挤压 1 仅行尾 2 相邻标点 3 相邻+行尾 4 全部全角
    #[serde(default = "default_punct_compress")]
    pub punct_compress: u8,
    /// 简繁转换：繁转简
    #[serde(default)]
    pub chinese_convert: bool,
    /// 页眉文字字号（px），默认对应正文顶部导航栏章名 34px
    #[serde(default = "default_header_font_size")]
    pub header_font_size: u32,
    /// 页脚文字字号（px）
    #[serde(default = "default_footer_font_size")]
    pub footer_font_size: u32,
    /// 阅读页常显页眉（章名 + 时间/电量/蓝牙/WiFi 状态）
    #[serde(default = "default_show_header")]
    pub show_header: bool,
    /// 阅读页常显页脚（页码/本章进度/全书进度）
    #[serde(default = "default_show_footer")]
    pub show_footer: bool,
    #[serde(default)]
    pub dark_mode: bool,
    /// 翻页动画（原生硬件 swipe / i.MX 软件擦除渐显）；关闭后翻页不做过渡动画
    #[serde(default = "default_true")]
    pub page_anim: bool,
    /// 自动翻页开关（对齐开源阅读：按间隔自动翻到下一页）
    #[serde(default)]
    pub auto_page_turn: bool,
    /// 自动翻页间隔（秒）
    #[serde(default = "default_auto_page_interval")]
    pub auto_page_interval: u32,
    /// 蓝牙翻页器支持（监听蓝牙 HID 键盘/遥控设备；不影响内置实体翻页键）
    #[serde(default = "default_true")]
    pub bt_page_turner: bool,
    /// 配置迁移标记：旧版默认开启的误差扩散抖动已禁用（避免污染白底）
    #[serde(default)]
    pub dither_v2: bool,
    /// 屏幕前置灯亮度档位（0..flMaxIntensity，真机 KPW6 为 0..24）
    #[serde(default)]
    pub brightness: i32,
    /// 暖光档位（0 最冷，越大越暖，真机 KPW6 为 0..24）
    #[serde(default)]
    pub amber: i32,
    /// 内置 Web 传书/管理服务（对齐 legado-eink web 功能，MCP 不启用）
    #[serde(default = "default_web_enabled")]
    pub web_enabled: bool,
    #[serde(default = "default_web_port")]
    pub web_port: u16,
    /// 可选 Web 访问密码；为空时不鉴权
    #[serde(default)]
    pub web_password: String,
    /// 书架样式：0 网格封面，1 列表
    #[serde(default)]
    pub shelf_style: u8,
    /// 离线缓存请求间隔（毫秒，0 表示不限速；默认 1500，对齐 legado-eink）
    #[serde(default = "default_cache_interval_ms")]
    pub cache_interval_ms: u64,
    /// 书库手动分类 / 收藏夹名称列表
    #[serde(default)]
    pub lib_categories: Vec<String>,
    #[serde(default)]
    pub lib_collections: Vec<String>,
    /// 备份：只保留最新一份（backup.zip），关闭则按日期时间生成新文件
    #[serde(default = "default_true")]
    pub backup_only_latest: bool,
    /// 恢复时忽略阅读配置（字号/行距/边距/字体/排版等）
    #[serde(default)]
    pub restore_ignore_read: bool,
    /// 恢复时忽略书架布局（书架样式/分类/收藏夹）
    #[serde(default)]
    pub restore_ignore_shelf: bool,
    /// 恢复时忽略显示设置（夜间模式/刷新模式/亮度/暖光）
    #[serde(default)]
    pub restore_ignore_display: bool,
    /// 备份到 WebDAV 开关（对齐 legado-eink AppWebDav）
    #[serde(default)]
    pub webdav_backup_enabled: bool,
    #[serde(default = "default_webdav_url")]
    pub webdav_url: String,
    #[serde(default)]
    pub webdav_account: String,
    #[serde(default)]
    pub webdav_password: String,
    #[serde(default = "default_webdav_dir")]
    pub webdav_dir: String,
    #[serde(default)]
    pub webdav_device_name: String,
    /// WebDAV 备份保留份数：0 = 不清理，N = 只保留最近 N 份 backup*.zip
    #[serde(default)]
    pub webdav_keep_count: i32,
    /// 发现页最近一次选择的书源 URL（重启后恢复）
    #[serde(default)]
    pub discover_source_url: String,
    /// 网络代理模式：0 跟随系统 1 手动代理 2 直连
    #[serde(default)]
    pub network_proxy_mode: u8,
    /// 手动代理地址（如 http://127.0.0.1:7890）
    #[serde(default)]
    pub network_proxy: String,
    /// 默认 User-Agent；为空使用内置 Chrome UA
    #[serde(default)]
    pub network_user_agent: String,
    /// 书源校验超时（秒）
    #[serde(default = "default_source_check_timeout")]
    pub source_check_timeout_secs: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplaceRule {
    pub name: String,
    #[serde(rename = "group")]
    pub group: String,
    pub pattern: String,
    pub replacement: String,
    #[serde(rename = "isRegex")]
    pub is_regex: bool,
    #[serde(rename = "isEnabled")]
    pub is_enabled: bool,
    pub order: i32,
}

/// 原版 Legado 字典规则（字段与原版 dictRules.json 兼容）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DictRule {
    pub name: String,
    pub url_rule: String,
    pub show_rule: String,
    pub enabled: bool,
    pub sort_number: i32,
}

impl Default for DictRule {
    fn default() -> Self {
        Self { name: String::new(), url_rule: String::new(), show_rule: String::new(), enabled: true, sort_number: 0 }
    }
}

/// 原版 Legado TXT 目录规则（字段与原版 txtTocRule.json 兼容）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TxtTocRule {
    pub id: i64,
    pub name: String,
    pub rule: String,
    pub example: String,
    pub serial_number: i32,
    pub enable: bool,
}

impl Default for TxtTocRule {
    fn default() -> Self {
        Self { id: 0, name: String::new(), rule: String::new(), example: String::new(), serial_number: -1, enable: true }
    }
}

/// 首次使用时内置的 TXT 目录规则（与 Legado 常见章节格式对齐）。
pub fn default_txt_toc_rules() -> Vec<TxtTocRule> {
    vec![
        TxtTocRule { id: -1, name: "标准章节".to_string(), rule: "^第[0-9零〇一二两三四五六七八九十百千万]+[章节回卷].*$".to_string(), example: "第一章 开始".to_string(), serial_number: 0, enable: true },
        TxtTocRule { id: -2, name: "序章番外".to_string(), rule: "^(序章|楔子|引子|前言|终章|后记|尾声|番外)([\\s：:、.．·\\-—].*)?$".to_string(), example: "序章 起风了".to_string(), serial_number: 1, enable: true },
        TxtTocRule { id: -3, name: "数字分隔符标题".to_string(), rule: "^\\d{1,5}[:：,.， 、_—\\-].{1,30}$".to_string(), example: "1、这个就是标题".to_string(), serial_number: 2, enable: true },
        TxtTocRule { id: -4, name: "卷标题".to_string(), rule: "^卷[0-9零〇一二两三四五六七八九十百千万]+.*$".to_string(), example: "卷一 风起".to_string(), serial_number: 3, enable: true },
    ]
}

/// 原版 Legado 高亮规则（字段与原版 highlightRules.json / 导出 JSON 兼容）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HighlightRule {
    pub uuid: String,
    pub name: String,
    pub pattern: String,
    #[serde(rename = "isRegex")]
    pub is_regex: bool,
    pub scope: Option<String>,
    #[serde(rename = "isEnabled")]
    pub is_enabled: bool,
    /// HighlightStyle 的 JSON 字符串（与原版一致）
    pub style: String,
    #[serde(rename = "order", alias = "sortOrder")]
    pub order: i32,
    #[serde(rename = "timeoutMillisecond")]
    pub timeout_millisecond: i64,
    pub group: Option<String>,
    #[serde(rename = "applyToTitle")]
    pub apply_to_title: bool,
    #[serde(rename = "applyToBody")]
    pub apply_to_body: bool,
}

impl Default for HighlightRule {
    fn default() -> Self {
        Self {
            uuid: String::new(), name: String::new(), pattern: String::new(),
            is_regex: false, scope: None, is_enabled: true, style: String::new(),
            order: 0, timeout_millisecond: 3000, group: None,
            apply_to_title: false, apply_to_body: true,
        }
    }
}

impl HighlightRule {
    pub fn display_name(&self) -> String {
        if self.name.trim().is_empty() { self.pattern.clone() } else { self.name.clone() }
    }
}

/// 原版 HighlightStyle（ARGB 颜色在墨水屏上会按灰度/浅灰底处理）。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HighlightStyle {
    pub fill: i64,
    #[serde(rename = "fillShape")]
    pub fill_shape: Option<String>,
    #[serde(rename = "textColor")]
    pub text_color: i64,
    pub bold: bool,
    pub italic: bool,
    pub underline: Option<HighlightUnderline>,
    pub strike: Option<HighlightDeco>,
    #[serde(rename = "box")]
    pub box_deco: Option<HighlightDeco>,
    pub emphasis: Option<HighlightDeco>,
    #[serde(rename = "fontPath")]
    pub font_path: String,
    #[serde(rename = "fontSize")]
    pub font_size: Option<f32>,
    #[serde(rename = "letterSpacing")]
    pub letter_spacing: Option<f32>,
    #[serde(rename = "pillPaddingScale")]
    pub pill_padding_scale: Option<f32>,
    #[serde(rename = "horizontalPadding")]
    pub horizontal_padding: Option<f32>,
    #[serde(rename = "reserveTextSpace")]
    pub reserve_text_space: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HighlightUnderline {
    pub kind: Option<String>,
    pub color: i64,
    pub width: f32,
    pub distance: f32,
}

impl Default for HighlightUnderline {
    fn default() -> Self {
        Self { kind: Some("SOLID".to_string()), color: 0, width: 1.0, distance: 4.0 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HighlightDeco {
    pub color: i64,
}

/// 一段正文上的高亮样式区间（字符下标，半开区间）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HlSpan {
    pub start: usize,
    pub end: usize,
    pub style: HighlightStyle,
}

/// 章节正文匹配出的高亮范围。
#[derive(Clone)]
pub struct HlRange {
    pub start: usize,
    pub end: usize,
    pub style: HighlightStyle,
    pub apply_to_title: bool,
    pub apply_to_body: bool,
}

impl ReadConfig {
    pub fn effective_indent_chars(&self) -> usize {
        if self.indent { self.indent_chars.clamp(1, 4) as usize } else { 0 }
    }
    pub fn header_size(&self) -> u32 { self.header_font_size.clamp(20, 40) }
    pub fn footer_size(&self) -> u32 { self.footer_font_size.clamp(16, 40) }
    pub fn punct_mode(&self) -> u8 { self.punct_compress.min(4) }
}

fn default_font_size() -> f32 { 44.0 }
fn default_line_height() -> f32 { 1.64 }
fn default_margin_h() -> u32 { 72 }
fn default_margin_v() -> u32 { 48 }
fn default_font_path() -> String { "/usr/java/lib/fonts/STHeitiMedium.ttf".to_string() }
fn default_indent() -> bool { true }
fn default_indent_chars() -> u8 { 2 }
fn default_paragraph_spacing() -> f32 { 0.2 }
fn default_text_justify() -> bool { true }
fn default_punct_compress() -> u8 { 3 }
fn default_header_font_size() -> u32 { 34 }
fn default_footer_font_size() -> u32 { 24 }
fn default_show_header() -> bool { true }
fn default_show_footer() -> bool { true }
fn default_web_enabled() -> bool { true }
fn default_source_check_timeout() -> u64 { 25 }
fn default_web_port() -> u16 { 1122 }
fn default_cache_interval_ms() -> u64 { 1500 }
fn default_auto_page_interval() -> u32 { 15 }
fn default_true() -> bool { true }
fn default_webdav_url() -> String { "https://dav.jianguoyun.com/dav/".to_string() }
fn default_webdav_dir() -> String { "legado".to_string() }

impl Default for ReadConfig {
    fn default() -> Self {
        Self {
            font_size: default_font_size(),
            line_height: default_line_height(),
            margin_h: default_margin_h(),
            margin_v: default_margin_v(),
            font_path: default_font_path(),
            partial_refresh: true,
            refresh_mode: 0,
            font_family: 0,
            indent: true,
            indent_chars: 2,
            paragraph_spacing: 0.2,
            letter_spacing: 0.0,
            text_weight: 0,
            text_justify: true,
            hanging_punctuation: true,
            punct_compress: 3,
            chinese_convert: false,
            header_font_size: 34,
            footer_font_size: 24,
            show_header: true,
            show_footer: true,
            dark_mode: false,
            page_anim: true,
            auto_page_turn: false,
            auto_page_interval: 15,
            bt_page_turner: true,
            dither_v2: true,
            brightness: 0,
            amber: 0,
            web_enabled: true,
            web_port: 1122,
            web_password: String::new(),
            shelf_style: 0,
            cache_interval_ms: 1500,
            lib_categories: Vec::new(),
            lib_collections: Vec::new(),
            backup_only_latest: true,
            restore_ignore_read: false,
            restore_ignore_shelf: false,
            restore_ignore_display: false,
            webdav_backup_enabled: false,
            webdav_url: default_webdav_url(),
            webdav_account: String::new(),
            webdav_password: String::new(),
            webdav_dir: default_webdav_dir(),
            webdav_device_name: String::new(),
            webdav_keep_count: 0,
            discover_source_url: String::new(),
            network_proxy_mode: 0,
            network_proxy: String::new(),
            network_user_agent: String::new(),
            source_check_timeout_secs: 25,
        }
    }
}
