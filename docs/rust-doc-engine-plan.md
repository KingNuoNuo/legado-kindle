# 轻量 Rust 文档引擎架构规划

> 目标：用纯 Rust、按需裁剪的文档引擎重建 MuPDF 在 EPUB/PDF 阅读链路中的职责，覆盖 EPUB 与 PDF 实际用到的 HTML4/5、CSS2.1、CSS3、SVG 子集。
> 本文只做架构与拆分，不含实现；现状依据当前 main（分支 mupdf）。

## 1. 现状盘点

- **仓库没有 MuPDF 依赖**：全仓仅 `tools/analyze_bins*.py`、`tools/ctx_render.py` 的字符串里有 "mupdf"，无 C 源码/动态库/绑定。
- **PDF**：`legado-core/src/pdf.rs`（约 1050 行）基于 `hayro 0.10`（纯 Rust）把页渲染成灰度 `GrayImage`，再做裁剪/对比度/亮度/去底/锐化/二值化/旋转后处理；`legado-engine::pdf` 提供 IPC 与 `--pdf-bench`；每页登记为整页图片章节。
  - 已知缺口：`open_pdf` 对加密 PDF 直接报「暂不支持口令」；无注释、表单、文本选择/提取层；PDF 页面是最终灰度位图，没有可选文本/链接结构。
- **EPUB**：`legado-parse/src/epub.rs`（约 88 KB）用正则解析 OPF/NCX/NAV 与 XHTML，再用 `legado-ipc::html::html_to_text` 压成纯文本章节；固定版式只抽取整页位图（`<svg><image>` 包装页绕过），纯矢量 SVG 仅抽 `<text>` 兜底；**没有 HTML 树、CSS 级联、盒模型/SVG 光栅化**。
- **App 端**：`legado-kindle-rs` 用 `fontdue` 自行排版纯文本，图片按 `\u{FFFC}…\u{FFFD}` 标记占位；`GrayImage` 是跨进程统一图像格式。
- **结论**：要补的不是 PDF 光栅化的替代品（hayro 已覆盖），而是一整套**从标记/CSS/SVG 到墨水屏灰度页的版面与矢量渲染层**，以及 PDF 的**交互层**（加密、注释、表单、文本选择）。

## 2. 目标与非目标

**目标**

1. 纯 Rust、无 C 依赖、可交叉编译到 armv7-unknown-linux-gnueabihf。
2. 同一套 `css → layout → gfx` 管线同时服务 EPUB（可重排 + 固定版式）与 PDF（内容流解释后产出显示列表）。
3. 输出统一为 8-bit 灰度（可选 1-bit），复用现有 `GrayImage`、页面后处理与预取机制。
4. 「轻量」= 明确的能力矩阵：只实现 EPUB/PDF 实际会出现的子集，未支持项有降级路径且不 panic。

**非目标**

- JavaScript / 浏览器脚本、DOM 事件、动画与过渡、Web 字体加载网络请求、XFA、PDF 3D/多媒体/富媒体、Type1 微调 hinting、完整 CSS Grid/多栏排版（列为 P2，可按样本再开）。
- 不作为通用浏览器内核，不追求 WPT/ACID 级通过率。
- 不复制 MuPDF 源码（MuPDF 为 AGPL/商业双许可）：按 PDF/HTML/CSS/SVG/OpenType 规范做干净室实现，外部 MuPDF/Chromium 只在测试侧当参考渲染器，不进安装包。

## 3. 分层与模块

新增单 crate `legado-doc/`（不拆多个 crate，减少 Cargo.lock 与交叉编译负担），模块按目录切分，保证多会话可并行改互不重叠：

