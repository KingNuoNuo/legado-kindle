# 品牌资产落地 · 一隅阅读

把 `design/yiyu-reading/` 的**现役标志**装进设备与安装器真正在用的图标资产。执行脚本：本目录 `install_brand_assets.py`。

```powershell
python design\landing\install_brand_assets.py           # 安装
python design\landing\install_brand_assets.py --check   # 只核对现网状态
```

## 现役标志

`design/yiyu-reading/styles/logo-midcentury-eink.png` —— **中古色块插画灰阶版**：墨绿拱窗、弧线落地灯、姜黄扶手椅与橘红搭毯、龟背竹，脚边蜷着一只银渐层猫，下方是「一隅阅读」字标与「静守一隅，沉浸阅读」标语。600×900 纯灰阶。

这就是设备启动器当前显示的那一版（`git log` 里 `1c78e45` 提交的资产，md5 `ea89081b…`）。

## 设备端资产（已装）

| 文件 | 尺寸 | 内容 | md5 |
|---|---|---|---|
| `legado-kindle-rs/kpm/legado-kindle/assets/icon.png` | 600×900 | 启动器图标 = `styles/logo-midcentury-eink.png` 原样拷贝 | `ea89081b…` |
| `.../assets/icon.bin` | 200×300 | YDR1 灰度 raw，icon.png 的 1/3 灰度孪生（LANCZOS） | `293b4d88…` |
| `.../assets/icon-book.bin` | 352×220 | YDR1 灰度 raw，App 内「我的」页书页标（176×110 显示） | `097b9abd…` |

- `icon-book.bin` 是仓库原有的摊开书本 + 书签图，**没有设计源，脚本不重生成它**。
- 设备端 `install.sh` 会把 `icon.png / icon.bin / splash.png / splash.bin` 拷到 `/mnt/us/legado-kindle/assets/`；`splash.bin` 由 `legado-kindle-rs/kpm/build_kpm.py` 打包时从 `splash.png` 实时生成，仓库里不存。
- `install.sh` 同时会在书库写 `Name: 一隅阅读` 的启动脚本。

## PC 安装器图标（**尚未品牌化**）

`pc-installer/src-tauri/icons/{icon.png,128x128.png,32x32.png,icon.ico}` 目前仍是旧的「深色圆角方块 + 白色书本」标（md5 `39ba812a…` / `5b7b98bb…` / `776e3c41…` / `449eaa58…`），品牌那一轮没有覆盖到它。

脚本备好了两个候选，等定稿后一条命令即可装上：

```powershell
python design\landing\install_brand_assets.py --pc arch   # 插画方版：中古色块原图正方形裁切，带扶手椅与猫
python design\landing\install_brand_assets.py --pc seal   # 朱印「隅」512×512，小尺寸辨识度更高
```

对比预览见 `pc-candidates/compare.png`。

## YDR1 格式

`b"YDR1"` + u32le(宽) + u32le(高) + 宽×高 灰度字节（行优先），与 `legado-ipc` 的 `GrayImage::encode_raw` 完全一致；`legado-kindle-rs/src/image.rs` 用同一个 `decode_raw` 读。

## 自检预览

脚本每次执行都会反解安装结果到 `preview/`：

- `preview/icon-launcher-eink.png` / `icon-launcher-180.png` —— 启动器图标原图与缩到 180px 的样子
- `preview/icon-launcher-200x300.png` —— 从 icon.bin 反解回来的实际像素
- `preview/icon-book-352x220.png` —— 从 icon-book.bin 反解回来的实际像素
- `preview/pc-32x32-zoom.png` / `pc-icon-zoom.png` —— 安装器图标放大

## 还没做的

- **未在真机（10.0.0.147）验收**：启动器图标显示、App 内书页标位置、16 级灰阶实感都没上机看过。真机同一时刻只允许一个会话推送，需与其它会话错开。
- **KPM 包未重打**：`md5sums.txt` 由 `legado-kindle-rs/kpm/build_kpm.py` 打包时按实际入包文件实时计算，重打即可，不必手改。
- **名称还没统一**：以下位置仍显示 legado-kindle，改名属代码改动，按 AGENTS.md 的归属表要分给对应模块会话：
  - `legado-kindle-rs/kpm/legado-kindle/manifest.json` 的 name / id / author
  - 应用内顶栏与「我的」页文案（`src/ui.rs`、`src/ui/settings.rs`）
  - Web 端标题（`legado-kindle-rs/assets/web/`）
  - PC 安装器窗口标题与关于页（`pc-installer/`）
  - 书库入口名（`book-site/`）
- **商标与域名可用性未检索**。