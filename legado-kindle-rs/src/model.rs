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
    /// 分类名称（空字符串表示未分类）
    #[serde(default)]
    pub category: String,
    /// 分类来源：true=用户手动设置（目录同步不覆盖），false=跟随所在目录自动分类
    #[serde(default = "default_true")]
    pub category_manual: bool,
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
    /// 本地 TXT 文本编码：""=自动识别，其余为 "GBK" / "Big5" / "UTF-8"
    #[serde(default)]
    pub charset: String,
}

fn default_sim_daily() -> u32 { 2 }

/// 阅读会话记录（reading_history.json）：一次连续阅读的墙钟区间与新增字符数
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReadSession {
    #[serde(default)]
    pub start: i64,
    #[serde(default)]
    pub end: i64,
    #[serde(default)]
    pub book_id: String,
    #[serde(default)]
    pub book_title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub chapter: usize,
    #[serde(default)]
    pub chapter_title: String,
    #[serde(default)]
    pub chars: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ReadingProgress {
    #[serde(default)]
    pub chapter: usize,
    #[serde(default)]
    pub char_offset: usize,
    /// 全书阅读进度 0..=100：由分页器按「已完成章节 + 本章页码比例」计算后落盘。
    /// 0 表示旧数据尚未记录，此时调用方按章节数兜底估算。
    #[serde(default)]
    pub percent: u8,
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
            category_manual: false,
            re_segment: false,
            read_simulating: false,
            sim_start_date: String::new(),
            sim_start_chapter: None,
            sim_daily_chapters: 2,
            charset: String::new(),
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
    /// UI 字号档位：0 小 1 较小 2 标准 3 较大 4 大（与正文/PDF 缩放独立）
    #[serde(default = "default_ui_font_tier")]
    pub ui_font_tier: u8,
    /// 翻页动画（原生硬件 swipe / i.MX 软件擦除渐显）；关闭后翻页不做过渡动画，默认关闭
    #[serde(default)]
    pub page_anim: bool,
    /// 自动翻页开关（对齐开源阅读：按间隔自动翻到下一页）
    #[serde(default)]
    pub auto_page_turn: bool,
    /// 自动翻页间隔（秒）
    #[serde(default = "default_auto_page_interval")]
    pub auto_page_interval: u32,
    /// 自动翻页定时提醒（弹出“还再看吗？”）
    #[serde(default = "default_true")]
    pub auto_page_reminder: bool,
    /// 自动翻页提醒间隔（分钟）
    #[serde(default = "default_auto_page_reminder_minutes")]
    pub auto_page_reminder_minutes: u32,
    /// 提醒弹出后未操作自动停止的等待时间（秒）
    #[serde(default = "default_auto_page_reminder_timeout")]
    pub auto_page_reminder_timeout_secs: u32,
    /// 点击区域九宫格动作（左上/上中/右上/左中/正中/右中/左下/下中/右下）
    /// 取值对齐 legado-eink：-1 无操作 0 菜单 1 下一页 2 上一页 3 下一章 4 上一章
    /// 5 朗读上一段 6 朗读下一段 7 添加书签 8 编辑内容 9 替换开关 10 目录 11 全文搜索
    #[serde(default = "default_click_actions")]
    pub click_actions: [i8; 9],
    /// 替换净化总开关（点击区域「替换(启用/禁用)」可切换）
    #[serde(default = "default_true")]
    pub replace_enabled: bool,
    /// 配置迁移标记：旧版默认开启的误差扩散抖动已禁用（避免污染白底）
    #[serde(default)]
    pub dither_v2: bool,
    /// 配置迁移标记：翻页动画改为默认关闭（旧版默认开启，一次迁移关闭）
    #[serde(default)]
    pub page_anim_off_v1: bool,
    /// 配置迁移标记：内置 Web 服务改为默认关闭（旧版默认开启，一次迁移关闭）
    #[serde(default)]
    pub web_default_off_v1: bool,
    /// 配置迁移标记：远程书库改为默认关闭（旧配置一次关闭）
    #[serde(default)]
    pub remote_off_v1: bool,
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
    /// 反馈服务端地址（多 APP 综合反馈入口），设备端 /bug 提交经 worker 转发到此地址
    #[serde(default = "default_feedback_server_url")]
    pub feedback_server_url: String,
    /// 应用内更新清单地址；为空时使用内置默认地址（GitHub Release 最新更新清单）
    #[serde(default)]
    pub update_url: String,
    /// 应用内更新加速服务 id（direct / gh-proxy / fastgit / tvv / imciel），空或未知按 direct
    #[serde(default)]
    pub update_accel: String,
    /// 书架样式：0 网格封面，1 列表，2 微信读书，3 Kindle，4 Apple Books，5 掌阅，6 双列信息卡，7 纸书目录，8 可爱风
    #[serde(default)]
    pub shelf_style: u8,
    /// 可爱风每日书签收藏的名言下标
    #[serde(default)]
    pub cute_quote_favs: Vec<u16>,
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
    /// 阅读记录自动备份开关（笔记、划线、查词、书签）
    #[serde(default = "default_true")]
    pub auto_backup_records: bool,
    /// 阅读记录自动备份频率：0 每次退出 1 每天 2 每 3 天 3 每周
    #[serde(default = "default_auto_backup_freq")]
    pub auto_backup_freq: u8,
    /// 阅读记录自动备份保留份数：0 = 全部
    #[serde(default = "default_auto_backup_keep")]
    pub auto_backup_keep: u8,
    /// 阅读记录自动备份同时上传 WebDAV
    #[serde(default)]
    pub auto_backup_webdav: bool,
    /// 上次阅读记录自动备份时间戳（0 = 从未）
    #[serde(default)]
    pub records_last_backup: i64,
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
    /// 反代总开关；缺省（旧配置）时按旧 mode 字段推导
    #[serde(default)]
    pub network_reverse_proxy_enabled: Option<bool>,
    /// 反代首选线路：1 自建服务器 2 Cloudflare Worker（旧配置 0 表示关闭）
    #[serde(default)]
    pub network_reverse_proxy_mode: Option<u8>,
    /// 反代策略：0 固定（只用首选线路） 1 自动切换（两条线路容错）
    #[serde(default)]
    pub network_reverse_proxy_strategy: Option<u8>,
    /// 自建反代服务器地址（gh-proxy 风格前缀，如 http://<主机>:18080）
    #[serde(default)]
    pub network_reverse_proxy: String,
    /// 自建反代访问 Key
    #[serde(default)]
    pub network_reverse_proxy_key: String,
    /// Cloudflare Worker 反代地址（如 https://biqu-proxy.example.workers.dev）
    #[serde(default)]
    pub network_cf_proxy: String,
    /// Cloudflare Worker 访问 Key
    #[serde(default)]
    pub network_cf_proxy_key: String,
    /// 书源校验超时（秒）
    #[serde(default = "default_source_check_timeout")]
    pub source_check_timeout_secs: u64,
    /// 书源搜索并发线程数（1..=16，默认 16）
    #[serde(default = "default_search_threads")]
    pub search_threads: u8,
    /// 网络章节预下载范围：0 关闭，1/3/5 表示当前章前后 N 章（默认 3）
    #[serde(default = "default_prefetch_chapters")]
    pub prefetch_chapters: u8,
    /// 四边页边距（0 表示沿用旧版 margin_h/margin_v）
    #[serde(default)]
    pub margin_top: u32,
    #[serde(default)]
    pub margin_bottom: u32,
    #[serde(default)]
    pub margin_left: u32,
    #[serde(default)]
    pub margin_right: u32,
    /// 全局下划线：0 关 1 实线 2 虚线 3 点线 4 双线 5 波浪线 6 双虚线
    #[serde(default)]
    pub underline_mode: u8,
    #[serde(default = "default_underline_width")]
    pub underline_width: f32,
    #[serde(default = "default_underline_distance")]
    pub underline_distance: f32,
    #[serde(default = "default_true")]
    pub underline_body_enabled: bool,
    #[serde(default = "default_true")]
    pub underline_title_enabled: bool,
    /// 章节标题：位置 0 居左 1 居中 2 隐藏；字号 0 跟随正文
    #[serde(default)]
    pub title_mode: u8,
    #[serde(default)]
    pub title_size: u32,
    #[serde(default)]
    pub title_line_spacing: f32,
    #[serde(default)]
    pub title_top_spacing: u32,
    #[serde(default)]
    pub title_bottom_spacing: u32,
    /// 标题字重：-1 自动 / 0 正常 / 1 加粗
    #[serde(default = "default_title_weight")]
    pub title_weight: i8,
    #[serde(default)]
    pub title_font: String,
    #[serde(default = "default_true")]
    pub title_underline: bool,
    /// 页眉 / 页脚左中右内容（0 无 1 书名 2 章节名 3 时间 4 电量 5 电量% 6 页码 7 进度 8 页码/总数 9 时间+电量）
    #[serde(default = "default_tip_header_left")]
    pub tip_header_left: u8,
    #[serde(default)]
    pub tip_header_middle: u8,
    #[serde(default = "default_tip_header_right")]
    pub tip_header_right: u8,
    #[serde(default = "default_tip_footer_left")]
    pub tip_footer_left: u8,
    #[serde(default)]
    pub tip_footer_middle: u8,
    #[serde(default = "default_tip_footer_right")]
    pub tip_footer_right: u8,
    #[serde(default)]
    pub show_header_line: bool,
    #[serde(default = "default_true")]
    pub show_footer_line: bool,
    /// 压缩空行
    #[serde(default)]
    pub compress_empty_lines: bool,
    /// 去除相同标题：正文首行与章节标题相同则去掉（对齐开源阅读菜单项）
    #[serde(default)]
    pub same_title_removed: bool,
    /// 倒序内容：按段落反转正文（对齐开源阅读菜单项）
    #[serde(default)]
    pub reverse_content: bool,
    /// 本地 TXT 文本编码：""=自动识别，"UTF-8" / "GBK" / "Big5"
    #[serde(default)]
    pub txt_charset: String,
    /// 最近一次选择的笔记/划线样式：0 反白 1 下划线 2 波浪线
    #[serde(default)]
    pub note_style_last: u8,
    /// 文字加深：0 标准 1 加深 2 极黑
    #[serde(default)]
    pub text_darken: u8,
    /// 屏幕方向：0 竖屏 1 左横 2 右横
    #[serde(default)]
    pub screen_orientation: u8,
    /// 屏幕方向配置迁移标记（旧版多档枚举已收敛为 0/1/2）
    #[serde(default)]
    pub orientation_v2: bool,
    /// 横屏分页：0 单页 1 双页
    #[serde(default)]
    pub landscape_page_mode: u8,
    /// 排版模板（最多 6 个）
    #[serde(default)]
    pub layout_templates: Vec<LayoutTemplate>,
    /// 阅读风格：0 自定义，1..=6 对应内置六种风格（接管页眉页脚/题头/页边等专属渲染）
    #[serde(default)]
    pub reader_style: u8,
    /// legado-doc 重排 EPUB 输出：true 图文混排（绘制指令由阅读器直接绘制），false 整页位图
    #[serde(default = "default_true")]
    pub doc_reflow_vector: bool,
}

/// 全局下划线样式（墨水屏统一黑色）
#[derive(Clone, Copy)]
pub struct GlobalUnderline {
    pub mode: u8,
    pub width: f32,
    pub distance: f32,
}

/// 排版模板：保存一组常用排版参数，点按即可切换
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutTemplate {
    pub font_size: f32,
    pub line_height: f32,
    pub paragraph_spacing: f32,
    pub text_weight: i32,
    pub letter_spacing: f32,
    pub margin_top: u32,
    pub margin_bottom: u32,
    pub margin_left: u32,
    pub margin_right: u32,
    pub font_path: String,
    pub font_family: u8,
    pub indent: bool,
    pub indent_chars: u8,
    pub text_justify: bool,
    pub chinese_convert: bool,
    pub punct_compress: u8,
    pub hanging_punctuation: bool,
    pub underline_mode: u8,
    pub underline_width: f32,
    pub underline_distance: f32,
    pub underline_body_enabled: bool,
    pub underline_title_enabled: bool,
    pub title_mode: u8,
    pub title_size: u32,
    pub title_line_spacing: f32,
    pub title_top_spacing: u32,
    pub title_bottom_spacing: u32,
    pub title_weight: i8,
    pub title_font: String,
    pub title_underline: bool,
    pub compress_empty_lines: bool,
    pub text_darken: u8,
    /// 页眉页脚设置（旧模板无此字段，应用时保持当前页眉页脚不变）
    #[serde(default)]
    pub tips: Option<TemplateTips>,
}

/// 模板附带的页眉页脚设置
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TemplateTips {
    pub header_font_size: u32,
    pub footer_font_size: u32,
    pub show_header: bool,
    pub show_footer: bool,
    pub show_header_line: bool,
    pub show_footer_line: bool,
    pub tip_header_left: u8,
    pub tip_header_middle: u8,
    pub tip_header_right: u8,
    pub tip_footer_left: u8,
    pub tip_footer_middle: u8,
    pub tip_footer_right: u8,
}

impl ReadConfig {
    /// 当前页眉页脚设置快照（保存模板用）
    pub fn template_tips(&self) -> TemplateTips {
        TemplateTips {
            header_font_size: self.header_size(),
            footer_font_size: self.footer_size(),
            show_header: self.show_header,
            show_footer: self.show_footer,
            show_header_line: self.show_header_line,
            show_footer_line: self.show_footer_line,
            tip_header_left: self.tip_header_left,
            tip_header_middle: self.tip_header_middle,
            tip_header_right: self.tip_header_right,
            tip_footer_left: self.tip_footer_left,
            tip_footer_middle: self.tip_footer_middle,
            tip_footer_right: self.tip_footer_right,
        }
    }

    /// 应用模板附带的页眉页脚设置
    pub fn apply_template_tips(&mut self, t: &TemplateTips) {
        self.header_font_size = t.header_font_size.clamp(20, 40);
        self.footer_font_size = t.footer_font_size.clamp(16, 40);
        self.show_header = t.show_header;
        self.show_footer = t.show_footer;
        self.show_header_line = t.show_header_line;
        self.show_footer_line = t.show_footer_line;
        self.tip_header_left = t.tip_header_left;
        self.tip_header_middle = t.tip_header_middle;
        self.tip_header_right = t.tip_header_right;
        self.tip_footer_left = t.tip_footer_left;
        self.tip_footer_middle = t.tip_footer_middle;
        self.tip_footer_right = t.tip_footer_right;
    }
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

/// 用户笔记/划线记录（保存在 notes.json）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BookNote {
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub char_offset: usize,
    pub len: usize,
    pub quote: String,
    /// 0 反白 1 下划线 2 波浪线
    pub style: u8,
    pub note: String,
    pub created_at: i64,
}

/// 查词记录（保存在 dict_history.json）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DictRecord {
    pub word: String,
    pub meaning: String,
    /// 词典来源名称（如「海词中文」）
    #[serde(default)]
    pub source: String,
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub chapter_title: String,
    /// 查词时选中的原文（用于详情/写想法/定位）
    #[serde(default)]
    pub quote: String,
    #[serde(default)]
    pub char_offset: usize,
    #[serde(default)]
    pub len: usize,
    pub created_at: i64,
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
    /// 本地词典文件路径（非空表示本地词典，否则为网络词典）
    #[serde(default)]
    pub local_path: String,
}

