# 一隅阅读 · 小红书宣传海报 · 生成记录

海报尺寸：**1242×1660（3:4 竖版）**，PNG 成品：`poster-xiaohongshu.png`

## 1. 主插画（`raw/poster-art-4x3.png`）

- 工具：`sn-image-base` / `sn_agent_runner.py sn-image-generate`
- 模型：`sensenova-u1.6-lite` · `--image-size 2k` · `--aspect-ratio 4:3` · 无水印
- 输出：`2400×1792` 左右（工具自动取整 4:3 附近）
- 说明：延续品牌 D 版「中古色块」的配色与元素（墨绿拱窗、姜黄扶手椅、橘红搭毯、龟背竹、弧线落地灯、落日山丘与两只飞鸟），将 1:1 的 logo 场景改成适合海报横幅的 4:3 阅读角构图。画面无文字、无水印。

### Prompt

```text
Elegant mid-century modern flat illustration for a Kindle e-ink reading app, horizontal 4:3 editorial composition. A serene reading corner framed by a tall deep forest green arched window with cream sheer curtains gently pulled to the sides. Through the window: a warm golden setting sun low over soft rolling hills, a dusty blue sky melting into apricot and cream, and two tiny birds flying in the distance. Inside the room: a sleek black arc floor lamp with a glowing amber globe bulb; a rounded mustard-yellow lounge armchair with a terracotta throw blanket draped over its arm; a small round dark walnut side table with a neat stack of books and a steaming cup of coffee; a lush monstera plant in a terracotta pot standing on the left; and on the warm cream sunlit floor in front of the armchair, a small sleeping silver-shaded British Shorthair cat curled up peacefully with closed eyes. Limited refined palette of cream, deep forest green, terracotta, mustard yellow, dusty blue and silver grey. Bold clean geometric shapes, subtle risograph grain texture, warm afternoon light casting long soft shadows, balanced graphic composition with generous cream margins, refined retro editorial poster, calm and sophisticated, no text, no letters, no numbers, no watermark, no signature, no border, no frame.
```

### Negative Prompt

```text
text, letters, words, typography, Chinese characters, watermark, signature, logo, border, frame, photograph, realistic, 3D render, glossy, cluttered, people, human, extra cats, deformed cat, cropped, blurry
```

## 2. 猫的二次编辑（`raw/poster-art-4x3-cat.png`）

- 工具：`sn_agent_runner.py sn-image-edit`（U1.6 Lite `/images/edits`）
- 目的：首版猫偏大、偏灰虎斑；改为约 60% 体量的银渐层英短，银白被毛带浅灰晕染、圆脸闭眼，更接近品牌 D 版里的猫。
- 其余元素（窗、窗帘、扶手椅、搭毯、边桌、咖啡、落地灯、挂画、落日与飞鸟、构图与颗粒）保持不变。

### Edit Prompt

```text
Edit this mid-century flat illustration: the sleeping cat on the floor is too large and looks like a grey tabby. Replace it with a smaller, more elegant sleeping silver-shaded British Shorthair cat — about 60% of the current cat's size, curled up compactly on the warm sunlit floor slightly left of the armchair, with soft plush silver-white fur, delicate pale grey shading on its ears, forehead, back and tail, a round fluffy face, tiny greyish-pink nose and closed sleepy eyes. Keep the cat rendered in the same clean flat mid-century illustration style with subtle risograph grain, soft warm rim light and a gentle floor shadow. Keep everything else in the illustration exactly the same — the deep forest green arched window with grid panes, cream sheer curtains, tall monstera plant in terracotta pot, mustard-yellow lounge armchair with terracotta throw blanket, small round walnut side table with books and steaming coffee cup, black arc floor lamp with glowing amber globe, framed abstract artwork on the right wall, setting sun over rolling hills with two birds, warm golden light, floor, colors, texture and composition. Do not move or change anything else. No text, no letters, no watermark.
```

## 3. 后期与文字排版

- `build_poster.py`：裁掉生成图外圈奶油色边框 → 居中裁 4:3 → 1600×1200 卡片；
  以内嵌 base64 的 HTML + CSS（思源宋体 Noto Serif SC、思源黑体 Noto Sans SC）排版；
  Chrome 无头 2× 截图后缩到 1242×1660，输出 `poster-xiaohongshu.png`。
- 版式：奶油暖底 + 细微纸纹；顶部「一隅阅读 / YIYU READING」与「KINDLE 原生墨水屏」胶囊；
  主标题「把 Kindle / 变成你的书房」（「书房」用橘红 #C45A38 强调）；
  品牌标语「静守一隅，沉浸阅读」；4:3 主插画卡片；三栏功能点（多格式阅读 / 云端书库 / Wi-Fi 传书）；
  页脚品牌与版本 `v0.3.140`。
- 色板：底 `#F8EDD9`、墨绿 `#1F3A30`、橘红 `#C45A38`、姜黄 `#E0A128`。

## 4. 文件

| 文件 | 说明 |
|---|---|
| `poster-xiaohongshu.png` | **成品海报** 1242×1660 |
| `poster-xiaohongshu.html` | 自包含 HTML 源稿（内嵌插画、纸纹，使用本机思源字体） |
| `build_poster.py` | 生成脚本：裁图 + HTML 排版 + Chrome 截图 |
| `raw/poster-art-4x3.png` | 首版生成主插画（2400×1792 附近） |
| `raw/poster-art-4x3-cat.png` | sn-image-edit 调猫后的主插画（海报采用） |
| `raw/poster-art-card.png` | 裁边后 1600×1200 卡片图 |
| `PROMPTS.md` | 本文件：prompt、参数与后期说明 |
