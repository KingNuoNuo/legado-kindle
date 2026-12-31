# Bug 反馈功能设计（Web /bug + 本地提示 + 服务端双端校验）

## 1. 形态

- **Web 端**：`http://<设备IP>:1122/bug`，由应用内置 Web 服务提供，负责填写反馈、多次截取 Kindle 画面、手动上传图片、预览/删除、查看「我的反馈」。
- **App 本地菜单**：我的 → 系统 → 「问题反馈」只做操作指引：显示当前反馈地址、复制地址、4 步说明、Web 服务开关状态；不提供表单输入。
- **反馈服务端**：接收 Web 端经设备代理提交的反馈，做权威校验、限流、幂等、存储和状态流转。

## 2. 架构

```
手机 / 电脑浏览器
  └─ http://<设备IP>:1122/bug（应用内置 Web 服务，静态页 + 设备 API）
       ├─ 表单本地 JS 校验（即时反馈）
       ├─ POST /api/feedback/capture       → 主循环截取当前画面
       ├─ GET  /api/feedback/capture/{id}  → 返回 PNG
       ├─ GET  /api/feedback/context       → 版本/设备/固件/日志摘要（脱敏）
       └─ POST /api/feedback/submit        → 设备端二次校验 → worker 转发
                                                  │ HTTPS
                                                  ▼
                                       Feedback Server（axum + SQLite）
                                         ├─ 权威校验 / 限流 / 幂等 / 脱敏
                                         ├─ 存储反馈 + 截图
                                         └─ 返回编号、状态、tracking token
```

- 浏览器只访问设备 1122 端口，不跨域、不需要在网页里配置服务器地址。
- 设备端复用 legado-engine 的 HTTP 栈（新增 `WorkerRequest::FeedbackSubmit`），继承代理 / UA 设置；提交失败可落本地发件箱。
- 截图由主循环产出，保证是 Kindle 当前真实画面，避免 Web 线程直接读 framebuffer 的竞态。

## 3. App 本地提示页（Screen::FeedbackHint）

见 `local-hint.png`。

- 顶部：问题反馈 / 右侧「Web 服务 · 已开启」。
- 地址卡片：`http://<设备IP>:1122/bug`、复制地址按钮、同 WiFi 提示。
- 4 步说明：
  1. 连接同一 WiFi
  2. 打开反馈页面
  3. 填写问题并添加截图（可多次截取 Kindle 画面，也可手动上传图片，最多 4 张）
  4. 提交并查看进度
- Web 服务状态实时读取 `self.web.is_some()`：
  - **已开启**：显示地址、复制地址按钮、状态「Web 服务 · 已开启」；底部为 返回 / 复制地址 / 网络设置。
  - **已关闭**：地址置灰、复制按钮禁用；提示卡显示「Web 服务未开启」，内嵌主按钮「开启 Web 服务」；点击后直接调用现有 `toggle_web_service()`（与「我的」左栏开关同一逻辑：启动/停止 Web 服务、写回 `config.web_enabled`、保存配置），成功后立即切换为已开启状态并启用复制，失败提示「端口可能被占用」。无需跳转网络设置；网络设置仅作为端口/代理的次级入口保留。
- 不提供任何输入框；IP 从本机网络状态实时读取，Web 端口读取配置。

## 4. Web 端 /bug 页面

见 `web-bug.png`，风格沿用现有 `assets/web/shared.css`。

### 4.1 表单

- 问题类型：显示/排版、闪退/崩溃、书源/搜索、传书/文件、其他。
- 问题描述（必填，10–1000 字）、复现步骤（选填，≤1000 字）、联系方式（选填，≤120 字）。
- 诊断信息自动展示：版本、设备型号、固件、分辨率、刷新模式、字体；勾选「附带运行日志（最近 200 行，自动脱敏，≤64 KB）」。
- 隐私说明：不包含 Cookie、Web 密码、代理地址、正文内容。

### 4.2 截图与附件

- 最多 4 张图片（Kindle 画面 + 手动上传合计）；单张 ≤2 MB，总大小 ≤6 MB；支持 PNG / JPEG / WebP。
- 每张缩略图显示来源（Kindle 画面 / 手动上传）和删除按钮，提交前可预览。

