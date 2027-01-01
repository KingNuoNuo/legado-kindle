//! PDF backend tests: rendering, text layer, links, outline, password handling,
//! malformed inputs and resource limits.
#![cfg(feature = "pdf")]

use legado_doc::{
    DocError, DocKind, Document, Fit, LinkTarget, OpenOptions, RenderRequest, MAX_RENDER_SIDE,
};


#[test]
fn pdf_reflow_rasterizes_vector_table_and_keeps_search_text() {
    let doc = Document::open_bytes(table_pdf(), &OpenOptions::default()).unwrap();
    // 重排：表格内文字并入位图块，不再输出为可重排文字；表外文字保留
    let (runs, imgs) = doc.pdf_page_reflow(0).unwrap();
    let joined: String = runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
    assert!(joined.contains("OutsideText"), "outside text missing: {joined:?}");
    assert!(!joined.contains("TableCellText"), "table text should be rasterized: {joined:?}");
    assert_eq!(imgs.len(), 1, "table block count");
    assert!(imgs[0].width >= 600 && imgs[0].height >= 150, "table block size {}x{}", imgs[0].width, imgs[0].height);
    assert!(imgs[0].gray.iter().any(|&p| p < 100), "table bitmap should have ink");
    // 整页搜索文本：不剔除表格区域，表格内文字仍可被搜索到
    let full = doc.pdf_page_text_runs(0).unwrap();
    let full_text: String = full.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
    assert!(full_text.contains("TableCellText"), "search text lost table text: {full_text:?}");
    assert!(full_text.contains("OutsideText"), "search text lost outside text: {full_text:?}");
}