```
legado-doc/src/
  base/     几何、变换矩阵、裁剪区域、颜色、Arena、单位换算（pt/px/em/%）
  data/     位流、过滤器（Flate/LZW/ASCIIHex/ASCII85/RunLength/CCITT 参数）、
            XML/HTML 词法与树构建、实体与编码
  font/     OpenType/TrueType 解析（cmap/metrics/glyf/CFF）、字形轮廓→路径、
            CID/CJK 映射、字体回退链、字形缓存（栅格化可先用现有 fontdue 只做位图）
  css/      CSS2.1 + CSS3 子集：词法/语法、选择器与优先级、级联/继承、
            computed style、@media(screen/print, width/height)、@font-face、@page
  markup/   HTML4/5 宽松树构建、UA 样式表、DOM 遍历、<ruby>/表格/列表语义
  layout/   盒树 → 片段：block/inline/table/list/float/定位/flex 子集、
            行内断行（CJK 禁则 + UAX#14 简化）、换页（page-break/widows/orphans）、
            替换元素（img/SVG）、目标视口分页
  svg/      SVG 1.1 + SVG2 基础：shape/path/transform/group/use/symbol/
            gradient/pattern/clipPath/mask/image/text(基础)/CSS style/属性
  gfx/      DisplayList（save/restore/transform/clip/fill/stroke/image/text/glyph-run），
            扫描线抗锯齿光栅化、描边展开（dash/cap/join）、渐变、图像缩放滤波、
            src-over 合成、1-bit 抖动/阈值；直接输出 GrayImage
  pdf/      对象模型、xref（经典/交叉引用流/增量/修复）、ObjStm、
            流过滤器、加密（RC4/AES-128/AES-256，复用 aes/cbc/sha 系列）、
            页树与资源、内容流解释器、字体（Type1/TrueType/Type0/CID/CMap/ToUnicode）、
            图像（DCT/JPX/JBIG2/CCITT/位图）、Form XObject、
            大纲、注释与表单外观流、文本层提取与命中测试
  epub/     container/OPF/spine/NAV/NCX 解析（复用/替换现有 epub.rs 的元数据层）、
            固定版式与可重排两种调度
  api.rs    对外统一入口
```

### 核心类型（跨层契约）

- `Doc`：打开的文档（EPUB 或 PDF），`page_count()` / `outline()` / `layout(viewport, style)`。
- `DisplayList`：页面描述（设备无关坐标，f32），可在不同分辨率重放。
- `PageImage { GrayImage, text_runs: Vec<TextRun>, links: Vec<Link> }`：渲染产物 + 可选文本/链接层（PDF 文本选择、EPUB 划词、目录跳转共用）。
- `RenderOptions`：裁剪/对比度等后处理仍留在 `legado-core::pdf` 现有管线，引擎只负责干净灰度输出。

## 4. 数据流

```
EPUB 可重排: OPF/spine → XHTML DOM → UA+作者 CSS 级联 → layout(视口分页)
            → 每页 DisplayList → gfx → GrayImage(+TextRun/Link)

EPUB 固定版式: 页 XHTML/SVG → markup/css → layout(固定页框) → DisplayList → gfx
              （矢量页不再靠抽取位图或用 <text> 兜底）

PDF: bytes → parser(对象/xref/流/加密) → 页 content stream 解释
   → DisplayList + TextRun(带位置) + Link/Annot → gfx → GrayImage
   → 现有裁剪/对比度/锐化/二值化后处理
```

接入方式（分阶段，不破坏现有数据）：`legado-core` 在 `local-import` feature 下接入 `legado-doc`；短期内保留 `Chapter.text` 与图片标记路径，新增 `DisplayList/PageImage` 路径并按书籍格式/能力开关切换；`legado-ipc` 只增字段不改旧字段。

## 5. 轻量化策略

- **依赖取舍**：复用已有小依赖（`flate2/miniz_oxide`、`image` 的 png/jpeg 解码、`aes/cbc/des/sha`），并复用成熟纯 Rust 件（hayro、cosmic-text、html5ever/CSS 解析、taffy、usvg+resvg+tiny-skia）；不引入浏览器内核（stylo/servo/blitz）。注：M2 实际采用 usvg+resvg+tiny-skia 路线，PDF 用 hayro/vello_cpu，因此同时启用 pdf+epub 时 crate 内存在两套光栅器（已知取舍，见 §13）。详见 §12 与 `docs/doc-engine-baseline.md`。
- **内存**：页渲染走扫描线/条带，不分配整页 f32；字形位图、解码图像用定容 LRU（按字节计上限）；DOM/盒树按 spine 章懒建、离屏即释放，不常驻整本文档。
- **速度**：同一 DisplayList 可恢复页缓存重放；字体只解析 stub，按需载入字形；结构体保持紧凑，热路径以整数/定点或 f32 直算；性能基线以真机（147）与 210 模拟器实测为准。
- **输出**：引擎只产 8-bit 灰度覆盖率；1-bit 二值化/抖动作为可选末端步骤，现有设备排版路径不变。
- **降级**：未支持 CSS 属性回退到可继承值/初始值；未支持 SVG 元素跳过并保留 `alt`/文本；解析失败给出明确错误并经现有报错路径显示，绝不 panic/OOM（输入尺寸与递归深度设硬上限）。

## 6. 能力矩阵（优先级）

