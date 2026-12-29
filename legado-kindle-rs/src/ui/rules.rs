use super::*;
use crate::model::HighlightStyle;

const RULE_KIND_NAMES: [&str; 4] = ["替换净化", "高亮规则", "字典规则", "TXT目录"];
const RULE_EDIT_TOP: i32 = 120;
const RULE_EDIT_STEP: i32 = 174;
const RULE_EDIT_H: i32 = 160;
const RULE_EDIT_ROWS: usize = 8;

/// 规则页顶部按钮布局：(label, action, x, width)
/// action: 0 新建规则, 1 导入规则文件, 2 导入本地词典, 3 全部启用, 4 全部停用
#[derive(Clone)]
pub(super) struct RuleTopBtn {
    pub label: &'static str,
    pub action: u8,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub(super) struct RulePageLayout {
    pub rx: i32,
    pub rw: i32,
    pub cat_top: i32,
    pub cat_h: i32,
    pub cat_step: i32,
    pub btns: Vec<RuleTopBtn>,
    pub title_cy: i32,
    pub list_top: i32,
    pub card_h: i32,
    pub card_step: i32,
    pub rows: usize,
}

pub(super) struct RuleCardBits {
    pub pill_x: i32,
    pub pill_y: i32,
    pub pill_w: i32,
    pub pill_h: i32,
    pub tag_x: i32,
    pub tag_y: i32,
    pub tag_w: i32,
    pub tag_h: i32,
}

impl App {
    /// 规则页整体几何：左侧分类卡、右侧顶部按钮（空间不够时自动换行）、标题与列表行
    pub(super) fn rule_page_layout(&mut self, tab: u8) -> RulePageLayout {
        let cat_top = 120i32;
        let lb_item = self.ui_line_box(FS_ITEM_TITLE);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let cat_h = (lb_item.height + 8 + lb_sec.height + 28).max(112);
        let cat_step = cat_h + 12;
        let rx = 324i32;
        let rw = sw() - 40 - rx;
        let specs: &[(&'static str, u8)] = if tab == 2 {
            &[("新建规则", 0), ("导入规则", 1), ("本地词典", 2), ("全部启用", 3), ("全部停用", 4)]
        } else {
            &[("新建规则", 0), ("导入规则文件", 1), ("全部启用", 3), ("全部停用", 4)]
        };
        let lb_ctrl = self.ui_line_box(FS_CONTROL);
        let btn_h = (lb_ctrl.height + 22).max(64);
        let btns_top = 116i32;
        let gap = 12i32;
        let avail = (sw() - 40 - rx).max(160);
        let pad = 40i32;
        let n = specs.len();
        // 用实际排版宽度（advance）而非墨迹宽度，保证按钮内文字不会被换行/省略
        let mut nat: Vec<i32> = specs.iter().map(|(l, _)| (self.ui_text_width(l, FS_CONTROL) as i32) + pad).collect();
        let nat_total: i32 = nat.iter().sum::<i32>() + gap * (n as i32 - 1);
        let mut btns: Vec<RuleTopBtn> = Vec::new();
        let mut rows_layout: Vec<Vec<usize>> = Vec::new();
        if nat_total <= avail {
            // 单行放得下：按各按钮文字所需宽度分配，富余宽度均分，避免长文案在等宽按钮内被省略
            let extra = (avail - nat_total) / (n as i32);
            let mut x = rx;
            for (si, (label, action)) in specs.iter().enumerate() {
                let w = nat.get(si).copied().unwrap_or(120) + extra;
                btns.push(RuleTopBtn { label, action: *action, x, y: btns_top, w, h: btn_h });
                x += w + gap;
            }
        } else {
            // 分两行（或按需更多行），每行均分可用宽度，避免按钮文字被挤压换行
            let mut idx = 0usize;
            while idx < n {
                let left = n - idx;
                let need_rows = ((nat[idx..].iter().sum::<i32>() + gap * (left as i32 - 1)) + avail - 1) / avail;
                let take = ((left as f32) / (need_rows.max(1) as f32)).ceil() as usize;
                let take = take.max(1).min(left);
                rows_layout.push((idx..idx + take).collect());
                idx += take;
            }
        }
        let rows_n = if btns.is_empty() {
            1i32
        } else {
            ((btns.iter().map(|b| b.y).max().unwrap_or(btns_top) - btns_top) / (btn_h + gap)) + 1
        };
        for (ri, row) in rows_layout.iter().enumerate() {
            let k = row.len() as i32;
            let w = ((avail - gap * (k - 1)) / k).max(80);
            let y = btns_top + ri as i32 * (btn_h + gap);
            for (ci, &si) in row.iter().enumerate() {
                let x = rx + ci as i32 * (w + gap);
                let mut natural = nat.get(si).copied().unwrap_or(w);
                natural = natural.min(w);
                let _ = natural;
                btns.push(RuleTopBtn { label: specs[si].0, action: specs[si].1, x, y, w, h: btn_h });
            }
        }
        nat.clear();
        let btn_bottom = btns_top + rows_n * btn_h + (rows_n - 1) * gap;
        let lb_title = self.ui_line_box(FS_TITLE);
        let title_cy = btn_bottom + 22 + lb_title.height / 2;
        let list_top = btn_bottom + 22 + lb_title.height + 22;
        let card_h = (lb_item.height + 8 + lb_sec.height + 32).max(138);
        let card_step = card_h + 12;
        let rows = (((1490 - list_top) / card_step).clamp(2, 7)) as usize;
        RulePageLayout { rx, rw, cat_top, cat_h, cat_step, btns, title_cy, list_top, card_h, card_step, rows }
    }

    /// 规则卡片右侧状态胶囊与类型标签的共用几何（渲染与点击热区保持一致）
    pub(super) fn rule_card_bits(&mut self, x: i32, y: i32, w: i32, h: i32, tag: Option<&str>) -> RuleCardBits {
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let lb_body = self.ui_line_box(FS_BODY);
        let pill_h = (lb_sec.height + 14).max(44);
        let pill_w = (self.ui_ink_width("已启用", FS_SECONDARY) + 36).max(108);
        let pill_x = x + w - 24 - pill_w;
        let pill_y = y + (h - pill_h) / 2;
        let mut tag_x = 0i32;
        let mut tag_w = 0i32;
        let tag_h = (lb_body.height + 16).max(44);
        let tag_y = y + (h - tag_h) / 2;
        if let Some(t) = tag {
            tag_w = (self.ui_ink_width(t, FS_BODY) + 28).max(80);
            tag_x = pill_x - 12 - tag_w;
        }
        RuleCardBits { pill_x, pill_y, pill_w, pill_h, tag_x, tag_y, tag_w, tag_h }
    }
}

pub(super) struct RuleFieldView {
    pub label: String,
    pub value: String,
    /// 0 文本可编辑 1 开关 2 只读
    pub kind: u8,
}

impl App {
    pub(super) fn rule_kind_name(kind: u8) -> &'static str {
        RULE_KIND_NAMES[(kind as usize).min(3)]
    }

