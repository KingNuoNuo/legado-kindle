use super::*;
use crate::web::{RemoteInputRequest, RemoteInputSnapshot};

impl App {
    /// 当前设备输入框快照（键盘弹层或整章编辑器；都没有打开时 active=false）
    pub fn remote_input_snapshot(&self) -> RemoteInputSnapshot {
        if self.screen == Screen::ReaderEdit {
            return RemoteInputSnapshot {
                active: true,
                target: "reader_edit".to_string(),
                title: "编辑内容".to_string(),
                hint: "整章正文编辑；在线修改后需在设备上点「保存」才会写回".to_string(),
                text: self.reader_edit_ime.display(),
                multiline: true,
                digits_only: false,
            };
        }
        if !self.keyboard.open {
            return RemoteInputSnapshot::default();
        }
        let t = self.keyboard_target;
        let (id, title, hint, multiline, digits_only) = self.remote_input_meta(t);
        let text = match t {
            KeyboardTarget::CacheStart | KeyboardTarget::CacheEnd => self.cache_ime.display(),
            KeyboardTarget::WebDav => self.webdav_ime.display(),
            KeyboardTarget::ReaderEdit => self.reader_edit_ime.display(),
            _ => self.ime.display(),
        };
        RemoteInputSnapshot {
            active: true,
            target: id.to_string(),
            title,
            hint,
            text,
            multiline,
            digits_only,
        }
    }

    /// 主循环每轮调用：Web 服务开启时发布当前输入框快照，供「在线输入」跟随。
    pub fn sync_remote_input_snapshot(&self) {
        if self.web.is_none() { return; }
        crate::web::publish_remote_input(self.remote_input_snapshot());
    }

    /// 输入框标识 / 标题 / 提示 / 是否多行 / 是否只允许数字
    fn remote_input_meta(&self, t: KeyboardTarget) -> (&'static str, String, String, bool, bool) {
        let s = |x: &str| x.to_string();
        match t {
            KeyboardTarget::Search => ("search", s("搜索输入"), s("输入书名或作者"), false, false),
            KeyboardTarget::ReaderSearch => ("reader_search", s("搜索内容"), s("输入关键词搜索本书内容"), false, false),
            KeyboardTarget::CacheStart => ("cache_start", s("起始章节"), s("输入数字章节号"), false, true),
            KeyboardTarget::CacheEnd => ("cache_end", s("结束章节"), s("输入数字章节号"), false, true),
            KeyboardTarget::ShelfSearch => ("shelf_search", s("搜索书库"), s("搜索书名 / 作者 / 文件名"), false, false),
            KeyboardTarget::ShelfNewCat => {
                let title = if self.shelf_new_kind == 5 { "重命名分类" } else { "新建分类" };
                ("shelf_new_cat", s(title), s("输入分类名称后点确定"), false, false)
            }
            KeyboardTarget::WebDav => {
                let title = match self.webdav_field {
                    0 => "WebDAV 地址",
                    1 => "账号",
                    2 => "密码",
                    3 => "目录",
                    4 => "设备名",
                    _ => "输入",
                };
                ("webdav", s(title), s("URL、账号、密码或目录"), false, false)
            }
            KeyboardTarget::SourceSearch => ("source_search", s("搜索书源"), s("搜索书源名称 / 网址 / 分组"), false, false),
            KeyboardTarget::SourceField => {
                let title = if self.src_edit_path.is_empty() {
                    "编辑字段".to_string()
                } else {
                    format!("编辑 {}", truncate(&self.src_edit_path, 18))
                };
                ("source_field", title, s("书籍源字段内容"), false, false)
            }
            KeyboardTarget::SourceGroup => {
                let title = match self.src_group_ctx {
                    1 => "重命名分组",
                    2 => "加入分组",
                    3 => "移出分组",
                    _ => "新增分组",
                };
                ("source_group", s(title), s("输入分组名称（多个用逗号分隔）"), false, false)
            }
            KeyboardTarget::SourceUrl => ("source_url", s("在线导入地址"), s("http:// 或 https:// 开头的书源 JSON 地址"), false, false),
            KeyboardTarget::SourceDebug => ("source_debug", s("调试关键词"), s("输入搜索关键词"), false, false),
            KeyboardTarget::SourceCookie => ("source_cookie", s("登录 Cookie"), s("粘贴登录后的 Cookie 字符串"), true, false),
            KeyboardTarget::SourceCheckKey => ("source_check_key", s("校验关键词"), s("用于搜索校验的关键词"), false, false),
            KeyboardTarget::NetworkInput => {
                let (title, hint) = match self.net_input_field {
                    0 => ("代理地址", "如 http://127.0.0.1:7890；留空清除"),
                    1 => ("默认 User-Agent", "留空恢复内置默认 UA"),
                    _ => ("Web 访问密码", "留空清除密码并关闭 Web 认证"),
                };
                ("network_input", s(title), s(hint), false, false)
            }
            KeyboardTarget::ProxyInput => {
                let (title, hint) = match self.px_input_field {
                    0 => ("自建服务器地址", "如 http://proxy.example.com:18080；留空清除"),
                    1 => ("自建服务器 Key", "与服务端访问 Key 一致；留空清除"),
                    2 => ("Cloudflare Worker 地址", "如 https://biqu-proxy.example.workers.dev；留空清除"),
                    _ => ("Cloudflare Worker Key", "与 Worker 环境变量 AUTH_KEY 一致；留空清除"),
                };
                ("proxy_input", s(title), s(hint), false, false)
            }
            KeyboardTarget::FileRename => ("file_rename", s("重命名"), s("支持中英文；不能包含 / \\ : * ? \" < > |"), false, false),
            KeyboardTarget::FileNewFolder => ("file_new_folder", s("新建文件夹"), s("支持中英文；不能包含 / \\ : * ? \" < > |"), false, false),
            KeyboardTarget::NoteText => ("note_text", s("写想法"), s("输入想法正文"), true, false),
            KeyboardTarget::RuleField => ("rule_field", self.rule_field_title(), s("规则字段内容"), false, false),
            KeyboardTarget::FnReaderBase => ("fnreader_base", s("服务器地址"), s("FnReader 地址"), false, false),
            KeyboardTarget::FnReaderToken => ("fnreader_token", s("访问令牌"), s("见设置→手机接入"), false, false),
            KeyboardTarget::OpdsUrl => ("opds_url", s("OPDS 地址"), s("OPDS 目录地址"), false, false),
            KeyboardTarget::OpdsUser => ("opds_user", s("用户名（可选）"), s("Basic 用户名，可留空"), false, false),
            KeyboardTarget::OpdsPass => ("opds_pass", s("密码（可选）"), s("Basic 密码，可留空"), false, false),
            KeyboardTarget::BookOrbitUrl => ("bookorbit_url", s("BookOrbit 地址"), s("https://books.example.com"), false, false),
            KeyboardTarget::BookOrbitApiKey => ("bookorbit_api_key", s("API Key"), s("API Key（bok_ 开头）"), false, false),
            KeyboardTarget::BookOrbitUser => ("bookorbit_user", s("KOReader 用户名"), s("KOReader 用户名"), false, false),
            KeyboardTarget::BookOrbitPass => ("bookorbit_pass", s("KOReader 密码"), s("KOReader 密码"), false, false),
            KeyboardTarget::BookTitle => ("book_title", s("修改书名"), s("输入新的书名"), false, false),
            KeyboardTarget::BookAuthor => ("book_author", s("修改作者"), s("输入新的作者"), false, false),
            KeyboardTarget::ReaderEdit => ("reader_edit", s("编辑内容"), s("整章正文编辑"), true, false),
            KeyboardTarget::RecordsSearch => ("records_search", s("搜索记录"), s("搜索书名 / 引文 / 想法 / 词条"), false, false),
            KeyboardTarget::DictWord => ("dict_word", s("修改查词"), s("输入要查询的词（最多 8 字）"), false, false),
        }
    }

