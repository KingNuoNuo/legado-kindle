# UI 组件与字号审计报告（KPW6 / Rust 自研 UI）

统计口径：扫描 `legado-kindle-rs/src/**/*.rs` 生产代码（排除 `#[cfg(test)]` 测试段与 `typography.rs` 常量定义），以 33 个文字绘制 API 的调用点为计数单位；公共组件定义只在其内部实现处统计一次，调用侧按调用次数统计，动态字号（由变量/配置传入）单独列出。改造前快照见 `.mcode-work/audit/calls_before.json`，改造后见 `.mcode-work/audit/calls.json`。

## 1. 汇总统计

| 指标 | 改造前 | 改造后 |
|---|---|---|
| 主页面（`Screen` 枚举） | 39 | 39 |
| 全局覆盖层（弹层/面板/键盘） | 11 | 11 |
| 公共组件类型（有调用点） | 75 | 75 |
| 文字绘制调用点总数 | 1141 | 1141 |
| 静态可判定字号调用点 | 1044（token 1037 + 数字 7） | 1052（全部语义 token，数字 0） |
| 动态字号调用点 | 97 | 89 |
| 不同基础字号数（静态口径） | 16 种：16, 20, 24, 28, 30, 32, 34, 36, 40, 44, 54, 56, 60, 72, 80, 126 | 7 种：16, 20, 28, 32, 40, 56, 110（7 个等级 / 8 个语义角色，Body 与 Control 共用 28） |
| 硬编码数字字号调用点 | 7 处直接数字 + 4 组隐藏变量/元组 | 0 处（封面美术统一收敛到 `typography::cover` 命名常量） |

> 页面总数说明：39 个主页面 + 11 个全局覆盖层（shelf_sheet / settings_panel / shelf_menu / book_actions / dict_panel / records_book_picker / dialog / auto_turn_panel / auto_turn_reminder / load_modal / keyboard），另有阅读器内嵌浮层（更多菜单、排版面板、字体选择、模拟面板、亮度条、选区工具条、笔记编辑/详情、查词、封面选择、书籍编辑等）。

## 2. UI 组件统计表

| 组件（函数） | 调用处数 | 文字角色 | 固定尺寸/裁切风险 |
|---|---:|---|---|
| `draw_button` | 234 | 按钮（文字/图标+文字） | Control；菜单/操作按钮 |
| `draw_ui_card` | 111 | 卡片容器（无文字） | — |
| `draw_centered_text` | 27 | 居中文字按钮/标签 | Control/Caption |
| `ui_draw_text_centered` | 60 | 空状态/提示居中文字 | Secondary/Control |
| `draw_empty_state` | 13 | 空状态（标题+说明） | Title+Secondary |
| `draw_sheet_row` | 6 | 底部弹层行 | Control+Secondary |
| `draw_action_row` | 4 | 操作行（标题+副标题+箭头） | Body+Secondary |
| `draw_tile` | 3 | 功能磁贴 | Control+Secondary |
| `draw_settings_row` | 11 | 设置行（图标+标题+值+开关/加减） | Body+Secondary+Control |
| `draw_device_info_card` | 1 | 设备信息卡（三行） | Body+Secondary |
| `draw_cover_box` | 6 | 封面盒（含占位） | cover 固定常量 |
| `draw_plain_cover` | 2 | 无封面占位 | cover 固定常量 |
| `draw_format_tile` | 3 | 格式磁贴 | cover 固定常量 |
| `draw_cover_image` | 2 | 封面图/占位分发 | cover 固定常量 |
| `draw_hero_btn` | 1 | 续读主按钮 | Control |
| `draw_hero_cover` | 1 | 续读封面 | cover 固定常量 |
| `draw_conn_icon` | 6 | 连接状态图标 | — |
| `draw_toggle_switch` | 22 | 开关 | — |
| `draw_toggle_disabled` | 1 | 禁用开关 | — |
| `draw_discover_round_btn` | 2 | 发现页圆角按钮 | Control |
| `draw_discover_chip` | 1 | 发现页筛选胶囊 | Control |
| `draw_discover_pager_btn` | 4 | 发现页翻页按钮 | Control |
| `draw_discover_current_pill` | 2 | 当前标签胶囊 | Caption |
| `draw_discover_chip_bg` | 2 | 筛选胶囊底 | — |
| `draw_lib_small_btn` | 2 | 书库小按钮 | Control |
| `draw_lib_primary_btn` | 1 | 书库主按钮 | Control |
| `draw_lib_quick_card` | 2 | 书库快捷入口卡 | ItemTitle+Secondary |
| `draw_lib_chips` | 2 | 书库筛选胶囊 | Control |
| `draw_src_tag` | 1 | 书源标签 | Caption |
| `draw_src_row_tag` | 3 | 书源行内标签 | Caption |
| `draw_src_pager_btn` | 2 | 书源翻页按钮 | Control |
| `draw_src_switch` | 1 | 书源开关 | — |
| `draw_src_checkbox` | 2 | 书源复选框 | — |
| `draw_rec_chip` | 5 | 记录筛选胶囊 | Control |
| `draw_rec_small_chip` | 2 | 记录小标签 | Control |
| `draw_rec_toggle_row` | 2 | 记录开关行 | Body |
| `draw_record_style_tag` | 1 | 记录样式标签 | Caption |
| `draw_br_row` | 7 | 备份恢复行 | Body+Secondary |
| `draw_br_toggle_row` | 5 | 备份开关行 | Body |
| `draw_net_row` | 1 | 网络设置行 | Body+Secondary |
| `draw_proxy_section` | 5 | 代理分区 | ItemTitle/Body |
| `draw_proxy_line_card` | 2 | 代理线路卡 | Body+Secondary |
| `draw_bottom_back` | 22 | 底部返回按钮 | Control |
| `draw_bottom_info` | 17 | 底部信息/页码 | Caption |
| `draw_reader_tip` | 6 | 页眉/页脚正文提示 | 内容字号（配置） |
| `render_header` | 12 | 页面页头（标题+信息） | Title+Secondary |
| `render_header_ex` | 1 | 页头扩展 | Title+Secondary |
| `render_nav` | 6 | 底部导航栏 | Control/Caption |
| `fb_btn` | 2 | 问题反馈按钮 | Control |
| `draw_sel_sheet_btn` | 1 | 选择弹层按钮 | Control |
| `draw_style_sample` | 1 | 笔记样式示例 | Body |
| `draw_cand_row` | 2 | 输入法候选行 | Title/ItemTitle/Body/Secondary |
| `render_input_dialog` | 16 | 输入弹窗标题区 | Title |
| `draw_auto_turn_bar` | 1 | 自动翻页进度条 | — |
| `render_dialog` | 1 | 通用弹窗 | Title+Body+Control |
| `render_load_modal` | 1 | 加载弹窗 | Title+Secondary |
| `render_shelf_sheet` | 1 | 书架底部弹层 | Title+Control |
| `render_settings_panel` | 1 | 设置子面板 | Title+Body+Control |
| `render_shelf_menu` | 1 | 书架菜单 | Body+Secondary |
| `render_book_actions` | 1 | 书籍操作台 | Title+Body+Secondary |
| `render_reader_more_popup` | 1 | 阅读更多弹窗 | Body+Control |
| `render_auto_turn_panel` | 1 | 自动翻页面板 | Title+ItemTitle+Body+Control |
| `render_auto_turn_reminder` | 1 | 自动翻页提醒 | Title+Body+Control |
| `render_selection_toolbar` | 1 | 选区工具条 | Control |
| `render_note_detail` | 1 | 笔记详情 | Body+Secondary |
| `render_dict_panel` | 2 | 查词面板 | Title+Body+Secondary |
| `render_shelf_card` | 1 | 书架卡片 | Body+Secondary+cover |
| `render_discover_card` | 1 | 发现卡片 | ItemTitle+Secondary |
| `render_record_card` | 1 | 记录卡片 | ItemTitle+Body+Secondary |
| `render_shelf_list` | 1 | 书架列表行 | ItemTitle+Secondary+Caption |
| `render_shelf_hero` | 1 | 续读大卡片 | ItemTitle+Secondary |
| `draw_layout_tall_card` | 8 | 排版数值卡 | Secondary+Body+Control |
| `draw_layout_switch` | 6 | 排版开关卡 | Control |
| `draw_layout_chip` | 7 | 排版选择卡 | Control |
| `draw_underline_sample` | 1 | 下划线示例 | Body |

## 3. 字号使用统计表（改造前 → 改造后）

| 改造前 token / 数字 | 基础 px | 调用点 | 改造后语义角色（基础 px） | 说明 |
|---|---:|---:|---|---|
| FS_DISPLAY | 56 | 1 | FS_DISPLAY 56 | 品牌/特大展示；统计页底栏日期 |
| FS_HERO | 40 | 8 | FS_TITLE 40（键盘字母键）/ FS_CONTROL 28（其余按钮类） | 合并到 Title/Control |
| FS_TITLE | 44 | 29 | FS_TITLE 40 | 页面/弹窗标题统一 40 |
| FS_SECTION | 36 | 26 | FS_TITLE 40（分区/页面标题）/ FS_CONTROL 28（按钮占位） | 合并到 Title/Control |
| FS_DIALOG | 34 | 17 | FS_TITLE 40（标题）/ FS_CONTROL 28（按钮占位） | 合并到 Title/Control |
| FS_ITEM | 32 | 38 | FS_ITEM_TITLE 32 | 书名/列表主标题 |
| FS_BUTTON | 32 | 30 | FS_CONTROL 28 | 按钮/胶囊统一 Control |
| FS_SUBHEAD | 30 | 31 | FS_CONTROL 28 / FS_ITEM_TITLE 32 / FS_TITLE 40 / FS_BODY 28 | 按用途分流（键盘回显、输入弹窗标题、分区小标题、表单值） |
| FS_BODY | 28 | 187 | FS_BODY 28（正文/设置项）/ FS_CONTROL 28（按钮/输入框） | 同等级，语义区分 |
| FS_MENU | 24 | 395 | FS_CONTROL 28 / FS_BODY 28 / FS_SECONDARY 20 / FS_CAPTION 16 / FS_ITEM_TITLE 32 | 按角色分流；按钮/菜单/输入→Control，标签/正文→Body，灰色辅助→Secondary，页码/状态→Caption |
| FS_AUX | 20 | 253 | FS_SECONDARY 20 | 作者/注释/辅助说明 |
| FS_MICRO | 16 | 22 | FS_CAPTION 16 | 标签/角标/页码/密集标注 |
| 数字 72×3（引导页字母） | 72 | 3 | FS_DISPLAY 56 | 引导页大字母统一 Display |
| 数字 80（书库待导入数量） | 80 | 1 | FS_DISPLAY 56 | 大数字统一 Display |
| 数字 54/60（统计月/日） | 54 | 2 | FS_DISPLAY 56 | 统计大数字统一 Display |
| 数字 126（统计年份） | 126 | 1 | FS_HERO 110（标准档物理≈126px） | 单页唯一超大焦点；逻辑 110，标准档 ×1.15≈126px 保留原始视觉 |
| 隐藏：封面占位/格式磁贴 | — | — | typography::cover::* 固定物理常量 | 184/74/36、34/16/16、22/12、20/16/13、发现页 19/13/13/10；不随 UI 档位缩放 |
| 隐藏：分类列表 24/32 | — | — | FS_BODY 28 / FS_ITEM_TITLE 32 | render_shelf_lib 子/主分类 |
| 隐藏：候选字 40/34/30/26 | — | — | FS_TITLE 40 / FS_ITEM_TITLE 32 / FS_BODY 28 / FS_SECONDARY 20 | cand_font_size 改语义角色 |
| 隐藏：排版面板 24 | — | — | FS_CONTROL 28 | draw_layout_chip/switch 13 处 |
| 隐藏：设备卡循环缩字号 | — | — | FS_BODY 28 / FS_SECONDARY 20 + 省略 | 移除 while 减字号，改 fit/ellipsis |
| 隐藏：stats/filemanage 除以 1.15 | — | — | 直接传语义字号 | 移除 STANDARD_SCALE 除法 hack，与其他页面一致 |

### 改造后语义角色调用分布

| 语义角色 | 基础 px | 调用点 |
|---|---:|---:|
| `FS_HERO`（Hero 统计大数字） | 110 | 1 |
| `FS_DISPLAY`（Display 特大展示） | 56 | 7 |
| `FS_TITLE`（Title 标题） | 40 | 73 |
| `FS_ITEM_TITLE`（ItemTitle 列表主标题） | 32 | 45 |
| `FS_BODY`（Body 正文） | 28 | 164 |
| `FS_CONTROL`（Control 控件） | 28 | 317 |
| `FS_SECONDARY`（Secondary 辅助） | 20 | 404 |
| `FS_CAPTION`（Caption 标签/页码） | 16 | 41 |
| 动态（变量/配置/包装函数透传） | — | 89 |

## 4. 全量字号审计表（按调用点聚合）

说明：同一函数内同一 API、同一旧字号、同一新角色的调用点合并为一行；`行号` 为改造后文件行号。

