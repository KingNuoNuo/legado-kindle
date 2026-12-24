# 方案 1 落地清单：飞牛书库集成进「书库」

> 对应设计稿：`design/fnreader-ui-proposals-lib.html` 方案 1（侧栏「远端书库 → 飞牛书库」分组条目）
> 范围：侧栏分组、飞牛列表、未连接引导页（含支撑的 Worker / 配置 / 设置子页入口）
> 代码基线：legado-kindle-rs（App） / legado-ipc（协议） / legado-engine（engine） / legado-core（服务）

## 0. 核心数据决策（先定这个，后面所有改动都依赖它）

- **飞牛书以普通在线书形态落进 `library.json`**：`is_online: true`、`format: "online"`、`source_url = {base}/api/m/legado`（FnReader 书源桥地址）、`book_url = {base}/api/m/legado/book?token=…&u=<b64url(bookUrl)>&s=<b64url(origin)>&n=<name>`、`cover_url = {base}/api/m/cover?token=…&url=<encoded>`、`progress.chapter = durChapterIndex`、`chapter_count = totalChapterNum`、`id = fnr_<hash(bookUrl)>`。
- **好处**：阅读（`open_book` → `BookBundle` → `Content`）、详情、目录、封面、进度、预取、离线缓存全部复用现有在线书链路，零新读路径；`source_from_json(&b.source_url)` 直接命中书源桥。
- **判定飞牛书**：`fn is_fnreader_book(&self, b: &Book) -> bool { !self.fnreader_base.is_empty() && b.source_url == format!("{}/api/m/legado", self.fnreader_base.trim_end_matches('/')) }`（不给 `Book` 加字段）。
- **书库「全部 / 分类」保持本机语义**：`shelf_lib_base()` 在 `shelf_cat_kind != 6` 时排除飞牛书；`shelf_cat_kind == 6` 时只取飞牛书。
- **在读**：飞牛书在 `self.books` 里，会自然出现在「在读」（有进度且未读完），点开直接读——这是期望行为。

## 1. 侧栏分组（远端书库 → 飞牛书库）

| 文件 | 函数 / 位置 | 改动 |
| --- | --- | --- |
| `legado-kindle-rs/src/ui.rs` | `shelf_sidebar_items()`（约 L1988） | 末尾追加：分隔线 `255` + 分组标题 `254「远端书库」` + 条目 `kind=6「飞牛书库」`，count 用 `self.fnreader_books_len()`（或 `self.fnreader_status` 决定显示数字 / 「未连接」）；把 `reserved` 由 82 改为 `82 + 26 + 44 + 82 = 234`，让分类循环给「远端书库」组留位，避免分类多时把该组挤出屏 |
| `legado-kindle-rs/src/ui.rs` | `shelf_lib_base()`（约 L1928） | 过滤条件加一条：`if self.shelf_cat_kind != 6 && self.is_fnreader_book(b) { return false; }`（保持「全部 / 喜爱 / 收藏夹 / 分类」的本机语义与计数） |
| `legado-kindle-rs/src/ui.rs` | `shelf_lib_books()`（约 L1950） | `match self.shelf_cat_kind { 6 => { v = self.fnreader_lib_books(); } … }`：kind 6 只保留飞牛书，跳过喜爱/收藏夹/分类过滤；搜索词仍生效；排序沿用 `shelf_sort`（默认最近阅读） |
| `legado-kindle-rs/src/ui.rs` | `App` 字段（约 L706-760） | 新增飞牛状态：`fnreader_enabled: bool`、`fnreader_base: String`、`fnreader_token: String`、`fnreader_status: u8`（0 未配置 / 1 已连接 / 2 连接失败）、`fnreader_last_sync: i64`、`fnreader_error: String`、`fnreader_loading: bool`、`fnreader_books: Vec<FnReaderBook>`、`fnreader_input_field: u8`、`fnreader_test_result: String`、`fnreader_test_ok: bool`、`fnreader_back: Screen`、`fnreader_progress_on: bool`、`fnreader_search_on: bool` |
| `legado-kindle-rs/src/ui.rs` | `App` 初始化（约 L1601） | 调 `self.load_fnreader_config()` 读 `{data}/fnreader.json`；`shelf_cat_kind` 仍是 `u8`（6 空闲） |
| `legado-kindle-rs/src/ui/render.rs` | `render_shelf_lib()` 侧栏循环（L603 起） | 选中判定加 `6 => self.shelf_cat_kind == 6`；`kind == 6` 且 `fnreader_status == 0` 时，右侧 count 位置改画「未连接」（22px，G_MUTED） |
| `legado-kindle-rs/src/ui/render.rs` | `tap_shelf_lib()` 侧栏分支（L771 起） | 加 `6 => { self.shelf_cat_kind = 6; self.shelf_cat_name.clear(); self.shelf_page = 0; self.shelf_sheet = None; if self.fnreader_ready() && self.fnreader_books.is_empty() { self.start_fnreader_sync(); } }`（未配置时不发请求，主区自动落到引导页） |

## 2. 飞牛列表（主区：状态行 + 列表 + 底部栏）

