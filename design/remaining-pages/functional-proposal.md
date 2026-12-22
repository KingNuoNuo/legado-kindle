# 剩余页面统一改版：功能与交互设计提案

> 范围：书签、搜索输入、搜索结果、发现、书库、书源、设置、书籍详情/换源、替换净化。
> 本文只定义功能、状态机、数据字段、跳转、分页/刷新策略与验收标准；不规定最终像素稿，不修改生产代码。
> 基线：当前工作区 `yuedu-eink-rs`（主程序 `--version` 自报 0.3.12，与任务描述中的 0.3.11 有 1 个小版本差异，不影响本文结论）。1272×1696 墨水屏、单线程事件循环、`yuedu-worker` JSON 行协议。

---

## 0. 结论摘要（供主 Agent 快速合并）

1. **导航拓扑（对齐 UI 方案 A「墨线清单」）**：保留底部 4 项，出现在 Shelf、Library、Search、Sources、Settings 五个页面；UI 预览稿/当前文案为“书架 / 发现 / 书源 / 我的”，功能映射固定为 `0→Shelf、1→Search、2→Sources、3→Settings`（发现 tab 落地搜索页，我的 tab 落地设置页；合并时改成“搜索/设置”仅改文案/图标，不影响映射）。Library 属书架 tab 分组：保留底部导航并高亮书架，不设顶部返回，点“书架”回 Shelf。SearchResults、Explore、Bookmarks、Replace、BookDetail、Toc **无底部导航**，统一用左上角返回；UI 三段式分页条右端若放“返回/重新搜索/取消换源”等主按钮，必须与顶部返回绑定同一 handler 与目标。BookDetail 换源列表取消=回详情，详情返回=`back`。
2. **发现入口**：Explore 不是底部 tab，而是书源页某条目的下钻内容（分类→书籍）；底部“发现”tab 实际落地 Search 搜索输入页（UI 预览稿搜索页高亮“发现”）。合并文案时建议改为“搜索”以消除标签错位，但保留“发现”文案也可工作，只需在交互与验收中明确“发现 tab=搜索入口”，且 Explore 始终只从 Sources 条目进入。
3. **列表与分页**：统一由 `ListSpec`（内容区起点、行高、每页行数 `R`、底部分页/三段条）驱动渲染、点击、长按、滑动；禁止 tap 与 render 各写一套坐标。**以 UI 方案 A「墨线清单」预览稿定稿为基线**：书签 11 行×130px、搜索结果 11×130、发现分类 15×96、发现书籍 11×130、书库 8×130（含说明卡与底部导航）、书源 9×128、换源候选 11×130、替换净化 10×128；若 UI Agent 微调，必须同步回 `ListSpec` 并让 tap/longpress/render 全部跟随。所有分页列表支持左右滑动翻页（左滑下一页、右滑上一页，与书架/正文一致）；网络翻页（Explore Books）共用同一翻页入口，但 loading 时一律忽略，不重复发请求。
4. **刷新策略**：把现有 `App.flash` 从“无人消费的标记”改为**强制整屏 GC16 清理信号**（或改名 `force_clean`），由主循环在事件和 worker 回调后消费。切屏/弹窗继续由 `clean_key()` 触发全刷；列表翻页、批量启停、导入/删除、异步结果落地设 `flash=true`；单条开关、加/减按钮、提示条只局部刷新。无动画、无定时重绘、无 spinner。
5. **异步边界**：全局仍只有 1 个 worker `pending`（不新开并发）。所有回调必须按“页面/上下文 + 取消标志”判定是否落地：已离开页面的 Search/Explore/BookDetail 结果**静默丢弃**，不得再改状态或写 `message`；任何需要 worker 的按钮在 `pending` 时先提示“正在处理中，请稍候…”且不改页面状态。BookDetail 取消换源后，迟到的换源搜索结果必须丢弃（当前会重新弹出候选列表，是明确 bug）。
6. **P0**：导航拓扑、统一列表/分页与边界按钮、刷新信号生效、9 个页面的 loading/empty/error/ready 状态、上述竞态与硬编码修复、设置保留“退出程序”于页尾且确认退出、排版设置绝不回到全局设置。P1/P2 见第 5 节。

---

## 1. 共同基线

### 1.1 现状代码依据

| 主题 | 现有实现（行号为当前工作区实读） | 对本次设计的含义 |
|---|---|---|
| 屏幕与核心状态 | `ui.rs:109` `Screen`；`116` `ReaderState`；`144` `BookDetailState`；`201` `PendingJob`；`210` `App` | 现有字段尽量复用；新增只在 `App`/`BookDetailState`/`DialogAction` |
| 书签数据 | `model.rs:4` `Bookmark { chapter, char_offset, excerpt, created_at }`；`Book.bookmarks` | 不变；删除按 `(chapter,char_offset)` 定位，不按页内下标 |
| 持久化 | `storage.rs:8` `Store`：`library.json`、`config.json`、`sources.json`、`replace_rules.json`、`books/<id>/chapters.json` | 不新增持久化文件；所有新 UI 状态只存在内存 |
| 触摸手势 | `input.rs:97` `finish_press`：滑动满足 abs(dx)>140 且 abs(dx)>2×abs(dy)；点击 abs(dx)<60 且 abs(dy)<60；按住 ≥600ms 产生 `LongPress`，否则 `Tap` | 行内按钮必须排除在长按删除命中之外；不新增手势类型 |
| 键盘 | `ime.rs`：最长合法拼音前缀候选、单字候选、ASCII 直输；`ui.rs:3518` 搜索页固定键盘 | 保留现有自绘键盘方案（见 3.2 评估） |
| 发现/搜索 worker | `yuedu-worker/src/main.rs:91` `search_all`，顺序搜全部书源，最多 120 条命中；`38` `explore`（入参 page）；`44` `explore_kinds`；`69` `book_bundle`；`59` `content` | 不新增 crate/协议操作；可选给 `search_all` 增加 `truncated` 布尔 |
| 刷新 | `fb.rs:141` `present`：`clean` 全屏 GC16；非 clean 走脏矩形，局部计数/脏面积阈值自动升级全刷；`main.rs:89/326/400` 仅在 `clean_key()` 变化或阅读菜单关闭时传 `clean=true` | `App.flash` 当前完全不影响刷新；必须接入，否则“翻页/批量操作全刷”只是空想 |
| 底部导航 | `ui.rs:19` `NAV_LABELS = ["书架","发现","书源","我的"]`；`1866` `nav_tap` 把 index 1 映射到 `Search`、index 3 映射到 `Settings`；`2934` Library 也画导航且高亮 0 | UI 预览稿沿用“发现/我的”文案并让 Library 保留底部导航（高亮书架）；功能文档按此对齐：1=Search、3=Settings，Library 由 tab0 回 Shelf |

### 1.2 已知缺口/竞态（实现时必须一并修）

1. **`flash` 无效**：`ui.rs` 多处 `self.flash = true/false`，`main.rs` 只清零不读取；统一改版需要让翻页、批量、异步落地真正全刷。
2. **Explore 进入顺序错误**：`open_explore_source`（`ui.rs:1036`）先清空 Explore 状态并切屏，再 `send_job`；若已有 `pending`，会停在空白 Explore 且没有对应任务。必须先检查 pending/启动成功再进入。
3. **换源取消竞态**：`tap_book_detail` 取消换源只设 `switching=false; switch_hits.clear()`；迟到的 `finish_search_all`（`ui.rs:1202`）看到仍在 BookDetail 就再次写回 `switch_hits` 并 `switching=true`。需要 `switch_wanted`/请求序号。
4. **Explore/Search 错误态会清掉旧内容**：`ExploreBooks` 失败时把 `explore_books` 置空并切到 Books；`finish_search_all` 成功前无 loading 状态区分；Explore 翻到空页后停在第 N 页空列表。
5. **列表硬编码**：Bookmarks/SearchResults/Explore 固定 8 行、BookDetail 换源 6 行、Sources/Replace 固定 7 行、Library 只取前 8 个（长按也 `take(8)`），且点击与 render 各自写 y/行高。统一改版必须收敛为一个列表几何源。
6. **SearchResults 统计/错误不持久**：`ok/fail` 只进一次性 `message`，进入 BookDetail 时 `message.clear()` 后丢失；120 条上限无提示。
7. **Library 每次 render/tap 都 `scan_files()`**；导入错误只保留最后一条；`tap_library` 未显示/更新压缩后的文件快照。
8. **BookDetail `open_book` 对已不存在的 book_id 静默返回**；详情页 `book_id` 可能过期，应回退为“加入书架并阅读”。
9. **Sources 导入计数缺更新/跳过数，导入后未 clamp 页码**；Replace 导入提示只提 `/mnt/us/replaces`，实际还读 `/mnt/us/booksources`。
10. **Bookmarks 当前无顶部返回**（只有底部返回按钮；UI 预览稿已补顶部返回 + 底部三段条“返回阅读”）；删除无确认；reader 缺失时 render 直接空白。
11. **Settings 退出前未调用 `save_progress`**；`grayscale_256` 在极速模式（refresh_mode=2，DU 波形）下实际不生效（`fb.rs:230`），界面未说明；进入设置时替换规则计数可能陈旧。
12. **JSON 解析失败风险**：`load_sources` / `load_replace_rules` 解析失败会返回空列表，后续任何保存会把原文件覆盖为空。建议 P1 增加“加载失败保护”（读写分离/不覆盖），至少不得在加载失败后自动保存空列表。

### 1.3 通用交互规范

- **触控目标**：所有可点控件有效高度 ≥60px（推荐 72–88px），行尾开关/删除/分页按钮宽度建议 ≥120px 或图标按钮 ≥68×68。行高变大时只减少每页行数，不缩小按钮。
- **去抖/重复点击**：本地切换（书源/净化规则启停、翻页、设置加减）以同步状态为幂等依据；网络动作统一以 `pending.is_none()` 前置守卫，未发起前不得先切状态/换屏。同一帧内重复点击由单线程顺序处理，第二次看到已变更的 `pending`/状态后自然 no-op。
- **反馈**：操作结果用页内一行提示（`message`，截断到 1–2 行，完整错误写 stderr）；错误状态必须能停留在页面内并给出“重试/返回”，不能只在转瞬即逝的 toast 里。`message` 仅页面级、切屏/换 tab 清理；异步错误落在页面的 `*_error` 字段，不依赖 `message` 持久保存。
- **文本截断**：书名/规则名/URL/文件名/错误原因单行截断加省略号；简介、书签摘录允许 1–2 行截断；任何文本不得越过行/按钮边界，也不得因换行挤压按钮导致行高变化。BookDetail 标题最多 2 行，简介按剩余高度截断并带省略号。
- **空/加载/错误/就绪四态**：每个数据页都必须可区分。空态给下一步动作（去导入/重新搜索/返回）；加载态给静态文字（不旋转、不跳点）；错误态带重试；就绪态遵守分页边界。
- **模态确认**：沿用现有 `Dialog`（`DialogAction`）。所有破坏性操作（删除书签/文件/书源/净化规则、退出程序）必须二次确认；确认弹窗打开时底层任何点击/长按均不生效，仅“取消/确定”可点。可逆批量开关（全部启用/停用）不需确认。
- **长按删除命中**：仅限“行主体区域”，必须排除行尾开关/删除按钮；长按阈值 600ms，行主体仍需保留 ≥60px 高。删除后的页码必须 clamp。
- **加载态不阻塞本地操作**：worker pending 只阻塞需要 worker 的动作（搜索、发现、加书/换源、阅读正文）；书源/净化开关、设置本地项、书库导入删除、翻页仍可用。不允许后台结果把无关页面的 `message` 改写。

### 1.4 列表、分页与滑动策略

**唯一几何源**：定义 `ListSpec { top, row_h, rows, footer_y, ... }` 或等价常量组，渲染、`tap_*`、`handle_longpress`、滑动翻页全部调用同一个 `row_rect(page, i)`/命中函数。UI Agent 可调整具体像素，但必须把最终 `top/row_h/rows` 回写到该几何源，不得让 clickable 与绘制分离。行数采用 UI 预览稿方案 A「墨线清单」的定稿值（若 UI Agent 后续微调，必须同步本表与 `ListSpec`）：

| 页面/视图 | 每行内容 | 每页行数（UI 方案 A 基线） | 备注 |
|---|---|---|---|
| Bookmarks | 章节号+章名 / 摘录，右侧删除 | 11（UI：130px 行高） | 两行清单；空态隐藏分页条；UI 定稿行数写入 ListSpec |
| SearchResults | 书名 / 作者·书源 / 最新章 | 11（UI：130px 行高） | 三行信息；行高/行数以 UI 为准 |
| Explore Kinds | 分类名（可附 URL 次级信息） | 15（UI：96px 行高） | 单行；只列 URL 型分类（非 URL 显示策略见第 7 节） |
| Explore Books | 书名 / 作者·最新章 / 简介 | 11（UI：130px 行高） | 三行；与 SearchResults 同构 |
| Library | 文件名 / 大小+状态 | 8（UI：130px 行高，252 起，底部说明卡+导航） | 行数由 UI 定稿写入 ListSpec；超过 8 个时必须出现分页条（UI 需补，见第 7 节） |
| Sources | 书源名 / URL，右侧启停 | 9（UI：128px 行高，252 起，分页条在底部导航上方） | 两行 |
| Settings | 5 张控制卡 + 提示/信息卡 + 退出卡 | 不套分页行数；UI 卡片布局 | 设置不是数据分页列表，不强行塞满 |
| BookDetail 换源 | 书名 / 作者·书源 / 最新章 | 11（UI：130px 行高） | 与 SearchResults 同构 |
| Replace | 规则名 / pattern→replacement，右侧启停 | 10（UI：128px 行高，252 起，无底部导航） | 两行；可选正则/JS 标记 |

