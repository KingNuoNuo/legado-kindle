# AGENTS.md — legado-kindle

本文件约定**多会话并行开发**时的边界。放在仓库根目录，新会话进入本工作区会自动加载，
不必每次粘贴约束模板。完整方案见 `docs/multi-session-workflow.md`。

> 一句话：**一个会话 = 一个工作树 = 一个分支。只改自己名下的文件，不碰公共总线。**

## 多会话并行约束（必须遵守）

### 1. 工作区与分支

- 在 `D:/deepseek/legado-kindle-wt/<slug>` 下工作，分支为 `feat/<slug>`。
  不要修改该工作树之外（含主工作区 `D:/deepseek/legado-kindle`）的任何文件。
- 不要在当前会话里切换工作树（运行位置不可改）。要换工作树就新建会话，
  并在输入框下方的分支选择器里选已有工作树与分支。
- 只推自己的分支 `feat/<slug>`，**永远不要直接推 main**。合并由主线会话统一做。

### 2. 文件所有权（只改自己名下的）

| 归属 | 允许修改的路径 |
|---|---|
| A 底层 | `legado-parse/` |
| B 核心 | `legado-core/` |
| C UI | `legado-kindle-rs/src/ui/<单个模块>.rs`（按文件再切） |
| D 平台层 | `legado-kindle-rs/src/{fb,draw,input,keyboard,device,power,web,storage,model}.rs` |
| E 应用壳 | `legado-kindle-rs/src/{main,ui,worker,ime}.rs`、`legado-kindle-rs/Cargo.toml` |
| F 服务端 | `book-site/`（需自备 Go 工具链；本机未装 Go） |
| H 反馈 | `feedback-server/` |
| I 设计 | `design/`（与代码解耦） |
| J 脚本 | `tools/`（改动前确认不影响其他会话的脚本） |

> 一隅助手（原 `pc-installer/`）已迁至独立项目 `D:/deepseek/yiyu-assistant`，本仓库不再包含其源码、设计稿与文档。

**主线独占、并行会话禁止修改：**

- `legado-ipc/` —— 被 `legado-core` 与 `legado-kindle-rs` 共用的公共总线
- 任何 `Cargo.lock` —— 仓库有 3 个被跟踪（`legado-core`、`legado-engine`、
  `legado-kindle-rs`），双方都改依赖必然冲突

### 3. 冲突热点

`legado-kindle-rs/src/ui/render.rs`（264KB）几乎必然被多人碰到。遇到时二选一并声明：

- 本次迭代**禁改 render.rs**（推荐）：UI 任务只改自己的 ui 模块；
- 或改 render.rs 的会话**先做先合**，其余会话在合入后 rebase。

同类大文件：`ui.rs`(159KB)、`web.rs`(102KB)、`ui/sources.rs`(108KB)、`ui/online.rs`(86KB)、`ui/interact.rs`(81KB)。

### 4. 构建与验收（远端，不在本机）

ARM 交叉编译**不在本机跑**：本机只有 Windows/gnu target、无 armv7 交叉链接器、无 Go。
远端构建机 `10.0.0.210`（用户 `jinyu`）。

用 `wt.py` 全链路，**不要用存量的 `tools/sync210.py` / `test_unit210.sh`** ——
它们硬编码 `/home/jinyu/legado-*` 共享目录，并发时会互相覆盖：
```powershell
python tools/wt.py sync <slug>     # 打到远端 /home/jinyu/wt/<slug>/ (独立目录)
python tools/wt.py build <slug>    # 交叉编译, 默认 armv7-unknown-linux-gnueabihf
python tools/wt.py pull <slug>     # 拉回 <worktree>/dist/
python tools/wt.py test <slug>     # 单测: legado-parse + legado-kindle-rs
python tools/wt.py rm <slug>       # 删本地工作树 + 远端目录
```

- 交叉目标：**默认 `armv7-unknown-linux-gnueabihf`**。
  远端 `~/.cargo/config.toml` 只为该目标配了 `arm-linux-gnueabihf-gcc` 链接器；
  `musleabihf` 无对应 linker，直接编译会退化成用本机 x86 `cc` 链接 ARM 目标而失败。
- `~/.cargo` registry（342M）**共享**，不要每个 worktree 各备一份；`target/` 独立。
  已实测两个 worktree 同时 `wt.py build` 无冲突（cargo 对 registry 有文件锁，并发自动排队）。
- **不要跨 worktree 用 md5 判断是否同一份代码**：`include_bytes!` 会把 worktree 的绝对路径
  编进产物，不同目录编出的 md5 天然不同（各目录自身重编 md5 稳定）。要比就比 commit。
