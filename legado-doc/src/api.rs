//! Public document API: unified entry for PDF, fixed-layout EPUB and reflowable EPUB.
//! Every backend reports failures through `DocError` with ASCII messages only.
use std::fmt;
use std::path::{Path, PathBuf};
#[cfg(any(feature = "epub", feature = "pdf"))]
use std::sync::Arc;

pub const MAX_DOC_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_RENDER_SIDE: u32 = 2400;
pub const MAX_PAGE_PIXELS: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocError {
    InvalidFormat(&'static str),
    PasswordRequired,
    InvalidPassword,
    Limit(&'static str),
    Unsupported(&'static str),
    Encrypted,
    PageOutOfRange(usize),
    Io(&'static str),
}
impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocError::InvalidFormat(msg) => write!(f, "invalid document format: {msg}"),
            DocError::PasswordRequired => f.write_str("password required"),
            DocError::InvalidPassword => f.write_str("invalid password"),
            DocError::Limit(msg) => write!(f, "resource limit exceeded: {msg}"),
            DocError::Unsupported(msg) => write!(f, "unsupported: {msg}"),
            DocError::Encrypted => f.write_str("document is encrypted"),
            DocError::PageOutOfRange(n) => write!(f, "page out of range: {n}"),
            DocError::Io(msg) => write!(f, "io error: {msg}"),
        }
    }
}
impl std::error::Error for DocError {}
pub type Result<T> = std::result::Result<T, DocError>;

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    /// Password for encrypted PDF files.
    pub password: Option<String>,
    /// Directory scanned for device/embedded fallback fonts.
    pub font_dir: Option<PathBuf>,
    /// Explicit font file override (PDF fallback font).
    pub font_file: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    pub language: String,
    pub identifier: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind { Pdf, Epub, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocLayout { Fixed, Reflowable, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit { Contain, Cover, Stretch }

/// Reflowable EPUB layout options supplied by the reader viewport/settings.
#[derive(Clone, Debug, PartialEq)]
pub struct ReflowOptions {
    pub width: u32,
    pub height: u32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    /// Base body font size in output pixels.
    pub font_size: f32,
    /// Base line height multiplier.
    pub line_height: f32,
    pub font_family: String,
    /// Optional user font file (ttf/otf) loaded before embedded/device fallbacks.
    pub font_file: Option<String>,
    pub letter_spacing: f32,
    pub paragraph_spacing: f32,
    pub indent_chars: u8,
    pub justify: bool,
}
impl Default for ReflowOptions {
    fn default() -> Self {
        Self {
            width: 600, height: 800,
            margin_top: 24.0, margin_bottom: 24.0, margin_left: 24.0, margin_right: 24.0,
            font_size: 18.0, line_height: 1.7, font_family: "serif".to_string(),
            font_file: None, letter_spacing: 0.0, paragraph_spacing: 0.0,
            indent_chars: 2, justify: true,
        }
    }
}
impl ReflowOptions {
    pub fn clamped(&self) -> Result<(u32, u32)> {
        let w = self.width.min(MAX_RENDER_SIDE).max(16);
        let h = self.height.min(MAX_RENDER_SIDE).max(16);
        if w as u64 * h as u64 > MAX_PAGE_PIXELS {
            return Err(DocError::Limit("page pixel budget"));
        }
        Ok((w, h))
    }
    pub fn key(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut mix = |v: u64| { h ^= v; h = h.wrapping_mul(0x100000001b3); };
        mix(self.width as u64); mix(self.height as u64);
        for f in [self.margin_top, self.margin_bottom, self.margin_left, self.margin_right,
                  self.font_size, self.line_height, self.letter_spacing, self.paragraph_spacing] {
            mix(f.to_bits() as u64);
        }
        mix(self.indent_chars as u64); mix(self.justify as u64);
        for b in self.font_family.as_bytes() { mix(*b as u64); }
        if let Some(f) = &self.font_file { for b in f.as_bytes() { mix(*b as u64); } }
        h
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    pub index: usize,
    pub width_pt: f32,
    pub height_pt: f32,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrayImage { pub width: u32, pub height: u32, pub data: Vec<u8> }
impl GrayImage {
    pub fn white(width: u32, height: u32) -> Self {
        let n = (width as usize).saturating_mul(height as usize);
        Self { width, height, data: vec![255u8; n] }
    }
    pub fn pixel_count(&self) -> usize { self.data.len() }
    /// Crop to a pixel rectangle; out-of-range coordinates are clamped.
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Self {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return Self::white(1, 1);
        }
        let cw = w.min(self.width - x);
        let ch = h.min(self.height - y);
        let mut data = Vec::with_capacity(cw as usize * ch as usize);
        for row in 0..ch {
            let start = ((y + row) as usize) * (self.width as usize) + x as usize;
            let end = start + cw as usize;
            if end <= self.data.len() {
                data.extend_from_slice(&self.data[start..end]);
            } else {
                data.extend(std::iter::repeat(255u8).take(cw as usize));
            }
        }
        Self { width: cw, height: ch, data }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }
impl RectF {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self { Self { x, y, width, height } }
    pub fn is_empty(&self) -> bool { self.width <= 0.0 || self.height <= 0.0 }
    pub fn right(&self) -> f32 { self.x + self.width }
    pub fn bottom(&self) -> f32 { self.y + self.height }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub rect: RectF,
    pub font_size: f32,
    pub link: Option<String>,
    /// Character offset range in the chapter normalized text (reading order).
    pub char_start: usize,
    pub char_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Uri(String),
    /// Page index within the current chapter for reflow, or spine index for fixed layout.
    Page(usize),
    Anchor(String),
    /// Cross-chapter target (chapter spine index, optional anchor id).
    Chapter(usize, Option<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link { pub rect: RectF, pub target: LinkTarget }

/// PDF 页内图像块（重排图文混排用）：页坐标矩形 + 灰度像素（行优先，0=黑 255=白）。
#[derive(Clone)]
pub struct PdfImageBlock {
    pub rect: RectF,
    pub width: u32,
    pub height: u32,
    pub gray: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline { pub title: String, pub page: Option<usize>, pub children: Vec<Outline> }

#[derive(Clone, Debug, PartialEq)]
pub struct RenderRequest {
    pub page: usize,
    pub width: u32,
    pub height: u32,
    pub fit: Fit,
    pub include_text: bool,
    pub include_links: bool,
    /// Optional normalized crop rectangle (0..1 of the page frame); used by PDF page specs.
    pub crop: Option<RectF>,
}
impl RenderRequest {
    pub fn for_page(page: usize, width: u32, height: u32) -> Self {
        Self {
            page, width, height, fit: Fit::Contain, include_text: true, include_links: true, crop: None,
        }
    }
    pub fn clamped(&self) -> Result<(u32, u32)> {
        let w = self.width.min(MAX_RENDER_SIDE);
        let h = self.height.min(MAX_RENDER_SIDE);
        if w == 0 || h == 0 { return Err(DocError::Limit("zero render dimension")); }
        if w as u64 * h as u64 > MAX_PAGE_PIXELS { return Err(DocError::Limit("page pixel budget")); }
        Ok((w, h))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageImage {
    pub page: usize,
    pub image: GrayImage,
    pub text_runs: Vec<TextRun>,
    pub links: Vec<Link>,
}

#[derive(Clone)]
pub struct Document {
    byte_len: usize,
    kind: DocKind,
    layout: DocLayout,
    #[cfg(feature = "epub")]
    epub: Option<Arc<crate::epub::EpubDocument>>,
    #[cfg(feature = "pdf")]
    pdf: Option<Arc<crate::pdf::PdfDocument>>,
    meta: Metadata,
}
impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document").field("kind", &self.kind).field("layout", &self.layout)
            .field("page_count", &self.page_count()).finish()
    }
}
impl Document {
    #[cfg(any(feature = "epub", feature = "pdf"))]
    fn empty(byte_len: usize, kind: DocKind, layout: DocLayout, meta: Metadata) -> Self {
        Self {
            byte_len, kind, layout,
            #[cfg(feature = "epub")]
            epub: None,
            #[cfg(feature = "pdf")]
            pdf: None,
            meta,
        }
    }

    pub fn open_bytes(data: Vec<u8>, options: &OpenOptions) -> Result<Self> {
        if data.len() > MAX_DOC_BYTES { return Err(DocError::Limit("document size")); }
        if data.is_empty() { return Err(DocError::InvalidFormat("empty input")); }
        let byte_len = data.len();
        #[cfg(feature = "pdf")]
        if data.starts_with(b"%PDF-") {
            let doc = crate::pdf::PdfDocument::open(data, options)?;
            let meta = doc.metadata().clone();
            let mut out = Self::empty(byte_len, DocKind::Pdf, DocLayout::Fixed, meta);
            out.pdf = Some(Arc::new(doc));
            return Ok(out);
        }
        #[cfg(feature = "epub")]
        if data.starts_with(b"PK\x03\x04") {
            let doc = crate::epub::EpubDocument::open(data, options)?;
            let layout = doc.layout();
            let meta = Metadata {
                title: doc.meta.title.clone(), authors: doc.meta.authors.clone(),
                language: doc.meta.language.clone(), identifier: doc.meta.identifier.clone(),
            };
            let mut out = Self::empty(byte_len, DocKind::Epub, layout, meta);
            out.epub = Some(Arc::new(doc));
            return Ok(out);
        }
        let _ = (byte_len, options);
        Err(DocError::InvalidFormat("unrecognized container"))
    }

    pub fn open_path(path: impl AsRef<Path>, options: &OpenOptions) -> Result<Self> {
        let bytes = std::fs::read(path.as_ref()).map_err(|_| DocError::Io("read file failed"))?;
        Self::open_bytes(bytes, options)
    }

    pub fn byte_len(&self) -> usize { self.byte_len }
    pub fn kind(&self) -> DocKind { self.kind }
    pub fn layout(&self) -> DocLayout { self.layout }

    pub fn is_fixed_layout(&self) -> bool {
        match self.kind {
            DocKind::Pdf => true,
            DocKind::Epub => {
                #[cfg(feature = "epub")]
                { self.epub.as_ref().map(|e| e.fixed_layout).unwrap_or(false) }
                #[cfg(not(feature = "epub"))]
                { false }
            }
            DocKind::Unknown => false,
        }
    }

    #[cfg(feature = "epub")]
    pub fn is_reflowable(&self) -> bool {
        self.epub.as_ref().map(|e| !e.fixed_layout).unwrap_or(false)
    }
    #[cfg(not(feature = "epub"))]
    pub fn is_reflowable(&self) -> bool { false }

    pub fn metadata(&self) -> &Metadata { &self.meta }
    pub fn title(&self) -> &str { &self.meta.title }
    pub fn authors(&self) -> &[String] { &self.meta.authors }

    pub fn page_count(&self) -> usize {
        #[cfg(feature = "pdf")]
        if let Some(pdf) = &self.pdf { return pdf.page_count(); }
        #[cfg(feature = "epub")]
        if let Some(ep) = &self.epub { return ep.page_count(); }
        0
    }

    pub fn page_info(&self, index: usize) -> Result<PageInfo> {
        #[cfg(feature = "pdf")]
        if let Some(pdf) = &self.pdf { return pdf.page_info(index); }
        #[cfg(feature = "epub")]
        if let Some(ep) = &self.epub { return ep.page_info(index); }
        let _ = index;
        Err(DocError::Unsupported("no page backend"))
    }

    pub fn outline(&self) -> Vec<Outline> {
        #[cfg(feature = "pdf")]
        if let Some(pdf) = &self.pdf { return pdf.outline().to_vec(); }
        #[cfg(feature = "epub")]
        if let Some(ep) = &self.epub { return ep.outline.clone(); }
        Vec::new()
    }

    #[cfg(feature = "epub")]
    pub fn epub(&self) -> Option<&Arc<crate::epub::EpubDocument>> { self.epub.as_ref() }
    #[cfg(feature = "pdf")]
    pub fn pdf(&self) -> Option<&Arc<crate::pdf::PdfDocument>> { self.pdf.as_ref() }

    pub fn render_page(&self, request: &RenderRequest) -> Result<PageImage> {
        let _ = request.clamped()?;
        #[cfg(feature = "pdf")]
        if let Some(pdf) = &self.pdf { return pdf.render_page(request); }
        #[cfg(feature = "epub")]
        if let Some(ep) = &self.epub {
            if ep.fixed_layout { return ep.render_page(request); }
            return Err(DocError::Unsupported("reflowable epub requires reflow_render_page"));
        }
        Err(DocError::Unsupported("no render backend"))
    }
}

#[cfg(feature = "epub")]
impl Document {
    // ---- reflowable EPUB ----
    pub fn reflow_chapter_count(&self) -> usize {
        self.epub.as_ref().map(|e| e.reflow_chapter_count()).unwrap_or(0)
    }
    pub fn reflow_chapter_path(&self, chapter: usize) -> Option<String> {
        self.epub.as_ref().and_then(|e| e.reflow_chapter_path(chapter).map(|s| s.to_string()))
    }
    pub fn reflow_chapter_spine_index(&self, chapter: usize) -> Option<usize> {
        self.epub.as_ref().and_then(|e| e.reflow_chapter_spine_index(chapter))
    }
    pub fn reflow_chapter_text(&self, chapter: usize) -> Result<String> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        crate::layout::chapter_text(ep, chapter)
    }
    pub fn reflow_page_count(&self, chapter: usize, opts: &ReflowOptions) -> Result<usize> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(c.pages.len())
    }
    pub fn reflow_render_page(&self, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<PageImage> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        crate::layout::render_reflow_page(ep, &c, page, opts)
    }
    /// Page display list (DLST + JSON) for reader-side text and vector drawing.
    pub fn reflow_page_display_list(&self, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<Vec<u8>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        crate::layout::render_reflow_display_list(ep, &c, page, opts)
    }
    pub fn reflow_page_for_offset(&self, chapter: usize, offset: usize, opts: &ReflowOptions) -> Result<usize> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(crate::layout::page_for_offset(&c, offset))
    }
    pub fn reflow_anchor_page(&self, chapter: usize, id: &str, opts: &ReflowOptions) -> Result<Option<usize>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(c.anchors.get(id).map(|(p, _)| *p))
    }
    /// All named anchors of a laid-out chapter with their page index.
    /// PDF 页面文字层（不做栅格化，PDF 重排用）。
    pub fn pdf_page_text_runs(&self, page: usize) -> Result<Vec<TextRun>> {
        #[cfg(feature = "pdf")]
        { let pdf = self.pdf.as_ref().ok_or(DocError::InvalidFormat("not a pdf"))?; pdf.extract_page_text_runs(page) }
        #[cfg(not(feature = "pdf"))]
        { let _ = page; Err(DocError::InvalidFormat("pdf disabled")) }
    }
    /// PDF 页面重排内容：文字块 + 内嵌图像块（页坐标，均不做整页栅格化）。
    pub fn pdf_page_reflow(&self, page: usize) -> Result<(Vec<TextRun>, Vec<PdfImageBlock>)> {
        #[cfg(feature = "pdf")]
        { let pdf = self.pdf.as_ref().ok_or(DocError::InvalidFormat("not a pdf"))?; pdf.extract_page_reflow(page) }
        #[cfg(not(feature = "pdf"))]
        { let _ = page; Err(DocError::InvalidFormat("pdf disabled")) }
    }
    /// PDF 页面链接注释（页坐标矩形 + 目标页/URI）。
    pub fn pdf_page_links(&self, page: usize) -> Result<Vec<Link>> {
        #[cfg(feature = "pdf")]
        { let pdf = self.pdf.as_ref().ok_or(DocError::InvalidFormat("not a pdf"))?; pdf.extract_page_links(page) }
        #[cfg(not(feature = "pdf"))]
        { let _ = page; Err(DocError::InvalidFormat("pdf disabled")) }
    }
    pub fn reflow_chapter_anchors(&self, chapter: usize, opts: &ReflowOptions) -> Result<Vec<(String, usize)>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(c.anchors.iter().map(|(k, (p, _))| (k.clone(), *p)).collect())
    }
    pub fn reflow_page_start_char(&self, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<usize> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(c.pages.get(page).map(|p| p.start_char).unwrap_or(0))
    }

    /// Text runs of a page without rasterizing (selection / notes / search).
    pub fn reflow_page_text_runs(&self, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<Vec<TextRun>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        crate::layout::page_text_runs(ep, chapter, page, opts)
    }

    /// Resolved links of a page without rasterizing.
    pub fn reflow_page_links(&self, chapter: usize, page: usize, opts: &ReflowOptions) -> Result<Vec<Link>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        crate::layout::page_links(ep, chapter, page, opts)
    }

    /// Hit-test a page point (x,y in output pixels) to a chapter source-text char offset.
    pub fn reflow_hit_test(&self, chapter: usize, page: usize, x: f32, y: f32, opts: &ReflowOptions) -> Result<Option<usize>> {
        let ep = self.epub.as_ref().ok_or(DocError::InvalidFormat("not an epub"))?;
        let c = crate::layout::layout_chapter_cached(ep, chapter, opts)?;
        Ok(crate::layout::hit_test(&c, page, x, y))
    }
}
