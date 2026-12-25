# 多会话并行开发操作方案（legado-kindle）
> 适用仓库：D:/deepseek/legado-kindle
> 编写日期：2026-12-24
> 核对依据：MCode 官方文档（region cn，agent.minimaxi.com）+ 本机/远端实际探测

---

## 0. TL;DR

多会话不冲突**不是靠"约定小心点"，而是靠三层物理隔离 + 一份文件所有权表**：

| 层 | 隔离对象 | 机制 |
|---|---|---|
| L1 | 本地工作区 | 一个会话 = 一个 git worktree = 一个分支 |
| L2 | 远端构建目录 | 一个 worktree = 远端 /home/jinyu/wt/<slug>/ 独立目录 + 独立 target/ |
| L3 | 真机 /mnt/us | 部署排队，同一时刻只允许一个会话推真机 |
| L4 | 文件所有权 | 按 crate / 按 ui 模块划分归属，禁止交叉 |
| L5 | 合并 | 主线会话统一 merge --no-ff，并行会话永不直接推 main |

其中 **L2 是本仓库特有、极易被忽略的一层**：ARM 交叉编译不在本机跑，远端 /home/jinyu/legado-* 是纯目录、靠 tar 覆盖同步。两个会话同时 sync210.py 会**互相覆盖远端源码**，拉回来的二进制可能对应别人的代码。这是本仓库并行开发的第一大冲突源。

---


---

## 1. 现状盘点（已实测）

### 1.1 本地（Windows 11 / PowerShell）

- 仓库：`D:/deepseek/legado-kindle`，git repo，仅 `main` 分支，工作区干净
- remote：`http://10.0.0.5:53004/svp/legado-kindle.git`
- cargo 1.100.1，但**只装了** `x86_64-pc-windows-msvc`、`x86_64-unknown-linux-gnu`
- **未装 armv7 target，且无 arm-linux-gnueabihf 交叉链接器** → 本机产不出 Kindle 可执行文件
- **未安装 Go** → `book-site`（Go + SQLite）本机也编不了
- 工具链齐备：node v26.14.0、Python 3.12.10、git 2.56.1

### 1.2 远端构建机 10.0.0.210（user `jinyu`，SSH 22 可达）

- git 2.47.3；`~/.cargo` 342M（含 registry 缓存，**可共享，不要给每个 worktree 单独一份**）
- rustlib 已装：`armv7-unknown-linux-gnueabihf`、`armv7-unknown-linux-musleabihf`
- `/home/jinyu/legado-{kindle-rs,core,parse,ipc,engine}` 是**普通目录，不是 git 仓库**
- 源码靠 `tools/sync210.py` 打 tar 上传并**解压覆盖** `/home/jinyu/`
- 模拟器：`/home/jinyu/eink-emulator`，`ssh -p 2222 root@127.0.0.1`
- 磁盘：94G 总，49G 已用，**42G 可用**（worktree 副本需按此规划）
- 真机为 **10.0.0.147**：SSH **2222**（用户 root，另有 2223）、Legado Web 服务 **1122**（HTTP 200 已验证）。
  仓库内 `tools/kindle_*.py` 一整套已默认指向它（`KINDLE_HOST`/`KINDLE_PORT`/`KINDLE_PASS`）
- 另一台 `10.0.0.238`（用户 jinyu）**当前不可达**，非本次真机目标

### 1.3 crate 依赖拓扑

```
legado-engine ──> legado-core ──> legado-parse
                                        └─> legado-ipc
legado-kindle-rs ───────────────────────> legado-ipc
```

`legado-ipc` 被两个上层 crate 共用 → **公共总线，任何时刻只允许一个会话改它**。

### 1.4 高冲突热点文件（体积越大越容易被多会话同时碰）