| 文件 | 函数 / 位置 | 改动 |
| --- | --- | --- |
| `legado-kindle-rs/src/ui/fnreader.rs`（新文件） | `render_fnreader_lib(&mut self, canvas)` | 主区（x=324..1216）三块：① 状态行 y=208：`已连接 · 23 本 · 同步于 12:30` + 按钮「同步」(700,208,120,64) /「设置」(836,208,120,64) /「管理」(1056,208,160,64)；② 列表 5 行（y0=288、step 226、h=212）；③ 底部 `同步书架`(324,1436,216,80) + `第 n / m 页` + `上一页`/`下一页` |
| 同上 | `fnreader_row(&mut self, canvas, y, b: &Book)` | 复用 `draw_cover_box`（render.rs:153）+ 标题 32 / meta 24（`作者 · 飞牛书库 · 在线 · N 章`）+ 进度条 210×8 + `已读 N%` + 右侧 `已缓存 N 章`（来自 shelf 的缓存信息，可先省略）+ 星标（`draw_star_icon`，按 `b.id` 切 favorite）+「阅读」按钮（1064,y+146,132,50，实心） |
| `legado-kindle-rs/src/ui.rs` | `mod fnreader;`（L16-30 的 `mod` 列表） | 注册新模块 |
| `legado-kindle-rs/src/ui.rs` | `PendingJob`（L629） | 新增 `FnReaderShelf { started: Instant }`、`FnReaderTest { started: Instant }`、`FnReaderProgress { book_id: String, chapter: usize }` |
| `legado-kindle-rs/src/ui/online.rs` | `on_worker_result()`（L951；在 `PendingJob::NetTest` L1152 旁加分支） | `PendingJob::FnReaderShelf { .. } => self.finish_fnreader_shelf(res)`；`PendingJob::FnReaderTest { .. } => self.finish_fnreader_test(res)` |
| `legado-kindle-rs/src/ui/fnreader.rs` | `start_fnreader_sync(&mut self)` | `send_job(PendingJob::FnReaderShelf { .. }, WorkerRequest::FnReader { action: "shelf", base, token, params: json!({}), timeout: 20 }, 25s)`；置 `fnreader_loading`、清 `fnreader_error` |
| 同上 | `finish_fnreader_shelf(&mut self, res)` | 解析 `{books:[{bookUrl,name,author,origin,durChapterIndex,totalChapterNum,coverUrl?}]}` → 映射为 `Book`（见 §0）→ 与 `library.json` 按 `book_url` 合并（新增/更新，不删本地已有）；写 `fnreader.json` 的 `last_sync`；`fnreader_status = 1`；失败置 `fnreader_status = 2` + `fnreader_error`（token 无效 / 连不上飞牛书库） |
| 同上 | `fnreader_lib_books(&self) -> Vec<Book>` | 从 `self.books` 过滤 `is_fnreader_book`，应用 `shelf_search`，按 `shelf_sort` 排序（默认最近阅读 / 可按 `durChapterIndex`） |
| 同上 | `fnreader_ready(&self) -> bool`、`fnreader_source_url(&self) -> String`、`is_fnreader_book(&self, b: &Book) -> bool` | 小工具函数；`fnreader_source_url = format!("{}/api/m/legado", base.trim_end_matches('/'))` |
| 同上 | `ensure_fnreader_source(&mut self)` | 启用/同步时拉 `GET {base}/api/m/booksource?token=…`（可走现有 `WorkerRequest::HttpGet`）→ 解析书源 JSON → 按 `bookSourceUrl` 合并进 `sources.json`（复用 `save_source_list`/规范化逻辑；`enabled: true`），保证 `source_from_json(&b.source_url)` 命中 |
| `legado-kindle-rs/src/ui/render.rs` | `render_shelf_lib()` 主区（L603 起） | 在画完侧栏后加分支：`if self.shelf_cat_kind == 6 { if self.fnreader_status == 0 { self.render_fnreader_guide(canvas); } else { self.render_fnreader_lib(canvas); } return; }`（跳过原有搜索框/排序筛选行/列表/底部栏） |
| `legado-kindle-rs/src/ui/render.rs` | `tap_shelf_lib()` 主区（L771 起） | 加 `if self.shelf_cat_kind == 6 { self.tap_fnreader_lib(x, y); return; }`；`tap_fnreader_lib`：状态行按钮（同步→`start_fnreader_sync`；设置→`open_fnreader_settings`；管理→切 `shelf_manage`）；行点击 → `open_book(&b.id)`（在线书链路，含详情/目录/正文）；行内 1136..1208 → `toggle_favorite(&b.id)`；底部「同步书架」/上一页/下一页；管理模式下勾选复用 `shelf_selected`，底部「移出」只从本机书架移除（不删 FnReader） |
| `legado-kindle-rs/src/ui/fnreader.rs` | `tap_fnreader_lib(&mut self, x, y)` | 上述主区点击逻辑集中在这里 |
| `legado-kindle-rs/src/ui/fnreader.rs` | `open_fnreader_book(&mut self, b: &Book)` | 直接调现有 `open_book(&b.id)`（或 `open_detail_for_book`，按现有在线书行为）；阅读进度、预取、离线缓存全部走现有实现 |

## 3. 未连接引导页 + 设置子页入口