**Kindle 画面捕获：**
1. 用户在 Kindle 上打开要反馈的页面。
2. 在网页点「截取 Kindle 当前画面」→ `POST /api/feedback/capture`；可重复点击添加多张。
3. 设备主循环收到捕获请求，将当前 canvas 编码为 YDR1 raw（`GrayImage::encode_raw`），通过 worker `ImagePng` 转 PNG，保存到 `data/feedback/captures/<id>.png`。
4. 接口返回 `{ id, url, width, height, captured_at }`；网页把图片加入缩略图列表。
5. 捕获超时（3 秒）返回 504，网页提示重试；同一时间只处理一个捕获请求；capture 目录只保留最近 10 张。

**手动上传：**
1. 网页「上传图片」支持一次选择多张（手机相册 / 电脑文件选择），也支持拖拽。
2. 前端立即校验：数量不超过 4、MIME 为 PNG/JPEG/WebP、解码前文件 ≤2 MB、累计 ≤6 MB；不合格的图片提示并跳过。
3. 通过后显示本地预览（object URL）；提交时随表单以 Base64 发送到设备 `/api/feedback/submit`。
4. 设备端再次校验 MIME、magic bytes、大小、宽高（≤4096、像素 ≤16MP），再转发服务端；服务端做最终校验。

### 4.3 提交

- 网页先做 JS 校验；通过后 `POST /api/feedback/submit` 发送 JSON（含 `capture_ids`、`uploads`、`include_log`、`include_book_info` 与表单字段），见 `device-feedback-submit.schema.json`。
- 设备端校验 schema 与图片限制，读取日志并脱敏，把 capture_id 转成图片，连同 uploads 一起调用 worker 转发到反馈服务端。
- 返回服务端结果；服务端 400 的字段错误原样回传，网页定位到对应输入框；429 显示等待时间；网络失败时设备保存发件箱并返回 202（已保存待提交），网页显示「已保存，联网后自动重试」。
- 成功展示反馈编号 + 状态，可在网页「我的反馈」查看。

## 5. 设备端 Web API

| 方法 | 路径 | 作用 |
|---|---|---|
| GET | `/bug`、`/bug/` | 返回反馈页面静态 HTML/CSS/JS |
| POST | `/api/feedback/capture` | 请求截取当前画面，返回 capture id |
| GET | `/api/feedback/capture/{id}` | 返回 PNG（只允许最近 10 张，防目录遍历） |
| GET | `/api/feedback/context` | 返回版本、设备、固件、分辨率、刷新模式、字体、日志大小；不含敏感信息 |
| POST | `/api/feedback/submit` | 校验并转发提交；返回反馈编号/状态/字段错误 |
| GET | `/api/feedback/history` | 代理查询本设备最近 20 条反馈 |
| GET | `/api/feedback/status/{id}` | 代理查询单条状态（需 tracking token） |

- 设备端校验与 `feedback.schema.json` 一致；不信任网页传来的长度和类型。
- 截图文件保存到 `data/feedback/captures/`，提交后保留 7 天自动清理；服务端持久化一份。

## 6. 反馈服务端 API

- `POST /api/v1/feedback`：JSON，请求体 ≤10 MB（最多 4 张图，Base64 后约 8 MB）；字段见 `feedback.schema.json`。
- `GET /api/v1/feedback/{id}/images/{idx}`：凭 `X-Feedback-Token` 或 `?token=` 读取附件图片（查询页/管理台可直接 `<img>` 加载、点击查看原图）；管理端详情 `images[].url` 附带 1 小时有效的临时签名，浏览器可直接打开。
- `GET /api/v1/feedback/{id}`：需 `X-Feedback-Token`。
- `GET /api/v1/feedback?limit=20`：按设备 hash 返回最近反馈。
- `GET /api/v1/feedback/meta`：字段限制、枚举、服务器时间。

### 6.1 附件传输

