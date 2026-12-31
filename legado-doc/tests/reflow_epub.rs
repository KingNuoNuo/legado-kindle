//! Reflowable EPUB layout/pagination tests (HTML/CSS/text layer/links/anchors).
#![cfg(feature = "epub")]
use std::io::{Cursor, Write};
use legado_doc::{DocError, DocKind, DocLayout, Document, LinkTarget, OpenOptions, ReflowOptions};

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
 <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

fn build_epub(files: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zw.start_file("mimetype", stored).unwrap();
    zw.write_all(b"application/epub+zip").unwrap();
    for (name, data) in files {
        zw.start_file(name, opt).unwrap();
        zw.write_all(&data).unwrap();
    }
    zw.finish().unwrap().into_inner()
}

fn reflow_opf(title: &str, items: &[(&str, &str, &str)], spine: &[&str]) -> String {
    let manifest: String = items.iter().map(|(id, href, mt)| format!("<item id=\"{id}\" href=\"{href}\" media-type=\"{mt}\"/>")).collect();
    let sp: String = spine.iter().map(|id| format!("<itemref idref=\"{id}\"/>")).collect();
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="uid">urn:test:{title}</dc:identifier><dc:title>{title}</dc:title><dc:creator>作者</dc:creator><dc:language>zh-CN</dc:language>
 </metadata>
 <manifest>{manifest}<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest>
 <spine toc="ncx">{sp}</spine>
</package>"#)
}

fn nav(items: &[(&str, &str)]) -> String {
    let lis: String = items.iter().map(|(href, title)| format!("<li><a href=\"{href}\">{title}</a></li>")).collect();
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
<nav epub:type="toc"><ol>{lis}</ol></nav></body></html>"#)
}

fn page_xhtml(title: &str, body: &str) -> Vec<u8> {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="zh-CN"><head><title>{title}</title>
<link rel="stylesheet" type="text/css" href="styles/book.css"/></head><body>{body}</body></html>"#).into_bytes()
}

fn check_page_bounds(page: &legado_doc::PageImage) {
    let w = page.image.width as f32;
    let h = page.image.height as f32;
    for r in &page.text_runs {
        assert!(r.rect.x >= -1.0 && r.rect.y >= -1.0, "negative run rect {:?}", r);
        assert!(r.rect.x + r.rect.width <= w + 2.0, "run overflows right: {:?} page_w={w}", r.rect);
        assert!(r.rect.y + r.rect.height <= h + 2.0, "run overflows bottom: {:?} page_h={h}", r.rect);
        assert!(!r.text.contains('\u{FFFD}'), "replacement glyph in run: {:?}", r.text);
    }
}

fn non_space_coverage(doc: &Document, chapter: usize, opts: &ReflowOptions) -> (usize, usize) {
    let text = doc.reflow_chapter_text(chapter).unwrap();
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    let n = doc.reflow_page_count(chapter, opts).unwrap();
    let mut seen = String::new();
    for p in 0..n {
        let page = doc.reflow_render_page(chapter, p, opts).unwrap();
        check_page_bounds(&page);
        for r in &page.text_runs { seen.push_str(&r.text); }
    }
    let seen_set: std::collections::HashSet<char> = seen.chars().filter(|c| !c.is_whitespace()).collect();
    let total_set: std::collections::HashSet<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let covered = total_set.intersection(&seen_set).count();
    (covered, total_set.len().max(total.min(1)))
}