| 文件 | 函数 / 位置 | 改动 |
| --- | --- | --- |
| `legado-kindle-rs/src/ui/fnreader.rs`（新） | `render_fnreader_guide(&mut self, canvas)` | 主区卡片 `(324,288,892,560)`：云图标（居中 y≈346）+ 标题 36「连接飞牛书库」+ 说明 24「在 NAS 上运行 FnReader，把书架、缓存和进度带到书库」+ 实心按钮「测试并连接」(566,630,408,84) + 提示 22「也可从「我的 → 飞牛书库」进入设置子页」 |
| 同上 | `open_fnreader_settings(&mut self)` | `self.fnreader_back = self.screen`（从书库进→回 Shelf 且 `shelf_cat_kind=6`；从我的进→回 Settings）；`self.screen = Screen::FnReaderSettings`；`self.flash = true` |
| 同上 | `render_fnreader_settings(&mut self, canvas)` | 子页（设计稿 A2）：标题「飞牛书库」+ 返回（x=56 热区 68×68）；状态卡 `(56,118,1160,140)`「已连接 / FnReader 5.1.1 · 响应 42 ms / 已启用」；7 行 `(56, y, 1160, 104)`：服务器地址、访问令牌、测试连接、启用（开关）、同步书架、回传阅读进度（开关）、跨书源搜索（开关）；底部 `立即同步`(56,1560,300,84) + `完成`(956,1560,260,84)；说明两行 |
| 同上 | `tap_fnreader_settings(&mut self, x, y)` | 返回 → `self.screen = self.fnreader_back`；地址/令牌行 → `open_keyboard(KeyboardTarget::FnReaderBase / FnReaderToken)`；测试连接 → `start_fnreader_test()`；开关行 → 切 `fnreader_enabled / fnreader_progress_on / fnreader_search_on`；同步书架 / 立即同步 → `start_fnreader_sync()`；完成 → 保存 `fnreader.json` + 返回 |
| 同上 | `start_fnreader_test(&mut self)` / `finish_fnreader_test(&mut self, res)` | `WorkerRequest::FnReader { action: "info", base, token, … }`；成功写 `fnreader_status = 1`、`fnreader_test_result = "成功 · 42 ms"`、自动 `ensure_fnreader_source()` + `start_fnreader_sync()`；失败按错误映射显示（token 无效 / 连不上飞牛书库） |
| 同上 | `load_fnreader_config()` / `save_fnreader_config()` | 读写 `{data}/fnreader.json`（`{enabled, base_url, token, last_sync, report_progress, search}`），仿 `network.rs:46` `write_network_config` 的写法 |
| `legado-kindle-rs/src/ui.rs` | `Screen` 枚举（L370） | 新增 `Screen::FnReaderSettings` |
| `legado-kindle-rs/src/ui/render.rs` | `render()` 的 `match self.screen`（约 L49） | 加 `Screen::FnReaderSettings => self.render_fnreader_settings(canvas),` |
| `legado-kindle-rs/src/ui/interact.rs` | tap 分发（约 L718） | 加 `Screen::FnReaderSettings => self.tap_fnreader_settings(x, y),` |
| `legado-kindle-rs/src/ui.rs` | `KeyboardTarget`（L400） | 新增 `FnReaderBase`、`FnReaderToken`；`interact.rs` L123 的提交分发加 `FnReaderBase | FnReaderToken => self.submit_fnreader_input()`；`render.rs` L3325 键盘标题映射加两项（「服务器地址」「访问令牌」） |
| `legado-kindle-rs/src/ui/fnreader.rs` | `submit_fnreader_input(&mut self)` | 把输入写回 `fnreader_base`（校验 `http://` / `https://` 前缀）/ `fnreader_token`，清 `fnreader_test_result`，`flash` |
| `legado-kindle-rs/src/ui/render.rs` / `ui/settings.rs`（可后补） | `render_settings()` 左栏 + 第 6 张开关卡 | 融合稿 A1 的入口（`y=1056`，`h=100`）——本轮三块不含它；引导页「测试并连接」先直达 `FnReaderSettings` 子页即可 |

## 4. 支撑：Worker 协议 / core 服务 / 配置

| 文件 | 函数 / 位置 | 改动 |
| --- | --- | --- |
| `legado-ipc/src/lib.rs` | `WorkerRequest` 枚举 + `op()` | 新增 `FnReader { action: String, base: String, token: String, #[serde(default)] params: serde_json::Value, #[serde(default)] timeout: u32 }` → `"fnreader"` |
| `legado-engine/src/main.rs` | `handle()`（约 L197 的 `match op.as_str()`） | 加 `"fnreader" => { … legado_core::service::fnreader::handle(action, base, token, params, timeout) }`（补字符串参数读取 helper，如 `need_str` 已有） |
| `legado-core/src/service/fnreader.rs`（新） | `pub fn handle(action: &str, base: &str, token: &str, params: &Value, timeout: u32) -> anyhow::Result<Value>` | `info` → `GET /api/m/info`；`shelf` → `GET /api/m/shelf`；`progress` → `POST /api/m/progress`；统一 `X-Api-Token` 头、30s 超时；错误映射：401/403 → 「token 无效」，连接失败 → 「连不上飞牛书库」，409 → 「目录生成中，稍后重试」，其他非 200 → 原文截断 |
| `legado-core/src/service/mod.rs` | — | 加 `pub mod fnreader;` |
| `legado-kindle-rs/src/ui/fnreader.rs` | `report_fnreader_progress(&mut self, book: &Book, chapter: usize)`（可选，后补） | 翻章/退出时 `POST /api/m/progress {bookUrl,index,pos,title}`（节流 ≥5s，退出强制 flush）；本轮可先只做 `shelf`/`info`，进度回传作为 M2 增量 |

