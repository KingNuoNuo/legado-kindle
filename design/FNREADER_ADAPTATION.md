# FnReader 适配方案（legado-kindle）

> 版本 v1 · 2026-12-23 · 对象：TZYLXS/FnReader 5.1.1（2026-12-14，接口自 4.0.21+ 稳定）
> 目标仓库：legado-kindle（legado-kindle-rs / legado-core / legado-ipc / legado-engine）

## 0. 结论

两条路线，先做 A 验证，再按需要做 B：

- **路线 A（P0，零代码验证，推荐先做）**：FnReader 自带「书源桥」——`GET /api/m/booksource?token=…` 返回一份标准 Legado 书源（纯 JSONPath 规则：`$.books[*]` / `$.book.*` / `$.chapters[*]` / `$.content`，token 在 URL 里，无 cookie / JS / WebView）。legado-kindle 的规则引擎已支持 JSONPath（`legado-core/src/parser/jsonpath.rs`、`rule_engine.rs` 的 `ParseMode::JsonPath`），先导入这条书源实测 5 个动作（搜索 / 详情 / 目录 / 正文 / 封面），大概率零改动可读。
- **路线 B（P1，原生「飞牛书库」模式，可选）**：设置里填 FnReader 地址 + token，Kindle 书架同步 FnReader 书架（`/api/m/shelf`），阅读时自动回传进度（`POST /api/m/progress`），可选跨书源搜索（`/api/m/search`）。适合想要「打开就是书架、进度双向」的体验。
- 两者都**不解决** WebView / Cloudflare 类书源——FnReader 也是无浏览器服务端引擎（README 已知限制第 5 条：依赖 WebView 的规则会被跳过）。
- FnReader 侧无需任何改动。

## 1. 现状与约束（仓库事实）

### 1.1 在线书数据流（路线 B 复用它）

- 书架模型：`legado-kindle-rs/src/model.rs` 的 `Book`（`is_online`、`format="online"`、`book_url`、`toc_url`、`source_url`、`cover_url`、`intro`、`latest_chapter`、`progress.chapter` …）。
- 阅读链路：`ui.rs` 约 2897 行 `WorkerRequest::Content`；`ui/online.rs` 的 `BookBundle`（详情+目录）、`SearchAll`、`Explore`、`Content`；`worker.rs` 的 JSON 行协议 → `legado-engine`（legado-engine）。
- 书源匹配：`ui.rs:2895` 用 `source_from_json(&book.source_url)` 找书源；在线书的 `source_url` 必须在 `sources.json` 里有对应书源。
- 书源导入入口：Web 管理端 `POST /importBookSourcesFromUrl?url=…`（`web.rs:974`）、`/mnt/us/legado-kindle/import/booksources/*.json`、书源页导入/粘贴。
- 规则引擎：`rule_engine.rs` 已覆盖 JSONPath 列表（`$.books[*]`）、JSON 字段（`$.name`、`$.a||$.b`）、`{{$.x}}` 模板、`@js:`、Jsoup 桥、`##替换##`。
- 当前缺口：没有 FnReader 专用设置/协议；没有远端书架与进度同步；worker 只有 `HttpGet { url, timeout }`（无自定义 header / JSON POST 的通用接口）。

### 1.2 FnReader 侧能力与限制

- 位置：`https://github.com/TZYLXS/FnReader`（Apache-2.0，Node.js 重写 Legado 规则引擎，端口 1122，可 fnOS FPK 或 deb amd64/arm64 部署）。
- 鉴权：`/api/m/*` 全部要 `X-Api-Token`（或 `?token=`）；token 在「设置 → 手机接入」查看/重置。
- 已知限制：依赖 WebView 的规则跳过；规则覆盖「冷门写法仍可能失败」；ARM 包未在真实 aarch64 验证；完整源码仅开放到 v2.5.4 的是 reader 服务器版，FnReader 本身是开源的（Apache-2.0）。
- 注意：FnReader 与 legado-kindle 的 Web 服务都默认 1122 端口（不同主机无碍，同机部署要错开）。