    /// 主循环收到 Web 唤醒后调用：把网页提交的文本写回当前设备输入框。
    /// 返回 true 表示已写入（需要立即重绘，包括阅读页上的键盘/编辑器）。
    pub fn process_remote_input_pending(&mut self) -> bool {
        let Some(req) = crate::web::take_pending_remote_input() else { return false; };
        match self.apply_remote_input_text(&req) {
            Ok(()) => {
                crate::web::finish_remote_input(req.id, true, "已写入设备输入框");
                self.sync_remote_input_snapshot();
                self.flash = true;
                true
            }
            Err(msg) => {
                crate::web::finish_remote_input(req.id, false, &msg);
                false
            }
        }
    }

    fn apply_remote_input_text(&mut self, req: &RemoteInputRequest) -> Result<(), String> {
        let snap = self.remote_input_snapshot();
        if !snap.active {
            return Err("设备当前没有打开输入框，请先在设备上点开输入框".to_string());
        }
        if snap.target != req.target {
            return Err(format!("输入框已切换（当前：{}），请刷新后重试", snap.title));
        }
        let mut cleaned = req.text.replace("\r\n", "\n").replace('\r', "\n");
        if snap.digits_only {
            cleaned = cleaned.chars().filter(|c| c.is_ascii_digit()).take(9).collect();
        } else if !snap.multiline {
            cleaned = cleaned.replace('\n', " ");
        }
        if self.screen == Screen::ReaderEdit {
            self.reader_edit_ime.set_text(cleaned);
            self.reader_edit_rows.clear();
            self.reader_edit_scroll = 0;
            return Ok(());
        }
        match self.keyboard_target {
            KeyboardTarget::ReaderEdit => {
                self.reader_edit_ime.set_text(cleaned);
                self.reader_edit_rows.clear();
            }
            KeyboardTarget::CacheStart | KeyboardTarget::CacheEnd => self.cache_ime.set_text(cleaned),
            KeyboardTarget::WebDav => self.webdav_ime.set_text(cleaned),
            _ => self.ime.set_text(cleaned),
        }
        Ok(())
    }
}