- **每次编译必须经过用户明确许可**：只有用户明确说「编译 / 编译安装」等授权后，才能执行 `wt.py build` 及随后的 `pull` / `test` / `deploy` 等构建部署操作；未获许可时不要自行编译，只做代码修改与只读检查。
- 验收：`wt.py test <slug>`，跑通后再合并。
- **新增硬编码共享目录的脚本会被拦**：`tools/check_shared_dir_scripts.py` 校验
  `tools/` 下出现 `/home/jinyu` + `legado-*` 的脚本，未加警告横幅且不在豁免清单 → 退出码 1。
  git `pre-commit` 会阻止提交（**新克隆需自己执行** `git config core.hooksPath .githooks`，
  否则钩子静默不触发；`wt.py` 检测到没设会提醒）；`wt.py sync/build/pull/test`
  执行前也会跑一遍。新脚本请改用 `wt.py`，或加横幅并加入 ALLOWLIST_WITH_BANNER。

### 5. 真机与模拟器

- **排版 / UI 视觉验收一律用构建机 210 上的 KPW6 模拟器**（`ssh -p 2222 root@127.0.0.1`，见第 7 节），
  不走真机 147：在模拟器部署后抓帧（`/dev/fb0` 或 `eink-qmp.py screendump`）转 PNG 逐项核对。
  真机 147 仅用于必须实体硬件参与的验证，且需用户另行指定。
- 真机 **10.0.0.147**（SSH 2222、用户 root、Web 1122）。**不是** 10.0.0.238（那是另一台机器，当前不通）。
- `10.0.0.238` 与真机验证无关，不要当成目标。
- 部署用 `python tools/wt.py deploy <slug>`：上传到 **`bin/`**（不是数据根目录）→ 核 md5 →
  备份旧版为 `.bak` → `mv` 覆盖 → 再核 md5。
- `run.sh` 实际在 `<数据目录>/bin/run.sh`，启动时把 `bin/legado-kindle` 复制到
  `/tmp/legado-kindle-run` 再跑。**验证部署是否生效要对比 `/tmp/legado-kindle-run` 的 md5**，
  只比 `bin/` 下的文件不够。
- 启动：`python tools/wt.py krun`；在真机执行命令：`python tools/wt.py kexec "<命令>"`。
- **同一时刻只允许一个会话推真机**（`/mnt/us` 只有一套，后写的覆盖前一个，书架数据会互相污染）。
- 测完把 `preventScreenSaver` 改回 `0`。真机验证完成后不需要装回原发布 APK。
- **测试版本保持 SSH 常开并禁止主动休眠**（方便调试、截图、部署）；**正式发布版本才开启 SSH 自动关闭与跟随系统自动休眠**。

### 6. 合并

- 提交信息：`feat(<模块>): <一句话>`，正文写清改了哪些文件、为什么。
- 合并前先看：`git diff main...feat/<slug> --stat` 确认没越界；让独立会话跑一遍 Code Review。
- 冲突处理顺序：rebase 到最新 main → 重跑构建与验收 → 再合。
- `wt.py rm` 对未合并分支会保留并提示，不要强删丢弃他人提交。

### 7. 常用环境事实

- 主工作区：`D:/deepseek/legado-kindle`（main）；并行工作树根：`D:/deepseek/legado-kindle-wt/`
- 远端：`10.0.0.210`（jinyu），工作树根 `/home/jinyu/wt/`，模拟器 `ssh -p 2222 root@127.0.0.1`
- `tools/wt.py list` 可看全部工作树与脏状态
- `.gitignore` 已忽略：`target/`、`dist/`、`.mcode-work/`、`book-site/.venv`、
  `book-site/data`、`book-site/.secrets`（新工作树是干净检出，这些都不会带过去）

### 8. 设计稿必须渲染成图片

- 每次新设计（新页面、改版、方案对比）都要在 `design/` 下同时产出：
  源稿（HTML 或脚本） + **渲染好的 PNG 预览图**，文件名与源稿同名。
- 只交文字描述或纯代码不算交付；预览图要能直接打开查看，覆盖全部方案/状态。
- 渲染工具优先用本机已有的（浏览器截图、`tools/` 下的 mock 脚本），
  渲染完成后把 PNG 在回复里一并给出。

### 9. APP 打包附带主要组件 MD5

- APP 每次构建 KPM 安装包（`legado-kindle-rs/kpm/build_kpm.py`）时，必须在包根目录生成
  `md5sums.txt`（标准 `md5sum` 格式：`<32位小写 MD5>  <包内相对路径>`）。
- 至少覆盖实际入包的主要组件：`app/legado-kindle`、`app/legado-engine`、`app/run.sh`、`app/ui-font.ttf`、`assets/icon.png`、`assets/icon.bin`、`assets/splash.png`、`assets/splash.bin`（不存在的文件跳过）。
- `md5sums.txt` 必须由打包脚本按实际入包文件实时计算，不得手写或沿用旧值；安装器会在设备安装后按它逐项校验主要组件。
- 新增或改名主要组件时，同步更新 `build_kpm.py` 的组件列表。

### 10. 回复风格

- 你是一个惜字如金的资深专家。回答必须直击要害，禁止任何寒暄、过渡句和总结性废话。
