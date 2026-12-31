//! Fixed-layout EPUB page rendering: HTML/CSS layout + images + inline SVG
//! + text layer/links, output as GrayImage via tiny-skia.

use cosmic_text::{
    Align, Attrs, Buffer, Family, Metrics, Shaping, Style as CTextStyle, Weight, Wrap,
};
use markup5ever_rcdom::{Handle, NodeData};
use crate::api::{
    DocError, Fit, Link, PageImage, RectF, RenderRequest, Result, TextRun,
};
use crate::css::{
    self, Color, Display, Position, Style, StyleSheet, TextAlign, TransformOp,
    TransformSpec, WhiteSpace,
};
use crate::epub::fonts::Fonts;
use crate::gfx::{self, Affine2D};
use crate::html::{self, HtmlDoc};
use crate::svg;
use super::{dirname, resolve_href, EpubDocument, PageKind, SpinePage};

const MAX_DEPTH: usize = 64;

pub fn render_fixed_page(doc: &EpubDocument, request: &RenderRequest) -> Result<PageImage> {
    let page = doc.pages.get(request.page).ok_or(DocError::PageOutOfRange(request.page))?;
    let (out_w, out_h) = request.clamped()?;
    let dw = page.frame_w.max(1.0);
    let dh = page.frame_h.max(1.0);
    let (sx, sy, tx, ty) = match request.fit {
        Fit::Stretch => (out_w as f32 / dw, out_h as f32 / dh, 0.0, 0.0),
        Fit::Cover => {
            let s = (out_w as f32 / dw).max(out_h as f32 / dh);
            (s, s, (out_w as f32 - dw * s) / 2.0, (out_h as f32 - dh * s) / 2.0)
        }
        Fit::Contain => {
            let s = (out_w as f32 / dw).min(out_h as f32 / dh);
            (s, s, (out_w as f32 - dw * s) / 2.0, (out_h as f32 - dh * s) / 2.0)
        }
    };
    let root_affine = Affine2D::translate(tx, ty).then(Affine2D::scale(sx, sy));
    let mut pixmap = gfx::new_pixmap(out_w, out_h)?;
    gfx::fill_all(&mut pixmap, tiny_skia::Color::WHITE);

    let (text_runs, links) = {
        let mut guard = doc.fonts.lock().map_err(|_| DocError::Io("font lock poisoned"))?;
        if guard.is_none() {
            *guard = Some(Fonts::new(doc.font_dir.as_deref(), &doc.embedded_fonts));
        }
        let fonts = guard.as_mut().ok_or(DocError::Io("font init failed"))?;
        let mut ctx = RenderCtx {
            doc,
            fonts: &mut *fonts,
            pixmap: &mut pixmap,
            page_path: &page.path,
            viewport: (dw, dh),
            page_rect: RectF::new(0.0, 0.0, dw, dh),
            root_affine,
            include_text: request.include_text,
            include_links: request.include_links,
            text_runs: Vec::new(),
            links: Vec::new(),
        };
        match page.kind {
            PageKind::Image => render_image_page(&mut ctx, page)?,
            PageKind::Svg => render_svg_page(&mut ctx, page)?,
            PageKind::Xhtml => render_xhtml_page(&mut ctx)?,
        }
        (ctx.text_runs, ctx.links)
    };
    let image = gfx::pixmap_to_gray(&pixmap);
    let text_runs = text_runs.into_iter()
        .filter(|t| !t.text.is_empty() && !t.rect.is_empty())
        .map(|mut t| { t.rect = clamp_rect(t.rect, out_w, out_h); t })
        .filter(|t| !t.rect.is_empty())
        .collect();
    let links = links.into_iter()
        .map(|mut l| { l.rect = clamp_rect(l.rect, out_w, out_h); l })
        .filter(|l| !l.rect.is_empty())
        .collect();
    Ok(PageImage { page: request.page, image, text_runs, links })
}

fn clamp_rect(r: RectF, w: u32, h: u32) -> RectF {
    let x0 = r.x.max(0.0).min(w as f32);
    let y0 = r.y.max(0.0).min(h as f32);
    let x1 = (r.x + r.width).max(0.0).min(w as f32);
    let y1 = (r.y + r.height).max(0.0).min(h as f32);
    RectF::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

struct Flow {
    x: f32,
    y: f32,
}

struct RenderCtx<'a> {
    doc: &'a EpubDocument,
    fonts: &'a mut Fonts,
    pixmap: &'a mut tiny_skia::Pixmap,
    page_path: &'a str,
    viewport: (f32, f32),
    page_rect: RectF,
    root_affine: Affine2D,
    include_text: bool,
    include_links: bool,
    text_runs: Vec<TextRun>,
    links: Vec<Link>,
}

fn color_to_cosmic(c: Color) -> cosmic_text::Color {
    cosmic_text::Color::rgba(c.r, c.g, c.b, c.a)
}

fn color_to_tiny(c: Color, opacity: f32) -> tiny_skia::Color {
    let a = (c.a as f32 * opacity.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u8;
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, a)
}