| 域 | P0（首批必做） | P1 | P2/不做 |
|---|---|---|---|
| HTML | 宽松树构建、实体、`<p>/<div>/<span>/<h1-6>/<ul>/<ol>/<li>/<img>/<table>/<br>/<hr>/<a>/<ruby>`、`<style>` | `<svg>` 内联、`<figure>/<aside>/<nav>/<pre>/<blockquote>`、`<link rel=stylesheet>` | 表单控件、iframe、脚本 |
| CSS | 选择器（类型/类/id/属性/后代/子/兄弟/伪类少量）、盒模型、外边距折叠、字体/字号/行高/颜色/对齐、浮动、定位、列表、表格自动布局、`@media`、`@page`、`page-break-*` | 背景/边框样式/圆角、flex 子集、`writing-mode: vertical-rl` 基础、`columns` 简化 | grid、动画、变量之外的现代特性 |
| SVG | `rect/circle/ellipse/line/polyline/polygon/path`、`g/transform`、`fill/stroke/opacity`、linear/radial gradient、`clipPath`、`use/symbol`、`image`、`text/tspan` 基础 | pattern、mask、filter（仅 blur 可选）、marker | SMIL 动画、滤镜全量 |
| PDF 渲染 | 经典/交叉引用流 xref、对象流、Flate/Predictor、页树、内容流操作符全集、Type1/TrueType/Type0-CID、ToUnicode、图像 DCT/JPX/JBIG2/CCITT、Form XObject、裁剪/变换/渐变 | 修复损坏 xref、透明度组/混合模式、Type3、注释外观流 | XFA、JS 动作、3D/多媒体 |
| PDF 交互 | 加密（RC4/AES-128/AES-256，口令校验与解密）、大纲已有能力迁入、文本层提取（TextRun 位置）→ 选择/复制 | 注释渲染与链接跳转、AcroForm 字段外观渲染与基础填写 | 表单脚本、数字签名验证 |
| EPUB | OPF/spine/NAV/NCX、可重排分页、固定版式 XHTML/SVG 页 | 内嵌字体（@font-face）、注音 ruby 版式、媒体查询适配设备 | DRM、EPUB3 脚本 |

## 7. 里程碑

**M0 基线与度量（不交付阅读功能）**
- 已建测试语料：中文 EPUB（可重排复杂版式、固定版式、纯 SVG 页、内嵌字体）与中文 PDF（普通、加密、注释、表单、竖排、扫描件、畸形/超大页），位于 `.mcode-work/doc-corpus/`（不入库、不进安装包）。
- 测试侧参考渲染：`scripts/golden.py`（MuPDF mutool/pdftoppm 优先，Chromium 离线；EPUB 参考图已生成，PDF 参考工具缺失待补）；`scripts/measure_baseline.py` 提供 147/210 测量口径与解析脚本；实际真机/模拟器基线待授权执行 `wt.py` 后补录。
- 已建 `legado-doc/` 骨架（8 模块 + 公开 API 草案 + 占位单测，未接线 legado-core、未提交 Cargo.lock）；依赖 spike 实测见 `docs/doc-engine-baseline.md`。

**M1 图形、字体、SVG（固定版式 EPUB）— 已落地**
- `base/gfx/font/svg` 以 tiny-skia 页面位图 + usvg/resvg 解析光栅 + cosmic-text/fontdb 字体实现；固定版式 XHTML/CSS 与矢量 SVG 页均输出统一 `GrayImage`。
- 保留 `<svg><image>` 整页位图快路径；纯矢量页不再只有 `<text>` 兜底。

**M2 固定版式 EPUB 接入 — 已落地**
- `epub/mod.rs`（ZIP/OPF/NAV/NCX/页框/链接/资源缓存）、`epub/render.rs`（绝对定位/CSS 级联/文字/图片/背景/边框/transform/SVG/文本层）、`epub/fonts.rs`（内嵌/设备/系统字体与 @font-face）。
- `legado-core` 固定版式 EPUB 走 `legado-doc` 懒渲染页（`epubpage:` 规格）；旧 `legado-parse::epub` 固定页兜底保留，可用 `LEGADO_DOC_FIXED_EPUB=0` 或关闭 `doc-engine` feature 回退。

