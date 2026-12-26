# 生成记录 · prompts & seeds

工具：`sn-image-base` / `sn_agent_runner.py sn-image-generate`
模型：`sensenova-u1.6-lite` · `--image-size 2k` · `--aspect-ratio 2:3` · 输出 `1664×2496` · `watermark=false`

## 采用 A · 主标志图画 + 字标（`raw/gen-full-3.png`，seed 37）

> Illustrated Chinese bookplate logo for a reading app named 一隅阅读, portrait poster layout on warm cream paper. Upper part: black ink woodcut illustration of a quiet reading nook — an arched window niche with an open book on the windowsill, a hanging pendant lamp, a crescent moon, a tea cup and a small plant, with one cinnabar red bookmark ribbon. Lower part: the Chinese title 一隅阅读 in refined black Songti serif typography, with 一隅 larger and heavier, 阅读 lighter, followed by small spaced English text YIYU READING and the slogan 静守一隅，沉浸阅读. Elegant vintage book cover, lots of breathing room, clean, flat, no extra text, no watermark.

## 采用 B · 极简版画标志（`raw/gen-mark-2.png`，seed 23，用于应用图标）

> Bold minimalist logo mark illustration for a reading app: a small cozy reading corner seen straight on — an open book at the bottom on a sill, a hanging pendant lamp with a simple cone shade above it, an arched window frame surrounding them, a crescent moon and one tiny star inside the arch, and a small cinnabar red bookmark ribbon hanging from the book. Thick confident black ink shapes, linocut woodcut logo style, very few details, strong iconic silhouette, flat warm cream paper background, centered, generous empty margins. No text, no letters, no watermark, no border.

## 探索 C · 线描窗边阅读角（`.mcode-work/yiyu_drafts/gen-nook-1.png`，seed 11，未入定稿）

> Minimalist Chinese ink-line illustration emblem for a reading app logo, vintage bookplate / woodcut style. Subject: a quiet reading nook by a window — an open book resting on a wooden windowsill, a small pendant lamp hanging from the top casting a soft cone of light onto the book, a cup of tea and a small potted plant beside the book, an arched window frame behind showing a crescent moon and two tiny stars over distant hills. Style: elegant bold black ink brush lines and sparse woodcut hatching on warm cream paper background, flat graphic illustration, strong silhouette, generous negative space, restrained palette of ink black, warm paper beige and ONE single cinnabar red accent (the bookmark ribbon on the open book). Composition: centered, balanced, clean, iconic, suitable as a brand emblem, lots of empty paper margin around the drawing. Strictly no text, no Chinese characters, no letters, no numbers, no signature, no watermark, no border frame.

## 文字核对（`sn-image-recognize`，sensenova-6.8-flash-lite）

对采用 A 的检查结论：三组文字「一隅阅读」「YIYU READING」「静守一隅，沉浸阅读」全部正确，无错字、缺笔、乱码或多余字符；整体版画气质与「静守一隅」契合。评审建议「完整版本作主标志 / 主视觉，图标单独简化」——与最终拆分一致：A 做主标志，B 做应用图标。
