# 一隅阅读 · 四种插画风格 logo（600×900 竖版）

四版共用同一套 **思源宋体 Noto Serif SC** 字标，只换插画气质与配色，方便选型。

| 代号 | 风格 | 文件 | 气质 |
|---|---|---|---|
| A | 暖橘绘本 · COZY STORYBOOK | `logo-cozy.png` / `logo-cozy-eink.png` | 灯下银渐层伏在摊开的书上，茶杯、绿植、圆窗新月；奶油暖橘，最治愈亲切 |
| B | 奶油线描 · CREAM LINE ART | `logo-lineart.png` / `logo-lineart-eink.png` | 细棕线描的扶手椅阅读角：搭毯、落地灯、窗帘，地毯上蜷睡一只银渐层与茶；留白安静 |
| C | 东方淡彩 · LIGHT GUOFENG | `logo-guofeng.png` / `logo-guofeng-eink.png` | 月洞门、远山暖日、朱红灯笼与梅枝，案上摊开的书；宣纸留白，诗意通透 |
| D | 中古色块 · MID-CENTURY POSTER | `logo-midcentury.png` / `logo-midcentury-eink.png` | 墨绿拱窗、姜黄扶手椅、橘红搭毯与龟背竹，落日配弧线落地灯，脚边蜷睡一只银渐层；复古海报 |

## 文件

| 文件 | 说明 |
|---|---|
| `logo-{cozy,lineart,guofeng,midcentury}.png` | **600×900 主标志**（RGB，彩色定稿） |
| `logo-{...}-eink.png` | 600×900 电子墨水灰阶版（单通道 L，轻微展开对比） |
| `overview.png` / `overview.html` | 四风格对照总览（2800×1993） |
| `raw/s1..s4*.png` | 四张 2048×2048 生成原图（无文字）；其中 s1、s2 已用 sn-image-edit 把橘白猫换成银渐层，s4 已用 sn-image-edit 在地面补画一只睡觉的银渐层 |
| `build_styles.py` | 生成脚本：裁切圆角、字标排版、灰阶化、总览渲染；`python design/yiyu-reading/styles/build_styles.py` |
| `PROMPTS.md` | 四条提示词、种子与生成参数 |

## 字标与版式（四版完全一致）

- 中文字标：**思源宋体 Noto Serif SC**，`一隅` 700 / 96px 字距 4px，`阅读` 330 / 76px 字距 8px，词间 28px，同一基线，整体墨迹居中于 y=665。
- 英文小标 `YIYU READING`：Noto Serif SC 500 / 12px，字距 6.4px，中心 y=721。
- 短发丝线：44px，y=744，用各风格强调色。
- 标语 `静守一隅，沉浸阅读`：Noto Serif SC 400 / 20px，字距 6.5px，中心 y=777。
- 插画区：504×504 容器，起点 (48, 66)，按各图比例居中裁圆角（A 为横幅卡片 504×419；C 为 417×504 融底无边）。
- 每版底色、墨色、次级色、强调色取自插画本身（见 `build_styles.py` 中 `STYLES`）；例如 A 底 `#FEF6EA` / 墨 `#442E25` / 强调 `#C66946`。

## 生成与后期

- 插画均由 `sn-image-base`（sn-image-generate，sensenova-u1.6-lite，2k，1:1，无水印）生成，四版均无文字。
- 文字不在生成图里，全部由 `build_styles.py` 用 Noto Serif SC 字形转曲后以 SVG 排版，再以 2× 截图缩到 600×900，保证字标清晰统一。
- D 版银渐层：由 `sn-image-edit` 在原图地面（扶手椅前方）补画一只蜷睡的银渐层猫，毛色银白带灰、闭眼，保持平涂色块、丝网颗粒与暖光投影；再用 `sn-image-edit` 把猫收小到当前约 40%（约为扶手椅宽度的三分之一、一个小靠垫大小），避免与椅子比例失调；其余构图未动。
- A 版银渐层：由 `sn-image-edit` 把书上趴睡的橘白猫替换为同姿势、同体量的银渐层（银白长毛、耳背尾浅灰晕染、闭眼），保留暖橘灯光与柔和平涂；其余构图未动。
- B 版银渐层：由 `sn-image-edit` 把地毯上的橘白猫替换为同姿势的银渐层（银白毛色、耳背尾浅灰晕染、闭眼），保持细棕线描与浅色平涂；首版体型偏大，二次编辑缩到约 60% 成稿体量，约为椅子宽度的四成；其余构图未动。
- 插画按内容包围盒裁切并加圆角（或按宣纸底自然融边），与字标区拼成整版。

## 使用与状态

- 彩色场景用 `logo-*.png`；电子墨水/灰阶场景用 `logo-*-eink.png`。
- 主标志外部使用建议四周再留 24px 以上；不要裁掉插画主体或文字。
- 尚未落地：APP 内图标/启动页、KPM 打包图标、Web 端、PC 安装器均未替换；未做真机 16 级灰阶实机验收；未做商标检索。
