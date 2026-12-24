# BookOrbit 接入协议方案（设计稿）

> 状态：设计评审稿（未改代码）
> 目标：在 legado-kindle 的「我的 → 远程书库」新增「BookOrbit 书库」，完成书架同步、封面/文件下载阅读、阅读进度双向同步。
> 依据：BookOrbit 官方仓库 `bookorbit/bookorbit`（main 分支源码）与 `bookorbit.app` 文档、`bookorbit-mcp/docs/api`（对照 BookOrbit v3.10–v3.12 源码整理），检索日期 2026-12-24。

---

## 0. 结论（推荐方案）

采用 **「REST API（API Key）+ KOReader kosync 进度」** 双通道：

- **目录 / 元数据 / 封面 / 下载** → BookOrbit REST API，认证用 **API Key**（`Authorization: Bearer bok_…` 或 `X-Api-Key: bok_…`）；只需要 **Read 权限 + LibraryDownload 权限 + 对应书库范围**。
- **阅读进度双向同步** → BookOrbit 的 **KOReader kosync 兼容端点**（`/api/v1/koreader/syncs/progress`），认证用 BookOrbit 的 KOReader 用户名 / 密码（`x-auth-user` + `x-auth-key = md5(password)`）。
- 备选：**纯 OPDS 零开发接入**（把现有「OPDS 书库」地址填 `https://host/api/v1/opds`，使用 BookOrbit 的 OPDS 账号），只能浏览/下载，不能同步进度。可作为 M1 之前的临时验证手段，也可作为服务器版本较老（< v3.8，无 API Key）时的回退。

不采用 BookOrbit 官方 KOReader 插件的 `/koreader/plugin/*` 协议（catalog/dashboard/manifest/annotation exchange 等）：契约复杂、面向 KOReader 插件 UI 与批注交换，M1/M2 用不到；后续若要做高亮/书签双向同步再评估。

---

## 1. BookOrbit 协议面盘点

| 接口面 | 基础路径 | 认证 | 能力 | 适配性 |
| --- | --- | --- | --- | --- |
| OPDS 1.2（Atom） | `/api/v1/opds` | HTTP Basic，**专用 OPDS 账号**（与普通登录分离，用户名 ≥3、密码 ≥8）；需服务端开启 OPDS 且用户有 `opds_access` | 根导航（All/Recent/Random/Libraries/Collections/SmartScopes/Authors/Series）、`/catalog` 过滤分页（page/size，size 1..100）、`/search.opds` 搜索描述、封面（`?t=COVER_TOKEN` 签名链接）、下载（`/api/v1/opds/<bookId>/download?fileId=…`） | 与现有 `legado-core/src/service/opds.rs` 基本兼容；无进度同步 |
| REST API（JSON） | `/api/v1` | `Authorization: Bearer bok_…` 或 `X-Api-Key: bok_…`（API Key，v3.8+）；Key 有 Read / Read+Write、权限子集、书库范围、有效期；查询字符串里的 key 被忽略 | `/health`（公开）、`/auth/me`、`/app-info`、`/libraries`、`/books/query`、`/books/search`、`/books/{id}`、`/books/{id}/cover|thumbnail`、`/books/files/{fileId}/download|serve`、`/reading-progress` 等 | 推荐主通道；字段完整、JSON 易解析；下载需要 `LibraryDownload` 权限 |
| KOReader 同步（kosync 兼容） | `/api/v1/koreader` | `x-auth-user` + `x-auth-key`（= md5(明文密码) 的 32 位 hex；服务端也接受明文）；需 BookOrbit 用户有 `KoreaderSync` 权限且 syncEnabled | `GET /users/auth`、`PUT /syncs/progress`、`GET /syncs/progress/{document}` | 推荐进度通道；与 KOReader 官方 Progress Sync 协议一致 |
| KOReader 插件端点 | `/api/v1/koreader/plugin/*` | 同上 | 配对、目录看板、批量匹配、批注/书签 exchange、阅读时长统计、书籍状态/评分 | 复杂度高，留作 M3 可选 |