## 2. FnReader 接口速查（已核对 5.1.1 源码 server.js）

| 能力 | 路径 | 鉴权 | 说明 |
| --- | --- | --- | --- |
| 版本/接口列表 | `GET /api/m/info` | X-Api-Token | 返回 `{app, version, tokenRequired, endpoints}`，做能力探测用 |
| 书架 | `GET /api/m/shelf` | X-Api-Token | `{books:[{bookUrl,name,author,durChapterIndex,totalChapterNum,…}]}` |
| 跨书源搜索 | `GET /api/m/search?key=&group=&limit=` | X-Api-Token | 默认 8 源、最多 30 |
| 目录 | `GET /api/m/toc?url=` | X-Api-Token | 书架书目录 |
| 正文 | `GET /api/m/content?url=&index=` | X-Api-Token | 见 2.2 |
| 进度 | `POST /api/m/progress` | X-Api-Token | body `{bookUrl,index,pos,title}` |
| 封面 | `GET /api/m/cover?url=` | X-Api-Token | 服务端代理防盗链 |
| 书源 JSON | `GET /api/m/booksource?token=` | query token | 生成标准 Legado 书源（见 2.1） |
| 书源搜索 | `GET /api/m/legado/search?key=&page=` | query token | `{key, books:[{name,author,kind,intro,lastChapter,coverUrl,bookUrl}]}` |
| 书源详情 | `GET /api/m/legado/book?token=&u=&s=&n=` | query token | `u/s` 为 b64url(bookUrl/sourceUrl)，首次打开自动入 FnReader 书架（`addedBy:"apk"`） |
| 书源目录 | `GET /api/m/legado/toc?token=&u=` | query token | chapters 的 `url` 直指 `/api/m/content?token=…&url=…&index=i` |

### 2.1 书源桥生成的书源 JSON（`buildLegadoBookSource()`，server.js 约 3848 行）

    {
      "bookSourceName": "飞牛书库",
      "bookSourceUrl": "http://<fnreader>:1122/api/m/legado",
      "bookSourceGroup": "飞牛",
      "bookSourceType": 0,
      "bookSourceComment": "由 FnReader 自动生成：把飞牛书架/书源/缓存包装成阅读书源",
      "enabled": true,
      "enabledCookieJar": false,
      "enabledExplore": false,
      "header": "",
      "searchUrl": "http://<fnreader>:1122/api/m/legado/search?token=<TOKEN>&key={{key}}&page={{page}}",
      "ruleSearch": {
        "bookList": "$.books[*]", "name": "$.name", "author": "$.author",
        "bookUrl": "$.bookUrl", "coverUrl": "$.coverUrl", "kind": "$.kind",
        "introduce": "$.intro", "lastChapter": "$.lastChapter"
      },
      "ruleBookInfo": {
        "name": "$.book.name", "author": "$.book.author", "coverUrl": "$.book.coverUrl",
        "kind": "$.book.kind", "introduce": "$.book.intro", "lastChapter": "$.book.lastChapter",
        "tocUrl": "$.book.tocUrl"
      },
      "ruleToc": { "chapterList": "$.chapters[*]", "chapterName": "$.title", "chapterUrl": "$.url" },
      "ruleContent": { "content": "$.content" },
      "weight": 1, "customOrder": 100
    }

要点：

- `bookSourceUrl` = `{base}/api/m/legado`；`enabledExplore: false`（发现页不用）；`header: ""`（token 在 URL 里）。
- 搜索接口只消费 `key` / `group` / `limit`，**`page` 被忽略** → 只返回第一批结果。
- 正文用 `$.content`（服务端用 `\n` 拼好的段落文本），不是 `$.paragraphs[*]`。
- `/api/m/legado/book` 首次打开会自动把书加入 FnReader 书架（`addedBy: "apk"`），属预期副作用。

### 2.2 `/api/m/content` 响应（server.js 约 4166 行）

    { "bookUrl": "…", "title": "第49章 人妖", "index": 0, "total": 50,
      "prev": "", "next": "第48章 丐仙",
      "paragraphs": ["…", "…"], "content": "段落\n段落" }