    pub(super) fn rule_edit_fields(st: &RuleEditState) -> Vec<RuleFieldView> {
        let text = |label: &str, value: &str| RuleFieldView { label: label.to_string(), value: value.to_string(), kind: 0 };
        let toggle = |label: &str, on: bool| RuleFieldView { label: label.to_string(), value: if on { "开".to_string() } else { "关".to_string() }, kind: 1 };
        match &st.draft {
            RuleDraft::Replace(r) => vec![
                text("名称", &r.name),
                text("分组", &r.group),
                text("匹配内容", &r.pattern),
                text("替换为", &r.replacement),
                toggle("正则表达式", r.is_regex),
                toggle("启用", r.is_enabled),
            ],
            RuleDraft::Highlight(r) => vec![
                text("名称", &r.name),
                text("分组", r.group.as_deref().unwrap_or("")),
                text("匹配内容", &r.pattern),
                text("样式 JSON", &r.style),
                toggle("正则表达式", r.is_regex),
                toggle("标题生效", r.apply_to_title),
                toggle("正文生效", r.apply_to_body),
                toggle("启用", r.is_enabled),
            ],
            RuleDraft::Dict(r) => {
                let typ = if r.is_local() {
                    format!("本地词典 · {}", r.local_path)
                } else {
                    "网络词典".to_string()
                };
                vec![
                    text("名称", &r.name),
                    RuleFieldView { label: "类型".to_string(), value: typ, kind: 2 },
                    text("网址规则", &r.url_rule),
                    text("显示规则", &r.show_rule),
                    toggle("启用", r.enabled),
                ]
            }
            RuleDraft::TxtToc(r) => vec![
                text("名称", &r.name),
                text("规则", &r.rule),
                text("示例", &r.example),
                toggle("启用", r.enable),
            ],
        }
    }

