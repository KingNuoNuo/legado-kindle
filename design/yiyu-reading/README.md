# 一隅阅读 · 品牌标志

> **带图画版**：另有版画插图 + 字标的 600×900 方案，见 [`illustrated/`](illustrated/)（`illustrated/logo.png`、`illustrated/icon.png`）；以及 **四种插画风格**（暖橘绘本 / 奶油线描 / 东方淡彩 / 中古色块），见 [`styles/`](styles/)，总览 [`styles/overview.png`](styles/overview.png)。本页为纯字标版。
>
> **现役打包图标取 D 中古色块**（`styles/logo-midcentury-eink.png`：墨绿拱窗 + 姜黄扶手椅 + 脚边银渐层猫），已装进设备启动器；落地脚本见 [`design/landing/`](../landing/)。

2026-12，APP 定名 **一隅阅读**（YIYU READING）。标志承接 `design/brand/` 方案 C「一隅 · CORNER · 静守一隅，沉浸阅读」，以 **竖版 600×900** 呈现：上行「一隅」、下行「阅读」，右侧一枚朱砂落款印。

## 文件

| 文件 | 说明 |
|---|---|
| `logo.png` / `logo.html` | **600×900 竖版主标志**（600 宽 × 900 高，纸色正片，带轻纸纹） |
| `logo-eink.png` / `logo-eink.html` | 600×900 电子墨水灰阶版（单通道 L 纯灰阶、去纸纹） |
| `logo-dark.png` / `logo-dark.html` | 600×900 夜间反白版 |
| `icon.png` / `icon.html` | 512×512 透明底朱印「隅」应用图标 |
| `logo.svg` / `logo-eink.svg` / `logo-dark.svg` / `icon.svg` | 矢量版，纯路径、无字体依赖 |
| `brand.png` / `brand.html` | 品牌说明页（主标志、变体、解构、色彩、应用图标与规范） |
| `build.py` | 生成器：`python design/yiyu-reading/build.py`（需 fontTools、Pillow、Chrome） |

## 设计

- **版式**：600×900 竖版，像一张书封。
  - 上行「一隅」：思源宋体 Noto Serif SC 700 / 212px，字距 4px，墨迹中心 y=345；墨迹范围约 x 91.7–508.3。
  - 下行「阅读」：Noto Serif SC 330 / 160px，字距 14px；与上行左缘对齐、墨迹顶距上行底 46px。
  - 朱印「隅」：56×56px 圆角方印（r=5.6），内嵌纸色发丝线；印面顶与下行字顶平齐，右缘与上行右缘（x≈508.3）对齐。
- **四隅角标**：距边 24px，臂长 22px，1.2px 墨线、36% 不透明度，像纸页裁切线，也像书房四壁。
- **辅助文字**：顶部小标 YIYU READING（Noto Sans SC 500 / 11.5px / 字距 7.2px，中心 y=118）；短发丝线（56px）位于下行墨迹底 +62px；标语 静守一隅，沉浸阅读（22px / 字距 8.5px，线下方 56px）。
- **朱印**：印泥红 `#A8382A`，全幅唯一彩色，只出现一次，也是可独立使用的 APP 图标。

## 色彩

| 墨 | 次级 | 弱 | 印泥红 | 纸 | 印文 |
|---|---|---|---|---|---|
| `#141311` | `#4F4D47` | `#85817A` | `#A8382A` | `#F6F2E8` | `#F8F4EA` |

灰阶版：墨 `#111111`、次级 `#494949`、弱 `#868686`、印 `#5A5A5A`、印文 `#FAFAFA`、底 `#F4F4F2`。
夜间版：墨底 `#111110`、纸字 `#F3EEE2`、次级 `#B9B3A6`、弱 `#8E8A80`、印 `#B5402F`。

## 使用规范

- 留白：主标志四周至少 40px；图标四周至少 16px。
- 不得拉伸变形、不得改字重或替换字体、不得给字标加描边与阴影。
- 朱砂红不可改为其他色；灰阶场景直接使用 `logo-eink.png`；深色物料使用 `logo-dark.png`，不要直接反相主标志。
- 宽度 < 240px 时优先单用朱印图标，不与全称挤在一起。

## 尚未落地

- KPM `manifest.json` 显示名、应用内文案、书库入口名、Web 端标题、PC 安装器标题/图标仍为 `legado-kindle`，待确认后统一替换。
- 设备启动器图标走的是**插画版**：`legado-kindle-rs/kpm/legado-kindle/assets/icon.png` = `styles/logo-midcentury-eink.png`（600×900 灰阶，墨绿拱窗 + 姜黄扶手椅 + 脚边银渐层猫 + 字标），`icon.bin`（200×300 YDR1）是它的 1/3 灰度孪生；`icon-book.bin`（352×220 YDR1）是「我的」页书页标，保留仓库原有的摊开书本图，没有设计源、不要重生成。PC 安装器四个图标目前仍是旧书本标，尚未品牌化。落地脚本：`design/landing/install_brand_assets.py`。
- 未做真机与 16 级灰阶实际观感验收；未做商标检索。