`content` = `paragraphsToPlainText(cleaned.paragraphs)`，同时带 `paragraphs` 数组与 `markdown`（本地书链路才有 `markdown` 时）。

## 3. 路线 A：书源桥直连（P0，零代码）

### 3.1 操作步骤

1. FnReader「设置 → 手机接入」查看/重置 token。
2. 取书源：`curl "http://<fnreader>:1122/api/m/booksource?token=<TOKEN>" -o fnreader.json`。
3. 导入 legado-kindle（任选其一）：
   - Web 管理页 → 书源 → 网络导入：填 `http://<fnreader>:1122/api/m/booksource?token=<TOKEN>`（页面里就是 `x.open("POST", "../importBookSourcesFromUrl?url=" + encodeURIComponent(url))`，带 Web 密码时用 Basic/Bearer/X-Web-Auth）；
   - 或把 `fnreader.json` 放到 `/mnt/us/legado-kindle/import/booksources/` 走设备端导入；
   - 或书源页粘贴 JSON。
4. 搜索 → 点开详情 → 目录 → 正文 → 翻章 → 封面，逐项验证。

### 3.2 兼容性验证清单（逐项打勾）

| # | 验证点 | 预期/依据 | 失败时的修法 |
| --- | --- | --- | --- |
| 1 | `searchUrl` 模板 `{{key}}` `{{page}}` | `url_analyzer.rs` 模板替换 | 补模板替换/编码 |
| 2 | 响应 `application/json` | 引擎按 body 原文 `serde_json::from_str` | 检查 fetcher 编码/文本处理 |
| 3 | 列表 `$.books[*]` | `rule_engine.rs` JSONPath 列表（`search_books_json`） | 修 `jsonpath.rs`/列表求值 |
| 4 | 字段 `$.name` 等（列表项为 JSON 节点） | `jsonpath_first_string` | 同 3 |
| 5 | 详情 `$.book.name` 与 `tocUrl: $.book.tocUrl` | `BookInfo.toc_url` 从 JSON 取值并作目录地址 | 补 tocUrl 在 JSON 模式的路径 |
| 6 | 目录 `$.chapters[*]`、`$.title`、`$.url` | `parse_chapter_list_json` | 修 JSON 目录解析 |
| 7 | 正文 `$.content`（JSON body） | `ParseMode::JsonPath` 正文 | 若取空，改源规则为 `$.paragraphs[*]`（需引擎支持数组拼接） |
| 8 | 封面 `/api/m/cover?token=…&url=…` | 走 worker `FetchImage` / `CoverFromUrl` | 检查是否需要 Referer / 是否 302 |
| 9 | 详情自动入 FnReader 书架 | FnReader 设计如此 | 无需处理，文档注明 |
| 10 | 进度不回传 | 书源桥无进度规则 | 走路线 B 的 progress 上报；不推荐在 `ruleContent` 里塞 `@js` 发 POST（污染规则） |

### 3.3 书源桥的局限（写进说明/UI 提示）

- 只读 FnReader 书架（不能删书/管理书架）；
- 搜索只有第一批（`page` 未用，`group`/`limit` 不可配）；
- 进度不回传（FnReader 书架里的 `durChapterIndex` 不变）；
- token 明文出现在书源 URL（`sources.json`、导出 JSON 都会带）——提醒不要把带 token 的书源 JSON 分享出去；
- FnReader 必须开着且在同一局域网可访问（HTTP 明文）。

## 4. 路线 B：原生「飞牛书库」模式（P1）

### 4.1 目标体验

- 设置 →「飞牛书库（FnReader）」：地址、token、测试连接、启用、立即同步、回传进度；
- 启用后自动导入/更新「飞牛书库」书源（书源桥 JSON），书架出现 FnReader 的书（带「飞牛」标记）；
- 打开书 → 目录/正文走现有在线书流程；翻章/退出时回传进度；FnReader Web 端能看到进度变化。

