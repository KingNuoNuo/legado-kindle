# 文档引擎 M0 基线与选型报告

> 范围：M0（基线、语料、依赖选型、骨架），不含阅读功能实现，未接线 `legado-core`，未提交任何 `Cargo.lock`。
> 规划正文见 `docs/rust-doc-engine-plan.md`（选型结论见 §12）。参考实验工程 `E:/pdf`（legado-doc MVP 沙箱，仅参考，不复制代码）。

## 1. 现状盘点

### 1.1 现有 PDF 路径（hayro 0.10）

- **入口/渲染参数**（`legado-core/src/pdf.rs`）：
  - `PDF_PAGE_MAX_W=1272`、`PDF_PAGE_MAX_H=1696`（7 寸 300PPI 覆盖）；`MAX_SIDE=PDF_RENDER_MAX_SIDE=2400` 单边硬上限；`MAX_INPUT=256 MiB`；`MAX_PAGES=20000`。
  - `target_dims(pw,ph,max_w,max_h)` 等比适配；渲染用 `hayro::render` + `RenderSettings::default()` + `PixmapSettings{x_scale,y_scale,bg_color:WHITE}`；`render_pixmap_gray` 按 `(299r+587g+114b)/1000` 转 `GrayImage`。
  - 裁剪框 `CropBox`（归一化）与 `PageSpec`（`images.idx` 的 `page:{idx}:{w}:{h}[:cx:cy:cw:ch]`）；因 hayro 无平移矩阵，先整页渲染再像素裁剪；窄裁剪放大时按 `MAX_SIDE` 限制整页位图。
  - 字体回退：`LEGADO_PDF_FONT` → `assets/pdf-font.ttf` → `assets/ui-font.ttf` → `data_dir/pdf-font.ttf` → `/usr/java/lib/fonts/STSongMedium.ttf|STHeitiMedium.ttf`；进程级 `FONT_CACHE`；`FontQuery::Standard` 用内置标准字体，`Fallback` 统一回退 CJK 字体。
  - 加密：`open_pdf` 用 `Pdf::new(...)`，错误串含 `decrypt` 时报「已加密，需要口令（暂不支持）」——没有口令输入。
  - 异常防护：`catch_unwind` 包 `hayro::render`；尺寸/缩放/裁剪非法返回错误。
  - 缓存：`RenderCache::new()` 每页重建（`render_page_gray` / `render_page_cropped`）；`render_pages_stream` 整本复用同一 `RenderCache`；产物缓存是磁盘 `images/<hash>.bin`（`page_hash` 含路径、页号、w/h），`images.idx` 记录 `PageSpec`。
  - 后处理（`apply_render_options`，保留在 legado-core）：合并 256 级 LUT（contrast、brightness、bg_remove（白点 215）、text_darken gamma）→ 3x3 拉普拉斯锐化 → 二值化阈值 165 → 夜间反色 → 旋转 90/180/270（`rotate_gray`，交换宽高）。白边检测 `detect_white_crop_with(threshold=245, margin=4, step=4)`。
  - 导入/索引：`ParsedPdf { chapters, image_index, cover, outline }`；每页登记为「整页图片」章节 `page:{idx}:{w}:{h}`（复用固定版式 EPUB 图片管线）；大纲 `PdfOutlineItem { title, page, level }` 写入 `pdf_toc.json`。
  - 文本/注释：当前无文本层、无链接/注释提取、无表单；仅用 decode_pdf_text 读元数据/大纲（PDFDocEncoding 近似）。
- **IPC/基准**（`legado-engine/src/pdf.rs`）：
  - `session_open(path, root_dir, font)` 线程局部 `PdfDoc`，`open_ms`/`byte_len`/`page_sizes`；`session_render(path,page,max_w,max_h,out_png)` → `render_page_gray`（每次新建 RenderCache）→ 写灰度 PNG。
  - 命令行基准：`legado-engine --pdf-bench <pdf> --out <dir> [--max-w 1272 --max-h 1696] [--pages N] [--font <ttf>]`，流式打印 `pdf_open pages= open_ms= bytes= font=`、每页 `page= w= h= render_ms= png_bytes=`、`pdf_done pages= ok= fail= total_ms= avg_ms=`；整本流式复用 `RenderCache`。
