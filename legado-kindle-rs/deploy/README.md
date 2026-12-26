# 阅读EINK 原生版 (legado-kindle) - Kindle 部署说明

单文件 ARMv7 原生程序：直接读写 `/dev/fb0` 并调用墨水屏 ioctl 刷新，evdev 读取触摸，自绘 UI。
**自身不需要 KUAL，也不需要浏览器**；KPM / KUAL 都只是可选启动方式。

## 方式 A：KPM 安装（推荐，支持更新/卸载）

前置：已越狱并安装 [KPM](https://github.com/KindleModding/KPM)。本包仅支持 armhf 平台  
（`kindlehf`，12 代 5.17.x 等新固件）。

1. 把 `kpm-repo/` 整个目录放到任意静态服务器（GitHub Pages、对象存储、局域网 HTTP 均可）。
2. 在 Kindle 上执行：
   ```sh
   kpm add-repo https://<你的地址>/manifest.json
   kpm update
   kpm install legado-kindle
   ```
3. 安装完成后，书库中会出现《阅读EINK》（通过 sh_integration 注册的 scriptlet），点击即可启动；
   也可以在终端执行 `kpm launch legado-kindle`。
4. 更新：替换服务器上的 `kpm-repo` 后 `kpm update`，再按 KPM 提示安装新版本。
   卸载：`kpm uninstall legado-kindle`（只移除程序与书库入口，阅读数据保留在 `/mnt/us/legado-kindle`）。

KPM 包文件：`kpm/legado-kindle_0.1.0_kindlehf.kpkg`。安装钩子只写 `/mnt/us`，不修改系统分区。

## 方式 B：手动复制 / KUAL（不依赖 KPM）

目录结构：

```
/mnt/us/legado-kindle/
  legado-kindle          ARMv7 可执行文件
  run.sh              启动脚本（自动停用/恢复系统界面、识别触摸设备）
  install.sh          首次部署后设置权限
  library.json         书架与阅读进度、书签（自动生成）
  config.json          设置（自动生成）
  sources.json         书源列表（自动生成）
  books/<id>/chapters.json
  books/              可放 TXT/EPUB
/mnt/us/extensions/legado-kindle/   （可选：KUAL 启动项）
  menu.json
  bin/start.sh
  bin/status.sh
```

步骤：

1. 用 USB 或 SCP 把 `legado-kindle`、`run.sh`、`install.sh` 复制到 `/mnt/us/legado-kindle/`。
2. 如已安装 KUAL：把 `extensions/legado-kindle/` 复制到 `/mnt/us/extensions/legado-kindle/`。
3. 登录 Kindle（SSH 或串口）执行：`sh /mnt/us/legado-kindle/install.sh`
4. 把 TXT / EPUB 放到 `/mnt/us/books/`（程序也扫描 `/mnt/us/documents` 与 `/mnt/us/legado-kindle/inbox`）。
5. 启动方式（任选其一）：
   - **KUAL 菜单**：打开 KUAL → 点击「启动 阅读EINK」。
   - **SSH/串口**：`sh /mnt/us/legado-kindle/run.sh`
   退出程序（设置 → 退出程序 → 确定）后脚本会自动恢复系统界面。

## 操作说明

- 书架：点击书籍开始阅读；长按书籍删除（仅移出书架）。
- 阅读：左侧 28% 上一页，右侧 28% 下一页，中间点击出菜单；左右滑动翻页；长按添加/移除书签。
- 菜单：上一章/下一章、目录、书签、字号 ±、行距 ±、夜间模式、返回书架。
- 书库：点击未导入文件单独导入；长按删除文件（带确认）。
- 书源：导入 `/mnt/us/legado-kindle/import/booksources/*.json`；点击条目启用/停用；长按删除。
- 设置：字号、行距、左右边距、局部刷新、夜间模式、退出程序。

## 说明

- 程序默认读系统字体 `/usr/java/lib/fonts/STHeitiMedium.ttf`，找不到时会尝试其他内置字体。
- 如果系统界面占用了触摸设备，`run.sh` 会先停用 framework/x 服务，退出后自动恢复。
- 可通过环境变量覆盖：`LEGADO_BASE`、`LEGADO_DATA`、`LEGADO_INPUT=/dev/input/eventX`。

## 方式 C：Véra 越狱后 USB 直接部署（无需 SSH）

Véra 越狱（hdnext 栈，5.17.1–5.19.2 的 11/12 代等机型）自带 KPM，KUAL 已过时不用装。  
只需用 USB 把文件拷进 Kindle：

1. 把 `legado-kindle`、`run.sh`、`install.sh`、`legado-kindle.sh`、`icon.png` 复制到 `/mnt/us/legado-kindle/`。
2. 把 `legado-kindle.sh` 复制一份到 `/mnt/us/documents/`（书库 scriptlet，显示为《阅读EINK》）。
3. 安全弹出 USB。书库出现《阅读EINK》后点击即可启动；若书库未刷新，可用 kTerm（搜索栏输入 `;kpm install kterm` 安装）执行：
   ```sh
   sh /mnt/us/legado-kindle/run.sh
   ```
4. 若想通过 KPM 安装/更新：把 `kpm-repo/` 放到任意静态服务器，在 Kindle 搜索栏执行：
   `;kpm add-repo https://<你的地址>/manifest.json`
   `;kpm update`
   `;kpm install legado-kindle`

## 应用内自更新（设置 → 关于 → 软件更新）

在 Kindle 上打开一隅阅读，进入 **设置 → 关于**，点「检查更新」即可在线升级：

1. 读取更新清单（默认 `https://raw.githubusercontent.com/KingNuoNuo/legado-eink/main/kpm-repo/manifest.json`，与 PC 安装器默认软件源同源），按机型固件（>= 5.16.3 为 `kindlehf`，其余 `kindlepw2`）挑选最新版本的安装包；清单里的安装包地址指向 GitHub Release 资产（`https://github.com/KingNuoNuo/legado-kindle/releases/download/v<版本>/<包名>`）；
2. 确认后下载 `.kpkg`，后台引擎校验大小与 `sha256`（清单提供时），再解压并核对包内 `md5sums.txt` 与版本号；
3. 只替换 `/mnt/us/legado-kindle` 下的 `bin/`、`assets/`、`manifest.json`、`md5sums.txt`，`data/`、`cache/`、`logs/` 等阅读数据全部保留；写入失败自动按备份回滚旧文件；
4. 安装完成后提示退出软件，重新打开即是新版本（当前运行中的旧版程序从 `/tmp` 启动，不受替换影响）。

更新清单地址可用 `config.json` 的 `update_url` 或环境变量 `LEGADO_UPDATE_URL` 覆盖（可填软件源目录地址或完整 `manifest.json` 地址，适合自建 HTTPS 镜像）。

发版时运行 `python legado-kindle-rs/kpm/build_kpm.py`，生成的 `dist/kpm-repo/manifest.json` 会把安装包地址指向 `https://github.com/KingNuoNuo/legado-kindle/releases/download/v<版本>/<包名>`，并自动附带每个安装包的 `sha256`、`size`，以及取自 `legado-kindle-rs/kpm/legado-kindle/release-notes.txt` 的 `notes`（更新说明会显示在关于面板）；把 `dist/kpm/<包名>` 上传到该 Release，同时把 `dist/kpm-repo/manifest.json` 作为 Release 附件上传（供 `https://github.com/KingNuoNuo/legado-kindle/releases/latest/download/manifest.json` 提供最新清单），再推送 `manifest.json` 即可。