### 4.2 配置与数据映射

新文件 `{data}/fnreader.json`：

    { "enabled": true, "base_url": "http://192.168.1.10:1122", "token": "…",
      "sync_shelf": true, "report_progress": true, "last_sync": 1766500000 }

`Book` 映射（复用现有字段，不改阅读路径）：

- `is_online: true`、`format: "online"`；
- `id`: `fnr_<hash(bookUrl)>`（避免与普通在线书 id 冲突）；
- `title` / `author` 来自 shelf；
- `book_url` = `{base}/api/m/legado/book?token=…&u=<b64url(bookUrl)>&s=<b64url(origin)>&n=<name>` —— 详情/目录/正文继续走书源桥规则，零新读路径；
- `source_url` = 书源桥的 `bookSourceUrl`（`{base}/api/m/legado`）→ `ui.rs:2895` 直接命中；
- `cover_url` = `{base}/api/m/cover?token=…&url=<urlencoded(bookUrl)>`；
- `progress.chapter` = `durChapterIndex`，`chapter_count` = `totalChapterNum`；
- 可选：`Book` 新增 `#[serde(default)] pub fnreader: bool` 用于书架标记；不加就按 `source_url` 前缀判定。

### 4.3 Worker 协议与实现

`legado-ipc/src/lib.rs` 新增：

    WorkerRequest::FnReader {
        action: String,   // info | shelf | progress | search
        base: String,     // http://ip:1122
        token: String,
        #[serde(default)] params: serde_json::Value,
        #[serde(default = "default_timeout")] timeout: u32,
    }

- `WorkerRequest::op()` 加 `"fnreader"`；
- `legado-engine/src/main.rs`：`"fnreader" => …` 调 `legado_core::service::fnreader::handle(...)`；
- 新模块 `legado-core/src/service/fnreader.rs`：
  - 复用现有 `reqwest::blocking::Client`（30s 超时、不校验证书同现有策略），请求头 `X-Api-Token`（优先 header，避免 token 进日志）；
  - `info` → `GET /api/m/info`（校验 token，返回 version/endpoints）；
  - `shelf` → `GET /api/m/shelf`（原样透传 books）；
  - `progress` → `POST /api/m/progress`，body `{bookUrl,index,pos,title}`；
  - `search` → `GET /api/m/search?key=&group=&limit=`（可选）；
  - 错误映射：401/403 → 「token 无效」；连接失败 → 「连不上飞牛书库」；409 → 「目录生成中，稍后重试」；其他非 200 → 原文截断。
- App 侧（legado-kindle-rs）：
  - `worker.rs`：`fnreader_request(...)` 封装（走现有 `send_job` 异步机制，别阻塞 UI）；
  - `storage.rs`：读写 `fnreader.json`；`merge_fnreader_shelf()` 把 shelf 书并入 `library.json`（新增/更新，不删本地有缓存的书；远端已删的书可选标灰/移除）；
  - `ui/settings.rs`：新设置区块（地址、token、测试、启用、立即同步、回传进度）；启用时自动 `GET /api/m/booksource?token=` 取书源 JSON 并按 `bookSourceUrl` 合并进 `sources.json`（等价于路线 A 的导入）；
  - `ui/library.rs` / `ui/render.rs`：书架「飞牛」角标（可选）；
  - `ui.rs` / `ui/reader.rs`：翻章/退出阅读时 `report_progress(book, chapter, pos, title)`，节流（同书 ≥5s，退出/切书强制 flush），失败静默重试一次；
  - `web.rs`（可选）：Web 管理页加「飞牛书库」状态/同步按钮。

### 4.4 各能力走哪条路

| 能力 | 路径 | 说明 |
| --- | --- | --- |
| 书架同步 | `/api/m/shelf` | worker `fnreader shelf` |
| 详情/目录/正文 | `/api/m/legado/book`、`/api/m/legado/toc`、`/api/m/content` | 复用书源桥规则，零新读路径 |
| 封面 | `/api/m/cover?url=` | 现有 `CoverFromUrl` / `FetchImage` |
| 进度上报 | `POST /api/m/progress` | worker `fnreader progress` |
| 跨书源搜索（可选） | `/api/m/search` | worker `fnreader search` |