版本要求：API Key 自 **BookOrbit v3.8+**；`/reading-progress` 自 v3.6+；下面的示例对照 v3.10–v3.12。接入时用 `GET /api/v1/app-info` 的 `version` / `features` 做能力探测。

---

## 2. 配置与凭据

### 2.1 配置文件 `{data}/bookorbit.json`

```json
{
  "enabled": false,
  "base_url": "https://books.example.com",
  "api_key": "",
  "koreader_user": "",
  "koreader_key": "",
  "last_sync": 0,
  "report_progress": true,
  "device_id": ""
}
```

- `base_url` 规范化：去首尾空白与末尾 `/`；若用户粘贴了 `…/api/v1`、`…/api/v1/koreader`、`…/api/v1/opds` 自动截回 origin；只接受 http/https。`api_base = base_url + "/api/v1"`。
- `api_key`：`bok_` 开头 53 字符；设置页只显示掩码 / 留空表示保持不变，不在日志或错误文本中出现。
- `koreader_user` / `koreader_key`：BookOrbit「Settings > KOReader」里创建的 KOReader 凭据（不是网页登录密码）。`koreader_key` 存储用户输入的明文密码，请求时计算 `md5(密码)` 作为 `x-auth-key`（与官方插件一致）。
- `device_id`：首次保存配置时生成本机稳定 id（16 位小写 hex），用于进度请求的 `device_id` 字段。
- 是否进入备份：沿用 `fnreader.json` 的处理方式；如需要可在备份忽略项中排除凭据文件（待定，见 §8）。

### 2.2 测试连接（设置页「测试连接」按钮）

1. `GET {api}/health`（不带凭据，6–8s 超时）→ 200 且 `status=ok`；区分「服务器不可达」。
2. `GET {api}/auth/me`（带 API Key）→ 校验 key 有效；记录 `authenticationMethod`、权限列表、可见书库；若无 `LibraryDownload` 权限，提示「API Key 缺少下载权限」。
3. `GET {api}/app-info`（带 API Key）→ 取 `version` 与 `features`，低于 v3.8 提示升级或改用 OPDS。
4. 可选：`GET {api}/koreader/users/auth`（带 `x-auth-user` / `x-auth-key`）→ `{"authorized":"OK","username":…}`，用于验证进度同步凭据；失败不阻塞书架功能（`report_progress` 自动关闭并提示）。

错误中文映射：
- `401`：API Key 无效 / 已过期；或 KOReader 用户名或密码错误。
- `403`：`API_KEY_READ_ONLY`（Key 只读）、缺 `LibraryDownload` 权限、`Sync is disabled`（KOReader 同步被关闭）。
- `404`：书目/文件不存在，或进度摘要未匹配到 BookOrbit 文件。
- `429`：KOReader 认证失败限流，读取 `Retry-After` 秒后重试，提示稍后再试。
- 连接失败 / 返回 HTML（反代登录页）：提示「无法连接 BookOrbit（地址或代理检查）」。

---

## 3. 协议交互

### 3.1 书架同步（M1）

请求统一带 `Authorization: Bearer {api_key}`、`Accept: application/json`，直连（`no_proxy`，与飞牛/OPDS 一致；BookOrbit 多为局域网/自建反代）。

1. `GET /api/v1/libraries` → 可见书库列表（`id`、`name` 等）。M1 默认取全部可见书库，后续可加书库筛选（配置存 `libraries: [id…]`）。
2. `POST /api/v1/books/query` 分页拉取：
   ```json
   { "sort": [{ "field": "addedAt", "dir": "desc" }],
     "pagination": { "page": 0, "size": 100 } }
   ```
   - `page` 从 0 开始，`size` 1..100（M1 取 100；总上限 500–1000 本，超过提示按书库筛选/搜索）。
   - 响应解析兼容 `items` 与 `books` 两种键；每项取 `id`、`title`、作者（`authors` 为显示名数组，兼容 `string[]` 与 `{name}` 对象）、可选 `formats`/`seriesName`/`updatedAt`。
   - 循环直到取满 `total` 或达到上限；每页间隔/超时 20s。