| 文件 | 大小 | 风险 |
|---|---|---|
| `legado-kindle-rs/src/ui/render.rs` | 264 KB | 渲染核心，几乎所有 UI 改动都会碰 |
| `legado-kindle-rs/src/ui.rs` | 159 KB | UI 状态机与主分发 |
| `legado-kindle-rs/src/web.rs` | 102 KB | 内置浏览器 |
| `legado-kindle-rs/src/ui/sources.rs` | 108 KB | 书源管理 |
| `legado-kindle-rs/src/ui/online.rs` | 86 KB | 在线源 |
| `legado-kindle-rs/src/ui/interact.rs` | 81 KB | 交互 |

另有 **4 个被 git 跟踪的 Cargo.lock**（`legado-core`、`legado-engine`、`legado-kindle-rs`、`pc-installer/src-tauri`）→ 只要两个会话各自改依赖，合并必冲突。

---

## 2. 冲突面清单（必须逐层隔离）

1. **同一工作目录** → L1 worktree
2. **远端 /home/jinyu/legado-* 被覆盖** → L2 独立远端目录（**最易漏**）
3. **远端 target/ 被并发写坏** → L2 独立 target（随独立目录自动解决）
4. **真机 /mnt/us/legado-kindle/legado-kindle 单文件** → L3 部署排队
5. **同一文件被两个会话改** → L4 文件所有权
6. **直接 push main 造成半成品** → L5 合并纪律

---

## 3. L1：本地会话工作树

### 3.1 建树

```powershell
cd D:/deepseek/legado-kindle
python tools/wt.py new notes-ui            # 建 D:/deepseek/legado-kindle-wt/notes-ui，分支 feat/notes-ui
python tools/wt.py list                    # 查看全部工作树与脏状态
```

或用 MCode 内置能力（v3.1.28~v3.1.29，输入框下方分支选择器支持搜索远端分支并切换/新建工作树）：
**新建会话 → 输入框下方工作区/分支选择器 → 选择已有工作树 + 分支**。

> 限制：当前会话的运行位置**不能改**（本地运行时参考明确说明），换工作树必须新建会话。

### 3.2 目录约定

```
D:/deepseek/legado-kindle-wt/<slug>/      ← 本地工作树（一个会话一个）
D:/deepseek/legado-kindle-wt/<slug>/dist/ ← 该会话专属产物（dist/ 已 gitignore，互不干扰）
```

### 3.3 坑

- `target/`、`dist/`、`book-site/.venv`、`book-site/data` 全在 `.gitignore` 里 → **新工作树是干净检出**，没有构建产物和虚拟环境
- `.mcode-work/`（73 个临时目录）也被忽略 → 新工作树里没有，需要时手动拷或放工作树外的公共目录
- `book-site/.secrets/` 被忽略 → book-site 的密钥需另行放置

---

## 4. L2：远端构建目录隔离（本仓库特有，必须做）

### 4.1 原理

现有 `tools/sync210.py` 硬编码了本地固定路径与远端固定解压位置，结果是：**任何并发会话的 sync 都会覆盖同一个远端目录**，谁后 sync 谁赢，前一个会话编出来的二进制可能已经是别人的代码。

### 4.2 改造后

`tools/wt.py` 按 slug 分目录，互不干扰：

```
远端 /home/jinyu/wt/<slug>/legado-kindle-rs/target/<triple>/release/legado-kindle
本地 D:/deepseek/legado-kindle-wt/<slug>/dist/legado-kindle
```

命令：

```powershell
python tools/wt.py new notes-ui      # 建工作树 + 分支
python tools/wt.py sync notes-ui     # 只打包该 worktree 的 5 个 crate → 远端独立目录
python tools/wt.py build notes-ui    # 远端 cargo build --release --target <triple>
python tools/wt.py pull notes-ui     # 产物拉回该 worktree 的 dist/
python tools/wt.py deploy notes-ui   # 推真机(147:2222): 上传 .new → 核 md5 → mv 覆盖
python tools/wt.py krun              # 真机 setsid 启动
python tools/wt.py kexec "uname -a"  # 真机执行命令
python tools/wt.py test notes-ui     # 远端跑单测 (legado-parse + legado-kindle-rs)
python tools/wt.py rm notes-ui       # 删工作树 + 远端目录 (--keep-remote 可保留远端)
```

