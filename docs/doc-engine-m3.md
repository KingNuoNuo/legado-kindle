# 文档引擎 M3 实现报告：可重排 EPUB 的 HTML/CSS 布局、分页与文本层

> 范围：M3（可重排 / 复杂版式 EPUB：HTML/CSS 布局、CJK 断行、分页、TextRun 文本层、页内/跨页链接、锚点定位、legado-core 开关与懒渲染规格）。
> 语料/脚本位于 `.mcode-work/doc-corpus/`（不入库）；本文档不修改任何现有 Cargo.lock。

## 1. 改动文件

- `legado-doc/Cargo.toml`：epub feature 使用 `taffy 0.17`（仅 flex/grid 盒布局）；未新增其他依赖。
- `legado-doc/src/api.rs`：`ReflowOptions`、`TextRun.char_start/char_len`、`LinkTarget::Chapter(chapter, Option<anchor>)`；`Document` 提供 `is_reflowable`、`reflow_chapter_count/path/text`、`reflow_page_count`、`reflow_render_page`、`reflow_page_for_offset`、`reflow_anchor_page`、`reflow_page_start_char`；新增不触发光栅化的 `reflow_page_text_runs`、`reflow_page_links`、`reflow_hit_test`（划词/笔记命中）。
- `legado-doc/src/epub/mod.rs`：可重排书构建 spine 页与 NAV/NCX 大纲（大纲页号映射为章节索引）；暴露 `font_dir/embedded_fonts/reflow_chapter_*`；增加 4 页章节布局 LRU 缓存 `reflow_cache`。
- `legado-doc/src/epub/fonts.rs`：按需加载用户字体文件（`ensure_font_file`，幂等，字体名别名），保持设备/内嵌/系统字体回退链。
- `legado-doc/src/css/mod.rs`：扩展可重排 Style（display table*/flex/grid/list-item/flow-root、float/clear、position、页 break/widows/orphans、list-style、writing-mode、columns/column-gap、table-layout、flex 属性/gap、vertical-align、letter-spacing、border-radius、@page margin）；修复 `!important`/内联优先级与行高继承（按父级有效行高比例继承）；修复 `:nth-child()/:not()` 括号解析；字号 px 按 `opts.font_size/16` 缩放；新增 4 个 CSS 单测。
- `legado-doc/src/layout/mod.rs`（核心）：
  - `build_source`：DOM 阅读顺序归一化源文本 + 文本节点字符偏移表；`chapter_text` 与布局共用同一文本源。
  - 内联格式化上下文：文本/空格/换行/图片/内联 SVG/ruby/inline-block/链接；ASCII 单词与 CJK 单字单元；贪心装行 + 禁则（no-start 悬挂、no-end 移行、行首禁则回拉前一字）；超长单词拆字；text-align（left/center/right/justify 按字符分配字距）；首行缩进；行高/基线；`vertical-align`（super/sub/top/middle/bottom/baseline）；`white-space`（normal/pre/pre-wrap/nowrap）。
  - cosmic-text 整形/字体回退 + 逐 glyph 绘制（支持字距、下划线、opacity）；`SwashCache` 字形缓存。
  - 块布局：盒模型/内外边距（简化外边距折叠）/min-max 宽高/边框/圆角/背景色/背景图/opacity；`position: relative/absolute/fixed`（relative 做视觉偏移且不占流）；`transform`（translate/scale/rotate/skew，文本按轴对齐或离屏旋转层渲染，TextRun/Link bbox 同步映射）；`float/clear`（浮动框 + 后续块窄化绕排）；`overflow: hidden` 裁剪组；`display:flex/grid` 用 taffy 计算子项位置尺寸；`columns` 简化多栏；`writing-mode: vertical-rl` 基础；列表（disc/circle/square/decimal/alpha/roman + 缩进）；表格自动布局 + `table-layout: fixed`（按首行单元格宽度）+ colspan + 行级分页；`hr`；`break-inside: avoid`。
  - 分页：按传入视口宽高与页边距分页；`page-break-before/after: always`；`widows/orphans`；块跨页拆行；`@page margin`（阅读器未显式给边距时生效）；章节最多 2000 页硬上限；递归深度 64。
  - 文本层与链接：`TextRun` 合并相邻同样式 token，带 bbox、字号、链接、`char_start/char_len`；`PendingLink` 记录 href/目标章节/anchor，渲染时解析为 `Uri/Page/Anchor/Chapter`；锚点 id/name 记录到页与 y；`hit_test` 将页内坐标映射为源文本字符偏移。
  - 页面缓存：`ReflowChapter` 仅存轻量 DrawOp/TextRun/Link，按需渲染 `GrayImage`；`layout_chapter_cached` LRU 4 章。