3. 单本详情 `GET /api/v1/books/{id}`：取完整元数据与 `files` 列表（`fileId`、`format`、`size`、是否主文件等；字段名以实机响应为准，解析容错）。M1 可在用户点「阅读」时再查详情，避免同步时 N+1 请求；书架卡片直接用 query 结果。
4. 封面：`GET /api/v1/books/{id}/thumbnail`（或 `/cover`，带 Bearer）→ 二进制图片。M1 采用**按需抓取**：书架可见项异步请求 `bookorbit` worker 动作 `cover`，下载后调用 `save_cover_bytes(cache_dir, book_id, &bytes)` 写入本地封面缓存（`book_id` 用 BookOrbit 书目 id），App 正常走 `cover_cache` 加载；失败的封面走占位封面。避免同步时一次性打爆服务器。

### 3.2 下载与导入阅读

用户点「阅读/继续阅读」：
1. 若本地文件已存在（`source_path` 指向 `import/bookorbit/…` 且 is_file）→ 直接 `open_book`。
2. 否则 `GET /api/v1/books/{id}` 取 `files`，按优先级选择可读格式：
   `epub > azw3 > mobi > txt > html/htm`；PDF/CBZ/DjVu/有声书暂不支持（提示「BookOrbit 该书没有 legado-kindle 可读的格式」）。
3. `GET /api/v1/books/files/{fileId}/download`（Bearer；可能需要 `LibraryDownload` 权限）流式写盘到 `{root}/import/bookorbit/{safe_title}_{bookId}.{ext}`：
   - 文件名去非法字符、限长；先写 `.part` 再原子 rename；失败清理。
   - 记录文件大小与 SHA/大小校验（Content-Length 对比），写入 `source_path`。
   - M1 不复用 OPDS 的 `book_url` 下载链接（REST 需要 Bearer 头），直接由 `bookorbit` worker 动作 `download` 完成下载。
4. 复用 `store.import_path_with` 解析导入（章节/图片/封面写入缓存），把缓存迁移到 BookOrbit 书目 id（与 OPDS 的「下载→导入→迁移缓存→open_book」链路一致）：`store.rename_import_cache` / 现有 `save_chapters` 逻辑。
5. 打开正文；下载结果与进度、封面缓存保持。

### 3.3 阅读进度双向同步（M2）

**文件摘要**：`document` = KOReader `util.partialMD5(file)`（官方插件与 BookOrbit 文件哈希匹配都基于它；必须对**下载得到的本地文件字节**计算，BookOrbit 会登记实际下发的文件哈希）。算法：

```
step = 1024, sample = 1024
for i in -1..=10:
    offset = 1024 << (2*i)      # i=-1 → 256；i=0 → 1024；i=1 → 4096 … i=10 → 1073741824
    seek(file, offset); 读到最多 1024 字节，读不到（EOF）即停止
md5(顺序拼接的采样字节) → 32 位小写 hex
```
按需缓存：`{cache}/bookorbit-progress.json` 记录 `{ bookId: { fileId, digest, file_len, mtime } }`，文件未变时复用。

**拉取（打开书 / 收到进度回传前）**：
`GET {api}/koreader/syncs/progress/{digest}`，头 `x-auth-user`、`x-auth-key = md5(koreader_key)`。
- 200 返回 `{ document, percentage, progress, device, device_id, timestamp }`（`percentage` 为 0..1；`progress` 为 KOReader xpointer 字符串或 paged 页码字符串；无记录/未匹配时返回 `{}` 或 null 字段）。
- 映射到本机：`pct = clamp(percentage, 0, 1)`，`chapter = floor(pct * chapter_count)`，`clamp(0, chapter_count-1)`，`char_offset = 0`（近似落章；BookOrbit 的 xpointer 无法精确映射到 legado 的章内字符偏移；若后续需要，可按章内比例估算 `char_offset`）。
- 冲突策略（默认「远端较新则拉取，否则推送」）：
  - 拉取到 `timestamp > 本地已记录 last_remote_ts` 且本地自上次同步后无未推送改动 → 应用远端进度并刷新阅读页；
  - 本机有改动（`last_local_ts > last_remote_ts`）→ 不覆盖，改为推送本机进度；
  - 首次接入时以本机进度为准并在打开书后推送（避免刚接入就被远端旧位置拉走）。