**M3 可重排 EPUB（复杂版式）— 已落地**
- `html`（html5ever/rcdom）、`css`（cssparser 词法 + 自研选择器/级联）、`layout`（行内断行/CJK 禁则、表格/浮动/多栏/ruby/竖排、分页、文本层、锚点与跨章链接、taffy flex/grid 子集）。
- `ReflowOptions`、`reflow_*` API、`reflowpage:` 懒渲染规格、`reflow_cache` 4 章 LRU；旧纯文本路径保留为默认回退（`LEGADO_DOC_REFLOW_EPUB=1` 或按书/全局开关启用）。

**M4 PDF 后端统一 + 收口 — 已落地**
- `legado-doc/src/pdf`：hayro 0.10 光栅化 + 自定义 `Device` 文本层 + `/Annots` 链接/表单外观渲染 + 大纲 + 口令（`PasswordRequired` / `InvalidPassword`）；统一 `Document/PageImage/TextRun/Link/Outline/RenderRequest` 与 `DocError`（ASCII）。
- `legado-core/src/pdf.rs` 移除直接 hayro 胶水，改为 `legado-doc` 后端包装；保留裁剪检测、`PdfRenderOptions` 后处理与 `PageSpec` 规格。
- 清理：删除 M0 占位模块 `legado-doc/src/ebook` 与 PDF 占位实现；删除 `Document` 重复的整本文档字节缓冲；删除 `legado-core` PDF 静态字体缓存；`layout` 去除 `#![allow(dead_code)]` 与死字段；字体名 intern 改为上限 128 的定容缓存；`epub/pdf` 模块按 feature 门控（默认全开，可 `--no-default-features` 裁剪）。
- 旧实现处置：`legado-core` 旧 hayro 调用已移除（后端统一为 legado-doc 的 hayro）；EPUB 旧路径保留为 feature/环境变量回退；`legado-doc` 不再保留实验占位模块。

每个里程碑独立可交付、可回退，前一阶段未达标不进入下一阶段。

## 8. 测试与验收口径

- **单元/回归**：解析器 fuzz（畸形输入不 panic、资源上限生效）、CSS 选择器与级联、断行/分页、SVG 路径、PDF 过滤器与加密向量。
- **golden 渲染**：按页对比参考渲染（外部工具离线生成），指标含页级平均绝对误差/结构相似度、缺字率、越界溢出；文本层校验抽取字符串与坐标命中。
- **性能/内存**：真机 147 + 210 交叉编译实测（遵循仓库规定：仅用户明确授权后执行 `wt.py sync/build/pull/test/deploy`）；记录单页冷/热耗时、峰值内存、二进制增量。
- **兼容**：现有 `wt.py test` 全绿，旧 TXT/EPUB 文本路径、PDF 后处理项与预取行为不回退。

## 9. 仓库边界与并行拆分

- 新增目录 `legado-doc/`（归属 A 底层扩展），`legado-core`/`legado-engine`/`legado-ipc` 的接线与 Cargo.lock 变更由主线合并。
- 可并行的三组：① `base+gfx+svg`；② `data+markup+css+layout`；③ `font+pdf`。目录互不重叠，接口先冻结 `api.rs` 与 `DisplayList`/`PageImage` 类型。
- 不修改当前工作树已有未提交改动，不跨工作树，不直推 main。

## 10. 主要风险

- **规模**：完整等价 MuPDF 是数年工程量；本方案用能力矩阵砍到 EPUB/PDF 真实子集，并允许按里程碑停下。
- **字体**：CID/CJK CMap、CFF、回退链是 PDF 还原度最大变量；M1 先做字形轮廓与缓存，M3 再补全 CMap。
- **版式**：CSS2.1 浮动/表格 + CJK 禁则组合复杂；以中文 EPUB 语料驱动，不做无样本特性。
- **许可**：全部干净室实现，不抄 MuPDF 代码；外部参考渲染器只存在于测试脚本。
- **设备内存**：字号大、页面大时位图与路径缓冲易超标；全程定容 LRU + 扫描线 + 条带渲染，M0 即测内存上限。

## 11. 待定项（进入实现前确认）

1. 是否接受自研光栅化（`gfx`），还是允许轻量纯 Rust 光栅库作为过渡依赖？
2. 可重排 EPUB 的默认引擎切换策略：直接替换旧纯文本路径，还是先做按书开关灰度发布？
3. PDF 表单填写的交互深度（仅渲染外观 / 可编辑并保存）。

## 12. M0 选型结论（2026-12，spike 实测见 `docs/doc-engine-baseline.md`）

结论：**不自研解析/排版/光栅基础件，复用成熟纯 Rust crate，自研阅读器胶水层**。全部候选已在 `.mcode-work/dep-spike/` 以 `cargo check`（host + armv7-unknown-linux-gnueabihf）与 host release/运行验证。