### 4.2.1 实测验证记录（2026-12-24）

以临时 slug `selftest-probe` 走完整条链路，全部通过：

| 步骤 | 命令 | 结果 |
|---|---|---|
| 建树 | `wt.py new selftest-probe` | 建出 `D:/deepseek/legado-kindle-wt/selftest-probe`，分支 `feat/selftest-probe`，工作树独立、脏状态 0 |
| 同步 | `wt.py sync selftest-probe` | 远端生成 `/home/jinyu/wt/selftest-probe/`，5 个 crate 齐全，**未触碰共享目录** `/home/jinyu/legado-*` |
| 编译 | `wt.py build selftest-probe` | 远端 `cargo build --release --target armv7-unknown-linux-gnueabihf` 57.10s 完成，产物 4.7M |
| 拉回 | `wt.py pull selftest-probe` | 落到本会话 `dist/legado-kindle`（4,924,144 字节），不污染主工作区 `dist/` |
| 清理 | `wt.py rm selftest-probe` | 工作树与分支均删除，仓库 `git status` 仅剩本次新增的 `docs/` 与 `tools/wt.py` |

> 首次编译即通过是因为远端 `/home/jinyu/.cargo/registry`（342M）被共享复用，新 target 目录只编了自身 57 秒。

---
### 4.2.1.1 已知硬编码共享目录的脚本（已加警告横幅）

以下 4 个脚本写死了 `/home/jinyu/legado-*`，并行期使用会**破坏 L2 隔离**：

| 脚本 | 并行期请改用 |
|---|---|
| `tools/sync210.py` | `wt.py sync <slug>` |
| `tools/test_unit210.sh` | `wt.py test <slug>` |
| `tools/build_main210.sh` | `wt.py build <slug>` |
| `tools/pull210.py` | `wt.py pull <slug>` |

这 4 个脚本**开头都会往 stderr 打一段警告横幅**（`!! [并行期警告]`），
提示硬编码共享目录、并发会互相覆盖，并给出对应的 `wt.py` 替代命令。
横幅是提示性的（不阻断执行），因为偶发单会话场景仍需用到它们。

> 注意：横幅只是提醒，**不会阻止误用**。真正的防护仍是会话约束与 review。
> 若误跑了 `sync210.py`，共享目录会被覆盖成当前 main 的源码（实测确认无内容损失，
> 但别人在共享目录里未同步的改动会丢）。

---

### 4.2.1.2 全量扫描：其余 73 个硬编码脚本为何不加横幅

对 `tools/` 下全部硬编码 `/home/jinyu/legado-*` 的脚本做了引用扫描（git 跟踪的全部文本文件，
排除 `tools/` 自身目录）：

| 指标 | 数量 |
|---|---|
| 硬编码共享目录的脚本 | **81**（`*.sh` / `*.py`，另有 1 个 `.pyc` 编译缓存不计） |
| 被 `tools/` 之外引用 | **仅 4 个**：`sync210`、`test_unit210`、`build_main210`、`pull210`（均在 AGENTS.md / 本文档） |
| 被其他脚本互调 | **0** |
| CI / 调度 / 工作流入口 | **无**（无 `.github/`、无 cron、无 pre-commit 调它们） |

**结论：不给其余 73 个加横幅。** 它们都是**人工一次性使用**的排查/测试脚本
（`check_*`、`run_*_emu`、`test_*_emu`、`*_remote` 等），只通过 SSH 在远端手动执行，
不存在自动化调用它们的路径；批量加横幅只会制造噪音。

> 真正会被“顺手当构建入口”误用的就是前面那 4 个主力脚本 —— 已加横幅。
> 若以后有脚本被 CI 或自动流程调用，再单独给它加。

---

### 4.2.1.3 自动化校验（防新增硬编码脚本绕过扫描）

新增 `tools/check_shared_dir_scripts.py`，把 4.2.1 / 4.2.1.2 的结论固化成可执行检查：