- `legado-doc/src/lib.rs`：导出 `ReflowOptions`。
- `legado-doc/examples/render_reflow.rs`（新增）：验收/基准示例（输出 PNG、文本层、链接、耗时）。
- `legado-doc/tests/reflow_epub.rs`（新增 6 个集成测试）：分页/page-break/widows/orphans/字符偏移、CJK 禁则与西文断词、表格/浮动/多栏/ruby/脚注跨章链接/锚点、竖排与内嵌字体、inline-block/relative/transform/overflow/table-layout fixed/background-image/pre/nowrap、畸形 CSS/HTML/深层嵌套安全。
- `legado-core/src/local_book.rs`（接线，仅 `doc-engine` feature）：
  - 可重排 EPUB 开关：环境变量 `LEGADO_DOC_REFLOW_EPUB=1/0` 全局强制；未设置时按书标记 `data_dir/doc_reflow/<path-hash>.on|.off` 与全局 `data_dir/doc_reflow.enable`；新增公共 API `doc_reflow_enabled_for`、`set_doc_reflow_enabled`（按书）、`set_doc_reflow_global`（全局）；默认关闭，旧正则纯文本路径保持 fallback。
  - `try_import_reflow_epub_doc`：开启时用 legado-doc 打开可重排 EPUB，章节正文取引擎归一化源文本（阅读顺序与旧 `html_to_text` 一致，保留现有进度/搜索/笔记字符偏移语义），目录标题/层级取 NAV/NCX，封面渲染首页 600×900。
  - `extract_reflow_epub_pages_doc`：`extract_book_images_opts` 新增 `reflowpage:{chapter}:{page}:{w}:{h}:{font}[:line_height]` 规格，按需渲染灰度页写入 `images/<hash>.bin`（YDR1 raw），复用现有图片缓存/淘汰与 worker 协议，无需改 `legado-ipc`。
  - 公共查询：`doc_reflow_page_count/page_for_offset/anchor_page` 供阅读器进度、笔记、目录跳转接线。
- 语料脚本 `.mcode-work/doc-corpus/scripts/build_corpus.py`：新增 `zh-reflow-vertical.epub`（竖排）；当前语料 17 个文件。

## 2. 依赖版本与许可

新增直接依赖：

| crate | 版本 | 许可 | 用途 |
|---|---|---|---|
| taffy | 0.17.0（features: std, taffy_tree, flexbox, grid, block_layout） | MIT | flex/grid 子项盒布局（M0 选定方案） |

沿用 M2 依赖：cosmic-text 0.19.0（MIT/Apache-2.0）、usvg/resvg 0.51.0（Apache-2.0/MIT）、tiny-skia 0.12.0（BSD-3-Clause）、html5ever 0.27.0 / markup5ever_rcdom 0.3.0（MIT/Apache-2.0）、cssparser 0.31.2（MPL-2.0）、roxmltree 0.21.3（MIT/Apache-2.0）、zip 0.6.6（MIT）、image 0.25.10（MIT/Apache-2.0）、fontdb 0.23/0.24（MIT/Apache-2.0）、percent-encoding/base64（MIT/Apache-2.0）。
未引入第二套文本/布局/SVG/光栅库；无 C/C++ 构建节点；无 AGPL/GPL-only。传递依赖仍存在 M0 记录的 Unicode-3.0/Zlib/Unlicense/0BSD 与 `self_cell`（Apache-2.0 OR GPL-2.0-only，按 Apache 分支使用），需主线白名单确认。

## 3. CSS / 特性支持清单