| 域 | 选型 | 版本 | 许可（直接依赖） | 理由 |
|---|---|---|---|---|
| PDF | hayro 家族：`hayro` / `hayro-syntax` / `hayro-interpret` / `hayro-font` / `hayro-cmap` / `hayro-jbig2` / `hayro-jpeg2000` / `hayro-ccitt` / `hayro-postscript` | 0.10.0 / 0.10.0 / 0.10.0 / 0.6.0 / 0.1.2 / 0.5.0 / 0.6.0 / 0.6.0 / 0.2.0 | Apache-2.0 OR MIT | legado-core 已锁 hayro 0.10；实测 `Pdf::new_with_password`（空口令→Decryption、reader→通过）、`interpret_page` + 自定义 `Device` 取字层、`page.raw()` 低层读 `/Annots`（含 AcroForm Widget、无 AP 注释）、畸形输入返回错误不 panic。不再自研 PDF 对象层/解释器。 |
| PDF 光栅 | `vello_cpu` | **0.4.0**（必须与 hayro 0.10 的依赖版本一致，勿用 0.5） | Apache-2.0 OR MIT | hayro 输出的 `Pixmap` 即 `vello_cpu` 0.4；直接依赖 0.5 会导致双份光栅器。实测可直接建 `RenderContext/Pixmap` 渲染。 |
| HTML/CSS/XML | `html5ever` + `markup5ever` + `markup5ever_rcdom`；`cssparser` + `selectors`；`roxmltree`（`quick-xml` 备选） | 0.27.0 / 0.12.1 / 0.3.0；0.31.2 / 0.25.0；0.21.3（quick-xml 0.43.0） | MIT OR Apache-2.0；MPL-2.0；MIT OR Apache-2.0（quick-xml MIT） | html5ever 0.27/markup5ever 0.12/cssparser 0.31/selectors 0.25 已在 `legado-core/Cargo.lock`（scraper 0.20 传递），选同版本避免重复；rcdom 0.3 与之匹配（最新 0.40 会引入重复树）。OPF/NCX/NAV/container 用 roxmltree；quick-xml 已验证可编译，作为大 XML 流式解析备选，M1 暂不引入。 |
| 文本排版 | `cosmic-text`（`default-features=false, features=["std","swash"]`） | 0.19.0 | MIT OR Apache-2.0 | 47 个传递依赖、host release 1.29 MB；实测中文整形/断行（2 runs / 29 glyphs）。关闭 `fontconfig` feature 以适配 armv7/无 fontconfig 设备，显式加载设备字体。对比 `parley` 0.14.0（53 依赖、4.88 MB，需 `complex-scripts`+ICU 数据，且默认 `system` 拉 `yeslogic-fontconfig-sys` 导致 armv7 构建失败），不选 parley。 |
| 布局 | `taffy` | 0.17.0 | MIT | 12 依赖、0.61 MB；实测 Block/Flex/Grid 均可布局。只用于盒级布局；不提供行内文字排版、断行、表格/float/分页/外边距折叠，这些由 `legado-doc::layout` 自研并以 cosmic-text 度量。`blitz`（0.3.0-beta.8，rust 1.96）只作参考，不直接依赖。 |
| SVG | 实际采用路线 A（M2 定稿）：`usvg` + `resvg` + `tiny-skia`；M0 原路线 B（usvg→vello_cpu）未落地 | usvg 0.51.0，vello_cpu 0.4.0 | Apache-2.0 OR MIT | 与 hayro 共享 vello_cpu 0.4（PDF+SVG 合并 107 个唯一依赖，单独 PDF 82、单独 SVG 79，共享 54）；usvg 0.51 只依赖 `tiny-skia-path`（路径数学），不引入 tiny-skia 光栅器。实测解析 + 路径段转换 + vello_cpu 直绘。路线 A（usvg+resvg+tiny-skia，4.02 MB）可用但会同时保留两套光栅器，弃。 |
| EPUB 容器 | 复用 `zip` 0.6（已有锁文件版本） | 0.6 | MIT | 与 legado-parse 一致；`roxmltree` 解析 OPF/NCX/NAV/container。 |