- **口径**（宽）：文件里同时出现 `/home/jinyu` 和 `legado-<目录名>` 即视为硬编码共享目录。
  只查字面量完整路径会漏掉“分段拼接”写法（`sync210.py` 就是 `cd /home/jinyu && ... legado-kindle-rs`）。
  `wt.py` 用的是 `/home/jinyu/wt/<slug>/`（独立目录）已排除。
- **判定**：硬编码脚本必须满足其一才通过 —— 带 `并行期警告` 横幅，或在豁免清单里。
  当前：91 个脚本 = 4 个带横幅 + 87 个豁免；**新增一个不在清单里的硬编码脚本 → 退出码 1**。
- **检查结果**：`OK: 91 个硬编码共享目录的脚本已全部覆盖(带横幅 4, 已豁免 87)`

**三道启用方式**（都指向同一个校验脚本）：

| 触发点 | 行为 |
|---|---|
| `tools/wt.py sync` / `build` / `pull` / `test` | 执行前自动跑一次，发现违规打印提示（不阻断） |
| git `pre-commit`（`.githooks/pre-commit`） | 提交前校验，失败**阻止提交**（退出码 1） |
| 手工 | `python tools/check_shared_dir_scripts.py [--list\|--fix-hint]` |

> `.githooks/` 已入版本库，但**每个克隆需执行一次** `git config core.hooksPath .githooks` 才会生效。
> 本仓库已设置好。漏了这一步，钩子不会触发（校验就只剩 `wt.py` 那一道）。

**新增硬编码脚本时的处理（二选一）**：

```
1) 改用 wt.py 全链路（推荐）：删掉 /home/jinyu/legado-* 硬编码，走
   python tools/wt.py sync/build/test/pull <slug>
2) 确实要保留：在文件开头加警告横幅（参考 tools/sync210.py），
   并把文件名加入 check_shared_dir_scripts.py 的 ALLOWLIST_WITH_BANNER
```

---

### 4.2.1.4 实测：新克隆未设 hooksPath 会怎样（2026-12-24）

在 **真实新克隆** 的仓库里做的实验（`git clone <本地仓库>`，约 1564 个文件）：

| 步骤 | 结果 |
|---|---|
| 克隆后的 `core.hooksPath` | **为空**（该配置不随克隆传递） |
| 克隆后的 `.git/hooks/` | 无可用 pre-commit（只有 `.sample`） |
| 未设 hooksPath 时提交违规脚本 | **提交成功**（`rc=0`，HEAD 前进），**没有任何提示** |
| 手工跑 `check_shared_dir_scripts.py` | `FAIL ... rc=1`，能查出该违规脚本 |
| 设 `core.hooksPath .githooks` 后再提交 | `FAIL ... 提交被阻止`，`rc=1`，HEAD 不变 |

**结论：不设 `hooksPath` 时，pre-commit 是静默失效的** —— 不报错、不提示，违规脚本直接进提交。
这正是最容易造成“以为有防线”的盲区。

**补上的提示**：`wt.py` 的 `_guard_hardcoded_scripts()` 现在会检查 `core.hooksPath`：
未设置时打印

```
提示: 本仓库尚未启用 git hooks (pre-commit 校验不会触发).
      请执行一次: git config core.hooksPath .githooks
```

这样新克隆第一次跑 `wt.py` 就能知道要补这一步。

> 注意：`.githooks/` 本身**在版本库里**（`git ls-files .githooks` 可见），
> 缺的只是 `core.hooksPath` 这个本地配置。
> Windows 上以点开头的目录是隐藏属性，`Get-ChildItem` 需加 `-Force` 才能列出。

---

### 4.2.2 并发编译实测（2026-12-24）

两个 worktree（`conc-a` / `conc-b`，同一 commit）**同时**执行 `wt.py build`，验证共享
远端 `/home/jinyu/.cargo` registry 是否会冲突：