**分页算法**（所有本地列表统一）：
- `total == 0` → `page = 0`，总页数视为 1 但隐藏分页条（或仅显示禁用态，不显示“下一页”可点）；空态文案占主体。
- `pages = max(1, ceil(total / R))`；`page = min(page, pages - 1)`，在数据变化（删除/导入/重新搜索/返回）后立即 clamp。
- 上一页：`page > 0` 才执行 `page -= 1`，否则禁用（置灰且点击 no-op，不弹提示也可）；下一页：`page + 1 < pages` 才执行，否则禁用。
- 分页条采用 UI 三段式：左侧页码“第 p / P 页”，中间/右侧“上一页 / 下一页”，最右为本页主动作（书签=返回阅读、SearchResults=重新搜索、Explore=返回书源/返回分类、Replace=返回设置、换源=取消换源、书库如有分页则为上一页/下一页）。Explore Books 因 worker 不返回总数，只显示“第 p 页”（见 3.4）。
- 最右主动作若与顶部返回同义，必须调用同一个返回/取消函数（例如“返回阅读”“取消换源”“返回设置”“返回书源/返回分类”），不允许出现顶栏与底栏行为不一致或只清一半状态。SearchResults 的“重新搜索”与顶部返回都回 Search 并保留关键词，语义一致。
- 翻页后列表回到页首；`message` 保留与页面无关的提示可清除，错误横幅若仍适用则保留。
- 滑动：左滑=下一页、右滑=上一页（与 Shelf/Reader 一致）；仅分页列表页启用；弹窗打开、加载中、页边界时 no-op；Search 输入页与 Settings 禁用；BookDetail 详情视图禁用。Explore Books 与分页按钮共用带 loading/边界守卫的 `explore_books_change(delta)`。Toc 已稳定，不强制加滑动（可 P2 统一）。

**局部几何与 UI 对齐**：顶部栏沿用 96px 体系，子页面返回按钮放在顶栏左侧（可见图标与热区不小于 60×60）；行高/起点/分页条位置按 UI 方案 A 预览稿（书签/搜索/发现/换源 112 起、行高 130 或 96；书源/替换 252 起、128；书库 252 起、130 + 说明卡），全部由 `ListSpec` 与页脚计算，避免与底部导航/说明卡重叠。UI 提示行（如书源/替换顶部说明）与列表起点冲突时由 UI 改坐标并同步 `ListSpec`，不得让点击沿用旧坐标。

### 1.5 刷新与响应策略

**刷新信号**：
- 保留 `fb.rs` 的波形/脏矩形/自动升级逻辑，不新增刷新模式。
- 把 `App.flash` 改为真实“强制 clean”信号：在 `script_step`、输入事件路径、worker 回调用 `present(..., clean = 原有 clean_key/menu 判定 || app.flash, ...)`，present 后清零。实现时可在 `main.rs` 写一个小 helper 统一三处，避免漏掉 script 路径。`flash=false` 仍走局部脏矩形。
- 切屏（`clean_key` 的 Screen/dialog 变化）自动 clean，不用额外刷两次；一次事件只调用一次 render/present。

**触发矩阵**：

| 场景 | 刷新级别 | 说明 |
|---|---|---|
| 进入/离开任意页面、打开/关闭确认弹窗、打开/关闭阅读菜单 | clean（自动） | `clean_key()` 已覆盖；弹窗与切屏不要重复叠加 |
| 列表翻页（上一页/下一页/滑动），含 SearchResults/Bookmarks/Explore Kinds/Explore Books/Library/Sources/Replace/换源候选 | `flash=true` 全屏 GC16 | 整页密集文字替换，避免残影；与 Toc 现有 `flash=true` 意图一致 |
| 单条开关（书源/净化启停）、设置亮度/刷新模式/SSH、提示文字 | partial（`flash=false`） | 只脏矩形；连续局部刷新由 fb 的 partial_count/脏面积自动兜底全刷 |
| 全部启用/停用、导入书源/净化规则、批量删除、搜索/发现结果落地、加载态→就绪/空/错误 | `flash=true` | 大批行变化；避免阈值判定不稳定 |
| 批量/翻页失败但保留原列表，只加错误横幅 | partial | 不清空原列表，不闪屏 |
| 切换 256 级灰阶 | `flash=true` | 让全屏统一应用/取消抖动，避免只抖动局部 |
| Search 键入、切候选页、退格、模式切换 | partial | 仅候选行/输入行变化；不重绘整屏业务 |
| 异步 loading 指示 | partial；从空白到加载视图首次进入可随切屏 clean | 静态文字；禁止旋转/定时刷新 |
| 正常空闲 | 不刷新 | 无动画、无定时器唤醒；保持事件驱动 |

**异步状态与消息**：
- 任何 `PendingJob` 发起前先检查 `pending` 与 worker 可用性；发起后设置本页面的 loading 字段（如 `search_loading/explore_loading/detail.save_loading/switch_loading`）。发起失败（无 client、启动失败）回滚 loading 并留原页面报错，不得先切空白页。
- `on_worker_result` 消费 `pending.take()` 后：结果只允许落地到仍匹配的上下文；否则静默丢弃（写 stderr 即可），不修改 `message`、不切屏。匹配规则见各页与 4.2。
- 超时/进程退出由 `WorkerClient` 返回 `Err`，统一呈现为页面错误态（可重试），不崩溃。

---

## 2. 信息架构与导航流

### 2.1 根页面与底部导航

**保留底部 4 项，沿用 UI 预览稿/当前文案（书架 / 发现 / 书源 / 我的）**；映射、出现范围固定如下：

| 序号 | 文案（UI 方案 A） | 目标 Screen | 出现页面 | 说明 |
|---|---|---|---|---|
| 0 | 书架 | `Screen::Shelf` | Shelf、Library（Library 高亮书架） | Library 属书架分组；点“书架”回 Shelf；Library 不设顶部返回 |
| 1 | 发现 | `Screen::Search` | Search | 全局搜索/发现入口；Explore 不挂 tab，从 Sources 条目下钻 |
| 2 | 书源 | `Screen::Sources` | Sources | Explore 返回落点 |
| 3 | 我的 | `Screen::Settings` | Settings | 设置根页；文案可改“设置”，映射不变 |

- 出现底部导航的页面固定为：**Shelf、Library、Search、Sources、Settings**（与 UI 预览稿及当前代码一致）。Library 保留 `render_nav(0)`，`nav_tap` 继续接受 Library，tap “书架”回 Shelf。
- SearchResults、Explore、Bookmarks、Replace、BookDetail、Toc **不显示**底部导航，统一用顶部返回（Toc/Reader 沿用现有返回）。
- 可选文案优化：把“发现/我的”改成“搜索/设置”，并替换图标为 `Search`/`Sliders`；这只是文案层调整，不改变映射或本文功能验收。若保留 UI 文案，页内说明必须明确“发现 tab=搜索输入页”，Explore 仅从书源条目进入。
- 点击当前所在 tab：不重置该 tab 的筛选/页码/草稿，不强制全刷（no-op）；点击其他 tab：切屏 clean，清空 `message`，并按 2.3 做入口刷新。

### 2.2 子页面、返回目标与返回语义

所有无底部导航的子页统一：顶部栏左侧返回（`Icon::Back`，点击热区 ≥60×60）；返回只做“回上一层”，不能跳回无关 tab。UI 三段式分页条最右端可放同义快捷动作（返回阅读/重新搜索/返回书源/返回分类/返回设置/取消换源），**必须与顶部返回调用同一 handler、同一目标**。`Screen` 枚举可保留，但 `BookDetail.back` 建议收窄为 `ReturnTarget { SearchResults, Explore, Reader }`（或保持 `Screen` 但只允许这三个值并校验，异常回 Shelf）。

| 当前页面/视图 | 进入来源 | 返回控件目标 | 保留状态 | 重置/特例 |
|---|---|---|---|---|
| Shelf（根） | 启动、Reader 返回、底部 tab0 | 无 | `shelf_filter/shelf_page` | Reader 返回即保存进度并回书架 |
| Search（根） | 底部 tab1、Shelf 右上搜索按钮、SearchResults 返回/重新搜索 | 无（根）；底部 tab 离开 | 从 Results 返回保留 IME 草稿与模式 | 从 Shelf 搜索按钮或底部 tab 新进入时清空 IME（保留现有语义，后续可评估改为保留草稿） |
| SearchResults | Search 提交搜索（loading 即进入） | 顶部返回 → Search；三段条右端“重新搜索” → Search（同一 handler） | Search 草稿、`search_page`（返回详情再回来时） | 新搜索重置 hits/page/stats；离开搜索流程后迟到结果丢弃 |
| Explore · Kinds | Sources 点击某书源条目 | 顶部返回 → Sources；三段条右端“返回书源” → Sources（同一 handler） | `source_page`、Sources 列表 | 离开时若 ExploreKinds 尚在 pending，迟到的分类结果丢弃 |
| Explore · Books | Kinds 点击分类 / BookDetail 返回 | 顶部返回 → Kinds；三段条右端“返回分类” → Kinds（同一 handler） | `explore_kind_page`、Kinds 列表；从 BookDetail 返回时保留 Books 列表/page | 再从 Kinds 点同一分类=重新加载 page1；下次进入 Explore 才重载分类 |
| BookDetail · 详情 | SearchResults 条目 / Explore Books 条目 / Reader 菜单“换源” | 顶部返回 → `detail.back`；UI 底部“返回”按钮 → 同一 `detail.back`（同一 handler） | 来源页状态（SearchResults 页码、Explore Books 列表与页码、Reader 页码） | 清空 `detail`；从 Reader 打开详情返回 Reader |
| BookDetail · 换源候选 | 详情页“换源” | 顶部返回 / 三段条右端“取消换源” → 详情视图（不离开 BookDetail，同一 cancel handler） | 详情原有信息 | 取消时置 `switch_wanted=false`；迟到搜索结果丢弃；再返回才离开 BookDetail |
| Reader | Shelf 点书、BookDetail 加入/继续阅读 | 顶栏返回 → Shelf（现有） | 阅读进度保存到库 | 子页面（Toc/Bookmarks/BookDetail）返回 Reader |
| Toc | Reader 菜单/工具栏 | 返回 → Reader（现有） | 阅读页位置 | 选章进入 Reader |
| Bookmarks | Reader 工具栏“书签”/菜单“书签” | 顶部返回 → Reader；三段条右端“返回阅读” → Reader（同一 handler） | 当前 Reader 页不变 | Reader/书不存在时立即回 Shelf 并提示；进入时 `bookmark_page=0` |
| Library（书架分组） | Shelf “书库”胶囊/“管理” | 无顶部返回；底部导航“书架”→ Shelf（Library 高亮书架） | `shelf_filter/shelf_page`；`library_page`（clamp） | 保留底部导航；进入时自动扫描导入（保持现有） |
| Sources（根） | 底部 tab2、Explore 返回 | 无（根） | `source_page` | 切到该 tab 时从磁盘重载 sources 并 clamp 页码 |
| Settings（根） | 底部 tab3、Replace 返回 | 无（根） | 无页面内页码 | 切到该 tab 时重载替换规则计数、读取 SSH 实际状态 |
| Replace | Settings “替换净化·管理” | 顶部返回 → Settings；三段条右端“返回设置” → Settings（同一 handler） | 设置页无滚动状态 | 进入时重载规则并 `replace_page=0` |

**旧入口处理（对齐 UI 预览稿）**：
- Bookmarks、Explore（Kinds/Books）、SearchResults、Replace、BookDetail 换源、BookDetail 详情同时存在顶部返回与底部动作是允许的（UI 三段式/底部动作区），但必须共用同一个返回/取消函数与目标；验收以行为一致为准，不以是否存在两个按钮判失败。
- BookDetail 详情底部按 UI 预览可保留“返回 / 换源 / 继续阅读或加入书架并阅读”；其中“返回”=顶部返回；换源视图三段条右端“取消换源”=顶部返回=取消换源回详情。
- Library 保留底部导航（高亮书架），不设顶部返回；`nav_tap` 继续接受 Library 并让 tab0 回 Shelf；不得移除 `render_nav`。
- 其他子页 SearchResults/Explore/Bookmarks/Replace/BookDetail/Toc 不画底部导航；顶部返回始终存在。

### 2.3 页面状态保留/重置规则

- 返回来源页时保留该页已加载的数据与页码（SearchResults/Explore Books/BookDetail 的返回链尤其重要）；来源页若在离开期间被异步结果影响，按上下文规则丢弃，回来后仍是离开前状态。
- 每次新进入 Explore（从 Sources 点条目）重置 explore 全部字段并重新拉分类；每次新搜索重置 search hits/stats/page/loading；每次进入 Replace 重载规则并回第 1 页；每次进入 Bookmarks 回第 1 页。
- 进入 Library 执行一次“扫描+导入新文件”，刷新快照并 clamp `library_page`；返回 Shelf 不重扫。
- 切换到 Sources/Settings tab 时重载磁盘数据（sources / replace_rules）以避免外部导入后看到旧列表/旧计数；Settings 只需重载替换规则计数（必要时也刷新 brightness 实际值，P1）。
- 所有页面在离开时清 `message`（不把上一页提示带到下一页）；页面级错误/加载字段按返回规则清理或丢弃。

### 2.4 手势与点击冲突规则

- 行尾按钮（开关/删除）热区优先级高于行主体点击：点击落在此区域只执行按钮动作，不跳转/不展开详情；长按删除必须排除这些热区。
- 长按行的主体 → 删除确认（Sources、Replace）；Library 长按整行 → 删除文件确认；Bookmarks 长按行主体或点删除按钮 → 删除书签确认；SearchResults/Explore 条目不提供长按删除（避免误删网络结果）。
- 滑动翻页只在无弹窗、该页支持滑动、非 loading 状态时触发；滑动不会触发按钮点击（Input 判定互斥）。Search 输入页、Settings、BookDetail 详情不响应横向滑动；在这些页横滑不产生任何动作（避免误翻或误删）。
- 分页按钮与滑动共用同一个 `change_page(delta)` 守卫；`delta=0`/越界/loading 均 no-op。

---

## 3. 逐页面功能规格

> 每页均按“数据字段 → 操作与点击逻辑 → 状态机与边界 → 分页/刷新”给出；公共规则见第 1、2 节，不重复。

### 3.1 Bookmarks 书签页（`Screen::Bookmarks`）

**数据来源与字段**
- 来源：`ReaderState { book_id, chapters, bookmark_page, ... }` + `App.books` 中同 `book_id` 的 `Book.bookmarks`（已按 `(chapter,char_offset)` 升序保存）。无新增持久字段。
- 每行展示：章节序号+章名（`reader.chapters[m.chapter].title`，越界回退“第 N 章”）、摘录 `m.excerpt`（空则“（无摘录）”）、删除按钮。可附带创建日期（`created_at`，P2，非必需）；不改变行高。
- 页头 meta：`共 N 个`；页脚：页码 + 上一页/下一页（空态可隐藏/禁用）。推导 `marks`/`pages` 每次从 books 读取以保证与 Reader 新增同步。

