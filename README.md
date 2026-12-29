# 一隅助手（Tauri 2 · 绿色版）

一隅阅读（YIYU READER）的 PC 端助手（原「安装器」）：打开后提供「安装」「书源登录」「问题反馈」三个入口。**绿色软件**：单个 exe 双击即用，不需要安装、不写注册表、不需要管理员权限；运行数据与日志都在 exe 同级目录，删掉整个文件夹即彻底卸载。

安装包经 USB 由 PC 直接写入 Kindle 最终目录，写入完成后重新打开设备通道回读版本与主要组件 MD5；USB 连接时设备停在 USB 画面也不影响安装，全程无需在 Kindle 上点击。

首版（P0）范围：Windows 10/11 x64 + USB 通道（MTP 与 USB 大容量存储）。

## 下载

最新发布：[v0.5.0 · PDF 阅读、字号档位与点击区域](https://github.com/KingNuoNuo/legado-kindle/releases/tag/v0.5.0)（2026-12-30 发布）

- `yiyu-reader-installer_0.1.4_x64.exe` · 8.58 MB · SHA-256 `e0f7b2aecc1107788ec4e95c65535b9cdc05c099d9d0bed31c4b2e7bfa3b6a23`
- Kindle 端安装包 `yiyu-reader_0.5.0_kindlehf-kindlepw2.kpkg` 同页下载；更新清单作为 Release 附件 `manifest.json` 发布，默认地址 `https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json`（镜像：`https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo/manifest.json`）
- `yiyu-reading-install-guide.pdf` — 一隅阅读安装教程（图文版）

设计文档：`design/PC_INSTALLER_DESIGN.md`；UI 稿：`design/pc-installer/`（含 `01`–`08` 分屏与 `overview.png` 总览）。

## 运行目录布局

把 `yiyu-reader-installer.exe` 放到任意可写目录（不要放 `Program Files`），首次运行后自动生成：

```
yiyu-reader-installer.exe   主程序（前端资源、规则库已内嵌，单文件即可运行）
config.json                   （可选）覆盖默认仓库地址
data/                         WebView2 数据目录（缓存、localStorage）
logs/install.log              安装日志（超过 2 MB 轮转为 install.old.log）
```

`config.json` 示例：

```json
{ "repo_url": "https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json" }
```

运行依赖：Windows 11 自带 WebView2 Runtime；Windows 10 若未安装，首次启动会提示，安装 Microsoft Edge WebView2 Evergreen Runtime 即可（系统组件，不随本软件安装）。

## 源码目录

```
pc-installer/
  src-tauri/
    Cargo.toml
    tauri.conf.json           appDirectoriesOverride = ./data；bundle.active = false（不打安装包）
    capabilities/default.json
    rules/methods.json        内置越狱方式规则（固件区间用于展示；部署方式按是否带 KPM 映射）
    src/
      main.rs / lib.rs        Tauri 入口与命令（list_methods / list_devices / list_drives / inspect_drive / start_install / verify_install）
      paths.rs                绿色目录（exe 同级 data/logs/config）与日志
      models.rs               前后端数据结构
      package.rs              .kpkg 校验、解包、仓库拉取
      rules.rs                手动越狱方式列表与部署方式映射（KPM 部署 / KUAL 扩展 / 直接部署）
      device.rs               MTP / 大容量存储设备探测、旧款盘符候选与手动盘符校验
      version.rs              已装 APP 真实版本读取（应用清单 / KPM 记录 / 二进制内嵌版本 / 旧结果文件 / 旧暂存清单）
      md5.rs                  纯 Rust MD5（RFC 1321），不引入额外依赖
      components.rs           主要组件映射与 MD5 清单解析、比对（对应包内 md5sums.txt）
      mtp.rs                  Windows WPD（MTP）设备枚举与读写
      transport.rs            统一文件通道与 /mnt/us 写入白名单
      installer.rs            PC 写入最终布局、KPM 目录或 KUAL 扩展入口同步、回读版本与主要组件 MD5 校验
  ui/                         原生 HTML/CSS/JS 前端（无构建步骤，已内嵌进 exe）
  make_icons.py               重新生成图标（输出到 src-tauri/icons/）
design/
  PC_INSTALLER_DESIGN.md      设计文档
  pc-installer/               设计稿（HTML 源稿 + 同名渲染 PNG + overview.png）
```

## 构建

前置：Rust stable（MSVC 工具链）、Visual Studio 2022 生成工具（C++ 工作负载 + Windows SDK）。

```powershell
cd src-tauri
cargo test                 # 单元测试
cargo build --release      # 产出 target/release/yiyu-reader-installer.exe（单文件绿色版）
```

无需 Tauri CLI，也不产出 NSIS/MSI 安装包；把生成的 exe 复制到任意目录即可分发。

## 使用

0. 打开后是「一隅助手」首页，提供「安装」「书源登录」「问题反馈」三个入口。点击「安装」时先弹出「你的 Kindle 是否已经越狱？」：选「是，继续安装」进入向导；选「否，返回主页」回到首页。弹窗下方列出各越狱方式的开源链接（Véra 官方指南、WinterBreak、AdBreak、SpringBreak、SpiderCat、Shadow、LanguageBreak 的 GitHub 仓库与 KindleModding 越狱文档），点击用默认浏览器打开。
1. 选择安装包：官方/仓库 manifest 地址，或本地 `.kpkg`（也可直接拖进窗口）。安装包页提供「加速服务器」选择：直连 GitHub（默认）、gh-proxy.com、ghproxy.imciel.com、tvv.tw；选择后清单与安装包下载都会走所选前缀，仅对 GitHub 地址生效，选择会记住。下载通道优先 IPv4，避免部分网络 IPv6 不通导致加速站卡住；github.akams.cn 需在网页输入框生成地址，不支持自动拼接。
2. 用 USB 连接 Kindle，安装器自动识别型号、固件、通道、越狱状态与**真实已装 APP 版本**。
   - **MTP 设备**（新款 Kindle，无盘符）：通过 WPD 便携设备接口读写 Internal Storage；识别到 MTP 设备后不再显示「旧款 Kindle · USB 大容量存储」盘符选择区。
   - **旧款 Kindle · USB 大容量存储**：自动识别要求盘符根目录有 `documents`，且带 `system` / `legado-kindle` / `kindle-legado` / `kpm` / `kmc` / `libkh` / `.jailbreak` / `extensions` / `documents/legado-kindle.sh` 等 Kindle 特征（`system/version` 等）。识别不到或盘符不对时，第二步会列出含 `documents` / `system` 的盘符并标注 Kindle 特征，按「使用此盘符」手动选择；只接受含 `documents` 的盘符根目录，避免误写系统盘。
   - 已装版本按优先级读取：① 应用安装清单 `/mnt/us/legado-kindle/manifest.json`；② KPM 安装记录 `/mnt/us/kmc/kpm/packages/legado-kindle/manifest.json`（兼容 `/mnt/us/kpm/packages/legado-kindle/manifest.json`）；③ 已装主程序 `/mnt/us/legado-kindle/bin/legado-kindle` 二进制内嵌版本（适用于 `wt.py deploy` / 手工部署等无元数据的安装）；④ 旧版结果文件 `/mnt/us/legado-kindle/install-result.txt` 与 `install-result.prev.txt`（仅 `status=ok` 时采用，新版不再写入，仅作旧设备兜底）；⑤ 旧暂存清单 `/mnt/us/legado-kindle/import/legado-kindle/manifest.json`。
3. **手动选择越狱方式**（不依赖固件/机型检测，不自动推荐、不灰掉）：列表固定展示 Véra（hdnext）、WinterBreak、AdBreak、LanguageBreak、其他方式 / 已越狱，并标出各自部署方式；未选择时不能进入下一步。
   - 带 KPM 的方式（Véra / WinterBreak / AdBreak）→ **KPM 部署**：写入应用后同步 `/mnt/us/kmc/kpm/packages/legado-kindle` 元数据与启动器，书库入口优先经 KPM 启动、失败直接运行 `bin/run.sh`。
   - LanguageBreak → **KUAL 扩展**：写入 `/mnt/us/extensions/legado-kindle/`（`config.xml`、`menu.json`、`bin/start.sh`、`bin/status.sh`），KUAL 菜单项「启动 一隅阅读」延迟后台执行 `/mnt/us/legado-kindle/bin/run.sh`；同时移除旧书库 scriptlet，需设备已安装 KUAL。
   - 其他方式 / 已越狱 → **直接部署**：书库入口直接 `exec sh /mnt/us/legado-kindle/bin/run.sh "$@"`。
   - 首版仅展示方式说明、设备端步骤与官方文档，不自动下载越狱文件。
4. 安装器对比安装包版本与已装版本，在设备页和安装前确认框提示 **升级安装 / 重新安装 / 降级安装 / 全新安装**：升级与重装保留数据；降级会给出备份提示并使用「仍然降级安装」确认按钮。
5. 点击「开始安装」后按 7 步执行：`verify`（校验 `.kpkg`）→ `space`（检查设备空间）→ `extract`（本地解包并生成待校验组件）→ `deploy`（写入 `/mnt/us/legado-kindle/{bin,assets,manifest.json,md5sums.txt}`）→ `entry`（按所选方式写 KPM 记录、KUAL 扩展入口或直接启动器，并清理旧版 scriptlet/结果文件）→ `version`（重开 USB 通道回读应用清单版本、主程序与对应启动入口存在）→ `md5`（回读 7 个主要组件文件计算 MD5 并逐项比对）。
6. 全部通过后进入完成页，显示安装方式（KPM 部署 / KUAL 扩展 / 直接部署）、启动方式、版本变化与 MD5 校验结果；KUAL 扩展显示「打开 KUAL → 点击「启动 一隅阅读」」，其余显示在书库点击《一隅阅读》。可打开日志文件夹或安全弹出。任一环节失败（含组件缺失或哈希不一致）留在步骤 4 并列出差异组件，可「重新校验 MD5」（仅回读校验）或「重新写入并重试」。
7. 启动脚本已内置在安装器中：KUAL 扩展（`config.xml`、`menu.json`、`bin/start.sh`、`bin/status.sh`）与直接部署的 `documents/legado-kindle.sh` 由安装器按所选方式自动静默写入并回读校验，无需用户手写。左侧栏底部另有「导出启动脚本」，把同一套通用脚本导出到 exe 同级 `data/launchers/` 并打开文件夹，供手动 USB 复制场景直接使用。
8. 说明：KPM v0.2.4 的 CLI 不支持本地 `.kpkg` 安装参数，因此 KPM 部署由 PC 等价写入最终目录与 KPM 包目录，不在设备端执行 `kpm install`；启动时由启动器调用 `/var/local/kmc/bin/kpm launch legado-kindle`（失败自动回退直接运行）。

## 书源登录

首页「书源登录」用于给需要登录的书源写入 Cookie（需 Kindle 已开启 Web 服务，默认端口 1122）：

- 填写设备地址（如 `http://10.0.0.147:1122`）连接，列表显示设备上的书源：`loginUrl` 为 http(s) 网址的源点「打开登录页」打开该登录页；脚本型 / `loginUi` 型 / 无 `loginUrl` 的源点「网页登录」（有 Cookie 时统一显示「重新登录」）打开书源站点首页，在窗口里自行登录即可。
- 关窗时助手读取登录地址、窗口当前地址与书源站点域名（去重）的全部 Cookie（含 HttpOnly，同名以后者为准），通过设备接口写入对应书源请求头并立即生效；已有 Cookie 的书源「重新登录」即覆盖更新，无需手工复制。
- 「粘贴」按钮保留为兜底（如站点禁止内嵌浏览器登录），手动粘贴 Cookie 字符串同样写入请求头。
- 设备端新增接口：`GET /booksource/loginList`（书源登录摘要）、`POST /booksource/cookie`（`{url, cookie}`，合并进 `header.Cookie` 并保留其它请求头；`cookie` 为空表示清除）。

## WebView 渲染辅助

连接设备后，书源登录页同时把一隅助手作为设备的 **WebView 渲染节点**（状态显示「WebView 辅助已开启」），处理设备端无法直接抓取的书源页面：

- 书源规则带 `webView:true`（如 `searchUrl`、`chapterUrl`、`nextContentUrl`）：设备引擎把渲染任务排队到 `cache/webview-queue/`，助手轮询 `GET /webview/tasks` 认领，用隐藏的 WebView2 窗口加载页面、等待加载完成与 `webViewDelayTime`、执行 `webJs`，再把最终 URL、HTML 与 Cookie 通过 `POST /webview/result` 回传；设备端回填响应并注入 Cookie 继续解析。仅支持 GET（POST 会明确报错）。
- `java.startBrowserAwait` / `showBrowser`（人机验证、登录页等）：助手弹出可见窗口，底部提示「完成页面操作后直接关闭本窗口」，用户关窗后回传页面 HTML / 最终 URL / Cookie；`startBrowser` 等不等待结果的调用只打开窗口。
- 没有助手在线时（无心跳），设备端立即报错「需要 WebView 渲染：请在电脑上打开「一隅助手」→ 书源登录，连接此设备后重试」，不会空等。
- 设备端接口：`GET /webview/tasks`（认领任务并刷新心跳）、`GET /webview/ping`（仅心跳）、`POST /webview/result`（回传结果）。任务文件 15 分钟后自动清理。
- 批量搜索时任务逐条串行渲染（每条隐藏窗口约 1–4 秒），并发搜索里需要 WebView 的源可能因等待超时而标记失败，可在助手连接后重试。

## 问题反馈

左侧栏底部「问题反馈」打开 Bug 反馈页，与 APP 的 `/bug` 页面同源同款，共用反馈服务端（`app_id=legado-kindle`，`platform=desktop`）：

- 保留：问题类型、问题描述 / 复现步骤 / 联系方式、图片上传（最多 4 张、单张 ≤2 MB、合计 ≤6 MB）、提交结果与查询凭证、我的反馈与进度查询。
- 删去：**截取 Kindle 当前画面**（安装器读不到 Kindle 帧缓冲）。
- 诊断信息改为安装器与已连接设备（安装器版本、系统；已连接则显示 Kindle 型号 / 固件 / 连接方式）；新增 **Kindle 固件版本（必填）**，已连接时自动填入、可修改，未连接时按「设置 → 设备信息」手动填写，格式如 `5.19.2` 或 `5.16.2.1.1`；「附带运行日志」取安装器自己的 `logs/install.log`（最近 200 行，自动脱敏，≤64 KB）。
- 反馈页的「我的反馈」用安装器自己的设备标识 `data/feedback-device-id`；查询凭证存在本机 WebView 的 localStorage。
- 服务端地址默认 `http://40.233.123.183:28633`，可在 exe 同级 `config.json` 用 `feedback_server_url` 覆盖，或设环境变量 `LEGADO_FEEDBACK_SERVER_URL`。

## 安全边界

- 只写 `/mnt/us/legado-kindle/**`、`/mnt/us/kmc/kpm/packages/legado-kindle/**`、`/mnt/us/extensions/legado-kindle/**`、`/mnt/us/documents/legado-kindle.sh`，以及旧版安装器遗留路径的清理（`/mnt/us/documents/legado-kindle-install.sh(.done)`、`/mnt/us/legado-kindle/install-result*.txt`）；不触碰系统分区，不需要管理员权限。
- `.kpkg` 校验：路径穿越/链接拒绝、总解压体积上限 200 MB、manifest 字段与平台匹配、SHA-256 展示。
- 主要组件 MD5：安装包根目录 `md5sums.txt` 记录 APP 主要组件 MD5（`legado-kindle-rs/kpm/build_kpm.py` 打包时实时生成）；安装器先核对清单与包内实际文件一致，写入后再重新打开 USB 通道回读设备文件计算 MD5 逐项比对，不一致不进入完成页。
- Shell 脚本（`.sh`）写入设备前统一规范为 UTF-8 / LF（去 BOM、CRLF→LF），避免 Windows 工作区检出的 CRLF 在设备 BusyBox ash 上报 `unexpected word (expecting do)` 语法错误；打包脚本同样以 LF 写入 `app/run.sh` 与钩子脚本。旧 CRLF 包的 `md5sums.txt` 若记录原始 CRLF 哈希仍可按规范化后的 LF 内容完成校验。
- 序列号只以打码形式传到前端，日志不记录序列号与原始 WPD 设备路径。
- 反馈只在你点击「提交反馈」时上送；日志字段不含序列号、阅读数据与书源内容，本地日志也不记录这些提交正文。

## 当前状态

- `cargo test`：55 项单元测试中 53 项通过、2 项需要外部反馈服务的用例为 ignored——覆盖 `.kpkg` 校验/解包、路径穿越与符号链接拒绝、manifest 字段校验、手动越狱方式与部署方式映射（含 LanguageBreak → KUAL 扩展）、路径映射与三种启动器/菜单配置（`sh -n` 语法检查、menu.json 解析、config.xml 内容）、PC 写入最终布局 / KPM 目录同步 / KUAL 扩展写入并移除旧书库 scriptlet、通用启动脚本导出、Shell 脚本 CRLF/BOM 规范化与旧包 MD5 兼容、KUAL 扩展盘符特征检测、回读版本与 MD5 一致/不一致/清单缺失、主要组件清单解析/比对、MD5 标准向量与流式文件哈希、已装版本来源优先级与二进制内嵌版本提取、MTP 写入分块（按设备 optimalTransferSize，上限 64 KB）、大容量存储通道读写与盘符探测/手动盘符校验、WPD 设备枚举调用、绿色目录与日志时间戳、反馈字段校验（含固件版本必填与格式）与请求体组装、日志截尾、反馈设备标识。
- 界面/交互验证：通过 CDP 驱动 release 版安装器验证了设备页盘符选择器、检测到 MTP 设备时隐藏旧款盘符选择区、侧栏「导出启动脚本」、步骤 3 手动选择与 KPM / KUAL 扩展 / 直接部署提示、步骤 4 七步进度与错误重试、完成页启动方式与部署方式展示。
- CRLF 测试包验证：构造 `app/run.sh` 为 CRLF、`md5sums.txt` 记录原始 CRLF 哈希的 0.3.140 安装包，经临时盘符 `W:` 以直接部署安装成功，写入设备后的 `bin/run.sh` 为 LF 且 7 个主要组件 MD5 一致。
- **真机验证（Kindle Paperwhite 6 · MTP）**：用新安装器从 0.3.138 升级到 0.3.139，手动选择 Véra（hdnext）→ KPM 部署，写入 9 个文件 16.4 MB，7 个主要组件 MD5 一致，版本回读 `0.3.139`；SSH 独立复核根应用清单、KPM 包清单、`md5sums.txt` 与 7 个文件实际 md5 完全一致，旧 scriptlet / install-result 已清除。
- **LanguageBreak → KUAL 扩展路径验证**：用临时盘符 `W:`（模拟仅含 `documents` 的旧款设备，并预置旧 `documents/legado-kindle.sh`）选择 LanguageBreak，安装器写入 9 个应用文件及 `extensions/legado-kindle/{config.xml,menu.json,bin/start.sh,bin/status.sh}`，旧书库 scriptlet 被移除、无 `kmc` 目录，全新安装回读 `0.3.139` 且 7 个组件 MD5 一致；完成页显示「打开 KUAL → 点击「启动 一隅阅读」」与安装方式「KUAL 扩展」。
- **直接部署路径验证**：选择「其他方式 / 已越狱」时写 `documents/legado-kindle.sh` 直接 `exec sh .../bin/run.sh`，不写 KPM 记录；早期临时盘符 `W:` 直接部署实测成功，当前由单元测试覆盖布局、清理与启动器语法。
- APP 打包验证：`legado-kindle-rs/kpm/build_kpm.py` 生成的 `.kpkg` 根目录附带 `md5sums.txt`，组件 MD5 与包内实际文件一致。
- 反馈服务端联调（`cargo test -- --ignored`）：联通 `/api/v1/feedback` 列表接口；提交通道用一张损坏图片触发服务端 400（不落库）验证了错误回传。
- `cargo build --release`：产出单文件 `target/release/yiyu-reader-installer.exe`；已启动 release 版验证窗口正常渲染，exe 同级生成 `data/`（WebView2）与 `logs/install.log`。

## 已知限制（P0）

- 仅 Windows；SSH 零点击通道、越狱资产下载、规则远端更新、回滚属于 P1。
- KPM 部署不在设备端执行 `kpm install`（KPM v0.2.4 不支持本地 `.kpkg` CLI）；由 PC 等价写入 KPM 包目录，书库入口优先通过 KPM 启动，KPM 不可用时回退直接运行 `bin/run.sh`。
- 旧款实体 Kindle 的 USB 大容量存储与 LanguageBreak/KUAL 路径仅通过单元测试与临时盘符 `W:` 验证，尚未在真实旧款 Kindle 上实测；自动识别不到时可在第二步手动选择盘符。
- KUAL 扩展要求设备已安装 KUAL；当前只生成 `extensions/legado-kindle/` 扩展目录，不安装 KUAL 本体，也不支持 KUALA 专属目录或 Booklet 启动器（菜单项的 KUALA 兼容性未在真机验证）。
- `rules/methods.json` 的固件区间是设计时快照，仅用于方式说明展示；部署方式由规则的 `deployment_mode` 显式指定，修改前仍需按 KindleModding 官方文档核对。
