//! Integration tests for fixed-layout EPUB and SVG page rendering.
#![cfg(feature = "epub")]
use std::io::{Cursor, Write};
use legado_doc::{DocError, DocKind, DocLayout, Document, Fit, LinkTarget, OpenOptions, RenderRequest};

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

fn fixed_opf(title: &str, items: &[(&str, &str, &str, &str)], spine: &[&str], viewport: &str) -> String {
    let mut manifest = String::new();
    for (id, href, mt, props) in items {
        manifest.push_str(&format!("<item id=\"{}\" href=\"{}\" media-type=\"{}\"{} />\n",
            id, href, mt, if props.is_empty() { String::new() } else { format!(" properties=\"{}\"", props) }));
    }
    let mut spine_xml = String::new();
    for id in spine { spine_xml.push_str(&format!("<itemref idref=\"{}\"/>", id)); }
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="uid">urn:test:{title}</dc:identifier><dc:title>{title}</dc:title><dc:creator>作者</dc:creator><dc:language>zh-CN</dc:language>
  <meta property="rendition:layout">pre-paginated</meta><meta property="rendition:viewport">{viewport}</meta>
 </metadata>
 <manifest>{manifest}<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest>
 <spine toc="ncx">{spine_xml}</spine>
</package>"#)
}

fn png_bytes(w: u32, h: u32, dark: bool) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        if dark { image::Rgb([20 + (x % 40) as u8, 20 + (y % 40) as u8, 30]) } else { image::Rgb([240, 240, 240]) }
    });
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

fn render(doc: &Document, page: usize, w: u32, h: u32, fit: Fit) -> legado_doc::PageImage {
    let req = RenderRequest { page, width: w, height: h, fit, include_text: true, include_links: true, crop: None };
    doc.render_page(&req).expect("render page")
}

#[test]
fn xhtml_absolute_layout_pages_outline_and_links() {
    let css = b"html, body { margin: 0; padding: 0; }\n.box { position: absolute; left: 40px; top: 50px; width: 220px; height: 90px; background-color: #333; }\n.title { position: absolute; left: 40px; top: 180px; width: 520px; font-size: 28px; font-weight: bold; }\n";
    let p1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>P1</title>
<meta name="viewport" content="width=600, height=800"/><link rel="stylesheet" href="styles/book.css"/></head>
<body><div class="box"></div><div class="title">Hello Fixed Page 固定版式</div>
<div style="position:absolute;left:40px;top:320px;width:300px;height:40px;background:#888;transform:translate(10px,5px)"></div>
</body></html>"#;
    let p2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>P2</title>
<meta name="viewport" content="width=600, height=800"/><link rel="stylesheet" href="styles/book.css"/></head>
<body><div style="position:absolute;left:40px;top:60px;width:520px;font-size:18px;">
<a href="p1.xhtml">返回第一页</a> / <a href="https://example.com/doc">external</a></div></body></html>"#;
    let nav = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
<nav epub:type="toc"><ol><li><a href="p1.xhtml">第一页</a></li><li><a href="p2.xhtml">第二页</a></li></ol></nav></body></html>"#;
    let opf = fixed_opf("固定版式测试书",
        &[("p1", "p1.xhtml", "application/xhtml+xml", ""),
          ("p2", "p2.xhtml", "application/xhtml+xml", ""),
          ("css", "styles/book.css", "text/css", "")],
        &["p1", "p2"], "600 800");
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/nav.xhtml", nav.as_bytes().to_vec()),
        ("OEBPS/styles/book.css", css.to_vec()),
        ("OEBPS/p1.xhtml", p1.as_bytes().to_vec()),
        ("OEBPS/p2.xhtml", p2.as_bytes().to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).expect("open epubs");
    assert_eq!(doc.kind(), DocKind::Epub);
    assert_eq!(doc.layout(), DocLayout::Fixed);
    assert!(doc.is_fixed_layout());
    assert_eq!(doc.title(), "固定版式测试书");
    assert_eq!(doc.authors(), &["作者".to_string()][..]);
    assert_eq!(doc.page_count(), 2);
    let info = doc.page_info(0).unwrap();
    assert_eq!((info.width_pt, info.height_pt), (600.0, 800.0));
    let outline = doc.outline();
    assert_eq!(outline.len(), 2);
    assert_eq!(outline[0].page, Some(0));
    assert_eq!(outline[1].title, "第二页");

    let page0 = render(&doc, 0, 600, 800, Fit::Contain);
    assert_eq!((page0.image.width, page0.image.height), (600, 800));
    assert_eq!(page0.image.data.len(), 600 * 800);
    let dark0 = page0.image.data.iter().filter(|&&v| v < 100).count();
    assert!(dark0 > 1000, "dark pixels: {dark0}");
    assert!(page0.text_runs.iter().any(|r| r.text.contains("Hello Fixed Page")), "runs: {:?}", page0.text_runs);

    // letterbox: square output on 600x800 page keeps white bars top/bottom
    let sq = render(&doc, 0, 300, 300, Fit::Contain);
    assert_eq!((sq.image.width, sq.image.height), (300, 300));
    // portrait 600x800 into square 300x300: side bars (left 25px area) are white
    for y in 0..300usize {
        for x in 0..20usize {
            assert_eq!(sq.image.data[y * 300 + x], 255, "letterbox at ({x},{y}) should be white");
        }
    }
    assert!(sq.image.data.iter().filter(|&&v| v < 100).count() > 100);
    let stretch = render(&doc, 0, 300, 300, Fit::Stretch);
    assert!(stretch.image.data.iter().filter(|&&v| v < 100).count() > 100);

    let page1 = render(&doc, 1, 600, 800, Fit::Contain);
    let mut has_internal = false;
    let mut has_uri = false;
    for l in &page1.links {
        match &l.target {
            LinkTarget::Page(0) => has_internal = true,
            LinkTarget::Uri(u) if u == "https://example.com/doc" => has_uri = true,
            _ => {}
        }
    }
    assert!(has_internal && has_uri, "links: {:?}", page1.links);
    assert!(page1.links.iter().all(|l| !l.rect.is_empty()));

    // out of range and zero dimensions produce ASCII errors
    let err = doc.render_page(&RenderRequest::for_page(9, 100, 100)).unwrap_err();
    assert!(matches!(err, DocError::PageOutOfRange(9)));
    assert!(err.to_string().is_ascii());
    let err0 = doc.render_page(&RenderRequest::for_page(0, 0, 100)).unwrap_err();
    assert!(matches!(err0, DocError::Limit(_)));
    let req = RenderRequest::for_page(0, 7000, 5000);
    assert_eq!(req.clamped().unwrap(), (2400, 2400));
}