**操作与点击逻辑**
- 顶部返回 → `Screen::Reader`；UI 三段条右端“返回阅读”调用同一返回函数；保持当前正文页与 `reader_chrome` 状态（Reader 工具栏进入时已收 chrome；返回即继续阅读），不重新加载章节。
- 点行主体（非删除区）：校验 `m.chapter < reader.chapters.len()`，否则提示“书签位置已失效”并留在本页；有效则 `screen=Reader`，调用 `load_chapter_at(m.chapter, m.char_offset)`（复用 `ChapterLoad::At`，成功后清 `toc_page/bookmark_page` 并落盘进度）。在线章节未缓存时进入 Reader 现有“正在加载正文…”占位，失败按 Reader 现有逻辑回退上一页并提示。
- 点行尾“删除”或长按行主体：打开确认弹窗（`DialogAction::DeleteBookmark { book_id, chapter, char_offset }`，不再用页面下标）。取消无变化；确认后在该书 `bookmarks` 中按 `(chapter,char_offset)` 删除、`save_library`、更新 `self.books`、**clamp `reader.bookmark_page`**、提示“已删除书签”、`flash=true`。
- 底部分页/左右滑动：本地翻页，无网络；越界禁用/忽略；翻页`flash=true`。

**状态与边界**
- 空态：无书签 → “暂无书签” + 说明“在正文长按屏幕，或展开顶栏后点书签按钮，可为当前页添加书签”；隐藏分页条，顶部返回仍可用。
- 缺失上下文：`reader=None` 或 `books` 中找不到对应书 → 打开时直接回 Shelf 并提示“书籍已不存在”；渲染函数也必须有此兜底，不能白屏。
- 删除最后一页最后一条 → 删除后页码自动回退到新的最后一页（空则 0）；不留下空白第 N 页。
- 长摘录：行内截断加省略号；空摘录统一占位；章节标题超长单行截断。
- 无 loading/error 页面态（跳转后的章节加载由 Reader 自己呈现）。

**分页与刷新**
- `R = 11`（UI 方案 A：130px 行高，由 ListSpec 统一定义）；`pages=max(1,ceil(len/R))` 且空列表 page=0；进入页 clean；删/翻页/返回 clean；跳转 Reader 切屏 clean。

---

### 3.2 Search 搜索输入页（`Screen::Search`，根）

**是否保留现有键盘：保留。** 无外部依赖、无系统 IME/WebView 可用；当前固定 QWERTY + 拼音最长前缀候选 + 8 向“更”翻候选 + ASCII 直输已验证可触摸操作。需补的是提交语义与状态清晰度，而不是换输入法：
- 现有局限记录在案（不在本次解决）：仅单字候选、无词组/联想/光标插入/剪贴板；回车无法通过系统输入法输入。用户需切“英文”直输字母书名，候选“更”循环翻页即可。

**数据字段**
- 现有：`App.ime { text, pinyin, ascii, cand_page }`；`Ime::display()/candidates()/split_prefix()/keyword()`。
- 新增/调整：`Ime::commit_all_pinyin()`（贪心提交当前所有合法前缀，剩余无法成音节的字母按字面拼入 `text` 并清空 `pinyin`）；页面展示用启用可搜索书源数（复用 `enabled_source_values().len()`，不要用“全部 enabled 数”混算）；`search_loading` 与 `message` 用于“搜索中/不可用”提示。
- 展示字段：输入框（超长显示尾部，保留现有 26 字窗口）、`拼音[...]` 态、候选行（最多 9 个 + “更”）、字母键盘 3 行 + 退格、控制行（拼音/英文、清空、空格、搜索）、提示行、页头“已启用可搜索书源 N 个”。

**操作与点击逻辑**
- 字母/退格/候选/“更”/模式/清空/空格：沿用现有 `Ime` 行为，不改变键位；空格在有拼音时提交首候选（无可提交则按字面写入），ASCII 模式输入空格。
- “搜索”按钮：先执行 `ime.commit_all_pinyin()` 再取 `keyword().trim()`（避免用户连打拼音后直接点搜索却把拼音字母当关键词）。
  - 关键词为空 → 提示“请输入搜索关键词”，留在 Search，不切换。
  - `pending.is_some()` → 提示“正在处理中，请稍候…”，留在 Search。
  - 无可用搜索书源（`enabled_source_values().is_empty()`）→ 提示“没有可用的搜索书源，请先在书源页启用带搜索链接的书源”，不发起任务。
  - `client` 不可用/启动失败 → 提示“后台任务启动失败/网络模块未初始化”，留在 Search。
  - 发起成功 → 重置 `search_hits`、`search_page=0`、`search_error=None`、`search_ok/fail=0`、`search_truncated=false`；设 `search_keyword=key`、`search_loading=true`；`screen=SearchResults`、`flash=true`。等待中不重复提交（Search 页隐藏/离开后回来时按钮显示“搜索中…”并禁用）。
- “清空”：清空 IME text/pinyin/cand_page 与页面提示，保留 ascii/拼音模式；不移除后台 pending 任务。
- 进入策略：从 Shelf 搜索按钮/底部 tab 新进入时清空 IME（现有行为）；从 SearchResults 返回或点“重新搜索”时保留已提交关键词与键盘模式；点击当前 tab 不重置。若已离开搜索流程但后台搜索仍 pending，回到 Search 时保留“搜索中…”状态直到任务结束；结果按 3.3 丢弃/落地。

**状态与边界**
- 草稿空/有字；拼音候选有/无（无候选时提示“无候选：退格修改，或切英文/直接搜索”）；ASCII 模式；搜索中（按钮禁用+静态提示）。键盘区固定，不因提示文案出现而移位。
- 从候选提交、模式切换或切到另一 tab 时若仍有未上屏拼音：模式切换沿用现有“拼音字母直接落为 text”的实现；切 tab 由 IME 保留/清理策略处理，不触发网络。
- 无结果不在此页展示，统一进 SearchResults；搜索错误也在 SearchResults 展示并可重试（返回 Search 自动保留关键词）。

**分页/刷新**：此页无分页；按键、候选、提示均局部刷新（`flash=false`），进入 Search/提交切屏 clean。不得在等待搜索结果时定时重绘。

---

### 3.3 SearchResults 搜索结果页（`Screen::SearchResults`）

**数据字段**
- 现有：`search_hits: Vec<SearchHit { source_url, source_name, book: OnlineSearchBook }>`、`search_keyword`、`search_page`。
- 新增（内存态）：`search_loading: bool`、`search_error: Option<String>`、`search_ok: usize`、`search_fail: usize`、`search_truncated: bool`（可由 `hits.len() >= 120` 推导；若 worker 增加布尔更准确）。
- 每条命中展示：`book.name`（空名已在解析时过滤）、`book.author`（空显示“佚名”或省略）、`source_name`、`book.last_chapter`（空则“最新章节未知”）。可选徽标“已在书架”：按 `books` 中 `b.is_online && source_url/book_url 匹配` 推导，P1，只读不改变行高。
- 页头 meta：loading 时“搜索中…”；否则“N 条 · ok 源成功 / fail 失败”；有失败时显示警告条；页脚页码与翻页；“重新搜索”动作（非 loading 时可用）。

**操作与点击逻辑**
- 顶部返回 → `Screen::Search`（保留已提交关键词与键盘状态，不重新搜索）。
- 点结果行 → `open_detail_from_hit(hit, back=SearchResults)`；保留 `search_hits/search_page`；从详情返回后仍在本页同页，统计/错误横幅仍在（不依赖 `message`）。
- “重新搜索” → `Screen::Search`，保留当前关键词；不发起网络。
- 上一页/下一页/横向滑动：本地翻页，`R=11`（UI 方案 A：130px 行高），边界禁用；新结果落地时 `search_page=0`。无“长按删除”，无行内加入/阅读按钮（入书架/打开统一在 BookDetail，避免结果页网络动作重复；直接加入见 P2）。页面条数/总数必须来自真实 `hits.len()`，不得使用固定预览数字（UI 稿的 128 条/8 页为示意，实际 worker 上限 120 条）。
- cursor/焦点：结果行点击不得触发行尾（无行尾按钮）；`last_chapter` 过长截断。

**状态机（关键）**
- `Loading`：从 Search 提交后立即进入；标题“搜索 · {keyword}”，正文静态显示“正在搜索 N 个已启用书源…”与关键词；顶部返回可用；不显示分页/重新搜索/结果行。
  - 若用户在 loading 时返回 Search：任务继续；若随后仍在 Search 等待，结果返回时自动进入 SearchResults 展示结果（符合“仍在搜索流程”）。
  - 若用户在任务完成前离开搜索流程（切到 Shelf/Sources/Settings 等）：结果返回时**丢弃**（清 `search_loading=false`、不展示、不改 `message`、不切屏）；用户回来重新搜即可。仅 1 个 pending，期间其他网络动作按 busy 提示。
- `Ready`：解析命中并稳定排序：标题完全匹配（大小写不敏感）> 标题包含关键词 > 其他；同组保持 worker 返回顺序（源顺序）。设置 `search_ok/fail`、`search_error=None`、`search_truncated = hits.len() >= 120`。若 `fail>0` 且命中非空，顶部警告条“有 N 个书源失败，结果可能不完整”；若 truncated，提示“结果较多，仅显示前 120 条”。
- `Empty`：无命中且至少 1 个书源成功（`ok>0`）：显示“没有找到《keyword》相关书籍” + 提示修改关键词/重新搜索；若同时有失败源，附“另有 N 个书源失败”。无分页。
- `Error`：worker Err（含超时“后台处理超时”、进程退出、不可用）→ `search_error=format!("搜索失败: {e}")`；或命中为空且 `ok==0 && fail>0` → “搜索失败（N 个书源均未成功）”。显示错误文案 + “重新搜索”；保留顶部返回；无分页。
- 所有状态都不自动重试；重试必须由用户点“重新搜索”再提交。

**竞态/边界**
- 同一时间仅一个搜索任务；发起前记录 `search_keyword` 作为本次上下文，回调必须比对当前 `search_loading` 与上下文（可加请求序号 `search_seq`，见 4.2）；不匹配直接丢弃。
- 若在 Search 页又触发其他动作（如切 tab），`pending` 期间任何新搜索/发现/详情加书被 busy 拦截；本地开关不拦截。
- 结果总数为 worker 上限 120；没有服务端翻页；本地分页页数最多约 10–12 页（取决于 R）。无缓存过期概念：每次“搜索”覆盖上一轮结果。
- 返回详情再回来不得重置页码；从详情加入/换源导致库变化不影响本页 hits。

**刷新**：进入 loading clean；loading→Ready/Empty/Error clean（`flash=true`）；翻页 clean；回 Search/详情切屏 clean；警告条/truncated 条若单独出现随结果落地一次完成，不额外动画。

---

### 3.4 Explore 发现页（`Screen::Explore`）

**入口修正**：Sources 行主体点击 → 先检查 `pending` 与 worker 启动；仅当成功发起 `explore_kinds` 后才重置 Explore 状态并切到 `Explore/Kinds`。若 pending 或启动失败，留在 Sources 并提示，不破坏现有 Explore 状态。禁用的书源仍可点开 Explore（启用只影响搜索）；如需限制，主 Agent 另裁。

**数据字段**
- 现有：`explore_source_url/name`、`explore_kinds: Vec<ExploreKind>`、`explore_books: Vec<OnlineSearchBook>`、`explore_view`、`explore_kind_title/url`、`explore_kind_page`、`explore_book_page`、`explore_page`（1 起）。
- 新增：`explore_loading: bool`（当前是否有 Kinds/Books 请求在本页进行）、`explore_error: Option<String>`、`explore_end_page: Option<i32>`（已知的最大有效页码，未知为 None；换分类/换源时清空）。
- 分类行字段：`ExploreKind.title`（仅保留 `kind_type()==Url && url 非空`；其他类型当前不展示）；可选次级显示 URL 主机名（非必需）。
- 书籍行字段：`name`、`author`、`last_chapter`、`intro`（截断）、来源名（固定当前书源）。封面/分类/字数不在 P0 展示。

**操作与点击逻辑**
- Kinds 视图：
  - 顶部返回 / 三段条右端“返回书源” → Sources（同一 handler，清 Explore 页内提示；`source_page` 不变）。
  - 点分类（非 loading/pending）：先清空 `explore_books/error/end_page`，设 `explore_kind_title/url`、`explore_view=Books`、`explore_page=1`、`explore_book_page=0`、`explore_loading=true`、`explore_error=None`，发送 `explore {source, url_rule, page:1}`；请求未被接受则留 Kinds 并显示错误，不切空 Books。若 pending 已存在（其他任务/正在加载），停留并提示“正在处理中，请稍候…”，不重发。
  - 上一页/下一页/横滑：本地翻 `explore_kind_page`，`R=15`（UI 方案 A：96px 行高），clamp，`flash=true`。
- Books 视图：
  - 顶部返回 / 三段条右端“返回分类” → Kinds（同一 handler；Kinds 列表和页码保留，不重发 explore_kinds；若 Books 有请求进行中，离开后结果按上下文丢弃）。
  - 点书籍行 → 构造 `SearchHit { source_url: explore_source_url, source_name: explore_source_name, book } `（`book_url` 用 `absolute_url(source_url, ...)`），`open_detail_from_hit(hit, back=Explore)`；保留 Books 视图/列表/页码。返回后原样恢复。
  - 上一页/下一页/横滑 → `explore_books_change(delta)`（delta=+1 下一页/-1 上一页）：loading 时忽略；上一页目标 <1 或已知 `end_page` 时越界忽略；下一页目标=`explore_page+1`。发送 `explore {page: target}` 前设 `explore_loading=true`、清 `explore_error`；**保留当前列表和页码**直到结果返回（避免加载时空白跳动）。
  - 结果处理：
    - target 非空 → 替换 `explore_books`，`explore_page=target`、`explore_book_page=0`、`explore_loading=false`、`explore_error=None`；若之前探测过更远空页，保留 `end_page` 不小于 target；`flash=true`。
    - target>1 且为空（向后翻到尽头）→ **不替换当前列表/不改 `explore_page`**；置 `explore_end_page=Some(当前 explore_page)`、`explore_loading=false`，提示“没有更多了”；局部刷新（只改按钮可用态与提示，`flash=false`）；下一页按钮随后禁用。
    - target==1 且为空 → `explore_page=1`、`explore_books=[]`、`explore_book_page=0`、`explore_end_page=Some(1)`、`explore_loading=false`；进入 Empty 态。
    - 目标页码为空但 target<当前页（例如从第 2 页返回第 1 页却空）→ 按普通空页处理：显示 Empty 并设当前页=target；一般不应发生。 
    - 失败（Err/超时）：`explore_loading=false`，设置 `explore_error`。若当前已有成功列表（翻页失败）→ 保留原列表/原 `explore_page`，顶部显示错误横幅“加载第 target 页失败：{e}”，分页按钮仍按原页状态可用（再点下一页即重试同一目标；若已知 end，则需提供“重试”动作）。若尚无列表（首次加载失败）→ 显示 Error 态 + “重试”（重发当前 kind 的 page 1 或 target）+ 顶部返回 Kinds。
    - 首次进入 Books（列表为空、loading=true）→ Loading 态“正在加载书籍…”；不得先显示“没有找到书籍”。
  - `end_page` 守卫：若 `explore_end_page == Some(n)`，下一页仅当 `explore_page < n` 可用；若已知 n 且当前页=n，下一页禁用。翻回前页后仍可用到 n。
