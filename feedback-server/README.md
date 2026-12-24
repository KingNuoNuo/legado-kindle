# feedback-server — 多 APP 综合反馈服务端

axum + SQLite 实现的多应用反馈服务，配套 legado-kindle Web `/bug` 页面与设备端提交代理。

- 默认监听：`0.0.0.0:28633`（非常规端口，可用 `FEEDBACK_BIND` 覆盖）
- 数据目录：`FEEDBACK_DATA_DIR`（默认 `./data`，内含 `feedback.db`、`attachments/`、`admin_token.txt`、`hash_salt`）
- 环境变量：
  - `FEEDBACK_BIND`：监听地址，默认 `0.0.0.0:28633`
  - `FEEDBACK_DATA_DIR`：数据目录
  - `FEEDBACK_ADMIN_TOKEN`：全局管理令牌；未设置时首次启动生成并写入 `data/admin_token.txt`（0600）
  - `FEEDBACK_HASH_SALT`：IP/设备哈希盐；未设置时生成并写入 `data/hash_salt`
  - `FEEDBACK_TRUST_PROXY=1`：信任 `X-Forwarded-For` 第一跳（仅置于反向代理后时开启）

## 页面

| 路径 | 说明 |
|---|---|
| `/` | **服务端 Web 查询/管理台**：公共进度查询（反馈编号 + 查询凭证，无需登录）；管理员输入令牌后可筛选/查看反馈详情与附件、流转状态与备注、维护多应用注册表 |
| `/query` | 独立公共进度查询页（同首页查询区） |
| `/admin` | 同首页服务台（兼容入口） |

> 说明：服务端不提供面向用户的反馈表单。反馈表单在客户端（如 Kindle 设备上的 `/bug` 页面）；Kindle 客户端只反馈自己（`app_id=legado-kindle`）。多应用能力体现在服务端接口与注册表：其它 APP 的客户端按自己的 `app_id` 调用 `POST /api/v1/feedback` 即可，无需改服务端。

## 公共 API

- `GET /healthz`
- `GET /api/v1/apps`、`GET /api/v1/apps/{app_id}`
- `GET /api/v1/feedback/meta?app_id=`
- `POST /api/v1/feedback`：JSON，≤10 MB；`app_id` 缺省为 `legado-kindle`
- `GET /api/v1/feedback/{id}`：请求头 `X-Feedback-Token`
- `GET /api/v1/feedback/{id}/images/{idx}`：读取附件图片；请求头 `X-Feedback-Token` 或查询参数 `?token=`（供浏览器 `<img>` 直接加载）
- `GET /api/v1/feedback?limit=20&app_id=`：请求头 `X-Feedback-Device`（8–128 位）
- `DELETE /api/v1/feedback/{id}`：设备端删除（软删除）。请求头 `X-Feedback-Device` + `X-Feedback-Token`（或 `?token=`），仅本人设备且凭证匹配可删。服务端保留记录并写入 `deleted_at`，此后设备列表、状态查询、管理列表/详情均返回 `deleted: true` 与 `deleted_at`；重复删除幂等。

附件图片访问说明：管理端详情返回的 `images[].url` 带 1 小时有效的临时签名（`?exp=&sig=`），可直接在浏览器新标签页打开，无需携带 `Authorization` 头；管理接口仍支持 `Authorization: Bearer` 直接读取。

字段与限制见 `../design/feedback/feedback.schema.json` 与 `BUG_FEEDBACK_DESIGN.md`。

## 多 APP 扩展

- 应用注册表 `app`：`id`（`^[a-z][a-z0-9_-]{1,31}$`）、名称、平台、描述、启用、允许的问题类型、独立限流、可选提交令牌/管理令牌（只存 SHA-256）。
- 默认应用 `legado-kindle` 首次启动自动写入；请求缺省 `app_id` 时按它处理。
- 反馈按 `app_id` 隔离：幂等唯一键 `(app_id, idempotency_key)`，列表/限流/统计/管理令牌均按应用作用域。
- 请求体可选 `meta` JSON 对象（≤8 KB）作为应用自定义扩展字段。

## 管理 API

鉴权：`Authorization: Bearer <FEEDBACK_ADMIN_TOKEN>`（全局）；或 `X-Feedback-App-Token`（应用级管理令牌，仅能访问本应用）。

```bash
# 新增应用（全局令牌）
curl -s http://127.0.0.1:28633/api/v1/admin/apps \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"id":"weread-eink","name":"微信读书墨水版","platform":"android","description":"E-ink 版微信读书","categories":["crash","display","other"],"ip_hour":10,"ip_day":30,"device_hour":5}'

# 查询反馈（按应用/状态/类型筛选）
curl -s "http://127.0.0.1:28633/api/v1/admin/feedback?app_id=legado-kindle&status=new&limit=50" \
  -H "Authorization: Bearer $ADMIN_TOKEN"

# 查看详情 / 更新状态与备注 / 标记已删除或恢复（deleted: true/false）
curl -s http://127.0.0.1:28633/api/v1/admin/feedback/FB-20261223-0018 -H "Authorization: Bearer $ADMIN_TOKEN"
curl -s -X PATCH http://127.0.0.1:28633/api/v1/admin/feedback/FB-20261223-0018 \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"deleted":true}'

# 列表支持 deleted=1（仅已删除）/ deleted=0（仅未删除）筛选
curl -s -X PATCH http://127.0.0.1:28633/api/v1/admin/feedback/FB-20261223-0018 \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"status":"in_progress","admin_note":"已复现，正在排查"}'

# 轮换应用提交令牌（"-" 清除；令牌仅返回一次）
curl -s -X PATCH http://127.0.0.1:28633/api/v1/admin/apps/weread-eink \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"submit_token":"new-secret-token"}'
```

## 构建

```bash
cargo build --release
# 产物：target/release/feedback-server
```

## 部署（Ubuntu 服务器）

1. 将 `feedback-server` 二进制与 `deploy/` 上传到服务器同一目录。
2. 执行 `sh deploy/install.sh`：安装到 `/opt/feedback-server`，写入 `config.env`（默认 `FEEDBACK_BIND=0.0.0.0:28633`），注册并启动 `feedback-server.service`。
3. 管理令牌位于 `/opt/feedback-server/data/admin_token.txt`（或用 `FEEDBACK_ADMIN_TOKEN` 指定）。
4. 云端安全组/防火墙需放行 TCP 28633。

## 测试

```bash
cargo test
```
