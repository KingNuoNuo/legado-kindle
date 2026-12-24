# PC 端安装器设计 · KINDLE INSTALLER

> 目标平台：Windows 10/11 x64（主）；macOS / Linux 仅大容量存储机型（预留）
> 设计稿：`design/pc-installer/overview.png`；单屏 `01-package.png` ~ `06-unsupported.png`
> 源码稿：同目录 `mock.css`、`01-package.html` ~ `06-unsupported.html`
> 性质：**只做设计与 UI 稿**，不修改 `legado-kindle-rs/`、`dist/`、`tools/`。

## 0. 概念与范围

在 PC 上运行一个向导式安装器，把 `legado-kindle` 装进通过 USB 连接的 Kindle。用户只需做四件事：选包 → 插线 → 选越狱方式 → 在设备上点一下确认（或走 SSH 时什么都不用点）。

**关于「KDM 安装包」**：已与需求方确认，KDM 即仓库现有的 KPM 格式 `.kpkg`（`legado-kindle-rs/kpm/build_kpm.py` 生成，tar.gz，内含 `manifest.json` + `install.sh / launch.sh / uninstall.sh` + `app/` + `assets/`）。包输入层仍保留适配器接口（`KpkgAdapter` 为首个实现），后续要支持别的包格式只需新增适配器。

**目标**

- 一个安装包输入口：官方最新 / 本地 `.kpkg` / 仓库 manifest 地址。
- 自动识别 USB 连接的 Kindle：型号、固件、序列号、连接通道（MTP 或大容量存储）、越狱状态。
- 按型号与固件推荐越狱方式；不适用的一律灰掉并写明原因；没有可用方式时给出明确出口。
- 把安装包与启动入口写入 `/mnt/us`，在设备侧完成落位与校验。
- 全程可回退、可查看日志、可安全弹出；不要求管理员权限。

**非目标**

- 不重写越狱工具本身，不做固件降级，不碰系统分区。
- 不替代 KPM：设备上已有 KPM 时优先走 KPM 安装，保留其更新/卸载记录。
- 不做传书、书源、备份（Web 端 `:1122` 已有）。

## 1. 关键事实与自动化边界

先明确「连接 USB，自动安装」能做到哪一步：

- USB 对大容量存储机型只是一个磁盘；对 12 代 / 2024 款（含 PW6、Basic 2024、Scribe）是 **MTP**，Windows 里没有盘符，只在「此电脑」下显示便携设备；macOS 不直接暴露 MTP。
- 未越狱的 Kindle 不会执行 PC 写入的任何脚本；越狱后，`/mnt/us/documents/*.sh` 里的 scriptlet 也要**在书库中被点一次**才会执行。
- 因此纯 USB 通道下，PC 能自动完成「检测 → 写文件 → 校验 → 弹出」，**最后一步必须在设备上点一次**；只有启用 SSH 通道才能零点击。

| 设备状态 | 通道 | PC 自动完成 | 用户最后一步 |
| --- | --- | --- | --- |
| 已越狱（有/无 KPM） | USB 大容量存储 | 识别、写入、校验、弹出 | 在书库点一次《legado-kindle 安装》scriptlet |
| 已越狱（有/无 KPM） | USB MTP | 同上（WPD 读写） | 同上 |
| 已越狱 + SSH 已开启 | USB 网络 / 局域网 | 全部，含 `kpm install` 与日志回传 | 无 |
| 未越狱 | USB | 按所选方式拷贝越狱文件、逐步引导 | 在设备上完成越狱交互（切换语言、点广告等） |

## 2. 技术选型

| 方案 | 体积 | MTP/大容量存储 | 跨平台 | 与仓库栈匹配 | 结论 |
| --- | --- | --- | --- | --- | --- |
| **Tauri 2（Rust + 原生 HTML/CSS/TS）** | ~8–12 MB | Rust `windows` crate 调 WPD；跨平台目录枚举 | Win/macOS/Linux | 高（仓库以 Rust 为主，设计稿本身就是 HTML/CSS） | **推荐** |
| .NET 8 WPF / WinUI 3 | ~60 MB（自包含） | WPD COM 互操作最省事 | 仅 Windows | 低 | 若只要 Windows 且想最快落地可选 |
| Electron | ~150 MB | 需原生模块或外部工具 | 三端 | 低 | 不推荐 |