#[test]
fn svg_pure_vector_wrapper_image_and_standalone_pages() {
    let svg_inline = r##"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>svg</title><meta name="viewport" content="width=600, height=800"/></head>
<body style="margin:0;padding:0">
<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800" viewBox="0 0 600 800">
<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#111"/><stop offset="1" stop-color="#777"/></linearGradient>
<clipPath id="c"><rect x="30" y="30" width="540" height="740"/></clipPath></defs>
<rect width="600" height="800" fill="url(#g)"/><g clip-path="url(#c)"><circle cx="180" cy="300" r="80" fill="#fff"/>
<path d="M100 600 C200 450 400 700 500 500" fill="none" stroke="#000" stroke-width="8"/>
<text x="300" y="180" font-size="36" text-anchor="middle" fill="#fff">矢量页</text></g></svg>
</body></html>"##;
    let wrapper_html = r##"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>wrap</title><meta name="viewport" content="width=600, height=800"/></head>
<body style="margin:0;padding:0">
<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800" viewBox="0 0 600 800">
<image href="../images/photo.png" x="0" y="0" width="600" height="800"/></svg>
</body></html>"##;
    let standalone_svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800" viewBox="0 0 600 800">
<rect width="600" height="800" fill="#fff"/><rect x="50" y="50" width="500" height="700" fill="none" stroke="#222" stroke-width="4"/>
<path d="M100 650 L300 150 L500 650 Z" fill="#333"/></svg>"##;
    let wrapper_svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800" viewBox="0 0 600 800">
<image href="../images/photo.png" width="600" height="800"/></svg>"##;
    let opf = fixed_opf("SVG 测试书",
        &[("p1", "text/p1.xhtml", "application/xhtml+xml", ""),
          ("p2", "text/p2.xhtml", "application/xhtml+xml", ""),
          ("p3", "pages/p3.svg", "image/svg+xml", ""),
          ("p4", "pages/p4.svg", "image/svg+xml", ""),
          ("img", "images/photo.png", "image/png", "")],
        &["p1", "p2", "p3", "p4"], "600 800");
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/text/p1.xhtml", svg_inline.as_bytes().to_vec()),
        ("OEBPS/text/p2.xhtml", wrapper_html.as_bytes().to_vec()),
        ("OEBPS/pages/p3.svg", standalone_svg.as_bytes().to_vec()),
        ("OEBPS/pages/p4.svg", wrapper_svg.as_bytes().to_vec()),
        ("OEBPS/images/photo.png", png_bytes(120, 160, true)),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).expect("open svg epub");
    assert_eq!(doc.page_count(), 4);
    assert_eq!(doc.page_info(2).unwrap().width_pt, 600.0);
    for i in 0..4 {
        let page = render(&doc, i, 600, 800, Fit::Contain);
        let dark = page.image.data.iter().filter(|&&v| v < 120).count();
        assert!(dark > 2000, "page {i} dark={dark}");
    }
    let page0 = render(&doc, 0, 600, 800, Fit::Contain);
    assert!(page0.text_runs.iter().any(|r| r.text.contains("矢量页")), "svg runs: {:?}", page0.text_runs);
    let page1 = render(&doc, 1, 600, 800, Fit::Contain);
    let dark1 = page1.image.data.iter().filter(|&&v| v < 120).count();
    assert!(dark1 > 1000, "embedded image page dark={dark1}");
}