fn table_pdf() -> Vec<u8> {
    let mut content = String::new();
    content.push_str("0 0 0 RG 0.5 w\n");
    for i in 0..6 {
        let y = 420 + i * 20;
        content.push_str(&format!("72 {} m 500 {} l S\n", y, y));
    }
    for i in 0..6 {
        let x = 72 + i * 84;
        content.push_str(&format!("{} 420 m {} 520 l S\n", x, x));
    }
    content.push_str("BT /F1 12 Tf 160 460 Td (TableCellText) Tj ET\n");
    content.push_str("BT /F1 16 Tf 160 640 Td (OutsideText) Tj ET\n");
    let content = content.into_bytes();
    let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
    objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    objs.push((2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()));
    objs.push((3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec()));
    objs.push((4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(&content);
    stream.extend_from_slice(b"\nendstream");
    objs.push((5, stream));
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = [0usize; 6];
    for (n, body) in &objs {
        offs[*n] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for n in 1..=5 {
        out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", xref).as_bytes());
    out
}

#[test]
fn pdf_page_text_runs_extract() {
    let doc = Document::open_bytes(tiny_pdf(), &OpenOptions { password: None, font_dir: None, font_file: None }).unwrap();
    let runs = doc.pdf_page_text_runs(0).unwrap();
    for r in &runs { eprintln!("RUN text={:?} rect=({:.2},{:.2},{:.2},{:.2}) fs={:.2}", r.text, r.rect.x, r.rect.y, r.rect.width, r.rect.height, r.font_size); }
    let all: String = runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
    assert!(all.contains("Hello PDF 123"), "text={:?}", all);
}


#[cfg(feature = "epub")]
#[test]
fn pdf_reflow_img_link_debug() {
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.decode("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").unwrap();
    let doc = Document::open_bytes(data, &OpenOptions { password: None, font_dir: None, font_file: None }).unwrap();
    let runs = doc.pdf_page_text_runs(0).unwrap();
    for r in &runs { eprintln!("T {:?} rect=({:.1},{:.1},{:.1},{:.1}) fs={:.1}", r.text, r.rect.x, r.rect.y, r.rect.width, r.rect.height, r.font_size); }
    let links = doc.pdf_page_links(0).unwrap();
    for l in &links { eprintln!("L rect=({:.1},{:.1},{:.1},{:.1}) target={:?}", l.rect.x, l.rect.y, l.rect.width, l.rect.height, l.target); }
    let (_, imgs) = doc.pdf_page_reflow(0).unwrap();
    for im in &imgs { eprintln!("I rect=({:.1},{:.1},{:.1},{:.1}) {}x{}", im.rect.x, im.rect.y, im.rect.width, im.rect.height, im.width, im.height); }
    assert_eq!(links.len(), 1, "links={:?}", links.len());
    assert_eq!(imgs.len(), 1, "imgs={:?}", imgs.len());
    let req = RenderRequest { page: 0, width: 595, height: 842, fit: Fit::Contain, include_text: true, include_links: false, crop: None };
    let pi = doc.render_page(&req).unwrap();
    let heading = pi.text_runs.iter().find(|r| r.text.contains("First page")).expect("heading run");
    eprintln!("R heading rect=({:.1},{:.1},{:.1},{:.1}) fs={:.1}", heading.rect.x, heading.rect.y, heading.rect.width, heading.rect.height, heading.font_size);
    assert!(heading.rect.y < 200.0, "text run y should be top-down: {:?}", heading.rect);
}

fn tiny_pdf() -> Vec<u8> {
    let content = b"BT /F1 24 Tf 72 700 Td (Hello PDF 123) Tj ET";
    let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
    objs.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    objs.push((2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()));
    objs.push((3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec()));
    objs.push((4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"\nendstream");
    objs.push((5, stream));
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = [0usize; 6];
    for (n, body) in &objs {
        offs[*n] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for n in 1..=5 {
        out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", xref).as_bytes());
    out
}

fn outline_pdf() -> Vec<u8> {
    let content = b"BT /F1 20 Tf 72 700 Td (Page) Tj ET";
    let mut objs: Vec<(usize, Vec<u8>)> = Vec::new();
    objs.push((1, b"<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_vec()));
    objs.push((2, b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec()));
    let page = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 7 0 R >>".to_vec();
    objs.push((3, page.clone()));
    objs.push((4, page));
    objs.push((5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec()));
    objs.push((6, b"<< /Type /Outlines /First 9 0 R /Last 10 0 R /Count 2 >>".to_vec()));
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"\nendstream");
    objs.push((7, stream));
    objs.push((9, b"<< /Title <FEFF7B2C4E007AE0> /Parent 6 0 R /Dest [3 0 R /Fit] /Next 10 0 R >>".to_vec()));
    objs.push((10, b"<< /Title <FEFF7B2C4E8C7AE0> /Parent 6 0 R /Prev 9 0 R /A << /S /GoTo /D [4 0 R /XYZ 0 842 0] >> >>".to_vec()));
    let max_obj = 10usize;
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![0usize; max_obj + 1];
    for (n, body) in &objs {
        offs[*n] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", n).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", max_obj + 1).as_bytes());
    for n in 1..=max_obj {
        if offs[n] == 0 {
            out.extend_from_slice(b"0000000000 65535 f \n");
        } else {
            out.extend_from_slice(format!("{:010} 00000 n \n", offs[n]).as_bytes());
        }
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", max_obj + 1, xref).as_bytes());
    out
}

fn render(doc: &Document, page: usize, w: u32, h: u32) -> legado_doc::PageImage {
    doc.render_page(&RenderRequest::for_page(page, w, h)).expect("render page")
}

#[test]
fn pdf_render_text_layer_and_limits() {
    let doc = Document::open_bytes(tiny_pdf(), &OpenOptions::default()).unwrap();
    assert_eq!(doc.kind(), DocKind::Pdf);
    assert_eq!(doc.page_count(), 1);
    let info = doc.page_info(0).unwrap();
    assert!((info.width_pt - 595.0).abs() < 1.0);
    assert!((info.height_pt - 842.0).abs() < 1.0);
    let page = render(&doc, 0, 595, 842);
    assert_eq!(page.image.width, 595);
    assert_eq!(page.image.height, 842);
    assert!(page.image.data.iter().any(|&p| p < 128), "page must contain ink");
    let text: String = page.text_runs.iter().map(|r| r.text.as_str()).collect();
    assert!(text.contains("Hello PDF 123"), "text layer: {text:?}");
    for r in &page.text_runs {
        assert!(r.rect.x >= -1.0 && r.rect.y >= -1.0, "run out of page: {:?}", r);
        assert!(r.rect.x + r.rect.width <= 596.0 && r.rect.y + r.rect.height <= 843.0);
    }
    // Out of range / oversized requests return unified errors.
    let req = RenderRequest::for_page(1, 100, 100);
    assert!(matches!(doc.render_page(&req), Err(DocError::PageOutOfRange(1))));
    let req = RenderRequest::for_page(0, MAX_RENDER_SIDE * 2, MAX_RENDER_SIDE * 2);
    let page = doc.render_page(&req).unwrap();
    assert!(page.image.width <= MAX_RENDER_SIDE && page.image.height <= MAX_RENDER_SIDE);
}

#[test]
fn pdf_outline_is_nested_and_utf16_decoded() {
    let doc = Document::open_bytes(outline_pdf(), &OpenOptions::default()).unwrap();
    assert_eq!(doc.page_count(), 2);
    let outline = doc.outline();
    assert_eq!(outline.len(), 2);
    assert_eq!(outline[0].title, "第一章");
    assert_eq!(outline[0].page, Some(0));
    assert_eq!(outline[1].title, "第二章");
    assert_eq!(outline[1].page, Some(1));
}

#[test]
fn pdf_malformed_inputs_fail_cleanly_with_ascii() {
    for data in [
        b"%PDF-1.7\n".to_vec(),
        b"%PDF-1.4\n1 0 obj\n<<".to_vec(),
        vec![0u8; 64],
    ] {
        match Document::open_bytes(data, &OpenOptions::default()) {
            Ok(doc) => {
                let r = doc.render_page(&RenderRequest::for_page(0, 300, 300));
                if let Err(e) = r {
                    assert!(e.to_string().is_ascii(), "non-ascii error: {e}");
                }
            }
            Err(e) => assert!(e.to_string().is_ascii(), "non-ascii error: {e}"),
        }
    }
}

#[test]
fn pdf_crop_renders_subregion() {
    let doc = Document::open_bytes(tiny_pdf(), &OpenOptions::default()).unwrap();
    let mut req = RenderRequest::for_page(0, 400, 400);
    req.crop = Some(legado_doc::RectF::new(0.0, 0.0, 0.5, 0.5));
    let page = doc.render_page(&req).unwrap();
    assert!(page.image.width <= 400 && page.image.height <= 400);
    assert!(page.image.width < 400 || page.image.height < 400, "crop should fit requested box");
    assert!(page.image.data.iter().any(|&p| p < 128) || page.image.data.iter().all(|&p| p == 255));
}

#[test]
fn pdf_corpus_regression_when_available() {
    let dir = std::path::Path::new("../.mcode-work/doc-corpus/files");
    if !dir.is_dir() {
        eprintln!("corpus directory missing; skipping corpus regression");
        return;
    }
    // Normal Chinese text PDF.
    let data = std::fs::read(dir.join("zh-normal-text.pdf")).unwrap();
    let doc = Document::open_bytes(data, &OpenOptions::default()).unwrap();
    assert_eq!(doc.page_count(), 1);
    let page = render(&doc, 0, 900, 1200);
    assert!(page.image.data.iter().any(|&p| p < 128));
    let text: String = page.text_runs.iter().map(|r| r.text.as_str()).collect();
    assert!(!text.trim().is_empty(), "zh-normal-text must expose a text layer");

    // Encrypted RC4 PDF: no password -> PasswordRequired, wrong -> InvalidPassword, reader -> opens.
    let enc = std::fs::read(dir.join("zh-encrypted-rc4.pdf")).unwrap();
    let err = Document::open_bytes(enc.clone(), &OpenOptions::default()).unwrap_err();
    assert!(matches!(err, DocError::PasswordRequired), "got {err:?}");
    assert!(err.to_string().is_ascii());
    let wrong = OpenOptions { password: Some("wrong".to_string()), ..Default::default() };
    let err = Document::open_bytes(enc.clone(), &wrong).unwrap_err();
    assert!(matches!(err, DocError::InvalidPassword), "got {err:?}");
    let ok = OpenOptions { password: Some("reader".to_string()), ..Default::default() };
    let doc = Document::open_bytes(enc, &ok).unwrap();
    assert!(doc.page_count() >= 1);
    let page = render(&doc, 0, 900, 1200);
    assert!(page.image.data.iter().any(|&p| p < 128));

    // Annotations: URI link must surface in PageImage.links.
    let ann = std::fs::read(dir.join("zh-annotations.pdf")).unwrap();
    let doc = Document::open_bytes(ann, &OpenOptions::default()).unwrap();
    let page = render(&doc, 0, 900, 1200);
    assert!(page.image.data.iter().any(|&p| p < 128));
    assert!(page.links.iter().any(|l| matches!(&l.target, LinkTarget::Uri(u) if u.starts_with("http"))),
        "links: {:?}", page.links);

    // AcroForm: widget appearance stream renders without panic.
    let form = std::fs::read(dir.join("zh-acroform.pdf")).unwrap();
    let doc = Document::open_bytes(form, &OpenOptions::default()).unwrap();
    assert_eq!(doc.page_count(), 1);
    let page = render(&doc, 0, 900, 1200);
    assert!(page.image.data.iter().any(|&p| p < 128));

    // Scanned PDF (no text layer) renders.
    let scanned = std::fs::read(dir.join("zh-scanned.pdf")).unwrap();
    let doc = Document::open_bytes(scanned, &OpenOptions::default()).unwrap();
    assert_eq!(doc.page_count(), 2);
    let page = render(&doc, 0, 600, 800);
    assert!(page.image.data.iter().any(|&p| p < 128));

    // Malformed samples never panic and only return ASCII errors.
    for name in ["malformed-truncated.pdf", "malformed-badxref.pdf", "malformed-garbage.pdf"] {
        let data = std::fs::read(dir.join(name)).unwrap();
        match Document::open_bytes(data, &OpenOptions::default()) {
            Ok(doc) => {
                let n = doc.page_count();
                if n > 0 {
                    let _ = doc.render_page(&RenderRequest::for_page(0, 400, 400));
                }
            }
            Err(e) => assert!(e.to_string().is_ascii(), "{name}: {e}"),
        }
    }

    // Huge MediaBox page must be clamped instead of allocating a giant bitmap.
    let huge = std::fs::read(dir.join("resource-huge-page.pdf")).unwrap();
    let doc = Document::open_bytes(huge, &OpenOptions::default()).unwrap();
    let mut req = RenderRequest::for_page(0, 1272, 1696);
    req.fit = Fit::Contain;
    let page = doc.render_page(&req).unwrap();
    assert!(page.image.width <= MAX_RENDER_SIDE && page.image.height <= MAX_RENDER_SIDE);
    assert!(page.image.width as u64 * page.image.height as u64 <= legado_doc::MAX_PAGE_PIXELS);
}

#[cfg(feature = "epub")]
#[test]
fn epub_corpus_regression_when_available() {
    use legado_doc::{DocLayout, ReflowOptions};
    let dir = std::path::Path::new("../.mcode-work/doc-corpus/files");
    if !dir.is_dir() {
        eprintln!("corpus directory missing; skipping EPUB corpus regression");
        return;
    }
    for name in ["zh-fixed-layout.epub", "zh-fixed-svg-page.epub", "zh-fixed-embedded-font.epub", "zh-fixed-image-wrapper.epub"] {
        let data = std::fs::read(dir.join(name)).unwrap();
        let doc = Document::open_bytes(data, &OpenOptions::default()).unwrap();
        assert_eq!(doc.layout(), DocLayout::Fixed, "{name}");
        assert!(doc.page_count() >= 1, "{name}");
        for i in 0..doc.page_count().min(2) {
            let page = render(&doc, i, 600, 800);
            assert!(page.image.data.iter().any(|&p| p < 250), "{name} page {i} blank");
        }
    }
    for name in ["zh-reflow-complex.epub", "zh-embedded-font.epub", "zh-reflow-vertical.epub"] {
        let data = std::fs::read(dir.join(name)).unwrap();
        let doc = Document::open_bytes(data, &OpenOptions::default()).unwrap();
        assert_eq!(doc.layout(), DocLayout::Reflowable, "{name}");
        assert!(doc.reflow_chapter_count() >= 1, "{name}");
        let opts = ReflowOptions::default();
        let n = doc.reflow_page_count(0, &opts).unwrap();
        assert!(n >= 1, "{name}");
        let page = doc.reflow_render_page(0, 0, &opts).unwrap();
        assert!(page.image.data.iter().any(|&p| p < 128), "{name} page blank");
        assert!(!page.text_runs.is_empty(), "{name} missing text runs");
    }
}