**推送（章节切换 / 进度落盘后，节流 10s + 仅进度变化时）**：
`PUT {api}/koreader/syncs/progress`，头同上 + `Content-Type: application/json`：
```json
{ "document": "<partial_md5>",
  "percentage": 0.3765,
  "progress": "",
  "device": "legado-kindle",
  "device_id": "<bookorbit.json device_id>",
  "timestamp": 1798117747 }
```
- `percentage` 0..1（服务端 DTO 校验 0..1）；由本机 `(chapter + 章内比例) / chapter_count` 计算，保留 4 位小数。
- `progress` 可省略：BookOrbit 用它做章节解析（xpointer），legado-kindle 不生成 xpointer，省略后服务端按 percentage 更新文件进度；后续要跨客户端精确续读再接。
- 成功返回 `{document, timestamp}`；404 表示 digest 未匹配（文件哈希不在 BookOrbit 匹配历史，可能因为换过文件/手动下载），记录提示「BookOrbit 未匹配到该书文件，进度不同步」；401/403 停用进度直到用户修正凭据；429 按 `Retry-After` 退避。
- 失败不阻塞阅读；下次进度变化再试，不做持久离线队列（M2）。

### 3.4 备选：OPDS 零开发接入说明

现有「OPDS 书库」配置：
- 地址：`{base}/api/v1/opds`（或 `{base}/api/v1`，由现有 OPDS 模块按 Atom 解析）
- 用户名/密码：BookOrbit「OPDS 账号」凭据（需开启 OPDS Catalog Server、账号默认排序按需选择）。
- 注意：OPDS 条目封面链接自带 `?t=COVER_TOKEN`，保留 query 原样请求；下载链接为 `/api/v1/opds/{bookId}/download?fileId=…`（可能每文件一条）；搜索由 `/api/v1/opds/search.opds` 描述；大量子导航（Authors/Series）可能产生很多 Feed，现有 BFS 上限 `MAX_BOOKS=500` 需关注。
- 限制：没有进度同步；需要额外创建 OPDS 账号；账号依赖 `opds_access` 权限。

---

## 4. Worker / IPC / 代码落地清单

### 4.1 `legado-ipc/src/lib.rs`
新增变体（op 名 `"bookorbit"`）：

```rust
/// BookOrbit 书库：action = info | shelf | download | cover | progress_get | progress_put
#[serde(rename = "bookorbit")]
BookOrbit {
    action: String,
    base: String,
    #[serde(default)] api_key: String,
    #[serde(default)] koreader_user: String,
    #[serde(default)] koreader_key: String,
    #[serde(default)] params: Value,
    #[serde(default)] timeout: u32,
},
```
`op()` 返回 `"bookorbit"`；单测覆盖反序列化默认值与 `op()`（对齐 `fnreader_op_is_fnreader_and_fields_drop_op`）。

### 4.2 `legado-core/src/service/bookorbit.rs`（新文件）+ `service/mod.rs`
- `normalize_base(input) -> Result<String>`：剥离 `/api/v1`、`/api/v1/koreader`、`/api/v1/opds` 后缀；只允许 http/https；去空白与末尾 `/`。
- `handle(action, base, api_key, koreader_user, koreader_key, params, timeout, cache_dir, import_dir) -> Result<Value>`：
  - `info`：health → auth/me → app-info（+ 可选 users/auth），返回 `{ok, version, features, permissions, libraries, koreader_ok, errors}`。
  - `shelf`：libraries + books/query 分页，返回 `{libraries:[…], books:[{id,title,author,formats,series,coverUrl?}], total}`；支持 `params.library_ids` 过滤（M1 不强制）。
  - `download`：`params = {book_id, file_id, path/name}` → 流式下载到 `import/bookorbit/` 指定文件并返回 `{path, size, format}`；超时/大小上限（如 200MB）、`.part` 原子落盘。
  - `cover`：`params = {book_id, format?}` → `GET /books/{id}/thumbnail` 或 `/cover` → `save_cover_bytes(cache_dir, cache_book_id, &bytes)`。
  - `progress_get`：`params = {path, book_id}` → 计算 partial MD5（缓存摘要），`GET /koreader/syncs/progress/{digest}` → `{matched, percentage, progress, device, device_id, timestamp, digest}`；空对象/无记录返回 `matched:false`。
  - `progress_put`：`params = {path, book_id, percentage, progress?, timestamp}` → `PUT /koreader/syncs/progress` → 返回 `{document, timestamp}`。