**推荐 Tauri 2**，Windows 优先；前端不引框架，沿用设计稿的原生 HTML/CSS。WPD 封装为独立模块，失败时退化为「让用户在资源管理器里拖入」的手动兜底。

## 3. 总体架构

```
pc-installer/
  src-tauri/src/
    device/       枚举 USB 设备、识别型号/固件、热插拔、安全弹出
    transport/    统一文件通道：MassStorage / Mtp(WPD) / Ssh
    package/      包适配器：KpkgAdapter（tar.gz）、RepoManifest；安全校验
    jailbreak/    methods.json 规则、兼容匹配、越狱文件暂存、步骤状态机
    installer/    安装计划、scriptlet 生成、结果轮询、回滚、日志
    rules/        内置 methods.json + 远端更新
  ui/             五屏 + 状态页（HTML/CSS/TS）
  rules/methods.json
```

```
[选包] → PackageInfo ─┐
[USB 连接] → DeviceInfo ─┼→ 兼容匹配 → 安装计划 → Transport 写入 → 设备 scriptlet → 结果校验 → 安全弹出
[越狱方式] → Method ────┘
```

**Transport 接口**（设备路径统一用 `/mnt/us/...`，由各通道翻译）：

```rust
trait Transport {
    fn kind(&self) -> TransportKind;              // MassStorage | Mtp | Ssh
    fn exists(&self, dev_path: &str) -> Result<bool>;
    fn stat(&self, dev_path: &str) -> Result<Stat>;      // size, mtime, is_dir
    fn read(&self, dev_path: &str, max: u64) -> Result<Vec<u8>>;
    fn write(&self, dev_path: &str, data: &[u8]) -> Result<()>;
    fn mkdir_all(&self, dev_path: &str) -> Result<()>;
    fn remove(&self, dev_path: &str) -> Result<()>;
    fn flush_and_eject(&self) -> Result<()>;
}
```

写入白名单：仅 `/mnt/us/legado-kindle/**`、`/mnt/us/documents/legado-kindle*.sh`、`/mnt/us/kpm/**`（仅当越狱方式要求）。任何 `..`、绝对路径越界、指向白名单外的符号链接一律拒绝。

## 4. 设备接入层

**枚举顺序**

1. 大容量存储：列可移动盘，根目录同时存在 `documents` 与 `system` 视为 Kindle 候选；读 `system/version.txt`（若存在）与卷标。
2. MTP：Windows WPD 枚举 `GUID_DEVINTERFACE_WPD`，匹配 Amazon VID `0x1949` 或名称含 Kindle；打开 Internal Storage，读 `system/version.txt`、统计容量。
3. 序列号：USB 描述符 iSerialNumber（大容量存储可从卷信息补充）；界面只显示前后各 4 位，中间打码。
4. 型号：序列号前缀 + 固件版本映射到营销名（如 `Kindle Paperwhite 6（12 代）`）；映射表随 rules 更新。
5. 越狱标记：检查 `/mnt/us/legado-kindle/bin/legado-kindle`（已装本应用）、`/mnt/us/documents/legado-kindle.sh`（书库入口）、`/mnt/us/kpm`（旧版 KPM 痕迹）、`/mnt/us/libkh` 或 `/mnt/us/.jailbreak` 等常见标记；**读不到不等于没越狱**，统一显示「未检测到越狱」，并在下一步允许用户手动声明已越狱。
6. 固件读不到（部分 MTP 设备不暴露 `system` 目录）：显示「未知」，让用户从 Kindle「设置 → 设备信息」抄固件版本，或直接选择「已越狱」。