#[test]
fn reflow_pagination_page_breaks_widows_and_offsets() {
    let mut body = String::from("<h1>第一章 分页测试</h1>");
    for i in 0..14 {
        body.push_str(&format!("<p>这是第 {i} 段用于验证分页、行高与首行缩进的中文正文。段落需要足够长以便自动折行并触发跨页分页逻辑。标点禁则：句号、逗号、顿号与引号“测试”。</p>"));
    }
    body.push_str("<h2 id=\"sec2\" style=\"page-break-before: always\">第二章 强制新页</h2>");
    body.push_str("<p>第二章正文，用于确认 page-break-before 强制换页以及锚点定位。</p>");
    let css = b"html, body { margin: 0; padding: 0; } body { font-size: 16px; line-height: 1.6; } p { margin: 0 0 8px; text-indent: 2em; } h1 { font-size: 24px; text-align: center; } h2 { font-size: 20px; page-break-before: always; } p { widows: 2; orphans: 2; }";
    let opf = reflow_opf("分页测试", &[("c1", "c1.xhtml", "application/xhtml+xml"), ("css", "styles/book.css", "text/css")], &["c1"]);
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/nav.xhtml", nav(&[("c1.xhtml", "第一章 分页测试")]).into_bytes()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/c1.xhtml", page_xhtml("分页", &body)),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    assert_eq!(doc.kind(), DocKind::Epub);
    assert_eq!(doc.layout(), DocLayout::Reflowable);
    assert_eq!(doc.reflow_chapter_count(), 1);
    let opts = ReflowOptions { width: 400, height: 300, margin_top: 16.0, margin_bottom: 16.0, margin_left: 16.0, margin_right: 16.0, font_size: 16.0, line_height: 1.6, ..Default::default() };
    let n = doc.reflow_page_count(0, &opts).unwrap();
    assert!(n >= 3, "expected multiple pages, got {n}");
    let (covered, total) = non_space_coverage(&doc, 0, &opts);
    assert!(covered * 100 >= total * 98, "glyph coverage {covered}/{total}");
    // h2 with page-break-before must be the first run on its page
    let mut h2_page = None;
    for p in 0..n {
        let page = doc.reflow_render_page(0, p, &opts).unwrap();
        if page.text_runs.iter().any(|r| r.text.contains("第二章 强制新页")) {
            let first = page.text_runs.iter().find(|r| !r.text.trim().is_empty()).unwrap();
            assert!(first.text.contains("第二章"), "page break failed, first run on page {p}: {:?}", first.text);
            h2_page = Some(p);
        }
    }
    assert!(h2_page.is_some());
    let anchor_page = doc.reflow_anchor_page(0, "sec2", &opts).unwrap().unwrap();
    assert_eq!(Some(anchor_page), h2_page);
    // offset -> page mapping monotonic and page start chars match runs
    let text = doc.reflow_chapter_text(0).unwrap();
    let byte_pos = text.find("第二章").unwrap_or(0);
    let off2 = text[..byte_pos].chars().count();
    let off_page = doc.reflow_page_for_offset(0, off2, &opts).unwrap();
    assert_eq!(off_page, anchor_page, "off2={off2} h2_page={h2_page:?} anchor_page={anchor_page} text_prefix={:?}", text.chars().skip(off2.saturating_sub(5)).take(12).collect::<String>());
    let mut last_page = 0;
    for p in 0..n {
        let page = doc.reflow_render_page(0, p, &opts).unwrap();
        for r in &page.text_runs {
            if r.char_len > 0 {
                let pg = doc.reflow_page_for_offset(0, r.char_start, &opts).unwrap();
                assert!(pg >= last_page || p == pg, "offset page regression");
                last_page = pg;
            }
        }
    }
    // out of range / zero viewport errors are ASCII
    let err = doc.reflow_page_count(5, &opts).unwrap_err();
    assert!(matches!(err, DocError::PageOutOfRange(_)));
    assert!(err.to_string().is_ascii());
    let tiny = ReflowOptions { width: 0, height: 0, ..opts.clone() };
    assert!(doc.reflow_page_count(0, &tiny).is_ok(), "zero viewport should clamp to minimum");
}