## 5. 改动清单（文件级）

| 文件 | 改动 | 路线 |
| --- | --- | --- |
| `tools/fnreader_check.sh`（新） | 书源桥 5 个动作的 curl 冒烟脚本 | A |
| `legado-core/src/parser/*` | 仅当 M0 验证暴露问题时修 | A |
| `legado-ipc/src/lib.rs` | 新增 `WorkerRequest::FnReader` + `op()` | B |
| `legado-engine/src/main.rs` | 新增 `"fnreader"` 分发 | B |
| `legado-core/src/service/fnreader.rs`（新） | info/shelf/progress/search + 单测 | B |
| `legado-core/src/service/mod.rs` | `pub mod fnreader;` | B |
| `legado-kindle-rs/src/worker.rs` | `fnreader_request` 封装 | B |
| `legado-kindle-rs/src/storage.rs` | `fnreader.json` 读写、shelf 合并、自动导入书源桥 | B |
| `legado-kindle-rs/src/ui/settings.rs` | 「飞牛书库（FnReader）」设置区块 | B |
| `legado-kindle-rs/src/ui.rs`、`ui/reader.rs` | 翻章/退出上报进度（节流） | B |
| `legado-kindle-rs/src/ui/library.rs`、`ui/render.rs` | 书架「飞牛」标记（可选） | B |
| `legado-kindle-rs/src/model.rs` | `Book` 可选加 `fnreader: bool` | B |
| `design/FNREADER_ADAPTATION.md`（新） | 本文档 | — |

## 6. 里程碑与验收

- **M0（0.5 天）路线 A 验证**：PC 上跑 FnReader（`legado-web_5.1.1_amd64.deb` 或 fnOS FPK，`http://<pc>:1122`）；让 Kindle / 10.0.0.238 模拟器能访问（QEMU 用户网络用 10.0.2.2，或桥接/局域网 IP）；导入书源桥，跑通 搜索 → 详情 → 目录 → 正文 → 翻章 → 封面；记录 3.2 清单结果。
  - 验收：任意一本书能连翻 3 章；封面能显示；无「未找到对应书源」。
- **M1（0.5–1 天）兼容修补**：只修 M0 暴露的问题，补对应单测（`cargo test -p legado-core`）。
- **M2（2–4 天）路线 B v1**：设置页 + `fnreader.json` + worker `info/shelf/progress` + 书架合并 + 自动导入书源桥 + 进度上报。
  - 验收：填地址 + token → 测试连接通过 → 同步书架出现 N 本 → 打开一本读到第 3 章 → FnReader Web 端书架看到 `durChapterIndex` 更新；token 改错 → 明确报错；FnReader 关闭 → 已缓存章节仍可读，未缓存给出提示。
- **M3（可选）**：`/api/m/search` 跨书源搜索、Web 管理页状态面板、书架删除同步。

## 7. 风险与注意

- FnReader 迭代快（v5.x，接口文档标 4.0.21+）：用 `GET /api/m/info` 的 `endpoints` 做能力探测，不硬编码版本。
- 端口冲突：FnReader 与 legado-kindle Web 服务都默认 1122（不同主机无碍，同机部署要改端口）。
- token 安全：优先放 header；书源桥把 token 放 URL 是 FnReader 的设计，导出/分享书源前提醒去掉 token。
- HTTP 明文：仅局域网使用；不要公网直接暴露 1122。
- 副作用：打开搜索结果的详情会写入 FnReader 书架（`addedBy: "apk"`），属预期。
- 不解决 WebView / Cloudflare 源；这类源 FnReader 也会跳过。
- 验证环境：模拟器 10.0.0.238（PW6）；PC 上以 x86_64 deb 起 FnReader 即可。

## 8. 参考