### 支持（P0/P1 子集）
- 选择器：类型、`*`、`#id`、`.class`、`[attr]`/`[attr=value]`、后代/子/相邻/一般兄弟、`:root/:first-child/:last-child/:nth-child()/:not()`、逗号列表。
- 级联：UA 默认样式、`<style>`、`<link rel=stylesheet>`、`style=`、特异性、顺序、`!important`（author important > inline normal > author normal）、继承（含行高比例继承）。
- `@media`：screen/print/speech 粗判 + min-width/max-width；`@font-face`（字体族别名、内嵌 TTF 加载）；`@page` margin（阅读器未显式设边距时生效；size 忽略）。
- 盒模型：width/height/min/max、margin/padding、border（宽度/颜色/单一边框）、border-radius、background-color、background-image（cover/contain/stretch，重排块单页）、opacity（文字透明度）。
- 文本：font-family（用户字体→内嵌字体→设备/系统字体回退）、font-size（px 随阅读器字号缩放，em/%/rem/pt 支持）、font-weight、font-style、line-height、color、text-align（left/center/right/justify）、text-indent、white-space（normal/pre/pre-wrap/nowrap）、letter-spacing、vertical-align（super/sub/top/middle/bottom/baseline）、text-decoration underline（绘制）。
- 布局：display block/inline/inline-block/none/flow-root/list-item/flex/grid/table/table-row/table-cell；position static/relative/absolute/fixed；float/clear（基础绕排）；flex 行/列与 gap/justify-content/align-items/flex-grow（taffy）；grid 容器（taffy 基础，无显式轨道模板）；columns 简化多栏；writing-mode vertical-rl 基础；列表样式 disc/circle/square/decimal/alpha/roman。
- CSS3：transform（translate/scale/rotate/skew，含离屏旋转文字层；TextRun/Link bbox 同步）、opacity、border-radius、flex 基础、vertical-rl 基础、columns 简化、ruby 注音、overflow: hidden 裁剪、inline-block 原子行内盒、table-layout: fixed。
- 分页：page-break-before/after always、break-inside: avoid、widows/orphans（段落拆页控制）、表格按行分页、图片/块不拆页。
- 表格：自动列宽（按内容测量+按可用宽分配）与 fixed 列宽、colspan、表头/单元格背景边框、单元格内文本折行。
- Ruby：`<ruby>` 基字 + `<rt>` 小字注音（基字进入正文流与文本层，rt 绘制在行盒上方不越界）。

### 不支持 / 近似（明确遗留）
- 完整 CSS Grid 轨道模板/自动放置、`grid-template-*`、`flex-wrap`/`align-self`/`order`、`align-content`。
- `float` 多浮动并排/文字逐行绕排（当前对后续块整体窄化；浮动高度超过页面不拆分）；`clear` 只推 y 到浮动底。
- 表格 `rowspan`、跨页行拆分、`border-collapse` 精确模型、caption、复杂百分比列宽；表格背景图不支持。
- 外边距折叠仅父子/兄弟近似（块首用 max(pending, mt)）；绝对定位元素不参与分页流（按页内容坐标放置）。
- 多页块上的 `overflow: hidden` 裁剪仅对单页块生效（跨页块跳过裁剪避免错误裁剪后续页）。
- 多背景、CSS 变量、`calc()`、伪元素、`z-index` 层叠、阴影、多边框样式不支持；背景图不重复/不定位。
- 行内混排仅按 token 合并同样式片段；`text-align: justify` 对 CJK 用字距分配，西文单词间不额外拉伸；`text-decoration` 仅下划线。
- 竖排为逐字从上到下、从右向左的基础实现，未做竖排标点旋转/英文字母旋转/竖排避头尾。
- 多栏仅对块级子项分配/顺序填充，未做跨栏元素拆分与均衡算法；栏高不足时整体提前换页。
- `ruby` 注音位置固定在上方，未做多注音对齐/竖排注音。
- `@page size`、`@page :first/:left/:right`、`@import`、媒体查询 orientation/device-width 等未支持。
- 图片 `srcset` 按要求忽略；SVG 内 `<text>` 不参与重排文本层（仅内联 SVG 作为图像绘制）；`<img>` 的 alt 未进入文本层。
- 可重排章节正文的旧 `Chapter.text` 路径暂未嵌入图片标记（新布局页内图片已正确渲染；旧纯文本路径仍保留原图片标记逻辑）。

## 4. 文本层、进度/笔记/搜索/目录映射设计