    pub(super) fn open_rule_new(&mut self, kind: u8) {
        let kind = kind.min(3);
        let draft = match kind {
            0 => RuleDraft::Replace(ReplaceRule {
                name: "自定义净化".to_string(), group: String::new(), pattern: String::new(),
                replacement: String::new(), is_regex: false, is_enabled: true, order: 0,
            }),
            1 => {
                let mut r = HighlightRule::default();
                r.name = "自定义高亮".to_string();
                r.style = "{\"underline\":{\"kind\":\"SOLID\",\"color\":0,\"width\":1.0,\"distance\":4.0}}".to_string();
                r.apply_to_title = false;
                r.apply_to_body = true;
                r.timeout_millisecond = 1000;
                RuleDraft::Highlight(r)
            }
            2 => RuleDraft::Dict(DictRule {
                name: "自定义词典".to_string(), url_rule: String::new(), show_rule: String::new(),
                enabled: true, sort_number: 0, local_path: String::new(),
            }),
            _ => RuleDraft::TxtToc(TxtTocRule {
                id: 0, name: "自定义目录规则".to_string(), rule: String::new(), example: String::new(),
                serial_number: -1, enable: true,
            }),
        };
        self.rule_edit = Some(RuleEditState { kind, index: None, draft, back: Screen::Replace });
        self.rule_field_idx = 0;
        self.message.clear();
        self.keyboard.close();
        self.screen = Screen::RuleEdit;
        self.flash = true;
    }

    pub(super) fn open_rule_edit(&mut self, kind: u8, idx: usize) {
        let kind = kind.min(3);
        let draft = match kind {
            0 => match self.replace_rules.get(idx) { Some(r) => RuleDraft::Replace(r.clone()), None => return },
            1 => match self.highlight_rules.get(idx) { Some(r) => RuleDraft::Highlight(r.clone()), None => return },
            2 => match self.dict_rules.get(idx) { Some(r) => RuleDraft::Dict(r.clone()), None => return },
            _ => match self.txt_toc_rules.get(idx) { Some(r) => RuleDraft::TxtToc(r.clone()), None => return },
        };
        self.rule_edit = Some(RuleEditState { kind, index: Some(idx), draft, back: Screen::Replace });
        self.rule_field_idx = 0;
        self.message.clear();
        self.keyboard.close();
        self.screen = Screen::RuleEdit;
        self.flash = true;
    }

    /// 从阅读页选区工具栏「替换」进入：按当前选中文本新建或编辑替换规则，
    /// 保存或返回后回到阅读页并立即刷新分页。
    pub(super) fn open_replace_rule_from_selection(&mut self) {
        let Some(sel) = self.sel.clone() else { return };
        let pattern = sel.quote.trim().to_string();
        if pattern.is_empty() {
            self.message = "请先选择要替换的文本".to_string();
            self.flash = true;
            return;
        }
        let existing = self.replace_rules.iter().position(|r| r.pattern.trim() == pattern);
        let draft = match existing {
            Some(idx) => RuleDraft::Replace(self.replace_rules[idx].clone()),
            None => {
                let flat: String = pattern.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
                let name = truncate(flat.trim(), 10);
                RuleDraft::Replace(ReplaceRule {
                    name: if name.is_empty() { "自定义净化".to_string() } else { name },
                    group: String::new(),
                    pattern,
                    replacement: String::new(),
                    is_regex: false,
                    is_enabled: true,
                    order: 0,
                })
            }
        };
        self.rule_edit = Some(RuleEditState { kind: 0, index: existing, draft, back: Screen::Reader });
        self.rule_field_idx = 0;
        self.sel = None;
        self.note_editor = None;
        self.message.clear();
        self.keyboard.close();
        self.ime.clear();
        self.screen = Screen::RuleEdit;
        self.flash = true;
    }

    fn rule_field_ascii(&self) -> bool {
        let Some(st) = self.rule_edit.as_ref() else { return false };
        let idx = self.rule_field_idx;
        matches!((st.kind, idx), (1, 3) | (2, 2) | (2, 3))
    }

    pub(super) fn rule_field_title(&self) -> String {
        let Some(st) = self.rule_edit.as_ref() else { return "编辑字段".to_string() };
        let fields = Self::rule_edit_fields(st);
        fields.get(self.rule_field_idx).map(|f| f.label.clone()).unwrap_or_else(|| "编辑字段".to_string())
    }

