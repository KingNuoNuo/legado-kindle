# 文档引擎 M2 实现报告：固定版式 EPUB 与 SVG 页

> 范围：M2（固定版式 / pre-paginated EPUB + SVG 页渲染 + 接入 legado-core 阅读链路，保留旧路径回退）。
> 语料与测试脚本位于 `.mcode-work/doc-corpus/`（不入库）；本文档与代码变更不为 Cargo.lock 引入修改。

## 1. 改动文件

- `legado-doc/Cargo.toml`：新增 epub 后端依赖（features `epub`）。
- `legado-doc/src/api.rs`：`Document` 接入 EPUB 后端；新增 `Metadata`、`open_path`、`metadata/title/authors/is_fixed_layout/epub()`；保持 ASCII 错误面与资源上限。
- `legado-doc/src/epub/mod.rs`：ZIP/container.xml/OPF/manifest/spine/metadata/NAV/NCX 解析；固定版式识别、页框识别（viewport meta / OPF rendition:viewport / original-resolution / SVG 尺寸）、页模型、链接解析、资源缓存、字体管理入口；单元测试 3 个。
- `legado-doc/src/epub/fonts.rs`：系统/设备/EPUB 内嵌字体加载（cosmic-text 用 fontdb 0.23，usvg 用 fontdb 0.24 同步加载）；@font-face 别名映射。
- `legado-doc/src/epub/render.rs`：固定页渲染器（XHTML 布局/CSS 级联/文字/图片/背景/边框/transform/SVG/链接/文本层、Fit 缩放、灰度输出、资源上限）。
- `legado-doc/src/html/mod.rs`：html5ever + markup5ever_rcdom DOM 辅助、inline SVG 序列化（自闭合标签处理）。
- `legado-doc/src/css/mod.rs`：cssparser 驱动的 CSS 词法/规则/声明解析 + 最小选择器匹配与级联（tag/class/id/attr/组合器/伪类）、长度/颜色/变换解析、@media/@font-face 基础。
- `legado-doc/src/svg/mod.rs`：usvg 解析（FontdbResolver 字体）、resvg 光栅化、外部 image href 内嵌 data URI、SVG `<image>` 包装页识别、SVG `<text>` 基础文本层提取；单元测试 2 个。
- `legado-doc/src/gfx/mod.rs`：tiny-skia 页面位图、2D 仿射、GrayImage 转换、像素混合、Fit rect。
- `legado-doc/examples/render_fixed.rs`：开发/验收用渲染示例（输出 PNG、文本层与链接）。
- `legado-doc/tests/fixed_epub.rs`：4 个集成测试（XHTML 绝对定位/大纲/内链/缩略/letterbox、纯矢量 SVG/包装图/独立 SVG 页、内嵌字体、可重排与畸形输入/ASCII 错误）。
- `legado-core/Cargo.toml`：新增可选 feature `doc-engine`（进 default）与 path 依赖 `legado-doc`（epub only）。
- `legado-core/src/local_book.rs`：固定版式 EPUB 导入走 `legado-doc`（懒建 `epubpage:{idx}:{w}:{h}` 索引 + 首页封面）；`extract_book_images_opts` 按 `epubpage:` 规格懒渲染到 `images/<hash>.bin`；旧 `parse_epub_lazy` / `extract_epub_images` 路径保留，可重排书仍走旧路径；`LEGADO_DOC_FIXED_EPUB=0|false|off|legacy` 或关闭 feature 回退旧路径。

## 2. 依赖版本与许可

| crate | 解析版本 | 许可 |
|---|---|---|
| zip | 0.6.6 | MIT |
| roxmltree | 0.21.3 | MIT OR Apache-2.0 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| base64 | 0.22.1（usvg 另带 0.23.1） | MIT OR Apache-2.0 |
| html5ever | 0.27.0 | MIT OR Apache-2.0 |
| markup5ever_rcdom | 0.3.0 | MIT OR Apache-2.0 |
| cssparser | 0.31.2 | MPL-2.0 |
| cosmic-text | 0.19.0（`default-features=false, std+swash`） | MIT OR Apache-2.0 |
| usvg | 0.51.0（`svgz,fontdb,text,system-fonts`） | Apache-2.0 OR MIT |
| resvg | 0.51.0（`svgz,fontdb,text,raster-images`） | Apache-2.0 OR MIT |
| tiny-skia | 0.12.0（`std,simd`，关闭 png-format） | BSD-3-Clause |
| image | 0.25.10（png/jpeg/gif/webp/bmp） | MIT OR Apache-2.0 |
| fontdb（直依） | 0.23.0（usvg 用 0.24.0） | MIT OR Apache-2.0 |