- 设备转发时把图片数组放入 `images: [{source, name, mime, data_base64}]`（最多 4 张，单张解码后 ≤2 MB，总计 ≤6 MB），日志以 `log_text` 明文（≤64 KB）提交，单请求 ≤10 MB，避免设备端实现 multipart。
- 服务端逐张校验 Base64、magic bytes（PNG/JPEG/WebP）、解码大小、宽高 ≤4096、像素数 ≤16MP；按 `attachments/<id>/<index>.<ext>` 保存，并在 `feedback_image` 表记录元数据。
- 同一反馈至少 0 张图、最多 4 张；第 5 张直接返回 `TOO_MANY_ATTACHMENTS`；单张超限返回 `ATTACHMENT_TOO_LARGE`；格式不符返回 `INVALID_ATTACHMENT`。
- 响应示例：

```json
{
  "id": "FB-20261223-0018",
  "status": "new",
  "created_at": "2026-12-23T07:12:30Z",
  "tracking_token": "ft_8c1f…",
  "duplicate": false
}
```

### 6.2 多 APP 综合反馈入口扩展

服务端定位为**多应用综合反馈入口**，不写死 legado-kindle；所有反馈按 `app_id` 归属，接入新应用无需改表、改路由。

- **应用注册表 `app`**：`id`（小写 slug，`^[a-z][a-z0-9_-]{1,31}$`）、`name`、`platform`、`description`、`contact_url`、`enabled`、`categories`（允许的问题类型，空=全部）、`ip_hour` / `ip_day` / `device_hour`（按应用独立限流）、`submit_token_hash`（可选，提交需 `X-Feedback-App-Token`）、`admin_token_hash`（可选，应用级管理令牌）、时间戳。
- **默认应用**：首次启动自动写入 `legado-kindle`（名称 Legado Kindle，平台 kindle），兼容一期设备端；请求缺省 `app_id` 时按 `legado-kindle` 处理。
- **服务端 Web 查询/管理界面（不提供反馈表单）**：
  - `GET /`：服务端 Web 查询/管理台：顶部为无需登录的公共进度查询（反馈编号 + 查询凭证），下方为管理员登录后的反馈管理（按应用/状态/类型/删除标记/精华标记筛选、详情、附件、状态/备注、删除/恢复、设为优质反馈/取消优质反馈）与应用管理（新增、启停、分类、限流、令牌轮换）。
  - `GET /query`：独立公共进度查询页，输入反馈编号 + 查询凭证（`X-Feedback-Token`）查看状态、处理备注与附件信息。
  - `GET /admin`：与首页相同的服务台（兼容入口）。令牌仅存浏览器会话，不写入页面。
  - **定位说明**：多应用是服务端接收能力（按 `app_id` 隔离、限流、管理），不是客户端的多应用入口。Kindle 客户端只反馈自己（`app_id=legado-kindle`，页面在设备 `http://<设备IP>:1122/bug`）；其它 APP 的客户端各自按自己的 `app_id` 提交，服务端无需改代码。
- **公共接口（按应用区分）**：
  - `GET /api/v1/apps`、`GET /api/v1/apps/{app_id}`：已启用应用列表/详情（含允许的问题类型与限流）。
  - `GET /api/v1/feedback/meta?app_id=`：按应用返回字段限制、枚举、允许的问题类型、限流与服务器时间。
  - `POST /api/v1/feedback`：请求体 `app_id`（缺省 `legado-kindle`）定位应用；未注册返回 `UNKNOWN_APP`，已停用返回 `APP_DISABLED`，应用启用提交令牌但校验失败返回 `INVALID_APP_TOKEN`；限流、幂等、编号均按应用隔离。
  - `GET /api/v1/feedback/{id}`：`X-Feedback-Token` 查询单条状态，返回 `app_id`。
  - `GET /api/v1/feedback?limit=20&app_id=`：按设备返回最近反馈；设备标识由请求头 `X-Feedback-Device`（8–128 位）提供，服务端以 `sha256(salt|app_id|device)` 存 `device_hash`，不存明文；缺省时回退为 IP+UA 哈希。
- **管理接口（`Authorization: Bearer <FEEDBACK_ADMIN_TOKEN>`，或应用级 `X-Feedback-App-Token` 限定本应用）**：
  - `GET /api/v1/admin/apps`、`POST /api/v1/admin/apps`、`PATCH /api/v1/admin/apps/{app_id}`：新增/启停/改名/配置分类与限流/轮换提交令牌与管理令牌（令牌只存哈希，创建或轮换时明文返回一次）。
  - `GET /api/v1/admin/feedback?app_id=&status=&category=&deleted=&featured=&limit=&offset=`、`GET/PATCH /api/v1/admin/feedback/{id}`（流转状态、管理员备注、软删除/恢复 `deleted`、设为优质反馈/取消 `featured`）、`GET /api/v1/admin/feedback/{id}/images/{idx}`（读取附件）。