- 复用 `LegadoClient::fetch_bytes` 还是自建直连 HTTP？现有 `fnreader/opds` 用独立客户端并设置 `no_proxy`（见 `service/opds.rs` 的 `client()`）；BookOrbit 同样直连 + 自定义头（Bearer / x-auth-user/x-auth-key / Accept），设置 20s 超时；图片/文件下载用流式（如可用 reqwest blocking `Response` 流）或现有字节读取后写盘（eBook 大小一般 < 100MB，M1 可先简化，M2 再流式）。
- MD5：`legado-core/Cargo.toml` 增加 `md-5 = "0.10"`（或已有间接 `md5` 依赖则复用）；封装 `partial_md5(path) -> Result<String>`。
- 单测：URL 规范化；auth 头/Escape（API Key 不进日志）；query 分页/字段容错解析；partial MD5 固定样例（用 Rust 计算与 Lua 算法手算/期望值对比，含小文件、>1GB 头尾采样、空文件）；进度映射（0..1、clamp、chapter 计算）；错误映射（401/403/404/429）；本地 TcpListener 桩模拟 BookOrbit 响应（对照 fnreader.rs 测试风格）。

### 4.3 `legado-engine/src/main.rs`
```rust
"bookorbit" => {
    let action = need_str(req, "action")?;
    let base = need_str(req, "base")?;
    let api_key = req.get("api_key").and_then(|v| v.as_str()).unwrap_or("");
    let koreader_user = req.get("koreader_user")…;
    let koreader_key = req.get("koreader_key")…;
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let timeout = need_i32(req, "timeout", 20).clamp(1, 120) as u32;
    let bo_dir = root_dir.join("import").join("bookorbit");
    legado_core::service::bookorbit::handle(&action, &base, api_key, koreader_user, koreader_key, &params, timeout, Some(&cache_dir), Some(&bo_dir))
}
```

### 4.4 `legado-kindle-rs`
- `ui/bookorbit.rs`（新，结构对齐 `ui/fnreader.rs` / `ui/opds.rs`）：
  - `BookOrbitConfig` 对应 `bookorbit.json`；`BookOrbitState`（config、status 0/1/2、error、loading、version、test_result/test_ok、input_field、back、last_report_*）。
  - `merge_bookorbit_shelf(lib, payload, base, now)`：新书写入 local 书库条目（字段见 §5）；已有书按 id 刷新元数据，保留本地进度/下载路径。
  - `start_bookorbit_sync` / `finish_bookorbit_sync`、`start_bookorbit_test`、`start_bookorbit_download` / 下载完成导入迁移并 `open_book`、封面按需抓取、进度拉取/推送节流。
- `ui.rs`：
  - `PendingJob` 增加 `BookOrbitShelf { started }`、`BookOrbitTest { started }`、`BookOrbitDownload { book_id, started }`、`BookOrbitCover { book_id }`、`BookOrbitProgressGet/Push { book_id, started }`。
  - `App` 字段：`bookorbit: BookOrbitState`、`bookorbit_base: String`、`bookorbit_search_on` 等；初始化调用 `load_bookorbit_config()`。
  - 书架筛选/侧栏：参照飞牛书（kind=6）/OPDS（kind=7）新增 **kind=8「BookOrbit」**；「全部/分类」排除 BookOrbit 书（`is_bookorbit_book` 按 `source_url == "bookorbit:{base}"` 判定）。
  - 进度钩子：在现有 fnreader 进度回传调用点（阅读进度保存/退出/后台）同步挂 BookOrbit 的推送（节流、仅当该书是 BookOrbit 书且本地已下载）；打开书时触发一次 `progress_get`。
