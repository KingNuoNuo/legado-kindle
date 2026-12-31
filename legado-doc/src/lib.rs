//! legado-doc: pure-Rust document engine for PDF, fixed-layout EPUB and
//! reflowable EPUB on e-ink readers.
//!
//! Public entry point is `Document`; every backend reports failures through
//! `DocError` with ASCII messages. All raster output is 8-bit grayscale.

#![forbid(unsafe_code)]

pub mod api;
#[cfg(feature = "epub")]
pub mod css;
#[cfg(feature = "epub")]
pub mod epub;
#[cfg(feature = "epub")]
pub mod gfx;
#[cfg(feature = "epub")]
pub mod html;
#[cfg(feature = "epub")]
pub mod layout;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "epub")]
pub mod svg;

pub use api::{
    DocError, DocKind, DocLayout, Document, Fit, GrayImage, Link, LinkTarget, Metadata,
    OpenOptions, Outline, PageImage, PageInfo, PdfImageBlock, RectF, ReflowOptions, RenderRequest, TextRun,
    MAX_DOC_BYTES, MAX_PAGE_PIXELS, MAX_RENDER_SIDE,
};