- Kinds 加载结果：
  - 成功 → 写入过滤后的非空 URL 分类，`explore_loading=false`、`explore_error=None`；空则 Empty“该书源没有可用的发现分类” + “重试/返回书源”；非空 Ready；`flash=true`。
  - 失败 → `explore_kinds` 清空、`explore_loading=false`、`explore_error=Some("发现页加载失败: {e}")`，Error 态 + 重试（重新发 explore_kinds）+ 返回书源。
- Kinds 页码 `explore_kind_page` 在进入 Explore、分类列表变化后 clamp；Books 页码 `explore_book_page` 在换页/换分类后置 0。

**状态机与边界**
- 四态：Kinds（Loading/Ready/Empty/Error）、Books（Loading/Ready/Empty/Error），错误时尽量保留旧列表。
- 离开页面/切换上下文时的迟到结果：`PendingJob::ExploreKinds` 携带发起时的 `source_url`；仅当 `screen==Explore && explore_view==Kinds && explore_source_url==job.source_url && explore_loading` 才落地，否则丢弃。`ExploreBooks` 携带 `source_url/url_rule/page`；仅当仍在 Explore Books、同一 `explore_source_url/kind_url` 且 loading 才落地；否则丢弃（包括用户在加载中返回 Kinds 或返回 Sources）。无论是否丢弃，都清 `explore_loading`（若仍属于当前视图）或直接结束。
- 限制：Explore Books 没有服务端总数/总页数；不显示“第 x/y 页”，只显示“第 p 页”。空页探测后不能凭空生成总页数。
- 书源没有 `exploreUrl`/返回空分类 → Empty 可返回；不尝试回退 Search。
- `explore_books` 内的 `book.book_url` 在打开详情时必须 `absolute_url`（与现有实现一致）；来源名缺失显示“未知书源”。
- 长文本截断；列表行固定高，简介只占一行。

**分页与刷新**
- Kinds `R=15`（96px 行高）、Books `R=11`（130px 行高）；均支持左右滑动（仅非 loading/非边界时）。页头“20 本”类总数不可从现有 worker 响应取得：改为“本页 N 本 · 第 p 页”或只显示“第 p 页”（见第 7 节）。
- 进入 Explore clean；Kinds 加载落地/Books 换页成功 clean；loading 开始只改局部提示与禁用态（首次为空时展示 Loading 视图，随切屏已 clean）；翻页空尽头/翻页失败横幅 partial；返回切屏 clean。

---

### 3.5 Library 书库页（`Screen::Library`，书架分组页，保留底部导航）

**数据来源与字段**
- 来源：`Store::scan_files()`（扫描 `/mnt/us/books`、`/mnt/us/documents`、数据目录同级 `books`、`<data>/inbox`；仅 txt/epub/html/htm/xhtml，排除 `My Clippings.txt` 与 `JAILBROKEN*`，路径排序）；`App.books` 用 `source_path` 判定已导入。
- 新增（内存态）：`library_files: Vec<LibraryFile>` 快照，字段：`path: String`、`name: String`、`size_bytes: u64`、`imported: bool`、`last_error: Option<String>`；`library_page: usize`；可选 `library_scan_summary: Option<String>`（或复用页面 `message`）。`LibraryFile` 只存在内存，不写入任何 JSON。
- 每行展示：文件名（截断）、大小（`human_size`）、状态：`已导入` / `点击导入` / `导入失败`（错误详情用横幅/提示展示，避免撑高行）；页头“共 N 个 · 已导入 M”；页内副标题说明扫描目录（主目录 `/mnt/us/books`、`/mnt/us/documents`，可提数据目录 inbox）。

**入口/导入行为（保持现有自动扫描兼容）**
- 进入 Library（Shelf 的“书库”胶囊或“管理”）以及点“重新扫描导入”：先刷新快照，再对所有“路径不在 `books.source_path` 中”的受支持文件执行导入；逐文件记录成功/失败，更新 `books = store.load_library()`、快照状态与页码 clamp；汇总提示“已导入 N 本，失败 M 个（首个错误…）”或“没有新文件”。扫描是同步操作（P0 不引入线程/新进程）；实现应在扫描前先切到 Library 显示一次，再执行导入并重绘结果，避免用户点完毫无反馈（若无法拆分，至少在完成后清理提示）。
- 单文件导入：点击状态为未导入/导入失败的行，仅导入该文件，成功后该行变“已导入”、清 error、更新 `books` 与提示；失败则保留行并写 `last_error` 与失败提示（可再次点击重试）。已导入行点击 = no-op（不打开详情/不跳转，提示可省略）。
- “重新扫描导入”为显式按钮（≥60 高）；不因每次 render 重扫磁盘（render 只读快照）。
- 不改变“书架移除≠删除文件”：从书架删除只移除记录；只要文件还在扫描目录，下次扫描仍会被重新导入（现有语义，提示文案中说明）。

**删除与边界**
- 长按任意行主体（基于当前页行，不再 `.take(8)`；需与 ListSpec 一致）→ 确认弹窗“删除文件 {name}？”：`已导入` 时 detail “会同时从书架移除，且不可恢复”；未导入时 detail “仅删除本地文件，不可恢复”。确认执行：`fs::remove_file` 成功 → 若 `books` 有 `source_path` 匹配则 `store.delete_book(id)`（同时删 `books/<id>`），重载 books；若删除的正是 `reader.book_id`，清空 `reader`（防止悬空）；若 `detail` 的 book_id 匹配则清空 detail；刷新快照、clamp `library_page`、提示“已删除文件 {name}”、`flash=true`。
- 文件已被外部删掉（remove_file 返回 NotFound）→ 当作已移除：清对应书架记录、刷新快照、clamp 页码、提示“文件已不存在，已从列表移除”；其他 IO 错误 → 保留列表与文件，提示“删除失败: {e}”，不删除书架记录。
- 空态（无任何受支持文件或目录不存在）：显示“未找到 TXT / EPUB / HTML 文件” + “把文件放到 /mnt/us/books 或 /mnt/us/documents 后点『重新扫描导入』”；底部导航“书架”可用（Library 无顶部返回）；分页条隐藏。
- 导入错误行：状态“导入失败”，错误原因截断显示/横幅；点击重试；坏文件不阻塞其他文件导入（单文件错误隔离）。
- 重复文件名（不同目录）按完整路径区分；排序保持路径升序，导入后行顺序不变（稳定，不跳动）。
- 后台 worker pending 时 Library 本地操作仍可用；不因 worker 返回改写 Library 提示。

**分页与刷新**
- `R=8`（UI 方案 A：130px 行高，252 起，底部说明卡+导航）；超过 8 个文件时必须出现分页（UI 稿当前只画了 8 行，合并时需在说明卡位置或列表底部补分页条，见第 7 节）；页码 clamp；长按/点击使用同一行矩形；支持左右滑动（越界/无文件 no-op）。
- 进入/返回切屏 clean；单文件导入/失败只改变一行+提示 → partial；批量扫描/导入、删除确认与删除结果、翻页 → clean（`flash=true`）；弹窗由 clean_key 自动 clean。

---

### 3.6 Sources 书源页（`Screen::Sources`，根）

**数据字段**
- 现有：`sources: Vec<serde_json::Value>`（`sources.json` 原始对象，必须保留未知字段）；`source_page`。
- 每行字段：`bookSourceName`（缺省“未命名书源”）、`bookSourceUrl`（缺省空/显示“无地址”）、`enabled`（缺省 true）；行尾启停控件显示“已启用/已停用”。
- 页头统计：`启用 X / 共 Y`；可附“可搜索 Z”（`enabled && bookSourceType==0 && searchUrl 非空`，与搜索页口径一致）。排序：按 `sources.json` 原顺序稳定，不按启用/名称重排（避免切换后行跳动）。
- 进入 Sources tab 时从磁盘重载 sources 并 clamp `source_page`；空态提示导入路径。

**操作与点击逻辑**
- 顶部操作区（始终可见，触控高 ≥60）：“导入书源”“全部启用”“全部停用”。
  - 导入：读取 `/mnt/us/booksources/*.json`（仅顶层；BOM 容忍；支持数组或单对象；缺 `bookSourceName` 或 `bookSourceUrl` 为空则 skip）。按 `bookSourceUrl` upsert：相同 URL 用新 JSON 替换原对象（保持原位置），新 URL 追加；保存 `sources.json`；统计 `新增 A / 更新 U / 跳过 S（含无效文件）` 显示在页内提示；clamp 页码；若目录不存在提示“未找到目录 /mnt/us/booksources”；不因空/损坏 JSON 清空现有列表。列表有变化 `flash=true`，仅提示不变化可 partial。
  - 全部启用/全部停用：给每个对象写入 `enabled=true/false`（保留其他键），保存，提示“已全部启用/停用”；不确认（可逆），保留当前页码；因整页状态变化 `flash=true`；空列表时 no-op + 提示。
- 行主体点击（排除行尾开关区）：若 `pending.is_some()` → 提示“正在处理中，请稍候…”并停留 Sources（**不重置 Explore 状态**）；否则调用修正后的 `open_explore_source(idx)` 进入 Explore/Kinds（禁用书源也允许进入，便于查看分类）。
- 行尾启停控件（建议独立按钮/开关，热区 ≥120×60；不能与行主体重叠）：点击翻转该条 `enabled`，立即保存 `sources.json`，更新页头计数；仅局部刷新（`flash=false`）；不进入 Explore、不弹确认；不阻塞于 worker pending（本地动作）。长按时若起点落在该控件热区，不得触发删除；长按行主体才触发删除（实现上在 `handle_longpress` 显式排除控件矩形）。
- 长按行主体 → 确认弹窗“删除书源 {name}？” detail “从本地书源列表移除；如需恢复请重新导入 JSON”。确认：按当前下标删除（弹窗期间列表不变），保存，提示“已删除书源 {name}”；重新计算页数并 clamp `source_page`（删除末页唯一一条时退回上一页/空页），`flash=true`。若被删的是正在 `explore_source_url` 的书源且存在后台任务，迟到结果因不在 Explore 页被丢弃（见 3.4）。
- 上一页/下一页/滑动：本地翻页，`R=9`（UI 方案 A：128px 行高，252 起；分页条在底部导航上方），clamp，`flash=true`；不得保留旧 `SRC_ROWS=7/SRC_START=276` 硬编码。

**状态与边界**
- 空态：无书源 → “书源列表为空” + “把 Legado 书源 JSON 放到 /mnt/us/booksources/ 后点『导入书源』”；隐藏或禁用分页；仍可点导入。
- 本地无 loading/error 页面态；导入是同步，错误通过提示/空态呈现。若 `sources.json` 解析失败返回空（现状），不得在用户没有显式导入/切换时自动保存空数组覆盖；P1 建议 `load_sources` 区分解析失败并在页内报错、禁用批量写回，直到重新导入。
- 超长名称/URL 单行截断；长 URL 不挤压行尾开关。
- 导入/切换时 `source_page` clamp；启用状态缺省 true 与搜索一致；`bookSourceType!=0` 或缺少 `searchUrl` 的书源仍可启用/发现，只是不参与搜索（可加小标记“不可搜索”，P1）。
- 翻页/列表操作不受后台 worker pending 影响。

**刷新**：进入/返回切屏 clean；单条启停 partial；批量启停、导入导致列表变、删除、翻页 clean；确认弹窗自动 clean；提示条 partial。

---

### 3.7 Settings 设置页（`Screen::Settings`，根）

**数据字段与展示**
- 现有：`config.refresh_mode`、`config.grayscale_256`、`brightness/brightness_max`、`amber/amber_max/warm_available`（暖光仅在正文亮度面板，不进设置）、`replace_rules`（推导启用/总数）、`Self::ssh_running()`、`config.font_path`、`store.dir`；`message`。
- 5 个控制项（按固定顺序）：屏幕亮度、刷新模式、SSH 服务、替换净化、256级灰阶。加只读信息区（排版提示、字体路径、数据目录，截断显示）与页尾“退出程序”。
- 进入 Settings tab 时重载 `replace_rules = store.load_replace_rules()`（保证计数正确，clamp `replace_page`）；SSH 状态每次渲染/进入用 `ssh_running()` 读实际 pid；亮度以 `brightness` 内存值为准（P1 可在进入时用 frontlight 实际值校准）。
- 排版设置（字号/行距/段距/字重/字间距/页边距/页眉页脚字号/标点/缩进/对齐/繁简/夜间模式）**绝不出现在 Settings**；字体/行距等只在 Reader 的“排版”抽屉（`layout_panel`）里。设置页只保留一行说明文字“排版设置只在阅读正文的『排版』面板中”。

