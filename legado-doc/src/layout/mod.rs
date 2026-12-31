//! Reflowable EPUB layout and pagination engine.
//! - HTML tree via html5ever (crate::html), CSS cascade via crate::css.
//! - Text shaping/fallback via cosmic-text; box layout helpers via taffy for flex/grid.
//! - Page fragmentation, floats, tables, lists, columns, vertical writing, ruby basics.
//! - Output: page display lists + TextRun (char offsets) + pending links + anchors.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Style as CTextStyle, Weight, Wrap};
use markup5ever_rcdom::{Handle, NodeData};

use crate::api::{
    DocError, Fit, Link, LinkTarget, PageImage, RectF, ReflowOptions, Result, TextRun,
};
use crate::css::{
    self, AlignItems, BgLayer, Clear, Color, Display, EmphasisStyle, FlexDirection, Float, GradientKind,
    GradientSpec, JustifyContent, Len, ListStyleType, PageBreak, Position, Style, StyleSheet, TextAlign, VerticalAlign,
    WhiteSpace, WritingMode,
};
use crate::epub::fonts::{FaceMetrics, Fonts};
use crate::epub::{dirname, resolve_href, EpubDocument};
use crate::gfx::{self, Affine2D};
use crate::html::{self, HtmlDoc};
use crate::svg;

pub const MAX_PAGES_PER_CHAPTER: usize = 2000;
const MAX_DEPTH: usize = 64;

#[derive(Clone)]
pub enum DrawOp {
    Fill { rect: RectF, color: Color, radius: f32 },
    Stroke { rect: RectF, color: Color, width: f32, radius: f32 },
    Gradient { rect: RectF, gradient: GradientSpec, radius: f32 },
    Text(TextOp),
    Image { rect: RectF, bytes: Arc<Vec<u8>> },
    Svg { rect: RectF, svg: String },
    /// Visual transform (CSS transform / relative positioning) and optional clip.
    Group { affine: Affine2D, clip: Option<RectF>, ops: Vec<DrawOp> },
}

#[derive(Clone)]
pub struct TextOp {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub color: Color,
    pub family: String,
    pub weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub letter_spacing: f32,
    pub link: Option<String>,
    pub char_start: usize,
    pub char_len: usize,
}

#[derive(Clone)]
pub struct PendingLink {
    pub rect: RectF,
    pub href: String,
    pub target_chapter: Option<usize>,
    pub anchor: Option<String>,
    pub same_chapter: bool,
}

#[derive(Clone)]
pub struct ReflowPageData {
    pub ops: Vec<DrawOp>,
    pub text_runs: Vec<TextRun>,
    pub links: Vec<PendingLink>,
    pub start_char: usize,
    pub end_char: usize,
    pub anchors: Vec<(String, f32)>,
}

pub struct ReflowChapter {
    pub chapter_index: usize,
    pub chapter_path: String,
    pub text: String,
    pub pages: Vec<ReflowPageData>,
    pub anchors: HashMap<String, (usize, f32)>,
}

pub(crate) struct SourceText {
    text: String,
    nodes: HashMap<usize, (usize, String)>,
}

fn node_key(node: &Handle) -> usize {
    Rc::as_ptr(node) as *const () as usize
}

fn normalize_text(raw: &str, preserve: bool) -> String {
    if preserve { return raw.replace("\r\n", "\n").replace('\r', "\n"); }
    let mut out = String::with_capacity(raw.len());
    let mut last_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !last_space { out.push(' '); last_space = true; }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out
}

fn transform_text(text: &str, mode: u8) -> String {
    match mode {
        1 => {
            let up: String = text.chars().flat_map(|c| c.to_uppercase()).collect();
            if up.chars().count() == text.chars().count() { up } else { text.to_string() }
        }
        2 => {
            let low: String = text.chars().flat_map(|c| c.to_lowercase()).collect();
            if low.chars().count() == text.chars().count() { low } else { text.to_string() }
        }
        3 => {
            let mut it = text.chars();
            match it.next() {
                Some(c) => {
                    let up: String = c.to_uppercase().collect();
                    if up.chars().count() == 1 { format!("{}{}", up, it.as_str()) } else { text.to_string() }
                }
                None => String::new(),
            }
        }
        _ => text.to_string(),
    }
}

fn is_block_tag(tag: &str) -> bool {
    matches!(tag,
        "html" | "body" | "div" | "p" | "section" | "article" | "header" | "footer" | "nav" |
        "main" | "figure" | "figcaption" | "blockquote" | "ul" | "ol" | "li" | "table" | "hgroup" |
        "tr" | "td" | "th" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "pre" | "dl" | "dt" | "dd" | "object" |
        "details" | "summary" | "dialog" | "fieldset" | "menu" | "address")
}

fn is_blockish(style: &Style, tag: &str) -> bool {
    is_block_tag(tag)
        || matches!(style.display, Display::Block | Display::Table | Display::TableRow | Display::TableCell | Display::Flex | Display::Grid | Display::ListItem | Display::FlowRoot)
}

fn build_source(node: &Handle, preserve: bool, out: &mut SourceText, depth: usize) {
    if depth > MAX_DEPTH { return; }
    match &node.data {
        NodeData::Text { contents } => {
            let raw = contents.borrow();
            let mut norm = normalize_text(&raw, preserve);
            if !preserve && (out.text.is_empty() || out.text.ends_with('\n') || out.text.ends_with('\t')) {
                norm = norm.trim_start().to_string();
            }
            if !norm.is_empty() {
                let start = out.text.chars().count();
                out.text.push_str(&norm);
                out.nodes.insert(node_key(node), (start, norm));
            }
        }
        NodeData::Element { .. } => {
            let tag = html::local_name(node).unwrap_or_default();
            if matches!(tag.as_str(), "head" | "script" | "style" | "title" | "meta" | "link" | "rt" | "rp" | "defs" | "symbol") {
                return;
            }
            if tag == "br" {
                out.text.push('\n');
                return;
            }
            let pre = preserve || tag == "pre" || tag == "code";
            if tag == "svg" {
                // Include SVG <text> content in the source text layer.
                let svg_text = svg::extract_svg_text(&html::serialize_node(node));
                for tr in svg_text {
                    let norm = normalize_text(&tr.text, false);
                    if !norm.is_empty() {
                        let start = out.text.chars().count();
                        out.text.push_str(&norm);
                        out.nodes.insert(node_key(node), (start, norm));
                    }
                }
                return;
            }
            if matches!(tag.as_str(), "td" | "th") {
                if !out.text.ends_with('\n') && !out.text.is_empty() { out.text.push('\t'); }
            }
            for c in html::children(node) {
                build_source(&c, pre, out, depth + 1);
            }
            if is_block_tag(&tag) && !matches!(tag.as_str(), "td" | "th") {
                if !out.text.ends_with('\n') { out.text.push('\n'); }
            }
        }
        NodeData::Document => {
            for c in html::children(node) {
                build_source(&c, preserve, out, depth + 1);
            }
        }
        _ => {}
    }
}

pub(crate) fn chapter_source_text(doc: &EpubDocument, chapter: usize) -> Result<SourceText> {
    let page = doc.reflow_chapter_page(chapter).ok_or(DocError::PageOutOfRange(chapter))?;
    let bytes = doc.read_resource(&page.path).ok_or(DocError::InvalidFormat("missing chapter document"))?;
    let content = String::from_utf8_lossy(&bytes).to_string();
    let dom = HtmlDoc::parse(&content);
    let mut src = SourceText { text: String::new(), nodes: HashMap::new() };
    let body = html::find_first(&dom.document(), "body").unwrap_or_else(|| dom.document());
    build_source(&body, false, &mut src, 0);
    src.text = src.text.trim_end().to_string();
    Ok(src)
}

pub fn chapter_text(doc: &EpubDocument, chapter: usize) -> Result<String> {
    Ok(chapter_source_text(doc, chapter)?.text)
}

pub fn layout_chapter_cached(doc: &EpubDocument, chapter: usize, opts: &ReflowOptions) -> Result<Arc<ReflowChapter>> {
    let key = opts.key();
    if let Ok(cache) = doc.reflow_cache.lock() {
        if let Some((_, _, c)) = cache.iter().find(|(ch, k, _)| *ch == chapter && *k == key) {
            return Ok(c.clone());
        }
    }
    let c = Arc::new(layout_chapter(doc, chapter, opts)?);
    if let Ok(mut cache) = doc.reflow_cache.lock() {
        cache.retain(|(ch, k, _)| !(*ch == chapter && *k == key));
        cache.push((chapter, key, c.clone()));
        while cache.len() > 4 { cache.remove(0); }
    }
    Ok(c)
}

fn is_no_start(c: char) -> bool {
    matches!(c,
        '，' | '。' | '、' | '；' | '：' | '！' | '？' | '）' | '》' | '」' | '』' | '】' | '〉' |
        '〕' | '〗' | '｝' | '”' | '’' | '…' | '—' | '～' | '·' | '％' | '‰' | '℃' | '°' |
        '′' | '″' | '〃' | '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '%')
}

fn is_no_end(c: char) -> bool {
    matches!(c,
        '（' | '《' | '「' | '『' | '【' | '〈' | '〔' | '〖' | '｛' | '“' | '‘' | '〝' | '〞' |
        '［' | '｟' | '‹' | '(' | '[' | '{' | '￥' | '$')
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '\'' | '’' | '-' | '_' | '@' | '#' | '/' | '&' | '+')
}

fn font_family(families: &str) -> Family<'static> {
    // cosmic-text Family::Name borrows; leak-free by matching common families and using
    // a static fallback; custom families are resolved through fontdb by name lookup in shape().
    let first = families.split(',').next().unwrap_or("serif").trim().trim_matches('"').trim_matches('\'');
    match first.to_ascii_lowercase().as_str() {
        "serif" | "songti" | "simsun" | "宋体" | "times" | "times new roman" | "noto serif cjk sc" => Family::Serif,
        "sans-serif" | "sans" | "arial" | "helvetica" | "microsoft yahei" | "simhei" | "黑体" | "dengxian" => Family::SansSerif,
        "monospace" | "courier" | "courier new" => Family::Monospace,
        _ => Family::SansSerif,
    }
}

const MAX_INTERNED_FAMILIES: usize = 128;

fn intern_family(name: &str) -> Option<&'static str> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let m = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = g.get(name) { return Some(*s); }
    if g.len() >= MAX_INTERNED_FAMILIES { return None; }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    g.insert(name.to_string(), leaked);
    Some(leaked)
}

fn first_family_name(families: &str) -> String {
    families.split(',').next().unwrap_or("serif").trim().trim_matches('"').trim_matches('\'').to_string()
}

#[derive(Clone)]
struct ShapedGlyph {
    cache_key: cosmic_text::CacheKey,
    start: usize,
    x: f32,
    w: f32,
    origin_x: i32,
    origin_y: i32,
}

struct Shaped {
    width: f32,
    baseline: f32,
    line_height: f32,
    glyphs: Vec<ShapedGlyph>,
}

fn shape_text(fonts: &mut Fonts, text: &str, style: &Style) -> Shaped {
    let fs = style.font_size.max(1.0);
    let lh = style.line_height.max(fs);
    let mut attrs = Attrs::new()
        .family(font_family(&style.font_family))
        .weight(Weight(style.font_weight))
        .style(if style.italic { CTextStyle::Italic } else { CTextStyle::Normal });
    let custom = first_family_name(&style.font_family);
    let known = matches!(custom.to_ascii_lowercase().as_str(),
        "serif" | "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui");
    if !known && !custom.is_empty() {
        // Prefer a registered custom family when available; otherwise fall back to matched class.
        let db = fonts.cosmic.db();
        if db.faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(&custom))) {
            if let Some(interned) = intern_family(&custom) {
                attrs = attrs.family(Family::Name(interned));
            }
        }
    }
    let mut buffer = Buffer::new_empty(Metrics::new(fs, lh));
    buffer.set_size(None, None);
    buffer.set_wrap(Wrap::None);
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts.cosmic, false);
    let mut glyphs = Vec::new();
    let mut width = 0.0f32;
    let mut baseline = fs * 0.8;
    let mut used_lh = lh;
    for run in buffer.layout_runs() {
        baseline = run.line_y;
        used_lh = run.line_height.max(lh);
        for g in run.glyphs {
            let pg = g.physical((0.0, 0.0), 1.0);
            glyphs.push(ShapedGlyph {
                cache_key: pg.cache_key,
                start: g.start,
                x: g.x,
                w: g.w,
                origin_x: pg.x,
                origin_y: pg.y,
            });
            let end = g.x + g.w + g.x_offset * g.font_size;
            if end > width { width = end; }
        }
        if run.line_w > width { width = run.line_w; }
    }
    Shaped { width, baseline, line_height: used_lh, glyphs }
}

fn measure_width(fonts: &mut Fonts, text: &str, style: &Style) -> f32 {
    if text.is_empty() { return 0.0; }
    let extra = if style.letter_spacing.abs() > 0.001 { text.chars().count() as f32 * style.letter_spacing } else { 0.0 };
    (shape_text(fonts, text, style).width + extra).max(0.0)
}

fn char_width_table_key(style: &Style) -> String {
    format!("{}|{}|{}", style.font_weight, style.italic as u8, style.font_family)
}

/// 选出该样式实际使用的字体面并读取其 cmap/hmtx 度量（只解析小表，不 reshaping）。
fn build_face_metrics(fonts: &mut Fonts, style: &Style, key: &str) {
    let first = first_family_name(&style.font_family);
    let known = matches!(first.to_ascii_lowercase().as_str(),
        "serif" | "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui");
    let want_weight = fontdb::Weight(style.font_weight);
    let want_style = if style.italic { fontdb::Style::Italic } else { fontdb::Style::Normal };
    let parsed = {
        let db = fonts.cosmic.db();
        let mut custom: Option<String> = None;
        if !known && !first.is_empty()
            && db.faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(&first)))
        {
            custom = Some(first.clone());
        }
        let fam = if let Some(n) = &custom {
            fontdb::Family::Name(n.as_str())
        } else {
            match font_family(&style.font_family) {
                Family::Serif => fontdb::Family::Serif,
                Family::Monospace => fontdb::Family::Monospace,
                Family::Cursive => fontdb::Family::Cursive,
                Family::Fantasy => fontdb::Family::Fantasy,
                _ => fontdb::Family::SansSerif,
            }
        };
        let q = fontdb::Query { families: &[fam], weight: want_weight, stretch: fontdb::Stretch::Normal, style: want_style };
        let mut id = db.query(&q);
        if id.is_none() {
            let mut best: Option<(i32, fontdb::ID)> = None;
            for f in db.faces() {
                let mut score = (f.weight.0 as i32 - style.font_weight as i32).abs();
                let it = matches!(f.style, fontdb::Style::Italic | fontdb::Style::Oblique);
                if it != style.italic { score += 10000; }
                if best.map(|(b, _)| score < b).unwrap_or(true) { best = Some((score, f.id)); }
            }
            id = best.map(|(_, id)| id);
        }
        id.and_then(|id| db.with_face_data(id, |data, index| FaceMetrics::parse(data, index)).flatten())
    };
    fonts.face_metrics.insert(key.to_string(), parsed);
}

fn style_em_width(fonts: &mut Fonts, style: &Style, c: char) -> Option<f32> {
    let key = char_width_table_key(style);
    if !fonts.face_metrics.contains_key(&key) {
        build_face_metrics(fonts, style, &key);
    }
    fonts.face_metrics.get_mut(&key).and_then(|o| o.as_mut()).and_then(|m| m.advance_em(c))
}

fn is_cjk_ideograph(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F)
}

/// 行度量按样式缓存：DLST 输出文本只需 baseline/line_height，不必对每个文本片段重复 shaping。
fn shape_metrics(fonts: &mut Fonts, style: &Style) -> (f32, f32) {
    let key = format!("{}|{}|{}|{}|{}", style.font_size.to_bits(), style.line_height.to_bits(), style.font_weight, style.italic as u8, style.font_family);
    if let Some(v) = fonts.metrics_cache.get(&key) { return *v; }
    let fkey = char_width_table_key(style);
    if !fonts.face_metrics.contains_key(&fkey) { build_face_metrics(fonts, style, &fkey); }
    let (asc, desc) = fonts.face_metrics.get(&fkey).and_then(|o| o.as_ref())
        .map(|m| (m.ascent(), m.descent())).unwrap_or((0.8, 0.2));
    let fs = style.font_size.max(1.0);
    let lh = style.line_height.max(fs);
    let baseline = lh / 2.0 + (asc - desc) * fs / 2.0;
    let v = (baseline, lh);
    if fonts.metrics_cache.len() > 4096 { fonts.metrics_cache.clear(); }
    fonts.metrics_cache.insert(key, v);
    v
}

#[derive(Clone, Debug)]
enum TokenKind {
    Text,
    Space,
    Break,
    Image { bytes: Arc<Vec<u8>>, w: f32, h: f32 },
    Svg { svg: String, w: f32, h: f32 },
    Ruby { rt: String },
    InlineBlock {
        lines: Vec<Line>,
        width: f32,
        height: f32,
        style: Box<Style>,
        pad: (f32, f32, f32, f32),
        border: Option<(f32, Color)>,
    },
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    text: String,
    style: Style,
    link: Option<String>,
    char_start: usize,
    char_len: usize,
    width: f32,
    height: f32,
    no_start: bool,
    no_end: bool,
}

#[derive(Clone, Debug)]
struct PlacedToken {
    token: Token,
    x: f32,
    extra_spacing: f32,
    width: f32,
}

#[derive(Clone, Debug)]
struct Line {
    tokens: Vec<PlacedToken>,
    height: f32,
}

struct PendingFloat {
    rect: RectF,
    side: Float,
}

struct VertCtx {
    right: f32,
    left: f32,
    top: f32,
    bottom: f32,
    /// Right edge of the current vertical column.
    x: f32,
    /// Next glyph top inside the current column.
    y: f32,
}

struct LayoutState<'a> {
    doc: &'a EpubDocument,
    fonts: &'a mut Fonts,
    opts: &'a ReflowOptions,
    page_w: f32,
    page_h: f32,
    content_x: f32,
    content_w: f32,
    content_top: f32,
    content_bottom: f32,
    pages: Vec<ReflowPageData>,
    cur_ops: Vec<DrawOp>,
    cur_runs: Vec<TextRun>,
    cur_links: Vec<PendingLink>,
    cur_anchors: Vec<(String, f32)>,
    y: f32,
    page_start_char: usize,
    source: SourceText,
    sheet: StyleSheet,
    page_path: String,
    chapter_index: usize,
    anchors: HashMap<String, (usize, f32)>,
    width_cache: HashMap<String, f32>,
    style_cache: HashMap<usize, Style>,
    pending_margin: f32,
    floats: Vec<PendingFloat>,
    col_ctx: Option<ColumnCtx>,
    counters: HashMap<String, i32>,
    prof_measure_us: u64, prof_measure_n: u64, prof_style_us: u64, prof_style_n: u64, prof_lines_us: u64, prof_lines_n: u64, prof_miss_n: u64, prof_miss_us: u64,
}

#[derive(Clone, Copy)]
struct ColumnCtx {
    x0: f32,
    col_w: f32,
    col_h: f32,
    cols: usize,
    gap: f32,
    current: usize,
    page_top: f32,
}

impl<'a> LayoutState<'a> {
    fn new(doc: &'a EpubDocument, fonts: &'a mut Fonts, opts: &'a ReflowOptions, source: SourceText, sheet: StyleSheet, chapter_index: usize, page_path: String) -> Self {
        let (w, h) = opts.clamped().unwrap_or((600, 800));
        let page_w = w as f32;
        let page_h = h as f32;
        let content_x = opts.margin_left.max(0.0);
        let content_w = (page_w - opts.margin_left - opts.margin_right).max(40.0);
        let content_top = opts.margin_top.max(0.0);
        let content_bottom = (page_h - opts.margin_bottom).max(content_top + 20.0);
        Self {
            doc, fonts, opts, page_w, page_h, content_x, content_w, content_top, content_bottom,
            pages: Vec::new(), cur_ops: Vec::new(), cur_runs: Vec::new(), cur_links: Vec::new(),
            cur_anchors: Vec::new(), y: content_top, page_start_char: 0, source, sheet,
            page_path, chapter_index, anchors: HashMap::new(), width_cache: HashMap::new(), style_cache: HashMap::new(),
            pending_margin: 0.0, floats: Vec::new(), col_ctx: None, counters: HashMap::new(),
            prof_measure_us: 0, prof_measure_n: 0, prof_style_us: 0, prof_style_n: 0, prof_lines_us: 0, prof_lines_n: 0, prof_miss_n: 0, prof_miss_us: 0,
        }
    }

    fn measure(&mut self, text: &str, style: &Style) -> f32 {
        let t = std::time::Instant::now();
        let r = self.measure_inner(text, style);
        self.prof_measure_us += t.elapsed().as_micros() as u64;
        self.prof_measure_n += 1;
        r
    }

    fn width_key(style: &Style, text: &str) -> String {
        format!("{}|{}|{}|{}|{}", style.font_size.to_bits(), style.font_weight, style.italic as u8, style.font_family, text)
    }

    fn base_width_cached(&mut self, text: &str, style: &Style) -> f32 {
        let key = Self::width_key(style, text);
        if let Some(w) = self.fonts.width_cache.get(&key) { return *w; }
        let tm = std::time::Instant::now();
        let w = shape_text(self.fonts, text, style).width;
        self.prof_miss_n += 1;
        self.prof_miss_us += tm.elapsed().as_micros() as u64;
        if self.fonts.width_cache.len() > 65536 { self.fonts.width_cache.clear(); }
        self.fonts.width_cache.insert(key, w);
        w
    }

