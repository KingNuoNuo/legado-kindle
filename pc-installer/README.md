# legado-kindle PC 安装器（Tauri 2 · 绿色版）

legado-kindle 项目的 PC 端安装器：通过 USB 把 [legado-kindle](https://github.com/KingNuoNuo/legado-eink) 装到 Kindle 上。**绿色软件**：单个 exe 双击即用，不需要安装、不写注册表、不需要管理员权限；运行数据与日志都在 exe 同级目录，删掉整个文件夹即彻底卸载。

首版（P0）范围：Windows 10/11 x64 + USB 通道（MTP 与 USB 大容量存储）。

## 下载

最新发布：[v0.1.0 · 绿色版 PC 安装器](https://github.com/KingNuoNuo/legado-kindle/releases/tag/v0.1.0)（2026-12-23 发布）

- `legado-kindle-installer_0.1.0_x64.exe` · 8.47 MB · SHA-256 `900fc1a7907c89a47f77fca6fcd47536b3ac557f85ee72e05e6e8c0562fea87e`

设计文档：`docs/design/PC_INSTALLER_DESIGN.md`；UI 稿：`docs/design/pc-installer/`（`overview.png` 为六屏总览）。

## 运行目录布局

把 `legado-kindle-installer.exe` 放到任意可写目录（不要放 `Program Files`），首次运行后自动生成：

```
legado-kindle-installer.exe   主程序（前端资源、规则库已内嵌，单文件即可运行）
config.json                   （可选）覆盖默认仓库地址
data/                         WebView2 数据目录（缓存、localStorage）
logs/install.log              安装日志（超过 2 MB 轮转为 install.old.log）
```

`config.json` 示例：

```json
{ "repo_url": "https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo" }
```

运行依赖：Windows 11 自带 WebView2 Runtime；Windows 10 若未安装，首次启动会提示，安装 Microsoft Edge WebView2 Evergreen Runtime 即可（系统组件，不随本软件安装）。

## 源码目录

```
pc-installer/
  src-tauri/
    Cargo.toml
    tauri.conf.json           appDirectoriesOverride = ./data；bundle.active = false（不打安装包）
    capabilities/default.json
    rules/methods.json        内置越狱方式规则（固件区间待按官方文档核对）
    src/
      main.rs / lib.rs        Tauri 入口与命令
      paths.rs                绿色目录（exe 同级 data/logs/config）与日志
      models.rs               前后端数据结构
      package.rs              .kpkg 校验、解包、仓库拉取
      rules.rs                越狱方式匹配与推荐
      device.rs               大容量存储识别、设备信息
      mtp.rs                  Windows WPD（MTP）设备枚举与读写
      transport.rs            统一文件通道与 /mnt/us 写入白名单
      installer.rs            scriptlet 生成、写入、轮询与校验
  ui/                         原生 HTML/CSS/JS 前端（无构建步骤，已内嵌进 exe）
  docs/design/                设计文档与六屏 UI 稿
  make_icons.py               重新生成图标（输出到 src-tauri/icons/）
```

## 构建

前置：Rust stable（MSVC 工具链）、Visual Studio 2022 生成工具（C++ 工作负载 + Windows SDK）。

```powershell
cd src-tauri
cargo test                 # 单元测试
cargo build --release      # 产出 target/release/legado-kindle-installer.exe（单文件绿色版）
```

无需 Tauri CLI，也不产出 NSIS/MSI 安装包；把生成的 exe 复制到任意目录即可分发。

## 使用

0. 启动时先弹出「你的 Kindle 是否已经越狱？」：选「是，继续安装」进入向导；选「否，退出」关闭安装器。弹窗下方列出各越狱方式的开源链接（Véra 官方指南、WinterBreak、AdBreak、SpringBreak、SpiderCat、Shadow、LanguageBreak 的 GitHub 仓库与 KindleModding 越狱文档），点击用默认浏览器打开。
1. 选择安装包：官方/仓库 manifest 地址，或本地 `.kpkg`（也可直接拖进窗口）。
2. 用 USB 连接 Kindle，安装器自动识别型号、固件、通道与越狱状态。
3. 按固件匹配越狱方式（首版仅展示适用性、设备端步骤与官方文档，不自动下载越狱文件）；已越狱可直接跳过。
4. 点击「开始安装」：安装器校验包、本地解包、写入 `/mnt/us/legado-kindle/import/` 与 `/mnt/us/documents/legado-kindle-install.sh`。
5. 在 Kindle 书库中点击《legado-kindle 安装》一次；设备端优先走 KPM 本地安装，没有 KPM 时按标准布局直接部署，并写 `/mnt/us/legado-kindle/install-result.txt`。
6. 安装器轮询结果并校验，完成后安全弹出；可在完成页打开日志文件夹。

## 问题反馈

左侧栏底部「问题反馈」打开 Bug 反馈页，与 APP 的 `/bug` 页面同源同款，共用反馈服务端（`app_id=legado-kindle`，`platform=desktop`）：

- 保留：问题类型、问题描述 / 复现步骤 / 联系方式、图片上传（最多 4 张、单张 ≤2 MB、合计 ≤6 MB）、提交结果与查询凭证、我的反馈与进度查询。
- 删去：**截取 Kindle 当前画面**（安装器读不到 Kindle 帧缓冲）。
- 诊断信息改为安装器与已连接设备（安装器版本、系统；已连接则显示 Kindle 型号 / 固件 / 连接方式）；新增 **Kindle 固件版本（必填）**，已连接时自动填入、可修改，未连接时按「设置 → 设备信息」手动填写，格式如 `5.19.2` 或 `5.16.2.1.1`；「附带运行日志」取安装器自己的 `logs/install.log`（最近 200 行，自动脱敏，≤64 KB）。
- 反馈页的「我的反馈」用安装器自己的设备标识 `data/feedback-device-id`；查询凭证存在本机 WebView 的 localStorage。
- 服务端地址默认 `http://40.233.123.183:28633`，可在 exe 同级 `config.json` 用 `feedback_server_url` 覆盖，或设环境变量 `LEGADO_FEEDBACK_SERVER_URL`。

## 安全边界

- 只写 `/mnt/us/legado-kindle/**`、`/mnt/us/documents/legado-kindle*.sh`；不触碰系统分区，不需要管理员权限。
- `.kpkg` 校验：路径穿越/链接拒绝、总解压体积上限 200 MB、manifest 字段与平台匹配、SHA-256 展示。
- 序列号只以打码形式传到前端，日志不记录序列号与原始 WPD 设备路径。
- 反馈只在你点击「提交反馈」时上送；日志字段不含序列号、阅读数据与书源内容，本地日志也不记录这些提交正文。

## 当前状态

- `cargo test`：31 项单元测试通过——`.kpkg` 校验/解包、路径穿越与符号链接拒绝、manifest 字段校验、越狱方式匹配、scriptlet 生成（含 Git `sh -n` 语法检查）、大容量存储通道读写、WPD 设备枚举调用、绿色目录与日志时间戳、反馈字段校验（含固件版本必填与格式）与请求体组装、日志截尾、反馈设备标识。
- 反馈服务端联调（`cargo test -- --ignored`）：联通 `/api/v1/feedback` 列表接口；提交通道用一张损坏图片触发服务端 400（不落库）验证了错误回传。
- `cargo build --release`：产出单文件 `target/release/legado-kindle-installer.exe`。
- 已启动 release 版验证：窗口正常渲染，exe 同级生成 `data/`（WebView2）与 `logs/install.log`。
- **尚未验证**：真实 Kindle（PW6 / MTP）上的写入、scriptlet 执行与结果回读；WPD 写入/删除分支与 `kpm install` 本地安装参数需在真机或 10.0.0.238 模拟器上实测。

## 已知限制（P0）

- 仅 Windows；SSH 零点击通道、越狱资产下载、规则远端更新、回滚属于 P1。
- KPM 本地安装的命令参数（`kpm install <file>` / `kpm -U <file>`）需在真机或 10.0.0.238 模拟器上实测确认；scriptlet 已做两种写法回退与直接部署兜底。
- `rules/methods.json` 的固件区间是设计时快照，实现使用前需按 KindleModding 官方文档核对。
