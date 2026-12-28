# 拾页书库（公版图书站）

部署地址：http://40.233.123.183:18080 （非标端口 18080，systemd 服务名 `shiye`）

## 功能
- 首页推荐 / 分类浏览 / 全文搜索（书名、作者、简介、正文）/ 书籍详情 / 在线阅读器（目录抽屉、字号字体行距、纸白/米黄/护眼/夜间主题、进度记忆、书签、键盘翻章）
- 账号注册登录（会话 Cookie）、书架、阅读进度云端同步、书签
- 多格式下载：TXT / EPUB（服务端即时打包）/ HTML
- 管理后台 /admin：上传 EPUB / MOBI / AZW3 / TXT 自动解包导入、删除书籍、统计
- legado 书源测试：/source 页面 + /source.json（按访问 Host 自动生成 bookSourceUrl）
- 自动生成 SVG/JPG 封面（中文竖排、英文换行）
- 公共封面抓取（coverfetch.go）：按 古登堡（source_url 电子书号）→ Open Library → Google Books → iTunes Search 顺序抓取，带书名匹配校验；导入缺封面时自动抓，后台「补全缺失封面」按钮 / POST /api/admin/covers/refresh，或 CLI `bookd -fetch-covers`（`-force-covers` 全部重抓、`-cover-id N` 单本重抓）

## 技术栈
- 后端：Go 单二进制（内嵌模板与静态资源）+ SQLite（modernc.org/sqlite 纯 Go 驱动），常驻内存约 14MB
- 解包：Python 导入器 importer/import_book.py
  - EPUB：zipfile + OPF/spine/nav/ncx，按 `第X回/章` 标题切分，跨文件续篇自动合并
  - MOBI（KF7）：mobi 库解包 book.html，按页断点与标题段切分
  - AZW3（KF8）：mobi 库解出 EPUB 后复用 EPUB 解析
  - TXT：UTF-8 / GB18030 自动识别，按章节标题或字数分节
  - 依赖已 vendor 在 vendor_py/（mobi、loguru、imghdr），服务器 Python 3.8 直接可用

## 服务器布局（/opt/shiye）
- bookd：Linux 二进制
- data/shiye.db + data/covers/：数据与封面
- importer/import_book.py + vendor_py/
- systemd：/etc/systemd/system/shiye.service（User=ubuntu，:18080，MemoryMax=300M）
- iptables 已放行 tcp/18080 并写入 /etc/iptables/rules.v4

## 账号
- 管理员：admin（密码已轮换为 20 位随机强密码，记录在 systemd 单元 /etc/systemd/system/shiye.service 的 BOOKD_ADMIN_PASS；改密脚本 tools/rotate_admin_pass.py）
- 演示用户：tester / tester123

## legado 书源
- 网络导入地址：http://40.233.123.183:18080/source.json
- 已导入到 Kindle 10.0.0.147（legado-kindle 0.7.1）：书源「拾页书库」，发现页含 全部/古典文学/志怪小说/经史子集/诗词歌赋/现代文学/外国文学/其他 8 个分类，支持 `?page={{page}}` 翻页
- 本地文件：shiye-booksource.json
- 规则：bookList `class.book-item`、name `class.book-title@text`、author `class.book-author@text`、kind `class.book-kind@text`、intro `class.book-intro@text`、coverUrl `class.book-cover@data-cover`、toc chapterList `class.chapter-item` / chapterName `class.chapter-name@text` / chapterUrl `href`、content `id.content@html`

## 本地开发
- Go：`.tools/go/bin/go`（便携版 1.27.5），源码在 server/
- 启动：`bookd.exe -addr 127.0.0.1:18080 -data data -importer importer/import_book.py -pybin .venv/Scripts/python.exe`
- 重新导入种子书：`tools/reimport.py`；截图：`tools/shot.py`；部署：`tools/deploy.py`
- 种子书来自 Project Gutenberg（公有领域）及 1 个 CC0 AZW3 样例，共 26 本

## 通用反代（/p/，gh-proxy 风格）
- 路由注册在 `server/proxy.go`，复用 :18080（无需云安全组新端口）；key 由 systemd drop-in `/etc/systemd/system/shiye.service.d/proxy.conf` 的 `BOOKD_PROXY_KEY` 注入，本地副本 `book-site/.secrets/proxy_key.txt`（已 gitignore）。
- 用法：`http://40.233.123.183:18080/p/<key>/<scheme>/<host>/<path>?<query>`，省略 scheme 默认 https，例如 `.../p/<key>/https/www.biqug5.com/`、`.../p/<key>/www.350zw.com/sort/1/1/`。
- HTML 的 href/src/action/poster/data-* 与 srcset、CSS 的 `url()`、`Location` 重定向都会改写成带前缀的链接；响应带 `Access-Control-Allow-Origin: *`。
- 仅允许 GET/HEAD/POST；目标 host 若解析到内网/回环/链路本地（含 Oracle 元数据 169.254.169.254）一律 403；错误 key 返回 403；未带 key 的 `/p/` 只显示用法、不泄露 key。
- 自动过 biqug5 的 `challenge.php` 安全验证（`proxySolveChallenge`）：上游 302 到 challenge.php 时，用脚本构造的稳定指纹 POST `action=verify`（version 2.0）换 `client_fingerprint*` cookie，按 host 缓存在内存 jar 并按 name 合并进后续 Cookie 头，然后重放原请求（最多重试 2 次）；进程重启后首次请求会自动重新验证。
