# 一隅助手 0.1.4 修复说明：MTP 找不到文件与 GitHub 下载加速

日期：2026-12-28  
范围：PC 端「一隅助手」`pc-installer`（0.1.4 基于 0.1.3 合并后的两个修复）  
工作树：`D:/deepseek/legado-kindle-wt/main-014`（分支 `main`）

---

## 一、MTP 首次安装提示「找不到文件」

### 现象

- 用户日志里 `mtp create_file ... parent=<句柄>` 的父句柄**每写一个文件就递增一次**；
- 文件写入看似成功，但安装结束后回读版本与主要组件（`manifest.json`、`bin/legado-kindle` 等）**全部缺失**，卡在版本 / MD5 校验；
- 设备上出现重复目录或无名目录。

### 根因

1. **创建设备目录时没有写 `WPD_OBJECT_ORIGINAL_FILE_NAME`**  
   `ensure_folder()` 只用 `WPD_OBJECT_NAME` 设置新目录名。WPD/MTP 设备落实际目录名依赖 `WPD_OBJECT_ORIGINAL_FILE_NAME`（在 WPD 语义里它是「原始文件名」，与展示名 `OBJECT_NAME` 分开）；只设前者时，部分固件会创建出无名目录或按空名落盘，后续枚举不到。

2. **新建目录的对象 ID 没有缓存，每个文件都重新走一遍目录链**  
   `ensure_folder()` 每次都从存储根开始逐级 `find_child()`，新建后的目录句柄只用于当前文件，不保存。于是下一个文件再调用时仍找不到上一次新建的目录，再建一遍，导致：
   - 目录对象不断重复创建，日志中 `parent` 句柄逐文件递增；
   - 之前写入的文件挂在另一个父句柄下，回读时在预期目录里找不到。

### 修改（`pc-installer/src-tauri/src/mtp.rs`）

- `ensure_folder()` 新建目录时补齐四个属性：
  - `WPD_OBJECT_PARENT_ID`
  - `WPD_OBJECT_NAME`
  - `WPD_OBJECT_ORIGINAL_FILE_NAME`（新增）
  - `WPD_OBJECT_CONTENT_TYPE = WPD_CONTENT_TYPE_FOLDER`
- `MtpSession` 增加目录缓存字段：

  ```rust
  folders: HashMap<String, String>, // 相对路径 -> 目录对象 ID
  ```

  构造时写入根映射 `"" -> storage_id`；`ensure_folder()` 每处理一级目录：
  - 先查 `self.folders`，命中直接复用句柄；
  - 未命中再 `find_child()`，仍不存在才调用 `CreateObjectWithPropertiesOnly()` 新建；
  - 把 `key -> current` 写回缓存，供后续所有文件复用。
- `find_child()` 同时匹配 `WPD_OBJECT_NAME` 与 `WPD_OBJECT_ORIGINAL_FILE_NAME`（兼容设备把展示名设成去掉扩展名的旧行为）；`write_file()` 在创建新文件前仍会删掉同名旧对象，避免残留重复文件。

### 验证

- `cargo test`（`legado-kindle-installer`）：**62 passed，2 ignored，0 failed**；覆盖 MTP 写入分块、WPD 调用、路径映射等既有用例。
- `cargo check` 通过。
- **未做真机验证**：需要此前报错的那台 MTP 设备（或同型号）用 0.1.4 实测首次全新安装并回读 MD5。若仍失败，请附 `logs/install.log` 中 `mtp create_file` 前后几行。

---

## 二、GitHub 加速服务器

### 目标

安装包页允许用户选择 GitHub 下载通道，清单（manifest）与安装包一起走所选前缀；同时修掉部分加速站在 IPv6 不可达网络下卡满超时的问题。

### 后端（`pc-installer/src-tauri/src/package.rs`）

- 新增固定加速站列表（id 与前缀）：

  ```rust
  pub const ACCEL_SERVERS: &[(&str, &str)] = &[
      ("direct", ""),
      ("gh-proxy", "https://gh-proxy.com/"),
      ("ghproxy-imciel", "https://ghproxy.imciel.com/"),
      ("tvv", "https://tvv.tw/"),
  ];
  ```

- `accel_prefix(id)`：空白按 `direct` 处理；未知 id 返回 `None`（上层报「未知的加速服务器」）。
- `is_github_url(url)`：仅识别 `github.com`（http/https）与 `raw.githubusercontent.com`。
- `accelerate_url(url, accel_id)`：
  - 直连前缀为空、非 GitHub 地址、或该地址已带加速前缀（不以 `https://github.com/` 开头）时，**原样返回**，避免二次拼接；
  - 其他 GitHub 地址返回 `{prefix}{url}`；
  - 未知 id 返回错误（测试中明确覆盖 `github-akams`）。