    fn open_rule_field(&mut self, idx: usize) {
        let Some(st) = self.rule_edit.as_ref() else { return };
        let fields = Self::rule_edit_fields(st);
        let Some(fv) = fields.get(idx) else { return };
        if fv.kind != 0 { return; }
        let value = fv.value.clone();
        self.rule_field_idx = idx;
        self.ime.clear();
        self.ime.set_text(value);
        self.ime.ascii = self.rule_field_ascii();
        self.open_keyboard(KeyboardTarget::RuleField);
    }

    pub(super) fn submit_rule_field(&mut self) {
        if !self.ime.pinyin.is_empty() { self.message = "请先选择候选字".to_string(); self.flash = true; return; }
        let val = self.ime.keyword();
        let idx = self.rule_field_idx;
        if let Some(st) = self.rule_edit.as_mut() {
            match &mut st.draft {
                RuleDraft::Replace(r) => match idx {
                    0 => r.name = val,
                    1 => r.group = val,
                    2 => r.pattern = val,
                    3 => r.replacement = val,
                    _ => {}
                },
                RuleDraft::Highlight(r) => match idx {
                    0 => r.name = val,
                    1 => r.group = if val.trim().is_empty() { None } else { Some(val) },
                    2 => r.pattern = val,
                    3 => r.style = val,
                    _ => {}
                },
                RuleDraft::Dict(r) => match idx {
                    0 => r.name = val,
                    2 => r.url_rule = val,
                    3 => r.show_rule = val,
                    _ => {}
                },
                RuleDraft::TxtToc(r) => match idx {
                    0 => r.name = val,
                    1 => r.rule = val,
                    2 => r.example = val,
                    _ => {}
                },
            }
        }
        self.ime.clear();
        self.keyboard.close();
        self.message.clear();
        self.flash = true;
    }

    /// 规则启用状态/内容变化后，如果阅读器仍持有当前章节，立即按新规则重新分页，
    /// 返回阅读页时高亮/净化直接生效，无需退出书籍重新打开。
    pub(super) fn refresh_reader_after_rule_change(&mut self) {
        if self.reader.is_some() {
            self.layout_keep_offset(None);
        }
    }

    fn toggle_rule_field(&mut self, idx: usize) {
        let Some(st) = self.rule_edit.as_mut() else { return };
        match &mut st.draft {
            RuleDraft::Replace(r) => match idx { 4 => r.is_regex = !r.is_regex, 5 => r.is_enabled = !r.is_enabled, _ => {} },
            RuleDraft::Highlight(r) => match idx {
                4 => r.is_regex = !r.is_regex,
                5 => r.apply_to_title = !r.apply_to_title,
                6 => r.apply_to_body = !r.apply_to_body,
                7 => r.is_enabled = !r.is_enabled,
                _ => {}
            },
            RuleDraft::Dict(r) => if idx == 4 { r.enabled = !r.enabled; },
            RuleDraft::TxtToc(r) => if idx == 3 { r.enable = !r.enable; },
        }
        self.message.clear();
        self.flash = true;
    }