impl DictRule {
    pub fn is_local(&self) -> bool { !self.local_path.trim().is_empty() }
}

impl Default for DictRule {
    fn default() -> Self {
        Self { name: String::new(), url_rule: String::new(), show_rule: String::new(), enabled: true, sort_number: 0, local_path: String::new() }
    }
}

/// 内置字典规则：默认海词中文与海词英文网络词典
pub fn default_dict_rules() -> Vec<DictRule> {
    vec![
        DictRule {
            name: "海词中文".to_string(),
            url_rule: "https://hanyu.dict.cn/{{key}}".to_string(),
            show_rule: "id.cy@all".to_string(),
            enabled: true,
            sort_number: 0,
            local_path: String::new(),
        },
        DictRule {
            name: "海词英文".to_string(),
            url_rule: "https://apii.dict.cn/mini.php?q={{key}}".to_string(),
            show_rule: "tag.body@all".to_string(),
            enabled: true,
            sort_number: 1,
            local_path: String::new(),
        },
    ]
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
    /// 当前阅读风格（0 自定义，1..=6 内置风格）
    pub fn style(&self) -> u8 { self.reader_style.min(6) }
    pub fn effective_indent_chars(&self) -> usize {
        if self.indent { self.indent_chars.clamp(1, 4) as usize } else { 0 }
    }
    pub fn header_size(&self) -> u32 { self.header_font_size.clamp(20, 40) }
    pub fn footer_size(&self) -> u32 { self.footer_font_size.clamp(16, 40) }
    pub fn punct_mode(&self) -> u8 { self.punct_compress.min(4) }
    pub fn pad_top(&self) -> u32 { if self.margin_top > 0 { self.margin_top } else { self.margin_v } }
    pub fn pad_bottom(&self) -> u32 { if self.margin_bottom > 0 { self.margin_bottom } else { self.margin_v } }
    pub fn pad_left(&self) -> u32 { if self.margin_left > 0 { self.margin_left } else { self.margin_h } }
    pub fn pad_right(&self) -> u32 { if self.margin_right > 0 { self.margin_right } else { self.margin_h } }
    pub fn underline_mode(&self) -> u8 { self.underline_mode.min(6) }
    pub fn underline_width(&self) -> f32 { self.underline_width.clamp(0.5, 4.0) }
    pub fn underline_distance(&self) -> f32 { self.underline_distance.clamp(0.0, 12.0) }
    pub fn title_mode(&self) -> u8 { self.title_mode.min(2) }
    pub fn title_weight(&self) -> i8 { self.title_weight.clamp(-1, 1) }
    pub fn title_size_px(&self, body: u32) -> u32 { if self.title_size > 0 { self.title_size.clamp(20, 72) } else { body } }
    pub fn body_underline(&self) -> Option<GlobalUnderline> {
        if self.underline_mode() == 0 || !self.underline_body_enabled { return None; }
        Some(GlobalUnderline { mode: self.underline_mode(), width: self.underline_width(), distance: self.underline_distance() })
    }
    pub fn title_underline_deco(&self) -> Option<GlobalUnderline> {
        if self.underline_mode() == 0 || !self.title_underline || !self.underline_title_enabled { return None; }
        Some(GlobalUnderline { mode: self.underline_mode(), width: self.underline_width(), distance: self.underline_distance() })
    }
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
fn default_web_enabled() -> bool { false }
fn default_source_check_timeout() -> u64 { 25 }
fn default_search_threads() -> u8 { 16 }
fn default_prefetch_chapters() -> u8 { 3 }
fn default_underline_width() -> f32 { 1.5 }
fn default_underline_distance() -> f32 { 2.0 }
fn default_title_weight() -> i8 { -1 }
fn default_tip_header_left() -> u8 { 3 }
fn default_tip_header_right() -> u8 { 4 }
fn default_tip_footer_left() -> u8 { 2 }
fn default_tip_footer_right() -> u8 { 8 }
fn default_web_port() -> u16 { 1122 }
fn default_feedback_server_url() -> String { "http://40.233.123.183:28633".to_string() }
fn default_cache_interval_ms() -> u64 { 1500 }
fn default_auto_page_interval() -> u32 { 15 }
fn default_auto_page_reminder_minutes() -> u32 { 10 }
fn default_ui_font_tier() -> u8 { 2 }
fn default_auto_page_reminder_timeout() -> u32 { 15 }

/// 点击区域默认映射（与 legado-eink 一致）
pub const CLICK_ACTIONS_DEFAULT: [i8; 9] = [2, 2, 1, 2, 0, 1, 2, 1, 1];
pub const CLICK_ACTION_MIN: i8 = -1;
pub const CLICK_ACTION_MAX: i8 = 11;

fn default_click_actions() -> [i8; 9] { CLICK_ACTIONS_DEFAULT }
fn default_true() -> bool { true }

impl ReadConfig {
    /// 与默认映射不同的格子数量
    pub fn click_customized_count(&self) -> usize {
        self.click_actions.iter().zip(CLICK_ACTIONS_DEFAULT.iter()).filter(|(a, b)| a != b).count()
    }

    /// 当前配置中「菜单」格子的数量
    pub fn click_menu_count(&self) -> usize {
        self.click_actions.iter().filter(|&&a| a == 0).count()
    }

    /// 修正非法动作值并保证至少保留一个「菜单」；返回是否发生修改
    pub fn sanitize_click_actions(&mut self) -> bool {
        let mut changed = false;
        for i in 0..9 {
            if !(CLICK_ACTION_MIN..=CLICK_ACTION_MAX).contains(&self.click_actions[i]) {
                self.click_actions[i] = CLICK_ACTIONS_DEFAULT[i];
                changed = true;
            }
        }
        if self.click_menu_count() == 0 {
            self.click_actions[4] = 0;
            changed = true;
        }
        changed
    }
}
fn default_auto_backup_freq() -> u8 { 1 }
fn default_auto_backup_keep() -> u8 { 5 }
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
            page_anim: false,
            auto_page_turn: false,
            auto_page_interval: 15,
            auto_page_reminder: true,
            auto_page_reminder_minutes: 10,
            auto_page_reminder_timeout_secs: 15,
            ui_font_tier: 2,
            click_actions: default_click_actions(),
            replace_enabled: true,
            dither_v2: true,
            page_anim_off_v1: true,
            web_default_off_v1: true,
            remote_off_v1: true,
            brightness: 0,
            amber: 0,
            web_enabled: false,
            web_port: 1122,
            web_password: String::new(),
            feedback_server_url: default_feedback_server_url(),
            update_url: String::new(),
            update_accel: "direct".to_string(),
            shelf_style: 0,
            cute_quote_favs: Vec::new(),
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
            auto_backup_records: true,
            auto_backup_freq: 1,
            auto_backup_keep: 5,
            auto_backup_webdav: false,
            records_last_backup: 0,
            discover_source_url: String::new(),
            network_proxy_mode: 0,
            network_proxy: String::new(),
            network_user_agent: String::new(),
            network_reverse_proxy_enabled: Some(false),
            network_reverse_proxy_mode: Some(1),
            network_reverse_proxy_strategy: Some(0),
            network_reverse_proxy: String::new(),
            network_reverse_proxy_key: String::new(),
            network_cf_proxy: String::new(),
            network_cf_proxy_key: String::new(),
            source_check_timeout_secs: 25,
            search_threads: 16,
            prefetch_chapters: 3,
            margin_top: 0,
            margin_bottom: 0,
            margin_left: 0,
            margin_right: 0,
            underline_mode: 0,
            underline_width: 1.5,
            underline_distance: 2.0,
            underline_body_enabled: true,
            underline_title_enabled: true,
            title_mode: 0,
            title_size: 0,
            title_line_spacing: 0.0,
            title_top_spacing: 0,
            title_bottom_spacing: 0,
            title_weight: -1,
            title_font: String::new(),
            title_underline: true,
            tip_header_left: 3,
            tip_header_middle: 0,
            tip_header_right: 4,
            tip_footer_left: 2,
            tip_footer_middle: 0,
            tip_footer_right: 8,
            show_header_line: false,
            show_footer_line: true,
            compress_empty_lines: false,
            same_title_removed: false,
            reverse_content: false,
            txt_charset: String::new(),
            note_style_last: 0,
            text_darken: 0,
            screen_orientation: 0,
            orientation_v2: false,
            landscape_page_mode: 0,
            layout_templates: Vec::new(),
            reader_style: 0,
            doc_reflow_vector: true,
        }
    }
}