- FnReader 仓库：https://github.com/TZYLXS/FnReader （Apache-2.0）
- 文档：`docs/手机接入API.md`、`docs/书源规则对照.md`、README 第 7 节「对外接口」/ 第 9 节「已知限制」
- 源码定位：`legado-web/app/server/src/server.js` — `buildLegadoBookSource()`（约 3848 行）、书源桥路由（约 5332–5460 行）、`/api/m/content`（约 4166 行）
- 本仓库：`legado-core/src/parser/jsonpath.rs`、`legado-core/src/parser/rule_engine.rs`、`legado-kindle-rs/src/web.rs`（`/importBookSourcesFromUrl` 约 974 行）、`legado-kindle-rs/src/ui.rs`（在线书 `Content` 请求约 2897 行）

## 9. 缓存同步（FnReader 侧能力，2026-12-23 补充）

### 9.1 方向一：客户端 → 服务端（FnReader 已有，专为 Legado 客户端设计）

- 接口：`POST /api/m/cache`，`X-Api-Token`，`layout: "legado"`（FnReader ≥ 4.0.17）。
- 请求体（裸 JSON，不支持 multipart；单次 ≤ 32 MB）：
  `{ layout, book:{bookUrl,name,author,origin,originName,intro,durChapterIndex}, coverData(base64), coverMime, chapters:[{index,title,url,file,raw}], images:[{name,data}] }`
- 服务端：原样存 `raw/<file>.nb`；转码出 `0001 标题.txt`（去标签、`<img>`→`[图片]`、去段首全角缩进、按行拆段）；`images/`；封面进 `covers/` 并回写书架；登记书架 `cachedDir` + `chapters[].file`；之后 `/api/content` 直接读本地文件。
- 合并：0.1.25+ 按 `workId = sha1(normName|normAuthor)` 合并多客户端/多源上传（章节并集、正文取更长、`variants` / `splitMismatch`、`raw/<srcHash>/`）；2.1.0+ 按 `bookUrl` 复用目录。
- 分支：本地已有同名电子书 → `{ok:true, skipped:true, reason:"local-ebook"}`；只有 TXT → `format:"txt"` + `text`（`via:"local-txt"`）；`skipIfLocal:false` 强制同步。
- 配套：`GET /api/books/cache`（每本缓存章节数/.nb 数）、`POST /api/cache/book`（清本书缓存）、`POST /api/cache/dedupe`（去重）。

### 9.2 方向二：服务端 → 客户端（没有缓存包同步，只有按章读 / 整本导出）

- 书源桥阅读时 `/api/m/content` 命中 FnReader 缓存（约 20 ms，带 `cached` 标记）→ Kindle 无需重抓源。
- 逐章批量：循环 `/api/m/content?url=&index=` 写入 Kindle 本地缓存。
- 整本：`POST /api/export/books-txt`、`GET /api/ebook/export`、`POST /api/download`（下载任务）、WebDAV `/dav`（Basic 密码 = apiToken）。
- 没有「把 FnReader 缓存目录打包下载」的专用接口。

### 9.3 对 legado-kindle 的落点（路线 B 可选动作）

- `WorkerRequest::FnReader { action: "cache_upload", ... }`：遍历 Kindle 本地章节缓存（`chapters.txt` 偏移索引 + 原文章节文本）→ 组装 `POST /api/m/cache`；`raw` 传原样文本、不预处理；按 32 MB 上限决定一次推整本还是只推已缓存章节（文档建议一次推完整本，分批可能产生「书名 (2)」目录）。
- `action: "cache_export"`（可选）：调 `/api/export/books-txt` 或逐章拉取，落到本地书库（TXT 导入）。
- 书源配置双向同步：`GET/POST /api/m/sources/sync`（`lastUpdateTime` 大者赢，相等服务端赢），首次 `POST /api/m/sources`；legado-kindle 书源 JSON 需保留/写入 `lastUpdateTime`。
- 验收：Kindle 缓存上传后 FnReader 网页端可读该书且 `withText == chapters`；同一本再传不产生重复目录（2.1.0+）。

