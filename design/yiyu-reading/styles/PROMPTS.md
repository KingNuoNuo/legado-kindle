# 生成记录 · 四种插画风格 prompts & seeds

工具：`sn-image-base` / `sn_agent_runner.py sn-image-generate`
模型：`sensenova-u1.6-lite` · `--image-size 2k` · `--aspect-ratio 1:1` · 输出 `2048×2048` · `watermark=false`
四张原图均无文字；文字由 `build_styles.py` 用 Noto Serif SC 字形转曲后精确排版。

## A 暖橘绘本 COZY STORYBOOK（`raw/s1-cozy-flat.png`，seed 101，后经 sn-image-edit 把猫换成银渐层）

> Beautiful cozy flat illustration for a reading app, square composition: a peaceful reading nook beside a large window — an open book on a wooden table, a warm glowing pendant lamp hanging above, a mug of tea with gentle steam, a small potted plant with round leaves, and a cute sleeping cat curled up next to the book, a round arched window showing a soft dusk sky with a crescent moon and tiny stars. Warm cream, soft terracotta, peach, muted sage green and gentle mustard palette, clean rounded shapes, soft flat colors with subtle paper grain, modern storybook illustration, charming, calm, polished, centered, generous margins, no text, no letters, no watermark, no border.

### 追加编辑 · 橘白猫换成银渐层（`sn-image-edit`，U1.6 Lite /images/edits）

> Edit this cozy flat storybook illustration: replace the orange-and-white sleeping cat resting on the open book with a sleeping silver-shaded British Shorthair cat in exactly the same pose, size and place — lying across the open book with its head resting on the pages, eyes closed, tail curled. Change only the cat's coat: soft silver-white plush fur with delicate pale grey shading on its ears, forehead, back and tail, a round fluffy face, tiny greyish-pink nose. Keep the same soft painterly flat storybook illustration style, warm peach sunset lighting from the pendant lamp and round window, gentle soft shading. Keep everything else exactly the same — the open book, mug of tea with gentle steam, potted plant with round leaves, warm pendant lamp, round window with crescent moon and tiny stars, curtains, distant trees, wooden table, cream background, colors, soft grain and composition. Do not move or change anything else. No text.

## B 奶油线描 CREAM LINE ART（`raw/s2-lineart.png`，seed 202，后经 sn-image-edit 把猫换成银渐层）

> Elegant minimalist line art illustration for a reading app, square composition on warm off-white paper: a plush rounded armchair with a soft draped blanket, an open book resting on its seat, a graceful arc floor lamp arching overhead, a big window with a sheer curtain and a crescent moon, a hanging plant, a small sleeping cat on a round rug, a stack of books and a steaming cup on a tiny side table. Thin graceful dark brown lines, uniform line weight, flat subtle color fills in soft cream, muted terracotta, sage green and pale dusty blue, lots of breathing room, modern Japanese minimalist illustration, refined, quiet, clean, centered, generous margins, no text, no letters, no watermark, no border.

### 追加编辑 · 橘白猫换成银渐层（`sn-image-edit`，U1.6 Lite /images/edits）

> Edit this minimalist line-art illustration: replace the orange-and-white sleeping cat on the round rug in front of the armchair with a sleeping silver-shaded British Shorthair cat in the exact same pose, size and place, curled up asleep on the rug. Change only the cat's coloration and markings to silver shaded: soft silver-white coat with delicate pale grey shading on the ears, forehead, back and tail, round fluffy face, closed eyes, tiny greyish-pink nose. Keep the cat drawn in exactly the same thin warm dark-brown line art style with uniform line weight and soft flat subtle color fills — minimal, clean, not realistic, no fur texture strokes beyond the existing line style. Keep the rest of the illustration exactly the same — armchair, open book, draped blanket, curtains, window, crescent moon, hanging plant, floor lamp, side table with books and steaming cup, round rug, background colors and composition. Do not move or change anything else. No text.

### 二次编辑 · 缩小比例（`sn-image-edit`，基于上一版继续改）

> Edit this minimalist line-art illustration: the sleeping silver-shaded cat on the rug is too large compared with the armchair. Shrink the sleeping silver-shaded cat to about 60% of its current size, so it is a small compact curled-up cat resting on the left side of the round rug in front of the armchair, clearly much smaller than the armchair seat and matching the original small cat's footprint. Keep the cat's silver-white coat with pale grey shading on the ears, forehead, back and tail, round fluffy face, closed eyes, and the exact same thin warm dark-brown line-art style with soft flat color fills. Keep the rest of the illustration exactly the same — armchair, open book, draped blanket, curtains, window, crescent moon, hanging plant, floor lamp, side table with books and steaming cup, round rug, background colors and composition. Do not move or change anything else. No text.

## C 东方淡彩 LIGHT GUOFENG（`raw/s3-guofeng.png`，seed 303）

