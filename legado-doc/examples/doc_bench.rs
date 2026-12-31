//! Minimal benchmark / smoke runner for the document engine.
//! Usage: doc_bench <file> [password] [width] [height] [max_pages]

use std::time::Instant;
use legado_doc::{Document, OpenOptions, RenderRequest};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: doc_bench <file> [password] [width] [height] [max_pages]");
        std::process::exit(2);
    }
    let path = &args[1];
    let password = args.get(2).filter(|s| !s.is_empty() && s.as_str() != "-").cloned();
    let width: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(600);
    let height: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(800);
    let max_pages: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);

    let t0 = Instant::now();
    let opts = OpenOptions { password, ..Default::default() };
    let doc = match Document::open_path(path, &opts) {
        Ok(d) => d,
        Err(e) => {
            println!("open_error={e}");
            std::process::exit(1);
        }
    };
    let open_ms = t0.elapsed().as_millis();
    println!(
        "open_ms={} kind={:?} layout={:?} pages={} bytes={}",
        open_ms, doc.kind(), doc.layout(), doc.page_count(), doc.byte_len()
    );

    let total0 = Instant::now();
    if doc.layout() == legado_doc::DocLayout::Reflowable {
        #[cfg(feature = "epub")]
        {
            let ropts = legado_doc::ReflowOptions { width, height, ..Default::default() };
            let chapters = doc.reflow_chapter_count();
            let mut done = 0usize;
            for ch in 0..chapters {
                let t_layout = Instant::now();
                let n = match doc.reflow_page_count(ch, &ropts) {
                    Ok(n) => n,
                    Err(e) => { println!("chapter={ch} layout_error={e}"); continue; }
                };
                let layout_ms = t_layout.elapsed().as_millis();
                println!("chapter={ch} pages={n} layout_ms={layout_ms}");
                for p in 0..n {
                    if done >= max_pages { break; }
                    let t = Instant::now();
                    match doc.reflow_render_page(ch, p, &ropts) {
                        Ok(img) => {
                            println!("chapter={ch} page={p} w={} h={} render_ms={} runs={} links={}",
                                img.image.width, img.image.height, t.elapsed().as_millis(),
                                img.text_runs.len(), img.links.len());
                        }
                        Err(e) => println!("chapter={ch} page={p} error={e}"),
                    }
                    done += 1;
                }
                if done >= max_pages { break; }
            }
        }
        #[cfg(not(feature = "epub"))]
        {
            println!("reflow backend disabled in this build");
        }
    } else {
        let n = doc.page_count().min(max_pages);
        for i in 0..n {
            let t = Instant::now();
            let req = RenderRequest::for_page(i, width, height);
            match doc.render_page(&req) {
                Ok(img) => {
                    println!("page={i} w={} h={} render_ms={} runs={} links={}",
                        img.image.width, img.image.height, t.elapsed().as_millis(),
                        img.text_runs.len(), img.links.len());
                }
                Err(e) => println!("page={i} error={e}"),
            }
        }
    }
    println!("total_ms={}", total0.elapsed().as_millis());
}