**许可缺口（需确认）**：直接依赖均在允许集合内；但传递依赖出现非白名单宽松许可（Unicode-3.0、Zlib、Unlicense、0BSD）以及 `self_cell 1.3.0: Apache-2.0 OR GPL-2.0-only`（cosmic-text 引入）。无 AGPL、无 GPL-only；`self_cell` 可按 Apache-2.0 分支使用。若严格限定仅 MIT/Apache-2.0/BSD/MPL-2.0，需要在 `cargo-deny` 中显式确认这些许可或改选/裁剪文本栈（parley 同样有 Unicode-3.0）。spike 中无 C/C++ 原生编译依赖、无 `cc`/`bindgen` 实际节点。

**测试侧**：参考渲染器（MuPDF/Chromium）只进测试脚本，不进安装包。golden 与基线脚本在 `.mcode-work/doc-corpus/scripts/`（不入库）；真机/模拟器基线须用户明确授权后执行 `wt.py` 采集。


## 13. 最终实现状态与已知限制（M4 收口）

**模块与入口**
- 公开 API：`legado_doc::{Document, PageImage, TextRun, Link, Outline, RenderRequest, ReflowOptions, DocError}`；`Document::open_bytes/open_path` 按容器分派 PDF（`%PDF-`）与 EPUB（`PK`），三条渲染入口（PDF、固定版式 EPUB、可重排 EPUB）统一返回 ASCII `DocError`。
- feature：`default = ["pdf", "epub"]`；`pdf` 启用 hayro 后端，`epub` 启用 EPUB/HTML/CSS/布局/SVG；模块已按 feature 门控。
- 回退路径：固定版式 EPUB 旧解析可用 `LEGADO_DOC_FIXED_EPUB=0` 或关闭 `doc-engine` 回退；可重排 EPUB 默认仍走旧纯文本路径（`LEGADO_DOC_REFLOW_EPUB=1` 启用新布局）；PDF 后端已统一到 legado-doc（内部仍为 hayro 0.10），不再有独立旧实现。

**能力对照（相对 MuPDF/hayro）**
- 已覆盖：PDF 渲染/大纲/加密口令（RC4/AES 由 hayro 支持）/文本层/链接/注释与 AcroForm 外观流渲染（有 AP 时）、裁剪与资源上限；固定版式 EPUB 的 XHTML/CSS/SVG/图片/内嵌字体/内链/大纲；可重排 EPUB 的 HTML/CSS 子集、分页、CJK 断行、表格/浮动/多栏/ruby/基础竖排、文本层/命中测试/链接/锚点。
- 未覆盖/近似：PDF 表单填写与保存、XFA/JS/数字签名、无 AP 注释外观生成、精确 PDF 文本层（字形宽度为估算）、MuPDF 级 Type3/透明度组细节（沿用 hayro 限制）；EPUB 的 grid 轨道模板、rowspan、多浮动逐行绕排、跨页 overflow 裁剪、背景重复、calc/变量/伪元素、竖排标点旋转、多栏均衡、@page size、SVG 内文本进重排文本层；阅读器 app 壳的完整新布局页/文本层接线未改。
- 替代方案：PDF 继续用 hayro 0.10（纯 Rust，Apache-2.0/MIT）；EPUB SVG 用 usvg+resvg+tiny-skia（保留两套光栅器：tiny-skia 与 hayro 的 vello_cpu，后续可评估统一到 vello_cpu 以减小体积）；复杂排版缺口按样本优先级后续补齐，不在本轮引入浏览器内核。

**已知限制与未验证项**
- 主机（Windows x86_64 release）实测数据见 M4 报告；147 真机与 210 远端交叉编译未执行（未获授权，未跑 `wt.py`）；本地仅完成 `armv7-unknown-linux-gnueabihf` `cargo check`（未链接）。
- `legado-core` 本机因既有 `rquickjs-sys` 缺少 libclang 无法整体编译，接线（`local_book.rs`/`pdf.rs`）需主线在可构建环境跑 `cargo check`/`wt.py test` 验证；仓库既有 Cargo.lock 未在本分支修改（legado-doc 的锁文件不入库）。
- 许可：直接依赖 MIT/Apache-2.0/BSD-3-Clause/MPL-2.0；传递依赖仍有 Unicode-3.0/Zlib/Unlicense/0BSD 与 `self_cell`（Apache-2.0 OR GPL-2.0-only，按 Apache-2.0 分支使用），需主线 cargo-deny 白名单确认；无 AGPL/GPL-only，无 C/C++ 构建节点。
- 线程安全：`Document` 为 `Clone + Arc` 共享；`EpubDocument` 用 `Mutex` 保护 zip/资源缓存/字体/布局缓存；PDF 文档对象为只读并每页/流式独立 `RenderCache`；`#![forbid(unsafe_code)]`，无 unsafe。
