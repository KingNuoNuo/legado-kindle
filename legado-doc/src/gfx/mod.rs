//! Rasterization helpers: tiny-skia target, affine transforms, GrayImage output.
//! Works for fixed-layout EPUB (HTML/SVG/image); PDF backend can reuse the same
//! GrayImage contract.

use crate::api::{DocError, GrayImage, Result};
use tiny_skia::{Color, Pixmap, Transform};

pub const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;
pub const MAX_TEMP_SIDE: u32 = 4096;

/// 2D affine matrix: x' = a*x + c*y + e, y' = b*x + d*y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine2D {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine2D {
    pub const IDENTITY: Self = Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub const fn translate(tx: f32, ty: f32) -> Self {
        Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: tx, f: ty }
    }

    pub const fn scale(sx: f32, sy: f32) -> Self {
        Self { a: sx, b: 0.0, c: 0.0, d: sy, e: 0.0, f: 0.0 }
    }

    pub fn rotate(deg: f32) -> Self {
        let r = deg.to_radians();
        let (s, c) = (r.sin(), r.cos());
        Self { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }

    /// self * other
    pub fn then(self, other: Affine2D) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    pub fn is_axis_aligned(&self) -> bool {
        self.b.abs() < 1e-5 && self.c.abs() < 1e-5
    }

    pub fn uniform_scale(&self) -> f32 {
        if self.is_axis_aligned() && (self.a - self.d).abs() < 1e-4 {
            self.a.abs()
        } else {
            0.0
        }
    }

    pub fn map_point(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    pub fn map_rect(&self, r: crate::api::RectF) -> crate::api::RectF {
        if self.is_axis_aligned() {
            let (x0, y0) = self.map_point(r.x, r.y);
            crate::api::RectF::new(x0, y0, r.width * self.a.abs(), r.height * self.d.abs())
        } else {
            let pts = [
                self.map_point(r.x, r.y),
                self.map_point(r.x + r.width, r.y),
                self.map_point(r.x, r.y + r.height),
                self.map_point(r.x + r.width, r.y + r.height),
            ];
            let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
            let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
            let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
            let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
            crate::api::RectF::new(min_x, min_y, max_x - min_x, max_y - min_y)
        }
    }

    pub fn max_scale(&self) -> f32 {
        let sx = (self.a * self.a + self.b * self.b).sqrt();
        let sy = (self.c * self.c + self.d * self.d).sqrt();
        sx.max(sy).max(0.0001)
    }

    pub fn to_tiny(self) -> Transform {
        Transform::from_row(self.a, self.b, self.c, self.d, self.e, self.f)
    }
}

pub fn new_pixmap(width: u32, height: u32) -> Result<Pixmap> {
    if width == 0 || height == 0 {
        return Err(DocError::Limit("zero page dimension"));
    }
    if width as u64 * height as u64 > MAX_IMAGE_PIXELS {
        return Err(DocError::Limit("page bitmap exceeds 64 megapixels"));
    }
    Pixmap::new(width, height).ok_or(DocError::Limit("cannot allocate page bitmap"))
}


pub fn fit_rect(sw: f32, sh: f32, rect: crate::api::RectF, fit: crate::api::Fit) -> crate::api::RectF {
    let sw = sw.max(0.1);
    let sh = sh.max(0.1);
    let (sx, sy) = match fit {
        crate::api::Fit::Stretch => (rect.width / sw, rect.height / sh),
        crate::api::Fit::Cover => {
            let s = (rect.width / sw).max(rect.height / sh);
            (s, s)
        }
        crate::api::Fit::Contain => {
            let s = (rect.width / sw).min(rect.height / sh);
            (s, s)
        }
    };
    let w = sw * sx;
    let h = sh * sy;
    crate::api::RectF::new(rect.x + (rect.width - w) / 2.0, rect.y + (rect.height - h) / 2.0, w, h)
}

pub fn draw_pixmap_affine(pixmap: &mut Pixmap, src: &Pixmap, affine: Affine2D) {
    pixmap.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &tiny_skia::PixmapPaint {
            quality: tiny_skia::FilterQuality::Bicubic,
            ..tiny_skia::PixmapPaint::default()
        },
        affine.to_tiny(),
        None,
    );
}

pub fn fill_all(pixmap: &mut Pixmap, color: Color) {
    pixmap.fill(color);
}

pub fn fill_rect(pixmap: &mut Pixmap, affine: Affine2D, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if w <= 0.0 || h <= 0.0 || color.alpha() == 0.0 {
        return;
    }
    let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) else { return };
    let paint = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(color),
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    pixmap.fill_rect(rect, &paint, affine.to_tiny(), None);
}

pub fn stroke_rect(pixmap: &mut Pixmap, affine: Affine2D, x: f32, y: f32, w: f32, h: f32, width: f32, color: Color) {
    if w <= 0.0 || h <= 0.0 || width <= 0.0 || color.alpha() == 0.0 {
        return;
    }
    let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) else { return };
    let path = tiny_skia::PathBuilder::from_rect(rect);
    let paint = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(color),
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    let stroke = tiny_skia::Stroke { width, ..tiny_skia::Stroke::default() };
    pixmap.stroke_path(&path, &paint, &stroke, affine.to_tiny(), None);
}

/// Composite premultiplied RGBA onto white and convert to 8-bit grayscale.
pub fn pixmap_to_gray(pixmap: &Pixmap) -> GrayImage {
    let w = pixmap.width();
    let h = pixmap.height();
    let mut data = Vec::with_capacity((w as usize) * (h as usize));
    for p in pixmap.pixels() {
        let a = p.alpha() as u32;
        let inv = 255 - a;
        let r = (p.red() as u32 + inv).min(255);
        let g = (p.green() as u32 + inv).min(255);
        let b = (p.blue() as u32 + inv).min(255);
        let luma = (299 * r + 587 * g + 114 * b + 500) / 1000;
        data.push(luma as u8);
    }
    GrayImage { width: w, height: h, data }
}

/// Blend a straight-alpha color pixel onto a tiny-skia premultiplied RGBA buffer.
#[inline]
pub fn blend_pixel(pixels: &mut [tiny_skia::PremultipliedColorU8], width: usize, x: i32, y: i32, color: Color) {
    if x < 0 || y < 0 {
        return;
    }
    let idx = (y as usize) * width + (x as usize);
    if idx >= pixels.len() {
        return;
    }
    let (sr, sg, sb, sa) = (
        (color.red() * 255.0).round() as u8,
        (color.green() * 255.0).round() as u8,
        (color.blue() * 255.0).round() as u8,
        (color.alpha() * 255.0).round() as u8,
    );
    if sa == 0 {
        return;
    }
    let dst = pixels[idx];
    let da = dst.alpha() as u32;
    let inv = 255u32.saturating_sub(sa as u32);
    let a_out = (sa as u32 + da * inv / 255).min(255) as u8;
    let r = ((sr as u32 * sa as u32) / 255 + (dst.red() as u32 * inv) / 255).min(a_out as u32) as u8;
    let g = ((sg as u32 * sa as u32) / 255 + (dst.green() as u32 * inv) / 255).min(a_out as u32) as u8;
    let b = ((sb as u32 * sa as u32) / 255 + (dst.blue() as u32 * inv) / 255).min(a_out as u32) as u8;
    if let Some(new) = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, a_out) {
        pixels[idx] = new;
    }
}