## 5. 建议落地顺序（每步可独立编译 + 验证）

1. **协议与 core**：`legado-ipc` 加 `WorkerRequest::FnReader` → `legado-engine` 分发 → `legado-core/src/service/fnreader.rs` 的 `info` / `shelf`（含单测：响应解析、401、连接失败）。`cargo test -p legado-core`。
2. **状态与配置**：`App` 字段 + `load/save_fnreader_config` + `PendingJob::FnReaderShelf/Test` + `on_worker_result` 两个分支 + `ensure_fnreader_source`。
3. **侧栏分组**：`shelf_sidebar_items` + `shelf_lib_base/books` + `render_shelf_lib` 侧栏循环 + `tap_shelf_lib` 的 `kind 6` 分支。
4. **未连接引导页**：`render_fnreader_guide` + `Screen::FnReaderSettings`（枚举/渲染/tap 分发）+ `render/tap/submit_fnreader_settings` + `KeyboardTarget` 两项。
5. **飞牛列表**：`render_fnreader_lib` + `fnreader_row` + `tap_fnreader_lib` + 底部栏/状态行/管理模式。
6. **联调**：FnReader 测试服务端 `http://10.0.0.4:1122`（token 在 FnReader「设置 → 手机接入」查看）；验证：未连接引导 → 测试并连接 → 自动导入书源桥 + 同步 → 侧栏「飞牛书库 23」→ 列表 → 点开阅读 → 翻章 → 进度写回 `library.json`（FnReader 端 durChapterIndex 回传作为 M2）。

## 6. 验收点

- 侧栏在「分类管理…」之后出现「远端书库 → 飞牛书库」，分类多时不被挤出屏；未配置时右侧显示「未连接」。
- 点击「飞牛书库」未配置 → 主区引导卡；「测试并连接」进设置子页；填地址+令牌测试成功 → 自动导入「飞牛书库」书源并同步列表。
- 飞牛列表 5 行/页、翻页、点「阅读」进入正文、返回书架后「在读」能看到刚读的飞牛书；书库「全部 / 分类」计数不含飞牛书。
- 关闭 FnReader 或 token 失效：状态行/列表给出明确错误，不清空本地已有缓存。

## 7. M2：阅读进度回传（已完成）

| 文件 | 函数 / 位置 | 实现 |
| --- | --- | --- |
| `legado-kindle-rs/src/ui/fnreader.rs` | `fnreader_original_book_url(bridge_url)` | 从书源桥地址的 `u=` 参数还原 FnReader 原始 bookUrl（兼容 url-safe / 标准 base64 及有无 padding） |
| 同上 | `current_reading_progress()` | 取当前 `reader` 的 (book_id, chapter, char_offset, 章标题)；不在正文页返回 None |
| 同上 | `fnreader_progress_gate(book_id, chapter, offset, force)` | 校验已配置 + `report_progress` + 飞牛书；书+章+偏移不变跳过；同书 5 秒内非强制跳过；换书立即放行；放行更新 `last_report_*` 并返回 (原始 bookUrl, base, token) |
| 同上 | `report_fnreader_progress(force)` / `report_fnreader_progress_for(…)` | 独立线程 `legado-fnreader-progress` + `worker::pooled_request`（`WorkerRequest::FnReader { action:"progress", params:{bookUrl,index,pos,title}, timeout:15 }`，外层 20s），不占 `self.pending`；失败只记日志，不改连接状态 |
| 同上 | `flush_fnreader_progress_blocking()` | 退出前同步回传（req timeout 4s、pooled 6s），不依赖后台线程 |
| `legado-kindle-rs/src/ui.rs` | `save_progress()` | 本地 `store.update_progress` 后调 `report_fnreader_progress_for(..., false)`（每 12 页定时落盘顺带回传，内部节流） |
| 同上 | `finish_open_book()` | 切书前若已有 `reader`，先 `save_progress()` + `report_fnreader_progress(true)` |
| 同上 | `on_suspend()` | `save_progress()` 后 `report_fnreader_progress(true)` |
| `legado-kindle-rs/src/ui/reader.rs` | `reader_back_to_shelf()` | `save_progress()` 后 `report_fnreader_progress(true)` |
| `legado-kindle-rs/src/ui/interact.rs` | `DialogAction::Exit` | 先 `flush_fnreader_progress_blocking()` 再 `stats_flush` / `save_progress` / 保存配置 / 退出 |

验证：构建机 `cargo test fnreader` 10 passed（新增桥地址还原往返与非法输入 2 条）；`cargo build --release --target armv7-unknown-linux-gnueabihf` 通过。

### 7.1 联调中补齐的阅读链路

- 新书 `progress.char_offset = durChapterPos`（`merge_fnreader_shelf`），首次打开接着 FnReader 上的章内位置；
- `start_fnreader_sync()`：若 `sources.json` 缺书源桥地址，先 `ensure_fnreader_source()` 补拉书源，避免换地址/清书源后打不开书；
- 首次打开无本地目录缓存的飞牛书：`open_fnreader_book()` 发 `PendingJob::BookBundle` + 新增 `BundlePurpose::OpenBook { book_id }`（`ui.rs` / `ui/online.rs`），目录落盘并刷新章节数 / 最新章节 / toc_url / 封面 / 简介后直接 `open_book()` 进入正文；有缓存时走原 `open_book()`。