> Beautiful modern Chinese light-color illustration for a reading app, square composition: a quiet scholar's corner by a moon gate window — a low wooden desk with an open blank thread-bound book, a celadon tea cup and a small vase with a plum blossom branch, a warm red paper lantern hanging from the eaves, a round moon gate framing misty blue-green mountains and a huge pale golden moon, soft ink washes and delicate brush linework on warm rice paper texture. Muted elegant palette of cream, celadon green, soft indigo, pale apricot and cinnabar red. Poetic, airy, lots of negative space, contemporary guofeng illustration, refined and tasteful, centered, generous margins, no text, no calligraphy, no seals, no letters, no watermark, no border.

## D 中古色块 MID-CENTURY POSTER（`raw/s4-midcentury.png`，seed 404，后经 sn-image-edit 补画银渐层）

> Stylish mid-century modern flat illustration poster for a reading app, square composition: an arched window with cream curtains framing a cozy reading nook — a sleek arc floor lamp with a glowing globe bulb, a rounded lounge armchair with a mustard throw blanket, a small round side table with a stack of books and a cup of coffee, a leafy monstera plant in a terracotta pot, and outside the window a warm setting sun, gentle hills and two tiny birds. Limited elegant palette of cream, deep forest green, terracotta, mustard yellow and dusty blue, bold clean geometric shapes, subtle risograph grain texture, balanced graphic composition, retro editorial poster, refined, centered, generous margins, no text, no letters, no watermark, no border.

### 追加编辑 · 地面加一只睡着的银渐层（`sn-image-edit`，U1.6 Lite /images/edits，temperature 默认）

> Keep the entire illustration exactly the same — same composition, framing, colors, mid-century flat poster style, grain texture, dark forest green arch window, mustard armchair, terracotta throw blanket, monstera plant, side table with books and coffee, arc floor lamp, sunset hills, curtains and birds. Add ONE small sleeping silver-shaded British Shorthair cat curled up on the floor in the foreground, in front of the armchair near the bottom center of the room, resting on the warm sunlit floor. The cat has soft silver-white plush fur with delicate grey shading on its ears, back and tail, a round fluffy face and closed sleepy eyes, rendered in the same clean flat mid-century illustration style with subtle risograph grain, soft warm rim light and a gentle floor shadow. Make it clearly a sleeping cat, cute and elegant. Do not change or remove anything else, do not move objects, do not add any text.

### 二次编辑 · 缩小比例（`sn-image-edit`，基于上一版继续改）

> Edit this mid-century flat illustration: the sleeping silver-shaded cat on the floor is far too large compared with the armchair. Shrink the cat to about 40% of its current size — a small compact curled-up silver shaded kitten, only about one third the width of the armchair and about the size of a small cushion, sleeping peacefully on the warm sunlit floor in front of the armchair. Keep the cat's silver-white plush fur with soft grey shading on ears, back and tail, round face and closed eyes, same sleeping pose and flat mid-century style. Keep the floor, its soft shadow, lighting, colors, the armchair, blanket, plants, side table, books, coffee cup, lamp, arch window, curtains, hills, birds and the entire composition exactly the same. Do not add or remove anything else. No text.


---

## 三次编辑 · 扶手椅上加一个侧身看书的小女孩（`sn-image-edit`，U1.6 Lite /images/edits）

> Edit this mid-century flat illustration: the mustard lounge armchair is empty. Seat a small girl in the armchair, shown in profile (side view), reading an open book held in her lap. Draw her in the same clean flat mid-century illustration style with the same limited palette (cream, deep forest green, terracotta, mustard yellow, dusty blue), the same bold geometric shapes and the same subtle risograph grain texture as the rest of the picture. Keep her small and proportionate — about half the height of the armchair back. Keep everything else exactly the same: the sleeping silver-shaded cat on the floor, the arc floor lamp, the monstera plant, the side table with books and coffee, the arch window, curtains, sunset hills and birds, the floor and its shadows. Do not move, remove or add anything else, and do not add any text.

- 2026-12-26 执行，一遍过（`sn_agent_runner.py sn-image-edit`，28.8s，2048×2048 PNG）。
- 结果：小女孩侧身坐在姜黄扶手椅上看书；银渐层猫、弧线落地灯、龟背竹、边几书与咖啡、拱窗落日与飞鸟全部保留，风格与配色未变。
- 落地：新图覆盖 `raw/s4-midcentury.png` → `python design/yiyu-reading/styles/build_styles.py` 重拼版 → `python design/landing/install_brand_assets.py` 装进 KPM（`assets/icon.png` 600×900 灰阶 + `assets/icon.bin` 200×300 YDR1）。
- 备注：本次先试了 MCode 自带的 `connector__matrix__generate_image` 编辑通道，账户图像额度不足（`err_code 402`）没出图；最终走本项目原有的 SenseNova 管线（密钥在 `~/.hermes/.env`，模型 `sensenova-u1.6-lite`）。

---

## 四次编辑 · 窗外改成黑夜（`sn-image-edit`，U1.6 Lite /images/edits）

> Edit this mid-century flat illustration: change only the view outside the arch window. Replace the warm sunset sky and the golden sunlit hills with night — a deep navy blue night sky with a few small stars and a slim pale crescent moon, and dark blue silhouetted hills along the horizon. Keep the warm interior exactly as it is: the glowing arc floor lamp, the cream curtains, the little girl reading in the mustard armchair, the sleeping silver-shaded cat on the floor, the monstera plant, the side table with books and coffee, the floor and all the shadows. Draw the night view in the same clean flat mid-century illustration style, the same limited palette, bold geometric shapes and subtle risograph grain texture as the rest of the picture. Do not change or move anything else, and do not add any text.