#[test]
fn embedded_font_fixed_page_renders() {
    let font = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../legado-kindle-rs/assets/test-font.ttf"));
    let css = b"@font-face { font-family: \"EmbedFont\"; src: url(\"../fonts/test.ttf\") format(\"truetype\"); }\nhtml, body { margin: 0; }\n.txt { position: absolute; left: 30px; top: 50px; width: 540px; font-family: \"EmbedFont\", serif; font-size: 28px; }\n";
    let page = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>font</title><meta name="viewport" content="width=600, height=800"/>
<link rel="stylesheet" href="styles/font.css"/></head>
<body><div class="txt">Embedded Font 12345</div></body></html>"#;
    let opf = fixed_opf("内嵌字体固定页",
        &[("p1", "p1.xhtml", "application/xhtml+xml", ""),
          ("css", "styles/font.css", "text/css", ""),
          ("font", "fonts/test.ttf", "font/ttf", "")],
        &["p1"], "600 800");
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", opf.into_bytes()),
        ("OEBPS/p1.xhtml", page.as_bytes().to_vec()),
        ("OEBPS/styles/font.css", css.to_vec()),
        ("OEBPS/fonts/test.ttf", font.to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).expect("open embedded font epub");
    let page = render(&doc, 0, 600, 800, Fit::Contain);
    let dark = page.image.data.iter().filter(|&&v| v < 100).count();
    assert!(dark > 80, "dark={dark}");
    assert!(page.text_runs.iter().any(|r| r.text.contains("Embedded Font")), "runs: {:?}", page.text_runs);
}

#[test]
fn reflow_epub_and_malformed_inputs_fail_cleanly() {
    let reflow_opf = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>可重排</dc:title></metadata>
 <manifest><item id="p1" href="p1.xhtml" media-type="application/xhtml+xml"/></manifest>
 <spine><itemref idref="p1"/></spine></package>"#;
    let epub = build_epub(vec![
        ("META-INF/container.xml", CONTAINER.as_bytes().to_vec()),
        ("OEBPS/content.opf", reflow_opf.as_bytes().to_vec()),
        ("OEBPS/p1.xhtml", b"<html><body><p>text</p></body></html>".to_vec()),
    ]);
    let doc = Document::open_bytes(epub, &OpenOptions::default()).unwrap();
    assert_eq!(doc.layout(), DocLayout::Reflowable);
    assert_eq!(doc.page_count(), 0);
    let err = doc.render_page(&RenderRequest::for_page(0, 600, 800)).unwrap_err();
    assert!(matches!(err, DocError::Unsupported(_)));
    assert!(err.to_string().is_ascii());

    let bad = Document::open_bytes(b"PK\x03\x04broken".to_vec(), &OpenOptions::default());
    assert!(bad.is_err());
    assert!(bad.err().unwrap().to_string().is_ascii());
    let missing = build_epub(vec![("readme.txt", b"no container".to_vec())]);
    let err = Document::open_bytes(missing, &OpenOptions::default()).unwrap_err();
    assert!(matches!(err, DocError::InvalidFormat(_)));
    assert!(err.to_string().is_ascii());
    let empty = Document::open_bytes(Vec::new(), &OpenOptions::default()).unwrap_err();
    assert!(matches!(empty, DocError::InvalidFormat(_)));
    let garbage = Document::open_bytes(b"not a document".to_vec(), &OpenOptions::default()).unwrap_err();
    assert!(garbage.to_string().is_ascii());
}