| 页面/模块 | 组件/函数 | 文字绘制 API | 文字角色（改造前字号） | 次数 | 文件:行号 | 统一后角色/字号 | 裁切/重叠风险 |
|---|---|---|---|---:|---|---|---|
| 公共组件/其他 | `draw_text` | `draw_text_raw` | 动态(sz) | 1 | `draw.rs:718` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_text_baseline` | `draw_text_raw` | 动态(sz) | 1 | `draw.rs:725` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_text_box_centered` | `draw_text_ink_centered_raw` | 动态(sz) | 3 | `draw.rs:1281, 1297, 1304` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_text_ink_centered_raw` | `draw_text_raw` | 动态(sz) | 1 | `draw.rs:1268` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_text_ink_left_center_y` | `draw_text_raw` | 动态(sz) | 1 | `draw.rs:1314` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_text_left_center_y` | `draw_text_raw` | 动态(sz) | 1 | `draw.rs:1323` | 动态(sz) | 低 |
| 软键盘/输入弹窗 | `draw_cand_row` | `draw_text_box_centered` | 动态(size) | 1 | `keyboard.rs:346` | 动态(size) | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_fn_key` | `draw_text_box_centered` | FS_MENU | 3 | `keyboard.rs:165, 168, 171` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_header_btn` | `draw_text_box_centered` | FS_MENU | 1 | `keyboard.rs:248` | Control 控件 28px | 中（24/30→28 需截图） |
| 软键盘/输入弹窗 | `draw_header_echo` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `keyboard.rs:450` | Secondary 辅助 20px | 低 |
| 软键盘/输入弹窗 | `draw_header_echo` | `draw_text_left_center_y` | FS_SUBHEAD | 5 | `keyboard.rs:466, 473, 481, 496, 500` | Control 控件 28px | 中（24/30→28 需截图） |
| 软键盘/输入弹窗 | `draw_lang_key` | `draw_text` | FS_AUX | 3 | `keyboard.rs:214, 221, 226` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_lang_key` | `draw_text` | FS_ITEM | 3 | `keyboard.rs:216, 219, 224` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_lang_key` | `draw_text` | FS_MENU | 3 | `keyboard.rs:215, 220, 225` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_letter_key` | `draw_text_box_centered` | FS_AUX | 1 | `keyboard.rs:157` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_letter_key` | `draw_text_box_centered` | FS_HERO | 2 | `keyboard.rs:155, 158` | Title 标题 40px | 中（大字号合并，需截图） |
| 软键盘/输入弹窗 | `draw_primary_key` | `draw_text_box_centered` | FS_MENU | 1 | `keyboard.rs:232` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `draw_small_btn` | `draw_text_box_centered` | FS_AUX | 1 | `keyboard.rs:238` | Secondary 辅助 20px | 低 |
| 软键盘/输入弹窗 | `render` | `draw_text_box_centered` | FS_MENU | 1 | `keyboard.rs:569` | Secondary 辅助 20px | 低 |
| 软键盘/输入弹窗 | `render` | `draw_text_box_centered` | FS_MENU | 2 | `keyboard.rs:619, 622` | Control 控件 28px | 中（24/30→28 需截图） |
| 软键盘/输入弹窗 | `render` | `draw_text_ink_left_center_y` | FS_AUX | 2 | `keyboard.rs:531, 544` | Secondary 辅助 20px | 低 |
| 软键盘/输入弹窗 | `render_input_dialog` | `draw_text` | FS_AUX | 1 | `keyboard.rs:385` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `render_input_dialog` | `draw_text` | FS_SUBHEAD | 1 | `keyboard.rs:361` | Title 标题 40px | 中（大字号合并，需截图） |
| 软键盘/输入弹窗 | `render_input_dialog` | `draw_text_ink_left_center_y` | FS_BODY | 1 | `keyboard.rs:375` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 软键盘/输入弹窗 | `render_input_dialog` | `draw_text_left_center_y` | FS_SECTION | 1 | `keyboard.rs:379` | Title 标题 40px | 中（大字号合并，需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_button` | FS_BODY | 2 | `ui/auto_turn.rs:139, 140` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_button` | FS_MENU | 3 | `ui/auto_turn.rs:111, 125, 133` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_text` | FS_AUX | 2 | `ui/auto_turn.rs:102, 116` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_text` | FS_BODY | 3 | `ui/auto_turn.rs:107, 121, 129` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_text` | FS_SECTION | 1 | `ui/auto_turn.rs:95` | Title 标题 40px | 中（大字号合并，需截图） |
| 自动翻页 | `render_auto_turn_panel` | `draw_text` | FS_SUBHEAD | 2 | `ui/auto_turn.rs:101, 115` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_panel` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/auto_turn.rs:98` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 自动翻页 | `render_auto_turn_reminder` | `draw_button` | FS_SUBHEAD | 2 | `ui/auto_turn.rs:225, 226` | Control 控件 28px | 中（24/30→28 需截图） |
| 自动翻页 | `render_auto_turn_reminder` | `draw_text` | FS_HERO | 1 | `ui/auto_turn.rs:219` | Title 标题 40px | 中（大字号合并，需截图） |
| 自动翻页 | `render_auto_turn_reminder` | `draw_text` | FS_MENU | 1 | `ui/auto_turn.rs:223` | Secondary 辅助 20px | 低 |
| 书籍操作 | `draw_action_row` | `ui_draw_text_ink` | FS_AUX | 1 | `ui/bookactions.rs:453` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 书籍操作 | `draw_action_row` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/bookactions.rs:451` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 书籍操作 | `draw_action_row` | `ui_draw_text_ink` | FS_SUBHEAD | 1 | `ui/bookactions.rs:455` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 书籍操作 | `draw_tile` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/bookactions.rs:461` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_book_actions_main` | `draw_button` | FS_MENU | 2 | `ui/bookactions.rs:495, 571` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_book_actions_main` | `draw_button` | FS_SUBHEAD | 1 | `ui/bookactions.rs:577` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_book_actions_main` | `ui_draw_text` | FS_AUX | 3 | `ui/bookactions.rs:576, 580, 591` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_book_actions_main` | `ui_draw_text` | FS_SECTION | 1 | `ui/bookactions.rs:494` | Title 标题 40px | 中（大字号合并，需截图） |
| 书籍操作 | `render_book_actions_main` | `ui_draw_text_ink` | FS_AUX | 3 | `ui/bookactions.rs:518, 559, 560` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_book_actions_main` | `ui_draw_text_ink` | FS_ITEM | 1 | `ui/bookactions.rs:508` | ItemTitle 列表主标题 32px | 低 |
| 书籍操作 | `render_book_edit` | `draw_button` | FS_MENU | 1 | `ui/bookactions.rs:668` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_book_edit` | `ui_draw_text` | FS_AUX | 2 | `ui/bookactions.rs:669, 678` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_book_edit` | `ui_draw_text` | FS_MENU | 2 | `ui/bookactions.rs:677, 681` | Body 正文 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_book_edit` | `ui_draw_text` | FS_SECTION | 1 | `ui/bookactions.rs:667` | Title 标题 40px | 中（大字号合并，需截图） |
| 书籍操作 | `render_book_edit` | `ui_draw_text_ink` | FS_SUBHEAD | 1 | `ui/bookactions.rs:683` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_cover_picker` | `draw_button` | FS_MENU | 7 | `ui/bookactions.rs:599, 600, 607, 653, 655, 657 …+1` | Control 控件 28px | 中（24/30→28 需截图） |
| 书籍操作 | `render_cover_picker` | `ui_draw_text` | FS_AUX | 1 | `ui/bookactions.rs:604` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_cover_picker` | `ui_draw_text` | FS_BODY | 1 | `ui/bookactions.rs:606` | Body 正文 28px | 低 |
| 书籍操作 | `render_cover_picker` | `ui_draw_text` | FS_SECTION | 1 | `ui/bookactions.rs:598` | Title 标题 40px | 中（大字号合并，需截图） |
| 书籍操作 | `render_cover_picker` | `ui_draw_text_centered` | FS_AUX | 3 | `ui/bookactions.rs:622, 650, 663` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_cover_picker` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/bookactions.rs:639` | Secondary 辅助 20px | 低 |
| 书籍操作 | `render_cover_picker` | `ui_draw_text_centered` | FS_SUBHEAD | 2 | `ui/bookactions.rs:613, 615` | Body 正文 28px | 中（24/30→28 需截图） |
| BookOrbit 书库 | `bookorbit_row` | `draw_text` | FS_MENU | 1 | `ui/bookorbit.rs:1079` | Body 正文 28px | 中（固定高度/宽度需截图） |
| BookOrbit 书库 | `bookorbit_row` | `ui_draw_text` | FS_AUX | 1 | `ui/bookorbit.rs:1088` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| BookOrbit 书库 | `bookorbit_row` | `ui_draw_text` | FS_MENU | 1 | `ui/bookorbit.rs:1084` | Body 正文 28px | 中（固定高度/宽度需截图） |
| BookOrbit 书库 | `render_bookorbit_guide` | `draw_button` | FS_SUBHEAD | 1 | `ui/bookorbit.rs:1065` | Control 控件 28px | 中（24/30→28 需截图） |
| BookOrbit 书库 | `render_bookorbit_guide` | `draw_text` | FS_SECTION | 1 | `ui/bookorbit.rs:1063` | Title 标题 40px | 中（大字号合并，需截图） |
| BookOrbit 书库 | `render_bookorbit_guide` | `ui_draw_text_centered` | FS_AUX | 1 | `ui/bookorbit.rs:1066` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_guide` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/bookorbit.rs:1064` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_guide` | `ui_draw_text_ink` | 数字 72 | 1 | `ui/bookorbit.rs:1060` | Display 特大展示 56px | 中（大字号合并，需截图） |
| BookOrbit 书库 | `render_bookorbit_lib` | `draw_bottom_info` | FS_MENU | 2 | `ui/bookorbit.rs:1393, 1400` | Caption 标签/页码 16px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `draw_button` | FS_MENU | 11 | `ui/bookorbit.rs:1303, 1304, 1311, 1374, 1385, 1389 …+5` | Control 控件 28px | 中（24/30→28 需截图） |
| BookOrbit 书库 | `render_bookorbit_lib` | `draw_text` | FS_MENU | 1 | `ui/bookorbit.rs:1371` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_input_text` | FS_BODY | 2 | `ui/bookorbit.rs:1288, 1292` | Control 控件 28px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text` | FS_AUX | 1 | `ui/bookorbit.rs:1309` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text` | FS_ITEM | 1 | `ui/bookorbit.rs:1353` | ItemTitle 列表主标题 32px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text` | FS_MENU | 1 | `ui/bookorbit.rs:1365` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text_centered` | FS_DIALOG | 1 | `ui/bookorbit.rs:1316` | Title 标题 40px | 中（大字号合并，需截图） |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/bookorbit.rs:1318` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/bookorbit.rs:1287, 1295` | Body 正文 28px | 低 |
| BookOrbit 书库 | `render_bookorbit_lib` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/bookorbit.rs:1298` | Control 控件 28px | 中（24/30→28 需截图） |
| BookOrbit 书库 | `render_bookorbit_settings` | `draw_button` | FS_BODY | 2 | `ui/bookorbit.rs:1161, 1162` | Control 控件 28px | 低 |
| BookOrbit 书库 | `render_bookorbit_settings` | `draw_text` | FS_DIALOG | 1 | `ui/bookorbit.rs:1107` | Title 标题 40px | 中（大字号合并，需截图） |
| BookOrbit 书库 | `render_bookorbit_settings` | `draw_text` | FS_MENU | 2 | `ui/bookorbit.rs:1100, 1109` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_settings` | `draw_text` | FS_TITLE | 1 | `ui/bookorbit.rs:1097` | Title 标题 40px | 中（大字号合并，需截图） |
| BookOrbit 书库 | `render_bookorbit_settings` | `ui_draw_text` | FS_AUX | 3 | `ui/bookorbit.rs:1152, 1153, 1154` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_settings` | `ui_draw_text` | FS_MENU | 1 | `ui/bookorbit.rs:1121` | Secondary 辅助 20px | 低 |
| BookOrbit 书库 | `render_bookorbit_settings` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/bookorbit.rs:1158` | Secondary 辅助 20px | 低 |
| 分类管理 | `render_category_manage` | `draw_bottom_info` | FS_MENU | 1 | `ui/categories.rs:124` | Caption 标签/页码 16px | 低 |
| 分类管理 | `render_category_manage` | `draw_button` | FS_BODY | 4 | `ui/categories.rs:119, 120, 121, 122` | Control 控件 28px | 低 |
| 分类管理 | `render_category_manage` | `draw_button` | FS_MENU | 2 | `ui/categories.rs:113, 114` | Control 控件 28px | 中（24/30→28 需截图） |
| 分类管理 | `render_category_manage` | `ui_draw_text` | FS_BODY | 1 | `ui/categories.rs:93` | Body 正文 28px | 低 |
| 分类管理 | `render_category_manage` | `ui_draw_text` | FS_ITEM | 1 | `ui/categories.rs:109` | ItemTitle 列表主标题 32px | 低 |
| 分类管理 | `render_category_manage` | `ui_draw_text` | FS_MENU | 1 | `ui/categories.rs:111` | Secondary 辅助 20px | 低 |
| 分类管理 | `render_category_manage` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/categories.rs:127` | Secondary 辅助 20px | 低 |
| 问题反馈 | `fb_btn` | `draw_text_box_centered` | 动态(size) | 2 | `ui/feedback.rs:7, 11` | 动态(size) | 低 |
| 问题反馈 | `render_feedback_hint` | `draw_text` | FS_AUX | 5 | `ui/feedback.rs:32, 36, 39, 42, 73` | Secondary 辅助 20px | 低 |
| 问题反馈 | `render_feedback_hint` | `draw_text` | FS_HERO | 1 | `ui/feedback.rs:35` | Title 标题 40px | 中（大字号合并，需截图） |
| 问题反馈 | `render_feedback_hint` | `draw_text` | FS_MENU | 1 | `ui/feedback.rs:27` | Secondary 辅助 20px | 低 |
| 问题反馈 | `render_feedback_hint` | `draw_text` | FS_SUBHEAD | 2 | `ui/feedback.rs:49, 72` | ItemTitle 列表主标题 32px | 低 |
| 问题反馈 | `render_feedback_hint` | `draw_text` | FS_TITLE | 1 | `ui/feedback.rs:24` | Title 标题 40px | 中（大字号合并，需截图） |
| 问题反馈 | `render_feedback_hint` | `draw_text_box_centered` | FS_BODY | 1 | `ui/feedback.rs:71` | Body 正文 28px | 低 |
| 问题反馈 | `render_feedback_hint` | `fb_btn` | FS_BODY | 1 | `ui/feedback.rs:77` | Control 控件 28px | 低 |
| 问题反馈 | `render_feedback_hint` | `fb_btn` | FS_ITEM | 1 | `ui/feedback.rs:38` | ItemTitle 列表主标题 32px | 低 |
| 文件管理 | `fm_btn` | `draw_text_box_centered` | 动态(raw) | 2 | `ui/filemanage.rs:856, 860` | Control 控件 28px | 低 |
| 文件管理 | `fm_name` | `ui_draw_text` | 动态(raw) | 1 | `ui/filemanage.rs:258` | 动态(size) | 低 |
| 文件管理 | `fm_text` | `draw_text` | 动态(raw) | 1 | `ui/filemanage.rs:231` | 动态(size) | 低 |
| 文件管理 | `fm_text` | `ui_draw_text` | 动态(raw) | 1 | `ui/filemanage.rs:234` | 动态(size) | 低 |
| 文件管理 | `fm_text_center` | `fm_text` | 动态(size) | 1 | `ui/filemanage.rs:254` | 动态(size) | 低 |
| 文件管理 | `fm_text_right` | `fm_text` | 动态(size) | 1 | `ui/filemanage.rs:249` | 动态(size) | 低 |
| 文件管理 | `render_file_manage` | `draw_text` | FS_ITEM | 1 | `ui/filemanage.rs:890` | ItemTitle 列表主标题 32px | 低 |
| 文件管理 | `render_file_manage` | `fm_text_right` | FS_MENU | 1 | `ui/filemanage.rs:896` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_browse` | `fm_name` | FS_AUX | 2 | `ui/filemanage.rs:963, 1019` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_name` | FS_MENU | 1 | `ui/filemanage.rs:1011` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_text` | FS_AUX | 7 | `ui/filemanage.rs:934, 936, 943, 960, 961, 965 …+1` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_text` | FS_DIALOG | 1 | `ui/filemanage.rs:935` | Title 标题 40px | 中（大字号合并，需截图） |
| 文件管理 | `render_fm_browse` | `fm_text` | FS_MENU | 2 | `ui/filemanage.rs:949, 952` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_text` | FS_MENU | 1 | `ui/filemanage.rs:1045` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_text_center` | FS_HERO | 1 | `ui/filemanage.rs:989` | Title 标题 40px | 中（大字号合并，需截图） |
| 文件管理 | `render_fm_browse` | `fm_text_center` | FS_MENU | 2 | `ui/filemanage.rs:990, 991` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_browse` | `fm_text_center` | FS_MICRO | 1 | `ui/filemanage.rs:1029` | Caption 标签/页码 16px | 低 |
| 文件管理 | `render_fm_browse` | `fm_text_right` | FS_AUX | 5 | `ui/filemanage.rs:941, 950, 953, 975, 1022` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 文件管理 | `render_fm_confirm` | `fm_name` | FS_MENU | 1 | `ui/filemanage.rs:1207` | Body 正文 28px | 中（24/30→28 需截图） |
| 文件管理 | `render_fm_confirm` | `fm_text` | FS_AUX | 4 | `ui/filemanage.rs:1202, 1210, 1213, 1214` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_confirm` | `fm_text` | FS_SECTION | 1 | `ui/filemanage.rs:1201` | Title 标题 40px | 中（大字号合并，需截图） |
| 文件管理 | `render_fm_manage` | `draw_text_box_centered` | 动态(raw) | 2 | `ui/filemanage.rs:1064, 1068` | Control 控件 28px | 低 |
| 文件管理 | `render_fm_manage` | `fm_name` | FS_AUX | 1 | `ui/filemanage.rs:1116` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_manage` | `fm_name` | FS_MENU | 1 | `ui/filemanage.rs:1109` | Body 正文 28px | 中（24/30→28 需截图） |
| 文件管理 | `render_fm_manage` | `fm_text` | FS_AUX | 1 | `ui/filemanage.rs:1135` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_manage` | `fm_text` | FS_MENU | 1 | `ui/filemanage.rs:1074` | Body 正文 28px | 中（24/30→28 需截图） |
| 文件管理 | `render_fm_manage` | `fm_text_center` | FS_MICRO | 1 | `ui/filemanage.rs:1125` | Caption 标签/页码 16px | 低 |
| 文件管理 | `render_fm_manage` | `fm_text_right` | FS_AUX | 1 | `ui/filemanage.rs:1118` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_move` | `fm_name` | FS_AUX | 1 | `ui/filemanage.rs:1171` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_move` | `fm_name` | FS_MENU | 1 | `ui/filemanage.rs:1164` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_move` | `fm_text` | FS_AUX | 2 | `ui/filemanage.rs:1148, 1167` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_move` | `fm_text` | FS_MENU | 1 | `ui/filemanage.rs:1184` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_move` | `fm_text_center` | FS_MICRO | 1 | `ui/filemanage.rs:1177` | Caption 标签/页码 16px | 低 |
| 文件管理 | `render_fm_move` | `fm_text_right` | FS_AUX | 1 | `ui/filemanage.rs:1149` | Secondary 辅助 20px | 低 |
| 文件管理 | `render_fm_path_bar` | `fm_name` | FS_MENU | 1 | `ui/filemanage.rs:924` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 文件选择 | `render_file_picker` | `draw_button` | FS_BODY | 4 | `ui/filepick.rs:272, 275, 278, 279` | Control 控件 28px | 低 |
| 文件选择 | `render_file_picker` | `draw_button` | FS_MENU | 2 | `ui/filepick.rs:229, 231` | Control 控件 28px | 中（24/30→28 需截图） |
| 文件选择 | `render_file_picker` | `ui_draw_text_centered` | FS_MENU | 2 | `ui/filepick.rs:259, 268` | Secondary 辅助 20px | 低 |
| 文件选择 | `render_file_picker` | `ui_draw_text_ink` | FS_BODY | 1 | `ui/filepick.rs:228` | Body 正文 28px | 低 |
| 文件选择 | `render_file_picker` | `ui_draw_text_ink` | FS_ITEM | 1 | `ui/filepick.rs:250` | ItemTitle 列表主标题 32px | 低 |
| 文件选择 | `render_file_picker` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/filepick.rs:253` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `fnreader_row` | `draw_text` | FS_MENU | 1 | `ui/fnreader.rs:1059` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 飞牛书库 | `fnreader_row` | `ui_draw_text` | FS_AUX | 1 | `ui/fnreader.rs:1068` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 飞牛书库 | `fnreader_row` | `ui_draw_text` | FS_MENU | 1 | `ui/fnreader.rs:1064` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 飞牛书库 | `render_fnreader_guide` | `draw_button` | FS_SUBHEAD | 1 | `ui/fnreader.rs:1044` | Control 控件 28px | 中（24/30→28 需截图） |
| 飞牛书库 | `render_fnreader_guide` | `draw_text` | FS_SECTION | 1 | `ui/fnreader.rs:1042` | Title 标题 40px | 中（大字号合并，需截图） |
| 飞牛书库 | `render_fnreader_guide` | `ui_draw_text_centered` | FS_AUX | 1 | `ui/fnreader.rs:1045` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_guide` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/fnreader.rs:1043` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_guide` | `ui_draw_text_ink` | 数字 72 | 1 | `ui/fnreader.rs:1039` | Display 特大展示 56px | 中（大字号合并，需截图） |
| 飞牛书库 | `render_fnreader_lib` | `draw_bottom_info` | FS_MENU | 2 | `ui/fnreader.rs:845, 852` | Caption 标签/页码 16px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `draw_button` | FS_MENU | 11 | `ui/fnreader.rs:760, 761, 768, 825, 837, 841 …+5` | Control 控件 28px | 中（24/30→28 需截图） |
| 飞牛书库 | `render_fnreader_lib` | `draw_text` | FS_MENU | 1 | `ui/fnreader.rs:822` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_input_text` | FS_BODY | 2 | `ui/fnreader.rs:734, 738` | Control 控件 28px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text` | FS_AUX | 1 | `ui/fnreader.rs:766` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text` | FS_ITEM | 1 | `ui/fnreader.rs:811` | ItemTitle 列表主标题 32px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text` | FS_MENU | 1 | `ui/fnreader.rs:816` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text_centered` | FS_DIALOG | 1 | `ui/fnreader.rs:774` | Title 标题 40px | 中（大字号合并，需截图） |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/fnreader.rs:776` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/fnreader.rs:733, 741` | Body 正文 28px | 低 |
| 飞牛书库 | `render_fnreader_lib` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/fnreader.rs:744` | Control 控件 28px | 中（24/30→28 需截图） |
| 飞牛书库 | `render_fnreader_settings` | `draw_button` | FS_BODY | 2 | `ui/fnreader.rs:1145, 1146` | Control 控件 28px | 低 |
| 飞牛书库 | `render_fnreader_settings` | `draw_text` | FS_DIALOG | 1 | `ui/fnreader.rs:1088` | Title 标题 40px | 中（大字号合并，需截图） |
| 飞牛书库 | `render_fnreader_settings` | `draw_text` | FS_MENU | 2 | `ui/fnreader.rs:1080, 1090` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_settings` | `draw_text` | FS_TITLE | 1 | `ui/fnreader.rs:1077` | Title 标题 40px | 中（大字号合并，需截图） |
| 飞牛书库 | `render_fnreader_settings` | `ui_draw_text` | FS_AUX | 3 | `ui/fnreader.rs:1135, 1136, 1137` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_settings` | `ui_draw_text` | FS_MENU | 1 | `ui/fnreader.rs:1106` | Secondary 辅助 20px | 低 |
| 飞牛书库 | `render_fnreader_settings` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/fnreader.rs:1141` | Secondary 辅助 20px | 低 |
| 交互控件 | `draw_lib_chips` | `draw_centered_text` | FS_BUTTON | 2 | `ui/interact.rs:1309, 1313` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 本地书库 | `draw_lib_primary_btn` | `ui_draw_text_ink` | FS_BUTTON | 2 | `ui/library.rs:202, 207` | Control 控件 28px | 低 |
| 本地书库 | `draw_lib_quick_card` | `ui_draw_text_ink` | FS_AUX | 1 | `ui/library.rs:219` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 本地书库 | `draw_lib_quick_card` | `ui_draw_text_ink` | FS_BODY | 1 | `ui/library.rs:217` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 本地书库 | `draw_lib_quick_card` | `ui_draw_text_ink` | FS_MICRO | 1 | `ui/library.rs:221` | Caption 标签/页码 16px | 低 |
| 本地书库 | `draw_lib_small_btn` | `draw_button` | FS_MENU | 1 | `ui/library.rs:185` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `draw_lib_small_btn` | `draw_centered_text` | FS_MENU | 1 | `ui/library.rs:189` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `draw_button` | FS_BODY | 4 | `ui/library.rs:404, 406, 417, 422` | Control 控件 28px | 低 |
| 本地书库 | `render_library_page` | `draw_button` | FS_MENU | 2 | `ui/library.rs:240, 262` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `draw_centered_text` | FS_BODY | 1 | `ui/library.rs:410` | Control 控件 28px | 低 |
| 本地书库 | `render_library_page` | `draw_centered_text` | FS_MENU | 2 | `ui/library.rs:384, 387` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `draw_text` | FS_ITEM | 1 | `ui/library.rs:297` | ItemTitle 列表主标题 32px | 低 |
| 本地书库 | `render_library_page` | `draw_text` | FS_TITLE | 1 | `ui/library.rs:233` | Title 标题 40px | 中（大字号合并，需截图） |
| 本地书库 | `render_library_page` | `draw_text` | 数字 80 | 1 | `ui/library.rs:248` | Display 特大展示 56px | 中（大字号合并，需截图） |
| 本地书库 | `render_library_page` | `ui_draw_text` | FS_AUX | 3 | `ui/library.rs:254, 257, 435` | Secondary 辅助 20px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text` | FS_BODY | 3 | `ui/library.rs:250, 397, 413` | Body 正文 28px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text` | FS_ITEM | 2 | `ui/library.rs:357, 399` | ItemTitle 列表主标题 32px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text` | FS_MENU | 4 | `ui/library.rs:238, 299, 313, 365` | Secondary 辅助 20px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text` | FS_MENU | 1 | `ui/library.rs:398` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `ui_draw_text_ink` | FS_AUX | 9 | `ui/library.rs:284, 286, 289, 291, 307, 379 …+3` | Secondary 辅助 20px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/library.rs:276, 448` | Body 正文 28px | 低 |
| 本地书库 | `render_library_page` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/library.rs:415` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/library.rs:420` | Body 正文 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library_page` | `ui_draw_text_ink` | FS_MICRO | 1 | `ui/library.rs:350` | Caption 标签/页码 16px | 低 |
| 网络设置 | `draw_net_row` | `draw_text` | FS_MENU | 1 | `ui/network.rs:235` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 网络设置 | `draw_net_row` | `ui_draw_text` | FS_AUX | 1 | `ui/network.rs:241` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 网络设置 | `draw_net_row` | `ui_draw_text` | FS_MENU | 1 | `ui/network.rs:238` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 网络设置 | `render_network_settings` | `draw_text` | FS_MENU | 1 | `ui/network.rs:249` | Secondary 辅助 20px | 低 |
| 网络设置 | `render_network_settings` | `draw_text` | FS_TITLE | 1 | `ui/network.rs:246` | Title 标题 40px | 中（大字号合并，需截图） |
| 网络设置 | `render_network_settings` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/network.rs:305` | Control 控件 28px | 中（24/30→28 需截图） |
| 网络设置 | `render_network_settings` | `ui_draw_text` | FS_AUX | 5 | `ui/network.rs:252, 253, 254, 255, 297` | Secondary 辅助 20px | 低 |
| 网络设置 | `render_network_settings` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/network.rs:302` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `draw_sel_sheet_btn` | `draw_text_box_centered` | FS_BODY | 2 | `ui/notes.rs:529, 533` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `draw_style_sample` | `ui_draw_text` | 动态(size) | 4 | `ui/notes.rs:467, 470, 474, 484` | 动态(size) | 低（已改度量/常量） |
| 笔记/查词 | `render_dict_panel` | `draw_button` | FS_BODY | 9 | `ui/notes.rs:1180, 1181, 1182, 1183, 1186, 1187 …+3` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `draw_text` | FS_AUX | 11 | `ui/notes.rs:1099, 1106, 1111, 1113, 1133, 1139 …+5` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `draw_text` | FS_HERO | 1 | `ui/notes.rs:1096` | Title 标题 40px | 中（大字号合并，需截图） |
| 笔记/查词 | `render_dict_panel` | `draw_text` | FS_MENU | 1 | `ui/notes.rs:1101` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `draw_text` | FS_MENU | 1 | `ui/notes.rs:1126` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `ui_draw_text` | FS_AUX | 1 | `ui/notes.rs:1166` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `ui_draw_text` | FS_BODY | 1 | `ui/notes.rs:1135` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `ui_draw_text` | FS_ITEM | 1 | `ui/notes.rs:1161` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_dict_panel` | `ui_draw_text` | FS_MENU | 2 | `ui/notes.rs:1108, 1148` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_note_detail` | `draw_button` | FS_BODY | 4 | `ui/notes.rs:774, 775, 776, 778` | Control 控件 28px | 低 |
| 笔记/查词 | `render_note_detail` | `draw_text` | FS_AUX | 2 | `ui/notes.rs:736, 763` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `render_note_detail` | `draw_text` | FS_ITEM | 1 | `ui/notes.rs:727` | ItemTitle 列表主标题 32px | 低 |
| 笔记/查词 | `render_note_detail` | `draw_text` | FS_MENU | 1 | `ui/notes.rs:728` | Control 控件 28px | 中（24/30→28 需截图） |
| 笔记/查词 | `render_note_detail` | `ui_draw_text` | FS_AUX | 1 | `ui/notes.rs:760` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `render_note_detail` | `ui_draw_text` | FS_BODY | 2 | `ui/notes.rs:756, 769` | Body 正文 28px | 低 |
| 笔记/查词 | `render_note_detail` | `ui_draw_text` | FS_MENU | 1 | `ui/notes.rs:765` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `render_note_editor` | `draw_button` | FS_BODY | 2 | `ui/notes.rs:628, 629` | Control 控件 28px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `draw_style_sample` | FS_MENU | 1 | `ui/notes.rs:616` | Body 正文 28px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `draw_text` | FS_AUX | 4 | `ui/notes.rs:589, 592, 601, 607` | Secondary 辅助 20px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `draw_text` | FS_DIALOG | 1 | `ui/notes.rs:576` | Title 标题 40px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `draw_text` | FS_MENU | 1 | `ui/notes.rs:577` | Control 控件 28px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `draw_text` | FS_MENU | 2 | `ui/notes.rs:603, 618` | Secondary 辅助 20px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `ui_draw_text` | FS_BODY | 2 | `ui/notes.rs:594, 598` | Body 正文 28px | 低（已改度量/常量） |
| 笔记/查词 | `render_note_editor` | `ui_draw_text` | FS_MENU | 1 | `ui/notes.rs:584` | Body 正文 28px | 低（已改度量/常量） |
| 笔记/查词 | `render_notes_page` | `draw_bottom_info` | FS_MENU | 1 | `ui/notes.rs:668` | Caption 标签/页码 16px | 低 |
| 笔记/查词 | `render_notes_page` | `draw_button` | FS_BODY | 3 | `ui/notes.rs:664, 665, 666` | Control 控件 28px | 低 |
| 笔记/查词 | `render_notes_page` | `draw_button` | FS_MENU | 2 | `ui/notes.rs:643, 645` | Control 控件 28px | 中（24/30→28 需截图） |
| 笔记/查词 | `render_notes_page` | `draw_text` | FS_AUX | 3 | `ui/notes.rs:653, 659, 660` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `render_notes_page` | `draw_text_box_centered` | FS_SUBHEAD | 1 | `ui/notes.rs:662` | Body 正文 28px | 中（24/30→28 需截图） |
| 笔记/查词 | `render_notes_page` | `ui_draw_text` | FS_MENU | 1 | `ui/notes.rs:656` | Body 正文 28px | 中（24/30→28 需截图） |
| 笔记/查词 | `render_notes_page` | `ui_draw_text` | FS_MENU | 1 | `ui/notes.rs:658` | Secondary 辅助 20px | 低 |
| 笔记/查词 | `render_selection_toolbar` | `draw_text` | FS_AUX | 1 | `ui/notes.rs:562` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_selection_toolbar` | `draw_text` | FS_MENU | 1 | `ui/notes.rs:547` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 笔记/查词 | `render_selection_toolbar` | `draw_text_box_centered` | FS_MENU | 1 | `ui/notes.rs:557` | Control 控件 28px | 中（固定高度/宽度需截图） |
| OPDS 书库 | `opds_row` | `draw_text` | FS_MENU | 1 | `ui/opds.rs:596` | Body 正文 28px | 中（固定高度/宽度需截图） |
| OPDS 书库 | `opds_row` | `ui_draw_text` | FS_AUX | 1 | `ui/opds.rs:605` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| OPDS 书库 | `opds_row` | `ui_draw_text` | FS_MENU | 1 | `ui/opds.rs:601` | Body 正文 28px | 中（固定高度/宽度需截图） |
| OPDS 书库 | `render_opds_guide` | `draw_button` | FS_SUBHEAD | 1 | `ui/opds.rs:582` | Control 控件 28px | 中（24/30→28 需截图） |
| OPDS 书库 | `render_opds_guide` | `draw_text` | FS_SECTION | 1 | `ui/opds.rs:580` | Title 标题 40px | 中（大字号合并，需截图） |
| OPDS 书库 | `render_opds_guide` | `ui_draw_text_centered` | FS_AUX | 1 | `ui/opds.rs:583` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_guide` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/opds.rs:581` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_guide` | `ui_draw_text_ink` | 数字 72 | 1 | `ui/opds.rs:577` | Display 特大展示 56px | 中（大字号合并，需截图） |
| OPDS 书库 | `render_opds_lib` | `draw_bottom_info` | FS_MENU | 2 | `ui/opds.rs:901, 908` | Caption 标签/页码 16px | 低 |
| OPDS 书库 | `render_opds_lib` | `draw_button` | FS_MENU | 11 | `ui/opds.rs:817, 818, 825, 882, 893, 897 …+5` | Control 控件 28px | 中（24/30→28 需截图） |
| OPDS 书库 | `render_opds_lib` | `draw_text` | FS_MENU | 1 | `ui/opds.rs:879` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_input_text` | FS_BODY | 2 | `ui/opds.rs:792, 796` | Control 控件 28px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text` | FS_AUX | 1 | `ui/opds.rs:823` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text` | FS_ITEM | 1 | `ui/opds.rs:867` | ItemTitle 列表主标题 32px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text` | FS_MENU | 1 | `ui/opds.rs:873` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text_centered` | FS_DIALOG | 1 | `ui/opds.rs:830` | Title 标题 40px | 中（大字号合并，需截图） |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/opds.rs:832` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/opds.rs:791, 799` | Body 正文 28px | 低 |
| OPDS 书库 | `render_opds_lib` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/opds.rs:802` | Control 控件 28px | 中（24/30→28 需截图） |
| OPDS 书库 | `render_opds_settings` | `draw_button` | FS_BODY | 2 | `ui/opds.rs:679, 680` | Control 控件 28px | 低 |
| OPDS 书库 | `render_opds_settings` | `draw_text` | FS_DIALOG | 1 | `ui/opds.rs:624` | Title 标题 40px | 中（大字号合并，需截图） |
| OPDS 书库 | `render_opds_settings` | `draw_text` | FS_MENU | 2 | `ui/opds.rs:617, 626` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_settings` | `draw_text` | FS_TITLE | 1 | `ui/opds.rs:614` | Title 标题 40px | 中（大字号合并，需截图） |
| OPDS 书库 | `render_opds_settings` | `ui_draw_text` | FS_AUX | 3 | `ui/opds.rs:670, 671, 672` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_settings` | `ui_draw_text` | FS_MENU | 1 | `ui/opds.rs:641` | Secondary 辅助 20px | 低 |
| OPDS 书库 | `render_opds_settings` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/opds.rs:676` | Secondary 辅助 20px | 低 |
| 网络代理设置 | `draw_proxy_line_card` | `draw_centered_text` | FS_AUX | 3 | `ui/proxy.rs:68, 72, 76` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 网络代理设置 | `draw_proxy_line_card` | `ui_draw_text` | FS_AUX | 1 | `ui/proxy.rs:89` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 网络代理设置 | `draw_proxy_line_card` | `ui_draw_text` | FS_BODY | 1 | `ui/proxy.rs:49` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 网络代理设置 | `draw_proxy_line_card` | `ui_draw_text` | FS_ITEM | 1 | `ui/proxy.rs:96` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 网络代理设置 | `draw_proxy_line_card` | `ui_draw_text` | FS_MENU | 1 | `ui/proxy.rs:95` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 网络代理设置 | `draw_proxy_section` | `ui_draw_text` | FS_AUX | 1 | `ui/proxy.rs:24` | Secondary 辅助 20px | 低 |
| 网络代理设置 | `render_proxy_settings` | `draw_text` | FS_MENU | 1 | `ui/proxy.rs:104` | Secondary 辅助 20px | 低 |
| 网络代理设置 | `render_proxy_settings` | `draw_text` | FS_TITLE | 1 | `ui/proxy.rs:101` | Title 标题 40px | 中（大字号合并，需截图） |
| 网络代理设置 | `render_proxy_settings` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/proxy.rs:204` | Control 控件 28px | 中（24/30→28 需截图） |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text` | FS_AUX | 7 | `ui/proxy.rs:111, 117, 118, 128, 159, 184 …+1` | Secondary 辅助 20px | 低 |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text` | FS_BODY | 2 | `ui/proxy.rs:150, 169` | Body 正文 28px | 低 |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text` | FS_ITEM | 1 | `ui/proxy.rs:110` | ItemTitle 列表主标题 32px | 低 |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text` | FS_MENU | 1 | `ui/proxy.rs:177` | Body 正文 28px | 中（24/30→28 需截图） |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text` | FS_SUBHEAD | 1 | `ui/proxy.rs:116` | ItemTitle 列表主标题 32px | 低 |
| 网络代理设置 | `render_proxy_settings` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/proxy.rs:201` | Secondary 辅助 20px | 低 |
| 公共组件/其他 | `draw_status_cluster` | `draw_text` | FS_BODY | 1 | `ui/reader.rs:138` | Body 正文 28px | 低 |
| 阅读器更多/设置 | `render_reader_charset` | `draw_text` | FS_TITLE | 1 | `ui/reader_more.rs:343` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器更多/设置 | `render_reader_charset` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/reader_more.rs:372` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text` | FS_AUX | 2 | `ui/reader_more.rs:350, 358` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text` | FS_MENU | 1 | `ui/reader_more.rs:346` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text` | FS_MENU | 1 | `ui/reader_more.rs:349` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text` | FS_SUBHEAD | 1 | `ui/reader_more.rs:356` | Control 控件 28px | 中（24/30→28 需截图） |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text_centered` | FS_AUX | 1 | `ui/reader_more.rs:363` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_charset` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/reader_more.rs:368` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_edit` | `draw_button` | FS_BODY | 2 | `ui/reader_more.rs:549, 550` | Control 控件 28px | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_edit` | `draw_text` | FS_TITLE | 1 | `ui/reader_more.rs:460` | Title 标题 40px | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_edit` | `draw_text` | 动态(fs) | 1 | `ui/reader_more.rs:515` | 动态(fs) | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_edit` | `draw_text_ink_left_center_y` | FS_AUX | 1 | `ui/reader_more.rs:552` | Secondary 辅助 20px | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_edit` | `ui_draw_text` | FS_MENU | 1 | `ui/reader_more.rs:463` | Secondary 辅助 20px | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_edit` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/reader_more.rs:547` | Secondary 辅助 20px | 低（已改度量/常量） |
| 阅读器更多/设置 | `render_reader_effective_replace` | `draw_button` | FS_BODY | 2 | `ui/reader_more.rs:836, 837` | Control 控件 28px | 低 |
| 阅读器更多/设置 | `render_reader_effective_replace` | `draw_text` | FS_TITLE | 1 | `ui/reader_more.rs:802` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器更多/设置 | `render_reader_effective_replace` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/reader_more.rs:843` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_effective_replace` | `ui_draw_text` | FS_AUX | 1 | `ui/reader_more.rs:830` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_effective_replace` | `ui_draw_text` | FS_BODY | 1 | `ui/reader_more.rs:832` | Body 正文 28px | 低 |
| 阅读器更多/设置 | `render_reader_effective_replace` | `ui_draw_text` | FS_MENU | 2 | `ui/reader_more.rs:805, 839` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_effective_replace` | `ui_draw_text` | FS_MENU | 1 | `ui/reader_more.rs:825` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读器更多/设置 | `render_reader_effective_replace` | `ui_draw_text_centered` | FS_BODY | 1 | `ui/reader_more.rs:812` | Body 正文 28px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `draw_button` | FS_BODY | 3 | `ui/reader_more.rs:930, 931, 936` | Control 控件 28px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `draw_text` | FS_TITLE | 1 | `ui/reader_more.rs:901` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器更多/设置 | `render_reader_log` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/reader_more.rs:938` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `ui_draw_text` | FS_AUX | 2 | `ui/reader_more.rs:908, 925` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `ui_draw_text` | FS_MENU | 2 | `ui/reader_more.rs:904, 933` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `ui_draw_text_centered` | FS_BODY | 1 | `ui/reader_more.rs:913` | Body 正文 28px | 低 |
| 阅读器更多/设置 | `render_reader_log` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/reader_more.rs:914` | Secondary 辅助 20px | 低 |
| 阅读器更多/设置 | `render_reader_more_popup` | `ui_draw_text` | FS_AUX | 1 | `ui/reader_more.rs:191` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器更多/设置 | `render_reader_more_popup` | `ui_draw_text` | FS_MENU | 2 | `ui/reader_more.rs:176, 182` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器更多/设置 | `render_reader_more_popup` | `ui_draw_text` | FS_SUBHEAD | 1 | `ui/reader_more.rs:185` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器更多/设置 | `render_reader_more_popup` | `ui_draw_text_ink` | FS_AUX | 2 | `ui/reader_more.rs:171, 172` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读记录 | `draw_rec_chip` | `draw_text_box_centered` | FS_MENU | 2 | `ui/records.rs:206, 210` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读记录 | `draw_rec_small_chip` | `draw_text_box_centered` | FS_MENU | 2 | `ui/records.rs:1267, 1271` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读记录 | `draw_rec_toggle_row` | `ui_draw_text_baseline` | FS_AUX | 1 | `ui/records.rs:1260` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读记录 | `draw_rec_toggle_row` | `ui_draw_text_baseline` | FS_MENU | 1 | `ui/records.rs:1258` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读记录 | `draw_record_style_tag` | `draw_text` | 动态(size) | 4 | `ui/records.rs:227, 230, 234, 243` | 动态(size) | 低（已改度量/常量） |
| 阅读记录 | `render_export_done` | `draw_button` | FS_BODY | 3 | `ui/records.rs:1073, 1074, 1075` | Control 控件 28px | 低 |
| 阅读记录 | `render_export_done` | `draw_text` | FS_AUX | 4 | `ui/records.rs:1045, 1058, 1066, 1070` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_export_done` | `draw_text` | FS_TITLE | 1 | `ui/records.rs:1035` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读记录 | `render_export_done` | `ui_draw_text` | FS_MENU | 1 | `ui/records.rs:1060` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_export_done` | `ui_draw_text` | FS_SECTION | 1 | `ui/records.rs:1042` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读记录 | `render_record_card` | `draw_text` | FS_AUX | 8 | `ui/records.rs:270, 289, 297, 309, 321, 323 …+2` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_record_card` | `draw_text_box_centered` | FS_AUX | 3 | `ui/records.rs:280, 306, 314` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_record_card` | `ui_draw_text` | FS_BODY | 2 | `ui/records.rs:275, 302` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_record_card` | `ui_draw_text` | FS_MENU | 2 | `ui/records.rs:267, 294` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_record_card` | `ui_draw_text` | FS_MENU | 2 | `ui/records.rs:283, 329` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_record_card` | `ui_draw_text` | FS_SUBHEAD | 1 | `ui/records.rs:316` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 阅读记录 | `render_records_backup` | `draw_button` | FS_BODY | 1 | `ui/records.rs:1246` | Control 控件 28px | 低 |
| 阅读记录 | `render_records_backup` | `draw_button` | FS_MENU | 3 | `ui/records.rs:1170, 1172, 1223` | Control 控件 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_backup` | `draw_text` | FS_AUX | 8 | `ui/records.rs:1160, 1168, 1202, 1207, 1210, 1237 …+2` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_backup` | `draw_text` | FS_MENU | 4 | `ui/records.rs:1179, 1189, 1201, 1205` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_backup` | `draw_text` | FS_MICRO | 1 | `ui/records.rs:1222` | Caption 标签/页码 16px | 低 |
| 阅读记录 | `render_records_backup` | `ui_draw_text` | FS_MENU | 1 | `ui/records.rs:1221` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_backup` | `ui_draw_text` | FS_SUBHEAD | 1 | `ui/records.rs:1166` | ItemTitle 列表主标题 32px | 低 |
| 阅读记录 | `render_records_backup` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/records.rs:1226` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_book_picker` | `draw_bottom_info` | FS_MENU | 1 | `ui/records.rs:676` | Caption 标签/页码 16px | 低 |
| 阅读记录 | `render_records_book_picker` | `draw_button` | FS_MENU | 2 | `ui/records.rs:673, 674` | Control 控件 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_book_picker` | `draw_text` | FS_AUX | 1 | `ui/records.rs:669` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_book_picker` | `draw_text` | FS_ITEM | 1 | `ui/records.rs:642` | ItemTitle 列表主标题 32px | 低 |
| 阅读记录 | `render_records_book_picker` | `draw_text` | FS_MENU | 1 | `ui/records.rs:643` | Control 控件 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_book_picker` | `draw_text` | FS_MENU | 1 | `ui/records.rs:665` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_book_picker` | `ui_draw_text` | FS_BODY | 1 | `ui/records.rs:662` | Body 正文 28px | 低 |
| 阅读记录 | `render_records_export` | `draw_button` | FS_BODY | 2 | `ui/records.rs:1029, 1031` | Control 控件 28px | 低 |
| 阅读记录 | `render_records_export` | `draw_text` | FS_AUX | 10 | `ui/records.rs:939, 960, 964, 966, 987, 996 …+4` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_export` | `draw_text` | FS_MENU | 1 | `ui/records.rs:986` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_export` | `ui_draw_text` | FS_AUX | 1 | `ui/records.rs:1019` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_export` | `ui_draw_text` | FS_MENU | 2 | `ui/records.rs:998, 1002` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_page` | `draw_bottom_info` | FS_MENU | 1 | `ui/records.rs:452` | Caption 标签/页码 16px | 低 |
| 阅读记录 | `render_records_page` | `draw_button` | FS_BODY | 6 | `ui/records.rs:443, 444, 445, 447, 449, 450` | Control 控件 28px | 低 |
| 阅读记录 | `render_records_page` | `draw_text` | FS_AUX | 2 | `ui/records.rs:377, 437` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_page` | `draw_text` | FS_MENU | 1 | `ui/records.rs:420` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_page` | `ui_draw_input_text` | FS_BODY | 1 | `ui/records.rs:387` | Control 控件 28px | 低 |
| 阅读记录 | `render_records_page` | `ui_draw_text_centered` | FS_SUBHEAD | 1 | `ui/records.rs:412` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_page` | `ui_draw_text_ink` | FS_AUX | 2 | `ui/records.rs:389, 394` | Secondary 辅助 20px | 低 |
| 阅读记录 | `render_records_page` | `ui_draw_text_ink` | FS_BODY | 1 | `ui/records.rs:392` | Body 正文 28px | 低 |
| 阅读记录 | `render_records_page` | `ui_draw_text_ink` | FS_MENU | 2 | `ui/records.rs:374, 404` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读记录 | `render_records_page` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/records.rs:384` | Secondary 辅助 20px | 低 |
| 公共组件/其他 | `cover_draw_text` | `draw_text` | 动态(size) | 2 | `ui/render.rs:575, 575` | 动态(size) | 低 |
| 公共组件/其他 | `draw_bottom_back` | `draw_button` | FS_BODY | 1 | `ui/render.rs:723` | Control 控件 28px | 低 |
| 公共组件/其他 | `draw_bottom_info` | `ui_draw_text_ink` | 动态(size) | 2 | `ui/render.rs:735, 742` | 动态(size) | 低 |
| 公共组件/其他 | `draw_button` | `draw_centered_text` | 动态(size) | 2 | `ui/render.rs:712, 716` | 动态(size) | 低 |
| 公共组件/其他 | `draw_centered_text` | `draw_text_box_centered` | 动态(size) | 1 | `ui/render.rs:161` | 动态(size) | 低 |
| 公共组件/其他 | `draw_chapter_image` | `ui_draw_text` | 动态(sz) | 1 | `ui/render.rs:704` | 动态(sz) | 低 |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text` | FS_AUX | 1 | `ui/render.rs:2724` | Secondary 辅助 20px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:2718` | Body 正文 28px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text` | 动态(afs) | 1 | `ui/render.rs:2725` | Secondary 辅助 20px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text` | 动态(ffs) | 1 | `ui/render.rs:2671` | Secondary 辅助 20px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text` | 动态(mfs) | 1 | `ui/render.rs:2667` | Body 正文 28px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text_ink` | FS_AUX | 2 | `ui/render.rs:2693, 2703` | Secondary 辅助 20px | 低（已改度量/常量） |
| 公共组件/其他 | `draw_device_info_card` | `ui_draw_text_ink` | 动态(bfs) | 1 | `ui/render.rs:2713` | Secondary 辅助 20px | 低（已改度量/常量） |
| 发现 | `draw_discover_chip` | `ui_draw_text_ink` | FS_BUTTON | 1 | `ui/render.rs:2468` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 发现 | `draw_discover_cover_placeholder` | `cover_draw_text` | 动态(author_size) | 1 | `ui/render.rs:2439` | 动态(author_size) | 低 |
| 发现 | `draw_discover_cover_placeholder` | `cover_draw_text` | 动态(title_size) | 1 | `ui/render.rs:2431` | 动态(title_size) | 低 |
| 发现 | `draw_discover_cover_placeholder` | `ui_draw_text` | 动态(wm_code) | 1 | `ui/render.rs:2419` | cover::DISCOVER 占位常量 | 低 |
| 发现 | `draw_discover_current_pill` | `draw_centered_text` | FS_MICRO | 1 | `ui/render.rs:2486` | Caption 标签/页码 16px | 低 |
| 发现 | `draw_discover_pager_btn` | `draw_centered_text` | FS_MENU | 2 | `ui/render.rs:2476, 2480` | Control 控件 28px | 中（24/30→28 需截图） |
| 发现 | `draw_discover_round_btn` | `draw_centered_text` | 动态(size) | 2 | `ui/render.rs:2446, 2450` | 动态(size) | 低 |
| 公共组件/其他 | `draw_empty_state` | `ui_draw_text_centered` | FS_BODY | 1 | `ui/render.rs:313` | Body 正文 28px | 低 |
| 公共组件/其他 | `draw_empty_state` | `ui_draw_text_centered` | FS_TITLE | 1 | `ui/render.rs:308` | Title 标题 40px | 中（大字号合并，需截图） |
| 公共组件/其他 | `draw_format_tile` | `draw_text_ink_left_center_y` | 动态(fs) | 1 | `ui/render.rs:526` | 动态(fs) | 低 |
| 公共组件/其他 | `draw_hero_btn` | `draw_text_ink_left_center_y` | FS_BUTTON | 1 | `ui/render.rs:1708` | Control 控件 28px | 低 |
| 阅读器 | `draw_layout_chip` | `draw_text` | 动态(font) | 3 | `ui/render.rs:3260, 3266, 3270` | 动态(font) | 中（固定高度/宽度需截图） |
| 阅读器 | `draw_layout_switch` | `draw_text` | 动态(font) | 1 | `ui/render.rs:3252` | 动态(font) | 低 |
| 阅读器 | `draw_layout_tall_card` | `draw_button` | FS_DIALOG | 2 | `ui/render.rs:3280, 3281` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `draw_layout_tall_card` | `draw_text` | FS_AUX | 1 | `ui/render.rs:3277` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器 | `draw_layout_tall_card` | `draw_text` | FS_BODY | 1 | `ui/render.rs:3279` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 公共组件/其他 | `draw_plain_cover` | `cover_draw_text` | 动态(author_size) | 1 | `ui/render.rs:652` | 动态(author_size) | 低 |
| 公共组件/其他 | `draw_plain_cover` | `cover_draw_text` | 动态(title_size) | 2 | `ui/render.rs:619, 639` | 动态(title_size) | 低 |
| 公共组件/其他 | `draw_plain_cover` | `cover_draw_text` | 动态(wm_size) | 2 | `ui/render.rs:610, 631` | 动态(wm_size) | 低 |
| 阅读器 | `draw_reader_tip` | `draw_text` | 动态(size) | 2 | `ui/render.rs:3429, 3436` | 动态(size) | 低 |
| 设置 | `draw_settings_row` | `draw_button` | FS_BODY | 4 | `ui/render.rs:2611, 2612, 2619, 2620` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 设置 | `draw_settings_row` | `draw_text` | FS_SUBHEAD | 1 | `ui/render.rs:2623` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 设置 | `draw_settings_row` | `ui_draw_text_baseline` | FS_AUX | 1 | `ui/render.rs:2607` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置 | `draw_settings_row` | `ui_draw_text_baseline` | FS_MENU | 1 | `ui/render.rs:2606` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 公共组件/其他 | `draw_sheet_row` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/render.rs:844, 846` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 公共组件/其他 | `draw_underline_sample` | `draw_text` | FS_MENU | 1 | `ui/render.rs:3293` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读器 | `render_bookmarks` | `draw_bottom_info` | FS_MENU | 1 | `ui/render.rs:3873` | Caption 标签/页码 16px | 低 |
| 阅读器 | `render_bookmarks` | `draw_button` | FS_BODY | 3 | `ui/render.rs:3863, 3870, 3871` | Control 控件 28px | 低 |
| 阅读器 | `render_bookmarks` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:3857` | ItemTitle 列表主标题 32px | 低 |
| 阅读器 | `render_bookmarks` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:3860` | Secondary 辅助 20px | 低 |
| 阅读器 | `render_bookmarks` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:3877` | Secondary 辅助 20px | 低 |
| 全局页头/导航 | `render_brand_header` | `draw_text` | FS_MENU | 1 | `ui/render.rs:761` | Secondary 辅助 20px | 低 |
| 全局页头/导航 | `render_brand_header` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:763` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover` | `draw_text_ink_left_center_y` | FS_BUTTON | 1 | `ui/render.rs:2089` | Control 控件 28px | 低 |
| 发现 | `render_discover` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/render.rs:2064` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/render.rs:2067, 2142` | Body 正文 28px | 低 |
| 发现 | `render_discover` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:2146` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover_card` | `ui_draw_text` | FS_BODY | 2 | `ui/render.rs:2368, 2374` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 发现 | `render_discover_card` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:2350` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 发现 | `render_discover_card` | `ui_draw_text` | FS_MENU | 2 | `ui/render.rs:2364, 2381` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 发现 | `render_discover_card` | `ui_draw_text_ink` | 动态(tag_font) | 1 | `ui/render.rs:2359` | 动态(tag_font) | 中（固定高度/宽度需截图） |
| 发现 | `render_discover_hero` | `draw_discover_round_btn` | FS_BUTTON | 2 | `ui/render.rs:2291, 2295` | Control 控件 28px | 低 |
| 发现 | `render_discover_hero` | `draw_text_ink_left_center_y` | 动态(tag_font) | 1 | `ui/render.rs:2248` | 动态(tag_font) | 低 |
| 发现 | `render_discover_hero` | `ui_draw_text` | FS_BODY | 3 | `ui/render.rs:2273, 2278, 2284` | Body 正文 28px | 低 |
| 发现 | `render_discover_hero` | `ui_draw_text` | FS_HERO | 1 | `ui/render.rs:2265` | Title 标题 40px | 中（大字号合并，需截图） |
| 发现 | `render_discover_hero` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:2302` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover_hero` | `ui_draw_text_ink` | 动态(tag_font) | 1 | `ui/render.rs:2259` | 动态(tag_font) | 低 |
| 发现 | `render_discover_picker` | `draw_bottom_info` | FS_BODY | 1 | `ui/render.rs:2572` | Body 正文 28px | 低 |
| 发现 | `render_discover_picker` | `draw_button` | FS_BODY | 1 | `ui/render.rs:2568` | Control 控件 28px | 低 |
| 发现 | `render_discover_picker` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/render.rs:2512` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover_picker` | `draw_text_ink_left_center_y` | FS_TITLE | 1 | `ui/render.rs:2510` | Title 标题 40px | 中（大字号合并，需截图） |
| 发现 | `render_discover_picker` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:2541` | ItemTitle 列表主标题 32px | 低 |
| 发现 | `render_discover_picker` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:2544` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover_picker` | `ui_draw_text_centered` | FS_TITLE | 1 | `ui/render.rs:2565` | Title 标题 40px | 中（大字号合并，需截图） |
| 发现 | `render_discover_picker` | `ui_draw_text_ink` | FS_ITEM | 1 | `ui/render.rs:2559` | ItemTitle 列表主标题 32px | 低 |
| 发现 | `render_discover_section` | `draw_text_ink_left_center_y` | FS_BODY | 1 | `ui/render.rs:2322` | Body 正文 28px | 低 |
| 发现 | `render_discover_section` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/render.rs:2315` | Secondary 辅助 20px | 低 |
| 发现 | `render_discover_section` | `draw_text_ink_left_center_y` | FS_SECTION | 1 | `ui/render.rs:2313` | Title 标题 40px | 中（大字号合并，需截图） |
| 发现 | `render_explore` | `draw_button` | FS_BODY | 2 | `ui/render.rs:3642, 3675` | Control 控件 28px | 低 |
| 发现 | `render_explore` | `draw_button` | FS_BUTTON | 4 | `ui/render.rs:3643, 3644, 3676, 3677` | Control 控件 28px | 低 |
| 发现 | `render_explore` | `ui_draw_text` | FS_ITEM | 2 | `ui/render.rs:3639, 3670` | ItemTitle 列表主标题 32px | 低 |
| 发现 | `render_explore` | `ui_draw_text` | FS_MENU | 2 | `ui/render.rs:3671, 3672` | Secondary 辅助 20px | 低 |
| 发现 | `render_explore` | `ui_draw_text_centered` | FS_MENU | 2 | `ui/render.rs:3647, 3680` | Secondary 辅助 20px | 低 |
| 全局页头/导航 | `render_header_ex` | `draw_text` | FS_TITLE | 1 | `ui/render.rs:774` | Title 标题 40px | 中（大字号合并，需截图） |
| 全局页头/导航 | `render_header_ex` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:784` | Secondary 辅助 20px | 低 |
| 全局页头/导航 | `render_header_ex` | `ui_draw_text` | FS_TITLE | 1 | `ui/render.rs:776` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器 | `render_layout_panel` | `draw_button` | FS_BODY | 1 | `ui/render.rs:3447` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_button` | FS_BUTTON | 3 | `ui/render.rs:3479, 3480, 3617` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_button` | FS_MENU | 1 | `ui/render.rs:3516` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_centered_text` | FS_AUX | 1 | `ui/render.rs:3591` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_centered_text` | FS_MENU | 2 | `ui/render.rs:3454, 3458` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_AUX | 14 | `ui/render.rs:3463, 3476, 3511, 3529, 3543, 3548 …+8` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_BODY | 2 | `ui/render.rs:3571, 3584` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_MENU | 1 | `ui/render.rs:3446` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_MENU | 1 | `ui/render.rs:3478` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_MENU | 1 | `ui/render.rs:3608` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_MICRO | 1 | `ui/render.rs:3597` | Caption 标签/页码 16px | 低 |
| 阅读器 | `render_layout_panel` | `draw_text` | FS_TITLE | 1 | `ui/render.rs:3444` | Title 标题 40px | 中（大字号合并，需截图） |
| 本地书库 | `render_library` | `draw_button` | FS_BUTTON | 8 | `ui/render.rs:1954, 1962, 1965, 2031, 2032, 2040 …+2` | Control 控件 28px | 低 |
| 本地书库 | `render_library` | `draw_centered_text` | FS_MENU | 2 | `ui/render.rs:2019, 2023` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library` | `draw_text` | FS_MENU | 2 | `ui/render.rs:2010, 2047` | Secondary 辅助 20px | 低 |
| 本地书库 | `render_library` | `draw_text` | FS_MENU | 2 | `ui/render.rs:2044, 2045` | Control 控件 28px | 中（24/30→28 需截图） |
| 本地书库 | `render_library` | `ui_draw_text` | FS_BODY | 2 | `ui/render.rs:1971, 2034` | Body 正文 28px | 低 |
| 本地书库 | `render_library` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:2008` | ItemTitle 列表主标题 32px | 低 |
| 全局页头/导航 | `render_nav` | `draw_text_ink_left_center_y` | 动态(label_size) | 1 | `ui/render.rs:816` | 动态(label_size) | 低 |
| 阅读器 | `render_reader` | `draw_button` | FS_BODY | 1 | `ui/render.rs:3134` | Control 控件 28px | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_button` | FS_SECTION | 2 | `ui/render.rs:3132, 3133` | Control 控件 28px | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_centered_text` | FS_ITEM | 1 | `ui/render.rs:3024` | ItemTitle 列表主标题 32px | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_centered_text` | 动态(sz) | 1 | `ui/render.rs:3143` | 动态(sz) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_reader_tip` | 动态(fsize) | 3 | `ui/render.rs:3178, 3181, 3185` | 动态(fsize) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_reader_tip` | 动态(hsize) | 3 | `ui/render.rs:3049, 3052, 3057` | 动态(hsize) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_reading_line` | 动态(size) | 2 | `ui/render.rs:2982, 3001` | 动态(size) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_reading_line` | 动态(ts) | 1 | `ui/render.rs:2953` | 动态(ts) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_text` | 动态(fsize) | 1 | `ui/render.rs:3078` | 动态(fsize) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/render.rs:3114` | Body 正文 28px | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/render.rs:3115` | Secondary 辅助 20px | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `draw_text_ink_left_center_y` | 动态(lsize) | 1 | `ui/render.rs:3098` | 动态(lsize) | 低（已改度量/常量） |
| 阅读器 | `render_reader` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:3199` | Body 正文 28px | 低（已改度量/常量） |
| 阅读器 | `render_reader_search` | `draw_bottom_info` | FS_MENU | 1 | `ui/render.rs:3828` | Caption 标签/页码 16px | 低 |
| 阅读器 | `render_reader_search` | `draw_button` | FS_BODY | 3 | `ui/render.rs:3801, 3825, 3826` | Control 控件 28px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_input_text` | FS_ITEM | 2 | `ui/render.rs:3789, 3793` | ItemTitle 列表主标题 32px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text` | FS_BODY | 1 | `ui/render.rs:3817` | Body 正文 28px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:3819` | Secondary 辅助 20px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text_centered` | FS_ITEM | 1 | `ui/render.rs:3808` | ItemTitle 列表主标题 32px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text_ink` | FS_AUX | 1 | `ui/render.rs:3798` | Secondary 辅助 20px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text_ink` | FS_ITEM | 1 | `ui/render.rs:3796` | ItemTitle 列表主标题 32px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:3832` | Secondary 辅助 20px | 低 |
| 阅读器 | `render_reader_search` | `ui_draw_text_ink` | FS_SUBHEAD | 1 | `ui/render.rs:3788` | Control 控件 28px | 中（24/30→28 需截图） |
| 设置 | `render_settings` | `draw_button` | FS_MENU | 2 | `ui/render.rs:2731, 2846` | Control 控件 28px | 中（24/30→28 需截图） |
| 设置 | `render_settings` | `ui_draw_text` | FS_AUX | 7 | `ui/render.rs:2738, 2755, 2768, 2813, 2821, 2832 …+1` | Secondary 辅助 20px | 低 |
| 设置 | `render_settings` | `ui_draw_text_baseline` | FS_MENU | 1 | `ui/render.rs:2762` | Body 正文 28px | 中（24/30→28 需截图） |
| 设置 | `render_settings` | `ui_draw_text_baseline` | FS_MENU | 1 | `ui/render.rs:2763` | Secondary 辅助 20px | 低 |
| 设置 | `render_settings` | `ui_draw_text_ink` | FS_MENU | 2 | `ui/render.rs:2799, 2842` | Body 正文 28px | 中（24/30→28 需截图） |
| 设置 | `render_settings` | `ui_draw_text_ink` | 动态(chev_fs) | 1 | `ui/render.rs:2802` | 动态(chev_fs) | 低 |
| 书架/书库切换 | `render_shelf` | `draw_centered_text` | FS_BUTTON | 2 | `ui/render.rs:1611, 1615` | Control 控件 28px | 低 |
| 书架/书库切换 | `render_shelf` | `draw_text` | FS_MENU | 2 | `ui/render.rs:1653, 1660` | Caption 标签/页码 16px | 低 |
| 书架/书库切换 | `render_shelf` | `draw_text` | FS_SECTION | 1 | `ui/render.rs:1647` | Title 标题 40px | 中（大字号合并，需截图） |
| 书架/书库切换 | `render_shelf` | `draw_text_box_centered` | FS_BODY | 1 | `ui/render.rs:1665` | Body 正文 28px | 低 |
| 书架/书库切换 | `render_shelf` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:1683` | Caption 标签/页码 16px | 低 |
| 书架/书库切换 | `render_shelf_card` | `ui_draw_text_ink` | FS_AUX | 2 | `ui/render.rs:496, 498` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_card` | `ui_draw_text_ink` | FS_BODY | 1 | `ui/render.rs:492` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_hero` | `draw_text` | FS_MENU | 1 | `ui/render.rs:1762` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_hero` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:1759` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_hero` | `ui_draw_text_ink` | 动态(title_size) | 1 | `ui/render.rs:1754` | 动态(title_size) | 低 |
| 书架/书库切换 | `render_shelf_lib` | `draw_bottom_info` | FS_MENU | 2 | `ui/render.rs:1129, 1136` | Caption 标签/页码 16px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `draw_button` | FS_MENU | 12 | `ui/render.rs:1004, 1012, 1014, 1109, 1120, 1121 …+6` | Control 控件 28px | 中（24/30→28 需截图） |
| 书架/书库切换 | `render_shelf_lib` | `draw_text` | FS_MENU | 1 | `ui/render.rs:1096` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_input_text` | FS_BODY | 2 | `ui/render.rs:988, 993` | Control 控件 28px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:1074` | ItemTitle 列表主标题 32px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:1090` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_centered` | FS_DIALOG | 1 | `ui/render.rs:1019` | Title 标题 40px | 中（大字号合并，需截图） |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | FS_AUX | 2 | `ui/render.rs:877, 1105` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/render.rs:986, 996` | Body 正文 28px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:873` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/render.rs:999` | Control 控件 28px | 中（24/30→28 需截图） |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | FS_MICRO | 2 | `ui/render.rs:1062, 1066` | Caption 标签/页码 16px | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | 动态(count_fs) | 1 | `ui/render.rs:944` | 动态(count_fs) | 低 |
| 书架/书库切换 | `render_shelf_lib` | `ui_draw_text_ink` | 动态(fs) | 1 | `ui/render.rs:933` | 动态(fs) | 低 |
| 书架/书库切换 | `render_shelf_list` | `draw_text` | FS_BODY | 1 | `ui/render.rs:1821` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_list` | `draw_text` | FS_MENU | 1 | `ui/render.rs:1825` | Caption 标签/页码 16px | 低 |
| 书架/书库切换 | `render_shelf_list` | `ui_draw_text` | FS_ITEM | 1 | `ui/render.rs:1810` | ItemTitle 列表主标题 32px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_list` | `ui_draw_text` | FS_MENU | 1 | `ui/render.rs:1814` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_menu` | `draw_text` | FS_BODY | 1 | `ui/render.rs:1849` | Body 正文 28px | 低 |
| 书架/书库切换 | `render_shelf_menu` | `draw_text` | FS_MENU | 1 | `ui/render.rs:1851` | Secondary 辅助 20px | 低 |
| 书架/书库切换 | `render_shelf_quick_cards` | `draw_text` | FS_SECTION | 1 | `ui/render.rs:1795` | Title 标题 40px | 中（大字号合并，需截图） |
| 书架/书库切换 | `render_shelf_quick_cards` | `draw_text` | 动态(sub_size) | 1 | `ui/render.rs:1797` | 动态(sub_size) | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_sheet` | `draw_button` | FS_MENU | 1 | `ui/render.rs:1453` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 书架/书库切换 | `render_shelf_sheet` | `ui_draw_text` | FS_DIALOG | 1 | `ui/render.rs:1452` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器 | `render_sim_panel` | `draw_button` | FS_BODY | 1 | `ui/render.rs:3757` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `draw_button` | FS_BUTTON | 1 | `ui/render.rs:3778` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `draw_button` | FS_SECTION | 4 | `ui/render.rs:3760, 3764, 3766, 3770` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `draw_text` | FS_BODY | 3 | `ui/render.rs:3756, 3759, 3765` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `draw_text` | FS_MENU | 1 | `ui/render.rs:3755` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `draw_text` | FS_TITLE | 1 | `ui/render.rs:3754` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器 | `render_sim_panel` | `draw_text_ink_left_center_y` | FS_BODY | 2 | `ui/render.rs:3763, 3769` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_sim_panel` | `ui_draw_text` | FS_BODY | 1 | `ui/render.rs:3777` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 阅读器 | `render_toc` | `draw_bottom_info` | FS_BODY | 1 | `ui/render.rs:3737` | Body 正文 28px | 低 |
| 阅读器 | `render_toc` | `draw_button` | FS_BODY | 1 | `ui/render.rs:3740` | Control 控件 28px | 低 |
| 阅读器 | `render_toc` | `draw_centered_text` | FS_BODY | 1 | `ui/render.rs:3744` | Control 控件 28px | 低 |
| 阅读器 | `render_toc` | `draw_centered_text` | FS_MICRO | 1 | `ui/render.rs:3725` | Caption 标签/页码 16px | 低 |
| 阅读器 | `render_toc` | `draw_text_box_centered` | FS_TITLE | 1 | `ui/render.rs:3702` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器 | `render_toc` | `draw_text_ink_left_center_y` | FS_DIALOG | 1 | `ui/render.rs:3695` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读器 | `render_toc` | `draw_text_ink_left_center_y` | FS_MENU | 2 | `ui/render.rs:3698, 3717` | Secondary 辅助 20px | 低 |
| 阅读器 | `render_toc` | `ui_draw_text_ink` | FS_ITEM | 1 | `ui/render.rs:3719` | ItemTitle 列表主标题 32px | 低 |
| 公共组件/其他 | `ui_draw_input_text` | `draw_text_left_center_y` | 动态(size) | 1 | `ui/render.rs:244` | 动态(size) | 低 |
| 公共组件/其他 | `ui_draw_text` | `draw_text` | 动态(size) | 2 | `ui/render.rs:212, 213` | 动态(size) | 低 |
| 公共组件/其他 | `ui_draw_text_baseline` | `draw_text_baseline` | 动态(size) | 2 | `ui/render.rs:218, 219` | 动态(size) | 低 |
| 公共组件/其他 | `ui_draw_text_centered` | `draw_text_box_centered` | 动态(size) | 2 | `ui/render.rs:251, 252` | 动态(size) | 低 |
| 公共组件/其他 | `ui_draw_text_ink` | `draw_text_ink_left_center_y` | 动态(size) | 2 | `ui/render.rs:228, 229` | 动态(size) | 低 |
| 规则编辑 | `render_rule_edit` | `draw_button` | FS_BUTTON | 1 | `ui/rules.rs:348` | Control 控件 28px | 低 |
| 规则编辑 | `render_rule_edit` | `draw_text` | FS_TITLE | 1 | `ui/rules.rs:347` | Title 标题 40px | 中（大字号合并，需截图） |
| 规则编辑 | `render_rule_edit` | `ui_draw_text` | FS_AUX | 1 | `ui/rules.rs:354` | Secondary 辅助 20px | 低 |
| 规则编辑 | `render_rule_edit` | `ui_draw_text` | FS_SUBHEAD | 2 | `ui/rules.rs:359, 367` | Body 正文 28px | 中（24/30→28 需截图） |
| 规则编辑 | `render_rule_edit` | `ui_draw_text_centered` | FS_MENU | 2 | `ui/rules.rs:372, 374` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `draw_br_row` | `ui_draw_text_baseline` | FS_AUX | 1 | `ui/settings.rs:1062` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `draw_br_row` | `ui_draw_text_baseline` | FS_MENU | 2 | `ui/settings.rs:1054, 1058` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `draw_br_toggle_row` | `ui_draw_text_baseline` | FS_AUX | 1 | `ui/settings.rs:1079` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `draw_br_toggle_row` | `ui_draw_text_baseline` | FS_MENU | 1 | `ui/settings.rs:1076` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_backup_restore` | `draw_button` | FS_BODY | 2 | `ui/settings.rs:1126, 1127` | Control 控件 28px | 低 |
| 设置/字体/备份恢复 | `render_backup_restore` | `draw_text` | FS_MENU | 1 | `ui/settings.rs:1095` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_backup_restore` | `draw_text` | FS_TITLE | 1 | `ui/settings.rs:1092` | Title 标题 40px | 中（大字号合并，需截图） |
| 设置/字体/备份恢复 | `render_backup_restore` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/settings.rs:1182` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_backup_restore` | `ui_draw_text` | FS_MENU | 3 | `ui/settings.rs:1129, 1152, 1173` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_backup_restore` | `ui_draw_text_centered` | FS_BODY | 1 | `ui/settings.rs:1106` | Body 正文 28px | 低 |
| 设置/字体/备份恢复 | `render_backup_restore` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/settings.rs:1178` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_button` | FS_BODY | 2 | `ui/settings.rs:505, 506` | Control 控件 28px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_button` | FS_BUTTON | 2 | `ui/settings.rs:542, 543` | Control 控件 28px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_text` | FS_ITEM | 1 | `ui/settings.rs:530` | ItemTitle 列表主标题 32px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_text` | FS_MENU | 3 | `ui/settings.rs:504, 540, 545` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_text` | FS_MENU | 1 | `ui/settings.rs:550` | Control 控件 28px | 中（24/30→28 需截图） |
| 设置/字体/备份恢复 | `render_font_picker` | `draw_text` | FS_TITLE | 1 | `ui/settings.rs:501` | Title 标题 40px | 中（大字号合并，需截图） |
| 设置/字体/备份恢复 | `render_font_picker` | `ui_draw_text` | FS_BODY | 1 | `ui/settings.rs:548` | Body 正文 28px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `ui_draw_text` | FS_ITEM | 1 | `ui/settings.rs:536` | ItemTitle 列表主标题 32px | 低 |
| 设置/字体/备份恢复 | `render_font_picker` | `ui_draw_text` | FS_MENU | 1 | `ui/settings.rs:554` | Secondary 辅助 20px | 低 |
| 设置/字体/备份恢复 | `render_settings_panel` | `draw_button` | FS_MENU | 1 | `ui/settings.rs:962` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_AUX | 2 | `ui/settings.rs:981, 1006` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_BODY | 1 | `ui/settings.rs:978` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_DIALOG | 1 | `ui/settings.rs:961` | Title 标题 40px | 中（大字号合并，需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_HERO | 1 | `ui/settings.rs:966` | Title 标题 40px | 中（大字号合并，需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_MENU | 2 | `ui/settings.rs:968, 969` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text` | FS_MENU | 1 | `ui/settings.rs:970` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text_ink` | FS_AUX | 1 | `ui/settings.rs:1001` | Secondary 辅助 20px | 中（固定高度/宽度需截图） |
| 设置/字体/备份恢复 | `render_settings_panel` | `ui_draw_text_ink` | FS_BODY | 1 | `ui/settings.rs:996` | Body 正文 28px | 中（固定高度/宽度需截图） |
| 书源管理 | `draw_src_row_tag` | `ui_draw_text_centered` | FS_MICRO | 3 | `ui/sources.rs:557, 562, 567` | Caption 标签/页码 16px | 低 |
| 书源管理 | `draw_src_tag` | `draw_text_box_centered` | 动态(font_size) | 2 | `ui/sources.rs:541, 545` | 动态(font_size) | 低（已改度量/常量） |
| 书源管理 | `render_source_debug` | `draw_button` | FS_MENU | 3 | `ui/sources.rs:1798, 1799, 1800` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_debug` | `draw_text` | FS_MENU | 1 | `ui/sources.rs:1783` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_debug` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:1780` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_debug` | `ui_draw_input_text` | FS_BODY | 2 | `ui/sources.rs:1790, 1793` | Control 控件 28px | 低 |
| 书源管理 | `render_source_debug` | `ui_draw_text` | FS_MENU | 1 | `ui/sources.rs:1810` | Body 正文 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_debug` | `ui_draw_text_centered` | FS_BODY | 1 | `ui/sources.rs:1803` | Body 正文 28px | 低 |
| 书源管理 | `render_source_debug` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/sources.rs:1816` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_debug` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/sources.rs:1789, 1796` | Body 正文 28px | 低 |
| 书源管理 | `render_source_edit` | `draw_button` | FS_MENU | 9 | `ui/sources.rs:1393, 1394, 1412, 1416, 1444, 1445 …+3` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_edit` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:1392` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_edit` | `ui_draw_text` | FS_AUX | 1 | `ui/sources.rs:1429` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_edit` | `ui_draw_text` | FS_BODY | 1 | `ui/sources.rs:1434` | Body 正文 28px | 低 |
| 书源管理 | `render_source_edit` | `ui_draw_text` | FS_MENU | 2 | `ui/sources.rs:1431, 1443` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_edit` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/sources.rs:1439` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_groups` | `draw_bottom_info` | FS_MENU | 1 | `ui/sources.rs:1281` | Caption 标签/页码 16px | 低 |
| 书源管理 | `render_source_groups` | `draw_button` | FS_MENU | 4 | `ui/sources.rs:1259, 1276, 1282, 1283` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_groups` | `draw_text` | FS_MENU | 1 | `ui/sources.rs:1257` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_groups` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:1254` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_groups` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/sources.rs:1260` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_groups` | `ui_draw_text` | FS_ITEM | 1 | `ui/sources.rs:1273` | ItemTitle 列表主标题 32px | 低 |
| 书源管理 | `render_source_groups` | `ui_draw_text` | FS_MENU | 1 | `ui/sources.rs:1275` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_groups` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/sources.rs:1286` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_import` | `draw_button` | FS_MENU | 7 | `ui/sources.rs:1640, 1642, 1643, 1677, 1678, 1679 …+1` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_import` | `draw_src_tag` | FS_MICRO | 1 | `ui/sources.rs:1662` | Caption 标签/页码 16px | 低 |
| 书源管理 | `render_source_import` | `draw_text` | FS_MENU | 1 | `ui/sources.rs:1631` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_import` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:1628` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_import` | `ui_draw_text` | FS_ITEM | 1 | `ui/sources.rs:1660` | ItemTitle 列表主标题 32px | 低 |
| 书源管理 | `render_source_import` | `ui_draw_text` | FS_MENU | 3 | `ui/sources.rs:1664, 1666, 1675` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_import` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/sources.rs:1673` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_login` | `draw_button` | FS_MENU | 2 | `ui/sources.rs:1976, 1977` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_login` | `draw_text` | FS_MENU | 1 | `ui/sources.rs:1927` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_login` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:1924` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_login` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/sources.rs:1975` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_login` | `ui_draw_text` | FS_AUX | 3 | `ui/sources.rs:1930, 1939, 1957` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_login` | `ui_draw_text` | FS_BODY | 3 | `ui/sources.rs:1932, 1935, 1942` | Body 正文 28px | 低 |
| 书源管理 | `render_source_login` | `ui_draw_text` | FS_MENU | 2 | `ui/sources.rs:1948, 1966` | Body 正文 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_login` | `ui_draw_text` | FS_MENU | 2 | `ui/sources.rs:1955, 1960` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_login` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/sources.rs:1972` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_source_more` | `draw_button` | FS_MENU | 1 | `ui/sources.rs:898` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_source_more` | `draw_text` | FS_SECTION | 1 | `ui/sources.rs:895` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_source_sheet` | `draw_button` | FS_MENU | 9 | `ui/sources.rs:825, 828, 829, 847, 850, 851 …+3` | Control 控件 28px | 中（固定高度/宽度需截图） |
| 书源管理 | `render_source_sheet` | `draw_text` | FS_SECTION | 5 | `ui/sources.rs:823, 838, 857, 867, 877` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_sources` | `draw_button` | FS_MENU | 9 | `ui/sources.rs:696, 799, 800, 804, 805, 806 …+3` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_sources` | `draw_text` | FS_AUX | 1 | `ui/sources.rs:653` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_sources` | `draw_text` | FS_MENU | 1 | `ui/sources.rs:631` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_sources` | `draw_text` | FS_TITLE | 1 | `ui/sources.rs:620` | Title 标题 40px | 中（大字号合并，需截图） |
| 书源管理 | `render_sources` | `draw_text_ink_left_center_y` | FS_BODY | 1 | `ui/sources.rs:647` | Body 正文 28px | 低 |
| 书源管理 | `render_sources` | `draw_text_ink_left_center_y` | FS_MENU | 3 | `ui/sources.rs:650, 667, 671` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_sources` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/sources.rs:664` | Body 正文 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_sources` | `draw_text_ink_left_center_y` | FS_MENU | 1 | `ui/sources.rs:673` | Control 控件 28px | 中（24/30→28 需截图） |
| 书源管理 | `render_sources` | `ui_draw_input_text` | FS_BODY | 2 | `ui/sources.rs:682, 686` | Control 控件 28px | 低 |
| 书源管理 | `render_sources` | `ui_draw_text` | FS_AUX | 2 | `ui/sources.rs:763, 768` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_sources` | `ui_draw_text` | FS_BODY | 1 | `ui/sources.rs:732` | Body 正文 28px | 低 |
| 书源管理 | `render_sources` | `ui_draw_text_ink` | FS_AUX | 4 | `ui/sources.rs:692, 697, 790, 793` | Secondary 辅助 20px | 低 |
| 书源管理 | `render_sources` | `ui_draw_text_ink` | FS_BODY | 2 | `ui/sources.rs:681, 689` | Body 正文 28px | 低 |
| 书源管理 | `render_sources` | `ui_draw_text_ink` | FS_MENU | 1 | `ui/sources.rs:803` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读统计 | `render_stats` | `st_center` | FS_AUX | 2 | `ui/stats.rs:665, 682` | Secondary 辅助 20px | 低 |
| 阅读统计 | `render_stats` | `st_right` | FS_AUX | 4 | `ui/stats.rs:679, 723, 745, 782` | Secondary 辅助 20px | 低 |
| 阅读统计 | `render_stats` | `st_right` | FS_MICRO | 2 | `ui/stats.rs:763, 792` | Caption 标签/页码 16px | 低 |
| 阅读统计 | `render_stats` | `st_serif` | FS_BODY | 1 | `ui/stats.rs:706` | Body 正文 28px | 低 |
| 阅读统计 | `render_stats` | `st_serif` | FS_DISPLAY | 1 | `ui/stats.rs:830` | Display 特大展示 56px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_serif` | 数字 126 | 1 | `ui/stats.rs:603` | Hero 统计大数字 110px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_serif` | 数字 54 | 1 | `ui/stats.rs:674` | Display 特大展示 56px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_serif` | 数字 60 | 1 | `ui/stats.rs:742` | Display 特大展示 56px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_text` | FS_AUX | 9 | `ui/stats.rs:621, 634, 638, 642, 711, 722 …+3` | Secondary 辅助 20px | 低 |
| 阅读统计 | `render_stats` | `st_text` | FS_BODY | 6 | `ui/stats.rs:629, 675, 773, 853, 857, 860` | Body 正文 28px | 低 |
| 阅读统计 | `render_stats` | `st_text` | FS_DIALOG | 3 | `ui/stats.rs:751, 755, 816` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_text` | FS_MENU | 1 | `ui/stats.rs:737` | Body 正文 28px | 中（24/30→28 需截图） |
| 阅读统计 | `render_stats` | `st_text` | FS_MENU | 2 | `ui/stats.rs:743, 766` | Secondary 辅助 20px | 低 |
| 阅读统计 | `render_stats` | `st_text` | FS_MICRO | 2 | `ui/stats.rs:811, 826` | Caption 标签/页码 16px | 低 |
| 阅读统计 | `render_stats` | `st_text` | FS_SECTION | 1 | `ui/stats.rs:619` | Title 标题 40px | 中（大字号合并，需截图） |
| 阅读统计 | `render_stats` | `st_tracked` | FS_AUX | 8 | `ui/stats.rs:602, 609, 617, 749, 753, 762 …+2` | Secondary 辅助 20px | 低 |
| 阅读统计 | `render_stats` | `st_tracked` | FS_MICRO | 3 | `ui/stats.rs:630, 677, 726` | Caption 标签/页码 16px | 低 |
| 阅读统计 | `st_center` | `st_text` | 动态(size) | 1 | `ui/stats.rs:454` | 动态(size) | 低 |
| 阅读统计 | `st_right` | `st_text` | 动态(size) | 1 | `ui/stats.rs:459` | 动态(size) | 低 |
| 阅读统计 | `st_serif` | `draw_text` | 动态(raw) | 1 | `ui/stats.rs:506` | 动态(size) | 低 |
| 阅读统计 | `st_serif` | `st_text` | 动态(size) | 1 | `ui/stats.rs:509` | 动态(size) | 低 |
| 阅读统计 | `st_text` | `draw_text` | 动态(raw) | 2 | `ui/stats.rs:435, 438` | 动态(size) | 低 |
| 阅读统计 | `st_tracked` | `draw_text` | 动态(raw) | 1 | `ui/stats.rs:469` | 动态(size) | 低 |
| 检查更新 | `render_update_section` | `draw_button` | FS_MENU | 1 | `ui/update.rs:480` | Control 控件 28px | 中（24/30→28 需截图） |
| 检查更新 | `render_update_section` | `ui_draw_text` | FS_AUX | 2 | `ui/update.rs:499, 509` | Secondary 辅助 20px | 低 |
| 检查更新 | `render_update_section` | `ui_draw_text` | FS_BODY | 1 | `ui/update.rs:405` | Body 正文 28px | 低 |
| 检查更新 | `render_update_section` | `ui_draw_text` | FS_MENU | 2 | `ui/update.rs:484, 507` | Body 正文 28px | 中（24/30→28 需截图） |
| 检查更新 | `render_update_section` | `ui_draw_text_centered` | FS_AUX | 4 | `ui/update.rs:517, 521, 525, 529` | Secondary 辅助 20px | 低 |
| 检查更新 | `render_update_section` | `ui_draw_text_centered` | FS_MENU | 1 | `ui/update.rs:478` | Control 控件 28px | 中（24/30→28 需截图） |

## 5. 动态字号单独说明

改造后动态调用点 89 处（改造前 97 处），分为：

1. **公共包装函数透传**：`draw.rs` 的 `draw_text*`、`ui/render.rs` 的 `ui_draw_text*`/`draw_button`/`draw_centered_text`/`draw_bottom_info`/`cover_draw_text`、`filemanage.rs` 的 `fm_*`、`stats.rs` 的 `st_*`、`feedback.rs` 的 `fb_btn`、`records.rs::draw_record_style_tag`、`notes.rs::draw_style_sample` 等。这些调用点本身不产生独立字号，真实字号由调用侧传入的语义 token 决定，已在全量表中按调用侧统计。
2. **封面美术固定字号**：`draw_plain_cover` / `draw_format_tile` / `draw_discover_cover_placeholder` 通过 `typography::cover::*` 常量 + `cover_size()` 固定为标准档物理尺寸，不随 5 档缩放。发现页占位水印按封面宽度比例 `DISCOVER_WATERMARK_RATIO=0.54` 动态计算，属于封面美术比例，不是 UI 字号。
3. **IME 候选字**：`keyboard.rs::cand_font_size()` 按候选词长度在 Title/ItemTitle/Body/Secondary 四个语义角色间选择，不是硬编码数字。
4. **正文/PDF 内容字号**：`render_reader` 的 `hsize`/`fsize` 来自 `ReadConfig::header_size()/footer_size()`，`render_reader_edit` 的编辑正文使用 ItemTitle 语义角色 + 实际行度量，属于正文内容缩放，与 UI 字号档位解耦。
5. **阅读器工具栏/亮度条/自动翻页**：`lsize=FS_BODY`、亮度行 `FS_BODY`、提示气泡 `FS_SECONDARY`（高度按 `line_box` 动态计算）。

## 6. 修改文件与验证

- 全局字体模块：`legado-kindle-rs/src/typography.rs`（8 语义角色、5 档位、`cover` 固定字号常量、访问函数与测试）
- 调用点统一：24 个 UI/绘制源文件，共 1311 处 token/字号替换；移除 `stats.rs` / `filemanage.rs` 的 `STANDARD_SCALE` 除法 hack；设备卡移除循环缩字号改为固定角色 + 省略；样式标签/示例/提示气泡/排版面板/候选字/封面占位全部改度量或语义角色。
- 自动化测试：`python tools/wt.py test pdf-poc` → legado-parse + legado-kindle-rs 共 **151 passed, 0 failed**（含字体度量、5 档位布局、封面固定物理尺寸、字号持久化、`stats_header_columns_and_settings_exit_fit_all_tiers` 5 档布局断言与 `dump_typography_tier_snapshots` 70 张自动快照）。
- 构建：`python tools/wt.py build pdf-poc` 成功（ARM 交叉编译），部署 md5 `65c65e3eaec416f5510b0296979658d0`。
- 自动快照：`LEGADO_TYPO_SHOT=/tmp/typoshots cargo test --release dump_typography_tier_snapshots -- --nocapture` 生成 14 画面 × 5 档 = 70 张 PGM（未设置环境变量时 no-op）。
- 真机验收（10.0.0.147 / KPW6 1272×1696）：5 档位逐档运行脚本切换并校验 config.json 的 `ui_font_tier=0..4`，共 25 张截图（设置/统计/文件管理/书架/书籍操作），确认无裁切、重叠、按钮截断；已清理 `/mnt/us/pdf-check` / `/tmp/lk-check` 并 `wt.py krun` 恢复正式应用，`preventScreenSaver=0`。

## 7. 布局修复与尚未解决的问题

- 已修复并验证：统计页年份/箭头/三列/底栏日期动态避让；设置页「退出软件」按钮按实测文字宽度 +40、高度按 `line_box` +20，5 档完整显示；服务卡空间不足时依次隐藏引导箭头、连接图标，保留完整服务名；字号档位 chip 按实测文字宽度右对齐布局；文件管理标签/行高、书架列表/续读卡、书籍操作弹窗、记录筛选胶囊、笔记底栏按钮、排版面板、输入法候选格宽度均按度量修正，5 档自动快照与真机截图确认。
- 真机已知取舍：设置页设备信息卡固定 104px 高度，XLarge 档下机型名「Kindle Paperwhite 6」按可用宽度省略为「Kindle Paperw…」（不缩小字号；如需完整显示需增高该卡片）；长书名/长文件名在卡片/列表中以省略号收尾，属于非关键文字省略。
- 真机尚未逐页截图覆盖：阅读器正文页与更多菜单/排版面板/字体选择/亮度条/选区工具条/查词/笔记编辑、词典弹层、书源/网络/规则/记录/笔记/发现/备份恢复/代理/反馈/分类/文件选择/更新等页面仅在自动快照（子集字体）中验证过布局，需在完整字体真机上抽查；横竖屏旋转后的布局未逐档截图。
- 剩余动态字号：正文/PDF 字号仍由 `ReadConfig::header_size()/footer_size()` 等配置驱动，与 UI 字号档位分离；切档不触发 PDF/正文重排版。

## 8. 旧字号 → 新语义角色速查

```
Display 56   = 品牌/引导大字母/统计大数字（原 FS_DISPLAY 56、72、80、54、60）
Hero    110  = 统计页年份（逻辑 110；标准档 ×1.15≈126px，保留原 126 视觉）
Title   40   = 页面/弹窗/分区标题（原 FS_TITLE 44、FS_HERO 40、FS_SECTION 36、FS_DIALOG 34）
ItemTitle 32 = 书名/列表主标题（原 FS_ITEM 32）
Body    28   = 正文/设置项/表单标签（原 FS_BODY 28 + 部分 FS_MENU 24）
Control 28   = 按钮/菜单/输入框/键盘按键（原 FS_BUTTON 32、FS_BODY 28 按钮、FS_MENU 24 按钮、FS_SUBHEAD 30）
Secondary 20 = 作者/注释/辅助说明（原 FS_AUX 20 + 灰色 FS_MENU 24）
Caption 16   = 标签/页码/状态/角标（原 FS_MICRO 16 + 页码/状态 FS_MENU 24）
```