**热插拔**：Windows 监听 `WM_DEVICECHANGE`，其他平台 1s 轮询；同一时间只允许一个目标设备，多台时顶部下拉切换。

**安全弹出**：写入完成后先 flush，再调系统弹出（大容量存储 `DeviceIoControl(IOCTL_STORAGE_EJECT_MEDIA)`；MTP 关闭 WPD 会话并提示可拔线），失败时降级为「请手动弹出」。

## 5. 安装包层

三种来源：

- **官方最新**（默认）：拉取仓库的 `manifest.json`（KPM 仓库格式，`packages.legado-kindle.artifacts[]`），取 `supported_platforms` 含当前设备平台的最新 artifact。
- **本地文件**：拖入或选择 `.kpkg`。
- **仓库地址**：粘贴任意 KPM 仓库 `manifest.json` URL。

校验（任一失败即阻断并说明原因）：

1. 解包安全：tar 条目不得为绝对路径、不得含 `..`、不得为指向包外的链接；总解压体积上限 200 MB。
2. `manifest.json` 必填：`id / name / version / author / supported_platforms`；`version` 为整数数组，拼成 `x.y.z`。
3. 平台匹配：`supported_platforms` 必须包含设备平台（`kindlehf` 或 `kindlepw2`）；不匹配时阻断并写明设备平台。
4. 依赖：`dependencies` 非空时列出，并提示将尝试通过 KPM 一并安装。
5. 展示：包名、版本、作者、平台、大小、SHA-256（前 8 / 后 4）、文件清单；`install.sh` 等钩子脚本可展开查看。

包适配器接口：`parse(source) -> PackageInfo`、`extract(dest) -> Vec<Entry>`；首个实现 `KpkgAdapter`。

## 6. 越狱方式层

规则不写死在代码里，放 `rules/methods.json`（内置一份，启动时尝试远端更新，失败静默用内置）：

```json
{
  "schema": 1,
  "updated": "2026-12-22",
  "methods": [
    {
      "id": "vera",
      "name": "Véra（hdnext）",
      "firmware": { "min": "5.17.1", "max": "5.20.3" },
      "models": ["*"],
      "exclude_models": ["kindle_scribe_2024"],
      "requires": { "registered": true, "ads": false, "wifi": true },
      "bundles_kpm": true,
      "risk": "medium",
      "eta_minutes": 10,
      "assets": [
        { "url": "https://.../payload.zip", "sha256": "...", "dest": "/mnt/us/..." }
      ],
      "on_device_steps": [
        { "title": "打开飞行模式", "detail": "..." },
        { "title": "在搜索栏输入 ;kpm install ...", "detail": "..." }
      ],
      "completion_markers": ["/mnt/us/..."],
      "doc_url": "https://..."
    }
  ]
}
```

**兼容判定**：固件按四段数字比较（`5.18.0.2`）；先看型号是否在 `models` 且不在 `exclude_models`，再看固件区间；`requires.ads` 为真而设备是否带广告未知时，显示「需带广告的已注册设备」并让用户勾选确认。推荐顺序：区间命中 → 风险低 → 预装 KPM → 需要交互少。

**目录条目**（设计时快照，**实现前按 KindleModding 官方文档逐条核对**，范围以 methods.json 为准）：

| 方式 | 固件范围（待核对） | 要点 |
| --- | --- | --- |
| LanguageBreak | ≤ 5.16.2.1.1 | 旧路线，语言切换触发，KUAL/MRPI 生态 |
| WinterBreak | 5.16.3 – 5.18.0.2 | 新路线，完成后带 KPM |
| AdBreak | 5.18.1 – 5.18.5.0.1 | 仅带广告的已注册设备；Scribe / Colorsoft 不适用 |
| Véra（hdnext） | 5.17.1 – 5.20.3（kindlemodding.org/jailbreaks.json 口径） | 自带 KPM，KUAL 已过时 |
| SpringBreak / Sanctuary 等 | 以官方文档为准 | 通过更新 methods.json 接入，不改安装器 |