| 项目 | 结果 |
|---|---|
| 并发耗时 | 两个同时编译共 **101.5 秒**（串行单个约 57~61 秒） |
| 产物 | 两边都产出 4.7M 的 ARM ELF，大小均为 4,924,144 字节，`readelf` 均能正常解析 |
| 报错 | **无**。cargo 对 registry 有文件锁，并发时自动排队，不需要额外隔离 |

**一个容易误判的点**：两个并发产物的 md5 不同（`34cc3beb...` vs `fe7e254a...`）。
这不是并发冲突，而是**构建路径被编进了二进制**：

```
strings .../conc-a/.../legado-kindle | grep conc-a
/home/jinyu/wt/conc-a/legado-ipc/src/html.rs
/home/jinyu/wt/conc-a/legado-ipc/src/image.rs
```

`include_bytes!` 等会把 `conc-a` / `conc-b` 的绝对路径嵌进产物，所以**不同目录编出的
md5 天然不同**，与并发无关。验证方式：清掉 `target/` 做全量串行重编，每个目录的 md5
仍是原来那个（各目录自身是确定性的）。

> 由此推论：**跨 worktree 不能用 md5 判断“是不是同一份代码”**，要比 commit。
> 同一目录重复编译 md5 稳定，可以用于“部署后是否生效”的校验。

---

### 4.3 关键参数

- **交叉目标三元组**：**实测以 `armv7-unknown-linux-gnueabihf` 为准**，`wt.py` 默认即此。
  原因：远端 `~/.cargo/config.toml` 只给 gnueabihf 配了交叉链接器
  `[target.armv7-unknown-linux-gnueabihf] linker = "arm-linux-gnueabihf-gcc"`；
  `musleabihf` 没有对应 linker，直接 build 会退化成用本机 x86 `cc` 链接 ARM 目标，报
  `relocations in generic ELF (EM: 40)` / `file in wrong format`。
  `wt.py` 的 `CROSS_LINKERS` 映射会为所有目标显式导出 `CARGO_TARGET_<TRIPLE>_LINKER`，
  所以显式传 `--target armv7-unknown-linux-musleabihf` 也能编过。
  注意 `tools/pull210.py` 拉的是 musl 路径，而 `tools/build_main210.sh` 编的是 gnueabihf ——
  **这两个存量脚本目标不一致**，走 `wt.py` 全链路可绕开（见第 11 节待办）。
- **CARGO_HOME 共享**：所有 worktree 继续用 `/home/jinyu/.cargo`（342M registry），不要每份一份，否则多占 1G+ 且首次编译变慢。cargo 对 registry 有文件锁，并发时自动排队等待，安全。
- **target 目录独立**：随远端目录隔离自动达成，不要共享 target。

---

## 5. L3：真机 / 模拟器部署排队

真机 `/mnt/us/legado-kindle/legado-kindle` 是**单个文件**，同目录的 `library.json` / `config.json` / `sources.json` 也是单套。**两个会话同时部署 = 后写的覆盖前一个，且书架数据互相污染**。

规则：

1. 同一时刻**只有一个**会话允许推真机。模拟器（`ssh -p 2222 root@127.0.0.1`）可并发，但建议同样串行，模拟器也有单套 `/mnt/us`。
2. 部署用 `wt.py pull` 拿到**本会话自己的**产物再推，不要用 `pull210.py`（它拉的是远端共享目录 target/，那是最后一次 build 的结果，不一定是你的）。
3. 推真机标准流程（SFTP 上传 .new → 核 md5 → mv 覆盖 → setsid run.sh）保持不变。
4. 测完把 `preventScreenSaver` 改回 0。
5. 真机验证完成后**不需要**装回原发布 APK。