- **图像总线**：`legado-ipc::image::GrayImage { w,h,px }`，`encode_raw/decode_raw`（`YDR1` 魔数 + LE u32 w/h）、PNG/raw 缓存、`PDF_RENDER_MAX_SIDE=2400`；图片标记 `￼…�`；缓存配额每本 128 MB、全库 512 MB。

### 1.2 现有 EPUB 路径（legado-parse::epub）

- 正则解析 `container.xml`/OPF/NAV/NCX/XHTML；`zip 0.6` 读容器；DRM 仅检测 `encryption.xml`；`read_zip_* / norm_zip_key` 容忍 ZIP 键大小写/反斜杠。
- `is_fixed_layout(opf)`：EPUB3 `rendition:layout`、Apple `fixed-layout`、spine `itemref properties=rendition:layout-pre-paginated`、comic 标记等。
- 可重排：XHTML 经 `rewrite_images` 把 `<img>/<image>` 转 `￼hash:w:h�` 标记，`html_to_text`（`legado-ipc::html`）压成纯文本章节；`ruby` 只去除 `<rt>/<rp>` 读文本保留基字；无 HTML 树、无 CSS 级联、无盒模型/断行/分页。
- 固定版式：`fixed_page_chapter / push_page_image`；`<svg>` 包装页只递归找内层 `<image>`；纯矢量 SVG 仅用 `svg_text` 抽 `<text>` 兜底；CSS `background-image` 只做图片引用识别；每页登记为整页图片。
- 图片解码/尺寸：`image::image_dims`、`crate::image::decode_bytes`、`fit_dims(ow,oh,1080,1600)`；固定版式页面图片原尺寸（若页内 `<image>` 等）。
- **将被新引擎替换的位置**：
  1. `epub.rs` 固定版式页的「抽位图 / SVG 抽 text / background-image 识别」分支 → `legado-doc` 固定版式 XHTML+CSS+SVG 渲染；
  2. 可重排 EPUB 的 `html_to_text` + 图片标记路径（灰度切换，旧路径保留降级）；
  3. `legado-core::pdf` 的 hayro 直接调用、加密「不支持」、无文本层/链接/注释 → `legado-doc::pdf`（hayro 后端 + 自定义 Device + `/Annots` 低层读取）+ 口令输入流；
  4. 章节/页面索引与 IPC（只增字段：文本层、链接、目录页码；不改旧字段）。

## 2. 测试语料（`.mcode-work/doc-corpus/`，不入库）

生成脚本：`scripts/build_corpus.py`（Chrome headless 产中文 PDF；pypdf 产加密/注释/AcroForm；Pillow 产扫描件；fontTools 子集化系统 DengXian 字体嵌入 EPUB；Python zipfile 确定性生成 EPUB）。清单：`MANIFEST.md` / `manifest.json`（含字节数与 SHA-256）。

| 文件 | 类型 | 覆盖点 |
|---|---|---|
| `zh-normal-text.pdf` | PDF | 普通中文正文/标题/表格/列表/flex，A4 595x842pt，1 页 |
| `zh-cjk-vertical.pdf` | PDF | 中文竖排 `writing-mode: vertical-rl` |
| `zh-encrypted-rc4.pdf` | PDF | RC4-40 加密（用户口令 `reader`，所有者 `owner`） |
| `zh-annotations.pdf` | PDF | 4 个注释：URI Link、Highlight（AP）、Text 便签（无 AP）、Square（AP+文字） |
| `zh-acroform.pdf` | PDF | AcroForm：文本框 `reader_name`、复选框 `accept_terms`（含 AP） |
| `zh-scanned.pdf` | PDF | 2 页灰度纸纹扫描件，无文本层（Pillow PDF/JPEG） |
| `malformed-truncated.pdf` | PDF | 截断 55% |
| `malformed-badxref.pdf` | PDF | startxref 越界/损坏 xref |
| `malformed-garbage.pdf` | PDF | `%PDF-1.7` + 确定性随机字节 |
| `resource-huge-page.pdf` | PDF | MediaBox 144000x144000（2000 英寸）资源上限 |
| `zh-reflow-complex.epub` | EPUB | 可重排：标题/缩进/表格/浮动/多栏/ ruby/脚注内链/flex/PNG/SVG/@font-face 子集字体 |
| `zh-fixed-layout.epub` | EPUB | 固定版式：`pre-paginated`，2 页绝对定位 XHTML + 内联 SVG + 内页链接 |
| `zh-fixed-svg-page.epub` | EPUB | 纯矢量固定页：内联整页 SVG（渐变/clipPath/path/中文 text）+ 独立 SVG spine 页 |
| `zh-embedded-font.epub` | EPUB | @font-face 子集 TTF + 宋体/monospace 回退 + 合成粗体 |