    fn measure_inner(&mut self, text: &str, style: &Style) -> f32 {
        if text.is_empty() { return 0.0; }
        let nchars = text.chars().count();
        let extra = nchars as f32 * style.letter_spacing;
        let fs = style.font_size.max(1.0);
        // CJK 表意字在中文正文字体中固定为 1em：直接返回字宽，避免逐字 cosmic-text shaping
        if nchars == 1 {
            let c = text.chars().next().unwrap();
            if is_cjk_ideograph(c) {
                return (fs + extra).max(0.0);
            }
            if let Some(em) = style_em_width(self.fonts, style, c) {
                return (em * fs + extra).max(0.0);
            }
            return (self.base_width_cached(text, style) + extra).max(0.0);
        }
        // 任意文本按字符度量累加（CJK 1em + 字体 cmap/hmtx 前进宽度），避免逐 token shaping
        {
            let mut sum = 0.0f32;
            let mut ok = true;
            for c in text.chars() {
                if is_cjk_ideograph(c) {
                    sum += fs;
                } else if let Some(em) = style_em_width(self.fonts, style, c) {
                    sum += em * fs;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok { return (sum + extra).max(0.0); }
        }
        (self.base_width_cached(text, style) + extra).max(0.0)
    }

    fn page_left(&self) -> f32 {
        self.col_ctx.map(|c| c.x0 + c.current as f32 * (c.col_w + c.gap)).unwrap_or(self.content_x)
    }

    fn page_width(&self) -> f32 {
        self.col_ctx.map(|c| c.col_w).unwrap_or(self.content_w)
    }

    fn col_bottom(&self) -> f32 {
        self.col_ctx.map(|c| c.page_top + c.col_h).unwrap_or(self.content_bottom)
    }

    fn emit_page(&mut self) {
        if self.cur_ops.is_empty() && self.cur_runs.is_empty() && self.cur_links.is_empty() { return; }
        if self.pages.len() >= MAX_PAGES_PER_CHAPTER {
            self.cur_ops.clear(); self.cur_runs.clear(); self.cur_links.clear();
            return;
        }
        let start = self.cur_runs.iter().map(|r| r.char_start).min().unwrap_or(self.page_start_char);
        let end = self.cur_runs.iter().map(|r| r.char_start + r.char_len).max().unwrap_or(start);
        let anchors = std::mem::take(&mut self.cur_anchors);
        for (id, y) in &anchors {
            self.anchors.insert(id.clone(), (self.pages.len(), *y));
        }
        let ops = std::mem::take(&mut self.cur_ops);
        let text_runs = std::mem::take(&mut self.cur_runs);
        let links = std::mem::take(&mut self.cur_links);
        self.pages.push(ReflowPageData { ops, text_runs, links, start_char: start, end_char: end.max(start), anchors });
    }

    fn new_page(&mut self) {
        let next_char = self.cur_runs.iter().map(|r| r.char_start + r.char_len).max()
            .unwrap_or(self.page_start_char);
        self.emit_page();
        self.y = self.content_top;
        self.page_start_char = next_char;
        self.pending_margin = 0.0;
        self.floats.clear();
    }

    fn ensure_space(&mut self, h: f32) -> bool {
        let bottom = self.col_bottom();
        if self.y + h > bottom + 0.5 && self.y > self.content_top + 0.5 {
            if self.col_ctx.is_some() {
                self.next_column();
            } else {
                self.new_page();
            }
            return true;
        }
        false
    }

    fn next_column(&mut self) {
        let Some(mut c) = self.col_ctx else { self.new_page(); return; };
        if c.current + 1 < c.cols {
            c.current += 1;
            self.col_ctx = Some(c);
            self.y = c.page_top;
            self.pending_margin = 0.0;
            self.floats.clear();
        } else {
            self.col_ctx = None;
            self.new_page();
            let mut nc = c;
            nc.current = 0;
            nc.page_top = self.content_top;
            nc.col_h = self.content_bottom - self.content_top;
            self.col_ctx = Some(nc);
            self.y = self.content_top;
        }
    }

    fn add_anchor(&mut self, node: &Handle) {
        if let Some(id) = html::attr(node, "id").or_else(|| html::attr(node, "name")) {
            if !id.is_empty() {
                self.cur_anchors.push((id, self.y));
            }
        }
    }

    fn style_for(&mut self, node: &Handle, ancestors: &[Handle], parent: Option<&Style>) -> Style {
        let key = Rc::as_ptr(node) as usize;
        if let Some(s) = self.style_cache.get(&key) { return s.clone(); }
        let t = std::time::Instant::now();
        let r = self.style_for_inner(node, ancestors, parent);
        self.prof_style_us += t.elapsed().as_micros() as u64;
        self.prof_style_n += 1;
        self.style_cache.insert(key, r.clone());
        r
    }

    fn style_for_inner(&mut self, node: &Handle, ancestors: &[Handle], parent: Option<&Style>) -> Style {
        let tag = html::local_name(node).unwrap_or_default();
        let inline = html::attr(node, "style").unwrap_or_default();
        let matched = self.sheet.collect_for(node, ancestors, &inline);
        let viewport = (self.page_w, self.page_h);
        let mut s = Style::compute_with_base(&tag, parent, &matched, viewport, &self.fonts.aliases, self.opts.font_size);
        if html::attr(node, "hidden").is_some() && !matched.iter().any(|(n, _, _)| n == "display") && !inline.to_ascii_lowercase().contains("display") {
            s.display = Display::None;
        }
        // User reader settings: base body font family/size override root default when CSS doesn't set explicit values.
        if parent.is_none() {
            if s.font_family == "serif" && !self.opts.font_family.is_empty() {
                s.font_family = self.opts.font_family.clone();
            }
            if (s.font_size - self.opts.font_size).abs() < 0.01 {
                s.line_height = s.font_size * self.opts.line_height.max(1.0);
            }
        }
        s
    }

    fn apply_counters(&mut self, style: &Style) {
        for name in &style.counter_reset {
            self.counters.insert(name.clone(), 0);
        }
        for name in &style.counter_increment {
            let v = self.counters.entry(name.clone()).or_insert(0);
            *v += 1;
        }
    }

    fn resolve_content(&self, raw: &str) -> String {
        let mut out = String::new();
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let ch = chars[i];
            if ch == '"' || ch == '\'' {
                let q = ch;
                i += 1;
                while i < chars.len() && chars[i] != q {
                    if chars[i] == '\\' && i + 1 < chars.len() { i += 1; out.push(chars[i]); i += 1; continue; }
                    out.push(chars[i]);
                    i += 1;
                }
                i += 1;
            } else if ch.is_alphabetic() || ch == '-' {
                let st = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-') { i += 1; }
                let name: String = chars[st..i].iter().collect::<String>().to_ascii_lowercase();
                if i < chars.len() && chars[i] == '(' {
                    let mut d = 1i32;
                    i += 1;
                    let st2 = i;
                    while i < chars.len() && d > 0 {
                        if chars[i] == '(' { d += 1; } else if chars[i] == ')' { d -= 1; if d == 0 { break; } }
                        i += 1;
                    }
                    let inner: String = chars[st2..i].iter().collect();
                    if i < chars.len() { i += 1; }
                    if name == "counter" {
                        let parts: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
                        let cname = parts.get(0).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
                        let val = *self.counters.get(&cname).unwrap_or(&0);
                        let st = parts.get(1).copied().unwrap_or("decimal").to_ascii_lowercase();
                        match st.as_str() {
                            "decimal-leading-zero" => out.push_str(&format!("{:02}", val.max(0))),
                            "lower-alpha" => out.push_str(&alpha_num(val)),
                            "upper-alpha" => out.push_str(&alpha_num(val).to_uppercase()),
                            "lower-roman" => out.push_str(&roman(val.max(0) as u16).to_lowercase()),
                            "upper-roman" => out.push_str(&roman(val.max(0) as u16)),
                            _ => out.push_str(&val.to_string()),
                        }
                    }
                }
            } else {
                i += 1;
            }
        }
        out
    }

    fn pseudo_tokens(&mut self, host: &Handle, ancestors: &[Handle], host_style: &Style, which: &str) -> Option<Vec<Token>> {
        let decls = self.sheet.collect_pseudo(host, ancestors, which);
        if decls.is_empty() { return None; }
        let aliases = self.fonts.aliases.clone();
        let pstyle = Style::compute_with_base(which, Some(host_style), &decls, (self.page_w, self.page_h), &aliases, self.opts.font_size);
        let raw = pstyle.content.clone()?;
        let text = self.resolve_content(&raw);
        if text.is_empty() { return None; }
        let mut toks = self.text_tokens_for(&text, &pstyle, None, 0);
        for t in &mut toks { t.char_start = 0; t.char_len = 0; }
        let vp = (self.page_w, self.page_h);
        let spacing = pstyle.margin_right.resolve(100.0, pstyle.font_size, vp).unwrap_or(0.0).max(0.0)
            + pstyle.padding_right.resolve(100.0, pstyle.font_size, vp).unwrap_or(0.0).max(0.0)
            + pstyle.padding_left.resolve(100.0, pstyle.font_size, vp).unwrap_or(0.0).max(0.0)
            + pstyle.margin_left.resolve(100.0, pstyle.font_size, vp).unwrap_or(0.0).max(0.0);
        if spacing > 0.5 {
            toks.push(Token {
                kind: TokenKind::Space, text: String::new(), style: pstyle.clone(), link: None,
                char_start: 0, char_len: 0, width: spacing, height: pstyle.line_height,
                no_start: false, no_end: false,
            });
        }
        Some(toks)
    }

    fn node_has_block_descendant(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, depth: usize) -> bool {
        if depth > 4 { return false; }
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        for c in html::children(node) {
            let Some(t) = html::local_name(&c) else { continue };
            if matches!(t.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
            let cs = self.style_for(&c, &child_anc, Some(style));
            if cs.display == Display::None { continue; }
            if is_blockish(&cs, &t) || t == "img" || t == "svg" { return true; }
            if self.node_has_block_descendant(&c, &child_anc, &cs, depth + 1) { return true; }
        }
        false
    }

    fn intrinsic_width(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, depth: usize) -> f32 {
        if depth > 8 { return 0.0; }
        let vp = (self.page_w, self.page_h);
        let fs = style.font_size;
        let pl = style.padding_left.resolve(self.page_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pr = style.padding_right.resolve(self.page_w, fs, vp).unwrap_or(0.0).max(0.0);
        let bw = style.border_left.map(|s| s.width).unwrap_or(0.0) + style.border_right.map(|s| s.width).unwrap_or(0.0);
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let has_block_kid = html::children(node).iter().any(|c| {
            let ct = html::local_name(c).unwrap_or_default();
            if matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { return false; }
            let cs = if matches!(c.data, NodeData::Text { .. }) { style.clone() } else { self.style_for(c, &child_anc, Some(style)) };
            cs.display != Display::None && is_blockish(&cs, &ct)
        });
        let inner = if let Some(t) = html::local_name(node) {
            if matches!(t.as_str(), "img" | "svg" | "image") { return 0.0; }
            if !has_block_kid {
                let mut toks = Vec::new();
                if let Some(t) = self.pseudo_tokens(node, ancestors, style, "before") { toks.extend(t); }
                for c in html::children(node) {
                    let ct = html::local_name(&c).unwrap_or_default();
                    if matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
                    let cs = if matches!(c.data, NodeData::Text { .. }) { style.clone() } else { self.style_for(&c, &child_anc, Some(style)) };
                    if cs.display == Display::None { continue; }
                    self.inline_tokens(&c, &child_anc, style, None, &mut toks, 0);
                }
                if let Some(t) = self.pseudo_tokens(node, ancestors, style, "after") { toks.extend(t); }
                toks.iter().map(|t| t.width).sum::<f32>()
            } else {
                let pseudo_w = self.pseudo_tokens(node, ancestors, style, "before")
                    .map(|toks| toks.iter().map(|t| t.width).sum::<f32>())
                    .unwrap_or(0.0);
                let mut max_w = 0.0f32;
                let mut chunk = String::new();
                for c in html::children(node) {
                    let ct = html::local_name(&c).unwrap_or_default();
                    if matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
                    let cs = if matches!(c.data, NodeData::Text { .. }) { style.clone() } else { self.style_for(&c, &child_anc, Some(style)) };
                    if cs.display == Display::None { continue; }
                    if is_blockish(&cs, &ct) {
                        if !chunk.trim().is_empty() {
                            let txt = normalize_text(&chunk, false);
                            max_w = max_w.max(self.measure(txt.trim(), style));
                            chunk.clear();
                        }
                        max_w = max_w.max(self.intrinsic_width(&c, &child_anc, &cs, depth + 1));
                    } else {
                        chunk.push_str(&html::visible_text(&c));
                    }
                }
                if !chunk.trim().is_empty() {
                    let txt = normalize_text(&chunk, false);
                    max_w = max_w.max(self.measure(txt.trim(), style));
                }
                max_w + pseudo_w
            }
        } else {
            let txt = normalize_text(&html::visible_text(node), false);
            self.measure(txt.trim(), style)
        };
        inner + pl + pr + bw
    }

    fn measure_box_height(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, outer_w: f32, depth: usize) -> f32 {
        if depth > 8 { return style.line_height.max(1.0); }
        let vp = (self.page_w, self.page_h);
        let fs = style.font_size;
        let pt = style.padding_top.resolve(outer_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pr = style.padding_right.resolve(outer_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pb = style.padding_bottom.resolve(outer_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pl = style.padding_left.resolve(outer_w, fs, vp).unwrap_or(0.0).max(0.0);
        let bw_t = style.border_top.map(|s| s.width).unwrap_or(0.0);
        let bw_r = style.border_right.map(|s| s.width).unwrap_or(0.0);
        let bw_b = style.border_bottom.map(|s| s.width).unwrap_or(0.0);
        let bw_l = style.border_left.map(|s| s.width).unwrap_or(0.0);
        let content_w = (outer_w - pl - pr - bw_l - bw_r).max(20.0);
        if let Some(h) = style.height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp)) {
            return h + pt + pb + bw_t + bw_b;
        }
        let mut h = 0.0f32;
        match &node.data {
            NodeData::Text { .. } => {
                let txt = normalize_text(&html::visible_text(node), false);
                let toks = self.text_tokens_for(txt.trim(), style, None, 0);
                let lines = self.build_lines(toks, content_w, content_w, style.text_align, style.line_height);
                h = lines.iter().map(|l| l.height).sum();
            }
            NodeData::Element { .. } => {
                let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
                let mut inline_buf: Vec<Token> = Vec::new();
                let mut inline_style: Option<Style> = None;
                for c in html::children(node) {
                    let ct = html::local_name(&c).unwrap_or_default();
                    if matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
                    let cs = if matches!(c.data, NodeData::Text { .. }) { style.clone() } else { self.style_for(&c, &child_anc, Some(style)) };
                    if cs.display == Display::None { continue; }
                    if is_blockish(&cs, &ct) {
                        if !inline_buf.is_empty() {
                            let ls = inline_style.take().unwrap_or_else(|| style.clone());
                            let lines = self.build_lines(std::mem::take(&mut inline_buf), content_w, content_w, ls.text_align, ls.line_height);
                            h += lines.iter().map(|l| l.height).sum::<f32>();
                        }
                        let cm = cs.margin_top.resolve(content_w, cs.font_size, vp).unwrap_or(0.0).max(0.0);
                        let cmb = cs.margin_bottom.resolve(content_w, cs.font_size, vp).unwrap_or(0.0).max(0.0);
                        let cml = cs.margin_left.resolve(content_w, cs.font_size, vp).unwrap_or(0.0).max(0.0);
                        let cmr = cs.margin_right.resolve(content_w, cs.font_size, vp).unwrap_or(0.0).max(0.0);
                        let cw = (content_w - cml - cmr).max(20.0);
                        h += cm + self.measure_box_height(&c, &child_anc, &cs, cw, depth + 1) + cmb;
                    } else {
                        if inline_style.is_none() { inline_style = Some(cs.clone()); }
                        self.inline_tokens(&c, &child_anc, style, None, &mut inline_buf, 0);
                    }
                }
                if !inline_buf.is_empty() {
                    let lines = self.build_lines(inline_buf, content_w, content_w, style.text_align, style.line_height);
                    h += lines.iter().map(|l| l.height).sum::<f32>();
                }
                if h <= 0.0 { h = 0.0; }
            }
            _ => {}
        }
        let mut total = h + pt + pb + bw_t + bw_b;
        if let Some(minh) = style.min_height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp)) {
            total = total.max(minh + pt + pb + bw_t + bw_b);
        }
        if let Some(maxh) = style.max_height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp)) {
            total = total.min(maxh + pt + pb + bw_t + bw_b);
        }
        total.max(1.0)
    }

    fn box_fragment_ops(&self, style: &Style, rect: RectF, first: bool, last: bool) -> Vec<DrawOp> {
        let mut ops = Vec::new();
        let r = style.radius_for(rect.width, rect.height);
        if let Some(c) = style.background_color {
            ops.push(DrawOp::Fill { rect, color: c, radius: r });
        }
        if !style.background_layers.is_empty() {
            ops.extend(self.background_ops(&style.background_layers, rect, r));
        }
        let bt = if first { style.border_top.map(|s| s.width).unwrap_or(0.0) } else { 0.0 };
        let bb = if last { style.border_bottom.map(|s| s.width).unwrap_or(0.0) } else { 0.0 };
        if first {
            if let Some(t) = style.border_top {
                if t.width > 0.0 { ops.push(DrawOp::Fill { rect: RectF::new(rect.x, rect.y, rect.width, t.width), color: t.color, radius: 0.0 }); }
            }
        }
        if last {
            if let Some(b) = style.border_bottom {
                if b.width > 0.0 { ops.push(DrawOp::Fill { rect: RectF::new(rect.x, rect.y + rect.height - b.width, rect.width, b.width), color: b.color, radius: 0.0 }); }
            }
        }
        let iy0 = rect.y + bt;
        let iy1 = rect.y + rect.height - bb;
        if iy1 > iy0 + 0.01 {
            if let Some(l) = style.border_left {
                if l.width > 0.0 { ops.push(DrawOp::Fill { rect: RectF::new(rect.x, iy0, l.width, iy1 - iy0), color: l.color, radius: 0.0 }); }
            }
            if let Some(rr) = style.border_right {
                if rr.width > 0.0 { ops.push(DrawOp::Fill { rect: RectF::new(rect.x + rect.width - rr.width, iy0, rr.width, iy1 - iy0), color: rr.color, radius: 0.0 }); }
            }
        }
        ops
    }

    fn push_box_decor(&mut self, style: &Style, rect: RectF) {
        let r = style.radius_for(rect.width, rect.height);
        let sh = box_shadow_ops(style, rect, r);
        self.cur_ops.extend(sh);
        if let Some(c) = style.background_color {
            self.cur_ops.push(DrawOp::Fill { rect, color: c, radius: r });
        }
        if !style.background_layers.is_empty() {
            let ops = self.background_ops(&style.background_layers, rect, r);
            self.cur_ops.extend(ops);
        }
        let bops = box_border_ops(style, rect, r);
        self.cur_ops.extend(bops);
    }

    fn resolve_resource(&self, href: &str) -> Option<String> {
        self.doc.resolve_resource(&self.page_path, href)
    }

    fn collect_css(&mut self, dom: &HtmlDoc) {
        let mut sources: Vec<(String, String)> = Vec::new();
        let page = match self.doc.reflow_chapter_page(self.chapter_index) { Some(p) => p, None => return };
        collect_css_sources(&dom.document(), &page.path, self.doc, &mut sources, 0);
        for (base, css) in sources {
            let sheet = css::parse_stylesheet(&css, (self.page_w, self.page_h));
            for ff in &sheet.font_faces {
                let path = if base.is_empty() {
                    resolve_href(&dirname(&self.page_path), &ff.url)
                } else {
                    resolve_href(&base, &ff.url)
                };
                if let Some(bytes) = self.doc.read_resource(&path) {
                    self.fonts.add_font_as_path(&ff.family, &path, (*bytes).clone());
                }
            }
            self.sheet.variables.extend(sheet.variables.iter().map(|(k, v)| (k.clone(), v.clone())));
            for mut rule in sheet.rules {
                rule.order = self.sheet.rules.len();
                self.sheet.rules.push(rule);
            }
            self.sheet.font_faces.extend(sheet.font_faces);
        }
    }

    fn apply_page_margin(&mut self) {
        if self.opts.margin_top != 0.0 || self.opts.margin_bottom != 0.0 || self.opts.margin_left != 0.0 || self.opts.margin_right != 0.0 {
            return;
        }
        if let Some((t, r, b, l)) = self.sheet.page_margin {
            let max_h = self.page_h * 0.4;
            let max_w = self.page_w * 0.4;
            let t = t.max(0.0).min(max_h);
            let b = b.max(0.0).min(max_h);
            let l = l.max(0.0).min(max_w);
            let r = r.max(0.0).min(max_w);
            self.content_x = l;
            self.content_w = (self.page_w - l - r).max(40.0);
            self.content_top = t;
            self.content_bottom = (self.page_h - b).max(t + 20.0);
            self.y = self.content_top;
        }
    }

    fn add_link(&mut self, rect: RectF, href: &str) {
        let href = href.trim();
        if href.is_empty() { return; }
        let low = href.to_ascii_lowercase();
        if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("mailto:") {
            self.cur_links.push(PendingLink { rect, href: href.to_string(), target_chapter: None, anchor: None, same_chapter: false });
            return;
        }
        let (clean, frag) = match href.split_once('#') {
            Some((a, b)) => (a, Some(b.to_string())),
            None => (href, None),
        };
        if clean.is_empty() {
            self.cur_links.push(PendingLink { rect, href: href.to_string(), target_chapter: Some(self.chapter_index), anchor: frag, same_chapter: true });
            return;
        }
        let full = resolve_href(&dirname(&self.page_path), clean);
        let key = crate::epub::norm_key(&full);
        let target_ch = (0..self.doc.reflow_chapter_count())
            .find(|&i| self.doc.reflow_chapter_path(i).map(|p| crate::epub::norm_key(p) == key).unwrap_or(false));
        self.cur_links.push(PendingLink {
            rect, href: href.to_string(), target_chapter: target_ch, anchor: frag,
            same_chapter: target_ch == Some(self.chapter_index),
        });
    }
}

fn collect_css_sources(node: &Handle, page_path: &str, doc: &EpubDocument, out: &mut Vec<(String, String)>, depth: usize) {
    if depth > 32 { return; }
    match &node.data {
        NodeData::Element { .. } => {
            if let Some(tag) = html::local_name(node) {
                if tag == "style" {
                    let css = html::raw_text(node);
                    if !css.trim().is_empty() { out.push((dirname(page_path), css)); }
                    return;
                }
                if tag == "link" {
                    let rel = html::attr(node, "rel").unwrap_or_default().to_ascii_lowercase();
                    let rels: Vec<&str> = rel.split_whitespace().collect();
                    if rels.contains(&"stylesheet") && !rels.contains(&"alternate") {
                        if let Some(href) = html::attr(node, "href") {
                            if let Some(path) = doc.resolve_resource(page_path, &href) {
                                if let Some(bytes) = doc.read_resource(&path) {
                                    out.push((dirname(&path), String::from_utf8_lossy(&bytes).to_string()));
                                }
                            }
                        }
                    }
                    return;
                }
            }
            for c in html::children(node) { collect_css_sources(&c, page_path, doc, out, depth + 1); }
        }
        NodeData::Document => { for c in html::children(node) { collect_css_sources(&c, page_path, doc, out, depth + 1); } }
        _ => {}
    }
}

pub fn layout_chapter(doc: &EpubDocument, chapter: usize, opts: &ReflowOptions) -> Result<ReflowChapter> {
    let t_all = std::time::Instant::now();
    let page = doc.reflow_chapter_page(chapter).ok_or(DocError::PageOutOfRange(chapter))?;
    let bytes = doc.read_resource(&page.path).ok_or(DocError::InvalidFormat("missing chapter document"))?;
    let content = String::from_utf8_lossy(&bytes).to_string();
    let dom = HtmlDoc::parse(&content);
    // EPUB 内嵌脚本：执行 <script> 后再建文本源与样式，脚本修改后的 DOM 直接参与排版
    crate::epub::script::run_page_scripts(doc, &page.path, &dom);
    let mut source = SourceText { text: String::new(), nodes: HashMap::new() };
    let body = html::find_first(&dom.document(), "body").unwrap_or_else(|| dom.document());
    build_source(&body, false, &mut source, 0);
    let t_parse = t_all.elapsed().as_millis();
    let t_font0 = std::time::Instant::now();
    let mut guard = doc.fonts.lock().map_err(|_| DocError::Io("font lock poisoned"))?;
    let mut font_init = 0u128;
    if guard.is_none() { *guard = Some(Fonts::new_prefer(doc.font_dir(), doc.embedded_fonts(), opts.font_file.as_deref())); font_init = t_font0.elapsed().as_millis(); }
    let fonts = guard.as_mut().ok_or(DocError::Io("font init failed"))?;
    if let Some(ff) = &opts.font_file {
        if let Some(fam) = fonts.ensure_font_file(ff) {
            fonts.add_alias("legado-user", &fam);
            fonts.add_alias("serif", &fam);
        }
    }
    let t_setup = std::time::Instant::now();
    let sheet = StyleSheet::default();
    let mut st = LayoutState::new(doc, fonts, opts, source, sheet, chapter, page.path.clone());
    st.collect_css(&dom);
    st.apply_page_margin();
    let ms_setup = t_setup.elapsed().as_millis();
    let t_layout = std::time::Instant::now();
    let html_node = html::find_first(&dom.document(), "html");
    let mut ancestors: Vec<Handle> = Vec::new();
    if let Some(h) = &html_node { if !Rc::ptr_eq(h, &body) { ancestors.push(h.clone()); } }
    let html_style = html_node.as_ref().filter(|h| !Rc::ptr_eq(h, &body)).map(|h| st.style_for(h, &[], None));
    let body_style = st.style_for(&body, &ancestors, html_style.as_ref());
    let containing = RectF::new(st.content_x, st.content_top, st.content_w, st.content_bottom - st.content_top);
    st.layout_block(&body, &ancestors, Some(&body_style), containing, 0);
    let ms_layout = t_layout.elapsed().as_millis();
    let t_emit = std::time::Instant::now();
    st.emit_page();
    let ms_emit = t_emit.elapsed().as_millis();
    eprintln!("layout_chapter ch={} pages={} parse_ms={} font_init_ms={} setup_ms={} layout_ms={} emit_ms={} total_ms={} measure_ms={} n={} style_ms={} ns={} lines_ms={} nl={} miss_n={} miss_ms={}", chapter, st.pages.len(), t_parse, font_init, ms_setup, ms_layout, ms_emit, t_all.elapsed().as_millis(), st.prof_measure_us/1000, st.prof_measure_n, st.prof_style_us/1000, st.prof_style_n, st.prof_lines_us/1000, st.prof_lines_n, st.prof_miss_n, st.prof_miss_us/1000);
    if st.pages.is_empty() {
        st.pages.push(ReflowPageData { ops: Vec::new(), text_runs: Vec::new(), links: Vec::new(), start_char: 0, end_char: 0, anchors: Vec::new() });
    }
    // Body/canvas background color and layers paint under every page of the chapter.
    let page_rect = RectF::new(0.0, 0.0, st.page_w, st.page_h);
    let mut bg_ops: Vec<DrawOp> = Vec::new();
    if let Some(bg) = body_style.background_color {
        bg_ops.push(DrawOp::Fill { rect: page_rect, color: bg, radius: 0.0 });
    }
    if !body_style.background_layers.is_empty() {
        bg_ops.extend(st.background_ops(&body_style.background_layers, page_rect, 0.0));
    }
    if !bg_ops.is_empty() {
        for p in &mut st.pages {
            p.ops.splice(0..0, bg_ops.iter().cloned());
        }
    }
    let text = st.source.text.trim_end().to_string();
    Ok(ReflowChapter { chapter_index: chapter, chapter_path: page.path.clone(), text, pages: st.pages, anchors: st.anchors })
}