#[test]
fn reflow_cjk_kinsoku_line_start_and_word_wrap() {
    let body = "<p>中文测试，标点禁则。引号“测试”、顿号、句号！问号？以及英文 word wrapping 与数字 2026，确保行首不出现句号逗号等禁则标点。</p>".to_string();
    let css = b"html, body { margin: 0; padding: 0; } body { font-size: 18px; line-height: 1.6; } p { margin: 0; text-indent: 0; }";
    let opf = reflow_opf("断行测试", &[("c1", "c1.xhtml", "application/xhtml+xml"), ("css", "styles/book.css", "text/css")], &["c1"]);
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/c1.xhtml", page_xhtml("断行", &body)),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    let opts = ReflowOptions { width: 220, height: 800, margin_top: 8.0, margin_bottom: 8.0, margin_left: 8.0, margin_right: 8.0, font_size: 18.0, line_height: 1.6, indent_chars: 0, ..Default::default() };
    let n = doc.reflow_page_count(0, &opts).unwrap();
    assert!(n >= 1);
    let page = doc.reflow_render_page(0, 0, &opts).unwrap();
    assert!(page.text_runs.len() >= 3, "expected wrapped lines: {:?}", page.text_runs);
    // group runs by line y
    let mut lines: Vec<(i32, String)> = Vec::new();
    for r in &page.text_runs {
        let y = (r.rect.y * 10.0).round() as i32;
        if let Some(last) = lines.last_mut() {
            if (last.0 - y).abs() <= 4 { last.1.push_str(&r.text); continue; }
        }
        lines.push((y, r.text.clone()));
    }
    let no_start = ['，', '。', '、', '；', '：', '！', '？', '）', '》', '」', '”', '…'];
    for (_, line) in &lines {
        let trimmed = line.trim_start();
        if let Some(c) = trimmed.chars().next() {
            assert!(!no_start.contains(&c), "line starts with forbidden punctuation {c:?}: {line:?}");
        }
    }
    let joined: String = lines.iter().map(|(_, l)| l.as_str()).collect();
    assert!(joined.contains("word"), "word wrap lost text: {joined}");
}

#[test]
fn reflow_complex_layout_table_float_columns_ruby_links_anchors() {
    let css = b"html, body { margin: 0; padding: 0; } body { font-size: 17px; line-height: 1.6; } h1 { font-size: 26px; text-align: center; } .floatbox { float: left; width: 38%; border: 1px solid #555; padding: 4px; margin: 0 10px 6px 0; } .clear { clear: both; } table { width: 100%; border-collapse: collapse; } th, td { border: 1px solid #444; padding: 4px; } .cols { columns: 2; column-gap: 20px; } ruby rt { font-size: 0.55em; } .footnote { font-size: 12px; }";
    let c1 = r##"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="zh-CN"><head><title>复杂章</title><link rel="stylesheet" href="styles/book.css"/></head><body>
<h1>复杂版式<a href="c2.xhtml#fn1" id="ref1">[1]</a></h1>
<p class="lead">居中与注音：<ruby>汉字<rt>hàn zì</rt></ruby> 排版测试。</p>
<div class="floatbox">浮动说明：左侧浮动块。</div>
<p>浮动右侧正文围绕排布，包含 <code>inline code</code> 与 <a href="c2.xhtml#fn1">脚注跳转</a>，直到清除浮动。</p>
<div class="clear"></div>
<table><tr><th>列一</th><th>列二</th></tr><tr><td>中文表格</td><td>12pt</td></tr><tr><td>第二行</td><td>数值</td></tr></table>
<div class="cols"><p>多栏文本左栏：中文双栏测试。</p><p>多栏文本右栏：第二栏内容。</p></div>
</body></html>"##;
    let c2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="zh-CN"><head><title>脚注章</title><link rel="stylesheet" href="styles/book.css"/></head><body>
<h1>第二章 脚注目标</h1>
<p>正文段落。</p>
<p class="footnote" id="fn1">[1] 脚注内容：返回 <a href="c1.xhtml#ref1">正文</a>。</p>
</body></html>"#;
    let opf = reflow_opf("复杂版式", &[("c1", "c1.xhtml", "application/xhtml+xml"), ("c2", "c2.xhtml", "application/xhtml+xml"), ("css", "styles/book.css", "text/css")], &["c1", "c2"]);
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/nav.xhtml", nav(&[("c1.xhtml", "复杂版式"), ("c2.xhtml", "脚注目标")]).into_bytes()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/c1.xhtml", c1.as_bytes().to_vec()),
        ("OEBPS/c2.xhtml", c2.as_bytes().to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    assert_eq!(doc.reflow_chapter_count(), 2);
    let opts = ReflowOptions { width: 480, height: 640, margin_top: 20.0, margin_bottom: 20.0, margin_left: 20.0, margin_right: 20.0, font_size: 17.0, line_height: 1.6, ..Default::default() };
    let n = doc.reflow_page_count(0, &opts).unwrap();
    let mut all_text = String::new();
    let mut has_cross = false;
    for p in 0..n {
        let page = doc.reflow_render_page(0, p, &opts).unwrap();
        check_page_bounds(&page);
        let dark = page.image.data.iter().filter(|&&v| v < 120).count();
        assert!(dark > 500, "page {p} too empty: {dark}");
        for r in &page.text_runs { all_text.push_str(&r.text); }
        for l in &page.links {
            match &l.target {
                LinkTarget::Chapter(1, Some(a)) if a == "fn1" => has_cross = true,
                _ => {}
            }
        }
    }
    assert!(all_text.contains("浮动说明"), "float text missing: {all_text}");
    assert!(all_text.contains("中文表格"), "table text missing");
    assert!(all_text.contains("多栏文本左栏") && all_text.contains("多栏文本右栏"), "columns text missing");
    assert!(all_text.contains("汉字"), "ruby base missing");
    assert!(has_cross, "cross-chapter footnote link missing");
    // chapter 2 anchor page and reverse link
    let fn_page = doc.reflow_anchor_page(1, "fn1", &opts).unwrap();
    assert!(fn_page.is_some());
    let page2 = doc.reflow_render_page(1, 0, &opts).unwrap();
    let mut back = false;
    for l in &page2.links {
        if let LinkTarget::Chapter(0, Some(a)) = &l.target { if a == "ref1" { back = true; } }
    }
    assert!(back, "back link missing: {:?}", page2.links);
    // offset mapping to footnote char
    let text2 = doc.reflow_chapter_text(1).unwrap();
    let off = text2.find("脚注内容").unwrap();
    assert_eq!(doc.reflow_page_for_offset(1, off, &opts).unwrap(), fn_page.unwrap());
}