**操作与点击逻辑**
- 屏幕亮度：右侧“- / +”按钮，每次 ±1，clamp `0..brightness_max`；通过 `frontlight::set_intensity` 写入；成功更新 `brightness/config.brightness`、保存 config、`last_brightness`（>0 时）、提示“屏幕亮度 x / max”；失败不改变数值，提示“亮度调节不可用: {e}”。到达 0 或 max 时对应按钮视觉禁用/no-op。行主体不动作。
- 刷新模式：右侧“- / +”（或统一“切换”按钮，UI 定）在 0 清晰 / 1 均衡 / 2 极速 / 3 全刷 间循环（- 相当于 +3 mod 4）；保存 config；提示“刷新模式：{名称}”；局部刷新。模式 3 下一次 present 自动全刷（fb 已支持）。
- SSH 服务：显示实际状态“开（端口 2222）/ 关”；右侧“开启/关闭”切换按钮 ≥60 高；调用现有 `/bin/sh /mnt/us/yuedu-eink/ssh/ssh.sh on|off`（沿用 `libc::system`，不引入 `std::process::Command`）；执行后**重新用 `ssh_running()` 读实际状态**，成功提示“SSH 已开启（端口 2222）/已关闭”，命令失败或状态不符提示“SSH 切换失败（请检查 ssh 脚本）”；不因命令返回 0 就假装已开。局部刷新。
- 替换净化：显示“X 条启用 / Y 条”；右侧“管理”按钮（宽 ≥200、高 ≥60）→ 重载 `replace_rules`、`replace_page=0`、清 `message`、`screen=Replace`、clean。空规则也可进入（在 Replace 内导入）。行主体不动作。
- 256级灰阶：显示“开（16级抖动）/ 关”；右侧“切换”/“开/关”按钮；切换 `config.grayscale_256` 并保存；若开启且 `refresh_mode==2`（极速 DU），附加提示“极速模式下灰阶不生效，切到清晰/均衡后生效”（依据 `fb.rs:230` DU 不抖动）；切换后 `flash=true` 全刷一次，使整屏统一应用/取消抖动；提示对应文案。
- **退出程序：保留**，位于页尾分隔线之后，作为次要/破坏性行（按钮 ≥60 高），文案“退出程序”；点击弹确认“退出阅读EINK？” detail “退出后会回到系统界面，阅读进度已自动保存”；确认时若 `reader.is_some()` 先调用 `save_progress()`，再 `self.quit=true`；取消无变化。理由：这是当前应用内唯一优雅退出入口，部署脚本（`deploy/README.md:54`）和“退出后恢复系统界面”依赖它；删除会让普通用户只能重启设备/SSH。若未来系统提供实体/系统级退出，可再评估移除。不得把退出放到其他页面或底部导航。
- 只读信息：字体路径/数据目录单行截断；说明文字可一条，不引入可点链接；长按/点击只读行 no-op。

**状态与边界**
- 无 worker pending 阻塞：设置本地操作（亮度/刷新/SSH/灰阶/退出）可用，即便后台搜索/发现正在跑；退出时 `WorkerClient Drop` 清理子进程。
- 硬件不支持/调用失败：亮度错误提示，数值回滚到实际值；SSH 脚本缺失/失败显示实际状态与错误提示；`warm_available=false` 不影响 Settings（Settings 不展示暖光）。
- 亮度/灰阶/刷新模式改动即时持久化，崩溃/重启后保留；排版配置仍由 Reader 面板负责，不与设置混用。
- 无 loading 页面态（SSH 同步执行短暂阻塞可接受）；无分页。大段路径/提示截断。

**刷新**：进入 Settings clean；亮度/刷新模式/SSH 状态改变 partial；256 灰阶切换 clean（`flash=true`）；弹窗打开/关闭 clean；进入 Replace 切屏 clean；提示条/信息行变化 partial。

---

### 3.8 BookDetail 书籍详情 + 换源列表（`Screen::BookDetail`）

**数据字段**
- 现有 `BookDetailState`：`source_url, source_name, book_url, toc_url, title, author, intro, latest, book_id: Option<String>, switching, switch_hits, switch_page, back`。
- 建议新增（内存态）：
  - `switch_loading: bool`（换源搜索中）、`switch_error: Option<String>`、`switch_wanted: bool`（取消标记，防迟到结果复活列表）、`switch_in_progress: bool`（选中候选后正在取目录/换源）。
  - `save_loading: bool`（“加入书架并阅读”的 `book_bundle` 进行中，用于禁用主按钮与显示加载文案）。
  - 可选展示字段（来自 `SearchBook`/`BookInfo`，P1）：`cover_url, word_count, update_time, kind`；不改行高时可不放。
- 详情展示：书名（最多 2 行）、作者（空显示“佚名”）、书源名、最新章（空省略）、简介（无显示“（暂无简介）”，按剩余高度截断带省略号）；主按钮文案由 `book_id.is_some()` 决定：“继续阅读”/“加入书架并阅读”；副按钮“换源”；顶部返回。校验 `book_id`：渲染/点击前若 `books` 中找不到该 id，则视为 `None`（避免点击静默无反应）。
- 换源候选行字段：`book.name`、`author/source_name`、`last_chapter`（与 SearchResults 同构）；过滤掉当前书源（`h.source_url == 当前 source_url`），同作者命中排前（现有排序保留）；不够当前列表用页面/总分页。

**操作与点击逻辑（详情视图，`switching=false`）**
- 顶部返回 → `detail.back`（SearchResults / Explore / Reader）；UI 底部“返回”调用同一函数；清空 `detail`；切屏 clean。
- 主按钮：
  - `book_id` 有效 → `open_book(id)`：加载本地章节文件（`store.load_chapters(id)`），成功清 `detail`、进入 Reader 并从保存进度继续；读取失败/空内容留在详情，显示错误横幅（不跳走），保留详情数据。若 `open_book` 找不到书，提示“书籍已不存在”并回退为未入库态。
  - `book_id=None` → 检查 `pending`（busy 提示，不发起）；检查书源存在（`source_from_json(d.source_url)`，否则错误“找不到书源”）；构造 `OnlineSearchBook { name: title, author, book_url, origin: source_url, last_chapter: latest, intro: intro, ... }`，设 `save_loading=true`，发起 `book_bundle`（`BundlePurpose::SaveOnline { source_url, sb, open_after: true }`，origin=`Screen::BookDetail`）。双击按钮由 `pending`/`save_loading` 拦截。
    - 结果：`toc_err` → 停留详情，`save_loading=false`，错误横幅“加载目录失败: {e}”；目录为空 → “目录为空”；`book_bundle` Err → “加载书籍信息失败: {e}”；按钮恢复。成功 → 保存章节与 `library.json`；`open_book(id)` 进入 Reader；若因章节读取失败则留在详情并显示错误，`book_id` 已写入并在下次重试为“继续阅读”。
    - 若用户在等待中离开 BookDetail（切屏），`BookBundle` 的 origin 检查丢弃结果（现有）；需同时清 `save_loading` 并允许重新进入。
- “换源”按钮：先检查 `pending`（busy 提示，不进入换源视图）；标题为空 → 提示“书名为空，无法换源”；无启用可搜索书源 → 提示“没有可用的书源”；否则清空 `switch_hits/error/page`，设 `switching=true, switch_loading=true, switch_wanted=true`，进入换源候选视图，发起 `search_all`（`switch: Some(SwitchSearchCtx { cur_source, cur_book, author })`，origin=`Screen::BookDetail`）。请求启动失败 → 回退详情并提示，不留在空候选页。
- 换源候选视图（`switching=true`）：
  - 顶部返回/取消换源 → 设 `switching=false, switch_loading=false, switch_wanted=false, switch_error=None`，清 `switch_hits` 与提示；**留在 BookDetail 详情视图**（不离开页面）。若后台换源搜索仍在进行，迟到结果因 `switch_wanted=false` 被丢弃（必须修）。若 `pending` 是选源后正在换源（`switch_in_progress`）？取消仅允许在搜索/列表态；若正在取新源目录，可允许取消但后台 `BookBundle` 仍会在完成时落地（BundlePurpose::Switch），需用 origin+detail 仍存在且同一请求标记判断；建议在 `switch_in_progress` 时只显示加载提示，返回按钮设计为不可取消或由主 Agent 统一：P0 规定选源后页面显示“正在切换书源…”，禁止再次点候选，允许返回详情且结果丢弃（需在 detail 存 `switch_target_epoch`，见 4.2）。简化：选源后 `switch_in_progress=true`，返回/取消置 `switching=false; switch_wanted=false`，回调只有看到 `switch_wanted && switching` 才打开 Reader/改详情，否则丢弃。
  - Loading：`switch_loading=true` 且无结果时显示“正在搜索可换书源…”（不得显示“没有可换的书源”）；有旧候选时保留吗？每次进入换源已清空，无旧候选；不显示分页。
  - 搜索成功：过滤当前源、排序；写入 `switch_hits`、`switch_page=0`、`switch_loading=false`、`switch_error=None`；为空 → Empty 态（若 fail>0 提示“没有找到可换的书源（N 个书源搜索失败）”，否则“没有找到可换的书源”）+ 返回；非空 Ready，`flash=true`。
  - 搜索失败：`switch_loading=false`、`switch_error=Some("换源搜索失败: {e}")`，Error 态显示错误 + “重试”（再次 `run_switch_search`，需 `pending.is_none()`）+ 返回；不自动退出换源视图。
  - 点候选行：`pending` 时 busy 提示并停留；否则设 `switch_in_progress=true`（可复用 `switch_loading=true`+状态文案“正在切换书源…”），保留候选列表但禁用重复点击；发起 `book_bundle`（`BundlePurpose::Switch { hit, book_id, cur_title }`，origin=BookDetail）。启动失败清 loading 提示留在候选。
    - 结果 Err / `toc_err` / 目录为空：停留换源候选列表（hits 不丢），清 `switch_in_progress`，错误横幅“切换失败: {e}”/“新书源目录为空”；可重试/选其他候选/返回。
    - 成功且 `book_id=Some(id)`（已在书架）：按现有 `finish_switch_source` 更新章节、书名/作者/来源/URL/简介/最新章，按旧章名匹配尽量对齐章节（否则用旧章索引 clamp），`char_offset=0`，保存；清 `detail`，`open_book(id)` 进入 Reader 并提示“已切换书源”。书签保留（现有行为；跨源文本不同可能偏移的已知限制记录，不在本次处理）。
    - 成功且 `book_id=None`（未入库）：更新详情字段为新源（标题/作者/简介/最新章/URL/来源，空值回退旧值），清 `switch_hits`、设 `switching=false, switch_loading=false, switch_in_progress=false, switch_wanted=false, switch_error=None`，停留详情视图显示新来源；主按钮仍为“加入书架并阅读”；提示“已切换书源”；`flash=true`。
  - 候选分页/横滑：`R=11`（UI 方案 A：130px 行高），本地 clamp；loading/in_progress 时禁用；`flash=true`。
- 返回链：`back=SearchResults` 返回结果页（保留 page）；`back=Explore` 返回 Explore Books（保留列表/page/kind）；`back=Reader` 返回阅读页（Reader 状态未清，继续当前页）。从 Reader 详情换源成功后直接回 Reader（新书源章节由 `open_book` 从头加载）；从 Search/Explore 换源成功后进入 Reader（原有流程）；从 BookDetail 加入书架并阅读进入 Reader（返回书架，不回详情，避免栈循环）。

**状态与边界**
- 详情：Ready / 保存并打开 Loading（`save_loading`，主按钮文案“正在加载…”禁用，仍可返回？返回清 detail，结果丢弃）/ Error 横幅。简介/标题截断。
- 换源：Loading / Ready / Empty / Error / 切换中 Loading；取消标志；迟到结果丢弃；候选页越界 clamp；无源可换（pending 或标题空/无启用源）前置提示。
- 读不到章节/目录为空/书源不存在/worker 超时/退出均留原态+错误，不白屏。
- 超长简介不撑破按钮；错误横幅出现时按剩余高度重排简介行数（由 UI 保证，不在固定 y 写死）。

**刷新**：进入详情 clean；进入换源视图 clean；换源搜索落地 clean（`flash=true`）；loading→ready/error 首次状态切换 clean/局部横幅；候选翻页 clean；返回取消换源切回详情 clean；加入书架/换源成功进入 Reader 切屏 clean；错误/加载横幅 partial。

---

### 3.9 Replace 替换净化页（`Screen::Replace`，子页）

**数据字段**
- 现有：`replace_rules: Vec<ReplaceRule { name, group, pattern, replacement, is_regex, is_enabled, order }>`（`ReplaceRule` serde: `isRegex`, `isEnabled`）；`replace_page`。按 `order` 升序（导入后排序，同 order 保持稳定）。
- 每行展示：规则名（截断）、规则摘要 `pattern → replacement`（截断；可加“正则”/“@js”小标记，非必需）、启用状态、行尾启停控件。页头“启用 X / 共 Y 条”；导入说明副标题：“从 /mnt/us/replaces（也读取 /mnt/us/booksources）导入 Legado 净化规则 JSON”。空态显示完整字段说明（见下）。
- 进入页面：`replace_rules = store.load_replace_rules()`，`replace_page=0`（现有）；规则来自磁盘时保证顺序；不修改 config。

**导入语义（现有 `import_replace_rules` 行为需在文案中说明并对齐）**
- 读取 `/mnt/us/replaces` 与 `/mnt/us/booksources` 下顶层 `*.json`（UTF-8 BOM 容忍）；每个文件可为数组或单对象；对象含 `bookSourceName` 视为书源文件跳过；`pattern` 为空跳过。
- 字段：`name`（缺省“未命名规则”）、`group`（可选，仅保存/不参与展示必须）、`pattern`、`replacement`（缺省空）、`isRegex`（默认 false）、`isEnabled`（默认 true）、`order`（新规则缺省/0 → 当前数量+1）。
- upsert：以 `name + pattern` 匹配已有规则则更新并保留原 `order`；否则追加。全部按 `order` 排序保存到 `replace_rules.json`。
- 显示汇总“新增 A，更新 U，跳过 S（共 T 条）”；若两个目录都不存在/无 JSON → 明确提示“未找到规则目录或 JSON 文件”。导入后 clamp `replace_page`；有列表变化 `flash=true`。
- 运行时语义（供验收/说明，非本页编辑）：`@js:` 开头的 replacement 走 worker `apply_replace_js`（步长 flags=gm、is_script=true，同步 12s 超时）；否则 `isRegex` 用 regex 全量替换，否则字面替换；规则按 `order` 依次应用，仅启用规则；单条非法正则/JS 失败会跳过该条（日志记录），不影响其他规则。无设备端编辑器，规则修改通过重新导入完成（确保导入说明写清）。