    pub(super) fn save_rule_edit(&mut self) -> bool {
        let Some(st) = self.rule_edit.clone() else { return false };
        let kind = st.kind.min(3);
        let back = st.back;
        let page_rows = self.rule_page_layout(kind).rows.max(1);
        let new_page: usize;
        let saved_name: String;
        match st.draft {
            RuleDraft::Replace(mut r) => {
                if r.pattern.trim().is_empty() { self.message = "请填写匹配内容".to_string(); self.flash = true; return false; }
                if r.name.trim().is_empty() { r.name = "未命名净化规则".to_string(); }
                let pos = match st.index {
                    Some(i) if i < self.replace_rules.len() => {
                        if r.order == 0 { r.order = self.replace_rules[i].order; }
                        self.replace_rules[i] = r.clone();
                        i
                    }
                    _ => {
                        if r.order == 0 { r.order = self.replace_rules.iter().map(|x| x.order).max().unwrap_or(0) + 1; }
                        self.replace_rules.push(r.clone());
                        self.replace_rules.len() - 1
                    }
                };
                self.store.save_replace_rules(&self.replace_rules);
                self.refresh_reader_after_rule_change();
                new_page = pos / page_rows;
                self.replace_page = new_page;
                saved_name = r.name;
            }
            RuleDraft::Highlight(mut r) => {
                if r.pattern.trim().is_empty() { self.message = "请填写匹配内容".to_string(); self.flash = true; return false; }
                if r.style.trim().is_empty() {
                    r.style = "{\"underline\":{\"kind\":\"SOLID\",\"color\":0,\"width\":1.0,\"distance\":4.0}}".to_string();
                }
                if serde_json::from_str::<HighlightStyle>(r.style.trim()).is_err() {
                    self.message = "样式 JSON 格式错误".to_string(); self.flash = true; return false;
                }
                if r.is_regex && regex::Regex::new(&r.pattern).is_err() {
                    self.message = "正则表达式无效".to_string(); self.flash = true; return false;
                }
                if r.name.trim().is_empty() { r.name = "未命名高亮规则".to_string(); }
                if r.uuid.trim().is_empty() { r.uuid = format!("custom_{}_{}", now_ts(), self.highlight_rules.len()); }
                if r.timeout_millisecond <= 0 { r.timeout_millisecond = 1000; }
                let pos = match st.index {
                    Some(i) if i < self.highlight_rules.len() => {
                        if r.order == 0 { r.order = self.highlight_rules[i].order; }
                        self.highlight_rules[i] = r.clone();
                        i
                    }
                    _ => {
                        if r.order == 0 { r.order = self.highlight_rules.iter().map(|x| x.order).max().unwrap_or(0) + 1; }
                        self.highlight_rules.push(r.clone());
                        self.highlight_rules.len() - 1
                    }
                };
                self.store.save_highlight_rules(&self.highlight_rules);
                self.refresh_reader_after_rule_change();
                new_page = pos / page_rows;
                self.highlight_page = new_page;
                saved_name = r.name;
            }
            RuleDraft::Dict(mut r) => {
                if r.name.trim().is_empty() { self.message = "请填写词典名称".to_string(); self.flash = true; return false; }
                if !r.is_local() && r.url_rule.trim().is_empty() {
                    self.message = "请填写网址规则，或用「本地词典」导入本地词典".to_string();
                    self.flash = true;
                    return false;
                }
                let pos = match st.index {
                    Some(i) if i < self.dict_rules.len() => {
                        self.dict_rules[i] = r.clone();
                        i
                    }
                    _ => {
                        if r.sort_number <= 0 {
                            r.sort_number = self.dict_rules.iter().map(|x| x.sort_number).max().unwrap_or(-1) + 1;
                        }
                        self.dict_rules.push(r.clone());
                        self.dict_rules.len() - 1
                    }
                };
                self.store.save_dict_rules(&self.dict_rules);
                new_page = pos / page_rows;
                self.dict_page = new_page;
                saved_name = r.name;
            }
            RuleDraft::TxtToc(mut r) => {
                if r.name.trim().is_empty() || r.rule.trim().is_empty() {
                    self.message = "请填写名称与目录规则".to_string(); self.flash = true; return false;
                }
                if r.id == 0 {
                    let mut id = -100i64;
                    while self.txt_toc_rules.iter().any(|x| x.id == id) { id -= 1; }
                    r.id = id;
                }
                let pos = match st.index {
                    Some(i) if i < self.txt_toc_rules.len() => {
                        self.txt_toc_rules[i] = r.clone();
                        i
                    }
                    _ => {
                        if r.serial_number < 0 {
                            r.serial_number = self.txt_toc_rules.iter().map(|x| x.serial_number).max().unwrap_or(-1) + 1;
                        }
                        self.txt_toc_rules.push(r.clone());
                        self.txt_toc_rules.len() - 1
                    }
                };
                self.store.save_txt_toc_rules(&self.txt_toc_rules);
                new_page = pos / page_rows;
                self.txt_toc_page = new_page;
                saved_name = r.name;
            }
        }
        let _ = new_page;
        self.rule_edit = None;
        self.keyboard.close();
        self.ime.clear();
        if back == Screen::Replace { self.replace_tab = kind; }
        self.screen = back;
        self.message = format!("已保存{} {}", Self::rule_kind_name(kind), truncate(&saved_name, 16));
        self.flash = true;
        true
    }

