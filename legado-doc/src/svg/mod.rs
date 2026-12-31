//! SVG parsing (usvg), rasterization (resvg) and basic text extraction.
//! External image hrefs are embedded as data URIs from the EPUB container before
//! usvg parses the document. Fonts come from the engine's fontdb database.

use std::sync::Arc;
use base64::Engine;
use crate::api::{DocError, Fit, RectF, Result, TextRun};
use crate::gfx::{self, Affine2D};

fn mime_for(path: &str) -> &'static str {
    let low = path.to_ascii_lowercase();
    if low.ends_with(".png") { "image/png" }
    else if low.ends_with(".jpg") || low.ends_with(".jpeg") { "image/jpeg" }
    else if low.ends_with(".gif") { "image/gif" }
    else if low.ends_with(".webp") { "image/webp" }
    else if low.ends_with(".svg") { "image/svg+xml" }
    else { "application/octet-stream" }
}

/// Replace href/xlink:href values referencing container resources with data URIs.
pub fn inline_external_images(svg: &str, resolve: &dyn Fn(&str) -> Option<Vec<u8>>) -> String {
    let mut out = String::with_capacity(svg.len() + 128);
    let bytes = svg.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &svg[i..];
        // find href=" or href=' (covers xlink:href too)
        let href_pos = rest.find("href=");
        let Some(pos) = href_pos else { out.push_str(rest); break; };
        let after = &rest[pos + 5..];
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            out.push_str(&rest[..pos + 5]);
            i += pos + 5;
            continue;
        };
        out.push_str(&rest[..pos + 5]);
        let value_start = pos + 6;
        let Some(end_rel) = rest[value_start..].find(quote) else {
            out.push_str(&rest[pos + 5..]);
            break;
        };
        let val = &rest[value_start..value_start + end_rel];
        let low = val.trim().to_ascii_lowercase();
        let new_val = if low.starts_with("data:") || low.starts_with('#')
            || low.starts_with("http://") || low.starts_with("https://") || low.starts_with("//") || val.trim().is_empty()
        {
            val.to_string()
        } else {
            let decoded = percent_encoding::percent_decode_str(val.trim()).decode_utf8_lossy().to_string();
            match resolve(decoded.trim_start_matches('/')) {
                Some(data) if !data.is_empty() && data.len() <= 32 * 1024 * 1024 => {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
                    format!("data:{};base64,{}", mime_for(&decoded), b64)
                }
                _ => val.to_string(),
            }
        };
        out.push(quote);
        out.push_str(&new_val);
        out.push(quote);
        i += value_start + end_rel + 1;
    }
    out
}

/// If the SVG root only wraps a single <image> (common fixed-layout comic page),
/// return that href so the caller can render the raster directly.
pub fn single_image_href(svg: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(svg).ok()?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("svg") { return None; }
    let mut found: Option<String> = None;
    let mut other = 0usize;
    for child in root.children().filter(|n| n.is_element()) {
        let name = child.tag_name().name();
        if matches!(name, "defs" | "title" | "desc" | "metadata") { continue; }
        if name.eq_ignore_ascii_case("image") {
            if found.is_some() { return None; }
            for a in child.attributes() {
                if a.name().eq_ignore_ascii_case("href") || a.name().eq_ignore_ascii_case("xlink:href") {
                    let v = a.value().trim().to_string();
                    if !v.is_empty() { found = Some(v); }
                }
            }
            if found.is_none() { other += 1; }
        } else {
            other += 1;
        }
    }
    if other == 0 { found } else { None }
}

pub fn extract_svg_text(svg: &str) -> Vec<TextRun> {
    let Ok(doc) = roxmltree::Document::parse(svg) else { return Vec::new(); };
    let mut out = Vec::new();
    for node in doc.descendants() {
        if !node.is_element() || !node.tag_name().name().eq_ignore_ascii_case("text") { continue; }
        let mut text = String::new();
        for d in node.descendants() {
            if d.is_text() {
                if let Some(t) = d.text() { text.push_str(t); }
            }
        }
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() { continue; }
        let attr = |name: &str| -> Option<&str> {
            node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value())
        };
        let first_num = |v: &str| -> f32 {
            v.trim().split(|c: char| c.is_ascii_whitespace() || c == ',').next()
                .and_then(|x| x.trim_end_matches("px").parse::<f32>().ok()).unwrap_or(0.0)
        };
        let x = attr("x").map(first_num).unwrap_or(0.0);
        let y = attr("y").map(first_num).unwrap_or(0.0);
        let fs = attr("font-size").map(first_num).unwrap_or(12.0).max(1.0);
        let anchor = attr("text-anchor").unwrap_or("start").to_ascii_lowercase();
        let chars = text.chars().count() as f32;
        let width = chars * fs * 0.95;
        let x0 = match anchor.as_str() {
            "middle" => x - width / 2.0,
            "end" => x - width,
            _ => x,
        };
        out.push(TextRun {
            text,
            rect: RectF::new(x0, y - fs * 0.86, width, fs * 1.25),
            font_size: fs,
            link: None,
            char_start: 0,
            char_len: 0,
        });
    }
    out
}

