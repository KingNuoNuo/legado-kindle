use legado_doc::{Document, OpenOptions, ReflowOptions};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: render_reflow <epub> <out_dir> [width height font_size] [font_file]");
        std::process::exit(2);
    }
    let path = &args[1];
    let out_dir = &args[2];
    let w = args.get(3).and_then(|s| s.parse::<u32>().ok()).unwrap_or(600);
    let h = args.get(4).and_then(|s| s.parse::<u32>().ok()).unwrap_or(800);
    let fs = args.get(5).and_then(|s| s.parse::<f32>().ok()).unwrap_or(18.0);
    let font_file = args.get(6).filter(|s| *s != "-").cloned();
    let margin = args.get(7).and_then(|s| s.parse::<f32>().ok());
    let bytes = std::fs::read(path).expect("read epub");
    let doc = Document::open_bytes(bytes, &OpenOptions::default()).expect("open");
    println!("kind={:?} layout={:?} title={} chapters={}", doc.kind(), doc.layout(), doc.title(), doc.reflow_chapter_count());
    let mut opts = ReflowOptions { width: w, height: h, font_size: fs, font_file, ..Default::default() };
    if let Some(m) = margin { opts.margin_top = m; opts.margin_bottom = m; opts.margin_left = m; opts.margin_right = m; }
    std::fs::create_dir_all(out_dir).expect("mkdir");
    for ch in 0..doc.reflow_chapter_count() {
        let text = doc.reflow_chapter_text(ch).unwrap_or_default();
        let t0 = std::time::Instant::now();
        let n = doc.reflow_page_count(ch, &opts).expect("page_count");
        let layout_ms = t0.elapsed().as_millis();
        println!("chapter={ch} path={:?} text_chars={} pages={} layout_ms={}", doc.reflow_chapter_path(ch), text.chars().count(), n, layout_ms);
        for p in 0..n {
            let t1 = std::time::Instant::now();
            let page = doc.reflow_render_page(ch, p, &opts).expect("render");
            let ms = t1.elapsed().as_millis();
            let dark = page.image.data.iter().filter(|&&v| v < 200).count();
            let nonwhite = page.image.data.iter().filter(|&&v| v < 250).count();
            let start = doc.reflow_page_start_char(ch, p, &opts).unwrap_or(0);
            println!("  page={p} {}x{} ms={} dark={} nonwhite={} runs={} links={} start_char={}", page.image.width, page.image.height, ms, dark, nonwhite, page.text_runs.len(), page.links.len(), start);
            for tr in page.text_runs.iter().take(4) {
                println!("    run: {:?} rect=({:.1},{:.1},{:.1},{:.1}) fs={:.1} chars={}+{}", tr.text, tr.rect.x, tr.rect.y, tr.rect.width, tr.rect.height, tr.font_size, tr.char_start, tr.char_len);
            }
            for l in page.links.iter().take(4) {
                println!("    link: ({:.1},{:.1},{:.1},{:.1}) -> {:?}", l.rect.x, l.rect.y, l.rect.width, l.rect.height, l.target);
            }
            let img = image::GrayImage::from_raw(page.image.width, page.image.height, page.image.data).expect("gray");
            img.save(std::path::Path::new(out_dir).join(format!("ch{ch:02}-p{p:02}.png"))).expect("save");
        }
    }
}