### 7.2 端到端验证（210 构建机 · PW6 pw186 模拟器，Fw 5.18.6 / 1272×1696）

- 服务端：`http://10.0.0.4:1122`，FnReader 5.3.5；`/api/m/booksource` 返回单个书源对象（`bookSourceUrl = {base}/api/m/legado`）；`shelf` 实际字段含 `durChapterPos` / `durChapterTitle`，`lastChapter` 为空。
- 真实 worker（x86_64 版 legado-engine）直连验证：`fnreader.info` → 5.3.5；`shelf` → 3 本；`progress` → `{"ok":true}`；坏 token → 「飞牛书库连接校验失败：token 无效（401）」；`book_bundle` → 737 章；`content` → 3165 字。
- 模拟器 `--script` 实跑：书库 → 飞牛书库（未连接引导）→ 设置子页启用 + 测试连接（成功 · FnReader 5.3.5 · 214 ms）→ 自动导入书源 + 同步 3 本 → 飞牛列表 → 点「阅读」首次拉目录并进正文（第568章，1/28 页）→ 连续翻 12 页（13/28）触发落盘回传 → 顶栏返回书架强刷。
- 落盘：`data/library.json` 3 本（`id=fnr_*`、`source_url=…/api/m/legado`、章节数 737/22/1401、进度 chapter=439 char_offset=4192）；`data/sources.json` 含「飞牛书库」；`data/fnreader.json` `last_sync` 已更新；`cache/books/fnr_*/toc.json` 已生成。
- 服务端 `GET /api/m/shelf`：第 1 本 `durChapterPos` 由 81 更新为 4192、`durChapterTime` 更新，`durChapterIndex` 439 不变 → M2 回传闭环成立。

### 7.3 书架与「我的」页联动调整（已完成）

- 飞牛书 `format = "fnnas"`（替换原 `online`）：`merge_fnreader_shelf` 新建/更新写 `fnnas`，`book_type_label` 优先返回 `fnnas`（封面徽标 FNNAS、列表元信息 fnnas）；启动时 `load_fnreader_config` 将旧落盘的 `online` 一次性迁移为 `fnnas`。
- 「我的」页右栏：`离线缓存` 行替换为 `飞牛配置`（`Icon::Sliders`，副标题显示 已连接 · N 本 / 连接失败 / 未配置 / 已关闭），点击 `open_fnreader_settings()`，返回回到「我的」。
- 「我的」页左栏：新增第 6 张 `飞牛服务` 开关卡（y=1056，h=100），切换 `toggle_fnreader_enabled()`（写 `fnreader.json`、刷新状态与提示）。
- 修复：书库「飞牛书库」视图中状态行「同步」按钮（x 700..820, y 208..272）与通用「筛选」按钮区（x 620..850）重叠，原先会弹出筛选面板；`tap_shelf_lib` 现优先把 `shelf_cat_kind == 6` 的主区（x ≥ 300）交给 `tap_fnreader_lib`。
- 验证（210 模拟器）：我的页显示「飞牛配置」与「飞牛服务」开关（关闭时显示 已关闭，再开恢复）；飞牛列表元信息为 `fnnas`；点「同步」后仍停留列表、状态更新为「上次同步 刚刚」，不再弹筛选；「在读」封面徽标为 FNNAS。真机 10.0.0.147 已同步安装并重启（`legado-kindle` md5 7ec3d56…）。

## 8. 我的页整合 + OPDS 书库（已完成）

### 8.1 我的页配置入口整合

- 左栏采用设计稿方案 B（`design/settings-left-affordance.html/.png`）：左上概览沿用官方 app 图标；「快捷开关」为 5 条无边框列表行（标题 25/副文 18，行高 74，起始 y=552，整行只切换开关）；「服务」为 2 张深描边（G_INK）图标卡（y=978/1090，高 102，图标黑底方块「飞」/「O」+ 标题后「›」+ 状态副文），服务卡开关与上方快捷开关右对齐同一列（x=lx+lw-18-92=274，右边缘 366）；点服务卡开关只切换启用，点卡片其余区域进入对应配置子页（`open_fnreader_settings` / `open_opds_settings`）；左栏底部不再放全局按钮：`退出软件` 移到「我的」右上角（148×56，点击弹退出确认框），`清理缓存` 移到书架右上角三横菜单（菜单扩为 8 项，点击弹「清理缓存？」确认框 `DialogAction::ClearCache`，确认后执行 `settings_clear_cache`）；
- 首次开启按钮但地址/令牌（飞牛）或地址（OPDS）未配置时，自动弹出对应配置子页并提示填写；
- 删除右侧「飞牛配置」行：内容与资源回到 5 行（书源管理/规则设置/文件管理/备份与恢复/阅读统计），系统区上移（label 1072，行 1106/1216/1326）；左栏全局按钮挪到 1200/1328（高 116）；
- 侧栏长标签（OPDS 书库 + 未连接）按计数宽度截断，修复重叠。