// ---------------- inline collection ----------------
impl<'a> LayoutState<'a> {
    fn inline_tokens(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, link: Option<String>, out: &mut Vec<Token>, depth: usize) {
        if depth > MAX_DEPTH { return; }
        match &node.data {
            NodeData::Text { contents } => {
                let Some((start, norm)) = self.source.nodes.get(&node_key(node)).cloned() else {
                    let raw = contents.borrow();
                    let norm = normalize_text(&raw, false);
                    if norm.is_empty() { return; }
                    self.push_text_tokens(&norm, style, link, 0, &mut Vec::new(), out);
                    return;
                };
                self.push_text_tokens(&norm, style, link, start, &mut Vec::new(), out);
            }
            NodeData::Element { .. } => {
                let tag = html::local_name(node).unwrap_or_default();
                if matches!(tag.as_str(), "script" | "style" | "head" | "title" | "meta" | "link" | "rt" | "rp" | "defs" | "symbol") { return; }
                if tag == "br" {
                    out.push(Token { kind: TokenKind::Break, text: String::new(), style: style.clone(), link: None, char_start: 0, char_len: 0, width: 0.0, height: style.line_height, no_start: false, no_end: false });
                    return;
                }
                let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
                let mut cstyle = self.style_for(node, ancestors, Some(style));
                if cstyle.display == Display::None { return; }
                if cstyle.display == Display::Inline && !cstyle.underline && cstyle.border_bottom.map(|s| s.width > 0.0).unwrap_or(false) {
                    cstyle.underline = true;
                }
                let mut clink = link.clone();
                if tag == "a" || tag == "link" {
                    if let Some(href) = html::attr(node, "href") { clink = Some(href); }
                }
                if cstyle.display == Display::InlineBlock && !matches!(tag.as_str(), "img" | "svg" | "image" | "ruby" | "rt") {
                    let fs = cstyle.font_size.max(1.0);
                    let vp = (self.page_w, self.page_h);
                    let avail = self.page_width();
                    let pt = cstyle.padding_top.resolve(avail, fs, vp).unwrap_or(0.0).max(0.0);
                    let pr = cstyle.padding_right.resolve(avail, fs, vp).unwrap_or(0.0).max(0.0);
                    let pb = cstyle.padding_bottom.resolve(avail, fs, vp).unwrap_or(0.0).max(0.0);
                    let pl = cstyle.padding_left.resolve(avail, fs, vp).unwrap_or(0.0).max(0.0);
                    let border = if cstyle.has_border && cstyle.border_width > 0.0 { Some((cstyle.border_width, cstyle.border_color)) } else { None };
                    let bw = border.map(|(w, _)| w).unwrap_or(0.0);
                    let mut inner: Vec<Token> = Vec::new();
                    for c in html::children(node) {
                        self.inline_tokens(&c, &child_anc, &cstyle, clink.clone(), &mut inner, depth + 1);
                    }
                    if inner.is_empty() { return; }
                    let explicit_w = cstyle.width.as_ref().and_then(|l| l.resolve(avail, fs, vp));
                    let pref = inner.iter().filter(|t| !matches!(t.kind, TokenKind::Break)).map(|t| t.width).sum::<f32>();
                    let content_w = explicit_w.unwrap_or_else(|| pref.min(avail)).max(1.0);
                    let lines = self.build_lines(inner, content_w, content_w, cstyle.text_align, cstyle.line_height);
                    let measured_h = lines.iter().map(|l| l.height).sum::<f32>().max(cstyle.line_height);
                    let explicit_h = cstyle.height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp));
                    let content_h = explicit_h.unwrap_or(measured_h).max(1.0);
                    let width = content_w + pl + pr + 2.0 * bw;
                    let height = content_h + pt + pb + 2.0 * bw;
                    out.push(Token {
                        kind: TokenKind::InlineBlock { lines, width, height, style: Box::new(cstyle.clone()), pad: (pt, pr, pb, pl), border },
                        text: String::new(), style: cstyle.clone(), link: clink, char_start: 0, char_len: 0,
                        width, height, no_start: false, no_end: false,
                    });
                    return;
                }
                if tag == "img" || (tag == "video" && html::attr(node, "poster").is_some()) {
                    let src_attr = if tag == "video" { html::attr(node, "poster") } else { html::attr(node, "src") };
                    if let Some(src) = src_attr {
                        if let Some(path) = self.resolve_resource(&src) {
                            if let Some(bytes) = self.doc.read_resource(&path) {
                                let (iw, ih) = image_dims(&bytes).unwrap_or((300, 200));
                                let attr_w = attr_len(node, "width", self.page_width(), style.font_size);
                                let attr_h = attr_len(node, "height", self.page_h, style.font_size);
                                let cw = cstyle.width.as_ref().and_then(|l| l.resolve(self.page_width(), style.font_size, (self.page_w, self.page_h)));
                                let ch = cstyle.height.as_ref().and_then(|l| l.resolve(self.page_h, style.font_size, (self.page_w, self.page_h)));
                                let mut w = cw.or(attr_w).unwrap_or(iw as f32);
                                let mut h = ch.or(attr_h).unwrap_or(ih as f32);
                                if cw.is_none() && ch.is_some() && iw > 0 { w = h * iw as f32 / ih.max(1) as f32; }
                                if ch.is_none() && cw.is_some() && ih > 0 { h = w * ih as f32 / iw.max(1) as f32; }
                                let maxw = self.page_width();
                                if w > maxw && w > 0.0 { h *= maxw / w; w = maxw; }
                                let maxh = (self.content_bottom - self.content_top).max(40.0);
                                if h > maxh && h > 0.0 { w *= maxh / h; h = maxh; }
                                if w <= 0.0 || h <= 0.0 { return; }
                                if path.to_ascii_lowercase().ends_with(".svg") {
                                    let svg = String::from_utf8_lossy(&bytes).to_string();
                                    out.push(Token { kind: TokenKind::Svg { svg, w, h }, text: String::new(), style: cstyle.clone(), link: clink, char_start: 0, char_len: 0, width: w, height: h, no_start: false, no_end: false });
                                } else {
                                    out.push(Token { kind: TokenKind::Image { bytes, w, h }, text: String::new(), style: cstyle.clone(), link: clink, char_start: 0, char_len: 0, width: w, height: h, no_start: false, no_end: false });
                                }
                            }
                        }
                    }
                    return;
                }
                if tag == "svg" {
                    let raw = html::serialize_node(node);
                    let base = dirname(&self.page_path).to_string();
                    let doc = self.doc;
                    let emb = svg::inline_external_images(&raw, &|href: &str| {
                        doc.read_resource(&resolve_href(&base, href)).map(|a| (*a).clone())
                    });
                    let (iw, ih) = svg_intrinsic(&emb);
                    let cw = cstyle.width.as_ref().and_then(|l| l.resolve(self.page_width(), style.font_size, (self.page_w, self.page_h)));
                    let ch = cstyle.height.as_ref().and_then(|l| l.resolve(self.page_h, style.font_size, (self.page_w, self.page_h)));
                    let mut w = cw.unwrap_or(iw); let mut h = ch.unwrap_or(ih);
                    if cw.is_none() && ch.is_some() { w = h * iw / ih.max(0.1); }
                    if ch.is_none() && cw.is_some() { h = w * ih / iw.max(0.1); }
                    let maxw = self.page_width();
                    if w > maxw && w > 0.0 { h *= maxw / w; w = maxw; }
                    let maxh = (self.content_bottom - self.content_top).max(40.0);
                    if h > maxh && h > 0.0 { w *= maxh / h; h = maxh; }
                    out.push(Token { kind: TokenKind::Svg { svg: emb, w, h }, text: String::new(), style: cstyle.clone(), link: clink, char_start: 0, char_len: 0, width: w, height: h, no_start: false, no_end: false });
                    return;
                }
                if tag == "ruby" {
                    let mut base = String::new();
                    let mut rt = String::new();
                    for c in html::children(node) {
                        let t = html::local_name(&c).unwrap_or_default();
                        if t == "rt" { rt.push_str(&html::text_of(&c)); }
                        else if t == "rp" { }
                        else { base.push_str(&html::visible_text(&c)); }
                    }
                    let base = normalize_text(&base, false);
                    let rt = normalize_text(&rt, false);
                    if !base.is_empty() {
                        let start = self.find_text_start(node).unwrap_or(0);
                        let mut bstyle = cstyle.clone();
                        bstyle.is_ruby_text = false;
                        let tokens = self.text_tokens_for(&base, &bstyle, clink, start);
                        let mut first = true;
                        for mut t in tokens {
                            if first && !rt.is_empty() && matches!(t.kind, TokenKind::Text) {
                                t.kind = TokenKind::Ruby { rt: rt.clone() };
                                t.height = (t.style.line_height + t.style.font_size * 0.55 * 1.05).max(t.height);
                                first = false;
                            }
                            out.push(t);
                        }
                    }
                    return;
                }
                // inline children
                for c in html::children(node) {
                    self.inline_tokens(&c, &child_anc, &cstyle, clink.clone(), out, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn find_text_start(&self, node: &Handle) -> Option<usize> {
        if let Some((s, _)) = self.source.nodes.get(&node_key(node)) { return Some(*s); }
        for c in html::children(node) {
            if let Some(s) = self.find_text_start(&c) { return Some(s); }
        }
        None
    }

    fn push_text_tokens(&mut self, norm: &str, style: &Style, link: Option<String>, start: usize, _extra: &mut Vec<Token>, out: &mut Vec<Token>) {
        let tokens = self.text_tokens_for(norm, style, link, start);
        out.extend(tokens);
    }

    fn text_tokens_for(&mut self, norm: &str, style: &Style, link: Option<String>, start: usize) -> Vec<Token> {
        let mut out = Vec::new();
        let chars: Vec<char> = norm.chars().collect();
        let mut i = 0usize;
        let unit = |text: String, cs: usize, kind: TokenKind, no_start: bool, no_end: bool, w: f32, h: f32, out: &mut Vec<Token>| {
            let clen = text.chars().count();
            out.push(Token { kind, text, style: style.clone(), link: link.clone(), char_start: start + cs, char_len: clen, width: w, height: h, no_start, no_end });
        };
        while i < chars.len() {
            let ch = chars[i];
            if ch.is_whitespace() {
                if style.white_space == WhiteSpace::PreWrap {
                    if ch == '\n' {
                        out.push(Token { kind: TokenKind::Break, text: String::new(), style: style.clone(), link: link.clone(), char_start: start + i, char_len: 0, width: 0.0, height: style.line_height, no_start: false, no_end: false });
                        i += 1;
                        continue;
                    }
                    if ch == '\r' { i += 1; continue; }
                    let w = self.measure(" ", style);
                    unit(" ".to_string(), i, TokenKind::Space, false, false, w, style.line_height, &mut out);
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() { j += 1; }
                let w = self.measure(" ", style);
                unit(" ".to_string(), i, TokenKind::Space, false, false, w, style.line_height, &mut out);
                i = j;
            } else if is_word_char(ch) {
                let mut j = i;
                while j < chars.len() && is_word_char(chars[j]) { j += 1; }
                let raw: String = chars[i..j].iter().collect();
                let text = transform_text(&raw, style.text_transform);
                let w = self.measure(&text, style);
                unit(text, i, TokenKind::Text, false, false, w, style.line_height, &mut out);
                i = j;
            } else {
                let raw = ch.to_string();
                let s = transform_text(&raw, style.text_transform);
                let w = self.measure(&s, style);
                unit(s, i, TokenKind::Text, is_no_start(ch), is_no_end(ch), w, style.line_height, &mut out);
                i += 1;
            }
        }
        out
    }

    fn split_word_token(&mut self, token: &Token) -> Vec<Token> {
        let mut out = Vec::new();
        let chars: Vec<char> = token.text.chars().collect();
        for (idx, ch) in chars.iter().enumerate() {
            let s = ch.to_string();
            let w = self.measure(&s, &token.style);
            out.push(Token {
                kind: TokenKind::Text, text: s, style: token.style.clone(), link: token.link.clone(),
                char_start: token.char_start + idx, char_len: 1, width: w, height: token.height,
                no_start: is_no_start(*ch), no_end: is_no_end(*ch),
            });
        }
        out
    }

    fn line_height_of(tokens: &[Token], default: f32) -> f32 {
        let mut h = default;
        for t in tokens {
            if t.height > h { h = t.height; }
        }
        h
    }

    fn build_lines(&mut self, tokens: Vec<Token>, first_width: f32, rest_width: f32, align: TextAlign, line_height_default: f32) -> Vec<Line> {
        let t = std::time::Instant::now();
        let r = self.build_lines_inner(tokens, first_width, rest_width, align, line_height_default);
        self.prof_lines_us += t.elapsed().as_micros() as u64;
        self.prof_lines_n += 1;
        r
    }

    fn build_lines_inner(&mut self, tokens: Vec<Token>, first_width: f32, rest_width: f32, align: TextAlign, line_height_default: f32) -> Vec<Line> {
        let mut lines: Vec<Vec<PlacedToken>> = Vec::new();
        let mut cur: Vec<PlacedToken> = Vec::new();
        let mut cur_x = 0.0f32;
        let max_for = |lines_len: usize| if lines_len == 0 { first_width } else { rest_width };
        let flush = |cur: &mut Vec<PlacedToken>, lines: &mut Vec<Vec<PlacedToken>>, cur_x: &mut f32| {
            while matches!(cur.last().map(|p| &p.token.kind), Some(TokenKind::Space)) { cur.pop(); }
            if !cur.is_empty() {
                lines.push(std::mem::take(cur));
                *cur_x = 0.0;
            }
        };
        let mut queue: std::collections::VecDeque<Token> = tokens.into_iter().collect();
        while let Some(tok) = queue.pop_front() {
            let limit = max_for(lines.len()).max(10.0);
            match tok.kind {
                TokenKind::Break => { flush(&mut cur, &mut lines, &mut cur_x); continue; }
                TokenKind::Space => {
                    if cur.is_empty() { continue; }
                    if cur_x + tok.width <= limit + 0.01 || tok.style.white_space == WhiteSpace::NoWrap {
                        let w = tok.width;
                        cur.push(PlacedToken { token: tok, x: cur_x, extra_spacing: 0.0, width: w });
                        cur_x += w;
                    } else { flush(&mut cur, &mut lines, &mut cur_x); }
                    continue;
                }
                TokenKind::Text => {
                    if cur_x + tok.width <= limit + 0.01 || tok.style.white_space == WhiteSpace::NoWrap {
                        let w = tok.width;
                        cur.push(PlacedToken { token: tok, x: cur_x, extra_spacing: 0.0, width: w });
                        cur_x += w;
                    } else {
                        // word too wide: split into chars if needed
                        if tok.width > limit && tok.text.chars().count() > 1 && !cur.is_empty() {
                            flush(&mut cur, &mut lines, &mut cur_x);
                        }
                        if tok.width > limit && tok.text.chars().count() > 1 {
                            let parts = self.split_word_token(&tok);
                            for p in parts.into_iter().rev() { queue.push_front(p); }
                            continue;
                        }
                        // kinsoku: punctuation that cannot start a line may hang slightly
                        if tok.no_start && !cur.is_empty() && cur_x + tok.width <= limit + tok.style.font_size * 1.2 {
                            let w = tok.width;
                            cur.push(PlacedToken { token: tok, x: cur_x, extra_spacing: 0.0, width: w });
                            cur_x += w;
                            flush(&mut cur, &mut lines, &mut cur_x);
                            continue;
                        }
                        // no_end punctuation at line end moves to next line; a no_start token also pulls
                        // the preceding character so forbidden punctuation never starts a line.
                        if !cur.is_empty() {
                            let mut moved: Vec<Token> = Vec::new();
                            if tok.no_start {
                                if let Some(last) = cur.pop() {
                                    moved.push(last.token);
                                }
                            }
                            while let Some(last) = cur.last() {
                                if last.token.no_end && cur.len() > 1 {
                                    if let Some(popped) = cur.pop() {
                                        moved.push(popped.token);
                                    }
                                } else { break; }
                            }
                            flush(&mut cur, &mut lines, &mut cur_x);
                            // moved is in pop order; push_front in that order restores original order.
                            for m in moved { queue.push_front(m); }
                        }
                        if tok.no_start && cur.is_empty() {
                            // Only reachable when the line had no preceding token at all.
                            let w = tok.width;
                            cur.push(PlacedToken { token: tok, x: 0.0, extra_spacing: 0.0, width: w });
                            cur_x = w;
                        } else {
                            if cur.is_empty() {
                                // A single token wider than the line: place it anyway (overflow clipping is preferable to dropping text).
                                let w = tok.width;
                                cur.push(PlacedToken { token: tok, x: 0.0, extra_spacing: 0.0, width: w });
                                cur_x = w;
                            } else {
                                queue.push_front(tok);
                            }
                        }
                    }
                }
                TokenKind::Image { .. } | TokenKind::Svg { .. } | TokenKind::Ruby { .. } | TokenKind::InlineBlock { .. } => {
                    if !cur.is_empty() && cur_x + tok.width > limit + 0.01 {
                        flush(&mut cur, &mut lines, &mut cur_x);
                    }
                    let w = tok.width;
                    cur.push(PlacedToken { token: tok, x: cur_x, extra_spacing: 0.0, width: w });
                    cur_x += w;
                }
            }
        }
        flush(&mut cur, &mut lines, &mut cur_x);
        if lines.is_empty() { return Vec::new(); }
        let n = lines.len();
        let mut out = Vec::with_capacity(n);
        for (li, mut lt) in lines.into_iter().enumerate() {
            let is_last = li + 1 == n;
            let avail = max_for(li);
            let raw_w: f32 = lt.iter().map(|p| p.width).sum();
            let extra_total = if align == TextAlign::Justify && !is_last { (avail - raw_w).max(0.0) } else { 0.0 };
            let total_chars: usize = lt.iter().map(|p| match p.token.kind {
                TokenKind::Text => p.token.text.chars().count().max(1),
                TokenKind::Space => 0,
                _ => 0,
            }).sum::<usize>().max(1);
            let per_char = if extra_total > 0.0 { extra_total / total_chars as f32 } else { 0.0 };
            let start_x = match align {
                TextAlign::Center => (avail - raw_w) / 2.0,
                TextAlign::Right => (avail - raw_w).max(0.0),
                _ => 0.0,
            };
            let mut x = start_x.max(0.0);
            for p in lt.iter_mut() {
                p.x = x;
                let chars = match p.token.kind { TokenKind::Text => p.token.text.chars().count(), _ => 0 };
                p.extra_spacing = if extra_total > 0.0 && matches!(p.token.kind, TokenKind::Text) { per_char } else { 0.0 };
                x += p.width + p.extra_spacing * chars as f32;
            }
            let h = Self::line_height_of(&lt.iter().map(|p| p.token.clone()).collect::<Vec<_>>(), line_height_default);
            out.push(Line { tokens: lt, height: h });
        }
        out
    }

    // ---------------- paragraph / lines placement ----------------
    fn place_lines(&mut self, lines: Vec<Line>, base_x: f32, base_w: f32, style: &Style, block_padding: (f32, f32, f32, f32), background: Option<Color>, border: Option<&Style>, link: Option<String>, page_break_before: bool) {
        if lines.is_empty() { return; }
        if page_break_before && self.y > self.content_top + 0.5 { self.new_page(); }
        let align = style.text_align;
        let total = lines.len();
        let mut idx = 0usize;
        let mut first_chunk = true;
        while idx < total {
            let avail_h = (self.col_bottom() - self.y).max(0.0);
            let mut fit = 0usize;
            let mut hsum = 0.0f32;
            for l in &lines[idx..] {
                if hsum + l.height > avail_h + 0.5 && fit > 0 { break; }
                if hsum + l.height > avail_h + 0.5 && fit == 0 && self.y > self.content_top + 0.5 {
                    break;
                }
                hsum += l.height;
                fit += 1;
                if hsum > avail_h + 0.5 { break; }
            }
            if fit == 0 {
                if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
                continue;
            }
            let remaining = total - idx;
            let orphans = style.orphans.max(1) as usize;
            let widows = style.widows.max(1) as usize;
            if idx == 0 && fit < total && fit < orphans && self.y > self.content_top + 0.5 {
                if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
                continue;
            }
            if fit < remaining && (remaining - fit) < widows {
                let need = widows - (remaining - fit);
                if fit > need { fit -= need; }
                else if idx == 0 && self.y > self.content_top + 0.5 {
                    if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
                    continue;
                }
            }
            if fit == 0 {
                // Oversized single line (e.g. full-page image taller than content): place it anyway.
                if self.y <= self.content_top + 0.5 { fit = 1; }
                else { continue; }
            }
            // Emit background/border for this fragment before text.
            let frag_h = hsum;
            let (pt, pr, pb, pl) = block_padding;
            let bg_rect = RectF::new(base_x - pl, self.y - pt, base_w + pl + pr, frag_h + pt + pb);
            let bg_radius = style.radius_for(bg_rect.width, bg_rect.height);
            if background.is_some() || border.is_some() {
                let sh = box_shadow_ops(style, bg_rect, bg_radius);
                self.cur_ops.extend(sh);
            }
            if let Some(bg) = background {
                self.cur_ops.push(DrawOp::Fill { rect: bg_rect, color: bg, radius: bg_radius });
            }
            if let Some(bs) = border {
                if !bs.background_layers.is_empty() {
                    let ops = self.background_ops(&bs.background_layers, bg_rect, bg_radius);
                    self.cur_ops.extend(ops);
                }
                let ops = box_border_ops(bs, bg_rect, bs.radius_for(bg_rect.width, bg_rect.height));
                self.cur_ops.extend(ops);
            }
            let start_y = self.y;
            for l in &lines[idx..idx + fit] {
                let line_y = self.y;
                self.emit_line_tokens(&l.tokens, base_x, line_y, l.height, link.as_deref());
                self.y += l.height;
                self.pending_margin = 0.0;
            }
            let _ = start_y;
            idx += fit;
            first_chunk = false;
            if idx < total {
                if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
            }
        }
        let _ = (first_chunk, align, base_x);
    }

    fn emit_line_tokens(&mut self, tokens: &[PlacedToken], base_x: f32, line_y: f32, line_h: f32, default_link: Option<&str>) {
        let can_merge = |a: &PlacedToken, b: &PlacedToken| -> bool {
            if !matches!(a.token.kind, TokenKind::Text | TokenKind::Space) || !matches!(b.token.kind, TokenKind::Text | TokenKind::Space) { return false; }
            if a.token.style.font_size != b.token.style.font_size
                || a.token.style.font_weight != b.token.style.font_weight
                || a.token.style.italic != b.token.style.italic
                || a.token.style.underline != b.token.style.underline
                || a.token.style.color != b.token.style.color
                || a.token.style.font_family != b.token.style.font_family
                || a.token.link != b.token.link
                || (a.extra_spacing - b.extra_spacing).abs() > 1e-4 { return false; }
            let a_chars = a.token.text.chars().count() as f32;
            let expected = a.x + a.width + a.extra_spacing * a_chars;
            (b.x - expected).abs() < 0.75
        };
        let mut items: Vec<Vec<&PlacedToken>> = Vec::new();
        for p in tokens {
            match p.token.kind {
                TokenKind::Text | TokenKind::Space => {
                    if p.token.text.is_empty() { continue; }
                    if let Some(last) = items.last_mut() {
                        if can_merge(last[last.len() - 1], p) { last.push(p); continue; }
                    }
                    items.push(vec![p]);
                }
                TokenKind::Ruby { .. } | TokenKind::Image { .. } | TokenKind::Svg { .. } | TokenKind::InlineBlock { .. } => items.push(vec![p]),
                TokenKind::Break => {}
            }
        }
        for group in items {
            let first = group[0];
            let px = base_x + first.x;
            match &first.token.kind {
                TokenKind::Text | TokenKind::Space => {
                    let fs = first.token.style.font_size;
                    let lh = first.token.style.line_height.max(fs);
                    let va_shift = match first.token.style.vertical_align {
                        VerticalAlign::Super => -fs * 0.35,
                        VerticalAlign::Sub => fs * 0.2,
                        _ => 0.0,
                    };
                    let text_y = line_y + (line_h - lh).max(0.0) / 2.0 + va_shift;
                    let mut text_color = first.token.style.color;
                    text_color.a = ((text_color.a as f32) * first.token.style.opacity.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u8;
                    let text: String = group.iter().map(|p| p.token.text.as_str()).collect();
                    let last = group[group.len() - 1];
                    let total_w = (last.x + last.width + last.extra_spacing * last.token.text.chars().count() as f32 - first.x).max(1.0);
                    let char_start = group.iter().map(|p| p.token.char_start).min().unwrap_or(0);
                    let char_len: usize = group.iter().map(|p| p.token.char_len).sum();
                    let link = first.token.link.clone().or_else(|| default_link.map(|s| s.to_string()));
                    let op = TextOp {
                        text: text.clone(), x: px, y: text_y, width: total_w, font_size: fs, line_height: lh,
                        color: text_color, family: first.token.style.font_family.clone(),
                        weight: first.token.style.font_weight, italic: first.token.style.italic,
                        underline: first.token.style.underline,
                        letter_spacing: first.token.style.letter_spacing + first.extra_spacing,
                        link: link.clone(), char_start, char_len,
                    };
                    let run_rect = RectF::new(px, text_y, total_w, lh);
                    self.cur_ops.push(DrawOp::Text(op));
                    if char_len > 0 {
                        self.cur_runs.push(TextRun { text, rect: run_rect, font_size: fs, link: link.clone(), char_start, char_len });
                    }
                    if let Some(href) = &first.token.link { self.add_link(run_rect, href); }
                }
                TokenKind::Ruby { rt } => {
                    let fs = first.token.style.font_size;
                    let lh = first.token.style.line_height.max(fs);
                    let extra = (line_h - lh).max(0.0);
                    let text_y = line_y + extra;
                    let link = first.token.link.clone().or_else(|| default_link.map(|s| s.to_string()));
                    let op = TextOp {
                        text: first.token.text.clone(), x: px, y: text_y, width: first.width, font_size: fs, line_height: lh,
                        color: first.token.style.color, family: first.token.style.font_family.clone(),
                        weight: first.token.style.font_weight, italic: first.token.style.italic, underline: first.token.style.underline,
                        letter_spacing: first.token.style.letter_spacing, link: link.clone(),
                        char_start: first.token.char_start, char_len: first.token.char_len,
                    };
                    let run_rect = RectF::new(px, text_y, first.width.max(1.0), lh);
                    self.cur_ops.push(DrawOp::Text(op));
                    if first.token.char_len > 0 {
                        self.cur_runs.push(TextRun { text: first.token.text.clone(), rect: run_rect, font_size: fs, link: link.clone(), char_start: first.token.char_start, char_len: first.token.char_len });
                    }
                    if let Some(href) = &first.token.link { self.add_link(run_rect, href); }
                    let rfs = (fs * 0.55).max(6.0);
                    let rw = self.measure(rt, &first.token.style);
                    let rt_op = TextOp {
                        text: rt.clone(), x: px, y: (text_y - rfs * 1.05).max(line_y), width: rw, font_size: rfs, line_height: rfs * 1.05,
                        color: first.token.style.color, family: first.token.style.font_family.clone(), weight: 400,
                        italic: false, underline: false, letter_spacing: 0.0, link: None, char_start: 0, char_len: 0,
                    };
                    self.cur_ops.push(DrawOp::Text(rt_op));
                }
                TokenKind::Image { bytes, w, h } => {
                    let rect = RectF::new(px, line_y + valign_offset(first.token.style.vertical_align, line_h, *h), *w, *h);
                    self.cur_ops.push(DrawOp::Image { rect, bytes: bytes.clone() });
                    if let Some(href) = &first.token.link { self.add_link(rect, href); }
                }
                TokenKind::Svg { svg, w, h } => {
                    let rect = RectF::new(px, line_y + valign_offset(first.token.style.vertical_align, line_h, *h), *w, *h);
                    self.cur_ops.push(DrawOp::Svg { rect, svg: svg.clone() });
                    if let Some(href) = &first.token.link { self.add_link(rect, href); }
                }
                TokenKind::InlineBlock { lines, width, height, style, pad, border } => {
                    let yoff = valign_offset(first.token.style.vertical_align, line_h, *height);
                    let rect = RectF::new(px, line_y + yoff, *width, *height);
                    let ib_radius = style.radius_for(rect.width, rect.height);
                    let sh = box_shadow_ops(style, rect, ib_radius);
                    self.cur_ops.extend(sh);
                    if let Some(bg) = style.background_color {
                        self.cur_ops.push(DrawOp::Fill { rect, color: bg, radius: ib_radius });
                    }
                    if let Some((bw, bc)) = border {
                        self.cur_ops.push(DrawOp::Stroke { rect, color: *bc, width: *bw, radius: ib_radius });
                    }
                    let bw = border.map(|(w, _)| w).unwrap_or(0.0);
                    let (pt, _pr, pb, pl) = *pad;
                    let mut cy = rect.y + pt + bw;
                    let clip_bottom = rect.y + rect.height - pb - bw + 0.5;
                    let clip_overflow = style.overflow_hidden;
                    for l in lines {
                        if clip_overflow && cy + l.height > clip_bottom && cy > rect.y + pt + bw + 0.5 { break; }
                        self.emit_line_tokens(&l.tokens, rect.x + pl + bw, cy, l.height, default_link);
                        cy += l.height;
                    }
                    if let Some(href) = &first.token.link { self.add_link(rect, href); }
                }
                TokenKind::Break => {}
            }
        }
    }

    fn layout_paragraph_inline(&mut self, tokens: Vec<Token>, style: &Style, x: f32, width: f32, link: Option<String>, pad: (f32, f32, f32, f32), bg: Option<Color>, border: Option<&Style>, page_break_before: bool) {
        if tokens.is_empty() { return; }
        let indent = style.text_indent.resolve(width, style.font_size, (self.page_w, self.page_h)).unwrap_or(0.0).max(0.0);
        let first_w = (width - indent).max(10.0);
        let rest_w = width.max(10.0);
        let mut tokens = tokens;
        let lines = if indent >= 1.0 {
            // Represent first-line indent as a leading space token with exact width.
            let mut sp_style = style.clone();
            sp_style.line_height = style.line_height;
            tokens.insert(0, Token { kind: TokenKind::Text, text: String::new(), style: sp_style, link: None, char_start: 0, char_len: 0, width: indent, height: style.line_height, no_start: false, no_end: false });
            // Use first_width = width so the leading token consumes indent space.
            self.build_lines(tokens, width, rest_w, style.text_align, style.line_height)
        } else {
            self.build_lines(tokens, first_w, rest_w, style.text_align, style.line_height)
        };
        if lines.is_empty() { return; }
        if style.break_inside_avoid && self.y > self.content_top + 0.5 {
            let total_h: f32 = lines.iter().map(|l| l.height).sum();
            let full_h = self.col_bottom() - self.content_top;
            if self.y + total_h > self.col_bottom() + 0.5 && total_h <= full_h {
                if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
            }
        }
        self.place_lines(lines, x, width, style, pad, bg, border, link, page_break_before);
    }

    // ---------------- block layout ----------------
    fn snapshot_visual(&self) -> (usize, usize, usize, usize) {
        (self.pages.len(), self.cur_ops.len(), self.cur_runs.len(), self.cur_links.len())
    }

    fn expand_bounds(out: &mut Option<RectF>, r: RectF) {
        if !(r.width.is_finite() && r.height.is_finite() && r.x.is_finite() && r.y.is_finite()) { return; }
        if r.width <= 0.0 && r.height <= 0.0 { return; }
        match out {
            Some(b) => {
                let x0 = b.x.min(r.x);
                let y0 = b.y.min(r.y);
                let x1 = b.right().max(r.right());
                let y1 = b.bottom().max(r.bottom());
                *b = RectF::new(x0, y0, x1 - x0, y1 - y0);
            }
            None => *out = Some(r),
        }
    }

    fn op_bounds(op: &DrawOp, out: &mut Option<RectF>) {
        match op {
            DrawOp::Fill { rect, .. } | DrawOp::Stroke { rect, .. } | DrawOp::Gradient { rect, .. } | DrawOp::Image { rect, .. } | DrawOp::Svg { rect, .. } => {
                Self::expand_bounds(out, *rect);
            }
            DrawOp::Text(t) => Self::expand_bounds(out, RectF::new(t.x, t.y, t.width.max(1.0), t.line_height.max(1.0))),
            DrawOp::Group { ops, .. } => {
                for o in ops { Self::op_bounds(o, out); }
            }
        }
    }

    fn visual_bounds(&self, page_start: usize, op_start: usize, run_start: usize, link_start: usize) -> Option<RectF> {
        let mut b: Option<RectF> = None;
        if page_start == self.pages.len() {
            for op in self.cur_ops.iter().skip(op_start) { Self::op_bounds(op, &mut b); }
            for r in self.cur_runs.iter().skip(run_start) { Self::expand_bounds(&mut b, r.rect); }
            for l in self.cur_links.iter().skip(link_start) { Self::expand_bounds(&mut b, l.rect); }
        } else {
            for pi in page_start..self.pages.len() {
                let os = if pi == page_start { op_start } else { 0 };
                let rs = if pi == page_start { run_start } else { 0 };
                let ls = if pi == page_start { link_start } else { 0 };
                if let Some(p) = self.pages.get(pi) {
                    for op in p.ops.iter().skip(os) { Self::op_bounds(op, &mut b); }
                    for r in p.text_runs.iter().skip(rs) { Self::expand_bounds(&mut b, r.rect); }
                    for l in p.links.iter().skip(ls) { Self::expand_bounds(&mut b, l.rect); }
                }
            }
            for op in &self.cur_ops { Self::op_bounds(op, &mut b); }
            for r in &self.cur_runs { Self::expand_bounds(&mut b, r.rect); }
            for l in &self.cur_links { Self::expand_bounds(&mut b, l.rect); }
        }
        b
    }

    fn wrap_ops_range(ops: &mut Vec<DrawOp>, start: usize, affine: Affine2D, clip: Option<RectF>) {
        if start >= ops.len() || (affine == Affine2D::IDENTITY && clip.is_none()) { return; }
        let inner: Vec<DrawOp> = ops.drain(start..).collect();
        ops.push(DrawOp::Group { affine, clip, ops: inner });
    }

    fn apply_visual(&mut self, page_start: usize, op_start: usize, run_start: usize, link_start: usize, affine: Affine2D, clip: Option<RectF>) {
        if affine == Affine2D::IDENTITY && clip.is_none() { return; }
        if page_start == self.pages.len() {
            Self::wrap_ops_range(&mut self.cur_ops, op_start, affine, clip);
            for r in self.cur_runs.iter_mut().skip(run_start) { r.rect = affine.map_rect(r.rect); }
            for l in self.cur_links.iter_mut().skip(link_start) { l.rect = affine.map_rect(l.rect); }
        } else {
            for pi in page_start..self.pages.len() {
                let os = if pi == page_start { op_start } else { 0 };
                let rs = if pi == page_start { run_start } else { 0 };
                let ls = if pi == page_start { link_start } else { 0 };
                if let Some(p) = self.pages.get_mut(pi) {
                    Self::wrap_ops_range(&mut p.ops, os, affine, clip);
                    for r in p.text_runs.iter_mut().skip(rs) { r.rect = affine.map_rect(r.rect); }
                    for l in p.links.iter_mut().skip(ls) { l.rect = affine.map_rect(l.rect); }
                }
            }
            Self::wrap_ops_range(&mut self.cur_ops, 0, affine, clip);
            for r in self.cur_runs.iter_mut() { r.rect = affine.map_rect(r.rect); }
            for l in self.cur_links.iter_mut() { l.rect = affine.map_rect(l.rect); }
        }
    }

    fn transform_affine(spec: &crate::css::TransformSpec, fs: f32, vp: (f32, f32), containing_w: f32) -> Affine2D {
        use crate::css::TransformOp;
        let mut m = Affine2D::IDENTITY;
        for op in &spec.ops {
            let n = match op {
                TransformOp::Translate(tx, ty) => Affine2D::translate(
                    tx.resolve(containing_w, fs, vp).unwrap_or(0.0),
                    ty.resolve(vp.1, fs, vp).unwrap_or(0.0),
                ),
                TransformOp::Scale(sx, sy) => Affine2D::scale(*sx, *sy),
                TransformOp::Rotate(deg) => Affine2D::rotate(*deg),
                TransformOp::SkewX(deg) => Affine2D { a: 1.0, b: 0.0, c: deg.to_radians().tan(), d: 1.0, e: 0.0, f: 0.0 },
                TransformOp::SkewY(deg) => Affine2D { a: 1.0, b: deg.to_radians().tan(), c: 0.0, d: 1.0, e: 0.0, f: 0.0 },
            };
            m = m.then(n);
        }
        m
    }

    fn layout_block(&mut self, node: &Handle, ancestors: &[Handle], parent_style: Option<&Style>, containing: RectF, depth: usize) {
        if depth > MAX_DEPTH || self.pages.len() >= MAX_PAGES_PER_CHAPTER { return; }
        let Some(_tag) = html::local_name(node) else { return; };
        let style = self.style_for(node, ancestors, parent_style);
        if style.display == Display::None { return; }
        let has_visual = style.position == Position::Relative || style.transform.is_some() || style.overflow_hidden;
        if !has_visual {
            self.layout_block_inner(node, ancestors, parent_style, containing, depth);
            return;
        }
        let (ps, os, rs, ls) = self.snapshot_visual();
        let will_break_before = style.page_break_before == PageBreak::Always && self.y > self.content_top + 0.5;
        let y_before = if will_break_before { self.content_top } else { self.y };
        let page_before = self.pages.len();
        self.layout_block_inner(node, ancestors, parent_style, containing, depth);
        let new_page_emitted = self.pages.len() > page_before;
        let subtree_on_emitted = if new_page_emitted {
            self.pages.get(page_before).map(|p| p.ops.len() > os || p.text_runs.len() > rs || p.links.len() > ls).unwrap_or(true)
        } else { false };
        let fs = style.font_size;
        let vp = (self.page_w, self.page_h);
        let mut affine = Affine2D::IDENTITY;
        if style.position == Position::Relative {
            let dx = style.left.as_ref().and_then(|l| l.resolve(containing.width, fs, vp))
                .or_else(|| style.right.as_ref().and_then(|l| l.resolve(containing.width, fs, vp)).map(|v| -v))
                .unwrap_or(0.0);
            let dy = style.top.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp))
                .or_else(|| style.bottom.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp)).map(|v| -v))
                .unwrap_or(0.0);
            if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                affine = Affine2D::translate(dx, dy);
            }
        }
        if let Some(spec) = &style.transform {
            let m = Self::transform_affine(spec, fs, vp, containing.width);
            if m != Affine2D::IDENTITY {
                let bounds = self.visual_bounds(ps, os, rs, ls)
                    .unwrap_or_else(|| RectF::new(containing.x, y_before, containing.width.max(1.0), 1.0));
                let cx = bounds.x + bounds.width / 2.0;
                let cy = bounds.y + bounds.height / 2.0;
                let centered = Affine2D::translate(cx, cy).then(m).then(Affine2D::translate(-cx, -cy));
                affine = affine.then(centered);
            }
        }
        let clip = if style.overflow_hidden && !subtree_on_emitted {
            let ml = style.margin_left.resolve(containing.width, fs, vp).unwrap_or(0.0).max(0.0);
            let mr = style.margin_right.resolve(containing.width, fs, vp).unwrap_or(0.0).max(0.0);
            let w = style.width.as_ref().and_then(|l| l.resolve(containing.width, fs, vp))
                .unwrap_or_else(|| (containing.width - ml - mr).max(1.0));
            let h = style.height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp))
                .unwrap_or_else(|| (self.y - y_before).max(1.0));
            Some(RectF::new(containing.x + ml, y_before, w, h))
        } else { None };
        if affine != Affine2D::IDENTITY || clip.is_some() {
            self.apply_visual(ps, os, rs, ls, affine, clip);
        }
    }

    fn layout_block_inner(&mut self, node: &Handle, ancestors: &[Handle], parent_style: Option<&Style>, containing: RectF, depth: usize) {
        if depth > MAX_DEPTH || self.pages.len() >= MAX_PAGES_PER_CHAPTER { return; }
        let Some(tag) = html::local_name(node) else { return; };
        let style = self.style_for(node, ancestors, parent_style);
        if style.display == Display::None { return; }
        if style.page_break_before == PageBreak::Always && self.y > self.content_top + 0.5 { self.new_page(); }
        self.apply_counters(&style);
        self.add_anchor(node);

        // Absolute/fixed positioning: place out of flow at explicit coordinates.
        if matches!(style.position, Position::Absolute | Position::Fixed) {
            let fs = style.font_size;
            let x = containing.x + style.left.as_ref().and_then(|l| l.resolve(containing.width, fs, (self.page_w, self.page_h))).unwrap_or(0.0);
            let y = self.content_top + style.top.as_ref().and_then(|l| l.resolve(self.content_bottom - self.content_top, fs, (self.page_w, self.page_h))).unwrap_or(0.0);
            let w = style.width.as_ref().and_then(|l| l.resolve(containing.width, fs, (self.page_w, self.page_h))).unwrap_or(containing.width);
            let saved_y = self.y;
            self.y = y;
            self.layout_block_content(node, ancestors, &style, RectF::new(x, y, w, self.content_bottom - y), depth + 1);
            self.y = saved_y;
            return;
        }

        // Float: place at side, record and let following blocks narrow around it.
        if matches!(style.float, Float::Left | Float::Right) {
            let fs = style.font_size;
            let w = style.width.as_ref().and_then(|l| l.resolve(containing.width, fs, (self.page_w, self.page_h)))
                .unwrap_or(containing.width * 0.4).min(containing.width);
            let ml = style.margin_left.resolve(containing.width, fs, (self.page_w, self.page_h)).unwrap_or(0.0);
            let mr = style.margin_right.resolve(containing.width, fs, (self.page_w, self.page_h)).unwrap_or(0.0);
            let mt = style.margin_top.resolve(containing.width, fs, (self.page_w, self.page_h)).unwrap_or(0.0);
            let x = if style.float == Float::Left { containing.x + ml } else { containing.x + containing.width - w - mr };
            let y = self.y + mt;
            let saved_y = self.y;
            self.y = y;
            self.layout_block_content(node, ancestors, &style, RectF::new(x, y, w, self.content_bottom - y), depth + 1);
            let h = (self.y - y).max(0.0);
            self.y = saved_y;
            self.floats.push(PendingFloat { rect: RectF::new(x, y, w, h), side: style.float });
            return;
        }

        if style.clear != Clear::None {
            let clear_y = self.floats.iter().filter(|f| match style.clear {
                Clear::Both => true, Clear::Left => f.side == Float::Left, Clear::Right => f.side == Float::Right, Clear::None => false,
            }).map(|f| f.rect.bottom()).fold(self.y, f32::max);
            if clear_y > self.y { self.y = clear_y; }
        }

        if style.display == Display::Flex || style.display == Display::Grid {
            self.layout_flex(node, ancestors, &style, containing, depth);
            return;
        }
        match tag.as_str() {
            "table" => { self.layout_table(node, ancestors, &style, containing, depth); return; }
            "ul" | "ol" => { self.layout_list(node, ancestors, &style, containing, depth); return; }
            "hr" => {
                let h = style.margin_top.resolve(containing.width, style.font_size, (self.page_w, self.page_h)).unwrap_or(0.0)
                    + style.margin_bottom.resolve(containing.width, style.font_size, (self.page_w, self.page_h)).unwrap_or(0.0) + 1.0;
                self.ensure_space(h);
                let y = self.y + style.margin_top.resolve(containing.width, style.font_size, (self.page_w, self.page_h)).unwrap_or(0.0);
                self.cur_ops.push(DrawOp::Fill { rect: RectF::new(containing.x, y, containing.width, 1.0), color: style.border_color, radius: 0.0 });
                self.y = y + 1.0 + style.margin_bottom.resolve(containing.width, style.font_size, (self.page_w, self.page_h)).unwrap_or(0.0);
                return;
            }
            "img" | "video" => {
                let mut toks = Vec::new();
                self.inline_tokens(node, ancestors, &style, None, &mut toks, 0);
                if !toks.is_empty() {
                    self.layout_paragraph_inline(toks, &style, containing.x, containing.width, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
                } else {
                    self.layout_block_content(node, ancestors, &style, containing, depth + 1);
                }
                return;
            }
            "svg" => {
                let mut toks = Vec::new();
                self.inline_tokens(node, ancestors, &style, None, &mut toks, 0);
                self.layout_paragraph_inline(toks, &style, containing.x, containing.width, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
                return;
            }
            _ => {}
        }
        if style.writing_mode == WritingMode::VerticalRl {
            self.layout_vertical(node, ancestors, &style, containing, depth);
            return;
        }
        if style.columns > 1 {
            self.layout_columns(node, ancestors, &style, containing, depth);
            return;
        }
        self.layout_block_content(node, ancestors, &style, containing, depth);
        if style.page_break_after == PageBreak::Always && self.y > self.content_top + 0.5 { self.new_page(); }
    }

    fn box_metrics(&mut self, style: &Style, containing_w: f32) -> (f32, f32, f32, f32, f32, f32, f32, f32) {
        let fs = style.font_size;
        let vp = (self.page_w, self.page_h);
        let mt = style.margin_top.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let mr = style.margin_right.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let mb = style.margin_bottom.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let ml = style.margin_left.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pt = style.padding_top.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pr = style.padding_right.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pb = style.padding_bottom.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        let pl = style.padding_left.resolve(containing_w, fs, vp).unwrap_or(0.0).max(0.0);
        (mt, mr, mb, ml, pt, pr, pb, pl)
    }

    fn available_rect(&mut self, containing: RectF) -> RectF {
        // Narrow around active floats overlapping current y.
        let mut left = containing.x;
        let mut right = containing.x + containing.width;
        let y = self.y;
        self.floats.retain(|f| f.rect.bottom() > y + 0.5);
        for f in &self.floats {
            if y + 1.0 >= f.rect.y && y <= f.rect.bottom() {
                match f.side {
                    Float::Left => left = left.max(f.rect.right()),
                    Float::Right => right = right.min(f.rect.x),
                    Float::None => {}
                }
            }
        }
        if right - left < containing.width * 0.25 { left = containing.x; right = containing.x + containing.width; }
        RectF::new(left, y, (right - left).max(40.0), containing.height)
    }

    fn background_ops(&self, layers: &[BgLayer], rect: RectF, radius: f32) -> Vec<DrawOp> {
        let mut out = Vec::new();
        for layer in layers.iter().rev() {
            if let Some(g) = &layer.gradient {
                out.push(DrawOp::Gradient { rect, gradient: g.clone(), radius });
                continue;
            }
            let Some(href) = &layer.image else { continue };
            let Some(path) = self.resolve_resource(href) else { continue };
            let Some(bytes) = self.doc.read_resource(&path) else { continue };
            let (iw, ih) = image_dims(&bytes).unwrap_or((300, 200));
            let rects = css::bg_tile_rects(layer, iw as f32, ih as f32, rect);
            if rects.is_empty() { continue; }
            let ops: Vec<DrawOp> = rects.into_iter().map(|r| DrawOp::Image { rect: r, bytes: bytes.clone() }).collect();
            if layer.repeat_x || layer.repeat_y {
                out.push(DrawOp::Group { affine: Affine2D::IDENTITY, clip: Some(rect), ops });
            } else {
                out.extend(ops);
            }
        }
        out
    }

    fn layout_block_content(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, depth: usize) {
        if depth > MAX_DEPTH { return; }
        let (mt, _mr, mb, ml, pt, pr, pb, pl) = self.box_metrics(style, containing.width);
        let vp = (self.page_w, self.page_h);
        let fs = style.font_size;
        let bw_t = style.border_top.map(|s| s.width).unwrap_or(0.0).max(0.0);
        let bw_r = style.border_right.map(|s| s.width).unwrap_or(0.0).max(0.0);
        let bw_b = style.border_bottom.map(|s| s.width).unwrap_or(0.0).max(0.0);
        let bw_l = style.border_left.map(|s| s.width).unwrap_or(0.0).max(0.0);
        let bw_h = bw_l + bw_r;
        let bw_v = bw_t + bw_b;
        // width
        let style_w = style.width.as_ref().and_then(|l| l.resolve(containing.width, fs, vp));
        let avail_rect = self.available_rect(containing);
        let mr_eff = style.margin_right.resolve(containing.width, fs, vp).unwrap_or(0.0).max(0.0);
        let max_w = (avail_rect.width - ml - mr_eff - pl - pr - bw_h).max(40.0);
        let mut content_w = style_w.unwrap_or(max_w).min(max_w.max(style_w.unwrap_or(0.0)));
        if let Some(minw) = style.min_width.as_ref().and_then(|l| l.resolve(containing.width, fs, vp)) {
            content_w = content_w.max(minw);
        }
        if let Some(maxw) = style.max_width.as_ref().and_then(|l| l.resolve(containing.width, fs, vp)) {
            content_w = content_w.min(maxw.max(20.0));
        }
        let content_w = content_w.max(20.0);
        let ml_auto = matches!(style.margin_left, Len::Auto);
        let mr_auto = matches!(style.margin_right, Len::Auto);
        let outer_w = content_w + pl + pr + bw_h;
        let outer_x = if ml_auto && mr_auto {
            avail_rect.x + ((avail_rect.width - outer_w) / 2.0).max(0.0)
        } else if ml_auto {
            (avail_rect.x + avail_rect.width - mr_eff - outer_w).max(avail_rect.x)
        } else {
            avail_rect.x + ml
        };
        let content_left = outer_x + bw_l + pl;
        let content_inner_w = content_w;
        // margin collapse approximate
        if self.y > self.content_top + 0.5 {
            let gap = mt.max(self.pending_margin);
            self.y += gap;
        }
        self.pending_margin = 0.0;
        let box_start_y = self.y;
        let pad = (pt + bw_t, pr + bw_r, pb + bw_b, pl + bw_l);
        // Body/html background belongs to the page canvas, not to the content box.
        let is_root_box = matches!(html::local_name(node).as_deref(), Some("body") | Some("html"));
        let bg = if is_root_box { None } else { style.background_color };
        let bg_layers: &[BgLayer] = if is_root_box { &[] } else { &style.background_layers };
        let has_any_border = style.has_border && (bw_t + bw_r + bw_b + bw_l) > 0.0;

        // Pre-emit block background/border if block has fixed height or simple paragraph.
        let page_before = self.pages.len();
        let bg_op_idx = self.cur_ops.len();
        let mut fixed_h = style.height.as_ref().and_then(|l| l.resolve(containing.height.max(1.0), fs, vp));
        if let Some(minh) = style.min_height.as_ref().and_then(|l| l.resolve(containing.height.max(1.0), fs, vp)) {
            fixed_h = Some(fixed_h.unwrap_or(0.0).max(minh));
        }
        if let Some(maxh) = style.max_height.as_ref().and_then(|l| l.resolve(containing.height.max(1.0), fs, vp)) {
            fixed_h = Some(fixed_h.unwrap_or(maxh).min(maxh.max(1.0)));
        }
        if let Some(h) = fixed_h {
            self.ensure_space(h + pt + pb + bw_v);
            let rect = RectF::new(outer_x, self.y, outer_w, h + pt + pb + bw_v);
            if !is_root_box { self.push_box_decor(style, rect); }
            self.y += bw_t + pt;
        } else {
            self.y += bw_t + pt;
        }
        let content_top = self.y;
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let mut inline_buf: Vec<Token> = Vec::new();
        if let Some(toks) = self.pseudo_tokens(node, ancestors, style, "before") {
            inline_buf.extend(toks);
        }
        let mut inline_owns_box = true;
        for c in html::children(node) {
            let Some(t) = html::local_name(&c) else { continue };
            if matches!(t.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
            let cs = self.style_for(&c, &child_anc, Some(style));
            if cs.display == Display::None { continue; }
            if is_blockish(&cs, &t) || t == "img" || t == "svg" || matches!(cs.float, Float::Left | Float::Right) || matches!(cs.position, Position::Absolute | Position::Fixed) {
                inline_owns_box = false; break;
            }
            if t != "br" && self.node_has_block_descendant(&c, &child_anc, &cs, 1) {
                inline_owns_box = false; break;
            }
        }
        let para_box: Option<&Style> = if is_root_box || !inline_owns_box {
            None
        } else if has_any_border || !style.background_layers.is_empty() {
            Some(style)
        } else {
            None
        };
        let para_bg = if is_root_box || !inline_owns_box { None } else { bg };
        let mut child_rect = RectF::new(content_left, self.y, content_inner_w, containing.height);
        let mut drew_para = false;
        for child in html::children(node) {
            let ctag = html::local_name(&child).unwrap_or_default();
            if matches!(ctag.as_str(), "script" | "style" | "head" | "title" | "meta" | "link") { continue; }
            let cstyle = self.style_for(&child, &child_anc, Some(style));
            if cstyle.display == Display::None { continue; }
            if ctag == "progress" || ctag == "meter" {
                if !inline_buf.is_empty() {
                    let toks = std::mem::take(&mut inline_buf);
                    self.layout_paragraph_inline(toks, style, content_left, content_w.max(20.0), None, pad, para_bg, para_box, false);
                    drew_para = true;
                }
                let fs = cstyle.font_size;
                let w = cstyle.width.as_ref().and_then(|l| l.resolve(content_w, fs, vp)).unwrap_or(content_w).min(content_inner_w.max(20.0));
                let h = cstyle.height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp)).unwrap_or(fs * 0.7).max(6.0);
                let mt2 = cstyle.margin_top.resolve(content_w, fs, vp).unwrap_or(0.0).max(0.0);
                let mb2 = cstyle.margin_bottom.resolve(content_w, fs, vp).unwrap_or(0.0).max(0.0);
                self.y += mt2;
                self.ensure_space(h + mb2);
                let bx = content_left;
                let by = self.y;
                let track = Color { r: 0xd8, g: 0xde, b: 0xe6, a: 255 };
                self.cur_ops.push(DrawOp::Fill { rect: RectF::new(bx, by, w, h), color: track, radius: h / 2.0 });
                let val = html::attr(&child, "value").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let maxv = html::attr(&child, "max").and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0).max(0.001);
                let minv = html::attr(&child, "min").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let frac = if ctag == "progress" {
                    (val / maxv).clamp(0.0, 1.0)
                } else {
                    ((val - minv) / (maxv - minv).max(0.001)).clamp(0.0, 1.0)
                };
                let fill_c = if ctag == "progress" {
                    Color { r: 0x2b, g: 0x6c, b: 0xb0, a: 255 }
                } else {
                    Color { r: 0xd9, g: 0x77, b: 0x06, a: 255 }
                };
                if frac > 0.0 {
                    let fw = (w * frac).max(h);
                    self.cur_ops.push(DrawOp::Fill { rect: RectF::new(bx, by, fw.min(w), h), color: fill_c, radius: h / 2.0 });
                }
                self.y = by + h + mb2;
                continue;
            }
            let inline_with_blocks = ctag != "br" && ctag != "img" && ctag != "svg"
                && !is_blockish(&cstyle, &ctag)
                && self.node_has_block_descendant(&child, &child_anc, &cstyle, 1);
            let block_child = is_block_tag(&ctag) || is_blockish(&cstyle, &ctag) || inline_with_blocks
                || ctag == "img" || ctag == "svg" || matches!(cstyle.float, Float::Left | Float::Right)
                || matches!(cstyle.position, Position::Absolute | Position::Fixed);
            if block_child && !(ctag == "img" || ctag == "svg") {
                if !inline_buf.is_empty() {
                    let toks = std::mem::take(&mut inline_buf);
                    self.layout_paragraph_inline(toks, style, content_left, content_w.max(20.0), None, pad, para_bg, para_box, false);
                    drew_para = true;
                }
                // restore y to current
                child_rect.x = content_left;
                child_rect.y = self.y;
                child_rect.width = content_inner_w;
                self.layout_block(&child, &child_anc, Some(style), child_rect, depth + 1);
            } else {
                self.inline_tokens(&child, &child_anc, style, None, &mut inline_buf, 0);
            }
        }
        if let Some(toks) = self.pseudo_tokens(node, ancestors, style, "after") {
            inline_buf.extend(toks);
        }
        if !inline_buf.is_empty() {
            self.layout_paragraph_inline(inline_buf, style, content_left, content_w.max(20.0), None, pad, para_bg, para_box, false);
            drew_para = true;
        }
        // If no children content at all, still occupy fixed height
        if let Some(h) = fixed_h {
            let target_y = content_top + h + pb + bw_b;
            if self.y < target_y { self.y = target_y; }
        }
        // Background color/border and layered background images for block boxes (single or multi-page).
        if fixed_h.is_none() && !is_root_box && (!inline_owns_box || !drew_para) {
            let has_decor = bg.is_some() || !bg_layers.is_empty() || has_any_border;
            if has_decor && self.pages.len() == page_before {
                let rect = RectF::new(outer_x, box_start_y, outer_w, ((self.y + pb + bw_b) - box_start_y).max(1.0));
                let mut ops: Vec<DrawOp> = Vec::new();
                let r = style.radius_for(rect.width, rect.height);
                ops.extend(box_shadow_ops(style, rect, r));
                if let Some(c) = bg { ops.push(DrawOp::Fill { rect, color: c, radius: r }); }
                ops.extend(self.background_ops(bg_layers, rect, r));
                ops.extend(box_border_ops(style, rect, r));
                let len = self.cur_ops.len();
                let idx = bg_op_idx.min(len);
                if !ops.is_empty() { self.cur_ops.splice(idx..idx, ops); }
            } else if has_decor {
                let page_end = self.pages.len();
                for p in page_before..=page_end {
                    if p == page_before {
                        let has_content = self.pages.get(p).map(|pg| pg.ops.len() > bg_op_idx).unwrap_or(false);
                        if !has_content { continue; }
                        let top = box_start_y;
                        let bottom = self.content_bottom.max(top + 1.0);
                        let rect = RectF::new(outer_x, top, outer_w, bottom - top);
                        let ops = self.box_fragment_ops(style, rect, true, false);
                        if let Some(pg) = self.pages.get_mut(p) {
                            let idx = bg_op_idx.min(pg.ops.len());
                            pg.ops.splice(idx..idx, ops);
                        }
                    } else if p < page_end {
                        let top = self.content_top;
                        let bottom = self.content_bottom.max(top + 1.0);
                        let rect = RectF::new(outer_x, top, outer_w, bottom - top);
                        let ops = self.box_fragment_ops(style, rect, false, false);
                        if let Some(pg) = self.pages.get_mut(p) {
                            pg.ops.splice(0..0, ops);
                        }
                    } else {
                        if self.cur_ops.is_empty() && self.y <= self.content_top + 0.5 { continue; }
                        let top = self.content_top;
                        let bottom = (self.y + pb + bw_b).max(top + 1.0);
                        let rect = RectF::new(outer_x, top, outer_w, bottom - top);
                        let ops = self.box_fragment_ops(style, rect, false, true);
                        self.cur_ops.splice(0..0, ops);
                    }
                }
            }
        }
        if fixed_h.is_none() && (pb + bw_b) > 0.0 {
            self.y += pb + bw_b;
        }
        let _ = (box_start_y, content_top, fs, pr);
        if mb > 0.0 { self.pending_margin = mb; }
    }

    // ---------------- lists ----------------
    fn layout_list(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, depth: usize) {
        let (mt, _mr, mb, ml, pt, _pr, pb, pl) = self.box_metrics(style, containing.width);
        if self.y > self.content_top + 0.5 { self.y += mt.max(self.pending_margin); }
        self.pending_margin = 0.0;
        self.apply_counters(style);
        let x = containing.x + ml + pl;
        let width = (containing.width - ml - pl).max(40.0);
        self.y += pt;
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let mut index = 0usize;
        for child in html::children(node) {
            if html::local_name(&child).as_deref() != Some("li") { continue; }
            index += 1;
            let li_style = self.style_for(&child, &child_anc, Some(style));
            if li_style.display == Display::None { continue; }
            let marker = match style.list_style_type {
                ListStyleType::None => String::new(),
                ListStyleType::Decimal => format!("{}.", index),
                ListStyleType::LowerAlpha => format!("{}.", (b'a' + ((index - 1) % 26) as u8) as char),
                ListStyleType::UpperAlpha => format!("{}.", (b'A' + ((index - 1) % 26) as u8) as char),
                ListStyleType::LowerRoman => format!("{}.", roman(index as u16).to_lowercase()),
                ListStyleType::UpperRoman => format!("{}.", roman(index as u16)),
                ListStyleType::Circle => "◦".to_string(),
                ListStyleType::Square => "▪".to_string(),
                ListStyleType::Disc => "•".to_string(),
            };
            if marker.is_empty() {
                let cr = RectF::new(x, self.y, width, containing.height);
                self.layout_block(&child, &child_anc, Some(style), cr, depth + 1);
                continue;
            }
            let marker_w = self.measure(&marker, &li_style) + li_style.font_size * 0.5;
            let li_anc = { let mut a = child_anc.clone(); a.push(child.clone()); a };
            let mut has_block = false;
            for c in html::children(&child) {
                let t = html::local_name(&c).unwrap_or_default();
                if is_block_tag(&t) || t == "ul" || t == "ol" || t == "table" {
                    has_block = true; break;
                }
            }
            let indent = style.font_size * 1.4;
            self.ensure_space(li_style.line_height);
            let my = self.y;
            let mop = TextOp {
                text: marker.clone(), x: x, y: my + (li_style.line_height - li_style.font_size) / 2.0, width: marker_w,
                font_size: li_style.font_size, line_height: li_style.line_height, color: li_style.color,
                family: li_style.font_family.clone(), weight: li_style.font_weight, italic: false, underline: false,
                letter_spacing: 0.0, link: None, char_start: 0, char_len: 0,
            };
            self.cur_ops.push(DrawOp::Text(mop));
            if has_block {
                let mut cr = RectF::new(x + indent, self.y, (width - indent).max(20.0), containing.height);
                cr.y = self.y;
                self.layout_block(&child, &li_anc, Some(&li_style), cr, depth + 1);
            } else {
                self.apply_counters(&li_style);
                let mut toks = Vec::new();
                if let Some(t) = self.pseudo_tokens(&child, &child_anc, &li_style, "before") { toks.extend(t); }
                for c in html::children(&child) {
                    self.inline_tokens(&c, &li_anc, &li_style, None, &mut toks, 0);
                }
                if let Some(t) = self.pseudo_tokens(&child, &child_anc, &li_style, "after") { toks.extend(t); }
                let li_bg = li_style.background_color;
                let li_border = if li_style.has_border { Some(&li_style) } else { None };
                self.layout_paragraph_inline(toks, &li_style, x + indent, width - indent, None, (0.0, 0.0, 0.0, 0.0), li_bg, li_border, false);
            }
        }
        self.y += pb;
        if mb > 0.0 { self.pending_margin = mb; }
    }

    // ---------------- tables ----------------
    fn layout_table(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, _depth: usize) {
        let (mt, _mr, mb, ml, _pt, _pr, _pb, pl) = self.box_metrics(style, containing.width);
        if self.y > self.content_top + 0.5 { self.y += mt.max(self.pending_margin); }
        self.pending_margin = 0.0;
        let table_x = containing.x + ml + pl;
        let avail_w = (containing.width - ml - pl).max(60.0);
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        // <caption> renders above the table, spanning its width.
        for child in html::children(node) {
            if html::local_name(&child).as_deref() != Some("caption") { continue; }
            let cstyle = self.style_for(&child, &child_anc, Some(style));
            if cstyle.display == Display::None { continue; }
            let fs = cstyle.font_size;
            let vp = (self.page_w, self.page_h);
            let cap_mt = cstyle.margin_top.resolve(avail_w, fs, vp).unwrap_or(0.0).max(0.0);
            let cap_mb = cstyle.margin_bottom.resolve(avail_w, fs, vp).unwrap_or(0.0).max(0.0);
            let mut ctoks = Vec::new();
            let mut canc = child_anc.clone();
            canc.push(child.clone());
            for cc in html::children(&child) { self.inline_tokens(&cc, &canc, &cstyle, None, &mut ctoks, 0); }
            if ctoks.is_empty() { continue; }
            let lines = self.build_lines(ctoks, avail_w, avail_w, cstyle.text_align, cstyle.line_height);
            if lines.is_empty() { continue; }
            if cap_mt > 0.0 { self.y += cap_mt; }
            self.place_lines(lines, table_x, avail_w, &cstyle, (0.0, 0.0, 0.0, 0.0), None, None, None, false);
            if cap_mb > 0.0 { self.y += cap_mb; }
        }
        let mut rows: Vec<(Handle, Style, Vec<(Handle, Style, usize)>)> = Vec::new();
        for child in html::children(node) {
            let tag = html::local_name(&child).unwrap_or_default();
            if tag == "thead" || tag == "tbody" || tag == "tfoot" {
                let sec_style = self.style_for(&child, &child_anc, Some(style));
                for tr in html::children(&child) {
                    if html::local_name(&tr).as_deref() != Some("tr") { continue; }
                    let tr_anc = { let mut a = child_anc.clone(); a.push(child.clone()); a };
                    let tr_style = self.style_for(&tr, &tr_anc, Some(&sec_style));
                    let mut cells = Vec::new();
                    for td in html::children(&tr) {
                        let t = html::local_name(&td).unwrap_or_default();
                        if t != "td" && t != "th" { continue; }
                        let cell_anc = { let mut a = tr_anc.clone(); a.push(tr.clone()); a };
                        let cstyle = self.style_for(&td, &cell_anc, Some(&tr_style));
                        let colspan = html::attr(&td, "colspan").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).clamp(1, 8);
                        cells.push((td, cstyle, colspan));
                    }
                    if !cells.is_empty() { rows.push((tr, tr_style, cells)); }
                }
            } else if tag == "tr" {
                let tr_style = self.style_for(&child, &child_anc, Some(style));
                let mut cells = Vec::new();
                for td in html::children(&child) {
                    let t = html::local_name(&td).unwrap_or_default();
                    if t != "td" && t != "th" { continue; }
                    let cell_anc = { let mut a = child_anc.clone(); a.push(child.clone()); a };
                    let cstyle = self.style_for(&td, &cell_anc, Some(&tr_style));
                    let colspan = html::attr(&td, "colspan").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).clamp(1, 8);
                    cells.push((td, cstyle, colspan));
                }
                if !cells.is_empty() { rows.push((child, tr_style, cells)); }
            }
        }
        if rows.is_empty() { return; }
        // Column count and widths (auto layout based on measured cell content).
        let mut ncols = 1usize;
        for (_, _, cells) in &rows {
            let mut c = 0usize;
            for (_, _, cs) in cells { c += *cs; }
            if c > ncols { ncols = c; }
        }
        ncols = ncols.min(16);
        let mut col_w = vec![0.0f32; ncols];
        let table_fs = style.font_size;
        if style.table_layout_fixed {
            // Fixed layout: first row cell widths define columns; remaining width shared by unset columns.
            if let Some((_, _, cells)) = rows.first() {
                let mut ci = 0usize;
                for (_, cstyle, cs) in cells {
                    if ci >= ncols { break; }
                    let fs = cstyle.font_size;
                    let vp = (self.page_w, self.page_h);
                    if let Some(w) = cstyle.width.as_ref().and_then(|l| l.resolve(avail_w, fs, vp)) {
                        let per = (w / (*cs as f32)).max(20.0);
                        for k in ci..(ci + *cs).min(ncols) { col_w[k] = per; }
                    }
                    ci += *cs;
                }
            }
            let unset: Vec<usize> = (0..ncols).filter(|&i| col_w[i] <= 0.0).collect();
            if !unset.is_empty() {
                let fixed_sum: f32 = col_w.iter().sum();
                let remain = (avail_w - fixed_sum).max(20.0 * unset.len() as f32);
                let per = remain / unset.len() as f32;
                for i in unset { col_w[i] = per; }
            }
        } else {
            for (_, _, cells) in &rows {
                let mut ci = 0usize;
                for (cell, cstyle, cs) in cells {
                    if ci >= ncols { break; }
                    let mut toks = Vec::new();
                    for ch in html::children(cell) {
                        self.inline_tokens(&ch, &child_anc, cstyle, None, &mut toks, 0);
                    }
                    let tw: f32 = toks.iter().filter(|t| !matches!(t.kind, TokenKind::Space)).map(|t| t.width).sum::<f32>().min(240.0);
                    let need = tw / (*cs as f32) + cstyle.font_size * 1.2;
                    if need > col_w[ci] { col_w[ci] = need; }
                    ci += *cs;
                }
            }
        }
        let total: f32 = col_w.iter().sum::<f32>().max(1.0);
        let scale = if total > avail_w { avail_w / total } else { avail_w / total };
        for w in col_w.iter_mut() { *w = (*w * scale).max(20.0); }
        // ensure sum matches avail_w
        let sum: f32 = col_w.iter().sum();
        if sum > 0.0 { for w in col_w.iter_mut() { *w *= avail_w / sum; } }
        let cell_default_pad = 4.0;
        for (tr, tr_style, cells) in rows {
            // measure each cell lines
            struct CellLayout { x: f32, w: f32, style: Style, lines: Vec<Line> }
            let mut layouts: Vec<CellLayout> = Vec::new();
            let mut ci = 0usize;
            let mut row_h = 0.0f32;
            let mut cx = table_x;
            for (cell, cstyle, cs) in cells {
                if ci >= ncols { break; }
                let cw: f32 = col_w[ci..(ci + cs).min(ncols)].iter().sum::<f32>().max(20.0);
                let fs = cstyle.font_size;
                let vp = (self.page_w, self.page_h);
                let ptx = cstyle.padding_top.resolve(cw, fs, vp).unwrap_or(cell_default_pad);
                let pbx = cstyle.padding_bottom.resolve(cw, fs, vp).unwrap_or(cell_default_pad);
                let plx = cstyle.padding_left.resolve(cw, fs, vp).unwrap_or(cell_default_pad);
                let prx = cstyle.padding_right.resolve(cw, fs, vp).unwrap_or(cell_default_pad);
                let inner_w = (cw - plx - prx - if cstyle.has_border { 2.0 * cstyle.border_width } else { 0.0 }).max(12.0);
                let mut toks = Vec::new();
                let mut lines: Vec<Line> = Vec::new();
                let cell_anc = { let mut a = child_anc.clone(); a.push(cell.clone()); a };
                for ch in html::children(&cell) {
                    let ct = html::local_name(&ch).unwrap_or_default();
                    if ct == "p" || ct == "div" {
                        if !toks.is_empty() {
                            lines.extend(self.build_lines(std::mem::take(&mut toks), inner_w, inner_w, cstyle.text_align, cstyle.line_height));
                        }
                        let pst = self.style_for(&ch, &cell_anc, Some(&cstyle));
                        let mut ptoks = Vec::new();
                        let mut chunk_anc = cell_anc.clone();
                        chunk_anc.push(ch.clone());
                        for cc in html::children(&ch) { self.inline_tokens(&cc, &chunk_anc, &pst, None, &mut ptoks, 0); }
                        if !ptoks.is_empty() {
                            lines.extend(self.build_lines(ptoks, inner_w, inner_w, pst.text_align, pst.line_height));
                        }
                        continue;
                    }
                    self.inline_tokens(&ch, &cell_anc, &cstyle, None, &mut toks, 0);
                }
                if !toks.is_empty() {
                    lines.extend(self.build_lines(toks, inner_w, inner_w, cstyle.text_align, cstyle.line_height));
                }
                let h = lines.iter().map(|l| l.height).sum::<f32>();
                layouts.push(CellLayout { x: cx, w: cw, style: cstyle.clone(), lines });
                row_h = row_h.max(h + ptx + pbx);
                cx += cw;
                ci += cs;
            }
            row_h = row_h.max(table_fs * 1.2);
            // page break before row if needed (keep row on one page)
            if self.y + row_h > self.col_bottom() + 0.5 && self.y > self.content_top + 0.5 {
                if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
            }
            let row_y = self.y;
            // row background (e.g. tbody tr:nth-child(even)), then cell backgrounds/borders, then text lines
            if let Some(bg) = tr_style.background_color {
                let rect = RectF::new(table_x, row_y, avail_w, row_h);
                self.cur_ops.push(DrawOp::Fill { rect, color: bg, radius: 0.0 });
            }
            for cl in &layouts {
                let rect = RectF::new(cl.x, row_y, cl.w, row_h);
                if let Some(bg) = cl.style.background_color {
                    let rr = cl.style.radius_for(rect.width, rect.height);
                    self.cur_ops.push(DrawOp::Fill { rect, color: bg, radius: rr });
                }
                let bops = box_border_ops(&cl.style, rect, 0.0);
                self.cur_ops.extend(bops);
            }
            for cl in layouts {
                let fs = cl.style.font_size;
                let vp = (self.page_w, self.page_h);
                let ptx = cl.style.padding_top.resolve(cl.w, fs, vp).unwrap_or(cell_default_pad);
                let plx = cl.style.padding_left.resolve(cl.w, fs, vp).unwrap_or(cell_default_pad);
                let prx = cl.style.padding_right.resolve(cl.w, fs, vp).unwrap_or(cell_default_pad);
                let bw = if cl.style.has_border { cl.style.border_width } else { 0.0 };
                let inner_x = cl.x + bw + plx;
                let inner_w = (cl.w - 2.0 * bw - plx - prx).max(12.0);
                let saved_y = self.y;
                self.y = row_y + bw + ptx;
                // Clip lines to row height manually: place_lines may paginate; we already ensured row fits.
                self.place_lines(cl.lines, inner_x, inner_w, &cl.style, (0.0, 0.0, 0.0, 0.0), None, None, None, false);
                self.y = saved_y;
            }
            self.y = row_y + row_h;
            self.pending_margin = 0.0;
            let _ = tr;
        }
        if mb > 0.0 { self.pending_margin = mb; }
    }

    // ---------------- flex / grid via taffy ----------------
    fn layout_flex(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, depth: usize) {
        let (mt, _mr, mb, ml, pt, pr, pb, pl) = self.box_metrics(style, containing.width);
        if self.y > self.content_top + 0.5 { self.y += mt.max(self.pending_margin); }
        self.pending_margin = 0.0;
        let x = containing.x + ml + pl;
        let width = (containing.width - ml - pl - pr).max(40.0);
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let children: Vec<Handle> = html::children(node).into_iter().filter(|c| {
            if let Some(t) = html::local_name(c) {
                !matches!(t.as_str(), "script" | "style" | "head" | "title" | "meta" | "link")
            } else if let NodeData::Text { contents } = &c.data {
                !contents.borrow().trim().is_empty()
            } else { false }
        }).collect();
        if children.is_empty() { return; }
        let gap_row = style.gap.max(0.0);
        let gap_col = if style.gap_col > 0.0 { style.gap_col } else { gap_row };
        struct FlexItem { child: Handle, style: Style, cw: Option<f32>, ch: Option<f32>, basis: Option<f32> }
        let mut items: Vec<FlexItem> = Vec::new();
        let vp = (self.page_w, self.page_h);
        for c in &children {
            let cstyle = if matches!(c.data, NodeData::Text { .. }) { style.clone() } else { self.style_for(c, &child_anc, Some(style)) };
            if cstyle.display == Display::None { continue; }
            let fs = cstyle.font_size;
            let cw = cstyle.width.as_ref().and_then(|l| l.resolve(width, fs, vp));
            let ch = cstyle.height.as_ref().and_then(|l| l.resolve(self.page_h, fs, vp));
            let basis = cstyle.flex_basis.as_ref().and_then(|l| match l {
                Len::Auto => None,
                other => other.resolve(width, fs, vp),
            });
            items.push(FlexItem { child: c.clone(), style: cstyle, cw, ch, basis });
        }
        if items.is_empty() { return; }
        let full_page_h = (self.content_bottom - self.content_top).max(40.0);
        let mut tree: taffy::TaffyTree<usize> = taffy::TaffyTree::new();
        let dir = match style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        };
        let root_style = taffy::Style {
            display: if style.display == Display::Grid { taffy::Display::Grid } else { taffy::Display::Flex },
            flex_direction: dir,
            flex_wrap: if style.flex_wrap { taffy::FlexWrap::Wrap } else { taffy::FlexWrap::NoWrap },
            size: taffy::Size { width: taffy::Dimension::length(width), height: taffy::Dimension::auto() },
            gap: taffy::Size {
                width: taffy::style::LengthPercentage::length(gap_col),
                height: taffy::style::LengthPercentage::length(gap_row),
            },
            justify_content: match style.justify_content {
                JustifyContent::Start => taffy::JustifyContent::FLEX_START,
                JustifyContent::Center => taffy::JustifyContent::CENTER,
                JustifyContent::End => taffy::JustifyContent::FLEX_END,
                JustifyContent::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
                JustifyContent::SpaceAround => taffy::JustifyContent::SPACE_AROUND,
            },
            align_items: match style.align_items {
                AlignItems::Start => taffy::AlignItems::FLEX_START,
                AlignItems::Center => taffy::AlignItems::CENTER,
                AlignItems::End => taffy::AlignItems::FLEX_END,
                AlignItems::Stretch => taffy::AlignItems::STRETCH,
            },
            ..Default::default()
        };
        let mut leaf_ids: Vec<Option<taffy::NodeId>> = Vec::new();
        let mut leaf_styles: Vec<taffy::Style> = Vec::new();
        for item in items.iter() {
            let cs = &item.style;
            let fs = cs.font_size;
            let intrinsic = if item.cw.is_none() && item.basis.is_none() {
                if matches!(item.child.data, NodeData::Text { .. }) {
                    let txt = normalize_text(&html::visible_text(&item.child), false);
                    self.measure(txt.trim(), cs)
                } else {
                    self.intrinsic_width(&item.child, &child_anc, cs, 0)
                }
            } else { 0.0 };
            let w_dim = if let Some(w) = item.cw {
                taffy::Dimension::length(w)
            } else if intrinsic > 0.5 {
                taffy::Dimension::length((intrinsic.ceil() + 1.0).min(width))
            } else {
                taffy::Dimension::auto()
            };
            let h_dim = item.ch.map(taffy::Dimension::length).unwrap_or(taffy::Dimension::auto());
            let min_w = cs.min_width.as_ref().and_then(|l| l.resolve(width, fs, vp));
            let max_w = cs.max_width.as_ref().and_then(|l| l.resolve(width, fs, vp));
            let ls = taffy::Style {
                size: taffy::Size { width: w_dim, height: h_dim },
                min_size: taffy::Size {
                    width: min_w.map(taffy::style::LengthPercentageAuto::length).unwrap_or_else(taffy::style::LengthPercentageAuto::auto),
                    height: taffy::style::LengthPercentageAuto::auto(),
                },
                max_size: taffy::Size {
                    width: max_w.map(taffy::style::LengthPercentageAuto::length).unwrap_or_else(taffy::style::LengthPercentageAuto::auto),
                    height: taffy::style::LengthPercentageAuto::auto(),
                },
                flex_basis: item.basis.map(taffy::Dimension::length).unwrap_or_else(taffy::Dimension::auto),
                flex_grow: cs.flex_grow.max(0.0),
                flex_shrink: cs.flex_shrink.max(0.0),
                ..Default::default()
            };
            leaf_styles.push(ls.clone());
            leaf_ids.push(tree.new_leaf(ls).ok());
        }
        let ids: Vec<taffy::NodeId> = leaf_ids.iter().filter_map(|x| *x).collect();
        if ids.is_empty() { return; }
        let root = match tree.new_with_children(root_style.clone(), &ids) { Ok(r) => r, Err(_) => return };
        let _ = tree.compute_layout(root, taffy::Size { width: taffy::AvailableSpace::Definite(width), height: taffy::AvailableSpace::MaxContent });
        for (i, item) in items.iter().enumerate() {
            let Some(nid) = leaf_ids[i] else { continue; };
            if item.ch.is_some() { continue; }
            let w = tree.layout(nid).map(|l| l.size.width).unwrap_or(width).max(10.0);
            let mh = self.measure_box_height(&item.child, &child_anc, &item.style, w, 0);
            let mut ls = leaf_styles[i].clone();
            ls.size.height = taffy::Dimension::length(mh);
            let _ = tree.set_style(nid, ls);
        }
        let _ = tree.compute_layout(root, taffy::Size { width: taffy::AvailableSpace::Definite(width), height: taffy::AvailableSpace::MaxContent });
        let root_h = tree.layout(root).map(|l| l.size.height).unwrap_or(0.0).max(style.line_height);
        // Tall flex containers fall back to DOM-order block flow so content paginates cleanly.
        if root_h + pt + pb > full_page_h - 1.0 {
            let mut first = true;
            for item in items.iter() {
                if !first && gap_row > 0.0 { self.y += gap_row; }
                first = false;
                if matches!(item.child.data, NodeData::Text { .. }) {
                    let mut toks = Vec::new();
                    self.inline_tokens(&item.child, &child_anc, &item.style, None, &mut toks, 0);
                    self.layout_paragraph_inline(toks, &item.style, x, width, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
                } else {
                    let cr = RectF::new(x, self.y, width, containing.height);
                    self.layout_block(&item.child, &child_anc, Some(style), cr, depth + 1);
                }
            }
            if mb > 0.0 { self.pending_margin = mb; }
            return;
        }
        if self.y + root_h + pt + pb > self.col_bottom() + 0.5 && self.y > self.content_top + 0.5 {
            if self.col_ctx.is_some() { self.next_column(); } else { self.new_page(); }
        }
        let base_y = self.y + pt;
        let box_rect = RectF::new(x - pl, self.y, width + pl + pr, root_h + pt + pb);
        self.push_box_decor(style, box_rect);
        for (i, item) in items.iter().enumerate() {
            let Some(nid) = leaf_ids[i] else { continue; };
            let (loc_x, loc_y, size) = match tree.layout(nid) {
                Ok(l) => (l.location.x, l.location.y, l.size),
                Err(_) => (0.0, 0.0, taffy::Size { width: item.cw.unwrap_or(width), height: item.ch.unwrap_or(root_h) }),
            };
            let cx = x + loc_x.max(0.0);
            let cy = base_y + loc_y.max(0.0);
            let cw_px = size.width.max(10.0);
            let ch_px = size.height.max(10.0);
            let saved_y = self.y;
            self.y = cy;
            if matches!(item.child.data, NodeData::Text { .. }) {
                let mut toks = Vec::new();
                self.inline_tokens(&item.child, &child_anc, &item.style, None, &mut toks, 0);
                self.layout_paragraph_inline(toks, &item.style, cx, cw_px, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
            } else {
                let cr = RectF::new(cx, cy, cw_px, ch_px);
                self.layout_block(&item.child, &child_anc, Some(style), cr, depth + 1);
            }
            self.y = saved_y;
        }
        self.y = base_y + root_h + pb;
        if mb > 0.0 { self.pending_margin = mb; }
    }

    // ---------------- columns ----------------
    fn layout_columns(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, depth: usize) {
        let (mt, _mr, mb, ml, pt, _pr, pb, pl) = self.box_metrics(style, containing.width);
        if self.y > self.content_top + 0.5 { self.y += mt.max(self.pending_margin); }
        self.pending_margin = 0.0;
        let cols = style.columns.clamp(1, 4) as usize;
        let gap = style.column_gap.max(0.0);
        let total_w = (containing.width - ml - pl).max(80.0);
        let col_w = ((total_w - gap * (cols as f32 - 1.0)) / cols as f32).max(40.0);
        // Start multi-column blocks on a fresh page when the remaining height is too small.
        if self.y > self.content_top + 0.5 && (self.content_bottom - self.y - pb) < style.line_height.max(style.font_size * 1.2) * 4.0 {
            self.new_page();
        }
        let top = self.y + pt;
        let col_h = (self.content_bottom - top - pb).max(40.0);
        let saved_col = self.col_ctx;
        let ctx = ColumnCtx { x0: containing.x + ml + pl, col_w, col_h, cols, gap, current: 0, page_top: top };
        self.col_ctx = Some(ctx);
        self.y = top;
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let mut inline_buf: Vec<Token> = Vec::new();
        let block_children: Vec<Handle> = html::children(node).into_iter().filter(|c| {
            if let Some(t) = html::local_name(c) { is_block_tag(&t) || matches!(t.as_str(), "div" | "p" | "figure" | "table" | "ul" | "ol") } else { false }
        }).collect();
        let assign_columns = block_children.len() > 1 && block_children.len() <= cols;
        let mut block_seen = 0usize;
        for child in html::children(node) {
            let ctag = html::local_name(&child).unwrap_or_default();
            let cstyle = self.style_for(&child, &child_anc, Some(style));
            if cstyle.display == Display::None { continue; }
            let is_block = is_block_tag(&ctag) || matches!(cstyle.display, Display::Block | Display::Flex | Display::Table | Display::ListItem);
            if is_block {
                if !inline_buf.is_empty() {
                    let toks = std::mem::take(&mut inline_buf);
                    let x = self.page_left();
                    self.layout_paragraph_inline(toks, style, x, col_w, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
                }
                if assign_columns {
                    if let Some(mut cc) = self.col_ctx {
                        cc.current = block_seen.min(cols - 1);
                        self.col_ctx = Some(cc);
                        self.y = top;
                    }
                }
                block_seen += 1;
                let cr = RectF::new(self.page_left(), self.y, col_w, col_h);
                self.layout_block(&child, &child_anc, Some(style), cr, depth + 1);
            } else {
                self.inline_tokens(&child, &child_anc, style, None, &mut inline_buf, 0);
            }
        }
        if !inline_buf.is_empty() {
            let x = self.page_left();
            self.layout_paragraph_inline(inline_buf, style, x, col_w, None, (0.0, 0.0, 0.0, 0.0), None, None, false);
        }
        // consume remaining columns to keep page layout consistent
        if let Some(c) = self.col_ctx {
            if c.current + 1 < c.cols {
                let mut cc = c;
                while cc.current + 1 < cc.cols { cc.current += 1; }
                self.col_ctx = Some(cc);
            }
        }
        self.col_ctx = saved_col;
        self.y = top + col_h + pb;
        if self.y > self.content_bottom + 0.5 { self.new_page(); }
        if mb > 0.0 { self.pending_margin = mb; }
    }

    // ---------------- vertical writing ----------------
    fn v_col_w(&self, style: &Style) -> f32 {
        let fs = style.font_size.max(6.0);
        style.line_height.max(fs * 1.2).min(fs * 2.2).max(6.0)
    }

    fn contains_image(node: &Handle) -> bool {
        for c in html::children(node) {
            if let Some(t) = html::local_name(&c) {
                if t == "img" || t == "svg" || t == "image" { return true; }
            }
            if Self::contains_image(&c) { return true; }
        }
        false
    }

    fn layout_vertical(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, containing: RectF, depth: usize) {
        let (mt, _mr, mb, _ml, pt, _pr, pb, _pl) = self.box_metrics(style, containing.width);
        let top = (self.y + mt + pt).max(self.content_top);
        let bottom = (self.content_bottom - mb - pb).max(top + style.font_size.max(6.0));
        let right = containing.x + containing.width;
        let left = containing.x;
        let mut ctx = VertCtx { right, left, top, bottom, x: right, y: top };
        self.v_children(node, ancestors, style, &mut ctx, depth + 1);
        self.y = self.content_bottom;
        if mb > 0.0 { self.pending_margin = mb; }
    }

    fn v_children(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, ctx: &mut VertCtx, depth: usize) {
        if depth > MAX_DEPTH { return; }
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let mut inline_buf: Vec<Token> = Vec::new();
        for child in html::children(node) {
            let ctag = html::local_name(&child).unwrap_or_default();
            if !ctag.is_empty() && matches!(ctag.as_str(), "script" | "style" | "head" | "title" | "meta" | "link" | "rt" | "rp" | "defs" | "symbol") { continue; }
            if ctag.is_empty() {
                self.inline_tokens(&child, &child_anc, style, None, &mut inline_buf, 0);
                continue;
            }
            let cstyle = self.style_for(&child, &child_anc, Some(style));
            if cstyle.display == Display::None { continue; }
            let is_img = matches!(ctag.as_str(), "img" | "svg");
            let wrapper_img = cstyle.display == Display::InlineBlock && Self::contains_image(&child);
            let block = is_img || wrapper_img || is_block_tag(&ctag)
                || matches!(cstyle.display, Display::Block | Display::ListItem | Display::Table | Display::TableRow | Display::TableCell | Display::Flex | Display::Grid | Display::FlowRoot);
            if !block {
                self.inline_tokens(&child, &child_anc, style, None, &mut inline_buf, 0);
                continue;
            }
            if !inline_buf.is_empty() {
                let toks = std::mem::take(&mut inline_buf);
                self.v_render_tokens(toks, style, ctx);
            }
            if is_img {
                self.v_layout_image_block(&child, &cstyle, ctx);
            } else if wrapper_img {
                let mut toks = Vec::new();
                self.inline_tokens(&child, &child_anc, style, None, &mut toks, 0);
                self.v_render_tokens(toks, &cstyle, ctx);
                if ctx.y > ctx.top + 1.0 { ctx.next_col(self.v_col_w(&cstyle), self); }
            } else {
                self.v_layout_block(&child, &child_anc, &cstyle, ctx, depth + 1);
            }
        }
        if !inline_buf.is_empty() {
            let toks = std::mem::take(&mut inline_buf);
            self.v_render_tokens(toks, style, ctx);
        }
    }

    fn v_layout_block(&mut self, node: &Handle, ancestors: &[Handle], style: &Style, ctx: &mut VertCtx, depth: usize) {
        if depth > MAX_DEPTH { return; }
        let child_anc = { let mut a = ancestors.to_vec(); a.push(node.clone()); a };
        let fs = style.font_size.max(1.0);
        let avail_w = (ctx.right - ctx.left).max(1.0);
        let mr = style.margin_right.resolve(avail_w, fs, (self.page_w, self.page_h)).unwrap_or(0.0).clamp(0.0, 80.0);
        if mr > 0.0 && ctx.x < ctx.right - 0.5 { ctx.x -= mr.min(40.0); }
        let mut has_block = false;
        for c in html::children(node) {
            let ct = html::local_name(&c).unwrap_or_default();
            if ct.is_empty() || matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link" | "defs" | "symbol") { continue; }
            let cs = self.style_for(&c, &child_anc, Some(style));
            if cs.display == Display::None { continue; }
            let is_img = matches!(ct.as_str(), "img" | "svg");
            let wrapper = cs.display == Display::InlineBlock && Self::contains_image(&c);
            if is_img || wrapper || is_block_tag(&ct)
                || matches!(cs.display, Display::Block | Display::ListItem | Display::Table | Display::TableRow | Display::TableCell | Display::Flex | Display::Grid | Display::FlowRoot) {
                has_block = true;
                break;
            }
        }
        if has_block {
            self.v_children(node, ancestors, style, ctx, depth + 1);
        } else {
            let mut toks = Vec::new();
            for c in html::children(node) {
                let ct = html::local_name(&c).unwrap_or_default();
                if matches!(ct.as_str(), "script" | "style" | "head" | "title" | "meta" | "link" | "rt" | "rp" | "defs" | "symbol") { continue; }
                self.inline_tokens(&c, &child_anc, style, None, &mut toks, 0);
            }
            let col_w = self.v_col_w(style);
            let indent = style.text_indent.resolve((ctx.bottom - ctx.top).max(1.0), fs, (self.page_w, self.page_h)).unwrap_or(0.0).clamp(0.0, 120.0);
            if indent > 0.5 && !toks.is_empty() {
                ctx.ensure(indent, col_w, self);
                ctx.y += indent;
            }
            self.v_render_tokens(toks, style, ctx);
            if ctx.y > ctx.top + 1.0 { ctx.next_col(col_w, self); }
        }
        let ml = style.margin_left.resolve(avail_w, fs, (self.page_w, self.page_h)).unwrap_or(0.0).clamp(0.0, 80.0);
        if ml > 0.0 {
            ctx.x -= ml.min(40.0);
            if ctx.x - 10.0 < ctx.left { self.new_page(); ctx.x = ctx.right; ctx.y = ctx.top; }
        }
    }

    fn v_layout_image_block(&mut self, node: &Handle, style: &Style, ctx: &mut VertCtx) {
        let tag = html::local_name(node).unwrap_or_default();
        let vp = (self.page_w, self.page_h);
        let fs = style.font_size.max(1.0);
        let avail_h = (ctx.bottom - ctx.top).max(10.0);
        let avail_w = (ctx.right - ctx.left).max(10.0);
        let mr = style.margin_right.resolve(avail_w, fs, vp).unwrap_or(0.0).clamp(0.0, avail_w * 0.3);
        let ml = style.margin_left.resolve(avail_w, fs, vp).unwrap_or(0.0).clamp(0.0, avail_w * 0.3);
        if tag == "img" {
            let Some(src) = html::attr(node, "src") else { return; };
            let Some(path) = self.resolve_resource(&src) else { return; };
            let Some(bytes) = self.doc.read_resource(&path) else { return; };
            let (iw, ih) = image_dims(&bytes).unwrap_or((300, 200));
            let cw = style.width.as_ref().and_then(|l| l.resolve(avail_w, fs, vp));
            let ch = style.height.as_ref().and_then(|l| l.resolve(avail_h, fs, vp));
            let (mut w, mut h) = match (cw, ch) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) => (w, w * ih as f32 / iw.max(1) as f32),
                (None, Some(h)) => (h * iw as f32 / ih.max(1) as f32, h),
                (None, None) => (iw as f32, ih as f32),
            };
            if w <= 0.0 || h <= 0.0 { return; }
            let max_w = avail_w * 0.75;
            if w > max_w { h *= max_w / w; w = max_w; }
            if h > avail_h { w *= avail_h / h; h = avail_h; }
            ctx.x -= mr;
            let x = ctx.x - w;
            let rect = RectF::new(x, ctx.top, w, h);
            self.cur_ops.push(DrawOp::Image { rect, bytes });
            ctx.x -= w + ml;
            ctx.y = ctx.top;
            if ctx.x - 10.0 < ctx.left { self.new_page(); ctx.x = ctx.right; ctx.y = ctx.top; }
        } else if tag == "svg" {
            let mut toks = Vec::new();
            self.inline_tokens(node, &[], style, None, &mut toks, 0);
            self.v_render_tokens(toks, style, ctx);
            if ctx.y > ctx.top + 1.0 { ctx.next_col(self.v_col_w(style), self); }
        }
    }

    fn v_draw_emphasis(&mut self, style: &Style, base_x: f32, col_right: f32, y: f32, fs: f32) {
        let Some(kind) = style.emphasis else { return; };
        let mut color = style.emphasis_color.unwrap_or(style.color);
        color.a = ((color.a as f32) * style.opacity.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u8;
        if color.a == 0 { return; }
        let gap = (col_right - (base_x + fs)).max(0.0);
        let size = (fs * 0.18).clamp(3.0, 14.0);
        let cx = (base_x + fs + (gap * 0.5).max(size * 0.25)).min(col_right - size * 0.25);
        let cy = y + fs * 0.5;
        let circle = |d: f32| RectF::new(cx - d / 2.0, cy - d / 2.0, d, d);
        match kind {
            EmphasisStyle::Dot => {
                let d = size * 0.85;
                self.cur_ops.push(DrawOp::Fill { rect: circle(d), color, radius: d / 2.0 });
            }
            EmphasisStyle::OpenDot => {
                let d = size * 1.0;
                self.cur_ops.push(DrawOp::Stroke { rect: circle(d), color, width: (size * 0.22).max(1.0), radius: d / 2.0 });
            }
            EmphasisStyle::Circle => {
                let d = size * 1.15;
                self.cur_ops.push(DrawOp::Fill { rect: circle(d), color, radius: d / 2.0 });
            }
            EmphasisStyle::OpenCircle => {
                let d = size * 1.3;
                self.cur_ops.push(DrawOp::Stroke { rect: circle(d), color, width: (size * 0.22).max(1.0), radius: d / 2.0 });
            }
            EmphasisStyle::DoubleCircle => {
                let outer = size * 1.7;
                self.cur_ops.push(DrawOp::Stroke { rect: circle(outer), color, width: (size * 0.18).max(1.0), radius: outer / 2.0 });
                let inner = size * 0.7;
                self.cur_ops.push(DrawOp::Fill { rect: circle(inner), color, radius: inner / 2.0 });
            }
            EmphasisStyle::Triangle => {
                let d = size * 1.0;
                let rect = RectF::new(cx - d / 2.0, cy - d / 2.0, d, d);
                let affine = Affine2D::translate(cx, cy).then(Affine2D::rotate(45.0)).then(Affine2D::translate(-cx, -cy));
                self.cur_ops.push(DrawOp::Group { affine, clip: None, ops: vec![DrawOp::Fill { rect, color, radius: 0.0 }] });
            }
            EmphasisStyle::Sesame | EmphasisStyle::OpenSesame => {
                let h = size * 1.45;
                let w = size * 0.65;
                let rect = RectF::new(cx - w / 2.0, cy - h / 2.0, w, h);
                let affine = Affine2D::translate(cx, cy).then(Affine2D::rotate(35.0)).then(Affine2D::translate(-cx, -cy));
                let op = if matches!(kind, EmphasisStyle::OpenSesame) {
                    DrawOp::Stroke { rect, color, width: (w * 0.4).max(1.0), radius: w / 2.0 }
                } else {
                    DrawOp::Fill { rect, color, radius: w / 2.0 }
                };
                self.cur_ops.push(DrawOp::Group { affine, clip: None, ops: vec![op] });
            }
        }
    }

    fn v_draw_glyph(&mut self, text: &str, style: &Style, x: f32, y: f32, fs: f32, lh: f32, char_start: usize, char_len: usize, link: Option<&String>, weight: u16) {
        let mut color = style.color;
        color.a = ((color.a as f32) * style.opacity.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u8;
        let op = TextOp {
            text: text.to_string(), x, y, width: fs, font_size: fs, line_height: lh,
            color, family: style.font_family.clone(), weight: weight.max(100),
            italic: style.italic && char_len > 0, underline: style.underline && char_len > 0,
            letter_spacing: 0.0, link: link.cloned(), char_start, char_len,
        };
        self.cur_ops.push(DrawOp::Text(op));
        let rect = RectF::new(x, y, fs, lh);
        if char_len > 0 {
            self.cur_runs.push(TextRun { text: text.to_string(), rect, font_size: fs, link: link.cloned(), char_start, char_len });
        }
        if let Some(href) = link { self.add_link(rect, href); }
    }

    fn v_render_image_token(&mut self, tok: &Token, desired_h: Option<f32>, ctx: &mut VertCtx, col_w: f32, fs: f32) {
        let (iw, ih, bytes_opt, svg_opt) = match &tok.kind {
            TokenKind::Image { bytes, w, h } => {
                let (a, b) = image_dims(bytes).unwrap_or((*w as u32, *h as u32));
                (a.max(1) as f32, b.max(1) as f32, Some(bytes.clone()), None)
            }
            TokenKind::Svg { svg, .. } => {
                let (a, b) = svg_intrinsic(svg);
                (a.max(1.0), b.max(1.0), None, Some(svg.clone()))
            }
            _ => return,
        };
        let max_w = ((ctx.right - ctx.left) * 0.78).max(20.0);
        let max_h = ((ctx.bottom - ctx.top) * 0.9).max(20.0);
        let (mut w, mut h) = (iw, ih);
        if let Some(dh) = desired_h {
            if dh > 1.0 && dh < max_h * 1.2 { h = dh; w = h * iw / ih; }
        }
        if w > max_w { h *= max_w / w; w = max_w; }
        if h > max_h { w *= max_h / h; h = max_h; }
        if w < 0.5 || h < 0.5 { return; }
        ctx.ensure(h + fs * 0.2, col_w, self);
        let x = ctx.x - w;
        let rect = RectF::new(x, ctx.y, w, h);
        if let Some(bytes) = bytes_opt { self.cur_ops.push(DrawOp::Image { rect, bytes }); }
        else if let Some(svg) = svg_opt { self.cur_ops.push(DrawOp::Svg { rect, svg }); }
        if let Some(href) = &tok.link { self.add_link(rect, href); }
        ctx.y += h + fs * 0.1;
        if w > col_w { ctx.x -= w - col_w; }
    }

    fn v_render_tokens(&mut self, tokens: Vec<Token>, block_style: &Style, ctx: &mut VertCtx) {
        let base_col_w = self.v_col_w(block_style);
        for tok in tokens {
            let fs = tok.style.font_size.max(1.0);
            let lh = tok.style.line_height.max(fs * 1.2);
            let col_w = base_col_w.max(fs * 1.25).min(fs * 2.2);
            match &tok.kind {
                TokenKind::Break => { ctx.next_col(col_w, self); }
                TokenKind::Space => {
                    if ctx.y <= ctx.top + 0.5 { continue; }
                    ctx.ensure(fs * 0.6, col_w, self);
                    ctx.y += fs * 0.6;
                }
                TokenKind::Text => {
                    for ch in tok.text.chars() {
                        if ch.is_whitespace() {
                            ctx.ensure(fs * 0.5, col_w, self);
                            ctx.y += fs * 0.55;
                            continue;
                        }
                        ctx.ensure(lh, col_w, self);
                        let s = ch.to_string();
                        let x = ctx.x - (col_w + fs) / 2.0;
                        self.v_draw_glyph(&s, &tok.style, x, ctx.y, fs, lh, tok.char_start, 1, tok.link.as_ref(), tok.style.font_weight);
                        self.v_draw_emphasis(&tok.style, x, ctx.x, ctx.y, fs);
                        ctx.y += lh;
                    }
                }
                TokenKind::Ruby { rt } => {
                    let chars: Vec<char> = tok.text.chars().collect();
                    if chars.is_empty() { continue; }
                    for (ci, ch) in chars.iter().enumerate() {
                        ctx.ensure(lh, col_w, self);
                        if ci == 0 && !rt.is_empty() {
                            let rfs = (fs * 0.5).max(6.0);
                            let shift = rfs * 0.6;
                            let base_x = ctx.x - (col_w + fs) / 2.0 - shift;
                            let s = ch.to_string();
                            self.v_draw_glyph(&s, &tok.style, base_x, ctx.y, fs, lh, tok.char_start, 1, tok.link.as_ref(), tok.style.font_weight);
                            self.v_draw_emphasis(&tok.style, base_x, ctx.x, ctx.y, fs);
                            let rx = base_x + fs + 1.0;
                            let mut ry = ctx.y;
                            let rlh = rfs * 1.05;
                            for rc in rt.chars() {
                                let rs = rc.to_string();
                                self.v_draw_glyph(&rs, &tok.style, rx, ry, rfs, rlh, 0, 0, None, 400);
                                ry += rlh;
                            }
                        } else {
                            let s = ch.to_string();
                            let x = ctx.x - (col_w + fs) / 2.0;
                            self.v_draw_glyph(&s, &tok.style, x, ctx.y, fs, lh, tok.char_start + ci, 1, tok.link.as_ref(), tok.style.font_weight);
                        }
                        ctx.y += lh;
                    }
                }
                TokenKind::Image { .. } | TokenKind::Svg { .. } => {
                    self.v_render_image_token(&tok, None, ctx, col_w, fs);
                }
                TokenKind::InlineBlock { lines, style: box_style, height, .. } => {
                    let mut imgs: Vec<Token> = Vec::new();
                    collect_line_images(lines, &mut imgs);
                    if !imgs.is_empty() {
                        let desired_h = box_style.height.as_ref().and_then(|l| l.resolve(self.page_h, box_style.font_size.max(1.0), (self.page_w, self.page_h))).or(Some(*height));
                        for img in imgs {
                            self.v_render_image_token(&img, desired_h, ctx, col_w, fs);
                        }
                    } else {
                        let mut nested: Vec<Token> = Vec::new();
                        for l in lines {
                            for p in &l.tokens { nested.push(p.token.clone()); }
                        }
                        self.v_render_tokens(nested, box_style, ctx);
                    }
                }
            }
        }
    }
}

impl VertCtx {
    fn next_col(&mut self, width: f32, st: &mut LayoutState<'_>) {
        self.x -= width.max(1.0);
        self.y = self.top;
        if self.x - width < self.left - 0.5 {
            st.new_page();
            self.x = self.right;
            self.y = st.content_top;
            self.top = st.content_top;
            self.bottom = st.content_bottom;
        }
    }

    fn ensure(&mut self, h: f32, width: f32, st: &mut LayoutState<'_>) {
        if self.y + h > self.bottom + 0.5 && self.y > self.top + 0.5 {
            self.next_col(width, st);
        }
    }
}

fn collect_line_images(lines: &[Line], out: &mut Vec<Token>) {
    for l in lines {
        for p in &l.tokens {
            match &p.token.kind {
                TokenKind::Image { .. } | TokenKind::Svg { .. } => out.push(p.token.clone()),
                TokenKind::InlineBlock { lines, .. } => collect_line_images(lines, out),
                _ => {}
            }
        }
    }
}
fn valign_offset(va: VerticalAlign, line_h: f32, h: f32) -> f32 {
    match va {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Middle => (line_h - h) / 2.0,
        VerticalAlign::Bottom => line_h - h,
        VerticalAlign::Baseline => (line_h - h).max(0.0) * 0.6,
        _ => (line_h - h).max(0.0) / 2.0,
    }
}

fn roman(mut n: u16) -> String {
    let table = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
                 (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (v, s) in table {
        while n >= v { out.push_str(s); n -= v; }
    }
    out
}

fn attr_len(node: &Handle, name: &str, containing: f32, fs: f32) -> Option<f32> {
    let raw = html::attr(node, name)?;
    let v = raw.trim();
    if v.is_empty() { return None; }
    if let Some(p) = v.strip_suffix('%') { return p.parse::<f32>().ok().map(|x| x * containing / 100.0); }
    css::parse_len_opt(v).and_then(|l| l.resolve(containing, fs, (containing, containing)))
}

fn image_dims(bytes: &[u8]) -> Option<(u32, u32)> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    reader.into_dimensions().ok()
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

pub fn page_for_offset(ch: &ReflowChapter, offset: usize) -> usize {
    if ch.pages.is_empty() { return 0; }
    for (i, p) in ch.pages.iter().enumerate() {
        if offset >= p.start_char && offset < p.end_char.max(p.start_char + 1) { return i; }
    }
    for (i, p) in ch.pages.iter().enumerate().rev() {
        if p.start_char <= offset { return i; }
    }
    0
}

// ---------------- rendering ----------------
pub fn render_reflow_page(doc: &EpubDocument, ch: &ReflowChapter, page_index: usize, opts: &ReflowOptions) -> Result<PageImage> {
    let p = ch.pages.get(page_index).ok_or(DocError::PageOutOfRange(page_index))?;
    let (w, h) = opts.clamped()?;
    let mut pixmap = gfx::new_pixmap(w, h)?;
    gfx::fill_all(&mut pixmap, tiny_skia::Color::WHITE);
    let mut guard = doc.fonts.lock().map_err(|_| DocError::Io("font lock poisoned"))?;
    if guard.is_none() { *guard = Some(Fonts::new_prefer(doc.font_dir(), doc.embedded_fonts(), opts.font_file.as_deref())); }
    let fonts = guard.as_mut().ok_or(DocError::Io("font init failed"))?;
    if let Some(ff) = &opts.font_file {
        if let Some(fam) = fonts.ensure_font_file(ff) {
            fonts.add_alias("legado-user", &fam);
            fonts.add_alias("serif", &fam);
        }
    }
    for op in &p.ops {
        render_draw_op(&mut pixmap, fonts, op, Affine2D::IDENTITY, 0);
    }
    let image = gfx::pixmap_to_gray(&pixmap);
    let links = resolve_page_links(ch, page_index, &p.links);
    Ok(PageImage { page: page_index, image, text_runs: p.text_runs.clone(), links })
}

/// 序列化可重排页为阅读器绘制指令（DLST + JSON）：
/// 文本保留字号/基线/颜色/字距/下划线，矢量保留填充/描边/渐变几何，
/// 位图与 SVG 预转为灰度 + 可选 alpha 平面；非轴对齐变换子树先栅格化。
pub fn render_reflow_display_list(doc: &EpubDocument, ch: &ReflowChapter, page_index: usize, opts: &ReflowOptions) -> Result<Vec<u8>> {
    let p = ch.pages.get(page_index).ok_or(DocError::PageOutOfRange(page_index))?;
    let (w, h) = opts.clamped()?;
    let mut guard = doc.fonts.lock().map_err(|_| DocError::Io("font lock poisoned"))?;
    if guard.is_none() { *guard = Some(Fonts::new_prefer(doc.font_dir(), doc.embedded_fonts(), opts.font_file.as_deref())); }
    let fonts = guard.as_mut().ok_or(DocError::Io("font init failed"))?;
    if let Some(ff) = &opts.font_file {
        if let Some(fam) = fonts.ensure_font_file(ff) {
            fonts.add_alias("legado-user", &fam);
            fonts.add_alias("serif", &fam);
        }
    }
    let mut dw = DisplayWriter { fonts, page_w: w as f32, page_h: h as f32, first: true, out: String::with_capacity(16384) };
    use std::fmt::Write as _;
    let _ = write!(&mut dw.out, "{{\"w\":{},\"h\":{},\"ops\":[", w, h);
    dw.emit_ops(&p.ops, Affine2D::IDENTITY, None, 0);
    dw.out.push_str("]}");
    let mut bytes = Vec::with_capacity(dw.out.len() + 4);
    bytes.extend_from_slice(b"DLST");
    bytes.extend_from_slice(dw.out.as_bytes());
    Ok(bytes)
}

fn jf(out: &mut String, v: f32) {
    use std::fmt::Write as _;
    let v = if v.is_finite() { v } else { 0.0 };
    let _ = write!(out, "{:.2}", v);
}

fn json_escape_into(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn emit_json_color(out: &mut String, c: Color) {
    use std::fmt::Write as _;
    let _ = write!(out, "[{},{},{},{}]", c.r, c.g, c.b, c.a);
}

fn emit_json_clip(out: &mut String, clip: Option<RectF>) {
    if let Some(c) = clip {
        if c.width > 0.0 && c.height > 0.0 {
            out.push_str(",\"cl\":[");
            jf(out, c.x); out.push(',');
            jf(out, c.y); out.push(',');
            jf(out, c.width); out.push(',');
            jf(out, c.height); out.push(']');
        }
    }
}

fn rect_intersect(a: RectF, b: RectF) -> Option<RectF> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.right().min(b.right());
    let y1 = a.bottom().min(b.bottom());
    if x1 <= x0 || y1 <= y0 { None } else { Some(RectF::new(x0, y0, x1 - x0, y1 - y0)) }
}

fn normalize_gradient_stops(g: &GradientSpec, axis_len: f32) -> Vec<(f32, Color)> {
    let n = g.stops.len();
    if n == 0 { return Vec::new(); }
    let mut pos: Vec<Option<f32>> = g.stops.iter().map(|s| match &s.pos {
        Some(Len::Pct(p)) => Some(*p / 100.0),
        Some(Len::Px(v)) => if axis_len > 0.1 { Some(*v / axis_len) } else { None },
        Some(Len::Em(v)) => if axis_len > 0.1 { Some(*v * 16.0 / axis_len) } else { None },
        Some(Len::Rem(v)) => if axis_len > 0.1 { Some(*v * 16.0 / axis_len) } else { None },
        _ => None,
    }).collect();
    if pos[0].is_none() { pos[0] = Some(0.0); }
    if pos[n - 1].is_none() { pos[n - 1] = Some(1.0); }
    let mut i = 0usize;
    while i < n {
        if pos[i].is_none() {
            let mut j = i;
            while j < n && pos[j].is_none() { j += 1; }
            let left = if i > 0 { pos[i - 1].unwrap_or(0.0) } else { 0.0 };
            let right = if j < n { pos[j].unwrap_or(1.0) } else { 1.0 };
            let count = (j - i + 1) as f32;
            for k in i..j.min(n) {
                let t = (k - i + 1) as f32 / count;
                pos[k] = Some(left + (right - left) * t);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut vals: Vec<f32> = pos.into_iter().map(|p| p.unwrap_or(0.0)).collect();
    if g.repeating {
        let period = *vals.last().unwrap_or(&1.0);
        if period > 0.001 {
            for v in vals.iter_mut() { *v /= period; }
        }
    }
    let mut out = Vec::with_capacity(n);
    let mut prev = -1e9f32;
    for (i, s) in g.stops.iter().enumerate() {
        let mut p = vals[i];
        if p < prev { p = prev; }
        prev = p;
        out.push((p, s.color));
    }
    out
}

fn gray_alpha_from_pixmap(pix: &tiny_skia::Pixmap, x0: u32, y0: u32, w: u32, h: u32) -> (Vec<u8>, Option<Vec<u8>>) {
    let pixels = pix.pixels();
    let stride = pix.width() as usize;
    let mut gray = Vec::with_capacity((w * h) as usize);
    let mut alpha = Vec::with_capacity((w * h) as usize);
    let mut has_alpha = false;
    for y in y0..(y0 + h) {
        for x in x0..(x0 + w) {
            let p = pixels[(y as usize) * stride + x as usize];
            let a = p.alpha();
            if a != 255 { has_alpha = true; }
            let l = (299u32 * p.red() as u32 + 587u32 * p.green() as u32 + 114u32 * p.blue() as u32 + 500) / 1000;
            gray.push(l as u8);
            alpha.push(a);
        }
    }
    (gray, if has_alpha { Some(alpha) } else { None })
}

struct DisplayWriter<'a> {
    fonts: &'a mut Fonts,
    page_w: f32,
    page_h: f32,
    first: bool,
    out: String,
}

impl<'a> DisplayWriter<'a> {
    fn begin(&mut self, tag: &str) {
        use std::fmt::Write as _;
        if !self.first { self.out.push(','); }
        self.first = false;
        let _ = write!(&mut self.out, "{{\"t\":\"{}\"", tag);
    }

    fn write_rect_geometry(&mut self, rect: RectF, radius: f32) {
        self.out.push_str(",\"x\":"); jf(&mut self.out, rect.x);
        self.out.push_str(",\"y\":"); jf(&mut self.out, rect.y);
        self.out.push_str(",\"w\":"); jf(&mut self.out, rect.width);
        self.out.push_str(",\"h\":"); jf(&mut self.out, rect.height);
        if radius > 0.01 {
            self.out.push_str(",\"r\":"); jf(&mut self.out, radius);
        }
    }

    fn emit_fill(&mut self, rect: RectF, color: Color, radius: f32, clip: Option<RectF>) {
        if rect.width <= 0.0 || rect.height <= 0.0 || color.a == 0 { return; }
        self.begin("r");
        self.write_rect_geometry(rect, radius);
        self.out.push_str(",\"c\":"); emit_json_color(&mut self.out, color);
        emit_json_clip(&mut self.out, clip);
        self.out.push('}');
    }

    fn emit_stroke(&mut self, rect: RectF, color: Color, width: f32, radius: f32, clip: Option<RectF>) {
        if rect.width <= 0.0 || rect.height <= 0.0 || width <= 0.0 || color.a == 0 { return; }
        self.begin("s");
        self.write_rect_geometry(rect, radius);
        self.out.push_str(",\"lw\":"); jf(&mut self.out, width);
        self.out.push_str(",\"c\":"); emit_json_color(&mut self.out, color);
        emit_json_clip(&mut self.out, clip);
        self.out.push('}');
    }

    fn emit_gradient(&mut self, rect: RectF, g: &GradientSpec, radius: f32, clip: Option<RectF>) {
        if rect.width <= 0.0 || rect.height <= 0.0 || g.stops.is_empty() { return; }
        self.begin("g");
        self.write_rect_geometry(rect, radius);
        match g.kind {
            GradientKind::Linear { angle_deg } => {
                let a = angle_deg.to_radians();
                let dx = a.sin();
                let dy = -a.cos();
                let len = (rect.width * dx.abs() + rect.height * dy.abs()).max(1.0);
                let cx = rect.x + rect.width / 2.0;
                let cy = rect.y + rect.height / 2.0;
                self.out.push_str(",\"k\":\"l\"");
                self.out.push_str(",\"x0\":"); jf(&mut self.out, cx - dx * len / 2.0);
                self.out.push_str(",\"y0\":"); jf(&mut self.out, cy - dy * len / 2.0);
                self.out.push_str(",\"x1\":"); jf(&mut self.out, cx + dx * len / 2.0);
                self.out.push_str(",\"y1\":"); jf(&mut self.out, cy + dy * len / 2.0);
                let stops = normalize_gradient_stops(g, len);
                self.write_stops(&stops, g.repeating);
            }
            GradientKind::Radial { cx, cy } => {
                let px = rect.x + cx.clamp(0.0, 1.0) * rect.width;
                let py = rect.y + cy.clamp(0.0, 1.0) * rect.height;
                let corners = [
                    (rect.x, rect.y),
                    (rect.x + rect.width, rect.y),
                    (rect.x, rect.y + rect.height),
                    (rect.x + rect.width, rect.y + rect.height),
                ];
                let r = corners.iter().map(|(x, y)| ((px - x).powi(2) + (py - y).powi(2)).sqrt()).fold(0.0f32, f32::max).max(1.0);
                self.out.push_str(",\"k\":\"r\"");
                self.out.push_str(",\"cx\":"); jf(&mut self.out, px);
                self.out.push_str(",\"cy\":"); jf(&mut self.out, py);
                self.out.push_str(",\"rr\":"); jf(&mut self.out, r);
                let stops = normalize_gradient_stops(g, r);
                self.write_stops(&stops, g.repeating);
            }
        }
        emit_json_clip(&mut self.out, clip);
        self.out.push('}');
    }

    fn write_stops(&mut self, stops: &[(f32, Color)], repeating: bool) {
        use std::fmt::Write as _;
        self.out.push_str(",\"rep\":");
        self.out.push_str(if repeating { "1" } else { "0" });
        self.out.push_str(",\"st\":[");
        for (i, (pos, color)) in stops.iter().enumerate() {
            if i > 0 { self.out.push(','); }
            self.out.push('[');
            jf(&mut self.out, *pos);
            self.out.push(',');
            emit_json_color(&mut self.out, *color);
            self.out.push(']');
        }
        self.out.push(']');
        let _ = write!(&mut self.out, "");
    }

    fn emit_text(&mut self, t: &TextOp, affine: Affine2D, clip: Option<RectF>) {
        if t.text.is_empty() { return; }
        let sx = affine.a;
        let sy = affine.d;
        let x = sx * t.x + affine.e;
        let y = sy * t.y + affine.f;
        let fs = t.font_size * sx;
        let lh = t.line_height * sy;
        let width = t.width * sx;
        let ls = t.letter_spacing * sx;
        if fs <= 0.0 || width <= 0.0 { return; }
        let style = Style {
            font_size: fs, line_height: lh, font_weight: t.weight, italic: t.italic,
            font_family: t.family.clone(), color: t.color, underline: t.underline, ..Style::default()
        };
        let (m_bl, m_lh) = shape_metrics(self.fonts, &style);
        let bl = y + (lh - m_lh).max(0.0) / 2.0 + m_bl;
        self.begin("t");
        self.out.push_str(",\"x\":"); jf(&mut self.out, x);
        self.out.push_str(",\"y\":"); jf(&mut self.out, y);
        self.out.push_str(",\"bl\":"); jf(&mut self.out, bl);
        self.out.push_str(",\"w\":"); jf(&mut self.out, width);
        self.out.push_str(",\"fs\":"); jf(&mut self.out, fs);
        self.out.push_str(",\"lh\":"); jf(&mut self.out, lh);
        if ls.abs() > 0.001 {
            self.out.push_str(",\"ls\":"); jf(&mut self.out, ls);
        }
        if t.weight >= 600 {
            self.out.push_str(",\"wt\":"); let _ = std::fmt::Write::write_fmt(&mut self.out, format_args!("{}", t.weight));
        }
        if t.underline { self.out.push_str(",\"ul\":1"); }
        if t.char_len > 0 {
            let _ = std::fmt::Write::write_fmt(&mut self.out, format_args!(",\"cs\":{},\"cn\":{}", t.char_start, t.char_len));
        }
        self.out.push_str(",\"c\":"); emit_json_color(&mut self.out, t.color);
        self.out.push_str(",\"s\":"); json_escape_into(&mut self.out, &t.text);
        emit_json_clip(&mut self.out, clip);
        self.out.push('}');
    }

    fn emit_image(&mut self, rect: RectF, gray: &[u8], alpha: Option<&[u8]>, iw: u32, ih: u32, clip: Option<RectF>) {
        use base64::Engine as _;
        use std::fmt::Write as _;
        if rect.width <= 0.0 || rect.height <= 0.0 || gray.is_empty() || iw == 0 || ih == 0 { return; }
        self.begin("i");
        self.out.push_str(",\"x\":"); jf(&mut self.out, rect.x);
        self.out.push_str(",\"y\":"); jf(&mut self.out, rect.y);
        self.out.push_str(",\"w\":"); jf(&mut self.out, rect.width);
        self.out.push_str(",\"h\":"); jf(&mut self.out, rect.height);
        let _ = write!(&mut self.out, ",\"iw\":{},\"ih\":{}", iw, ih);
        self.out.push_str(",\"d\":\"");
        self.out.push_str(&base64::engine::general_purpose::STANDARD.encode(gray));
        self.out.push('"');
        if let Some(a) = alpha {
            self.out.push_str(",\"al\":\"");
            self.out.push_str(&base64::engine::general_purpose::STANDARD.encode(a));
            self.out.push('"');
        }
        emit_json_clip(&mut self.out, clip);
        self.out.push('}');
    }

    fn emit_ops(&mut self, ops: &[DrawOp], affine: Affine2D, clip: Option<RectF>, depth: usize) {
        if depth > 12 { return; }
        let axis = affine.is_axis_aligned() && affine.a > 0.0 && affine.d > 0.0;
        for op in ops {
            match op {
                DrawOp::Fill { rect, color, radius } => {
                    if axis {
                        let r = affine.map_rect(*rect);
                        let rad = radius * affine.a.min(affine.d);
                        self.emit_fill(r, *color, rad, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Stroke { rect, color, width, radius } => {
                    if axis {
                        let r = affine.map_rect(*rect);
                        let rad = radius * affine.a.min(affine.d);
                        let w = width * ((affine.a + affine.d) * 0.5);
                        self.emit_stroke(r, *color, w, rad, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Gradient { rect, gradient, radius } => {
                    if axis {
                        let r = affine.map_rect(*rect);
                        let rad = radius * affine.a.min(affine.d);
                        self.emit_gradient(r, gradient, rad, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Text(t) => {
                    if axis {
                        self.emit_text(t, affine, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Image { rect, bytes } => {
                    if axis {
                        self.leaf_image(*rect, bytes, affine, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Svg { rect, svg } => {
                    if axis {
                        self.leaf_svg(*rect, svg, affine, clip);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
                DrawOp::Group { affine: local, clip: gclip, ops: inner } => {
                    let mut nclip = clip;
                    if let Some(c) = gclip {
                        nclip = match nclip {
                            Some(p) => rect_intersect(p, *c),
                            None => Some(*c),
                        };
                        if nclip.is_none() { continue; }
                    }
                    let combined = affine.then(*local);
                    let caxis = combined.is_axis_aligned() && combined.a > 0.0 && combined.d > 0.0;
                    if caxis {
                        self.emit_ops(inner, combined, nclip, depth + 1);
                    } else {
                        self.preraster_op(op, affine, clip);
                    }
                }
            }
        }
    }

    fn leaf_image(&mut self, rect: RectF, bytes: &[u8], affine: Affine2D, clip: Option<RectF>) {
        let r = affine.map_rect(rect);
        if r.width <= 0.0 || r.height <= 0.0 { return; }
        let tw = r.width.round().max(1.0) as u32;
        let th = r.height.round().max(1.0) as u32;
        if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS { return; }
        let Ok(img) = image::load_from_memory(bytes) else { return; };
        let resized = img.resize_exact(tw, th, image::imageops::FilterType::Triangle).to_rgba8();
        let mut gray = Vec::with_capacity((tw * th) as usize);
        let mut alpha = Vec::with_capacity((tw * th) as usize);
        let mut has_alpha = false;
        for p in resized.pixels() {
            let a = p[3];
            if a != 255 { has_alpha = true; }
            let l = (299u32 * p[0] as u32 + 587u32 * p[1] as u32 + 114u32 * p[2] as u32 + 500) / 1000;
            let prem = (l * a as u32 + 127) / 255;
            gray.push(prem as u8);
            alpha.push(a);
        }
        let alpha_ref = if has_alpha { Some(alpha.as_slice()) } else { None };
        self.emit_image(r, &gray, alpha_ref, tw, th, clip);
    }

    fn leaf_svg(&mut self, rect: RectF, svg_text: &str, affine: Affine2D, clip: Option<RectF>) {
        let r = affine.map_rect(rect);
        if r.width <= 0.0 || r.height <= 0.0 { return; }
        let tw = r.width.ceil().clamp(1.0, gfx::MAX_TEMP_SIDE as f32) as u32;
        let th = r.height.ceil().clamp(1.0, gfx::MAX_TEMP_SIDE as f32) as u32;
        if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS { return; }
        let Ok(mut pix) = gfx::new_pixmap(tw, th) else { return; };
        let db = self.fonts.svg_db();
        let target = RectF::new(0.0, 0.0, tw as f32, th as f32);
        if svg::render_svg_into(&mut pix, Affine2D::IDENTITY, target, svg_text, Fit::Contain, &db).is_err() { return; }
        let (gray, alpha) = gray_alpha_from_pixmap(&pix, 0, 0, tw, th);
        self.emit_image(r, &gray, alpha.as_deref(), tw, th, clip);
    }

    fn preraster_op(&mut self, op: &DrawOp, affine: Affine2D, clip: Option<RectF>) {
        let pw = self.page_w.max(1.0).round() as u32;
        let ph = self.page_h.max(1.0).round() as u32;
        let Ok(mut pix) = gfx::new_pixmap(pw, ph) else { return; };
        render_draw_op(&mut pix, self.fonts, op, affine, 0);
        let (cx0, cy0, cx1, cy1) = if let Some(c) = clip {
            let x0 = c.x.floor().clamp(0.0, pw as f32) as u32;
            let y0 = c.y.floor().clamp(0.0, ph as f32) as u32;
            let x1 = c.right().ceil().clamp(0.0, pw as f32) as u32;
            let y1 = c.bottom().ceil().clamp(0.0, ph as f32) as u32;
            (x0, y0, x1, y1)
        } else {
            (0, 0, pw, ph)
        };
        if cx1 <= cx0 || cy1 <= cy0 { return; }
        let pixels = pix.pixels();
        let stride = pix.width() as usize;
        let mut min_x = pw;
        let mut min_y = ph;
        let mut max_x = 0u32;
        let mut max_y = 0u32;
        let mut any = false;
        for y in cy0..cy1 {
            for x in cx0..cx1 {
                if pixels[(y as usize) * stride + x as usize].alpha() > 0 {
                    any = true;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        if !any { return; }
        let bw = max_x - min_x + 1;
        let bh = max_y - min_y + 1;
        let mut gray = Vec::with_capacity((bw * bh) as usize);
        let mut alpha = Vec::with_capacity((bw * bh) as usize);
        let mut has_alpha = false;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if let Some(c) = clip {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    if px < c.x || px > c.right() || py < c.y || py > c.bottom() {
                        gray.push(0);
                        alpha.push(0);
                        has_alpha = true;
                        continue;
                    }
                }
                let p = pixels[(y as usize) * stride + x as usize];
                let a = p.alpha();
                if a != 255 { has_alpha = true; }
                let l = (299u32 * p.red() as u32 + 587u32 * p.green() as u32 + 114u32 * p.blue() as u32 + 500) / 1000;
                gray.push(l as u8);
                alpha.push(a);
            }
        }
        let alpha_ref = if has_alpha { Some(alpha.as_slice()) } else { None };
        self.emit_image(RectF::new(min_x as f32, min_y as f32, bw as f32, bh as f32), &gray, alpha_ref, bw, bh, None);
    }
}

fn resolve_page_links(ch: &ReflowChapter, page_index: usize, pending: &[PendingLink]) -> Vec<Link> {
    pending.iter().filter_map(|l| {
        let target = if l.same_chapter {
            if let Some(anchor) = &l.anchor {
                let page = ch.anchors.get(anchor).map(|(pg, _)| *pg);
                match page { Some(pg) => LinkTarget::Page(pg), None => LinkTarget::Anchor(anchor.clone()) }
            } else {
                LinkTarget::Page(page_index)
            }
        } else if let Some(ch_idx) = l.target_chapter {
            LinkTarget::Chapter(ch_idx, l.anchor.clone())
        } else {
            LinkTarget::Uri(l.href.clone())
        };
        Some(Link { rect: l.rect, target })
    }).collect()
}

/// Text runs of a laid-out page without rasterizing it (selection / search / notes).
pub fn page_text_runs(doc: &EpubDocument, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<Vec<TextRun>> {
    let c = layout_chapter_cached(doc, chapter, opts)?;
    let p = c.pages.get(page).ok_or(DocError::PageOutOfRange(page))?;
    Ok(p.text_runs.clone())
}

/// Resolved links of a laid-out page without rasterizing it.
pub fn page_links(doc: &EpubDocument, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<Vec<Link>> {
    let c = layout_chapter_cached(doc, chapter, opts)?;
    let p = c.pages.get(page).ok_or(DocError::PageOutOfRange(page))?;
    Ok(resolve_page_links(&c, page, &p.links))
}

/// Hit-test a page point to a chapter source-text char offset (for selection / note anchoring).
pub fn hit_test(ch: &ReflowChapter, page_index: usize, x: f32, y: f32) -> Option<usize> {
    let p = ch.pages.get(page_index)?;
    for r in &p.text_runs {
        let pad = 2.0;
        if x >= r.rect.x - pad && x <= r.rect.right() + pad && y >= r.rect.y - pad && y <= r.rect.bottom() + pad {
            let n = r.text.chars().count();
            if n == 0 || r.rect.width <= 0.0 { return Some(r.char_start); }
            let frac = ((x - r.rect.x) / r.rect.width).clamp(0.0, 1.0);
            let idx = ((frac * n as f32).floor() as usize).min(n.saturating_sub(1));
            return Some(r.char_start + idx);
        }
    }
    None
}

fn alpha_num(n: i32) -> String {
    let mut v = n.max(1) as u32;
    let mut s = String::new();
    while v > 0 {
        v -= 1;
        s.insert(0, (b'a' + (v % 26) as u8) as char);
        v /= 26;
    }
    s
}

fn box_shadow_ops(style: &Style, rect: RectF, radius: f32) -> Vec<DrawOp> {
    let mut ops = Vec::new();
    for sh in &style.box_shadows {
        if sh.color.a == 0 { continue; }
        if sh.inset {
            let w = if sh.spread.abs() > 0.01 { sh.spread.abs() } else if sh.blur > 0.01 { (sh.blur * 0.5).max(1.0) } else { 1.0 };
            if rect.width > 2.0 * w && rect.height > 2.0 * w {
                let inner = RectF::new(rect.x + sh.x + w / 2.0, rect.y + sh.y + w / 2.0, rect.width - w, rect.height - w);
                ops.push(DrawOp::Stroke { rect: inner, color: sh.color, width: w, radius: (radius - w / 2.0).max(0.0) });
            }
        } else {
            let grow = sh.blur * 0.25 + sh.spread;
            let srect = RectF::new(rect.x + sh.x - grow, rect.y + sh.y - grow, rect.width + 2.0 * grow, rect.height + 2.0 * grow);
            let mut c = sh.color;
            let k = if sh.blur > 1.0 { 0.6 } else { 0.9 };
            c.a = ((c.a as f32) * k).round().clamp(0.0, 255.0) as u8;
            ops.push(DrawOp::Fill { rect: srect, color: c, radius: radius + grow });
        }
    }
    ops
}

fn box_border_ops(style: &Style, rect: RectF, radius: f32) -> Vec<DrawOp> {
    let sides = [style.border_top, style.border_right, style.border_bottom, style.border_left];
    if sides.iter().all(|s| s.is_none()) { return Vec::new(); }
    if let [Some(t), Some(r), Some(b), Some(l)] = sides {
        if (t.width - r.width).abs() < 0.01 && (t.width - b.width).abs() < 0.01 && (t.width - l.width).abs() < 0.01 {
            if t.color == r.color && t.color == b.color && t.color == l.color {
                return vec![DrawOp::Stroke { rect, color: t.color, width: t.width, radius }];
            }
            if radius > 0.5 {
                return vec![DrawOp::Stroke { rect, color: t.color, width: t.width, radius }];
            }
        }
    }
    let mut out = Vec::new();
    let x0 = rect.x;
    let y0 = rect.y;
    let x1 = rect.x + rect.width;
    let y1 = rect.y + rect.height;
    let bt = style.border_top.map(|s| s.width).unwrap_or(0.0);
    let bb = style.border_bottom.map(|s| s.width).unwrap_or(0.0);
    if let Some(t) = style.border_top {
        if t.width > 0.0 { out.push(DrawOp::Fill { rect: RectF::new(x0, y0, rect.width, t.width), color: t.color, radius: 0.0 }); }
    }
    if let Some(b) = style.border_bottom {
        if b.width > 0.0 { out.push(DrawOp::Fill { rect: RectF::new(x0, y1 - b.width, rect.width, b.width), color: b.color, radius: 0.0 }); }
    }
    let iy0 = y0 + bt;
    let iy1 = y1 - bb;
    if iy1 > iy0 + 0.01 {
        if let Some(l) = style.border_left {
            if l.width > 0.0 { out.push(DrawOp::Fill { rect: RectF::new(x0, iy0, l.width, iy1 - iy0), color: l.color, radius: 0.0 }); }
        }
        if let Some(r) = style.border_right {
            if r.width > 0.0 { out.push(DrawOp::Fill { rect: RectF::new(x1 - r.width, iy0, r.width, iy1 - iy0), color: r.color, radius: 0.0 }); }
        }
    }
    out
}

fn rounded_rect_path(rect: RectF, radius: f32) -> Option<tiny_skia::Path> {
    let r = radius.min(rect.width / 2.0).min(rect.height / 2.0).max(0.0);
    if r <= 0.01 {
        return tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
            .map(tiny_skia::PathBuilder::from_rect);
    }
    let x0 = rect.x; let y0 = rect.y; let x1 = rect.x + rect.width; let y1 = rect.y + rect.height;
    let k = 0.5522848 * r;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

fn render_draw_op(pixmap: &mut tiny_skia::Pixmap, fonts: &mut Fonts, op: &DrawOp, affine: Affine2D, depth: usize) {
    match op {
        DrawOp::Fill { rect, color, radius } => draw_fill(pixmap, *rect, *color, *radius, affine),
        DrawOp::Stroke { rect, color, width, radius } => draw_stroke(pixmap, *rect, *color, *width, *radius, affine),
        DrawOp::Gradient { rect, gradient, radius } => draw_gradient(pixmap, *rect, gradient, *radius, affine),
        DrawOp::Text(t) => draw_text_op(pixmap, fonts, t, affine),
        DrawOp::Image { rect, bytes } => { let _ = draw_image(pixmap, *rect, bytes, affine); }
        DrawOp::Svg { rect, svg } => {
            let db = fonts.svg_db();
            let _ = svg::render_svg_into(pixmap, affine, *rect, svg, Fit::Contain, &db);
        }
        DrawOp::Group { affine: local, clip, ops } => {
            if depth > 8 { return; }
            let combined = affine.then(*local);
            if let Some(clip) = clip {
                let page_w = pixmap.width() as f32;
                let page_h = pixmap.height() as f32;
                let x0 = clip.x.max(0.0).floor();
                let y0 = clip.y.max(0.0).floor();
                let x1 = clip.right().min(page_w).ceil();
                let y1 = clip.bottom().min(page_h).ceil();
                if x1 <= x0 || y1 <= y0 { return; }
                let tw = (x1 - x0).max(1.0) as u32;
                let th = (y1 - y0).max(1.0) as u32;
                if let Ok(mut tmp) = gfx::new_pixmap(tw, th) {
                    let shifted = Affine2D::translate(-x0, -y0).then(combined);
                    for inner in ops { render_draw_op(&mut tmp, fonts, inner, shifted, depth + 1); }
                    pixmap.draw_pixmap(x0 as i32, y0 as i32, tmp.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
            } else {
                for inner in ops { render_draw_op(pixmap, fonts, inner, combined, depth + 1); }
            }
        }
    }
}

fn draw_fill(pixmap: &mut tiny_skia::Pixmap, rect: RectF, color: Color, radius: f32, affine: Affine2D) {
    if rect.width <= 0.0 || rect.height <= 0.0 || color.a == 0 { return; }
    let Some(path) = rounded_rect_path(rect, radius) else { return; };
    let paint = tiny_skia::Paint { shader: tiny_skia::Shader::SolidColor(color.to_tiny()), anti_alias: true, ..Default::default() };
    pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, affine.to_tiny(), None);
}

fn resolve_gradient_stops(g: &GradientSpec, axis_len: f32) -> Vec<tiny_skia::GradientStop> {
    let n = g.stops.len();
    if n == 0 { return Vec::new(); }
    let mut pos: Vec<Option<f32>> = g.stops.iter().map(|s| match &s.pos {
        Some(Len::Pct(p)) => Some(*p / 100.0),
        Some(Len::Px(v)) => if axis_len > 0.1 { Some(*v / axis_len) } else { None },
        Some(Len::Em(v)) => if axis_len > 0.1 { Some(*v * 16.0 / axis_len) } else { None },
        Some(Len::Rem(v)) => if axis_len > 0.1 { Some(*v * 16.0 / axis_len) } else { None },
        _ => None,
    }).collect();
    if pos[0].is_none() { pos[0] = Some(0.0); }
    if pos[n - 1].is_none() { pos[n - 1] = Some(1.0); }
    let mut i = 0usize;
    while i < n {
        if pos[i].is_none() {
            let mut j = i;
            while j < n && pos[j].is_none() { j += 1; }
            let left = if i > 0 { pos[i - 1].unwrap_or(0.0) } else { 0.0 };
            let right = if j < n { pos[j].unwrap_or(1.0) } else { 1.0 };
            let count = (j - i + 1) as f32;
            for k in i..j.min(n) {
                let t = (k - i + 1) as f32 / count;
                pos[k] = Some(left + (right - left) * t);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut vals: Vec<f32> = pos.into_iter().map(|p| p.unwrap_or(0.0)).collect();
    if g.repeating {
        let period = *vals.last().unwrap_or(&1.0);
        if period > 0.001 {
            for v in vals.iter_mut() { *v /= period; }
        }
    }
    let mut out = Vec::with_capacity(n);
    let mut prev = -1e9f32;
    for (i, s) in g.stops.iter().enumerate() {
        let mut p = vals[i];
        if p < prev { p = prev; }
        prev = p;
        out.push(tiny_skia::GradientStop::new(p, s.color.to_tiny()));
    }
    out
}

fn draw_gradient(pixmap: &mut tiny_skia::Pixmap, rect: RectF, g: &GradientSpec, radius: f32, affine: Affine2D) {
    if rect.width <= 0.0 || rect.height <= 0.0 || g.stops.is_empty() { return; }
    let Some(path) = rounded_rect_path(rect, radius) else { return; };
    let mode = if g.repeating { tiny_skia::SpreadMode::Repeat } else { tiny_skia::SpreadMode::Pad };
    let shader = match g.kind {
        GradientKind::Linear { angle_deg } => {
            let a = angle_deg.to_radians();
            let dx = a.sin();
            let dy = -a.cos();
            let len = (rect.width * dx.abs() + rect.height * dy.abs()).max(1.0);
            let cx = rect.x + rect.width / 2.0;
            let cy = rect.y + rect.height / 2.0;
            let start = tiny_skia::Point::from_xy(cx - dx * len / 2.0, cy - dy * len / 2.0);
            let end = tiny_skia::Point::from_xy(cx + dx * len / 2.0, cy + dy * len / 2.0);
            let stops = resolve_gradient_stops(g, len);
            tiny_skia::LinearGradient::new(start, end, stops, mode, tiny_skia::Transform::identity())
        }
        GradientKind::Radial { cx, cy } => {
            let px = rect.x + cx.clamp(0.0, 1.0) * rect.width;
            let py = rect.y + cy.clamp(0.0, 1.0) * rect.height;
            let corners = [
                (rect.x, rect.y),
                (rect.x + rect.width, rect.y),
                (rect.x, rect.y + rect.height),
                (rect.x + rect.width, rect.y + rect.height),
            ];
            let r = corners.iter().map(|(x, y)| ((px - x).powi(2) + (py - y).powi(2)).sqrt()).fold(0.0f32, f32::max).max(1.0);
            let center = tiny_skia::Point::from_xy(px, py);
            let stops = resolve_gradient_stops(g, r);
            tiny_skia::RadialGradient::new(center, 0.0, center, r, stops, mode, tiny_skia::Transform::identity())
        }
    };
    let Some(shader) = shader else { return; };
    let paint = tiny_skia::Paint { shader, anti_alias: true, ..Default::default() };
    pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, affine.to_tiny(), None);
}

fn draw_stroke(pixmap: &mut tiny_skia::Pixmap, rect: RectF, color: Color, width: f32, radius: f32, affine: Affine2D) {
    if rect.width <= 0.0 || rect.height <= 0.0 || width <= 0.0 || color.a == 0 { return; }
    let Some(path) = rounded_rect_path(rect, radius) else { return; };
    let paint = tiny_skia::Paint { shader: tiny_skia::Shader::SolidColor(color.to_tiny()), anti_alias: true, ..Default::default() };
    let stroke = tiny_skia::Stroke { width, ..Default::default() };
    pixmap.stroke_path(&path, &paint, &stroke, affine.to_tiny(), None);
}

fn draw_text_op(pixmap: &mut tiny_skia::Pixmap, fonts: &mut Fonts, op: &TextOp, affine: Affine2D) {
    if op.text.is_empty() { return; }
    if affine == Affine2D::IDENTITY {
        draw_text_op_local(pixmap, fonts, op);
        return;
    }
    if affine.b.abs() < 1e-5 && affine.c.abs() < 1e-5 && affine.a > 0.0 && affine.d > 0.0 {
        let (nx, ny) = affine.map_point(op.x, op.y);
        let sx = affine.a;
        let sy = affine.d;
        let mut t = op.clone();
        t.x = nx;
        t.y = ny;
        t.font_size *= sx;
        t.line_height *= sy;
        t.letter_spacing *= sx;
        t.width *= sx;
        draw_text_op_local(pixmap, fonts, &t);
        return;
    }
    // Rotated/skewed text: rasterize into a local layer, then apply the affine.
    let fs = op.font_size.max(1.0);
    let margin = (fs * 0.5).ceil().max(2.0);
    let lw = (op.width.max(1.0) + 2.0 * margin).ceil();
    let lh = (op.line_height.max(fs) + 2.0 * margin).ceil();
    if lw <= 0.0 || lh <= 0.0 || lw > gfx::MAX_TEMP_SIDE as f32 || lh > gfx::MAX_TEMP_SIDE as f32 { return; }
    let (tw, th) = (lw as u32, lh as u32);
    if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS { return; }
    let Ok(mut tmp) = gfx::new_pixmap(tw, th) else { return; };
    let mut local = op.clone();
    local.x = margin;
    local.y = margin;
    draw_text_op_local(&mut tmp, fonts, &local);
    let m = affine.then(Affine2D::translate(op.x - margin, op.y - margin));
    gfx::draw_pixmap_affine(pixmap, &tmp, m);
}

fn draw_text_op_local(pixmap: &mut tiny_skia::Pixmap, fonts: &mut Fonts, op: &TextOp) {
    if op.text.is_empty() { return; }
    let style = Style {
        font_size: op.font_size, line_height: op.line_height, font_weight: op.weight, italic: op.italic,
        font_family: op.family.clone(), color: op.color, underline: op.underline, ..Style::default()
    };
    let shaped = shape_text(fonts, &op.text, &style);
    let baseline_y = op.y + (op.line_height - shaped.line_height).max(0.0) / 2.0 + shaped.baseline;
    let color = tiny_skia::Color::from_rgba8(op.color.r, op.color.g, op.color.b, ((op.color.a as f32) * style.opacity).round().clamp(0.0, 255.0) as u8);
    let pw = pixmap.width() as usize;
    let ph = pixmap.height() as i32;
    let pixels = pixmap.pixels_mut();
    let mut char_idx = 0usize;
    let mut last_x = op.x;
    for g in &shaped.glyphs {
        let gx_off = op.x + g.x + op.letter_spacing * char_idx as f32;
        let px = (op.x + op.letter_spacing * char_idx as f32).round() as i32 + g.origin_x;
        let py = baseline_y.round() as i32 + g.origin_y;
        let cache_key = g.cache_key;
        fonts.swash.with_pixels(&mut fonts.cosmic, cache_key, cosmic_text::Color::rgba(op.color.r, op.color.g, op.color.b, op.color.a), |dx, dy, col| {
            let x = px + dx;
            let y = py + dy;
            if y < 0 || y >= ph { return; }
            let idx = (y as usize) * pw + x.max(0) as usize;
            if x >= 0 && (x as usize) < pw {
                let c = tiny_skia::Color::from_rgba8(col.r(), col.g(), col.b(), col.a());
                gfx::blend_pixel(pixels, pw, x, y, c);
            }
            let _ = idx;
        });
        last_x = gx_off + g.w;
        char_idx += 1;
    }
    if op.underline {
        let rect = RectF::new(op.x, baseline_y + op.font_size * 0.12, (last_x - op.x).max(1.0), (op.font_size * 0.06).max(1.0));
        draw_fill(pixmap, rect, op.color, 0.0, Affine2D::IDENTITY);
    }
    let _ = color;
}

fn draw_image(pixmap: &mut tiny_skia::Pixmap, rect: RectF, bytes: &[u8], affine: Affine2D) -> Result<()> {
    if rect.width <= 0.0 || rect.height <= 0.0 { return Ok(()); }
    let img = image::load_from_memory(bytes).map_err(|_| DocError::InvalidFormat("image decode failed"))?;
    let tw = rect.width.round().max(1.0) as u32;
    let th = rect.height.round().max(1.0) as u32;
    if tw as u64 * th as u64 > gfx::MAX_IMAGE_PIXELS { return Err(DocError::Limit("image exceeds 64 megapixels")); }
    let resized = img.resize_exact(tw, th, image::imageops::FilterType::Triangle).to_rgba8();
    let mut buf = Vec::with_capacity((tw * th * 4) as usize);
    for p in resized.pixels() {
        let a = p[3] as u16;
        buf.push(((p[0] as u16 * a + 127) / 255) as u8);
        buf.push(((p[1] as u16 * a + 127) / 255) as u8);
        buf.push(((p[2] as u16 * a + 127) / 255) as u8);
        buf.push(p[3]);
    }
    let Some(src) = tiny_skia::Pixmap::from_vec(buf, tiny_skia::IntSize::from_wh(tw, th).unwrap_or(tiny_skia::IntSize::from_wh(1, 1).unwrap())) else { return Ok(()); };
    let m = affine.then(Affine2D::translate(rect.x, rect.y));
    gfx::draw_pixmap_affine(pixmap, &src, m);
    Ok(())
}