验证：14 个文件已实际生成；pypdf 验证 PDF 结构（表单字段 `reader_name, accept_terms`；注释 4 个；加密未解密报 `FileNotDecryptedError`；畸形文件解析失败符合预期）；EPUB zip 条目与字体存在。

## 3. 测试侧 golden 脚本与口径

位置：`.mcode-work/doc-corpus/scripts/golden.py`（仅测试，不进安装包；依赖外部 mutool/pdftoppm/Chromium 与 Pillow）。

- **PDF 参考**：优先 `mutool draw -r 150 -c gray -o <prefix> <pdf>`（加密样本自动加 `-p reader`），回退 `pdftoppm -r 150 -gray -png`。
- **EPUB 参考**：解压到临时目录，按 OPF spine 逐项用 Chromium/Edge headless `--screenshot --window-size=600,800` 出图（SVG spine 项包一层 HTML）；可重排书只做视口受限参考，不是分页参考。
- **指标**：`compare` 对每页计算尺寸一致性、平均绝对误差 MAE、暗像素占比；可扩展 PSNR/结构相似度。
- **本机实测**：Chrome 存在（`C:\Program Files\Google\Chrome\Application\chrome.exe`），`mutool`/`pdftoppm` 缺失。
  - 已生成 4 本 EPUB 共 7 张参考 PNG：`zh-embedded-font-000.png`、`zh-fixed-layout-000/001.png`、`zh-fixed-svg-page-000/001.png`、`zh-reflow-complex-000/001.png`，状态见 `golden/golden_status.json`。
  - PDF golden 未生成（缺 MuPDF/poppler，且未获准安装系统软件）；安装 `mutool` 或 poppler 后在 210/本机执行 `python golden.py render` 即可补齐。

## 4. 147 真机 / 210 模拟器 hayro 基线

**当前状态：未采集（未获授权执行 `wt.py sync/build/pull/test/deploy` 或真机/模拟器操作）。** 不伪造数据；脚本与口径已就绪：

- 脚本：`.mcode-work/doc-corpus/scripts/measure_baseline.py`
  - `plan`：打印 210 构建/模拟器与 147 部署、`--pdf-bench` 命令模板。
  - `run --engine <legado-engine> --corpus <files> --font <cjk.ttf>`：逐 PDF 调 `--pdf-bench`，抓 stdout 中 `open_ms/render_ms/total_ms`，并 50ms 轮询 Linux `/proc/<pid>/status` 的 `VmHWM` 记录峰值 RSS（KiB）。
  - `parse --log <log>`：汇总每文件 open_ms、页数、render_ms min/median/p95/max/sum、失败页与错误。
  - `measure_remote.sh <legado-engine> <pdf> <out_dir> <max_w> <max_h> <pages> [font]`：BusyBox sh 包装（147 真机无 Python 时用），后台运行 engine 并轮询 `/proc/<pid>/status` 的 `VmHWM`，输出 `file/rc/peak_vmhwm_kib/open_ms` 与完整日志；本机仅做语法/口径约定，未在设备实跑。
- **口径**：
  1. 目标 `armv7-unknown-linux-gnueabihf`，release 构建（`wt.py build`，仅用户明确许可后）；记录 git commit、目标、日期、二进制 md5/字节数、字体文件。
  2. 固定参数 `--max-w 1272 --max-h 1696 --pages 20`（与 `PDF_PAGE_MAX_W/H` 一致）；另可补测 UI 重渲染上限 2400 单边。字体用设备 assets CJK 字体（路径记录在报告中）。
  3. 每份样本独立进程运行 3 次取中位数；`open_ms` = 打开/解析，`render_ms` = 单页渲染（含 hayro 光栅化，不含 `apply_render_options` 后处理，后处理在接入时另测），`total_ms` = 整本基准；记录 PNG 字节数作尺寸/非空白 sanity。
  4. 峰值内存取 `VmHWM`（Linux 常驻高水位，含进程与缓存）；如无 `/usr/bin/time -v` 用轮询脚本。
  5. 样本覆盖：上述 PDF 语料（加密/注释/表单/竖排/扫描/畸形/超大页）；畸形样本只要求返回 ASCII 错误、不 panic、内存不超限。
  6. 147 真机同一时刻只允许一个会话推真机；部署走 `wt.py deploy` 并核对 `/tmp/legado-kindle-run` md5（如测 app 内路径）。

