# PC 端安装器设计 · KINDLE INSTALLER

> 目标平台：Windows 10/11 x64（主）；macOS / Linux 仅大容量存储机型（预留）
> 设计稿：`design/pc-installer/overview.png`；单屏 `01-package.png` ~ `06-unsupported.png`
> 源码稿：同目录 `mock.css`、`01-package.html` ~ `06-unsupported.html`
> 性质：**只做设计与 UI 稿**，不修改 `legado-kindle-rs/`、`dist/`、`tools/`。

## 0. 概念与范围

在 PC 上运行一个向导式安装器，把 `legado-kindle` 装进通过 USB 连接的 Kindle。用户只需做三件事：选包 → 插线 → 手动选择越狱方式；之后由 PC 全程写入并回读校验，**不需要在 Kindle 上点击或做任何设备端操作**（USB 连接时设备处于 USB 画面，本身不可触控）。

**关于「KDM 安装包」**：已与需求方确认，KDM 即仓库现有的 KPM 格式 `.kpkg`（`legado-kindle-rs/kpm/build_kpm.py` 生成，tar.gz，内含 `manifest.json` + `install.sh / launch.sh / uninstall.sh` + `app/` + `assets/`）。包输入层仍保留适配器接口（`KpkgAdapter` 为首个实现），后续要支持别的包格式只需新增适配器。

**目标**

- 一个安装包输入口：官方最新 / 本地 `.kpkg` / 仓库 manifest 地址。
- 自动识别 USB 连接的 Kindle：型号、固件、序列号、连接通道（MTP 或大容量存储）、已装版本；旧款大容量存储机型额外支持手动选择盘符。
- 第三步不依赖固件/机型检测，由用户手动选择设备实际使用的越狱方式；按所选方式自动分配部署方式（带 KPM 的方式 → KPM 部署；LanguageBreak → KUAL 扩展；其余 → 直接部署）。
- 由 PC 经 USB 通道把应用文件直接写入 `/mnt/us/legado-kindle` 最终布局，并回读安装清单与主要组件 MD5 校验。
- 全程可回退、可查看日志、可安全弹出；不要求管理员权限。

**非目标**

- 不重写越狱工具本身，不做固件降级，不碰系统分区。
- 不在设备上执行 `kpm install` CLI（KPM v0.2.4 不支持本地 `.kpkg` 参数，且 USB 连接时无法点击设备端 scriptlet）；选择带 KPM 的越狱方式时由 PC 等价写入 KPM 包目录并同步清单/启动器，保留 KPM 启动与卸载入口。
- 不做传书、书源、备份（Web 端 `:1122` 已有）。

## 1. 关键事实与自动化边界

先明确「连接 USB，自动安装」能做到哪一步：

- USB 对大容量存储机型只是一个磁盘；对 12 代 / 2024 款（含 PW6、Basic 2024、Scribe）是 **MTP**，Windows 里没有盘符，只在「此电脑」下显示便携设备；macOS 不直接暴露 MTP。
- **连接 USB 时 Kindle 停在 USB 连接画面，屏幕无法点击**；设备端 `.sh` scriptlet 也无法触发，且 KPM CLI 不支持本地包参数。
- 因此 PC 经 USB 通道（WPD / 盘符）直接完成「检测 → 写入最终目录 → 回读版本与 MD5 校验 → 弹出」，**全程零设备点击**；设备端不执行脚本。

| 设备状态 | 通道 | PC 自动完成 | 设备端操作 |
| --- | --- | --- | --- |
| 已越狱（KPM 系方式，手动选择） | USB 大容量存储 / MTP | 识别、写应用 + KPM 包记录与书库入口、回读校验、弹出 | 无 |
| 已越狱（LanguageBreak，手动选择） | USB 大容量存储 / MTP | 识别、写应用 + KUAL 扩展入口（移除旧书库 scriptlet）、回读校验、弹出 | 无（需设备已安装 KUAL） |
| 已越狱（其他方式，手动选择） | USB 大容量存储 / MTP | 识别、直接写入应用 + 书库入口、回读校验、弹出 | 无 |
| 未越狱 | USB | 按所选方式引导越狱步骤（P1 自动下载越狱文件） | 在设备上完成越狱交互（切换语言、点广告等） |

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
    installer/    部署计划（KPM / KUAL 扩展 / 直接部署）、写入最终布局、回读版本与 MD5 校验、日志
    rules/        内置 methods.json + 远端更新
  ui/             五屏 + 状态页（HTML/CSS/TS）
  rules/methods.json