/// PDF 单书排版设置（按书籍保存在 cache/books/<id>/pdf_config.json）
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PdfSettings {
    /// 适配方式：0 适合屏幕 1 适合宽度 2 原始尺寸
    pub fit_mode: u8,
    /// 页面旋转：0 / 90 / 180 / 270
    pub rotation: u16,
    /// 横屏双页并排
    pub landscape_spread: bool,
    /// 翻页方向：false 左翻下一页，true 右翻下一页
    pub turn_reverse: bool,
    /// 翻页刷新：true 每次全刷
    pub full_refresh: bool,
    /// 自动裁白边
    pub crop_enabled: bool,
    /// 裁切检测强度：0 灵敏 1 标准 2 保守
    pub crop_strength: u8,
    /// 裁切保留安全边距（像素）
    pub crop_margin: u8,
    /// 对比度 0.8..1.6
    pub contrast: f32,
    /// 纸面亮度 -20..20
    pub brightness: i32,
    /// 文字加深：0 关闭 1 标准 2 加强
    pub text_darken: u8,
    /// 夜间反色
    pub night_invert: bool,
    /// 去底灰
    pub bg_remove: bool,
    /// 边缘锐化
    pub edge_sharpen: bool,
    /// 二值化
    pub binarize: bool,
    /// 邻页预渲染开关
    pub prefetch_enabled: bool,
    /// 邻页预渲染范围：1 / 3 / 5 页
    pub prefetch_pages: u8,
    /// 翻页动效：0 无 1 轻扫 2 滑动
    pub page_anim: u8,
    /// 横屏方向：0 左横 1 右横
    pub landscape_dir: u8,
    /// 点击两侧翻页
    pub tap_sides: bool,
    /// 上下键翻页
    pub updown_turn: bool,
    /// 隐藏工具栏
    pub hide_toolbar: bool,
    /// PDF 文字重排：true 按文字章节流式重排（使用正文阅读设置），false 整页位图
    pub reflow: bool,
    /// 矢量文字层：提取文字块并矢量重绘，支持选区/查词；false 时整页位图渲染
    pub vector_text: bool,
}