### 8.2 OPDS 书库集成（开源 OPDS 1.2 / Atom 目录）

- `legado-core/src/service/opds.rs`：`handle(action=info|shelf|download)`；Atom XML 用 sxd-document 解析；`shelf` 从目录首页 BFS 遍历 subsection/navigation 导航（最多 24 feed、深度 4、500 本），收集 `rel^="http://opds-spec.org/acquisition"` 且类型/扩展名支持 epub/txt/html/mobi/azw3 的条目，封面取 `rel=http://opds-spec.org/image` 等；可选 HTTP Basic 认证；下载写入 `{root}/import/opds/<name>`；中文错误映射（401/403 需要用户名或密码、404、非 Atom 目录、连不上、超时）。
- 协议/引擎：`WorkerRequest::Opds { action, base, username, password, params, timeout }`（op `opds`）；`legado-engine` 分发并传入 `import/opds` 目录。
- App：`ui/opds.rs`（`opds.json` 配置、状态、`merge_opds_shelf`、列表/引导/设置子页、`open_opds_book` 下载→`prepare_import`→把章节/封面缓存迁移到 `opds_*` 书目 id→`open_book`；封面沿用飞牛策略存 `cover_url`/同款占位封面）；侧栏「远端书库」新增 `OPDS 书库`（kind 7，与飞牛书库并列）；`Screen::OpdsSettings`、`KeyboardTarget::OpdsUrl/OpdsUser/OpdsPass`、`PendingJob::OpdsShelf/OpdsTest/OpdsDownload`。
- 验证：核心单测 `opds` 6 passed（目录遍历/书目录目/封面相对路径/401 中文错误/非 Atom/下载与非法文件名）；armv7 engine/app 构建通过；210 模拟器 + 模拟 OPDS 服务（`/opds` 导航 → `books.atom` 2 本）实测：未配置引导 → OPDS 开关开启自动弹配置 → 设置地址后进入侧栏 OPDS 书库自动同步 2 本 → 点「阅读」下载 EPUB 导入并进入正文（第一章 开始）→ `library.json` 出现 `opds_*` 且 `cache/books/opds_*` 与 `import/opds/*.epub` 落盘、`opds.json.last_sync` 更新。
- 真机 10.0.0.147 已安装并重启：`legado-kindle` md5 73c4dc…、`legado-engine` md5 7f83d6…；`opds.json` 未写入，到「我的 → OPDS 服务」填写目录地址即可。

## 9. 书架长按弹窗（方案 D · 书籍操作台）+ 更换封面（已完成）

- 设计稿：`design/shelf-longpress-affordance.html/.png`（A–D 四版，按用户选择落地 D）。
- 长按书架图书（在读网格 / 书库列表 / 飞牛 / OPDS 列表均支持）：打开居中「书籍操作」面板（56,140,1160,920）；左栏封面 190×260 + 书名/作者 + 格式/章节、进度条、来源、缓存统计 +「书籍详情 ›」；右栏「阅读」继续阅读 / 更换封面 / 编辑信息，「整理与缓存」喜爱、收藏夹、分类、标记已读(未读)、清理本书缓存，「书架与文件」移出书架、删除书籍（二次确认不可恢复；本地文件同时删源文件，远程仅移书+缓存）。
- 更换封面子页（`ui/bookactions.rs` view 1）：
  - 「从网络获取封面」：自动按书名+作者依次搜索 Google Books Api（intitle/inauthor，且有 author 时无结果回退只按书名）、豆瓣读书 `/j/subject_suggest`（按标题/作者打分，封面小图路径 `/subject/s/` 升级为 `/l/` 大图）、Open Library `search.json` + `covers.openlibrary.org/b/id/<id>-L.jpg`；下载后经 `save_cover_bytes` 裁剪写入 cover.bin；失败返回中文提示（已尝试三站）。
  - 「提取原封面」：本地 EPUB 调 worker `extract_epub_cover`。
  - 「恢复默认封面」：删除 cover.bin/cover.v2 并清内存封面缓存；本地 EPUB 重新提取，其余回退占位封面。
  - 「本地图片」：扫描 `{root}/import/covers` 与 `/mnt/us/covers`（jpg/jpeg/png/webp/bmp/gif，5 行/页分页，刷新按钮），选择后经新增 worker op `cover_from_file` 写入 cover.bin。
- 编辑信息子页（view 2）：书名 / 作者两行，复用弹出键盘（`KeyboardTarget::BookTitle/BookAuthor`），保存即更新 `library.json`。
- 协议：`WorkerRequest::CoverFromFile { book_id, path }`、`CoverOnline { book_id, title, author, timeout }`；`legado-core/src/service/cover_search.rs`；引擎 op `cover_from_file` / `cover_online`。
- 验证：`cargo test --lib cover_search` 2 passed（字节大图升级、标题归一化）；x86_64 engine 实测 `三体` → Google 429 → 豆瓣读书命中并保存 cover.bin(175KB)；210 模拟器实测长按打开 D 面板、编辑信息页、更换封面页（网络取图成功「封面已更新 · 豆瓣读书」；本地 test-cover.jpg 更换成功；恢复默认回到占位封面），armv7 engine/app 构建通过；真机 10.0.0.147 已安装重启。

## 9.1 更换封面改为候选预览弹窗（已完成）