- `fetch_latest_from_repo(repo_url, platform, accel_id)`：
  - manifest 地址先 `accelerate_url(&base_manifest_url, accel_id)`；
  - 解析出的 `artifacts[].url` 再 `accelerate_url(&resolve_url(...), accel_id)`；
  - 下载用 `ureq::AgentBuilder` 保留 30 秒总超时，并新增 **IPv4 优先**的自定义 resolver：

    ```rust
    .resolver(|addr: &str| -> std::io::Result<Vec<std::net::SocketAddr>> {
        let mut addrs: Vec<std::net::SocketAddr> =
            std::net::ToSocketAddrs::to_socket_addrs(addr)?.collect();
        addrs.sort_by_key(|a| u8::from(a.is_ipv6()));
        Ok(addrs)
    })
    ```

    原因：`ghproxy.imciel.com`、`tvv.tw` 同时有 A 与 AAAA 记录，ureq 按地址顺序逐个连接并共用 30 秒总超时；在 IPv6 不通的网络里先卡死在 IPv6 地址上，最终报 `os error 10060`。把 IPv4 排在前面即可优先成功（纯 IPv4 站点不受影响）。

### 命令层（`pc-installer/src-tauri/src/lib.rs`）

- `fetch_latest_package(repo_url, platform, accel)` 新增 `accel` 参数，传给 `fetch_latest_from_repo`；
- 日志增加所选通道：`fetch package repo=... platform=... accel=...`（空值记作 `direct`）。

### 前端（`ui/app.js`、`ui/app.css`、`ui/index.html`）

- 安装包页（选择「官方最新版」或「仓库地址」时，即非本地包）新增「加速服务器」下拉：
  - 选项：直连 GitHub（默认）、gh-proxy.com、ghproxy.imciel.com、tvv.tw；
  - 下方按所选显示说明：「直连 github.com，不走加速」或「通过 <prefix> 转发 GitHub 清单与安装包」；
  - 选择保存到 `localStorage["yiyu.installer.githubAccel"]`，下次打开沿用；读到非法值时回退 `direct`；
  - 调用 `fetch_latest_package` 时传入 `accel: state.accel`。
- 说明文案：加速仅对 GitHub 地址生效；**github.akams.cn** 需要在它的网页输入框里生成加速地址，暂不支持自动拼接，可生成后填入上方仓库地址。
- 新增样式：`.accel-row`、`.accel-label`、`.accel-note`。

### 文档（`pc-installer/README.md`）

- 「使用」第 1 步补充加速服务器选项、持久化、仅对 GitHub 地址生效、IPv4 优先与 akams 手动说明。

### 验证

- 单测 `package::tests::accelerates_github_urls_only` 覆盖：
  - `direct` / 空 id 不改写；
  - 三个前缀分别正确拼接；
  - `raw.githubusercontent.com` 可拼接；
  - 非 GitHub 地址（example.com）不改写；
  - 已带前缀的地址不被再次拼接；
  - 未知服务器 id（`github-akams`）报错。
- `cargo test`：**62 passed，2 ignored，0 failed**；`node --check ui/app.js`、`node --check ui/feedback.js` 通过。
- 联网实测（修复前）：
  - `curl` 三个加速站均能下载 0.4.2 `manifest.json` 与 kpkg（9,099,080 字节，SHA-256 `35eab4db94865ffb001c4d6fa5a15ce85f0bca7952278ba602bb749855482cf9`）；
  - 安装器内 `ureq` 对 `ghproxy.imciel.com`、`tvv.tw` 报 `os error 10060`，`gh-proxy.com` 正常。
- 联网实测（加 IPv4 优先后）：`direct`、`gh-proxy`、`ghproxy-imciel`、`tvv` 四个选项均成功下载 0.4.2 安装包。
- 限制：加速只作用于清单与安装包下载；书源登录、问题反馈等功能不经此代理；未做真机全流程验收。

---

## 三、涉及文件

| 文件 | 改动 |
|---|---|
| `pc-installer/src-tauri/src/mtp.rs` | 目录属性补 `WPD_OBJECT_ORIGINAL_FILE_NAME`；`MtpSession.folders` 目录句柄缓存与复用 |
| `pc-installer/src-tauri/src/package.rs` | `ACCEL_SERVERS`、`accel_prefix`、`is_github_url`、`accelerate_url`；清单与安装包加速；下载 IPv4 优先 resolver；新增单测 |
| `pc-installer/src-tauri/src/lib.rs` | `fetch_latest_package` 增加 `accel` 参数并记录日志 |
| `pc-installer/ui/app.js` | 加速服务器下拉、localStorage 持久化、传递 `accel` 参数、akams 提示 |
| `pc-installer/ui/app.css` | 加速选择行与说明样式 |
| `pc-installer/README.md` | 使用说明补充加速服务器与 MTP 修复后的行为说明 |

## 四、版本状态

- 以上改动已并入 `main-014` 工作树的 0.1.4 安装器源码（`Cargo.toml`、`tauri.conf.json`、`ui/index.html` 等版本号统一为 `0.1.4`）。
- 单测与前端语法检查通过；0.1.4 的 release 可执行文件需重新构建后才会显示新版本号（旧的 0.1.2 可执行文件不包含上述修复）。