**越狱引导分四段**，界面用分段清单呈现：

1. **拷贝越狱文件**（自动）：按 `assets` 写入 `/mnt/us`，逐个显示路径与校验结果。
2. **在 Kindle 上操作**（人工）：逐步说明，每步可勾选「已完成这一步」；带设备端示意图。
3. **完成校验**（自动 + 确认）：读取 `completion_markers`；读不到则请用户确认设备已出现 KPM / 越狱成功标志。
4. **准备 KPM**：方式自带 KPM 则跳过；否则按方式说明安装 KPM，或直接走「免 KPM 直接部署」。

**无可用方式**：不提供「强行继续」。只给两个出口：打开兼容列表文档；或「我已通过其他方式越狱 → 直接安装」。

## 7. 安装执行层

**安装计划**由「包 + 设备 + 越狱方式」生成：

- **USB 通道（默认）**：
  1. PC 本地解包 `.kpkg`（不依赖设备端 `tar`），写入 `/mnt/us/legado-kindle/import/legado-kindle/`（`manifest.json`、`app/`、`assets/`、钩子脚本）。
  2. 同时写入原包 `/mnt/us/legado-kindle/import/legado-kindle_<版本>_<平台>.kpkg`。
  3. 写入 scriptlet `/mnt/us/documents/legado-kindle-install.sh`（带 `# Name: legado-kindle 安装` 与图标）。
  4. 用户点击后，scriptlet 在设备上：
     - 若找得到 `kpm`（`/var/local/kmc/bin/kpm` 或 PATH 中）：执行 KPM 本地安装（参数以设备上 `kpm -h` 为准，实现时在 10.0.0.238 实测）。
     - 否则：直接部署——把 `import/legado-kindle/app/` 复制到 `/mnt/us/legado-kindle/bin/`，`assets/` 合并到 `/mnt/us/legado-kindle/assets/`，写书库入口 `/mnt/us/documents/legado-kindle.sh`（内容与 `deploy/legado-kindle.sh` 一致）。
     - 两种路径都写结果标记 `/mnt/us/legado-kindle/install-result.txt`：`status=ok|fail`、`version=`、`mode=kpm|direct`、`time=`。
     - 脚本结束时把自身改名为 `legado-kindle-install.sh.done`（避免重复执行；下次安装覆盖重建）。
  5. PC 每 1.5s 读结果标记（WPD 读不到新文件时提示用户点「继续校验」）；校验版本号与关键文件哈希；显示成功或具体失败原因。
  6. 安全弹出。
- **SSH 通道（P1，首版不做）**：用户在「连接设备」展开高级项填主机/端口（默认 2222）/凭据；PC 直接 `scp` 包并执行 `kpm install` 或部署脚本，流式回传日志，无需在设备上点击。

**升级与回滚**：覆盖前把 `/mnt/us/legado-kindle/bin` 备份到 `/mnt/us/legado-kindle/backup/installer-<时间戳>/`（保留最近 2 份）；失败时提供「恢复上一版本」。阅读数据（`data/`、`books/`、`backup/`）永不删除。安装前提示先退出正在运行的 legado-kindle。

**日志**：`%LOCALAPPDATA%/legado-kindle-installer/logs/install-<时间>.log`，记录每一步耗时、路径、校验结果；序列号打码，不记录 SSH 密码/密钥。

## 8. 安全、异常与隐私

| 场景 | 处理 |
| --- | --- |
| 安装包校验失败 / 平台不符 | 阻断，指出具体字段与原因 |
| 可用空间不足（< 包体积 × 2 + 20 MB） | 阻断，显示需要与可用空间 |
| 未检测到设备 / 线缆仅充电 | 状态页给排查清单（换数据线、直插主板口、解锁屏幕） |
| MTP 写入中途断开 | 标记「部分写入」，重连后先清理 `import/` 临时目录再重试 |
| scriptlet 点了没反应 | 提示越狱可能不完整或书库未刷新；给「重启 Kindle 后再试」与「查看日志」 |
| 固件高于所有方式上限 | 不提供强行越狱，只给文档与「已越狱」出口 |
| 多台设备 | 顶部下拉切换，写入前二次确认目标设备名与序列号后四位 |
| 权限 | 不需要管理员；不写系统目录；不安装驱动（WPD 为 Windows 自带） |
| 隐私 | 不联网上报；仅访问包来源、规则来源与可选 SSH 目标 |