> 真机 10.0.0.147 已验证在线（SSH 2222 / Web 1122 均可连），可直接用于部署与验收。
> 部署统一走 `wt.py deploy <slug>`：上传 `.new` 到 **`bin/`** → 校验 md5 → 备份旧版为 `.bak` →
> `mv` 覆盖 → 再校验 md5，任一步不一致即中止。`krun` 负责 `setsid` 启动（脱离 SSH 会话，避免被 appmgrd 卸载）。
>
> **踩过的两个路径坑（极易误判成“部署生效了”）**：
> 1. `run.sh` 实际在 `<数据目录>/bin/run.sh`，不在数据根目录；启动器是 `APP_DIR=bin`，
>    所以二进制必须部署到 **`<数据目录>/bin/legado-kindle`**。写到数据根目录不会生效。
> 2. `run.sh` 启动时会把 `bin/legado-kindle` 复制到 `/tmp/legado-kindle-run` 再运行
>    （避免 vfat noexec / 升级时文件被占用）。**验证部署是否生效，要对比
>    `/tmp/legado-kindle-run` 的 md5 与本地产物是否一致**，只比对 `bin/` 下的文件不够。
>
> 实现注意：`tools/kindle_exec.py` 的输出末尾会附带一行 `[rc=N]`，解析必须用正则抓
> 32 位十六进制 md5，**不能直接取最后一行**（否则拿 `[rc=0]` 当 md5，误报“md5 不一致”）。
>
> 另注：仓库里的 `10.0.0.238` 是另一台机器（用户 jinyu，当前不通），**不要误当成真机**。
> 真机一律用 `tools/kindle_*.py` 这套（默认 `KINDLE_HOST=10.0.0.147`、`KINDLE_PORT=2222`、用户 root）。

---

## 6. L4：文件所有权表（已写进仓库根 AGENTS.md，自动加载）

> 已落地：所有权表与并行期约束已写入仓库根 `AGENTS.md`，新会话进入本工作区会自动加载，
> **无需再手工粘贴第 8 节的开场模板**（第 8 节保留作参考与兜底）。

### 6.1 划分原则

- **按 crate 切**，不按功能切（按功能切必然落到 render.rs / ui.rs）
- 被依赖的底层 crate 归"底层任务"；依赖它的上层 crate 归"上层任务"
- `legado-ipc` 与 4 个 Cargo.lock 归**主线会话**，并行会话只读不改

### 6.2 建议归属表

| 归属 | 路径 | 说明 |
|---|---|---|
| A（底层） | `legado-parse/` | EPUB/MOBI/TXT 解析，独立 crate，冲突面小 |
| B（核心） | `legado-core/` | 模型 / 抓取 / 规则引擎 / service 层（44 文件） |
| C（UI） | `legado-kindle-rs/src/ui/<具体模块>.rs` | **按单个 ui 文件再切**，每个 ui 文件独立成一个会话 |
| D（平台层） | `legado-kindle-rs/src/{fb,draw,input,keyboard,device,power,web,storage,model}.rs` | 平台能力层 |
| E（应用壳） | `legado-kindle-rs/src/{main,ui,worker,ime}.rs`、`legado-kindle-rs/Cargo.toml` | 含 ui.rs 159KB，建议单会话独占 |
| F（服务端） | `book-site/` | Go + SQLite，与 Rust 侧零耦合，**但需自备 Go 工具链** |
| G（安装器） | `pc-installer/` | Tauri 2，独立 target |
| H（反馈） | `feedback-server/` | Rust 独立 crate |
| I（设计） | `design/` | 设计稿，与代码解耦，安全并行 |
| J（脚本） | `tools/` | **注意：大量硬编码远端路径**，改动前确认没影响其他会话的脚本 |
| — | `legado-ipc/`、4 个 `Cargo.lock` | **主线独占**，并行会话禁止修改 |

### 6.3 冲突热点处理

`ui/render.rs`（264KB）几乎必然被多人碰。三种处理，任选其一并在会话开场声明：

- **方案 A（推荐）**：本次迭代禁止改 render.rs，UI 任务只改自己的 ui 模块；渲染相关的改动集中成一个独立会话做。
- **方案 B**：改 render.rs 的会话先做、先合，其余会话在合入后 rebase。
- **方案 C**：把 render.rs 拆成多个子模块（一次性重构，代价大，不建议在并行期做）。

---

## 7. L5：合并纪律