- `ui/settings.rs` / 我的页左栏「远程书库」：新增第 3 张卡片「BookOrbit 书库」+ 设置子页（地址 / API Key / KOReader 用户名 / KOReader 密码 / 启用 / 回传进度开关 / 测试连接 / 立即同步），输入复用现有 IME 键盘目标（新增 `KeyboardTarget::BookOrbitUrl/ApiKey/KoreaderUser/KoreaderKey`）。左栏三卡需要检查行高与分组排版（当前分组 2 卡布局见 `design/settings-left-affordance.html`，加第 3 卡需复核）。
- 书架列表/网格：显示进度、来源「BookOrbit」、缓存/下载状态；点击按需下载。

---

## 5. 数据映射（library.json 条目）

| 字段 | BookOrbit 来源 | 说明 |
| --- | --- | --- |
| `id` | `format!("bookorbit_{:016x}", fnv1a(format!("{}|{}", base, book_id)))` | 稳定且避免多实例/换服务器冲突 |
| `title` | query 的 `title` | 保留完整书名（不做：/（ 截断） |
| `author` | 作者显示名数组拼接（"、" 或首作者） | |
| `format` | 选中的文件格式（epub/txt/mobi/azw3/html） | |
| `source_url` | `bookorbit:{base}` | 用于 `is_bookorbit_book` 判定与来源显示 |
| `book_url` | `{base}/api/v1/books/{bookId}`（逻辑地址，不直接用于无头请求） | |
| `source_path` | 下载后的 `{root}/import/bookorbit/…` | 空=尚未下载 |
| `cover_url` | 空或 `{base}/api/v1/books/{bookId}/cover`（仅展示） | 实际封面走 worker `cover` 写入 cover 缓存 |
| `is_online` | `false` | 读完下载后的本地文件（与 OPDS 一致） |
| `chapter_count` | 导入后由本地解析填充；同步时 0 | |
| `intro` / `latest_chapter` | description / 无 | |
| 进度 | 复用 `progress.chapter/char_offset` | 进度同步只读写它 |

状态/同步元数据（`{cache}/bookorbit-progress.json`）：每本的 `digest/file_len/mtime/last_local_ts/last_remote_ts/last_pushed_pct`。

---

## 6. 阶段划分与验收

**M1 书架 + 下载阅读（不涉及进度）**
- core 服务 `info/shelf/download/cover` + IPC/engine 路由 + App 设置页/同步/书架条目/按需下载导入/封面。
- 验收：mock BookOrbit 单测通过；210 模拟器（PW6）实测配置连接、同步 N 本书、下载 EPUB 并打开正文、封面显示；真机 10.0.0.147 安装验证。

**M2 进度双向同步**
- partial MD5 + kosync `progress_get/progress_put` + 冲突策略 + 打开/翻章钩子。
- 验收：mock 单测（摘要、clamp、冲突分支）；模拟器用 mock 服务验证推送/拉取；如环境允许，对真实 BookOrbit 实例验证（需用户提供测试实例或本地起服务）。

**M3 可选**
- 搜索（`GET /api/v1/books/search?q=` 或 OPDS search）、书库/收藏夹筛选、状态/评分回写（Write Key + `bulk-set-status`）、批注/书签 exchange、KOReader plugin 协议。

风险/限制：
- REST API 字段以具体 BookOrbit 版本为准（query 返回键 `items`/`books`、book detail `files` 结构需实机抓包核对，解析做兼容）。
- 进度只按百分比映射章，跨客户端（BookOrbit web/KOReader xpointer）可能落章近似；这是 legado-kindle 章内偏移模型决定的。
- 下载需要 API Key 的 `LibraryDownload` 权限；KOReader 进度需单独凭据与 `KoreaderSync` 权限；两者缺一时分别降级（不能下载/不能同步进度，但可浏览/可下载）。
- 反代 HTTPS 证书、局域网直连（no_proxy）与现有 fnreader/opds 保持一致处理。