- 交互：D 面板点「更换封面」打开独立弹窗（120,130,1032,1026）：标题「选择封面」+ 刷新/关闭；3 列 × 2 行缩略图网格（210×290，每页 6 张，>6 张显示上一页/下一页）；每张标注来源（本地 · 文件名 / 豆瓣读书 / Google Books / Open Library）；底部「提取原封面」（本地 EPUB）、「恢复默认封面」与本地图片目录提示。
- 流程：打开弹窗即发 `WorkerRequest::CoverCandidates { title, author, paths, timeout }`（本地图片前 8 张路径 + 书名/作者），worker 端 `cover_search::collect_candidates` 生成 `explore-covers/<hash>.bin` 预览（hash 为 FNV-1a 16hex，本地 `local:<path>`，网络为图片 URL），App 用 `store.load_explore_cover` 渲染；加载中显示「正在搜索候选封面…」。点击候选：本地走 `CoverFromFile`、网络走 `CoverFromUrl { url, referer }`，成功后清封面缓存刷新书架并提示「封面已更换」。
- 超时收敛：各来源查询 ≤5s、单张图下载 ≤5s（Open Library 3s），同一来源首张下载失败即放弃该来源其余图片；弹窗传入 timeout=8。
- 验证：`cargo test --lib cover_search` 2 passed；210 PW6 模拟器实测《1984》弹窗显示 1 张本地 + 4 张豆瓣候选，点选本地 test-cover.jpg 后书架封面更新（375 ms），点选豆瓣白底封面同样成功（135 ms）；候选搜索耗时由 45s 降至 ~10s；armv7 app（2de8c77d…）/engine（9a8d8a08…）已安装到真机 10.0.0.147 并启动。

## 9.3 书库方案 C：来源树 + 远端分类 + 状态图标（已完成）

- 设计稿：`design/library-source-clarity-c-v3.html/.png`（方案 C 定稿：去掉主区标题与顶部来源/分类胶囊；左栏「来源」= 全部/本机/飞牛/OPDS/BookOrbit，选中本机/全部显示本机分类，选中 BookOrbit 显示服务端分类，底部固定「远程库管理」）。
- 状态：全部来源混排列表，行内来源徽标（本机 / 飞牛书库 / OPDS 书库 / BookOrbit）+ 未下载显示「下载」；本机来源按本机分类过滤（shelf_local_cat），BookOrbit 按 `shelf_remote_kind/id/name` 过滤。
- 远端分类：BookOrbit shelf 新增拉取 `GET /api/v1/collections` + 每收藏夹 `/collections/{id}/books`，并把 libraryName / series / collections / genres 写入书目；App 缓存 `{data}/bookorbit-taxonomy.json` 并生成侧栏分类（书库·名称 / 收藏夹·名称 / 系列·名称 / 作者·名称，按数量排序）。OPDS 当前仅「全部书架」单分类（目录树未接入）；飞牛仅「全部书架」。
- 连接状态图标：`draw_conn_icon`（实心云+对勾=已连接，空心云+斜杠=未连接/未配置/失败）；左栏来源行右侧（图标+本数/—）、飞牛/OPDS/BookOrbit 列表操作行（同步/设置/图标+本数/管理）、我的页远程卡片（图标+本数/—）均替代「已连接/未连接」文字。
- 验证：210 PW6 模拟器（mock BookOrbit 含主书库/科幻精选/三体）实测：全部来源混排徽标、BookOrbit 侧栏分类展开、点击「收藏夹 · 科幻精选」筛选单本、状态图标显示正常；armv7 app（a13bf7bc…）/engine（da7685cd…）已安装真机 10.0.0.147。

## 9.4 书库左栏放大 + 删除「远程库管理」+ 设置页去 logo（已完成）

- 左栏排版（`ui.rs` 常量 + `ui/render.rs` 侧栏循环）：侧栏宽 300→316（`SHELF_CAT_W=316`、`SHELF_MAIN_X=340`，筛选按钮与点击区随主区左移）；分组头 24px（计数 22px）、一级来源 32px、二级分类 26px、计数 26px、行高 42/70/60，图标 38px。
- 图标视觉放大：`draw_conn_icon` 云朵路径归一化填满 24×24 盒（等比放大 1.409 倍，对勾与斜杠同步换算），同样盒尺寸下视觉更大；所有调用点（左栏、列表状态行、我的页卡片）同步受益。
- 防重叠：侧栏标签可用宽度按「计数实际宽度 + 图标 + 间距」动态计算（一级行/二级行分别扣减），长分类名自动省略，不与计数相贴。
- 删除左下角「远程库管理」卡片（绘制与点击命中一并移除），`shelf_sidebar_items` 底部上限保持 1504。
- 远程设置页（`ui/fnreader.rs` / `ui/opds.rs` / `ui/bookorbit.rs`）：顶部状态卡去掉左侧 68×68 logo，改为服务名（34px，x=84）+ 右侧状态文字（26px，+18px 间距，失败时 G_INK）+ 详情行（24px，fit 900）；三处引导页卡片 `GX/GW` 改用 `SHELF_MAIN_X` / `SHELF_MAIN_R - SHELF_MAIN_X` 自适应。
- 验证：210 PW6 模拟器（mock BookOrbit 含主书库/科幻精选/三体）截图确认左栏各级放大、长分类名不重叠、三套设置页去 logo 后服务名与状态同行；真机 10.0.0.147 截图确认左栏（22 本、飞牛已连接、OPDS/BookOrbit 未连接空心云斜杠）与 BookOrbit 引导页对齐；armv7 app（554b8fa8…）/engine（da7685cd…）已安装真机并启动。截图：`design/library-v5-all.png`、`design/library-v5-bookorbit.png`、`design/library-v5-bookorbit-cats.png`、`design/settings-remote-v5-bookorbit.png`、`design/settings-remote-v5-fnreader.png`、`design/settings-remote-v5-opds.png`。