```

```
[选包] → PackageInfo ─┐
[USB 连接] → DeviceInfo ─┼→ 手动选择越狱方式 → 部署方式（KPM / KUAL 扩展 / 直接）→ Transport 写入最终布局 → 回读版本 + MD5 校验 → 安全弹出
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

写入白名单：仅 `/mnt/us/legado-kindle/**`、`/mnt/us/documents/legado-kindle*.sh`、`/mnt/us/kmc/kpm/packages/legado-kindle/**`（仅 KPM 部署时）、`/mnt/us/extensions/legado-kindle/**`（仅 KUAL 扩展部署时）。任何 `..`、绝对路径越界、指向白名单外的符号链接一律拒绝。手动选择盘符只接受盘符根目录（`X:\`）且必须含 `documents` 目录，避免误写系统盘。

## 4. 设备接入层

**枚举顺序**

1. 大容量存储：扫描盘符，根目录含 `documents` 且带 Kindle 特征（`system`、`legado-kindle`、`kpm`/`kmc`、`libkh`、`.jailbreak`、`extensions` 等任一）视为 Kindle 自动候选；读 `system/version.txt` 与容量。**识别不到或盘符不对时，第二步可手动选择盘符**（下拉列出含 `documents`/`system` 的盘符并标注是否带 Kindle 特征，选定后重新探测）。
2. MTP：Windows WPD 枚举 `GUID_DEVINTERFACE_WPD`，匹配 Amazon VID `0x1949` 或名称含 Kindle；打开 Internal Storage，读 `system/version.txt`、统计容量。
3. 序列号：USB 描述符 iSerialNumber（大容量存储可从卷信息补充）；界面只显示前后各 4 位，中间打码。
4. 型号：序列号前缀 + 固件版本映射到营销名（如 `Kindle Paperwhite 6（12 代）`）；映射表随 rules 更新。
5. 越狱标记：检查 `/mnt/us/legado-kindle/bin/legado-kindle`（已装本应用）、`/mnt/us/documents/legado-kindle.sh`（书库入口）、`/mnt/us/extensions/legado-kindle/menu.json`（KUAL 扩展入口）、`/mnt/us/kpm`（旧版 KPM 痕迹）、`/mnt/us/libkh` 或 `/mnt/us/.jailbreak` 等常见标记；**读不到不等于没越狱**，统一显示「未检测到越狱」，并在下一步允许用户手动声明已越狱。
6. 固件读不到（部分 MTP 设备不暴露 `system` 目录）：显示「未知」，让用户从 Kindle「设置 → 设备信息」抄固件版本，或直接选择「已越狱」。
7. 已装版本：按优先级读取真实已装 APP 版本——① 应用安装清单 `/mnt/us/legado-kindle/manifest.json`（KPM 部署与直接部署都会写入）；② KPM 包记录 `/mnt/us/kmc/kpm/packages/legado-kindle/manifest.json`（兼容 `/mnt/us/kpm/packages/legado-kindle/manifest.json`）；③ 已装主程序 `/mnt/us/legado-kindle/bin/legado-kindle` 二进制内嵌版本（适用于 `wt.py deploy` / 手工部署等无元数据的安装）；④ 旧版结果文件 `install-result.txt` / `install-result.prev.txt`（仅 `status=ok`，现已不再写入，仅作旧设备兜底）；⑤ 旧版暂存清单 `/mnt/us/legado-kindle/import/legado-kindle/manifest.json`。读到的版本附带来源标签，供界面展示与升级判定。与所选安装包比较：大于=升级安装、相等=重新安装、小于=降级安装、读不到=全新安装。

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
4. 依赖：`dependencies` 非空时列出（首版只展示，不自动安装依赖）。
5. 展示：包名、版本、作者、平台、大小、SHA-256（前 8 / 后 4）、文件清单；`install.sh` 等钩子脚本可展开查看。
6. 主要组件 MD5：APP 打包（`legado-kindle-rs/kpm/build_kpm.py`）在包根目录附带 `md5sums.txt`（标准 `md5sum` 格式），记录入包主要组件的 MD5；安装器在解包阶段核对清单与包内实际文件一致，写入设备后通过 USB 通道回读设备文件计算 MD5 并逐项比对。

包适配器接口：`parse(source) -> PackageInfo`、`extract(dest) -> Vec<Entry>`；首个实现 `KpkgAdapter`。

## 6. 越狱方式层

规则不写死在代码里，放 `rules/methods.json`（内置一份，启动时尝试远端更新，失败静默用内置）：

```json
{
  "schema": 1,
  "updated": "2026-12-26",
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

**手动选择与部署映射**：第三步**不做自动检测、不按固件/机型灰掉或推荐**，全部方式（Véra、WinterBreak、AdBreak、LanguageBreak、其他方式 / 已越狱）统一列出由用户按设备实际越狱方式手动选择；规则中的固件区间仅作为参考信息展示。部署方式由规则 `deployment_mode` 显式指定：Véra / WinterBreak / AdBreak → **KPM 部署**；LanguageBreak → **KUAL 扩展**；其他方式 / 已越狱 → **直接部署**。

**目录条目**（设计时快照，**实现前按 KindleModding 官方文档逐条核对**，范围以 methods.json 为准）：

| 方式 | 固件范围（待核对） | 要点 |
| --- | --- | --- |
| LanguageBreak | ≤ 5.16.2.1.1 | 旧路线，语言切换触发，默认写 KUAL 扩展入口（需已安装 KUAL） |
| WinterBreak | 5.16.3 – 5.18.0.2 | 新路线，完成后带 KPM |
| AdBreak | 5.18.1 – 5.18.5.0.1 | 仅带广告的已注册设备；Scribe / Colorsoft 不适用 |
| Véra（hdnext） | 5.17.1 – 5.20.3（kindlemodding.org/jailbreaks.json 口径） | 自带 KPM，KUAL 已过时 |
| SpringBreak / Sanctuary 等 | 以官方文档为准 | 通过更新 methods.json 接入，不改安装器 |

**越狱引导分四段**，界面用分段清单呈现：

1. **拷贝越狱文件**（自动）：按 `assets` 写入 `/mnt/us`，逐个显示路径与校验结果。
2. **在 Kindle 上操作**（人工）：逐步说明，每步可勾选「已完成这一步」；带设备端示意图。
3. **完成校验**（自动 + 确认）：读取 `completion_markers`；读不到则请用户确认设备已出现 KPM / 越狱成功标志。
4. **分配部署方式**：所选方式带 KPM → KPM 部署；LanguageBreak → KUAL 扩展；其余 → 直接部署。若无法确认方式，选择「其他方式 / 已越狱」走直接部署。

## 7. 安装执行层

**安装计划**由「包 + 设备 + 越狱方式」生成：

- **USB 通道（默认，零设备点击）**：
  1. PC 本地校验并解包 `.kpkg`（不依赖设备端 `tar`）。
  2. **写入应用文件**（9 个文件 → `/mnt/us/legado-kindle/` 最终布局）：`bin/legado-kindle`、`bin/legado-engine`、`bin/run.sh`、`assets/ui-font.ttf` 与图标/开屏资源、`manifest.json`、`md5sums.txt`。MTP 写入分块按设备 `optimalTransferSize`（上限 64 KB）并设置 `WPD_OBJECT_SIZE`；覆盖前删除同名旧对象。
  3. **写入启动入口与部署记录**：
     - **KPM 部署**（Véra / WinterBreak / AdBreak）：同步 `/mnt/us/kmc/kpm/packages/legado-kindle/`（`manifest.json`、`launch.sh`、`install.sh`、`uninstall.sh`、`assets/*`、薄 `app/run.sh`）并写 `documents/legado-kindle.sh`（优先 `kpm launch legado-kindle`，失败回退直接运行 `bin/run.sh`）。
     - **KUAL 扩展**（LanguageBreak）：写 `/mnt/us/extensions/legado-kindle/`（`config.xml`、`menu.json`、`bin/start.sh`、`bin/status.sh`），KUAL 菜单项「启动 阅读EINK」经 `bin/start.sh` 延迟后台执行 `bin/run.sh`；并移除旧 `documents/legado-kindle.sh`，避免同时出现两个入口。
     - **直接部署**（其他方式 / 已越狱）：写 `documents/legado-kindle.sh` 直接 `exec sh /mnt/us/legado-kindle/bin/run.sh`。
     - 顺带清理旧版安装器可能遗留的 `documents/legado-kindle-install.sh(.done)` 与 `install-result*.txt`。
  4. **回读校验**：重开 USB 通道（避免 MTP 目录缓存）→ 读取安装清单确认版本与启动入口存在（KPM / 直接部署检查 `documents/legado-kindle.sh`，KUAL 扩展检查 `extensions/legado-kindle/bin/start.sh`）→ 逐项读取 7 个主要组件设备文件并计算 MD5，与包内 `md5sums.txt`/实际值比对。全部一致才进入完成页；不一致停留在步骤 4 列出差异组件，可「重新校验 MD5」或「重新写入并重试」。
  5. 安全弹出。
- **SSH 通道（P1，不做）**：仅作为远程部署增强，不依赖设备端 scriptlet。

**升级与回滚**：覆盖前把 `/mnt/us/legado-kindle/bin` 备份到 `/mnt/us/legado-kindle/backup/installer-<时间戳>/`（保留最近 2 份）；失败时提供「恢复上一版本」。阅读数据（`data/`、`books/`、`backup/`）永不删除。安装前提示先退出正在运行的 legado-kindle。

**日志**：`%LOCALAPPDATA%/legado-kindle-installer/logs/install-<时间>.log`，记录每一步耗时、路径、校验结果；序列号打码，不记录 SSH 密码/密钥。

## 8. 安全、异常与隐私

| 场景 | 处理 |
| --- | --- |
| 安装包校验失败 / 平台不符 | 阻断，指出具体字段与原因 |
| 可用空间不足（< 包体积 × 2 + 20 MB） | 阻断，显示需要与可用空间 |
| 未检测到设备 / 线缆仅充电 | 状态页给排查清单（换数据线、直插主板口、解锁屏幕） |
| MTP / 盘符写入中途断开 | 标记「安装中断」，保留用户数据；可「重新写入并重试」，无需设备端清理 |
| 回读版本或 MD5 不一致 | 停留在步骤 4，列出差异组件，提供「重新校验 MD5」与「重新写入并重试」 |
| 旧款 Kindle 盘符未自动识别 | 第二步「旧款 Kindle · USB 大容量存储」手动选择盘符；只接受含 `documents` 的盘符根目录 |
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
- 左：设备卡——墨水屏样式设备示意图 + 状态胶囊（已连接 / 等待连接 / 未识别）；固件、序列号（打码）、连接方式、存储、越狱状态、已装版本（含来源标签：安装清单 / KPM 安装记录 / 已装程序 / 安装结果 / 安装暂存清单）六行。
- 右：「检测结果」五条（发现 USB 设备 / 读取设备信息 / 识别连接通道 / 检测已装版本 / 检查越狱标记），每条的完成态与说明；下方 MTP 说明框；「重新检测」次按钮。
- 旧款 Kindle：下方增加「旧款 Kindle · USB 大容量存储」盘符选择卡——自动识别检查 `documents` 与 `system`/越狱标记；识别不到或盘符不对时下拉选择盘符并点「使用此盘符」（手工盘符需含 `documents` 目录）。
- 版本提示条（设备卡下方）：按「已装版本 → 安装包版本」提示 升级安装 / 重新安装 / 降级安装 / 全新安装；升级为绿色、重装为墨黑标签、降级为红色并提醒备份 `/mnt/us/legado-kindle/data`、未检测到已装版本按全新安装提示。
- 等待态：设备示意图改为虚线轮廓 + 「请用 USB 数据线连接 Kindle 并解锁屏幕」；未识别时展开排查清单。
- 固件未知：固件一行变为可编辑下拉 + 提示「在 Kindle 设置 → 设备信息 查看」。

**③ 选择越狱方式（手动选择）**
- 顶部右侧设备胶囊「KPW6 · 未知 · MTP」；说明行标注规则来源与更新日期。
- 说明卡：请手动选择设备实际使用的越狱方式；不依赖固件或机型检测；带 KPM 的方式采用「KPM 部署」，LanguageBreak 采用「KUAL 扩展」，其余采用「直接部署」；安装全程由 PC 经 USB 写入并回读校验，无需在 Kindle 上点击。
- 全部 5 个选项始终可选、不灰掉、不标注推荐：Véra（hdnext）、WinterBreak、AdBreak → `KPM 部署` 标签；LanguageBreak → `KUAL 扩展` 标签；「其他方式 / 已越狱」→ `直接部署` 标签。每卡显示名称、部署方式胶囊、固件区间（"其他"为「通用」）、说明、条件/时长/风险胶囊。
- 选中后展开三段流程：① 应用文件（`/mnt/us/legado-kindle/bin · assets`）② KPM 记录（同步 `/mnt/us/kmc/kpm/packages/legado-kindle`）、KUAL 入口（`/mnt/us/extensions/legado-kindle`）或书库入口（`documents/legado-kindle.sh` 直接启动）③ 回读校验（版本与主要组件 MD5）；再列出设备端越狱步骤说明（仅说明，安装不需点击）与官方文档链接。
- 未选择时底部提示「请先在上方选择一个方式，下一步才会启用」，主按钮禁用。
- 底部警示条：越狱有风险，固件只能单向升级；操作前备份 `/mnt/us/documents`。

**④ 安装**
- 进入前弹出安装确认框：标签（升级安装 / 重新安装 / 降级安装 / 全新安装）、设备已装 → 所选安装包、说明文案；升级/重装/全新对应「开始升级 / 开始重装 / 开始安装」，降级使用红色「仍然降级安装」按钮；取消返回步骤 3。
- 安装全程由 PC 经 USB 完成：校验安装包（SHA-256）→ 检查设备可用空间 → 本地解包 → 写入应用文件（`/mnt/us/legado-kindle/bin · assets · manifest.json · md5sums.txt`）→ 写入启动入口（KPM 部署 / KUAL 扩展 / 直接部署）→ 回读版本与入口 → 回读设备文件计算主要组件 MD5。**无设备端确认，不需要在 Kindle 上点击**。
- 主要组件 MD5 校验对象：`bin/legado-kindle`、`bin/legado-engine`、`bin/run.sh`、`assets/ui-font.ttf`、图标与开屏资源；PC 重开 USB 通道后逐项回读文件计算 MD5，对照包内 `md5sums.txt`（打包脚本生成，旧包退回对包内文件实算）比对，全部一致才进入完成页。不一致时停留在步骤 4，列出差异组件，提供「重新校验 MD5」与「重新写入并重试」。
- 顶部摘要三格：安装包（带版本动作标签）/ 设备（含已装版本）/ 通道。
- 进度条 + 「6 / 7 步 · 正在写入并校验…」。
- 左：7 步日志（✓ 完成 / ! 失败 / ● 当前 / ○ 待办），每行带结果说明与耗时；状态有「正在写入并校验… / 已完成 / 校验失败 / 安装失败」。
- 右：「将写入 /mnt/us」路径卡：`legado-kindle/`（bin、assets、manifest.json）；KPM 部署额外列出 `kmc/kpm/packages/legado-kindle/`，KUAL 扩展列出 `extensions/legado-kindle/`（`config.xml`、`menu.json`、`bin/start.sh`），其余列出 `documents/legado-kindle.sh`；加不触碰系统分区脚注。
- 失败：错误条显示原因 / 差异组件，提供「重新校验 MD5」「重新写入并重试」；写入中断提供「重试安装」「返回上一步」。

**⑤ 完成**
- 居中大勾 + 「安装完成」+ 「legado-kindle 0.3.138 已安装到 Kindle Paperwhite 6」。
- 信息卡：启动方式（KUAL 扩展为「打开 KUAL → 点击「启动 阅读EINK」」，其余为在书库点击《阅读EINK》）/ 安装方式（`KPM 部署` / `KUAL 扩展` / `直接部署`）/ 版本变化（如 `0.3.138 → 0.3.139` 或 全新安装 `0.3.139`）/ MD5 校验（N 个主要组件一致）/ 数据目录（`/mnt/us/legado-kindle`，阅读数据与设置保留）/ 数据保留 / 后续更新（重新运行安装器）。
- 操作：打开日志文件夹（次）、安全弹出并完成（主）。

**状态页 · 旧款 Kindle 手动选择盘符**
- 旧款机型（USB 大容量存储）未自动识别或盘符不对时：第二步展示「旧款 Kindle · USB 大容量存储」卡，下拉列出带 `documents`/`system` 的盘符并标注 `Kindle 特征 / 未识别 Kindle 特征`、是否含 `documents`、固件与容量；点「使用此盘符」重新探测该盘符。
- 盘符根目录不含 `documents` 时拒绝并提示，避免误写系统盘；手动选中后仍走同一套写入、KPM / KUAL 扩展 / 直接部署与回读校验流程。

### 9.4 文案原则

- 动词开头，一句话说清结果：「已通过 USB 写入并按所选方式部署完成，无需在 Kindle 上点击」。
- 错误必须给原因 + 下一步，不出现「未知错误」；技术细节放「查看详情」。
- 越狱相关措辞克制：不承诺「一键越狱」，如实说明哪些步骤需在设备上完成。

### 9.5 键盘与无障碍

- `Enter` 主按钮、`Esc` 上一步（安装中为取消确认）、`Ctrl+L` 打开日志。
- 焦点环 2px 墨黑外描边；状态不只靠颜色，配图标与文字；最小点击区 32px。

## 10. 里程碑与验收

| 阶段 | 范围 | 验收 |
| --- | --- | --- |
| **P0（MVP，首版）** | 仅 Windows 10/11 x64；仅 USB 通道；MTP + 大容量存储识别（含旧款手动选择盘符）；本地/官方包；规则内置；手动选择越狱方式并分配部署方式（KPM 部署 / KUAL 扩展 / 直接部署）；PC 写入最终布局 + 回读版本与 MD5 校验；安全弹出；日志 | 真机 PW6（MTP）与一台大容量存储机型各走通一次安装；真机升级 0.3.138 → 0.3.139 与三种部署方式均回读校验通过 |
| **P1** | 越狱方式资产下载与三段式引导（先接 Véra / WinterBreak）；规则远端更新；SSH 通道；回滚；英文界面 | 按规则库完成一次越狱文件暂存 + 设备操作引导；SSH 模式零点击安装成功 |
| **P2** | macOS/Linux（仅大容量存储，Linux 可加 libmtp）；卸载入口；自动更新 | 对应平台各走通一次 |

分发：GitHub Release 资产 `legado-kindle-installer_<版本>_x64-setup.exe`（NSIS）与便携 zip；未签名时首启会有 SmartScreen 提示，需在下载页说明。

## 11. 已确认范围（2026-12-22，2026-12-26 增补）

> 已装版本识别与升级提示的设计预览见 `design/pc-installer/07-version-prompt.html`（`07-version-prompt.png`）。
> 安装后主要组件 MD5 校验的设计预览见 `design/pc-installer/08-md5-check.html`（`08-md5-check.png`）。

1. 「KDM 安装包」= KPM `.kpkg`，`KpkgAdapter` 为首个包适配器。
2. 首版只做 **USB 通道**：PC 全程完成检测、写入、回读版本与 MD5 校验及安全弹出，**不需要在 Kindle 上点击**。第三步越狱方式为手动选择，按所选方式分配 KPM 部署 / KUAL 扩展 / 直接部署。SSH 通道归入 P1。
4. 2026-12-26 增补：增加 **KUAL 扩展启动入口**（`/mnt/us/extensions/legado-kindle/`，含 `config.xml`、`menu.json`、`bin/start.sh`、`bin/status.sh`）；LanguageBreak 默认部署从书库 scriptlet 改为 KUAL 扩展，并移除旧 `documents/legado-kindle.sh`。
3. 首版平台：**Windows 10/11 x64**。macOS 不直接暴露 2024 款 Kindle 的 MTP，归入 P2 且仅支持大容量存储机型。