impl Default for PdfSettings {
    fn default() -> Self {
        Self {
            fit_mode: 0,
            rotation: 0,
            landscape_spread: false,
            turn_reverse: false,
            full_refresh: false,
            crop_enabled: true,
            crop_strength: 1,
            crop_margin: 4,
            contrast: 1.0,
            brightness: 0,
            text_darken: 0,
            night_invert: false,
            bg_remove: false,
            edge_sharpen: false,
            binarize: false,
            prefetch_enabled: true,
            prefetch_pages: 3,
            page_anim: 0,
            landscape_dir: 0,
            tap_sides: true,
            updown_turn: false,
            hide_toolbar: false,
            reflow: false,
            vector_text: true,
        }
    }
}

impl PdfSettings {
    /// 裁切白边阈值：灵敏 / 标准 / 保守
    pub fn crop_threshold(&self) -> u8 {
        match self.crop_strength {
            0 => 232,
            2 => 252,
            _ => 245,
        }
    }
}

/// PDF 排版主题（保存整套排版设置，一键切换）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PdfTheme {
    pub name: String,
    pub settings: PdfSettings,
}

/// PDF 单书配置落盘结构：当前设置 + 已保存主题
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PdfBookConfig {
    #[serde(flatten)]
    pub settings: PdfSettings,
    pub themes: Vec<PdfTheme>,
}