1. 并行会话**只推自己的分支**（`feat/<slug>`），永不直接推 `main`
2. 每个会话完成 → 提交信息格式：`feat(<模块>): <一句话>`，正文写清改了哪些文件、为什么
3. 合并由**主线会话**统一执行：

```powershell
cd D:/deepseek/legado-kindle
git fetch origin
git checkout main
git pull --ff-only
git merge --no-ff feat/notes-ui
```

4. 合并前必看两处：
   - MCode **独立审查会话**跑内置 Code Review（可切 Diff 范围：全部未提交 / Agent 上一轮改动）
   - `git diff main...feat/<slug> --stat` 确认文件清单落在所有权范围内
5. 真实验收（远端）：

```bash
python tools/wt.py test <slug>
```

   （用 `wt.py test <slug>`：路径按 slug 走，**不会误跑共享目录** `/home/jinyu/legado-*`；
现有 `tools/test_unit210.sh` 写死了 `/home/jinyu/legado-*`，并行期间别再直接用）
6. 冲突处理顺序：先 rebase 到最新 main → 重跑构建与验收 → 再合

---

## 8. 每个并行会话的开场约束（备用：已由根 AGENTS.md 自动加载）

```
【工作区】D:/deepseek/legado-kindle-wt/<slug>，分支 feat/<slug>。不要改动该目录外的任何文件。
【我的文件所有权】只允许修改：<逐条列出路径>。其余文件一律只读。
【禁止修改】legado-ipc/、任何 Cargo.lock、tools/ 下与他人脚本相关的文件（如确需改，先说明原因等我确认）。
【远端构建】远端同步到 /home/jinyu/wt/<slug>/，不要用 tools/sync210.py（它会覆盖公共目录）。
【验证】cargo build --release --target armv7-unknown-linux-gnueabihf（默认目标，见 4.3）；
        cargo test --release（legado-parse 与 legado-kindle-rs）。
【真机】未经我明确同意不要部署到真机或模拟器。
【交付】完成后提交到 feat/<slug>，列出改动文件清单与验收结果；不要合并到 main。
```

---

## 9. MCode 侧的会话编排

| 用途 | MCode 能力 | 说明 |
|---|---|---|
| 隔离主开发 | 输入框分支选择器 → 新建/切换工作树 | v3.1.1 起可选择已有 git 工作树作为项目 |
| 并行探索两种实现 | `/复制为新会话` | 带上下文分出支线，原会话不受影响 |
| 不打断主线的追问 | `/side`（`/btw`） | 只讨论不落盘 |
| 独立审查 | 内置 Code Review + 单独开一个会话 | 官方明确支持"让独立会话专门负责审查" |
| 回退误改 | 消息上的「回退」 | 冲突文件会**跳过不被覆盖**，还原/删除/跳过逐文件可选 |
| 多 Agent 并行 | Agent Team / Bunny（最多 20 项并发） | 任务默认在**独立 MCode 会话**中执行；合并代码会停下来等人工拍板 |

版本：当前桌面端 **3.1.24**，官方最新 **3.1.29**（2026-12-22）。3.1.28~3.1.29 带来"搜索未拉取远端分支并切换/新建工作树"和 Merge Request 审查，**建议升级**（升级动作需你本人在应用内执行）。

---

## 9.1 推送凭据坑（2026-12-24 实测踩到并已修复）

首次 `git push origin main` 失败，报服务端 `Credentials are incorrect or have expired`。

**根因不在账号密码本身，而在全局 git 配置**：

```
credential.http://10.0.0.5:53004.provider = generic
```

这条把 GCM 强制固定在"用户名 + 口令"路径上，**绕开了已存的 Forgejo refresh token**
（Windows 凭据管理器里有 `git:http://refresh_token.10.0.0.5:53004` 条目），
于是推的是那条已过期的旧口令，被服务端拒绝。

注意 `git fetch` / `git ls-remote` 当时是**成功**的——读权限不需要写令牌，
所以"拉取正常"并不能说明凭据健康，不能据此排除认证问题。