## 5. 依赖选型 spike 实测（`.mcode-work/dep-spike/`）

方法：7 个临时成员工程，`cargo check --workspace`（host）与 `cargo check --workspace --target armv7-unknown-linux-gnueabihf`；host release 构建并运行；`audit.py` 基于 `cargo metadata` 统计许可/build.rs/依赖闭包。构建工具链：rustc/cargo 1.100.1；armv7 std target 由 rustup 安装；无 arm 链接器，未在本地链接 armv7 产物（链接与部署须 210 + wt.py，未获许可未执行）。

| 候选工程 | 直接依赖（解析后版本） | 唯一传递依赖数 | host release exe | armv7 cargo check | 运行验证 |
|---|---|---|---|---|---|
| pdf-hayro | hayro 0.10.0、hayro-syntax 0.10.0、hayro-interpret 0.10.0、hayro-font 0.6.0、hayro-cmap 0.1.2、hayro-jbig2 0.5.0、hayro-jpeg2000 0.6.0、hayro-ccitt 0.6.0、hayro-postscript 0.2.0、vello_cpu 0.4.0 | 82 | 6.98 MB | 通过 | 普通 PDF 595x841.9pt，237 glyphs/619 chars；注释样本 4 annots + URI；AcroForm 2 annots；加密空口令 `PASSWORD_ERROR`，`reader` 打开并渲染 1198x1696；随机字节 `OPEN_ERROR Invalid` |
| html-css | html5ever 0.27.0、markup5ever_rcdom 0.3.0、cssparser 0.31.2、selectors 0.25.0、roxmltree 0.21.3、quick-xml 0.43.0 | 64 | 0.91 MB | 通过 | HTML 文本解析、CSS token 7、OPF roxmltree 1 item、quick-xml 4 starts |
| text-cosmic | cosmic-text 0.19.0（`default-features=false, std+swash`） | 47 | 1.29 MB | 通过 | 中文整形断行成功（2 runs / 29 glyphs） |
| text-parley | parley 0.14.0（`default-features=false, std+complex-scripts`） | 53 | 4.88 MB | 通过（关 `system` 后） | 默认 feature 下 ICU 报 `No segmentation model for complex script: Chinese/Japanese`；关 `system` 后需手动注册字体（FontContext 无系统字体）；`complex-scripts` 后告警消失 |
| layout-taffy | taffy 0.17.0 | 12 | 0.61 MB | 通过 | Block/Flex/Grid 三棵树 layout 成功（600x800 / 600x40 等） |
| svg-resvg | usvg 0.51.0、resvg 0.51.0、tiny-skia 0.12.0 | 80 | 4.02 MB | 通过 | 渐变+圆渲染 100x80，dark=6647 |
| svg-usvg-vello | usvg 0.51.0、vello_cpu 0.4.0 | 79 | 3.47 MB | 通过 | usvg 解析 2 节点，Path→kurbo BezPath，vello_cpu 直绘 100x80 dark=7296 |