---

## 6.1 实施记录（M1+M2 已完成）

- 代码落点：`legado-ipc` `WorkerRequest::BookOrbit`（op=`bookorbit`）；`legado-core/src/service/bookorbit.rs`（normalize/info/shelf/download/cover/progress_get/progress_put + `partial_md5`，5 条单测）；`legado-engine` 路由 `bookorbit`（下载到 `import/bookorbit/`，封面写 `cache/books/<id>/cover.bin`）；App `ui/bookorbit.rs` + 设置子页 `Screen::BookOrbitSettings`、4 个键盘目标、我的页左栏第 3 张卡「BookOrbit」、书架侧栏 kind=8「BookOrbit」、`PendingJob::BookOrbit*`、`open_book` 拉取钩子、`save_progress/换书/返回/休眠` 推送钩子（后台线程 + worker 池，不占 `pending`）。
- 进度冲突元数据：`{data}/bookorbit-progress.json`（`last_pushed_ts/last_remote_ts/last_pct/digest`）；拉取在 `open_book` 入口（同书 120s 冷却），远端需新于 `max(last_pushed_ts, last_remote_ts, book.last_read)` 且不是本机 `device_id`；推送 5s 节流 + 位置去重，percentage 0..1。
- 验证（210 构建机 · PW6 模拟器 + 本地 mock BookOrbit 8098）：
  - `legado-ipc` 单测 7 passed（含 BookOrbit 默认值/op）；`legado-core` bookorbit 单测 5 passed（partial MD5 向量、Bearer/分页、kosync 头与 body、403 只读提示）。
  - 模拟器：设置页「测试连接」→ 成功 v3.12.0 · 1 书库 · 进度凭据 OK；同步 2 本（含完整书名 `BookOrbit 测试书：副标题（精校版）`）；封面按需抓取成功；点阅读下载 EPUB（`GET /books/files/501/download`）→ 导入 → 拉取进度（`GET /koreader/syncs/progress/<digest>`，42% 应用为第 1 章 50%）；阅读返回后推送（`PUT /koreader/syncs/progress`，document=本地 partialMD5、x-auth-key=md5(密码)）；不可读格式（cbz）提示。
  - mock 请求日志核对：health/auth/me/app-info/libraries/books/query、detail、file download、thumbnail、koreader users/auth、progress GET/PUT 全部按协议携带正确头与 body。

## 6.2 省电与失败退避（已完成）

- 无定时后台轮询：进度只在本机产生进度事件（落盘/切书/返回/休眠）时回传，封面仅在书架缺图且主循环空闲时逐本抓取；不联网时无持续唤醒。
- worker 池：2 个常驻线程，engine 空闲 120s 自动停止子进程释放内存。
- 网络失败熔断 `remote_backoff.rs`：飞牛/BookOrbit 各自独立，失败指数退避 15s→30s→60s→180s→600s（成功清零）；退避期内跳过进度回传、BookOrbit 打开书前的进度拉取、封面抓取与自动重试；手动测试/同步不受限制。资源级 404（如某书无封面）不触发全局熔断。
- 超时收紧：进度 push/pull 请求 6s（pool 10s/12s），打开书时若处于退避期直接跳过拉取进入正文，不阻塞。
- 验证：模拟器把地址指向不可达端口，同步快速失败显示「连不上 BookOrbit 服务器…」；armv7 app 004ac89a… 已安装真机 10.0.0.147。

## 7. 待确认决策

1. 是否按推荐方案（REST API Key + KOReader 进度）实施，还是先只用现有 OPDS 书库零开发接入验证？
2. 进度同步是否 M1 就要（需要 BookOrbit KOReader 凭据）；或 M1 只做书架+下载，M2 再做进度。
3. 书架范围：全部可见书库，还是允许在设置里勾选部分书库？单次同步上限（如 500/1000 本）？
4. 不支持格式（PDF/CBZ/DjVu/有声书）如何处理：列表中显示但不可读并提示，还是同步时直接过滤？