**操作与点击逻辑**
- 顶部返回 → Settings；UI 三段条右端“返回设置”与顶部返回调用同一函数（无底部导航）。
- 顶部“导入规则”按钮（高 ≥60）→ 执行上述导入；同步；结果以页内提示+列表更新；不弹确认（仅新增/更新，不删除现有规则）。
- “全部启用”“全部停用”按钮：遍历所有规则设 `is_enabled`，保存，提示“已全部启用/停用”；保留页码；无规则时 no-op+提示；列表可见时整页状态变化 `flash=true`。
- 行尾启停控件（独立热区 ≥120×60，排除长按删除）：翻转该条 `is_enabled`，保存 `replace_rules.json`，更新页头计数；局部刷新（`flash=false`）。本地操作，不因 worker pending 阻塞。注意：切换后不会自动重排当前已阅读页面；新配置在后续章节分页/重新打开时生效（可在说明中提示）。
- 长按行主体（排除启停控件）→ 确认弹窗“删除净化规则 {name}？” detail “从本地净化规则列表移除；可重新导入 JSON 恢复”。确认：删除当前下标规则、保存、clamp `replace_page`、提示“已删除净化规则 {name}”、`flash=true`；取消无变化。
- 上一页/下一页/横滑：本地翻页，`R=10`（UI 方案 A：128px 行高，252 起），clamp，`flash=true`；不得保留旧 `SRC_ROWS=7/SRC_START=276` 硬编码。
- 行主体点击（非启停/非长按）：no-op（无编辑弹窗）；避免误触。

**状态与边界**
- 空态：无规则 → “暂无净化规则” + 完整说明：“把 Legado 导出的净化规则 JSON 放到 /mnt/us/replaces/（也会读取 /mnt/us/booksources/），再点『导入规则』。支持数组或单条对象，字段：name / group / pattern / replacement / isRegex / isEnabled / order；书源 JSON 会自动跳过。” 顶部导入按钮仍可用，分页隐藏。
- Ready；导入提示；启停；删除确认；页码越界 clamp；导入无变化提示“没有新规则（新增 0，更新 U，跳过 S）”。
- 不提供分组折叠/单条编辑/批量按组开关（P2）；“全部启用/停用”满足批量开关需求，保留。
- 若 `replace_rules.json` 解析失败被读成空列表，不得在用户未操作前自动写回空文件；P1 增加解析失败错误态/保护。
- 后台 worker pending 时允许导入/启停/删除（本地）；若正在 Reader 分页里有 @js 规则任务 pending，则页面本来不可达（Reader 内不开放 Replace），无冲突。
- 超长规则名/pattern/replacement 截断，行高固定。

**刷新**：进入 clean；单条启停 partial；全部启停/导入导致列表变/删除/翻页 clean；弹窗自动 clean；提示 partial。

---

## 4. 数据与代码层修改清单（建议，不改代码）

### 4.1 状态结构新增/调整

**`App`（`ui.rs` 内）**
- 复用：`books, sources, reader, screen, shelf_page/filter, source_page, message, flash, layout_panel, bright_toolbar, reader_chrome, dialog, pending, explore_*, ime, search_hits/search_keyword/search_page, detail, replace_rules/replace_page, brightness*、amber*、warm_available`。
- 新增/语义调整（除 `flash` 外均为内存态）：
  - `flash` → 强制整屏 clean（或改名 `force_clean`，全仓库统一；若保留名，必须让 `main.rs` 消费）。
  - 搜索：`search_loading: bool`, `search_error: Option<String>`, `search_ok: usize`, `search_fail: usize`, `search_truncated: bool`, 可选 `search_seq: u64`（当前搜索任务序号，防迟到结果；若用 `search_loading`+上下文比对可省）。
  - 发现：`explore_loading: bool`, `explore_error: Option<String>`, `explore_end_page: Option<i32>`。`explore_books` 在 loading 期间保留旧值。
  - 书库：`library_files: Vec<LibraryFile>`, `library_page: usize`；新增 `struct LibraryFile { path:String, name:String, size_bytes:u64, imported:bool, last_error:Option<String> }`（放 `ui.rs` 或 `model.rs` 均可，不序列化）。`scan_import` 改为返回/填充明细，不再只返回 last_err。
- `DialogAction` 增加 `DeleteBookmark { book_id: String, chapter: usize, char_offset: usize }`；现有 DeleteBook/DeleteFile/DeleteSource/DeleteReplace/Exit 保留。`DeleteFile` 建议改为带当前路径字符串（现有已是 String，够用）。
- `BookDetailState` 增加 `switch_loading: bool, switch_error: Option<String>, switch_wanted: bool, switch_in_progress: bool, save_loading: bool`；`back` 可收窄为 `ReturnTarget` 枚举或保留 `Screen` 并校验仅 SearchResults/Explore/Reader。可选新增 `cover_url/word_count/update_time/kind`。
- `ReaderState` 不需要新增字段；兼容现有书签页字段。
- 可选共享类型：`enum ReturnTarget { SearchResults, Explore, Reader }`；`struct ListSpec { top: i32, row_h: i32, rows: usize, ... }` 或常量/helper 函数。

**`PendingJob`（`ui.rs`）建议形态**
- `SearchAll { key, switch, origin, seq }`：`seq` 可选；保留 `switch` 上下文；普通搜索 `origin=SearchResults`。
- `ExploreKinds { source_url }`：增加来源 URL，结果落地前核对。
- `ExploreBooks { source_url, url_rule, title, page }`：增加来源 URL；结果落地前核对 Books 视图与当前 kind URL/source。
- `BookBundle { purpose, book_url, origin }`：保留；`Switch` 增加可选 `switch_epoch`（或只核对 detail 的 `switch_wanted/switching`）以处理选源后取消/离开；`SaveOnline` 核对 detail 仍在且 `save_loading`。
- `Chapter`、`CacheAll` 保持 Reader 现有逻辑不动。

**`Ime`（`ime.rs`）**
- 新增 `commit_all_pinyin(&mut self)`：循环 `split_prefix` 提交首候选，遇不合法前缀把剩余字母 `flush_pinyin`；保留 `clear/toggle_mode/push_space/backspace` 现有行为。`keyword()` 不变。

### 4.2 处理器与 worker 回调改动点

| 位置 | 改动要点 |
|---|---|
| `App::new`（`ui.rs:520`） | 初始化新字段；保留 config 迁移与存盘；Library 快照初值可空，进入 Library 时加载；启动时 `scan_import(true)` 可保留，但必须同步填充 `library_files`；首次进入 Library 仍按入口规则扫描一次（已导入文件按 `source_path` 跳过，不重复导入） |
| `scan_import`（726）/新增 `refresh_library`/`import_library_file` | 返回/写入每个文件的导入结果与错误；不要只保留最后一条；导入完成重载 `books`、更新 `library_files`、clamp `library_page`；删除文件后更新快照并清理相关 `reader/detail` |
| `open_explore_source`（1036） | 先校验 pending/worker，确认任务启动成功再清 state/切屏/设 loading；失败停留 Sources；ExploreKinds 请求带 source_url |
| `load_explore_books`（1055） | 改为 `explore_books_change(target_page)` + 内部 helper：保留旧列表、设 loading、错误保留旧页；P0 不取消 worker，仅忽略迟到结果 |
| `start_search_all`（1131） | 普通搜索：先 guard、commit 拼音/关键词由调用者完成；请求被接受后由调用者设 loading+hits 清空+切 SearchResults；支持 `origin=SearchResults`（或传显式 origin）。换源搜索：保持 switch 上下文，guard 后再设 `switching/switch_loading` |
| `finish_search_all`（1171） | 普通搜索：保存 ok/fail/truncated/error；落地条件=仍处搜索流程（`SearchResults` 或用户刚退回的 `Search`）且任务为当前；离开流程则丢弃并清 loading。换源搜索：仅当 `screen==BookDetail && detail.switching && detail.switch_wanted && !cancelled` 时写入 `switch_hits`/`switch_error`，并把 `switch_loading=false`；否则丢弃。错误也走页面错误态而非只写 message |
| `finish_save_online`（1086） | 成功打开 Reader 时清 `detail`；错误路径不清数据；`save_loading` 在成功/失败/丢弃时均复位；保存成功后可顺带刷新 Library 快照（若已加载） |
| `finish_switch_source`（1291） | 成功时清 detail/进入 Reader 或更新详情；失败不进入此函数（由 `on_worker_result` 处处理错误横幅）；取消/丢弃时不要调用它 |
| `on_worker_result`（1412） | 每个分支先做上下文匹配；不匹配只 eprintln 并清对应 loading；ExploreKinds/ExploreBooks 按 3.4 处理旧列表/错误/空页；BookBundle 的 Switch 增加 `switch_wanted/switching` 检查；提交成功设 `flash=true`，错误横幅 partial |
| `tap_search`（1665） | 键盘键位保留；搜索按钮改为 commit_all_pinyin + guard + 进入 SearchResults loading；清空/无候选提示；触摸矩形与新键盘布局由 UI 提供同一几何源 |
| `tap_search_results`（1722） | 动态 `R=11` 行命中；顶部返回与三段条“重新搜索”共用回 Search 的 helper（保留关键词）；分页/滑动共用 guard；底栏三段条由 UI 定 |
| `tap_bookmarks`（2684） | 顶部返回与三段条“返回阅读”共用回 Reader 的 helper；行主体跳转校验 chapter；删除改弹窗和按 (chapter,char_offset) 定位；动态 R=11；页码 clamp；空态仍可返回 |
| `tap_book_detail`（1747） | 返回逻辑分详情/换源两层；取消换源置 `switch_wanted=false`；`switch_error` 重试；主按钮 `book_id` 有效性重校验/loading 防重；候选分页动态 R |
| `tap_explore`（1601） | Kinds R=15 / Books R=11；分页/滑动共用 `explore_books_change`；loading 时忽略；空/错态；Kinds 顶栏/“返回书源”同回 Sources，Books 顶栏/“返回分类”同回 Kinds（各用同一 helper） |
| `tap_library`（2113） / `handle_longpress` Library | 使用 `library_files/library_page/ListSpec`（R=8，替换 `.take(8)`/固定 y/96 行步进）；行点击按状态导入或 no-op；长按确认删除并 clamp；>8 文件时使用分页条；保留底部导航，tab0 回 Shelf；触摸与 render 同源 |
| `tap_sources`（2160）/ `handle_longpress` Sources | 动态 R/页码命中；行尾开关独立热区排除长按；导入/bulk 后 clamp；行主体进入 Explore 先 guard；返回只通过根 tab 或 Explore，无顶部返回（根页） |
| `import_sources_dir`（2136） | 返回 added/updated/skipped 明细；缺失目录明确提示；空列表不覆盖；导入后 clamp `source_page`；保留未知字段 |
| `tap_settings`（2247） / `toggle_ssh`（2219） | 按 UI 卡片布局（5 控制卡 + 提示卡 + 退出卡）提供几何/热区；读取实际 SSH 状态；灰阶提示与 `flash=true`；退出弹窗确认前 `save_progress`；进入 Settings 时重载 replace 规则计数 |
| `tap_replace`（1796）/ `import_replace_rules`（1557）/ longpress Replace | 动态 R/页码 clamp；行尾开关独立热区且排除长按；导入/批量/删除 `flash` 规则；导入统计 added/updated/skipped；缺失目录提示与空态说明；删除确认 |
| `handle_event`（1843） | 扩展 `SwipeLeft/SwipeRight` 到分页列表页（按当前页 delta，共用 guard）；Search/Settings/BookDetail 详情忽略；Reader/Shelf 保持现有 |
| `nav_tap`（1866）/ `render_nav`（2801） | 允许 Shelf/Library/Search/Sources/Settings；映射保持 0→Shelf、1→Search、2→Sources、3→Settings（UI 文案“发现/我的”或改名“搜索/设置”均不改映射）；Library 保留 `render_nav(0)`，点书架 tab 回 Shelf；切 Sources 重载 sources+clamp；切 Settings 重载 replace_rules；点击当前 tab no-op |
| `handle_dialog_tap`（1982）/ `execute_dialog`（1995） | 新增 DeleteBookmark；DeleteSource/DeleteReplace 后 clamp 并 `flash=true`；DeleteFile 更新 library 快照/清理 reader/detail；Exit 前若 reader 存在保存进度后 quit |
| `render_*`（2792 起） | 全部列表页按 UI 方案 A 基线改用 ListSpec 生成行矩形（书签 11/搜索 11/发现分类 15/发现书籍 11/书库 8/书源 9/换源 11/替换 10）；顶部返回/三段分页条/禁用态/空/加载/错误/截断与 UI 预览一致；Library 保留 `render_nav(0)`，>8 文件时补分页条且不与说明卡/导航重叠；Settings 为 5 控制卡+提示卡+退出卡+灰阶提示；SearchResults/Explore/BookDetail 状态化渲染；不得改变 tap 使用的事实来源 |
| `reader_back_to_shelf`（2322）等 Reader 逻辑 | 不改业务；Toc/Bookmarks 返回 Reader 保持；退出 Reader 仍保存进度 |

### 4.3 主循环与刷新

- `main.rs`：在 `script_step`（`89`）、输入事件路径（`400` 附近）、worker 回调路径（`326` 附近）统一计算 `clean = 原有 clean_key/menu 判定 || app.flash`；`present(..., clean, page_turn, menu_open)` 后 `app.flash=false`。可抽 `fn present_app(...)` 避免三处漂移。`page_turn` 仍只对 Reader 生效；列表翻页靠 `flash/clean`，不要误传 `reader_page=true`。
- 不要改变 `fb.rs` 的阈值与波形；`grayscale_256` 在 `refresh_mode=2`（DU）不抖动是既有行为，UI 提示即可。
- 禁止新增定时器、动画线程、轮询渲染；异步只在 worker 结果到达时重绘一次。

### 4.4 Worker / IPC 复用与可选改动

- 复用操作：`explore_kinds`、`explore`（已有 page）、`search_all`、`book_bundle`、`content`、`apply_replace_js`；不需要新 crate/新进程封装。
- 可选（P1）：`yuedu-worker/src/main.rs` 的 `search_all` 响应增加 `"truncated": bool`（当前只到 120 条就停止收集，无法区分刚好 120 条与截断；UI 也可用 `hits.len() >= 120` 近似提示）。`yuedu-ipc/src/lib.rs` 的 DTO 当前够用；若 BookDetail 要显示封面/字数，直接从 `SearchBook`/`BookInfo` 复制到 `BookDetailState` 即可，不改 IPC 必需字段。
- 不新增 `std::process::Command`；SSH 沿用现有 `libc::system`，worker 沿用现有 `fork/execv` 封装。

### 4.5 存储兼容与迁移要求