补充：
- **版本匹配**：hayro 0.10.0 的依赖声明要求 `vello_cpu 0.4`（仓库 `legado-core/Cargo.lock` 也是 0.4.0），直接依赖 0.5.0 会引入第二份光栅器。
- **PDF 关键 API 已验证**：`hayro_syntax::Pdf::new_with_password(bytes, password)`（`LoadPdfError::Decryption`）、`hayro_interpret::interpret_page` + 自定义 `Device`（`draw_glyph_run` 等）、`page.raw().get::<Array>(b"Annots")` 逐项读 `Subtype/Rect/A/URI`；`TransformExt::to_kurbo()` 需要导入。
- **armv7 唯一坑**：parley 默认 `system` → 传递 `yeslogic-fontconfig-sys`，构建脚本在 armv7 失败；改 `default-features=false, features=["std","complex-scripts"]` 后可通过。cosmic-text 同样需关闭默认 `fontconfig` feature。
- **字体/文本选择**：选 cosmic-text（体积与依赖更小、系统字体/回退开箱可用）；parley 在 CJK 分段上还需 `complex-scripts`（ICU 数据 ~4.88 MB），且无 system 时需手动字体注册。后续若 cosmic-text CJK 禁则不足再评估 parley。
- **taffy 缺口**：仅盒级 Block/Flex/Grid；无 inline/行内断行、float、表格布局、分页、外边距折叠、基线对齐/替换元素；这些必须由 `legado-doc::layout` 自研。`blitz` 只作参考（0.3.0-beta.8，rust 1.96，完整浏览器栈，不引入）。
- **SVG 路线二选一**：选 **usvg → vello_cpu**。usvg 0.51 只引入 `tiny-skia-path`（路径数据结构），不引入 tiny-skia 光栅器；与 hayro 共享 `vello_cpu 0.4` 与 `kurbo 0.13`。PDF+SVG 合并唯一依赖 107（PDF 82、SVG 79、共享 54）；若用 usvg+resvg 会同时保留 vello_cpu 与 tiny-skia 两套光栅器（+4.02 MB 单独、且合并重复）。代价：M1 需自研 SVG 绘制遍历（渐变/clip/group/transform/文本轮廓），usvg 负责解析归一化；默认 usvg features 含 `system-fonts/memmap-fonts/writer/svgz`，M1 需裁剪并通过 `Resolvers` 注入设备字体。

### 5.1 许可审计（`audit.py`）

- 直接依赖许可：hayro 家族/vello_cpu/usvg/cosmic-text/html5ever/rcdom/roxmltree = MIT/Apache-2.0；cssparser/selectors = MPL-2.0；taffy = MIT；resvg = Apache-2.0/MIT；tiny-skia = BSD-3-Clause；quick-xml = MIT。
- 无 AGPL；无 GPL-only。但传递闭包出现：
  - `self_cell 1.3.0: Apache-2.0 OR GPL-2.0-only`（cosmic-text 引入；可按 Apache-2.0 分支使用，若严格要求“无 GPL 字样”需换文本栈或确认接受）。
  - `Unicode-3.0`（ICU/yoke/skrifa 等，cosmic 与 parley 均引入）、`Zlib`、`Unlicense OR MIT`、`0BSD`、`Zlib OR Apache-2.0 OR MIT` 等宽松但不在字面 4 许可清单内的传递许可。
  - `yeslogic-fontconfig-sys` 仅在 parley 默认 `system` feature 下出现；选型配置下 armv7 检查没有该构建脚本。
- 实际参与 armv7 检查的 build.rs 列表均非 C/C++ 编译（html5ever/markup5ever 代码生成、icu 数据打包、libc/serde 等）；无 `cc`/`bindgen` 节点。**结论：直接依赖合格，传递许可需用户确认白名单（Unicode-3.0 等 + self_cell Apache 分支）或调整文本栈。**

## 6. 风险与未验证项

1. **未采集 147/210 基线**：未获授权执行 `wt.py` 与真机操作；当前仅脚本/口径，无实测耗时/内存数值。
2. **PDF golden 未生成**：本机无 mutool/poppler；只生成了 EPUB 的 Chrome 参考图。PDF golden 安装外部工具或在 210 上执行后方可补齐（外部工具仅测试用）。
3. **armv7 仅 `cargo check`**：未链接、未在 210 交叉编译 release、未在 147 真机运行；链接器/设备可用性待授权后在 210 验证。
4. **许可白名单缺口**：Unicode-3.0/Zlib/Unlicense/0BSD/self_cell(Apache OR GPL) 需确认，否则不能宣称严格满足 4 许可清单；需在 M1 前落 `cargo-deny` 规则。
5. **cosmic-text CJK 禁则/回退**：spike 只验证整形断行计数；真实 EPUB 标点禁则、混排、字体回退质量需 M1 golden 对比。
6. **SVG 自研渲染工作量**：usvg→vello_cpu 需实现渐变/clip/mask/transform/text 轮廓；usvg 0.51 默认字体解析需通过 Resolvers 注入，纯 SVG 中文 text 轮廓化/提取文本层有风险。
7. **taffy 缺口**：float/表格/分页/外边距折叠/行内混排需自研，是最可能低估的版式工作量。
8. **体积**：host release spike 合计面（PDF+HTML+CSS+文本+布局+SVG 分开测）较大（pdf 6.98 MB、svg-vello 3.47 MB、text 1.29 MB、html-css 0.91 MB、taffy 0.61 MB），最终需 `opt-level="z"`+LTO+feature 裁剪并实测 armv7 增量。
9. **畸形输入/资源上限**：spike 仅覆盖随机字节/加密；PDF 截断/xref 损坏/超大页/EPUB 恶意 zip（zip bomb）尚未在 hayro/新引擎上断言，M1 需 fuzz/回归。
10. **E:/pdf 参考实现差异**：参考工程直接用 resvg+tiny-skia、scraper、cosmic-text 0.19、zip 2.6；本仓库锁文件为 zip 0.6、html5ever 0.27/cssparser 0.31/selectors 0.25，需按本报告版本落地以避免重复依赖。