pub fn parse_text(svg: &str, db: &Arc<usvg::fontdb::Database>) -> Result<usvg::Tree> {
    let resolver = usvg::FontdbResolver::new({
        let db = db.clone();
        move || (*db).clone()
    });
    let resolvers = usvg::Resolvers { font: &resolver, ..Default::default() };
    let opt = usvg::Options::default();
    usvg::Tree::from_str(svg, &opt, &resolvers).map_err(|_| DocError::InvalidFormat("invalid SVG page"))
}

/// Render an SVG string into the page pixmap within design rect, applying affine.
pub fn render_svg_into(
    pixmap: &mut tiny_skia::Pixmap,
    affine: Affine2D,
    rect: RectF,
    svg: &str,
    fit: Fit,
    db: &Arc<usvg::fontdb::Database>,
) -> Result<()> {
    if rect.width <= 0.0 || rect.height <= 0.0 { return Ok(()); }
    let tree = parse_text(svg, db)?;
    let size = tree.size();
    let sw = size.width().max(0.1);
    let sh = size.height().max(0.1);
    let fitted = gfx::fit_rect(sw, sh, rect, fit);
    let scale = affine.max_scale();
    let tw = ((fitted.width * scale).ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
    let th = ((fitted.height * scale).ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
    if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS {
        return Err(DocError::Limit("SVG render exceeds 64 megapixels"));
    }
    let mut tmp = gfx::new_pixmap(tw, th)?;
    let ts = tiny_skia::Transform::from_row(tw as f32 / sw, 0.0, 0.0, th as f32 / sh, 0.0, 0.0);
    resvg::render(&tree, ts, &mut tmp.as_mut());
    let m = affine
        .then(Affine2D::translate(fitted.x, fitted.y))
        .then(Affine2D::scale(fitted.width / tw as f32, fitted.height / th as f32));
    gfx::draw_pixmap_affine(pixmap, &tmp, m);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_text_and_wrapper_helpers() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><text x="100" y="50" font-size="20" text-anchor="middle">中文标题</text></svg>"#;
        let runs = extract_svg_text(svg);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "中文标题");
        let expected_w = 4.0 * 20.0 * 0.95;
        assert!((runs[0].rect.x - (100.0 - expected_w / 2.0)).abs() < 0.1);
        assert!((runs[0].rect.width - expected_w).abs() < 0.1);
        let wrapper = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 800"><image href="images/page1.png" width="600" height="800"/></svg>"#;
        assert_eq!(single_image_href(wrapper).as_deref(), Some("images/page1.png"));
        let vector = r#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10"/></svg>"#;
        assert_eq!(single_image_href(vector), None);
    }

    #[test]
    fn svg_basic_elements_render_dark_pixels() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80">
          <defs><linearGradient id="g"><stop offset="0" stop-color="#111"/><stop offset="1" stop-color="#888"/></linearGradient>
          <clipPath id="c"><rect x="0" y="0" width="120" height="80"/></clipPath></defs>
          <g clip-path="url(#c)"><rect x="4" y="4" width="112" height="72" fill="url(#g)"/>
          <circle cx="60" cy="40" r="20" fill="#fff"/><path d="M10 70 L60 10 L110 70 Z" fill="#000" stroke="#333"/></g>
        </svg>"##;
        let db = std::sync::Arc::new(usvg::fontdb::Database::new());
        let tree = parse_text(svg, &db).expect("parse svg");
        assert!(tree.size().width() > 100.0);
        let mut pixmap = crate::gfx::new_pixmap(120, 80).unwrap();
        render_svg_into(&mut pixmap, Affine2D::IDENTITY, RectF::new(0.0, 0.0, 120.0, 80.0), svg, Fit::Stretch, &db).unwrap();
        let gray = crate::gfx::pixmap_to_gray(&pixmap);
        let dark = gray.data.iter().filter(|&&v| v < 100).count();
        assert!(dark > 500, "dark pixels: {dark}");
    }
}