#[test]
fn reflow_vertical_and_embedded_font_render() {
    let font = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../legado-kindle-rs/assets/test-font.ttf"));
    let css = b"@font-face { font-family: \"EmbedFont\"; src: url(\"../fonts/test.ttf\") format(\"truetype\"); } html, body { margin: 0; padding: 0; } body { font-family: \"EmbedFont\", serif; font-size: 20px; } .v { writing-mode: vertical-rl; height: 600px; }";
    let c1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="zh-CN"><head><title>竖排与字体</title><link rel="stylesheet" href="styles/book.css"/></head><body>
<h1>Embedded Font 12345</h1>
<div class="v"><p>竖排中文正文，从右向左阅读。</p></div>
</body></html>"#;
    let opf = reflow_opf("竖排字体", &[("c1", "c1.xhtml", "application/xhtml+xml"), ("css", "styles/book.css", "text/css"), ("font", "fonts/test.ttf", "font/ttf")], &["c1"]);
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/fonts/test.ttf", font.to_vec()),
        ("OEBPS/c1.xhtml", c1.as_bytes().to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    let opts = ReflowOptions { width: 600, height: 800, font_size: 20.0, ..Default::default() };
    let n = doc.reflow_page_count(0, &opts).unwrap();
    assert!(n >= 1);
    let page = doc.reflow_render_page(0, 0, &opts).unwrap();
    check_page_bounds(&page);
    let dark = page.image.data.iter().filter(|&&v| v < 120).count();
    assert!(dark > 200, "dark={dark}");
    let mut runs: Vec<_> = page.text_runs.iter().collect();
    assert!(runs.iter().any(|r| r.text.contains("Embedded Font")), "font text missing");
    // vertical block: same x column for consecutive chars, columns moving left
    let v_runs: Vec<_> = runs.iter().filter(|r| r.rect.x > 300.0 && r.rect.width <= 40.0).collect();
    assert!(v_runs.len() >= 3, "vertical runs missing: {runs:?}");
    let first_x = v_runs[0].rect.x;
    assert!(v_runs[1].rect.x == first_x && v_runs[1].rect.y > v_runs[0].rect.y, "vertical stacking failed");
    let _ = &mut runs;
}

#[test]
fn reflow_malformed_css_html_and_errors_are_safe() {
    let css = b"@media ??? { p { color: } } p { color: ; font-size: ???; } .x > > > { margin: -999999px } div { width: calc(100% + ???); }";
    let c1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>畸形</title><link rel="stylesheet" href="styles/bad.css"/></head><body>
<div><p>未闭合段落<b>加粗<i>斜体</b>交叉
<table><tr><td>无关闭表格
<style>p { color: #zzzzzz; }</style>
<p>正常段落，继续渲染。</p></div></body></html>"#;
    let opf = reflow_opf("畸形输入", &[("c1", "c1.xhtml", "application/xhtml+xml"), ("css", "styles/bad.css", "text/css")], &["c1"]);
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/styles/bad.css", css.to_vec()),
        ("OEBPS/c1.xhtml", c1.as_bytes().to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    let opts = ReflowOptions::default();
    let n = doc.reflow_page_count(0, &opts).unwrap();
    assert!(n >= 1);
    let page = doc.reflow_render_page(0, 0, &opts).unwrap();
    check_page_bounds(&page);
    let err = doc.reflow_render_page(0, 99, &opts).unwrap_err();
    assert!(matches!(err, DocError::PageOutOfRange(99)));
    assert!(err.to_string().is_ascii());
    let bad = Document::open_bytes(b"PK\x03\x04broken".to_vec(), &OpenOptions::default()).unwrap_err();
    assert!(bad.to_string().is_ascii());
    // deeply nested markup must not stack overflow
    let mut deep = String::new();
    for _ in 0..300 { deep.push_str("<div>"); }
    deep.push_str("深层嵌套文本");
    for _ in 0..300 { deep.push_str("</div>"); }
    let opf2 = reflow_opf("深层", &[("c1", "c1.xhtml", "application/xhtml+xml")], &["c1"]);
    let epub2 = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf2.into_bytes()),
        ("OEBPS/c1.xhtml", page_xhtml("深层", &deep)),
    ]);
    let doc2 = Document::open_bytes(epub2, &OpenOptions::default()).unwrap();
    let _ = doc2.reflow_page_count(0, &opts);
}