fn first_family<'a>(families: &'a str) -> Family<'a> {
    let first = families.split(',').next().unwrap_or("serif").trim().trim_matches('"').trim_matches('\'');
    match first.to_ascii_lowercase().as_str() {
        "serif" | "songti" | "simsun" | "宋体" | "times" | "times new roman" => Family::Serif,
        "sans-serif" | "sans" | "arial" | "helvetica" | "microsoft yahei" | "simhei" | "黑体" | "dengxian" => Family::SansSerif,
        "monospace" | "courier" | "courier new" => Family::Monospace,
        _ => Family::Name(first),
    }
}

fn attr_dim(node: &Handle, name: &str, containing: f32) -> Option<f32> {
    let raw = html::attr(node, name)?;
    let v = raw.trim();
    if v.is_empty() { return None; }
    if let Some(p) = v.strip_suffix('%') {
        return p.parse::<f32>().ok().map(|x| x * containing / 100.0);
    }
    css::parse_len_opt(v).and_then(|l| l.resolve(containing, 16.0, (containing, containing)))
}

fn svg_intrinsic(svg_text: &str) -> (f32, f32) {
    if let Ok(doc) = roxmltree::Document::parse(svg_text) {
        let root = doc.root_element();
        let num = |name: &str| -> Option<f32> {
            let v = root.attributes().find(|a| a.name().eq_ignore_ascii_case(name))?.value().trim();
            let num: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            num.parse::<f32>().ok().filter(|x| *x > 0.0)
        };
        let (w, h) = (num("width"), num("height"));
        if let (Some(w), Some(h)) = (w, h) { return (w, h); }
        if let Some(vb) = root.attributes().find(|a| a.name().eq_ignore_ascii_case("viewbox")).map(|a| a.value()) {
            let nums: Vec<f32> = vb.split(|c: char| c.is_ascii_whitespace() || c == ',').filter_map(|s| s.parse::<f32>().ok()).collect();
            if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 { return (nums[2], nums[3]); }
        }
    }
    (300.0, 150.0)
}

fn set_svg_tag_attr(tag: &mut String, attr: &str, value: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    let alen = attr.len();
    let mut from = 0usize;
    while let Some(pos) = lower[from..].find(attr) {
        let p = from + pos;
        let before_ok = p == 0 || lower.as_bytes()[p - 1].is_ascii_whitespace();
        let after = p + alen;
        if !before_ok || after >= lower.len() { from = after; continue; }
        let mut i = after;
        while i < lower.len() && lower.as_bytes()[i].is_ascii_whitespace() { i += 1; }
        if i >= lower.len() || lower.as_bytes()[i] != b'=' { from = after; continue; }
        i += 1;
        while i < lower.len() && lower.as_bytes()[i].is_ascii_whitespace() { i += 1; }
        if i >= lower.len() { return false; }
        let quote = lower.as_bytes()[i] as char;
        if quote != '"' && quote != '\'' { return false; }
        let vstart = i + 1;
        let Some(rel_end) = lower[vstart..].find(quote) else { return false; };
        let vend = vstart + rel_end;
        tag.replace_range(vstart..vend, value);
        return true;
    }
    false
}

fn override_svg_root_size(svg: &str, w: f32, h: f32) -> String {
    let Some(start) = svg.find("<svg") else { return svg.to_string(); };
    let Some(tag_end_rel) = svg[start..].find('>') else { return svg.to_string(); };
    let tag_end = start + tag_end_rel;
    let mut tag = svg[start..tag_end].to_string();
    for (attr, val) in [("width", format!("{:.2}", w)), ("height", format!("{:.2}", h))] {
        if !set_svg_tag_attr(&mut tag, attr, &val) {
            tag.push_str(&format!(" {}=\"{}\"", attr, val));
        }
    }
    format!("{}{}{}", &svg[..start], tag, &svg[tag_end..])
}