- **隔离**：幂等键唯一约束为 `(app_id, idempotency_key)`；反馈列表、限流、统计、管理令牌均按 `app_id` 作用域；反馈编号仍全局递增，不可枚举。
- **扩展字段**：请求体可选 `meta` JSON 对象（≤8 KB）落库为 `meta_json`，供各应用携带自有诊断字段，不改变公共契约。
- **新反馈邮件通知**：新反馈落库成功后异步通过系统 `curl` 发送 SMTPS/STARTTLS 邮件到 `FEEDBACK_NOTIFY_TO`（默认 `724788032@qq.com`），标题固定「一隅阅读用户反馈」；SMTP 凭据仅从环境变量读取，未配置时关闭。幂等重放不重复发送，发送失败不影响提交返回。

### 6.3 数据库

```sql
CREATE TABLE app (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  platform TEXT NOT NULL DEFAULT 'other',
  description TEXT NOT NULL DEFAULT '',
  contact_url TEXT NOT NULL DEFAULT '',
  enabled INTEGER NOT NULL DEFAULT 1,
  categories TEXT NOT NULL DEFAULT '',
  ip_hour INTEGER NOT NULL DEFAULT 10,
  ip_day INTEGER NOT NULL DEFAULT 30,
  device_hour INTEGER NOT NULL DEFAULT 5,
  submit_token_hash TEXT NOT NULL DEFAULT '',
  admin_token_hash TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE feedback (
  id TEXT PRIMARY KEY,
  app_id TEXT NOT NULL DEFAULT 'legado-kindle' REFERENCES app(id),
  idempotency_key TEXT NOT NULL,
  device_hash TEXT NOT NULL,
  category TEXT NOT NULL,
  description TEXT NOT NULL,
  steps TEXT NOT NULL DEFAULT '',
  contact TEXT NOT NULL DEFAULT '',
  app_version TEXT NOT NULL,
  platform TEXT NOT NULL,
  device_model TEXT NOT NULL DEFAULT '',
  firmware TEXT NOT NULL DEFAULT '',
  screen TEXT NOT NULL DEFAULT '',
  refresh_mode TEXT NOT NULL DEFAULT '',
  log_text TEXT NOT NULL DEFAULT '',
  include_book_info INTEGER NOT NULL DEFAULT 0,
  book_title TEXT NOT NULL DEFAULT '',
  chapter_title TEXT NOT NULL DEFAULT '',
  source_name TEXT NOT NULL DEFAULT '',
  meta_json TEXT NOT NULL DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'new'
    CHECK (status IN ('new','triaged','in_progress','resolved','closed','wontfix')),
  admin_note TEXT NOT NULL DEFAULT '',
  tracking_token_hash TEXT NOT NULL,
  ip_hash TEXT NOT NULL,
  user_agent TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER,
  featured_at INTEGER,
  UNIQUE(app_id, idempotency_key)
);
CREATE INDEX idx_feedback_device_created ON feedback(device_hash, created_at DESC);
CREATE INDEX idx_feedback_app_created ON feedback(app_id, created_at DESC);
CREATE INDEX idx_feedback_app_device_created ON feedback(app_id, device_hash, created_at DESC);
CREATE INDEX idx_feedback_status_created ON feedback(status, created_at DESC);

CREATE TABLE feedback_image (
  id TEXT PRIMARY KEY,
  feedback_id TEXT NOT NULL REFERENCES feedback(id) ON DELETE CASCADE,
  idx INTEGER NOT NULL,
  source TEXT NOT NULL CHECK (source IN ('capture','upload')),
  name TEXT NOT NULL DEFAULT '',
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  width INTEGER NOT NULL,
  height INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  path TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_feedback_image_feedback ON feedback_image(feedback_id, idx);
```

## 7. 校验：Web 前端 + 设备 API + 服务端

### 7.1 原则

