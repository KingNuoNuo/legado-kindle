//! Dev helper: render fixed-layout EPUB pages to PNG for manual/golden checks.
use legado_doc::{Document, OpenOptions, RenderRequest, Fit};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: render_fixed <epub> <out_dir> [width height] [page]");
        std::process::exit(2);
    }
    let path = &args[1];
    let out_dir = &args[2];
    let (w, h) = if args.len() >= 5 {
        (args[3].parse::<u32>().unwrap_or(600), args[4].parse::<u32>().unwrap_or(800))
    } else { (600, 800) };
    let page_filter = args.get(5).and_then(|s| s.parse::<usize>().ok());
    let bytes = std::fs::read(path).expect("read epub");
    let doc = Document::open_bytes(bytes, &OpenOptions::default()).expect("open epub");
    println!("kind={:?} layout={:?} pages={} title={}", doc.kind(), doc.layout(), doc.page_count(), doc.title());
    for o in doc.outline() { println!("outline: {} page={:?}", o.title, o.page); }
    std::fs::create_dir_all(out_dir).expect("mkdir");
    let n = doc.page_count();
    for i in 0..n {
        if let Some(pf) = page_filter { if pf != i { continue; } }
        let req = RenderRequest { page: i, width: w, height: h, fit: Fit::Contain, include_text: true, include_links: true, crop: None };
        let t0 = std::time::Instant::now();
        let page = doc.render_page(&req).expect("render");
        let dark = page.image.data.iter().filter(|&&v| v < 200).count();
        let ran = page.image.data.iter().filter(|&&v| v < 250).count();
        println!("page={i} {}x{} ms={} dark200={} nonwhite={} runs={} links={}",
            page.image.width, page.image.height, t0.elapsed().as_millis(), dark, ran, page.text_runs.len(), page.links.len());
        for tr in page.text_runs.iter().take(6) {
            println!("  run: {:?} rect=({:.1},{:.1},{:.1},{:.1}) fs={:.1} link={:?}", tr.text, tr.rect.x, tr.rect.y, tr.rect.width, tr.rect.height, tr.font_size, tr.link);
        }
        for l in &page.links { println!("  link: ({:.1},{:.1},{:.1},{:.1}) -> {:?}", l.rect.x, l.rect.y, l.rect.width, l.rect.height, l.target); }
        let img = image::GrayImage::from_raw(page.image.width, page.image.height, page.image.data).expect("gray");
        let out = std::path::Path::new(out_dir).join(format!("page-{i:03}.png"));
        img.save(&out).expect("save png");
    }
}