- **源文本**：`build_source` 按 DOM 阅读顺序拼接可见文本（跳过 head/script/style/rt/rp/defs；块元素后补 `\n`；`<br>` 补 `\n`；ruby 只取基字；SVG `<text>` 文本加入源文本），文本节点记录 `(char_start, normalized_text)`。`chapter_text` 与布局共用同一字符串，`TextRun.char_start/char_len` 均以该字符串的 Unicode 字符下标计。
- **旧数据兼容**：新模式下 `Chapter.text` 直接写入该归一化源文本，阅读器现有 `ReadingProgress.char_offset`、`Bookmark.char_offset`、`BookNote.char_offset/len`、`ReaderSearchHit.char_offset`、划词 `SelState.char_offset` 继续使用同一章节字符偏移空间，旧笔记/进度无需迁移。
- **新文本层**：`PageImage.text_runs` 每项含 Unicode 文本、bbox（输出像素）、字号、链接、`char_start/char_len`；`Document::reflow_page_text_runs` / `reflow_page_links` 可不光栅化取文本/链接层；`reflow_hit_test(chapter,page,x,y,opts)` 将页内点映射到源文本字符偏移；`reflow_page_for_offset` 把章节字符偏移映射到页号；`reflow_page_start_char` 提供页首偏移；`reflow_anchor_page` 把锚点映射到页号。
- **页内/跨页链接**：同章 `#anchor` 解析为 `LinkTarget::Page(page_idx)`（锚点缺失时保留 `Anchor`）；跨章 `chapter.xhtml#fn1` 解析为 `LinkTarget::Chapter(chapter_idx, Some("fn1"))`；外链 `Uri`。脚注跳转/返回链接在测试中覆盖。
- **阅读器接线（设计，app 壳未在本轮改）**：
  1. `legado-engine` 现有 `extract_book_images` 已可处理 `reflowpage:` 规格（core 实现），无需新增 IPC op；阅读器在章节加载时按 `(chapter, page, w, h, font_size)` 生成 hash 并存入 `images.idx`，调用现有 `ExtractBookImages` 懒渲染页 PNG，渲染页直接用整页图显示。
  2. 翻页/重排时用 `doc_reflow_page_count/page_for_offset` 计算页数/当前页；进度仍保存 `(chapter, char_offset)`，打开时按 `page_for_offset` 定位页。
  3. 划词/笔记：用 `PageImage.text_runs` 或 `reflow_page_text_runs` 的 bbox 命中（`reflow_hit_test`），字符偏移取 `char_start + 局部字符下标`，写回现有 `BookNote/SelState`；旧笔记按相同 `char_offset/len` 直接命中新文本层。
  4. 目录/脚注：`LinkTarget::Chapter/Page` 跳转到目标章节/页；`reflow_anchor_page` 解析页内锚点。
  5. 搜索：`reflow_chapter_text` 与旧 `Chapter.text` 相同偏移空间，现有搜索命中 `char_offset` 可直接 `page_for_offset` 定位。

## 5. 测试与实测数据

- `cargo test --manifest-path legado-doc/Cargo.toml`（默认 feature）：**9 单元 + 4 固定版式集成 + 6 可重排集成 + 2 骨架 = 21 passed**。
- `cargo check --manifest-path legado-doc/Cargo.toml --target armv7-unknown-linux-gnueabihf`（默认 feature）：**通过**（未链接、未上设备）。
- 语料渲染：`zh-reflow-complex.epub` 2 章（3 页+1 页）；标题/首行缩进/居中/列表/注音/引用/行内代码/链接/浮动绕排/表格/双栏/flex 三格/插图/竖排（独立样本）/内嵌字体均验证；`zh-embedded-font.epub` 内嵌字体与回退正常；`zh-reflow-vertical.epub` 竖排右起、逐字文本层 87 runs。
- 溢出/缺字检查：集成测试逐页断言 TextRun bbox 在页内（容差 2px）、无 U+FFFD、章节非空白字符覆盖率 ≥98%；新增扩展测试覆盖 inline-block 行内盒宽度占位、relative/translate/rotate、overflow 裁剪（右半页 0 暗像素）、table-layout fixed 列宽、background-image、pre 换行、white-space: nowrap 与无光栅化 API 一致性/命中测试。
- Chrome 参考对比：对 `zh-reflow-complex` 章 0 首屏（600×800、0 边距、字号 17）与 `.mcode-work/doc-corpus/golden/zh-reflow-complex-000.png` 计算灰度 MAE=**23.49**；差异主要来自 Chrome 截图为连续滚动首屏而引擎为分页排版（双栏/表格位置因分页移动），该数值仅作粗略参考，不作为像素回归门槛。
- Host Windows x86_64 release 实测（`render_reflow` 示例，含进程启动与字体初始化；峰值 RSS 为 WorkingSet 轮询）：