## 9. UI 设计

### 9.1 设计语言

延续墨水屏端的「纸墨」气质：暖纸底、墨黑主色、细线分隔、不用大色块；桌面端用轻微圆角与留白建立层级。中文界面，正文 14px，标题 26px。

| Token | 值 | 用途 |
| --- | --- | --- |
| `--paper` | `#F7F5F0` | 窗口主背景 |
| `--surface` | `#FFFFFF` | 卡片 |
| `--surface2` | `#F1EEE7` | 侧栏、标题栏、次级块 |
| `--ink` / `--ink2` / `--muted` | `#171614` / `#4B4943` / `#807C72` | 正文 / 次要 / 辅助 |
| `--line` / `--line2` | `#E2DED4` / `#CFCABE` | 分隔线 / 强调描边 |
| `--ok` / `--warn` / `--danger` | `#2E6B4F` / `#9A5A1C` / `#A62B1F` | 成功 / 警示 / 错误 |
| 主按钮 | 墨黑底白字，圆角 10，高 40 | 每屏只有一个主按钮 |
| 等宽字体 | Cascadia Mono / Consolas | 路径、哈希、版本号 |

### 9.2 窗口框架

- 尺寸 1080×720，最小 960×640，可缩放；系统标题栏「legado-kindle 安装器」。
- 左侧栏 232px：品牌区 → 五步进度（安装包 / 连接设备 / 越狱方式 / 安装 / 完成），每步有状态点、标题、一行摘要（完成后显示结果，如「0.3.138」「KPW6 · 5.19.2」）；底部显示规则库日期与版本号。
- 主区：标题 + 一句说明 + 内容；底部操作栏 68px：左「上一步」，右主按钮「下一步 / 开始安装 / 完成」，进行中只留「取消」。
- 进度只显示确定量（字节数、步骤数），**不显示假百分比**。

### 9.3 五屏 + 一状态页

**① 选择安装包**
- 分段控件：官方最新版 / 本地文件 / 仓库地址。
- 包卡片：图标、包名、版本胶囊、平台标签、来源、大小 / SHA-256 / 文件数；下方文件清单小胶囊；底部拖放区「把 .kpkg 拖到这里，或选择文件…」。
- 提示行：安装包只写入 `/mnt/us`，不修改系统分区。

**② 连接 Kindle**
- 左：设备卡——墨水屏样式设备示意图 + 状态胶囊（已连接 / 等待连接 / 未识别）；型号、固件、序列号（打码）、连接方式、存储、越狱状态六行。
- 右：「检测结果」四条（发现 USB 设备 / 读取设备信息 / 识别连接通道 / 检查越狱标记），每条的完成态与说明；下方 MTP 说明框；「重新检测」次按钮。
- 等待态：设备示意图改为虚线轮廓 + 「请用 USB 数据线连接 Kindle 并解锁屏幕」；未识别时展开排查清单。
- 固件未知：固件一行变为可编辑下拉 + 提示「在 Kindle 设置 → 设备信息 查看」。

**③ 选择越狱方式**
- 顶部右侧设备胶囊「KPW6 · 5.19.2」；说明行标注规则来源与更新日期。
- 推荐卡默认展开并选中：名称、固件范围、一句话说明、前置条件胶囊（需 WiFi / 已注册 / 预装 KPM）、预计时长、风险等级；展开区显示三段式流程（拷贝 / 设备操作 / 校验）。
- 不适用方式折叠在下方，每张写明原因（如「固件高于上限 5.18.0.2」）。
- 次出口：「设备已经越狱？跳过越狱，直接安装 →」。
- 底部警示条：越狱有风险，固件只能单向升级；操作前备份 `/mnt/us/documents`。
- 设备已越狱时：该屏首卡变为「设备已越狱」+「跳过越狱，直接安装」主按钮。