- **不新增/不改名任何持久化字段**：`Book`、`Bookmark`、`ReadConfig`、`ReplaceRule`、`sources.json`/`library.json` schema 保持向后兼容；所有新状态均在内存，App 重启后重置。
- `ReadConfig`：保留现有 serde 默认值与 `load_config` 里的 `dither_v2` / 方案 A 尺度迁移，不得因设置页改版改动默认值或重置排版字段；亮度/刷新模式/灰阶切换立即 `save_config`。
- `library.json`：`Book` 字段不删不改；删除书只移除记录 + `books/<id>`（现有），删文件额外删源文件（Library 页语义）；旧书签数据继续按 `(chapter,char_offset)` 使用；若实现要新增字段必须 `#[serde(default)]` 或干脆不持久化。
- `sources.json`：原样保留未知字段；仅在切换启用时写入 `enabled`（保留原对象其他键）；导入 upsert 按 `bookSourceUrl`；旧数据无 `enabled` 视作 true；批量启停会显式为每项写入 `enabled`。
- `replace_rules.json`：继续使用 camelCase `isRegex`/`isEnabled` 与 `order`；导入保留已有 order；未知字段忽略但不影响现有字段；旧规则数据直接可读。
- 备份/损坏保护（P1）：`load_sources`/`load_replace_rules` 解析失败时不应被后续自动保存覆盖为空；错误时保留文件并提示，至少不能在无用户动作时写回。

---

## 5. 优先级与迭代拆分

### P0（统一改版必须完成，否则不算闭环）

1. **导航与返回拓扑**：按 UI 方案 A—Shelf/Library/Search/Sources/Settings 显示底部导航（映射不变，Library 高亮书架、点书架回 Shelf）；SearchResults/Explore/Bookmarks/Replace/BookDetail/Toc 无底部导航、顶部返回；顶栏返回与 UI 三段条右端动作共用同一 helper；BookDetail 两层返回与 `back` 校验。
2. **共享列表与分页**：`ListSpec`/行矩形单一来源；按 UI 方案 A 行数（书签 11/搜索 11/发现分类 15/发现书籍 11/书库 8/书源 9/换源 11/替换 10）接入分页/禁用态/空态/滑动 guard；修复 Library/Sources/Replace 硬编码与 `.take(8)`；Library >8 文件时补齐分页条；删除后页码 clamp。
3. **刷新信号**：`flash` 接入 `main.rs` 三处并清零；按 1.5 矩阵设 clean/partial；无动画/定时重绘。
4. **Search**：保留键盘 + `commit_all_pinyin` + 无可用源/空词错误 + 提交立即进 SearchResults loading；切 Search 流程外部时丢弃迟到结果。
5. **SearchResults**：loading/Ready/Empty/Error + ok/fail/truncated 持久字段 + 排序 + 分页/滑动 + 重新搜索 + 返回保留草稿 + 返回详情再回来统计不丢。
6. **Bookmarks**：动态分页、跳转校验、删除确认（按书签身份）、空态、返回 Reader、上下文缺失兜底。
7. **Explore**：pending 先守卫再进入、Kinds/Books 四态、保留旧列表的错误处理、空页探测/end_page、返回保留、迟到结果丢弃。
8. **Library**：快照+动态分页、自动扫描导入（保持兼容）与单项重试、长按当前页删除（确认/文件/记录/reader 清理/页码 clamp）、空态。
9. **Sources/Replace**：动态分页、单条启停独立热区、长按删除确认、导入/批量汇总、缺失目录提示、页码 clamp、pending guard 与未知字段保留。
10. **Settings**：5 项控制 + 实际状态/失败处理 + 灰阶极速提示 + 替换入口/计数重载 + 退出页尾确认并保存进度 + 明确不出现排版设置。
11. **BookDetail**：详情/换源四态、取消换源竞态修复、保存/切换 loading/error、`book_id` 失效回退、返回链、候选分页、成功/失败不丢数据。
12. **基础健壮性**：`open_explore_source`、`finish_search_all`、`on_worker_result` 上下文检查；错误/超时文案可重试；PDF 类无关功能不受影响。

### P1（紧接 P0，体验与健壮性）

- Search 在离开流程后提供“查看上次结果”入口（如保留缓存）；搜索历史/最近关键词（不持久化或单独评估）。
- Sources 可搜索能力标记、导入文件级错误汇总；Replace 规则“正则/@js”标记与最近导入文件列表；导入解析失败保护（不覆盖原 JSON）。
- BookDetail 封面/字数/更新时间/来源标签、详情进度“已读至第 N 章”、跨源切换提示“按章名对齐”；SearchResults “已在书架”徽标。
- Library 大批量导入的“正在扫描…”两阶段反馈、按目录来源筛选（P2 可再议）；Settings 进入时校准实际亮度与替换规则外部变化。
- `search_all` IPC 增加 `truncated` 布尔；TOC 统一支持滑动（若 Want 全列表一致）。

### P2 / 明确不做

- 搜索历史/拼音词组/系统输入法、搜索结果行内直接“加入书架/打开”（P0 统一走 BookDetail；已有 `SaveOnline open_after=false` 可复用但需额外按钮与二次网络确认）、封面图片加载（无图片解码/网络封面流程，保持标题封面块）、简介滚动、规则编辑/新建、按组批量启停、导入进度条、自动更新的书源目录。
- 不做 WebView、浏览器、外部进程/新依赖、自动翻页/动画。

### 多 Agent 文件归属与集成建议

现状：UI Agent 已产出 `design/remaining-pages/overview.html`、`preview.js`、`preview.css` 与 11 张 `preview-*.png`（方案 A「墨线清单」），本文已按其中的行数/行高/导航/三段条/退出卡对齐；最终像素与组件视觉仍归 UI Agent。

`ui.rs` 同时含渲染与逻辑，且相互依赖（列首尾/几何、回调用字段）；为避免两个 Agent 同时改同一文件冲突，建议如下：

1. **主 Agent 先落“契约骨架”**（单次 patch，建议集中在一个提交/补丁）：
   - `ui.rs` 顶部的 `ListSpec`/各页 `*_ROWS` 常量与行矩形函数、`ReturnTarget`、所有新增字段/枚举（App、BookDetailState、DialogAction、PendingJob 上下文）、共享 helper 签名（`page_count/clamp_page`、`refresh_library`、`explore_books_change`、`switch_cancel` 等，可先 stub 保证编译）。
   - 以 UI 预览稿的行数/行高/顶部栏/三段条/安全区几何为基线写入 `ListSpec`；UI Agent 在契约内再调像素并回写任何几何变更。契约冻结后双方按区域改。
2. **功能 Agent（下一实现角色）负责**：`ui.rs` 的 `App::new`、`scan_import`、搜索/发现/详情/书库/书源/净化/设置的状态辅助、`tap_*`、`handle_event`、`handle_longpress`、`handle_dialog_tap`、`execute_dialog`、`nav_tap`、`on_worker_result`、`finish_*`；`ime.rs`；`storage.rs`（Library 明细/保护）；`main.rs`（clean 消费）；`yuedu-worker` 仅 P1 truncated（需主 Agent 安排）。
3. **UI Agent 负责**：`ui.rs` 的渲染区（`render_*`、`draw_*` helper、列表行/顶部栏/分页条/空加载错误视觉/禁用态/截断/按键与行高）；`draw.rs`/`icon.rs`（若需图标）。UI Agent 不得发明新动作/改业务字段；只消费契约里的字段与 helper；如果 UI 改了几何常量，必须同步回契约并让 tap/longpress 复用。
4. **冲突控制**：严格串行合并到 `ui.rs` 时，先功能 Agent（完成状态机与接线）再 UI Agent（视觉/几何）或反之均可，但`ui.rs` 同一时刻只允许一个写者；若必须并行，使用独立 worktree 并明确“功能 Agent 不改渲染区函数，UI Agent 不改 handler/字段”，由主 Agent 做 cherry-pick/冲突合并。`ime.rs/storage.rs/main.rs` 归功能 Agent；`draw.rs/icon.rs` 归 UI Agent。
5. **主 Agent 集成验收**：按第 6 节，用模拟脚本/截图+JSON 数据检查真实交互；确认没有页面白屏/返回错位/迟到结果污染/刷新滥用，再做真机回归。

---

## 6. 验收用例清单

> 未实现前均为待执行用例；本次设计未运行构建或真机。执行建议：使用独立测试数据目录（`YUEDU_DATA`/`--data`）启动主机/模拟器或真机，采用 `--script` 的 `tap / longpress / swipe / wait / dump`（`main.rs` 已支持）驱动并检查屏幕文字、`library.json / sources.json / replace_rules.json / config.json` 与进程日志；坐标按最终 UI 几何重算。每个用例要求：无崩溃、无白屏、无越界重叠文字、首次/末页按钮禁用正确。

### 6.1 导航与公共交互

- [ ] 底部导航按 UI 方案 A：Shelf、Library（高亮书架）、Search、Sources、Settings 显示 4 项（文案“书架/发现/书源/我的”，若改名“搜索/设置”同步验收）；点“发现”进 Search、点“我的”进 Settings；Library 点“书架”回 Shelf；Explore 不能从底部 tab 进入，只能从 Sources 条目进入。
- [ ] SearchResults、Explore、Replace、Bookmarks、BookDetail、Toc **无底部导航**；顶栏左侧返回可达约定上一层；UI 三段条右端“重新搜索/返回阅读/返回书源/返回分类/返回设置/取消换源”与顶部返回行为一致、状态清理一致（同一 handler）；BookDetail 详情底部“返回”与顶栏返回结果一致。
- [ ] 顶栏返回热区在 1272×1696 下可稳定点击；分页列表的上一页/下一页/页码与滑动结果一致（左滑下一页、右滑上一页）；首/末页按钮置灰且点击 no-op；滑动越界 no-op。
- [ ] 弹窗打开时点击底层列表/开关/分页无效；取消无副作用；确认仅执行一次；取消/确认都回原页面且页码已 clamp。
- [ ] 在搜索/发现/加书等 worker pending 期间点击其他网络按钮出现“正在处理中…”且不切空白页；本地开关/设置/书库操作仍可用。
- [ ] 长按阈值：按住行尾部开关 600ms 不触发删除确认；按住行主体 600ms 触发确认；轻点行尾开关只切换、不跳转详情/发现。
- [ ] 空数据页（书签/搜索结果无结果/发现无分类无书籍/书库无文件/书源无数据/净化规则无数据）均有空态文案与返回/重试/导入路径，不显示上一页/下一页死按钮。
- [ ] 所有含长标题/长作者/长 URL/长简介/长规则名/长文件名的用例行高不变、不横向溢出、按钮不被挤压。

### 6.2 逐页用例

**Bookmarks**
- [ ] Reader 无书签进入显示空态；正常返回 Reader 原位；reader 缺失直接回 Shelf 不白屏。
- [ ] 正文加入两页书签后进入书签页，条目按章节升序、章名/摘录正确；点第一条跳回对应章节/页；点另一页（跨章、在线未缓存）显示 Reader 加载并最终定位；加载失败回退上一 Reader 页并提示。
- [ ] 删除书签：取消不删；确认后列表少一项、JSON 同步、末页唯一项删除后自动回上一页；按 20+ 条跨页验证分页与滑动。
- [ ] 损坏书签（chapter 越界）点击提示位置失效并留在列表，可删除。

**Search**
- [ ] 空输入点“搜索”提示“请输入搜索关键词”，不切页不建任务。
- [ ] 拼音连打（如 `sanguo`）直接点“搜索”：先贪心提交为“三国”再搜索，而非搜索拼音字母；候选点选/退格/清空/空格/拼音↔英文切换均正常；无候选时提示合理。
- [ ] 无启用可搜索书源（全部停用或无 searchUrl）时点搜索给明确提示，不发起 worker、不误报“没有搜索到书籍”。
- [ ] 提交后面板立即进入 SearchResults 加载态；加载中返回 Search 保留关键词；停留 Search 时结果完成自动进 Results；若切到其他根 tab 再完成，结果被丢弃、不跳屏、不写其他页提示。
- [ ] 再次输入并提交会覆盖上轮结果并清空旧统计/错误/page；失败启动（worker 不可用时）留在 Search 且草稿仍在。
- [ ] 从 SearchResults 返回/重新搜索回到 Search 时关键词与模式保留；从其他 tab/Shelf 搜索入口新进入时按约定清空草稿。

**SearchResults**
- [ ] 多源搜索返回命中时：条目显示书名/作者/来源/最新章；精确匹配标题排在仅包含之前；ok/fail 统计显示；部分源失败有警告条；命中 ≥120 条出现截断提示。
- [ ] 点击结果进 BookDetail 再返回：仍在同页、同 hits、统计与错误条不丢。修改关键词重新搜索后回到第 1 页。
- [ ] 无结果：所有源成功但 0 命中显示空态；全部源失败或 worker 超时/进程退出显示错误态与“重新搜索”，不显示成“没有找到”。
- [ ] 分页：>1 页正常前后翻/滑动；末页禁用；刷新后 page 不越界。
- [ ] 搜索返回时若用户在别的页面：不出现结果页偷跳、不产生无关页面提示；pending 结束后可继续发起新任务。

**Explore**
- [ ] 书源页无 pending 点条目进入 Explore：先显示 Kinds loading，分类成功/空/失败三种状态分别正确；空/失败有重试和返回书源；非 URL 型分类不显示。
- [ ] 已有 pending 时点书源条目：停留 Sources + busy 提示，不出现空白 Explore；pending 结束后仍可正常进入。
- [ ] 分类超过一页可翻页/滑动/clamp；点分类后 Books 首次 loading 不误报“没有找到书籍”；成功显示行字段；点书籍进详情，返回后 Explore Books 的列表/页码/分类标题保持；再返回 Kinds 保留 Kinds 页码；再返回 Sources 保留 source_page。
- [ ] Books 第 2 页成功；第 3 页为空时保留第 2 页内容并提示“没有更多了”、禁用下一页；翻回第 1 页后仍可翻到第 2 页且无法越过 2。
- [ ] 翻到第 2 页失败时保留第 1/当前页列表+错误横幅，不丢列表不跳空；首次加载失败给错误态与重试；重试使用正确目标页。
- [ ] Books loading 期间返回 Kinds 或 Sources：迟到结果被丢弃，不把页面切到 Books、不改无关页 message；loading 清理正常。
- [ ] 禁用书源进入 Explore 行为符合约定（默认允许）。