说明：
- 选择 `usvg+resvg+tiny-skia` 而非 M0 建议的 usvg→vello_cpu：M2 允许 resvg 路线，能完整覆盖渐变/clipPath/mask/pattern/滤镜与文本轮廓化；本 crate 不依赖 hayro/vello_cpu，因此 legado-doc 内部没有双光栅器（但整个 APP 二进制仍会因 legado-core 的 hayro 带 vello_cpu，M3 统一时再收口）。
- 未直接依赖 `selectors` crate：选择器匹配由自研最小匹配器实现（cssparser 负责 CSS 词法/声明解析）；如需复用仓库锁内 selectors 0.25，可在后续替换实现。
- 传递依赖仍有 M0 已记录的 `Unicode-3.0`/`Zlib`/`Unlicense`/`0BSD` 及 `self_cell 1.3.0 (Apache-2.0 OR GPL-2.0-only，按 Apache-2.0 分支使用)`；无 GPL-only/AGPL，无 C/C++ 原生编译依赖。若要求严格四许可白名单，需在主线 cargo-deny 中确认或替换文本栈。

## 3. 覆盖特性与缺口

### 3.1 EPUB / 固定版式
已覆盖：
- ZIP 容器、META-INF/container.xml、OPF（metadata：title/creator/language/identifier；manifest；spine/idref/linear/properties；NAV 与 NCX 大纲及页码回填）。
- 固定版式识别：`rendition:layout=pre-paginated`、`fixed-layout=true`、itemref `rendition:layout-pre-paginated`、Apple `original-resolution`。
- 页框：XHTML `<meta name=viewport>`、OPF `rendition:viewport` / viewport / original-resolution、SVG width/height/viewBox、兜底 600×800。
- 每 spine 项一页；输出尺寸按请求 `width×height + Fit::{Contain,Cover,Stretch}` 适配，Contain/Cover 居中等比，空白 letterbox 统一白底；`page_info` 返回设计页框；资源上限 64MB/资源、缓存 24MB、页位图 64MP、单边 2400、总 16MP。
- 懒导入：每页 `image_marker`，images.idx 存 `epubpage:idx:w:h`；`extract_book_images` 按需渲染写 `images/<hash>.bin`（YDR1 raw）；首页 600×900 缩略封面。
- EPUB 内嵌字体（manifest font/* 或 .ttf/.otf/.ttc）加载进 cosmic-text 与 usvg；CSS @font-face 别名映射；设备/系统字体回退链（env `LEGADO_PDF_FONT`、font_dir、`/usr/java/lib/fonts/STSongMedium.ttf`、`STHeitiMedium.ttf`）。
- 大纲优先 NAV，回退 NCX；链接映射：URI、内部页 `Page(n)`、同页锚点 `Anchor`。
未覆盖：
- DRM/字体混淆、EPUB3 脚本/媒体覆盖、双页 spread、远程资源；`linear=no` spine 项目前也计入页（未过滤）；缺失 spine 资源报错；OPF 属性/refines 的复杂元数据忽略。
- 页面级 CSS `@page` 尺寸/边距未用于页框（页框来自 viewport/OPF/SVG）。

### 3.2 HTML/CSS（固定页子集）
已覆盖：html5ever 建树；`<style>`、外链 `<link rel=stylesheet>`、`style=` 属性；规则顺序/优先级/!important；选择器：类型、`*`、`#id`、`.class`、`[attr]`/`[attr=value]`、后代/子/相邻/一般兄弟、`:root/:first-child/:last-child/:nth-child/:not()`、逗号列表；媒体查询仅 `@media` 的 print/speech 排除及 min/max-width 粗判；盒模型宽高/最小最大/内外边距/单一边框（width/color）；`display:block/inline/inline-block/flex/none`（flex 按块处理）；`position:static/relative/absolute/fixed` + left/right/top/bottom；字体族/字号/字重/斜体/行高/颜色/文本对齐/首行缩进/white-space（normal/pre/nowrap）；背景色/背景图（cover/contain/100% 100%/auto→contain，图片可来自容器资源）；CSS transform（translate/scale/rotate/skew）与 opacity；行内 `<a>` 链接块级矩形近似；`<img>`/内联 `<svg>`；UA 默认样式（h1-h6 字号/粗体、b/strong/i/em/a、p 边距、body margin 0）。
未覆盖/近似：
- flex 不横向布局（按 block 堆叠）；float、table 布局、grid、columns、writing-mode、z-index/层叠、圆角/阴影/多边框样式、overflow 裁剪、背景重复/定位/多背景、`calc()`/CSS 变量、伪元素。
- 行内混排样式不逐个 span 处理（一个块内文字共用块样式；链接/图片/内联 SVG 触发分段近似）；`text-decoration` 仅解析未绘制下划线；首行缩进用全角空格近似（文本层会带前缀）。
- 作者 CSS 中背景图的相对 URL 按页面路径解析而非 CSS 文件路径（内联 style 正确）；`@font-face` 的 src 相对 CSS 路径已正确解析。
- 文本层：块内逐行文本 run，坐标近似；SVG text 由 XML 启发式提取（不解析 transform/多 tspan 精确布局）。

### 3.3 SVG
已覆盖（usvg 0.51 解析 + resvg 0.51 光栅）：基本形状/路径、transform/group/defs/use、渐变/图案/裁剪/掩码/滤镜（依赖 usvg/resvg 完整管线）、栅格 `<image>`（外部 href 自动从容器读入并转 data URI）、SVG `<text>`（通过 FontdbResolver 注入系统/设备/内嵌字体转路径）、纯矢量 spine SVG 页、XHTML 内联 SVG、`<svg><image>` 包装页（单独识别并直接按整页栅格渲染，或内联 SVG 时 data URI 嵌入后 resvg 渲染）、SVG `<text>` 基础文本层提取。
未覆盖：SMIL/CSS 动画、脚本、跨文件 `<use>`、SVG 内链接未映射为 PageImage.links、精确 text/tspan 定位与文本层、SVG 字体外部资源、SVG 滤镜性能调优。

## 4. 测试、golden 与实测数据

- `cargo test --manifest-path legado-doc/Cargo.toml`（默认 feature，含 epub）：**5 单元 + 4 集成 + 2 骨架 = 11 tests passed**。
- `cargo check --manifest-path legado-doc/Cargo.toml --target armv7-unknown-linux-gnueabihf`：**通过**（未链接、未上 210/147）。
- golden 对比（Chrome 600×800 参考图，灰度 MAE，`.mcode-work/doc-corpus/golden/`）：

| 样本 | 页 | MAE(0-255) | 备注 |
|---|---|---|---|
| zh-fixed-layout | 0 | 4.10 | 绝对定位 + 内联 SVG（中文/渐变/圆/路径/文字） |
| zh-fixed-layout | 1 | 2.72 | 第二页内联 SVG + 内部链接 |
| zh-fixed-svg-page | 0 | 1.84 | 整页矢量 SVG（渐变/clipPath/中文 text） |
| zh-fixed-svg-page | 1 | 1.32 | 独立 SVG spine 页 |
| zh-fixed-image-wrapper | 0 | **0.00** | XHTML 内联 SVG 包装 PNG |
| zh-fixed-image-wrapper | 1 | **0.00** | 独立 SVG 包装 PNG |
| zh-fixed-embedded-font | 0 | 6.47 | @font-face 子集字体 + 文本/边框/背景 |
| zh-fixed-embedded-font | 1 | 3.05 | 宋体回退 + 多页 |

- host Windows x86_64 release 实测（`render_fixed` 示例，600×800，含进程启动/font 初始化；峰值 RSS 为系统 WorkingSet 轮询）：

| 样本 | wall_ms | 首页 ms | 次页 ms | 峰值 RSS |
|---|---|---|---|---|
| zh-fixed-layout | 1583 | 577 | 37 | 44.5 MiB |
| zh-fixed-svg-page | 394 | 320 | 36 | 43.4 MiB |
| zh-fixed-image-wrapper | 322 | 268 | 10 | 43.3 MiB |
| zh-fixed-embedded-font | 352 | 285 | 15 | 43.4 MiB |

- 1080×1600 输出（zh-fixed-layout）：页 0 324ms（含字体初始化）、页 1 41ms；1080×1600 画布含 Contain 上下白边。
- 说明：以上为主机数据，非 147/210 设备数据；设备基线仍需用户授权后按 `docs/doc-engine-baseline.md` §4 采集。本例 release 未做 LTO/opt-level=z 裁剪。

## 5. 接入说明与主线合并 diff

- `legado-core/Cargo.toml` 新增 `doc-engine` feature（默认开启）与 `legado-doc` path 依赖（`default-features=false, features=["epub"]`）。
- **本次未修改仓库现有 `Cargo.lock`**：主线合并时需在接入环境运行一次 `cargo update`（或正常 `cargo check`/`cargo test`）生成 legado-core/Cargo.lock 中 `legado-doc` 及其依赖条目；`legado-doc/Cargo.lock` 未提交（本地生成的锁文件已清理）。
- `legado-core/src/local_book.rs` 改动：
  - `epub_import_legacy` 抽出旧导入逻辑；`try_import_fixed_epub_doc` 对固定版式 EPUB 走新引擎，生成 `epubpage:{idx}:{w}:{h}` 索引与 `image_marker` 章节；旧路径保留可重排书与失败回退。
  - `extract_book_images_opts` 中 `epubpage:` 规格走 `extract_fixed_epub_pages_doc` 懒渲染写入 `images/<hash>.bin`；旧 zip 路径索引仍走 `legado_parse::epub::extract_epub_images`。
  - 开关：feature `doc-engine` 关闭，或环境变量 `LEGADO_DOC_FIXED_EPUB=0/false/off/legacy` 回退旧路径；固定版式封面渲染失败不影响导入。
- 未验证项：本机 `cargo check legado-core` 因依赖 `rquickjs-sys` 的 build script（本机缺 Clang/libclang 等环境）失败，未能对 legado-core 整体编译校验；临时副本方案受工具策略限制。因此 legado-core 接线需主线在可构建环境跑 `cargo check`/现有单测（尤其 `epub_lazy_import_then_extract_images_on_demand` 等）确认；legado-doc 本体测试与 armv7 check 已通过。本机测试后已恢复 legado-core/Cargo.lock 原内容（git diff 为空）。
- 未做真机/模拟器部署与耗时验收。

## 6. 语料与 golden 路径

- 语料目录：`.mcode-work/doc-corpus/files/`（16 个文件；不入库）
  - 固定版式 EPUB：`zh-fixed-layout.epub`、`zh-fixed-svg-page.epub`、`zh-fixed-image-wrapper.epub`、`zh-fixed-embedded-font.epub`
  - 可重排 EPUB：`zh-reflow-complex.epub`、`zh-embedded-font.epub`（旧文本路径）
  - 中文 PDF：普通/竖排/加密/注释/AcroForm/扫描/畸形/超大页（M0 语料，仍用于基线）
- 生成/清单脚本：`.mcode-work/doc-corpus/scripts/build_corpus.py`、`MANIFEST.md`、`manifest.json`
- golden 参考脚本与参考图：`scripts/golden.py`、`golden/`（Chrome 离线参考；PDF 参考因本机缺 mutool/pdftoppm 未生成）
- 基线脚本与口径：`scripts/measure_baseline.py`、`scripts/measure_remote.sh`、`docs/doc-engine-baseline.md` §4
- 本次引擎输出图：`.mcode-work/engine-out/<sample>/page-*.png`（600×800）与 `.mcode-work/engine-release-out/<sample>/`（release）