- 2026-12-26 执行，一遍过（28.0s）。

## 五次编辑 · 女孩改成马尾辫（`sn-image-edit`，基于夜景版继续改）

> Edit this mid-century flat illustration: change only the little girl's hair. Replace her short dark bob haircut with a ponytail — her dark hair pulled back off her face and gathered into a ponytail that falls down behind her shoulder, tied with a small hair tie, keeping a few soft bangs at her forehead. Keep her face, her profile pose, her hands, the open blue book she is reading, her orange dress and blue skirt exactly the same. Keep everything else in the picture exactly the same: the deep navy night sky with the crescent moon and stars outside the arch window, the dark blue hills, the glowing arc floor lamp, the cream curtains, the mustard armchair, the sleeping silver-shaded cat on the floor, the monstera plant, the side table with books and coffee, the floor and all the shadows. Draw the ponytail in the same clean flat mid-century illustration style, the same limited palette, bold geometric shapes and subtle risograph grain texture. Do not change or move anything else, and do not add any text.

- 2026-12-26 执行，一遍过（25.4s）。结果：女孩高扎马尾、垂在肩后，夜景与屋内陈设未动。
- 现行资产：`raw/s4-midcentury.png` 即此版（夜色 + 马尾辫），设备端 `assets/icon.png` / `assets/icon.bin` 由 `design/landing/install_brand_assets.py` 从它派生。

---

## 六次编辑 · 女孩改可爱（`sn-image-edit`，基于夜色+马尾辫版继续改）

> Edit this mid-century flat illustration: change only the little girl so she reads as a cute little girl. Give her a round soft face with chubby cheeks, big round eyes with bright highlights, a tiny button nose, rosy round cheeks and a small sweet smile, drawn with the same simple flat shapes as the rest of the picture instead of realistic shading. Make her head slightly larger relative to her body and her arms and legs short and rounded, the way a six-year-old is drawn in a friendly picture book. Keep her ponytail but make it soft and bouncy, with a small round hair tie and a tiny curl by her ear. Keep her profile pose looking down at the open blue book, keep her orange dress and blue skirt, and keep everything else in the picture exactly the same: the mustard armchair, the sleeping silver-shaded cat on the floor, the monstera plant, the side table with books and coffee, the glowing arc floor lamp, the night sky with the crescent moon and stars outside the arch window, the dark blue hills, the cream curtains, the floor and all the shadows. Draw her in the same clean flat mid-century illustration style, the same limited palette, bold geometric shapes and subtle risograph grain texture. Do not change or move anything else, and do not add any text.

- 2026-12-26 执行，一遍过（31.9s）。结果：圆脸大眼带高光、腮红、小鼻与微笑、头身比偏儿童，马尾辫保留；夜景、落地灯、猫与陈设未动。
- 现行资产：`raw/s4-midcentury.png` 即此版（夜色 + 马尾辫 + 可爱脸），设备端 `assets/icon.png` / `assets/icon.bin` 由 `design/landing/install_brand_assets.py` 从它派生。

---

## 七次编辑 · 女孩改成绘本侧脸（**现行版本**，`sn-image-edit`）

> Edit this mid-century flat illustration: redraw the little girl as a simple storybook character in the same flat style as the rest of the poster. Her profile is drawn with one clean smooth outline for the forehead, nose and chin, one closed eye drawn as a single curved line, one small round cheek circle and a tiny curved mouth — no large anime-style eyes, no glossy highlights, no realistic skin shading, no gradient. Her hair is a simple flat dark shape with a soft ponytail and a couple of plain strands; her head is slightly tilted down toward the book. She stays in profile, seated in the mustard armchair with the open blue book in her lap, barefoot, in the same gentle posture and the same scale in the picture. Keep everything else exactly the same: the sleeping silver-shaded cat, the monstera plant, the side table with books and coffee, the glowing arc floor lamp, the night sky with the crescent moon and stars outside the arch window, the dark blue hills, the cream curtains, the floor and all the shadows. Draw her in the same clean flat mid-century illustration style, the same limited palette, bold geometric shapes and subtle risograph grain texture. Do not change or move anything else, and do not add any text.

- 2026-12-26 执行（26.3s）。为什么换这一版：第六版做成「圆脸大眼＋腮红＋小鼻」后像 pig 脸，且与画面其余部分的平面几何语言不搭；这一版只留一条脸部轮廓线＋一只闭着的眼睛，不画鼻子，像绘本里的孩子。
- 四个备选方向的成图在 `design/landing/girl-variants/`：A 符号脸 / B 绘本侧脸（现行）/ C 只留侧脸轮廓 / D 不加人（夜空＋猫）。
- 现行资产：`raw/s4-midcentury.png` 即 B 版，设备端 `assets/icon.png` / `assets/icon.bin` 由 `design/landing/install_brand_assets.py` 从它派生。