fn normalize_inline(raw: &str, preserve: bool) -> String {
    if preserve {
        return raw.replace('\u{1}', "\n");
    }
    let mut out = String::new();
    let mut last_space = false;
    for ch in raw.chars() {
        if ch == '\u{1}' {
            out.push('\n');
            last_space = false;
        } else if ch.is_whitespace() {
            if !last_space && !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_string()
}

fn resolve_transform(spec: &TransformSpec, rect: RectF, fs: f32, vp: (f32, f32)) -> Affine2D {
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let mut m = Affine2D::IDENTITY;
    for op in &spec.ops {
        let o = match op {
            TransformOp::Translate(tx, ty) => Affine2D::translate(
                tx.resolve(rect.width, fs, vp).unwrap_or(0.0),
                ty.resolve(rect.height, fs, vp).unwrap_or(0.0),
            ),
            TransformOp::Scale(sx, sy) => Affine2D::scale(*sx, *sy),
            TransformOp::Rotate(deg) => Affine2D::rotate(*deg),
            TransformOp::SkewX(deg) => {
                let t = deg.to_radians().tan();
                Affine2D { a: 1.0, b: 0.0, c: t, d: 1.0, e: 0.0, f: 0.0 }
            }
            TransformOp::SkewY(deg) => {
                let t = deg.to_radians().tan();
                Affine2D { a: 1.0, b: t, c: 0.0, d: 1.0, e: 0.0, f: 0.0 }
            }
        };
        m = m.then(o);
    }
    Affine2D::translate(cx, cy).then(m).then(Affine2D::translate(-cx, -cy))
}

impl<'a> RenderCtx<'a> {
    fn style_for(&self, node: &Handle, ancestors: &[Handle], parent: Option<&Style>, sheet: &StyleSheet) -> Style {
        let tag = html::local_name(node).unwrap_or_default();
        let inline = html::attr(node, "style").unwrap_or_default();
        let matched = sheet.collect_for(node, ancestors, &inline);
        let mut s = Style::compute(&tag, parent, &matched, self.viewport, &self.fonts.aliases);
        if html::attr(node, "hidden").is_some() && !matched.iter().any(|(n, _, _)| n == "display") && !inline.to_ascii_lowercase().contains("display") {
            s.display = Display::None;
        }
        s
    }

    fn read_resource_bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.doc.read_resource(path).map(|a| (*a).clone())
    }

    fn resolve_page_resource(&self, href: &str) -> Option<String> {
        self.doc.resolve_resource(self.page_path, href)
    }

    fn collect_page_css(&mut self, html_doc: &HtmlDoc) -> StyleSheet {
        let mut sources: Vec<(String, String)> = Vec::new();
        collect_css_sources(&html_doc.document(), self.page_path, self.doc, &mut sources, 0);
        let mut combined = StyleSheet::default();
        for (base, css) in sources {
            let sheet = css::parse_stylesheet(&css, self.viewport);
            for ff in &sheet.font_faces {
                let path = if base.is_empty() {
                    super::resolve_href(&dirname(self.page_path), &ff.url)
                } else {
                    super::resolve_href(&base, &ff.url)
                };
                if let Some(bytes) = self.doc.read_resource(&path) {
                    self.fonts.add_font_as_path(&ff.family, &path, (*bytes).clone());
                }
            }
            combined.variables.extend(sheet.variables.iter().map(|(k, v)| (k.clone(), v.clone())));
            for mut rule in sheet.rules {
                rule.order = combined.rules.len();
                combined.rules.push(rule);
            }
            combined.font_faces.extend(sheet.font_faces);
        }
        combined
    }

    fn draw_raster(&mut self, affine: Affine2D, rect: RectF, bytes: &[u8], fit: Fit) -> Result<()> {
        if rect.width <= 0.0 || rect.height <= 0.0 { return Ok(()); }
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|_| DocError::InvalidFormat("image probe failed"))?;
        let (sw, sh) = reader.into_dimensions().map_err(|_| DocError::InvalidFormat("image dimensions failed"))?;
        if sw == 0 || sh == 0 || sw as u64 * sh as u64 > gfx::MAX_IMAGE_PIXELS {
            return Err(DocError::Limit("image exceeds 64 megapixels"));
        }
        let img = image::load_from_memory(bytes).map_err(|_| DocError::InvalidFormat("image decode failed"))?;
        let fitted = gfx::fit_rect(sw as f32, sh as f32, rect, fit);
        let scale = affine.max_scale();
        let tw = ((fitted.width * scale).ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
        let th = ((fitted.height * scale).ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
        if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS {
            return Err(DocError::Limit("image target exceeds 64 megapixels"));
        }
        let resized = img.resize_exact(tw, th, image::imageops::FilterType::Triangle).to_rgba8();
        let mut buf = Vec::with_capacity((tw * th * 4) as usize);
        for p in resized.pixels() {
            let a = p[3] as u16;
            buf.push(((p[0] as u16 * a + 127) / 255) as u8);
            buf.push(((p[1] as u16 * a + 127) / 255) as u8);
            buf.push(((p[2] as u16 * a + 127) / 255) as u8);
            buf.push(p[3]);
        }
        let Some(src) = tiny_skia::Pixmap::from_vec(
            buf,
            tiny_skia::IntSize::from_wh(tw, th).ok_or(DocError::Limit("invalid image bitmap size"))?,
        ) else {
            return Err(DocError::Limit("cannot build image bitmap"));
        };
        let m = affine
            .then(Affine2D::translate(fitted.x, fitted.y))
            .then(Affine2D::scale(fitted.width / tw as f32, fitted.height / th as f32));
        gfx::draw_pixmap_affine(self.pixmap, &src, m);
        Ok(())
    }

    fn draw_text_block(
        &mut self,
        raw: &str,
        links: Vec<String>,
        style: &Style,
        x: f32,
        y: f32,
        width: f32,
        affine: Affine2D,
    ) -> f32 {
        let preserve = matches!(style.white_space, WhiteSpace::PreWrap);
        let mut text = normalize_inline(raw, preserve);
        if text.trim().is_empty() { return 0.0; }
        if let Some(indent) = style.text_indent.resolve(width, style.font_size, self.viewport) {
            if indent >= style.font_size * 0.5 && !text.starts_with('\n') {
                let n = ((indent / style.font_size).round() as usize).clamp(1, 12);
                let cjk = text.chars().any(|c| c as u32 >= 0x2E80);
                let fill = if cjk { "　" } else { " " };
                text = format!("{}{}", fill.repeat(n), text);
            }
        }
        let opacity = style.opacity;
        let uniform = affine.uniform_scale();
        let (used_height, output_rect) = if uniform > 0.0 {
            let scale = uniform;
            let fs = (style.font_size * scale).clamp(1.0, 1024.0);
            let lh = (style.line_height * scale).clamp(fs, 4096.0);
            let width_px = (width * scale).max(1.0);
            let ox = affine.e + x * scale;
            let oy = affine.f + y * scale;
            let attrs = Attrs::new()
                .family(first_family(&style.font_family))
                .weight(Weight(style.font_weight))
                .style(if style.italic { CTextStyle::Italic } else { CTextStyle::Normal })
                .color(color_to_cosmic(style.color));
            let align = Some(match style.text_align {
                TextAlign::Center => Align::Center,
                TextAlign::Right => Align::Right,
                TextAlign::Justify => Align::Justified,
                TextAlign::Left => Align::Left,
            });
            let mut buffer = Buffer::new_empty(Metrics::new(fs, lh));
            buffer.set_size(Some(width_px), None);
            buffer.set_wrap(Wrap::WordOrGlyph);
            buffer.set_text(&text, &attrs, Shaping::Advanced, align);
            buffer.shape_until_scroll(&mut self.fonts.cosmic, false);
            let mut infos: Vec<(String, RectF, f32)> = Vec::new();
            for run in buffer.layout_runs() {
                let line_text = run.text.trim_end_matches('\n').trim_end().to_string();
                let minx = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
                let maxx = run.glyphs.iter().map(|g| g.x + g.w).fold(f32::NEG_INFINITY, f32::max);
                let (dx, w) = if minx.is_finite() {
                    (minx, (maxx - minx).max(0.0))
                } else {
                    (0.0, run.line_w.max(0.0))
                };
                infos.push((line_text, RectF::new(ox + dx, oy + run.line_top, w, lh), fs));
            }
            let line_count = infos.len().max(1);
            if self.include_text {
                for (t, r, fsz) in &infos {
                    if !t.is_empty() {
                        self.text_runs.push(TextRun { text: t.clone(), rect: *r, font_size: *fsz, link: None, char_start: 0, char_len: 0 });
                    }
                }
            }
            let cosmic_color = color_to_cosmic(style.color);
            let pixmap = &mut *self.pixmap;
            let fonts = &mut *self.fonts;
            let pw = pixmap.width() as usize;
            let pixels = pixmap.pixels_mut();
            let bx = ox.round() as i32;
            let by = oy.round() as i32;
            buffer.draw(&mut fonts.cosmic, &mut fonts.swash, cosmic_color, |gx, gy, gw, gh, col| {
                let c = color_to_tiny(Color { r: col.r(), g: col.g(), b: col.b(), a: col.a() }, opacity);
                for dy in 0..gh.max(1) as i32 {
                    for dx in 0..gw.max(1) as i32 {
                        gfx::blend_pixel(pixels, pw, bx + gx + dx, by + gy + dy, c);
                    }
                }
            });
            let out = RectF::new(ox, oy, width_px, line_count as f32 * lh);
            (line_count as f32 * lh / scale, out)
        } else {
            // Non-uniform scale or rotation: rasterize text at design scale into a temp pixmap.
            let s = affine.max_scale().clamp(0.5, 4.0);
            let fs = (style.font_size * s).clamp(1.0, 1024.0);
            let lh = (style.line_height * s).clamp(fs, 4096.0);
            let width_px = (width * s).max(1.0);
            let attrs = Attrs::new()
                .family(first_family(&style.font_family))
                .weight(Weight(style.font_weight))
                .style(if style.italic { CTextStyle::Italic } else { CTextStyle::Normal })
                .color(color_to_cosmic(style.color));
            let align = Some(match style.text_align {
                TextAlign::Center => Align::Center,
                TextAlign::Right => Align::Right,
                TextAlign::Justify => Align::Justified,
                TextAlign::Left => Align::Left,
            });
            let mut buffer = Buffer::new_empty(Metrics::new(fs, lh));
            buffer.set_size(Some(width_px), None);
            buffer.set_wrap(Wrap::WordOrGlyph);
            buffer.set_text(&text, &attrs, Shaping::Advanced, align);
            buffer.shape_until_scroll(&mut self.fonts.cosmic, false);
            let mut infos: Vec<(String, RectF, f32)> = Vec::new();
            for run in buffer.layout_runs() {
                let line_text = run.text.trim_end_matches('\n').trim_end().to_string();
                let minx = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
                let maxx = run.glyphs.iter().map(|g| g.x + g.w).fold(f32::NEG_INFINITY, f32::max);
                let (dx, w) = if minx.is_finite() { (minx, (maxx - minx).max(0.0)) } else { (0.0, run.line_w.max(0.0)) };
                let design = RectF::new(x + dx / s, y + run.line_top / s, w / s, lh / s);
                infos.push((line_text, affine.map_rect(design), fs / s * affine.max_scale()));
            }
            let line_count = infos.len().max(1);
            if self.include_text {
                for (t, r, fsz) in &infos {
                    if !t.is_empty() {
                        self.text_runs.push(TextRun { text: t.clone(), rect: *r, font_size: *fsz, link: None, char_start: 0, char_len: 0 });
                    }
                }
            }
            let tw = (width_px.ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
            let th = ((line_count as f32 * lh).ceil() as u32).clamp(1, gfx::MAX_TEMP_SIDE);
            if let Ok(mut tmp) = gfx::new_pixmap(tw, th) {
                let cosmic_color = color_to_cosmic(style.color);
                let fonts = &mut *self.fonts;
                let pw = tw as usize;
                let pixels = tmp.pixels_mut();
                buffer.draw(&mut fonts.cosmic, &mut fonts.swash, cosmic_color, |gx, gy, gw, gh, col| {
                    let c = color_to_tiny(Color { r: col.r(), g: col.g(), b: col.b(), a: col.a() }, opacity);
                    for dy in 0..gh.max(1) as i32 {
                        for dx in 0..gw.max(1) as i32 {
                            gfx::blend_pixel(pixels, pw, gx + dx, gy + dy, c);
                        }
                    }
                });
                let m = affine
                    .then(Affine2D::translate(x, y))
                    .then(Affine2D::scale(1.0 / s, 1.0 / s));
                gfx::draw_pixmap_affine(self.pixmap, &tmp, m);
            }
            let design_rect = RectF::new(x, y, width, line_count as f32 * style.line_height);
            (line_count as f32 * style.line_height, affine.map_rect(design_rect))
        };
        if self.include_links && !links.is_empty() {
            for href in links {
                if let Some(target) = self.doc.resolve_page_ref(self.page_path, &href) {
                    self.links.push(Link { rect: output_rect, target });
                }
            }
        }
        used_height
    }

    fn render_xhtml_page(&mut self) -> Result<()> {
        let bytes = self.doc.read_resource(self.page_path)
            .ok_or(DocError::InvalidFormat("missing spine document"))?;
        let content = String::from_utf8_lossy(&bytes).to_string();
        let html_doc = HtmlDoc::parse(&content);
        // EPUB 内嵌脚本：执行 <script> 后按修改过的 DOM 渲染
        crate::epub::script::run_page_scripts(self.doc, self.page_path, &html_doc);
        let sheet = self.collect_page_css(&html_doc);
        let document = html_doc.document();
        let body = html::find_first(&document, "body").unwrap_or_else(|| document.clone());
        let html_node = html::find_first(&document, "html");
        let mut ancestors: Vec<Handle> = Vec::new();
        if let Some(h) = &html_node {
            if !std::rc::Rc::ptr_eq(h, &body) { ancestors.push(h.clone()); }
        }
        let body_style = self.style_for(&body, &ancestors, None, &sheet);
        if let Some(c) = body_style.background_color {
            gfx::fill_rect(self.pixmap, self.root_affine, self.page_rect.x, self.page_rect.y, self.page_rect.width, self.page_rect.height, color_to_tiny(c, body_style.opacity));
        }
        let mut flow = Flow { x: self.page_rect.x, y: self.page_rect.y };
        self.render_block(&body, &ancestors, None, &sheet, self.page_rect, &mut flow, self.page_rect, self.root_affine, None, 0)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn render_block(
        &mut self,
        node: &Handle,
        ancestors: &[Handle],
        parent_style: Option<&Style>,
        sheet: &StyleSheet,
        containing: RectF,
        flow: &mut Flow,
        pos_cb: RectF,
        affine: Affine2D,
        inherited_link: Option<&str>,
        depth: usize,
    ) -> Result<f32> {
        if depth > MAX_DEPTH { return Ok(0.0); }
        let Some(tag) = html::local_name(node) else { return Ok(0.0); };
        let inline_style = html::attr(node, "style").unwrap_or_default();
        let matched = sheet.collect_for(node, ancestors, &inline_style);
        let style = Style::compute(&tag, parent_style, &matched, self.viewport, &self.fonts.aliases);
        if style.display == Display::None { return Ok(0.0); }
        let fs = style.font_size;
        let vp = self.viewport;

        let ml = style.margin_left.value_or(containing.width, fs, vp, 0.0);
        let mr = style.margin_right.value_or(containing.width, fs, vp, 0.0);
        let mt = style.margin_top.value_or(containing.width, fs, vp, 0.0);
        let mb = style.margin_bottom.value_or(containing.width, fs, vp, 0.0);
        let pl = style.padding_left.value_or(containing.width, fs, vp, 0.0);
        let pr = style.padding_right.value_or(containing.width, fs, vp, 0.0);
        let pt = style.padding_top.value_or(containing.width, fs, vp, 0.0);
        let pb = style.padding_bottom.value_or(containing.width, fs, vp, 0.0);
        let bw = if style.has_border { style.border_width } else { 0.0 };

        let is_abs = matches!(style.position, Position::Absolute | Position::Fixed);
        let cb = if matches!(style.position, Position::Fixed) { self.page_rect } else if is_abs { pos_cb } else { containing };
        let left = style.left.as_ref().and_then(|l| l.resolve(cb.width, fs, vp));
        let right = style.right.as_ref().and_then(|l| l.resolve(cb.width, fs, vp));
        let top = style.top.as_ref().and_then(|l| l.resolve(cb.height, fs, vp));
        let bottom = style.bottom.as_ref().and_then(|l| l.resolve(cb.height, fs, vp));
        let style_w = style.width.as_ref().and_then(|l| l.resolve(cb.width, fs, vp));
        let style_h = style.height.as_ref().and_then(|l| l.resolve(cb.height.max(1.0), fs, vp));
        let style_w = style_w.map(|w| {
            let min = style.min_width.as_ref().and_then(|l| l.resolve(cb.width, fs, vp)).unwrap_or(0.0);
            let max = style.max_width.as_ref().and_then(|l| l.resolve(cb.width, fs, vp)).unwrap_or(f32::INFINITY);
            w.clamp(min, max.max(min))
        });
        let style_h = style_h.map(|h| {
            let min = style.min_height.as_ref().and_then(|l| l.resolve(cb.height.max(1.0), fs, vp)).unwrap_or(0.0);
            let max = style.max_height.as_ref().and_then(|l| l.resolve(cb.height.max(1.0), fs, vp)).unwrap_or(f32::INFINITY);
            h.clamp(min, max.max(min))
        });

        let mut content_w;
        let (mut bx, mut by);
        if is_abs {
            content_w = style_w.unwrap_or_else(|| {
                if let (Some(l), Some(r)) = (left, right) {
                    (cb.width - l - r - ml - mr - pl - pr - 2.0 * bw).max(0.0)
                } else {
                    (cb.width - ml - mr - pl - pr - 2.0 * bw).max(0.0)
                }
            });
            let border_x = match (left, right) {
                (Some(l), _) => cb.x + l,
                (None, Some(r)) => cb.x + cb.width - r - (content_w + pl + pr + 2.0 * bw),
                _ => cb.x + ml,
            };
            let estimated_h = style_h.unwrap_or(0.0);
            let border_y = match (top, bottom) {
                (Some(t), _) => cb.y + t,
                (None, Some(b)) => cb.y + cb.height - b - estimated_h - pt - pb - 2.0 * bw,
                _ => cb.y + mt,
            };
            bx = border_x + bw + pl;
            by = border_y + bw + pt;
        } else {
            content_w = style_w.unwrap_or_else(|| (containing.width - ml - mr - pl - pr - 2.0 * bw).max(0.0));
            bx = flow.x + ml + bw + pl;
            by = flow.y + mt + bw + pt;
            if style.position == Position::Relative {
                if let Some(l) = left { bx += l; }
                if let Some(t) = top { by += t; }
            }
        }
        if content_w < 0.0 { content_w = 0.0; }

        let border_rect = RectF::new(
            bx - pl - bw,
            by - pt - bw,
            content_w + pl + pr + 2.0 * bw,
            style_h.unwrap_or(0.0) + pt + pb + 2.0 * bw,
        );
        let elem_transform = style.transform.as_ref()
            .map(|t| resolve_transform(t, border_rect, fs, vp))
            .unwrap_or(Affine2D::IDENTITY);
        let paint_affine = affine.then(elem_transform);

        // Paint background + border.
        if let Some(bg) = style.background_color {
            gfx::fill_rect(self.pixmap, paint_affine, border_rect.x, border_rect.y, border_rect.width, border_rect.height, color_to_tiny(bg, style.opacity));
        }
        if !style.background_layers.is_empty() {
            let rect = if border_rect.width > 0.0 && border_rect.height > 0.0 {
                border_rect
            } else {
                RectF::new(bx, by, content_w, self.page_rect.height.max(1.0))
            };
            for layer in style.background_layers.iter().rev() {
                let Some(url) = layer.image.clone() else { continue };
                let Some(path) = self.resolve_page_resource(&url) else { continue };
                let Some(bytes) = self.read_resource_bytes(&path) else { continue };
                let (iw, ih) = image::ImageReader::new(std::io::Cursor::new(&bytes))
                    .with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).unwrap_or((300, 200));
                for tr in css::bg_tile_rects(layer, iw as f32, ih as f32, rect) {
                    let _ = self.draw_raster(paint_affine, tr, &bytes, Fit::Stretch);
                }
            }
        }
        if style.has_border && style.border_width > 0.0 {
            gfx::stroke_rect(self.pixmap, paint_affine, border_rect.x, border_rect.y, border_rect.width, border_rect.height,
                style.border_width, color_to_tiny(style.border_color, style.opacity));
        }

        let child_pos_cb = if style.position != Position::Static || style.transform.is_some() {
            RectF::new(bx - pl - bw, by - pt - bw, content_w + pl + pr + 2.0 * bw, style_h.unwrap_or(self.page_rect.height).max(1.0))
        } else {
            pos_cb
        };

        let used_h: f32;
        if tag == "img" {
            if let Some(src) = html::attr(node, "src") {
                if let Some(path) = self.resolve_page_resource(&src) {
                    if let Some(bytes) = self.read_resource_bytes(&path) {
                        let (iw, ih) = image::ImageReader::new(std::io::Cursor::new(&bytes))
                            .with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).unwrap_or((0, 0));
                        let a_w = attr_dim(node, "width", containing.width);
                        let a_h = attr_dim(node, "height", containing.height);
                        let mut w = style_w.or(a_w);
                        let mut h = style_h.or(a_h);
                        if w.is_none() && h.is_none() {
                            w = Some(iw as f32); h = Some(ih as f32);
                        } else if w.is_none() && iw > 0 && ih > 0 {
                            w = h.map(|hh| hh * iw as f32 / ih as f32);
                        } else if h.is_none() && iw > 0 && ih > 0 {
                            h = w.map(|ww| ww * ih as f32 / iw as f32);
                        }
                        let (w, h) = (w.unwrap_or(0.0).max(0.0), h.unwrap_or(0.0).max(0.0));
                        let rect = RectF::new(bx, by, w, h);
                        let fit = if style_w.is_some() && style_h.is_some() { Fit::Stretch } else { Fit::Contain };
                        let _ = self.draw_raster(paint_affine, rect, &bytes, fit);
                        used_h = h;
                    } else { used_h = 0.0; }
                } else { used_h = 0.0; }
            } else { used_h = 0.0; }
        } else if tag == "svg" {
            let svg_raw = html::serialize_node(node);
            let base = dirname(self.page_path).to_string();
            let doc = self.doc;
            let svg_emb = svg::inline_external_images(&svg_raw, &|href: &str| {
                let path = resolve_href(&base, href);
                doc.read_resource(&path).map(|a| (*a).clone())
            });
            let (iw, ih) = svg_intrinsic(&svg_emb);
            let a_w = attr_dim(node, "width", containing.width);
            let a_h = attr_dim(node, "height", containing.height);
            let mut w = style_w.or(a_w);
            let mut h = style_h.or(a_h);
            if w.is_none() && h.is_none() { w = Some(iw); h = Some(ih); }
            else if w.is_none() { w = h.map(|hh| hh * iw / ih); }
            else if h.is_none() { h = w.map(|ww| ww * ih / iw); }
            let (w, h) = (w.unwrap_or(0.0).max(0.0), h.unwrap_or(0.0).max(0.0));
            let rect = RectF::new(bx, by, w, h);
            let svg_sized = override_svg_root_size(&svg_emb, w, h);
            let db = self.fonts.svg_db();
            if svg::render_svg_into(self.pixmap, paint_affine, rect, &svg_sized, Fit::Stretch, &db).is_ok() {
                if self.include_text {
                    let runs = svg::extract_svg_text(&svg_emb);
                    let fit_affine = paint_affine
                        .then(Affine2D::translate(bx, by))
                        .then(Affine2D::scale(w / iw, h / ih));
                    for mut tr in runs {
                        tr.rect = fit_affine.map_rect(tr.rect);
                        tr.char_start = 0; tr.char_len = 0;
                        tr.font_size *= (paint_affine.a.abs() * w / iw).max(0.1);
                        if !tr.text.is_empty() && !tr.rect.is_empty() { self.text_runs.push(tr); }
                    }
                }
                used_h = h;
            } else {
                used_h = 0.0;
            }
        } else {
            // Block container with flow + inline content.
            let mut child_flow = Flow { x: bx, y: by };
            let mut pending = String::new();
            let mut pending_links: Vec<String> = Vec::new();
            let mut child_anc = ancestors.to_vec();
            child_anc.push(node.clone());
            let content_hint = style_h.unwrap_or(self.page_rect.height.max(1.0));
            for child in html::children(node) {
                match &child.data {
                    NodeData::Text { contents } => {
                        pending.push_str(&contents.borrow());
                    }
                    NodeData::Element { .. } => {
                        let ctag = html::local_name(&child).unwrap_or_default();
                        if ctag == "br" {
                            pending.push('\u{1}');
                            continue;
                        }
                        if matches!(ctag.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
                        let cstyle = self.style_for(&child, &child_anc, Some(&style), sheet);
                        if cstyle.display == Display::None { continue; }
                        let c_abs = matches!(cstyle.position, Position::Absolute | Position::Fixed);
                        let c_block = matches!(cstyle.display, Display::Block | Display::Flex) || ctag == "img" || ctag == "svg" || ctag == "div" || ctag == "p" || ctag == "table" || ctag == "figure";
                        if c_abs {
                            let mut dummy = Flow { x: bx, y: child_flow.y };
                            let containing_child = RectF::new(bx, by, content_w, content_hint);
                            let _ = self.render_block(&child, &child_anc, Some(&style), sheet, containing_child, &mut dummy, child_pos_cb, paint_affine, None, depth + 1);
                        } else if c_block {
                            if !pending.trim().is_empty() {
                                let used = self.draw_text_block(&pending, std::mem::take(&mut pending_links), &style, bx, child_flow.y, content_w, paint_affine);
                                child_flow.y += used;
                            }
                            pending.clear();
                            let containing_child = RectF::new(bx, by, content_w, content_hint);
                            let _ = self.render_block(&child, &child_anc, Some(&style), sheet, containing_child, &mut child_flow, child_pos_cb, paint_affine, inherited_link, depth + 1);
                        } else {
                            // inline element: collect text, remember links, inline images/svg fall back to text alt
                            let link_href = if ctag == "a" || ctag == "link" { html::attr(&child, "href") } else { None };
                            if let Some(href) = link_href { if !pending_links.contains(&href) { pending_links.push(href); } }
                            if ctag == "img" {
                                if let Some(alt) = html::attr(&child, "alt") { pending.push_str(&alt); }
                            } else if ctag == "svg" {
                                // inline svg nested in inline flow: treat as block below via block path
                                if !pending.trim().is_empty() {
                                    let used = self.draw_text_block(&pending, std::mem::take(&mut pending_links), &style, bx, child_flow.y, content_w, paint_affine);
                                    child_flow.y += used;
                                }
                                pending.clear();
                                let containing_child = RectF::new(bx, by, content_w, content_hint);
                                let _ = self.render_block(&child, &child_anc, Some(&style), sheet, containing_child, &mut child_flow, child_pos_cb, paint_affine, inherited_link, depth + 1);
                            } else {
                                html::visible_text(&child).clone_into(&mut pending);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !pending.trim().is_empty() {
                let used = self.draw_text_block(&pending, pending_links, &style, bx, child_flow.y, content_w, paint_affine);
                child_flow.y += used;
            }
            let content_used = (child_flow.y - by).max(0.0);
            used_h = style_h.unwrap_or(content_used + pt + pb + 2.0 * bw);
            // If a fixed height was specified, keep the box height.
        }

        let total_h = if tag == "img" || tag == "svg" {
            used_h + pt + pb + 2.0 * bw
        } else {
            used_h
        };
        let advance = if is_abs { 0.0 } else {
            let base_y = flow.y + mt;
            let end = base_y + total_h + mb;
            let delta = end - flow.y;
            flow.y = end;
            delta
        };
        Ok(advance)
    }

    fn render_image_page(&mut self, page: &SpinePage) -> Result<()> {
        let bytes = self.doc.read_resource(&page.path).ok_or(DocError::InvalidFormat("missing image page"))?;
        let fit = Fit::Contain;
        self.draw_raster(self.root_affine, self.page_rect, &bytes, fit)
    }
}

fn render_image_page(ctx: &mut RenderCtx<'_>, page: &SpinePage) -> Result<()> {
    ctx.render_image_page(page)
}

fn render_svg_page(ctx: &mut RenderCtx<'_>, _page: &SpinePage) -> Result<()> {
    let bytes = ctx.doc.read_resource(ctx.page_path).ok_or(DocError::InvalidFormat("missing SVG page"))?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    if let Some(href) = svg::single_image_href(&text) {
        let target = if href.trim_start().starts_with("data:") || href.trim_start().starts_with('#') {
            None
        } else {
            ctx.doc.resolve_resource(ctx.page_path, &href)
        };
        if let Some(path) = target {
            if let Some(img_bytes) = ctx.doc.read_resource(&path) {
                return ctx.draw_raster(ctx.root_affine, ctx.page_rect, &img_bytes, Fit::Contain);
            }
        }
    }
    let base = dirname(ctx.page_path).to_string();
    let doc = ctx.doc;
    let embedded = svg::inline_external_images(&text, &|href: &str| {
        let path = resolve_href(&base, href);
        doc.read_resource(&path).map(|a| (*a).clone())
    });
    let db = ctx.fonts.svg_db();
    svg::render_svg_into(ctx.pixmap, ctx.root_affine, ctx.page_rect, &embedded, Fit::Contain, &db)?;
    if ctx.include_text {
        let runs = svg::extract_svg_text(&text);
        let (iw, ih) = svg_intrinsic(&embedded);
        let fitted = gfx::fit_rect(iw, ih, ctx.page_rect, Fit::Contain);
        let m = ctx.root_affine
            .then(Affine2D::translate(fitted.x, fitted.y))
            .then(Affine2D::scale(fitted.width / iw.max(0.1), fitted.height / ih.max(0.1)));
        let scale = m.max_scale();
        for mut tr in runs {
            tr.rect = m.map_rect(tr.rect);
            tr.font_size *= scale.max(0.01);
            if !tr.text.is_empty() && !tr.rect.is_empty() { ctx.text_runs.push(tr); }
        }
    }
    Ok(())
}

fn render_xhtml_page(ctx: &mut RenderCtx<'_>) -> Result<()> {
    ctx.render_xhtml_page()
}

fn collect_css_sources(node: &Handle, page_path: &str, doc: &EpubDocument, out: &mut Vec<(String, String)>, depth: usize) {
    if depth > 32 { return; }
    match &node.data {
        NodeData::Element { .. } => {
            if let Some(tag) = html::local_name(node) {
                if tag == "style" {
                    let css = html::raw_text(node);
                    if !css.trim().is_empty() {
                        out.push((dirname(page_path), css));
                    }
                    return;
                }
                if tag == "link" {
                    let rel = html::attr(node, "rel").unwrap_or_default().to_ascii_lowercase();
                    let rels: Vec<&str> = rel.split_whitespace().collect();
                    if rels.contains(&"stylesheet") && !rels.contains(&"alternate") {
                        if let Some(href) = html::attr(node, "href") {
                            if let Some(path) = doc.resolve_resource(page_path, &href) {
                                if let Some(bytes) = doc.read_resource(&path) {
                                    let css = String::from_utf8_lossy(&bytes).to_string();
                                    out.push((dirname(&path), css));
                                }
                            }
                        }
                    }
                    return;
                }
                if tag == "head" {
                    // still traverse head for style/link
                }
            }
            for c in html::children(node) {
                collect_css_sources(&c, page_path, doc, out, depth + 1);
            }
        }
        NodeData::Document => {
            for c in html::children(node) {
                collect_css_sources(&c, page_path, doc, out, depth + 1);
            }
        }
        _ => {}
    }
}