## 7. M1 最小任务清单（先解决固定版式 EPUB / SVG）

1. **依赖落地与许可收口**：`legado-doc/Cargo.toml` 接入 §12 选型（pdf/epub 分 feature），版本对齐锁文件（vello_cpu 0.4、html5ever 0.27、cssparser 0.31、selectors 0.25、markup5ever_rcdom 0.3、roxmltree 0.21、taffy 0.17、usvg 0.51、cosmic-text 0.19 no-default）；`cargo-deny` 固化允许清单，确认 Unicode-3.0 等传递许可；不提交 `Cargo.lock` 由主线合并。
2. **API 冻结**：以 `legado-doc/src/api.rs` 为准补 `DisplayList`/`DocError` 映射；`GrayImage` 与 `legado-ipc::image::GrayImage` 转换层留在接线阶段；错误字符串保持 ASCII。
3. **gfx（vello_cpu）**：预乘 RGBA→8-bit luma 灰度合成（白底、alpha 处理）、DisplayList 最小指令（save/restore/transform/clip/fill/stroke/image/glyph-run）、页尺寸夹到 2400/16MP、1-bit 可选末端。
4. **svg**：usvg 0.51 解析 + `Resolvers` 注入设备字体，遍历 `Group/Path/Image/Text`→`vello_cpu`；路径填充/描边（fill-rule/linecap/join/dash）、渐变、clipPath、`use/symbol`、基础 `text`；文本层提取；针对 `zh-fixed-svg-page.epub` 与 Chrome 参考图跑 MAE。
5. **字体**：fontdb/cosmic-text 加载设备 CJK 字体（与现有回退路径对齐）、字体名读 OpenType name 表、LRU 字形缓存上限（按字节）；缺字回退测试。
6. **固定版式 EPUB 解析**：zip 0.6 + roxmltree 解析 container/OPF/spine/NAV/NCX、`rendition:layout=pre-paginated` 与 `<meta name=viewport>`、资源解析（相对路径、PNG/SVG/字体）；每 spine 项一页，等比适配输出尺寸。
7. **固定页 HTML/CSS 子集**：html5ever 0.27 + rcdom 建树，cssparser+selectors 选择器/级联/继承、绝对定位/尺寸/字体/对齐/行高；行内排版用 cosmic-text 度量（先不做可重排分页）；文本层/内部链接回填页码。
8. **接入开关与回归**：`epub.rs` 固定版式页按 feature/书籍开关切新渲染，保留旧位图快路径与 `html_to_text` 降级；确保现有单测/导入路径不回退。
9. **测试资产**：语料脚本与 golden 迁入可入库位置（小样本 `legado-doc/tests/fixtures` 或 `tools/doc-engine/`，确保 `.mcode-work` 不入库）；补 PDF 参考工具流程（mutool/pdftoppm 仅测试）；畸形输入/资源上限回归。
10. **基线采集（需授权）**：申请用户许可后在 210 `wt.py sync/build` 交叉编译，模拟器 + 147 采集 hayro 现行 `--pdf-bench` 耗时/峰值内存，写入本文件并定 M2 性能阈值；验证部署只动 `bin/` 且核对 `/tmp/legado-kindle-run` md5，测完恢复设备设置。