**Library**
- [ ] 空目录进入显示空态 + 路径提示；放文件后点“重新扫描导入”或重进自动导入：新文件变已导入、书架可读、汇总数量正确。
- [ ] 超过旧上限 8 个文件（如 20 个）跨页显示，上一页/下一页/滑动正常；长按第 2 页文件能准确命中并弹对应文件确认（修复 take(8)）。
- [ ] 未导入/失败文件点击仅导入该文件并更新状态；重复点击已导入行无副作用不跳页；坏 EPUB/TXT 只标记该行失败不阻塞其他文件，修正文件后重试成功。
- [ ] 长按删除文件：取消无变化；确认后文件从磁盘消失、对应书架记录与 `books/<id>` 删除、列表刷新并 clamp 页码；已导入/未导入的确认 detail 文案区分正确；若删的是当前 Reader 书，reader 被清且无悬空数据。
- [ ] 外部先删文件再确认删除：按“已不存在”移除记录并提示；无权限/只读错误时保留文件与书架记录。
- [ ] 扫描/导入/删除过程中 worker pending 不影响本地操作；页面 render 不反复触发磁盘扫描（日志/性能观察）。

**Sources**
- [ ] 首次无书源空态正确；导入目录缺失提示；放数组/单对象/BOM JSON 后导入：新增/更新/跳过统计正确，旧未知字段保留，更新不重复追加，空/无效 JSON 不破坏现有列表；导入后页码 clamp。
- [ ] 单条开关切换即时写 `sources.json`（旧缺省 enabled 视作 true）；页头“启用/总数/可搜索”更新；仅局部刷新；不会打开 Explore；长按开关区域不弹删除。
- [ ] 全部启用/全部停用作用所有条目并保存、保留页码、整页刷新；空列表 no-op。
- [ ] 长按行主体弹对应书源确认；取消无变化；确认删除并保存、末页唯一项删除后页码回退；删除后 Explore 迟到的旧任务结果被丢弃。
- [ ] pending 时点行主体停留 Sources + busy 提示，不重置当前 Explore state；worker 空闲后可进入 Explore。
- [ ] 20+ 书源跨页/滑动/边界禁用/页码 clamp；切换到 Sources tab 能看到外部修改后的 sources.json。

**Settings**
- [ ] 从各入口进入 Settings：仅显示亮度/刷新模式/SSH/替换净化/256级灰阶 5 张控制卡 + 提示信息卡 + 退出程序卡 + 底部导航；没有任何排版/字号/行距/夜间模式控件；排版提示文案存在（UI 预览稿中的退出卡保留）。
- [ ] 亮度 -/+ 每次 1 档、边界禁用/不越界、写 frontlight 且 config 持久化；硬件不可用/失败时数值不变并显示错误。
- [ ] 刷新模式 -/+ 在 清晰/均衡/极速/全刷 循环并持久化；后续刷新行为符合模式；模式 3 触发全刷。
- [ ] SSH 显示真实状态；点击切换后重新读取实际状态，成功/失败/脚本缺失提示正确，不出现假“已开启”。
- [ ] 替换净化行显示准确启用/总数（外部改文件后切回 Settings 重载）；点“管理”进入 Replace 第 1 页；Replace 返回 Settings 不丢基本状态。
- [ ] 256 级灰阶切换持久化并触发全屏刷新；开启且刷新模式=极速时有“不生效”提示；切回清晰/均衡后抖动生效。
- [ ] 退出程序：取消不退出；确认后（有 reader 时）进度已落盘、进程退出、worker 被清理；从系统返回后阅读进度保持；底部导航无退出入口。

**BookDetail / 换源**
- [ ] 从 SearchResults 打开详情：未入库主按钮“加入书架并阅读”；已在架的相同 source_url+book_url 显示“继续阅读”；从 Explore 打开 back 返回 Explore Books 原页；从 Reader 菜单“换源”只对在线书开放且返回 Reader。
- [ ] 未入库点击“加入书架并阅读”：请求期间按钮禁用/显示加载，重复点不重复发；目录失败/空/超时/worker 错误都留在详情并显示错误、数据不丢；成功保存书架/章节并进入 Reader；返回书架后可见新书并可从进度继续。
- [ ] 已入库“继续阅读”进入 Reader 对应进度；若 `book_id` 对应记录已不存在，回退为未入库按钮文案而非静默无反应。
- [ ] 点“换源”：若有其他 pending 则 busy 停留详情不切空视图；无启用源/标题空给前置提示；正常进入候选视图先显示“正在搜索可换书源…”而非“没有可换的书源”。
- [ ] 换源搜索成功：过滤当前源、同作者优先、候选总数/分页正确；过滤掉当前源后为空显示 Empty；搜索失败显示 Error + 重试，重试成功可继续；换源搜索过程中按返回取消，之后迟到的成功/失败结果不得重新弹出候选或写 message。
- [ ] 候选换源：点击后显示“正在切换书源…”且不能重复点；取详情/目录失败、目录为空、超时停留在候选列表并保留旧 hits，可换选或取消；返回详情/离开 BookDetail 后迟到结果丢弃。
- [ ] 已在架书换源成功：章节目录/元数据/进度对齐（按旧章名或 clamp）、保存后直接进 Reader 并提示“已切换书源”；书签保留；返回 Reader/Shelf 行为正确。
- [ ] 未入库书换源成功：详情更新为新来源/标题/作者/简介/最新章，停留详情显示“加入书架并阅读”，返回仍回原来源页；再次加书使用新来源。
- [ ] 详情页长标题（≤2 行）/长简介/空作者/空最新章/空简介显示正确，截断不遮按钮；错误/加载横幅出现时按钮仍可点/禁用状态正确。

**Replace**
- [ ] 空态显示完整导入路径与字段说明；顶部导入按钮仍可用；分页隐藏。
- [ ] 从 `/mnt/us/replaces` 与 `/mnt/us/booksources` 导入：跳过书源 JSON、支持数组/单对象、按 name+pattern upsert 且保留原 order、新规则排序；汇总新增/更新/跳过正确；缺目录时明确提示且不清空现有规则。
- [ ] 单条启停立刻写 `replace_rules.json` 并更新启用计数，局部刷新，不展开编辑；长按启停区域不弹删除；长按行主体弹对应规则确认。
- [ ] 全部启用/停用保存并刷新列表；删除确认后保存、clamp 页码、末页唯一项回退；空文件/损坏 JSON 不导致现有规则被自动清空（若 P1 保护尚未实现，记录已知风险）。
- [ ] 20+ 规则跨页/滑动/边界正确；切回 Settings 计数同步；新规则在重新打开/重排正文时生效（`@js:` 与 regex 按现有规则执行，错误规则不影响其他）。

### 6.3 刷新、性能与真机/模拟器回归点

- [ ] 根据 `fb` 日志核验：切屏/弹窗必 full；列表翻页/批量/结果落地 full；单条开关/设置值变化/提示为 partial（脏矩形不扩成全屏）；改变 256 灰阶 full；不会在一次事件里出现连续两次 `present`。
- [ ] 空闲时无持续重绘/轮询 CPU；网络 loading 期间无动画定时刷新；收到进度不触发无意义 render。
- [ ] 在刷新模式 0/1/2/3 下分别做 20 次列表翻页与单条切换：无残影累积、无画面撕裂；极速模式下 256 灰阶如提示一样不生效；模式 3 每次刷新全刷。
- [ ] 真机/模拟器：输入坐标缩放（`input.max_x/y != SCREEN_W/H`）下所有按钮热区仍准确；600ms 长按与 140px 滑动阈值在真实触摸上不误触发（尤其行尾开关+长按、分页条+滑动）。
- [ ] 旧数据兼容回归：拿旧 `library.json`（含旧书签）、旧 `config.json`（旧尺度/缺少新字段）、旧 `sources.json`（无 enabled、含未知字段）、旧 `replace_rules.json`（camelCase）直接启动：不丢数据、不触发迁移破坏、书签/进度/启停状态正确；切换设置后配置字段完整。
- [ ] 旧 `replace_rules.json` 的 @js 规则与正则规则在打开旧书时仍生效；替换导入不把书源 JSON 误当规则。
- [ ] 断开/缺失 worker（重命名 yuedu-worker 或设无效 `YUEDU_WORKER`）：搜索/发现/加书/换源给出页面级错误并可返回，不崩溃；重启 worker 后恢复。
- [ ] 超时场景（可临时压测/断网）：搜索超时、探索超时、bundle 超时、章节超时均按对应错误态/回退逻辑显示，不永久停留在 loading，不误跳页；超时后 pending 被清空，可重试。
- [ ] 休眠/唤醒（`on_suspend`）与退出：阅读进度落盘；退出程序后系统恢复由启动脚本处理（部署文档路径），再次启动回到书架且进度正确。

---

## 7. UI 方案对齐结果、剩余冲突与需主 Agent 裁决点

**已对照并写入上文的 UI 预览稿**：`design/remaining-pages/overview.html`、`preview.js`、`preview.css` 及 11 张 `preview-*.png`（方案 A「墨线清单」）。已对齐：底部导航沿用“书架/发现/书源/我的”且 Library 保留底部导航（高亮书架、无顶栏返回）；SearchResults/Explore/Bookmarks/Replace/BookDetail/换源/Toc 无底部导航；行数与行高按预览稿（书签 11×130、搜索 11×130、发现分类 15×96、发现书籍 11×130、书库 8×130+说明卡、书源 9×128、换源 11×130、替换 10×128、设置 5 控制卡+提示卡+退出卡）；顶栏返回与三段条右端动作并存但共用 handler；搜索自绘键盘保留；退出程序保留在设置卡；替换/书源顶部导入+全部启停、书库重新扫描+说明卡均与功能定义一致。

以下为合并时仍需主 Agent / UI Agent 明确或落实的点（不阻塞上述基线）：

1. **导航文案（非功能阻断）**：UI 预览沿用“发现 / 我的”，本文按 UI 对齐并把映射写死为“发现→Search、我的→Settings”，Library 属书架分组。若后续想改“搜索 / 设置”，只需改 `NAV_LABELS`/图标与验收文案；不改映射。请勿在保留“发现”文案的同时把 tab 改成 Explore，那会造成 Explore 无选中书源的问题。
2. **Library 超过 8 个文件的分页缺口（功能必须补）**：UI 预览只有 8 个文件行和底部说明卡（top 1320）与底部导航，没有分页条。功能要求所有文件可分页（不能退回 `.take(8)`）。合并时需 UI 明确分页条放哪：建议在超过一页时用三段条替换底部说明卡、或把说明卡与分页条整合在同一区域，且不得与底部导航重叠；同时保留“重新扫描导入”按钮与行内状态。
3. **预览稿中的示意数字/总数不能写死**：
   - SearchResults 预览“128 条 / 第 1 / 8 页”只是示意；worker 最多 120 条命中且无服务端分页，实际必须按 `search_hits.len()` 与 `R=11` 计算总页数，≥120 时显示截断提示，不能硬编码 128/8。
   - Explore Books 预览 meta“20 本 · 第 1 页”：worker `explore` 只返回当前页数组（无总数/总页数）。P0 应改为“本页 N 本 · 第 p 页”或仅“第 p 页”；若要“20 本/总页数”必须扩展 worker/IPC 协议（不建议 P0 做）。
   - Search 预览“6 个启用书源”应按 `enabled_source_values().len()` 显示“可搜索书源”，避免启用但不可搜索的书源被误算。
   - Explore Kinds 预览“42 个分类”可由完整 `explore_kinds` 向量得出，无问题；但分页后行数与标题计数需真实计算。
   - Library 预览“已导入 12 本”应按真实 `books`/扫描快照统计。
4. **Explore 非 URL 型分类的展示**：UI 预览的 Kinds 列表含灰色不可点行（“排行榜（非链接）”“分类索引”）。当前实现会过滤掉非 URL 类型（`kind_type()!=Url` 或无 `url`）。请二选一：P0 沿用“过滤不展示”（行数相应减少，预览灰行仅作视觉示意）；或 P1 保留并置灰、不可点击、不计入可进入分类（需数据保留非 URL 项并单独标 disabled，不能点击后提示“不是链接类型”）。主 Agent 裁决后同步 `explore_kinds` 过滤/计数与验收。
5. **Search 提交后的 loading 流程**：UI 预览未画 loading 态；本文功能要求“提交立即进 SearchResults loading，加载中返回 Search、若仍在搜索流程则完成自动展示、离开流程后丢弃”。若实现/UI 更希望停留在 Search 显示“搜索中…”再切 Results，需明确改这一条，避免在与本文不符的情况下验收 loading。
6. **按钮触控与分段条高度**：UI 预览多数按钮高 80px（符合 ≥60px），但 Bookmarks 删除按钮 104×64 可点；请确保所有行尾开关/删除/三段条高度 ≥60px（实际 64–80），长按删除排除行尾控件热区；行高 128/130 与 60px 触控要求兼容。搜索键盘按键预览 108×? 也须维持可点高度 ≥60。若 UI 微调行高/起点，务必回写 `ListSpec`，不要只改 CSS/绘制常量。
7. **滑动翻页的范围**：UI 稿未体现滑动。本文要求所有分页列表（含 Explore Books，受 loading/边界守卫）支持左右滑动；若主 Agent 决定 Explore Books 仅允许按钮以防误触网络请求，需在验收里明确例外，其他本地列表保持滑动。
8. **刷新级别与闪屏取舍**：本文要求列表翻页/批量/结果落地强制 clean 全刷（GC16）；UI 预览无法体现。若真机认为翻页全刷过闪，需在“残影风险/自动脏面积阈值/验收”之间重新裁定，并同步更新 1.5 与第 6 节；不能既不设 `flash` 全刷又宣称无残影。
9. **BookDetail 底部动作与简介截断**：UI 预览详情底部有“返回 / 换源 / 加入书架并阅读”，功能接受并把底部“返回”与顶栏返回绑定同一函数；简介区铺到 1548 但必须按实际剩余高度截断带省略号，不能让长简介顶到底部动作区（预览已有多段，实现时注意只画可容纳行数）。换源候选底部“取消换源”与顶栏返回同义，同样共用 cancel。
10. **退出程序保留**：UI 预览的“退出程序卡 + 二次确认”与本文一致，予以保留；不放到其他页/底部导航。若最终想删，需先提供替代优雅退出路径（现有部署脚本依赖退出后恢复系统 UI），属产品决策。
11. **版本号**：工作区 `main.rs` 自报 0.3.12，而任务简报写 0.3.11；功能设计以当前代码为准，发版前请主 Agent 核对版本号与部署包，不要因文案验收不一致。