**修复**：删掉该 provider 覆盖，让 GCM 自动探测到 Forgejo 并使用 refresh token：

```powershell
git config --global --unset-all credential.http://10.0.0.5:53004.provider
```

修复后 `git push origin main` 直接成功（`a35ba14..7131a14`），普通 `git push` 恢复正常。

> 排查顺序：先 `git fetch` 确认读没问题 → 用 `cmdkey /list` 查凭据条目 →
> `git config --global --get-regexp "^credential\."` 看有没有 provider 覆盖。
> 注意 GCM 的 `diagnose` 子命令输出含 `erase` 字样会被本地权限门拦截，换用只读命令。

---
## 10. 冲突应急预案

| 症状 | 成因 | 处理 |
|---|---|---|
| 拉回来的二进制行为和代码对不上 | 远端共享目录被覆盖 | 停用 sync210.py，改用 wt.py sync/build/pull 全链路 |
| 真机界面错乱 / 书架数据丢失 | 多会话并发部署 | 清空 /mnt/us/legado-kindle/ 下 library.json/config.json/sources.json 后重跑（真机 10.0.0.147:2222） |
| merge 冲突集中在 Cargo.lock | 双方都改了依赖 | 统一由主线重跑 cargo update 生成，其余会话 rebase |
| 合并后编译不过 | 跨所有权的改动 | git diff main...feat/<slug> --stat 定位越界文件 |
| 会话改了工作区外的文件 | 未设工作区 | 新建会话并显式选工作树；已产生的越界改动手工还原 |

---

## 11. 待办（本方案未覆盖，需要时另行处理）

1. `tools/build_main210.sh`（gnueabihf）与 `tools/pull210.py`（musleabihf）目标不一致 —— **根因已定位**：
   远端 cargo config 只给 gnueabihf 配了 `arm-linux-gnueabihf-gcc` 链接器，musleabihf 无对应 linker。
   并行开发期间直接走 `wt.py` 全链路即可绕开；长期需统一存量脚本的目标与链接器。
2. `tools/test_unit210.sh` 写死远端路径 —— 需参数化到 <slug>
> 远端磁盘提醒：每个 worktree 的远端副本含 `target/`，实测单个 143~352M。`rm` 现在会一并清远端；
> 若曾手工在远端建目录，记得核对 `/home/jinyu/wt` 是否还有残留（本次清掉三个测试 slug 释放 749M）。

3. 本机无 Go、无 armv7 target —— 若要把 book-site / ARM 编译下放到本机，需装 Go + `rustup target add armv7-unknown-linux-gnueabihf`（与远端一致）+ 交叉链接器
4. ~~真机 10.0.0.238 SSH 不通~~ —— **已澄清：真机是 10.0.0.147**（SSH 2222 / Web 1122，在线可连）。
   238 是另一台机器，当前不通，与本仓库真机验证无关
5. `ui/render.rs` 拆分 —— 长期看是消除 UI 并行冲突的根本手段，但不应在并行期做

---

## 附：官方依据

- [工作区与项目上下文](https://agent.minimaxi.com/docs/code/workflows/workspace.md) —— 工作树选择与新建
- [代码审查](https://agent.minimaxi.com/docs/code/workflows/code-review.md) —— 独立审查会话与 Diff 范围
- [对话、任务与历史管理](https://agent.minimaxi.com/docs/code/workflows/tasks.md) —— 分叉、回退、侧边对话
- [使用技巧](https://agent.minimaxi.com/docs/code/get-started/tips.md) —— 复制为新会话、回退跳过冲突文件
- [Agent Team](https://agent.minimaxi.com/docs/code/agents/team.md)
- [Bunny 概览](https://agent.minimaxi.com/docs/bunny/overview.md) —— 最多 20 项并发、任务在独立会话执行
- [更新日志](https://agent.minimaxi.com/docs/changelog.md) —— v3.1.1 / v3.1.15~16 / v3.1.20~21 / v3.1.28~29 的工作树相关能力