    pub(super) fn render_rule_edit(&mut self, canvas: &mut Canvas) {
        let Some(st) = self.rule_edit.clone() else { self.screen = Screen::Replace; return; };
        let title = format!("{} · {}", if st.index.is_some() { "编辑" } else { "新建" }, Self::rule_kind_name(st.kind));
        self.render_header(canvas, &title, "");
        let save_w = (self.ui_ink_width("保存", FS_CONTROL) + 56).max(160);
        let save_h = 64i32;
        let save_x = sw() - 56 - save_w;
        self.draw_button(canvas, save_x, (HEADER_H - save_h) / 2, save_w, save_h, "保存", FS_CONTROL, true);
        let fields = Self::rule_edit_fields(&st);
        let lb_sec = self.ui_line_box(FS_SECONDARY);
        let lb_body = self.ui_line_box(FS_BODY);
        let stack_gap = 8i32;
        let stack_h = lb_sec.height + stack_gap + lb_body.height;
        for (i, f) in fields.iter().enumerate().take(RULE_EDIT_ROWS) {
            let y = RULE_EDIT_TOP + i as i32 * RULE_EDIT_STEP;
            draw_ui_card(canvas, 56, y, sw() - 112, RULE_EDIT_H, G_BORDER, 2.0);
            let top = y + ((RULE_EDIT_H - stack_h) / 2).max(8);
            let label_cy = top + lb_sec.height / 2;
            let value_cy = top + lb_sec.height + stack_gap + lb_body.height / 2;
            let lfit = self.ui_fit_text(&f.label, FS_SECONDARY, sw() - 112 - 48);
            self.ui_draw_text_ink(canvas, 80, label_cy, &lfit, FS_SECONDARY, G_MUTED);
            if f.kind == 1 {
                let on = f.value == "开";
                let sw_h = 48i32;
                let sw_x = sw() - 56 - 24 - 92;
                self.draw_toggle_switch(canvas, sw_x, y + (RULE_EDIT_H - sw_h) / 2, on);
                self.ui_draw_text_ink(canvas, 80, value_cy, &f.value, FS_BODY, if on { G_INK } else { G_MUTED });
            } else {
                let shown = if f.value.trim().is_empty() {
                    "（未设置）".to_string()
                } else {
                    self.ui_fit_text(&f.value, FS_BODY, sw() - 112 - 48)
                };
                let col = if f.kind == 2 { G_MUTED } else if f.value.trim().is_empty() { 119 } else { G_INK };
                self.ui_draw_text_ink(canvas, 80, value_cy, &shown, FS_BODY, col);
            }
        }
        let msg = if self.message.is_empty() {
            if st.back == Screen::Reader {
                "已按选中文本填入匹配内容 · 可修改替换为后保存".to_string()
            } else {
                "点击文本字段编辑 · 点击开关字段切换".to_string()
            }
        } else {
            truncate(&self.message, 54)
        };
        let mfit = self.ui_fit_text(&msg, FS_SECONDARY, sw() - 112);
        self.ui_draw_text_ink_center(canvas, sw() / 2, 1544 + 19, &mfit, FS_SECONDARY, if self.message.is_empty() { G_MUTED_SOFT } else { G_MUTED });
        self.draw_bottom_back(canvas);
    }

    pub(super) fn tap_rule_edit(&mut self, x: i32, y: i32) {
        if self.bottom_back_hit(x, y) {
            let back = self.rule_edit.as_ref().map(|s| s.back).unwrap_or(Screen::Replace);
            self.rule_edit = None;
            self.keyboard.close();
            self.ime.clear();
            self.message.clear();
            self.screen = back;
            self.flash = true;
            return;
        }
        let save_w = (self.ui_ink_width("保存", FS_CONTROL) + 56).max(160);
        let save_x = sw() - 56 - save_w;
        if y >= (HEADER_H - 64) / 2 && y < (HEADER_H - 64) / 2 + 64 && x >= save_x && x < sw() - 56 {
            self.save_rule_edit();
            return;
        }
        if x >= 56 && x < sw() - 56 && y >= RULE_EDIT_TOP && y < RULE_EDIT_TOP + RULE_EDIT_ROWS as i32 * RULE_EDIT_STEP {
            let i = ((y - RULE_EDIT_TOP) / RULE_EDIT_STEP) as usize;
            let ry = RULE_EDIT_TOP + i as i32 * RULE_EDIT_STEP;
            if i < RULE_EDIT_ROWS && y < ry + RULE_EDIT_H {
                let Some(st) = self.rule_edit.as_ref() else { return };
                let fields = Self::rule_edit_fields(st);
                if let Some(f) = fields.get(i) {
                    match f.kind {
                        1 => self.toggle_rule_field(i),
                        0 => self.open_rule_field(i),
                        _ => {}
                    }
                }
            }
        }
    }
}