**④ 安装**
- 顶部摘要三格：安装包 / 设备 / 通道。
- 进度条 + 「4 / 6 步 · 写入 4.8 MB / 7.2 MB」。
- 左：步骤日志（✓ 完成 / ● 当前 / ○ 待办），每行带结果说明与耗时。
- 右：「将写入 /mnt/us」路径卡 + 不触碰系统分区脚注。
- 需要设备确认时，主区下方出现高亮操作卡：说明 + 主按钮「我已在设备上点击，继续校验」；SSH 模式下该卡不出现。
- 失败：当前行变红并展开错误面板（原因 / 处理 / 重试此步 / 查看日志）。

**⑤ 完成**
- 居中大勾 + 「安装完成」+ 「legado-kindle 0.3.138 已安装到 Kindle Paperwhite 6」。
- 信息卡三行：启动方式（在书库点击《阅读EINK》）/ 数据目录（`/mnt/us/legado-kindle`，阅读数据与设置保留）/ 更新（重新运行安装器）。
- 操作：打开日志文件夹（次）、安全弹出并完成（主）。

**状态页 · 暂无可用越狱方式**
- 警示卡：当前固件 5.20.9 暂无已知越狱方式；说明固件高于规则库所有方式上限，不建议用旧方式强行尝试。
- 设备事实三行 + 两个出口：查看兼容列表（打开文档）、「我已通过其他方式越狱，直接安装」。

### 9.4 文案原则

- 动词开头，一句话说清结果：「在 Kindle 书库中点击《legado-kindle 安装》一次」。
- 错误必须给原因 + 下一步，不出现「未知错误」；技术细节放「查看详情」。
- 越狱相关措辞克制：不承诺「一键越狱」，如实说明哪些步骤需在设备上完成。

### 9.5 键盘与无障碍

- `Enter` 主按钮、`Esc` 上一步（安装中为取消确认）、`Ctrl+L` 打开日志。
- 焦点环 2px 墨黑外描边；状态不只靠颜色，配图标与文字；最小点击区 32px。

## 10. 里程碑与验收

| 阶段 | 范围 | 验收 |
| --- | --- | --- |
| **P0（MVP，首版）** | 仅 Windows 10/11 x64；仅 USB 通道；MTP + 大容量存储识别；本地/官方包；规则内置；USB scriptlet 安装（KPM 优先、否则直接部署）；结果校验；安全弹出；日志 | 真机 PW6（MTP）与一台大容量存储机型各走通一次全新安装与一次升级；模拟器 10.0.0.238 上验证 scriptlet 两种分支 |
| **P1** | 越狱方式资产下载与三段式引导（先接 Véra / WinterBreak）；规则远端更新；SSH 通道；回滚；英文界面 | 按规则库完成一次越狱文件暂存 + 设备操作引导；SSH 模式零点击安装成功 |
| **P2** | macOS/Linux（仅大容量存储，Linux 可加 libmtp）；卸载入口；自动更新 | 对应平台各走通一次 |

分发：GitHub Release 资产 `legado-kindle-installer_<版本>_x64-setup.exe`（NSIS）与便携 zip；未签名时首启会有 SmartScreen 提示，需在下载页说明。

## 11. 已确认范围（2026-12-22）

1. 「KDM 安装包」= KPM `.kpkg`，`KpkgAdapter` 为首个包适配器。
2. 首版只做 **USB 通道**：PC 自动完成检测、写入、校验与弹出，最后一步由用户在 Kindle 书库点击《legado-kindle 安装》一次。SSH 零点击通道不在首版，归入 P1。
3. 首版平台：**Windows 10/11 x64**。macOS 不直接暴露 2024 款 Kindle 的 MTP，归入 P2 且仅支持大容量存储机型。