#[test]
fn reflow_inline_block_relative_transform_overflow_table_fixed_background_pre() {
    let mut png = Vec::new();
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]));
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let css = br#"
html, body { margin: 0; padding: 0; }
body { font-size: 16px; line-height: 1.6; }
.ib { display: inline-block; width: 110px; height: 44px; border: 1px solid #000; padding: 2px; vertical-align: middle; }
.rel { position: relative; left: 20px; top: 5px; }
.tr { transform: translate(30px, 4px); }
.rot { transform: rotate(90deg); }
.ov { page-break-before: always; width: 100px; height: 30px; overflow: hidden; }
.ov .wide { width: 400px; height: 30px; background: #000; }
.bg { background-image: url('../images/dot.png'); height: 30px; }
.fixed { table-layout: fixed; width: 240px; }
.fixed td { width: 120px; padding: 2px; border: 1px solid #333; }
.nw { width: 100px; white-space: nowrap; }
"#;
    let body = r#"<p>基准</p>
<p class="rel">相对偏移</p>
<p class="tr">变换偏移</p>
<p class="rot">旋转文字</p>
<p><span class="ib">甲乙<br/>丙丁</span>行内块右侧</p>
<div class="bg"></div>
<pre>预格式一
预格式二</pre>
<table class="fixed"><tr><td>固定一</td><td>固定二</td></tr></table>
<div class="nw">ABCDEFGHIJKLMNOPQRSTUVWXYZ</div>
<div class="ov"><div class="wide"></div></div>"#;
    let opf = reflow_opf(
        "扩展属性",
        &[("c1", "c1.xhtml", "application/xhtml+xml"), ("css", "styles/book.css", "text/css"), ("img", "images/dot.png", "image/png")],
        &["c1"],
    );
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/images/dot.png", png),
        ("OEBPS/c1.xhtml", page_xhtml("扩展", body)),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    let opts = ReflowOptions {
        width: 480, height: 520, margin_top: 20.0, margin_bottom: 20.0,
        margin_left: 20.0, margin_right: 20.0, font_size: 16.0, line_height: 1.6,
        ..Default::default()
    };
    let n = doc.reflow_page_count(0, &opts).unwrap();
    assert!(n >= 2, "expected >=2 pages, got {n}");
    let mut text = String::new();
    let mut run_pos: std::collections::HashMap<String, (f32, f32, f32)> = std::collections::HashMap::new();
    for p in 0..n {
        let page = doc.reflow_render_page(0, p, &opts).unwrap();
        for r in &page.text_runs {
            text.push_str(&r.text);
            for key in ["基准", "相对偏移", "变换偏移", "甲乙", "丙丁", "行内块右侧", "预格式一", "预格式二", "固定一", "固定二", "旋转文字", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"] {
                if r.text.contains(key) && !run_pos.contains_key(key) {
                    run_pos.insert(key.to_string(), (r.rect.x, r.rect.y, r.rect.width));
                }
            }
        }
    }
    for key in ["基准", "相对偏移", "变换偏移", "甲乙", "丙丁", "行内块右侧", "预格式一", "预格式二", "固定一", "固定二", "旋转文字", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"] {
        assert!(run_pos.contains_key(key), "missing run {key}: {text}");
    }
    let base = run_pos["基准"];
    let rel = run_pos["相对偏移"];
    assert!((rel.0 - base.0 - 20.0).abs() < 3.0, "relative offset x base={} rel={}", base.0, rel.0);
    let tr = run_pos["变换偏移"];
    assert!((tr.0 - base.0 - 30.0).abs() < 3.0, "transform translate x base={} tr={}", base.0, tr.0);
    let ib_left = run_pos["甲乙"];
    let ib_right = run_pos["行内块右侧"];
    assert!(ib_right.0 > ib_left.0 + 90.0, "inline-block width not reserved: left={} right={}", ib_left.0, ib_right.0);
    let pre1 = run_pos["预格式一"];
    let pre2 = run_pos["预格式二"];
    assert!((pre2.1 - pre1.1).abs() > 10.0, "pre newline did not break line");
    let c1 = run_pos["固定一"];
    let c2 = run_pos["固定二"];
    assert!(c2.0 - c1.0 > 90.0, "fixed table column width not applied: {} {}", c1.0, c2.0);
    let nw = run_pos["ABCDEFGHIJKLMNOPQRSTUVWXYZ"];
    assert!(nw.2 > 100.0, "white-space: nowrap did not stay on one line: width={}", nw.2);
    // The overflow-hidden block starts on a fresh page; its 400px black child must be clipped to 100px.
    let last = doc.reflow_render_page(0, n - 1, &opts).unwrap();
    check_page_bounds(&last);
    let w = last.image.width as usize;
    let mut dark_right = 0usize;
    for y in 0..last.image.height as usize {
        for x in 140..w {
            if last.image.data[y * w + x] < 64 { dark_right += 1; }
        }
    }
    assert_eq!(dark_right, 0, "overflow content leaked outside clip box: {dark_right} dark pixels");
    let dark_clip = last.image.data.iter().filter(|&&v| v < 64).count();
    assert!(dark_clip > 200, "clipped black bar missing: {dark_clip}");
    // Non-rasterized text/link layer APIs agree with rendered PageImage.
    let page0 = doc.reflow_render_page(0, 0, &opts).unwrap();
    let runs0 = doc.reflow_page_text_runs(0, 0, &opts).unwrap();
    assert_eq!(runs0.len(), page0.text_runs.len());
    let links0 = doc.reflow_page_links(0, 0, &opts).unwrap();
    assert_eq!(links0.len(), page0.links.len());
    if let Some(r) = runs0.first() {
        let hit = doc.reflow_hit_test(0, 0, r.rect.x + 1.0, r.rect.y + r.rect.height / 2.0, &opts).unwrap();
        assert_eq!(hit, Some(r.char_start));
    }
}