| 样本 | 视口/字号 | 章节布局 ms | 每页渲染 ms | 页数 | wall ms | 峰值 RSS |
|---|---|---|---|---|---|---|
| zh-reflow-complex | 600×800 / 18 | 515（首次含字体扫描） | 7,2,3 | 3+1 | 1649 | 42.0 MiB |
| zh-reflow-complex | 1072×1448 / 44 | 294 | 16,6,10 | 3+1 | 429 | 22.3 MiB |
| zh-embedded-font | 600×800 / 20 | 279 | 4 | 1 | 339 | 42.7 MiB |
| zh-reflow-vertical | 600×800 / 18 | 251 | 2 | 1 | 308 | 27.6 MiB |

说明：首次章节布局包含系统/内嵌字体扫描初始化（约 250–500ms）；后续同进程章节布局 15–18ms；页渲染 release 2–16ms。以上为主机数据，非 147/210 设备数据；设备基线需授权后按 `docs/doc-engine-baseline.md` §4 采集。

## 6. 遗留问题与未验证项

1. **legado-core 整体编译未验证**：本机 `cargo check legado-core` 仍因既有依赖 `rquickjs-sys` build script 环境（缺 clang）失败；`local_book.rs` 接线（含新增开关 API）需主线在可构建环境跑 `cargo check`/现有单测确认。
2. **阅读器 app 壳未改**：新布局页渲染/文本层 API 与 `reflowpage:` 懒渲染已就绪，但 `legado-kindle-rs` 阅读器仍使用 fontdue 文本分页；完整“新布局页显示 + 新文本层划词/笔记”的 reader 接线见 §4 设计，需主线在 app 侧实现并真机验证。
3. **可重排开关默认关闭**：避免破坏旧 EPUB 导入/图片标记/现有单测；可通过 `LEGADO_DOC_REFLOW_EPUB=1`、`set_doc_reflow_enabled` 或 `set_doc_reflow_global` 启用。开启后旧 `Chapter.text` 不包含图片标记，图片需由新布局页提供（见 §3 缺口）。
4. **CSS 缺口**：grid 轨道、rowspan、多浮动并排/逐行绕排、跨页 overflow 裁剪、背景重复、calc/变量、伪元素、竖排标点/英文字母旋转、多栏均衡/跨栏拆分、@page size 等未实现（见 §3）。
5. **性能/内存**：仅主机实测，未在 armv7/147 真机跑；首次字体扫描 250–500ms 需在设备上评估是否预加载/缓存；布局缓存 4 章 × 页 DisplayList 内存需按真实长篇书籍测量。
6. **文本层细节**：首行缩进用宽度占位 token（不进入文本层），文本 run 的 `char_start` 对应源文本，但行内空格/被跳过元素（rt/rp/script）可能造成 run 间字符不连续；精确选区需以 run 内局部字符下标 + char_start 计算。SVG 内联文本不进入重排文本层。
7. **黄金对比**：可重排分页与 Chrome 连续滚动截图口径不同，MAE 仅参考；固定版式 M2 golden 仍有效。

## 7. 语料与报告路径（M2/M3）

- M2 报告：`docs/doc-engine-m2.md`；M0 基线：`docs/doc-engine-baseline.md`。
- 语料目录：`.mcode-work/doc-corpus/files/`（17 个文件；不入库）
  - 可重排 EPUB：`zh-reflow-complex.epub`、`zh-embedded-font.epub`、`zh-reflow-vertical.epub`
  - 固定版式 EPUB（M2）：`zh-fixed-layout.epub`、`zh-fixed-svg-page.epub`、`zh-fixed-image-wrapper.epub`、`zh-fixed-embedded-font.epub`
  - 中文 PDF（M0）：普通/竖排/加密/注释/AcroForm/扫描/畸形/超大页
- 生成/清单：`.mcode-work/doc-corpus/scripts/build_corpus.py`、`MANIFEST.md`、`manifest.json`
- golden 与脚本：`.mcode-work/doc-corpus/golden/`、`scripts/golden.py`、`scripts/measure_baseline.py`、`scripts/measure_remote.sh`
- 本次输出图：`.mcode-work/reflow-out/`（600×800）、`.mcode-work/reflow-release-out/`（release 含 1072×1448 设备尺寸）、`.mcode-work/reflow-vertical-out/`、`.mcode-work/reflow-font-out/`