- 共享契约 `feedback.schema.json` 是字段/长度/枚举的唯一来源。
- Web 前端校验用于即时提示；设备 API 校验防止绕过网页；服务端是最终权威。
- 校验顺序固定：传输层（Content-Type/大小/TLS）→ 结构 → 字段 → 附件 → 风控/幂等 → 落库。

### 7.2 规则表

| 字段 | Web 前端 | 设备 API / 服务端 | 错误码 |
|---|---|---|---|
| schema_version | 固定 1 | 必须为 1 | UNSUPPORTED_SCHEMA |
| category | 枚举选择，必选 | 枚举白名单 | INVALID_ENUM |
| description | trim；10–1000 字；实时计数 | trim 后 10–1000 Unicode 字符且 ≤8 KB UTF-8；禁止 NUL/控制字符（保留 \n\t） | TOO_SHORT / TOO_LONG / INVALID_CHARS |
| steps | 选填；≤1000 字 | ≤1000 字符、≤8 KB；同样清洗 | TOO_LONG / INVALID_CHARS |
| contact | 选填；≤120 字 | ≤120 字符；可打印字符白名单 | TOO_LONG / INVALID_CHARS |
| idempotency_key | 生成 16–64 位 [A-Za-z0-9_-] | 同规则；唯一索引；命中返回原记录 200 | INVALID_IDEMPOTENCY_KEY |
| log_text | 勾选后设备读取 | ≤64 KB；UTF-8；二次脱敏 | ATTACHMENT_TOO_LARGE / INVALID_ENCODING |
| 图片数量 | 前端限制最多 4 张 | capture_ids + uploads 合计 ≤4；第 5 张拒绝 | TOO_MANY_ATTACHMENTS |
| 单张图片 | MIME 白名单；文件 ≤2 MB；本地预览 | 解码 ≤2 MB；magic bytes 为 PNG/JPEG/WebP；宽高 ≤4096；像素 ≤16MP | INVALID_ATTACHMENT / ATTACHMENT_TOO_LARGE |
| 图片总量 | 本地累计 ≤6 MB | 解码后合计 ≤6 MB；请求体 ≤10 MB | ATTACHMENT_TOO_LARGE / PAYLOAD_TOO_LARGE |
| 请求体 | 本地限制 | Content-Type=application/json；≤10 MB | UNSUPPORTED_MEDIA_TYPE / PAYLOAD_TOO_LARGE |

### 7.3 风控

- 设备端：同一时间只允许 1 个截图任务；提交最小间隔 5 秒；限制 capture 目录只保留最近 10 张。
- 服务端：IP hash 10 条/小时、30 条/天；设备 hash 5 条/小时；幂等键去重；429 + Retry-After。
- 反馈编号不可枚举；状态查询必须带 tracking token；管理接口独立 Bearer 鉴权。
- 日志/联系方式双端脱敏；管理后台展示统一转义；不存明文 IP 和设备序列号。

## 8. 一致性测试

共享 fixtures 覆盖：合法最小请求、描述 9/1001 字、非法枚举、日志 64KB+1、伪造 PNG/JPEG、超大图片、超过 4 张、总量超过 6 MB、非法 UTF-8、幂等重放、限流、脱敏、绕过前端直接 POST 超长字段。

## 9. 分期

- 一期：`/bug` 页面 + 设备截图 API + 设备提交代理 + 服务端 POST/GET + SQLite + 本地提示页；服务端同时落地多 APP 注册表、Web 查询/管理台（`/`、`/query`）与管理接口，支持多应用客户端按 `app_id` 接入。
- 二期：网页「我的反馈」状态页、离线发件箱自动重试、日志/截图预览。
- 三期：管理后台、相似反馈合并、版本修复关联。

## 10. 视觉稿

- `design/feedback/web-bug.html / web-bug.png`：Web 端 /bug 页面
- `design/feedback/local-hint.html / local-hint.png`：App 本地提示页（Web 服务已开启）
- `design/feedback/local-hint-off.html / local-hint-off.png`：App 本地提示页（Web 服务已关闭，内嵌开启按钮）
- `design/feedback/feedback.schema.json`：双端共享契约
- `design/feedback/history.html / history.png`：Web 端我的反馈状态页（沿用）
- `design/feedback/form.html / form.png`：旧版 App 表单（已废弃，仅留档）