## 9.5 我的页「远程书库」卡片去 logo + 状态右置（已完成）

- 卡片（`ui/render.rs` `render_settings` 远程书库循环）：删除左侧 48×48 黑底图标方块与标题后的「›」，改为单行「服务名 25px + 连接状态（云图标 24px + 本数/— 20px）」整行垂直居中（`ui_draw_text_ink` 以卡片中心 y+51 对齐）；标题按「开关左侧可用宽度 − 状态宽度」动态截断。
- 布局常量：左栏宽 344→364（`lw`，render.rs / settings.rs 同步），右栏起点 408→420，左右栏间距保持 16；开关列仍与「快捷开关」严格对齐（`lx + lw - 18 - 92`）。
- 验证：210 PW6 模拟器（三张卡片均已连接）与真机 10.0.0.147（飞牛已连接 3 本，OPDS/BookOrbit 未连接显示空心云斜杠 + —）截图确认；点击卡片仍进入对应设置子页；armv7 app（e274c0c0…）/engine（da7685cd…）已安装真机并启动。截图：`design/mine-v5-device.png`、`design/mine-v5-emulator.png`。

## 9.6 我的页远程书库卡片：方案 A（去计数 + 引导箭头 + 状态云图标放大）

- 设计稿：`design/mine-remote-cards-design.html/.png`（方案 A/B/C 对比，选定方案 A）。
- 卡片（`ui/render.rs` `render_settings`）：去掉「N 本 / —」计数（`fnreader_book_count` 不再在此渲染）；名称 25px 后加「›」引导箭头（30px，G_MUTED，+6px）；连接状态云图标放大到 38px，右置紧邻开关左侧（间距 14px）；整行以卡片中心 y+51 垂直居中。标题按「图标左侧可用宽度 − 箭头宽度」动态截断。
- 布局：卡片仍 364×102、开关 92×48 右对齐（开关列与快捷开关一致，`lx + lw - 18 - 92`）；去掉计数后名称与图标之间留白充足，「OPDS 书库」「BookOrbit」均完整显示。
- 验证：210 PW6 模拟器（三张卡片均连接）与真机 10.0.0.147（飞牛已连接实心云+对勾，OPDS/BookOrbit 未连接空心云+斜杠）截图确认；armv7 app（b41e8160…）/engine（da7685cd…）已安装真机并启动。截图：`design/mine-v5-device-cards.png`（真机裁剪）、`design/mine-v5-emulator.png`。

## 9.7 我的页「快捷开关」副文本放大到 25px（与远程书库条目统一）

- `ui/render.rs` `render_settings`：快捷开关每行副文本（已关闭 / 已连接 / 已开启）由 18px 放大到 25px（G_MUTED），与标题 25px 及远程书库卡片条目 25px 同级；行高 74→88（标题 y+12、副文本 y+46、开关 y+20 居中、分隔线 y+87）；「远程书库」分组标题由 942 顺延到 1020，三张卡片起点 978→1056（间距 112 不变）。
- `ui/settings.rs` `tap_settings`：快捷开关行命中区改为 `552 + i*88`（高 88），服务卡片命中区改为 `1056 + i*112`，与渲染保持一致。
- 验证：210 PW6 模拟器确认五行开关副文本放大后排版无重叠、点新卡片位置（150,1107）仍进入飞牛书库设置页；真机 10.0.0.147 截图确认；armv7 app（e7aeb4ad…）/engine（da7685cd…）已安装真机并启动。截图：`design/mine-v6-left-column.png`。


## 9.2 弹窗上下居中 + 取消书名/作者「：」「（」截断（已完成）

- 书籍操作主面板（1160×920）与更换封面弹窗（1032×1026）改为按当前屏幕逻辑尺寸水平+垂直居中：渲染时临时给 Canvas 加逻辑平移（`ox/oy + 逻辑偏移×scale`），点击坐标在入口换算回 1272×1696 基准坐标，所有内部布局与热区保持不变；1272×1696 下主面板 y=388、更换封面弹窗 y=335。
- 取消此前「书名/作者只取：和（前的部分」规则：`legado-ipc/src/local_book.rs` 的 `clean_book_title` 仅去首尾空白、保留完整书名；`analyze_name_author` 默认分支去掉冒号截断（保留括号备注解析/作者提取）；单测更新为「三体：黑暗森林」「Book Title: Subtitle」等完整书名（legado-ipc 7 passed）。
- 验证：210 PW6 模拟器截图确认主面板与候选弹窗上下居中，新坐标点击「更换封面」（800,674）与本地候选（312,630）均命中并成功更换封面；armv7 app（c189af89…）/engine（5d8fd0d7…）已安装到真机 10.0.0.147 并启动。
