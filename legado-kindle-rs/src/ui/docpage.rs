//! 图文混排页绘制：解析 legado-doc display list（DLST + JSON），用阅读器字体与 Canvas 直接绘制
//! 文本、矢量矩形/描边/渐变与内嵌位图/SVG 预栅格图，不再走整页位图缓存。
use super::*;
use base64::Engine as _;
use serde::Deserialize;

#[derive(Deserialize)]
struct DisplayList {
    w: f32,
    h: f32,
    #[serde(default)]
    ops: Vec<DlOp>,
}

#[derive(Deserialize)]
#[serde(tag = "t")]
enum DlOp {
    #[serde(rename = "r")]
    Rect(DlBox),
    #[serde(rename = "s")]
    Stroke(DlStroke),
    #[serde(rename = "g")]
    Grad(DlGrad),
    #[serde(rename = "t")]
    Text(DlText),
    #[serde(rename = "i")]
    Image(DlImage),
}

#[derive(Deserialize)]
struct DlBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    #[serde(default, rename = "r")]
    radius: f32,
    c: Vec<u8>,
    #[serde(default, rename = "cl")]
    clip: Option<[f32; 4]>,
}

#[derive(Deserialize)]
struct DlStroke {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    #[serde(default, rename = "r")]
    radius: f32,
    lw: f32,
    c: Vec<u8>,
    #[serde(default, rename = "cl")]
    clip: Option<[f32; 4]>,
}

#[derive(Deserialize)]
struct DlGrad {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    #[serde(default, rename = "r")]
    radius: f32,
    k: String,
    #[serde(default)]
    x0: f32,
    #[serde(default)]
    y0: f32,
    #[serde(default)]
    x1: f32,
    #[serde(default)]
    y1: f32,
    #[serde(default)]
    cx: f32,
    #[serde(default)]
    cy: f32,
    #[serde(default)]
    rr: f32,
    #[serde(default)]
    rep: u8,
    #[serde(default)]
    st: Vec<(f32, Vec<u8>)>,
    #[serde(default, rename = "cl")]
    clip: Option<[f32; 4]>,
}

#[derive(Deserialize)]
struct DlText {
    x: f32,
    y: f32,
    bl: f32,
    w: f32,
    fs: f32,
    lh: f32,
    #[serde(default)]
    ls: f32,
    #[serde(default)]
    wt: u32,
    #[serde(default)]
    ul: u8,
    c: Vec<u8>,
    s: String,
    #[serde(default, rename = "cl")]
    clip: Option<[f32; 4]>,
    /// 章节归一化文本中的起始字符偏移与长度（文本层：选区/搜索/笔记）
    #[serde(default)]
    cs: usize,
    #[serde(default, rename = "cn")]
    cl: usize,
}

/// 图文混排页文本层中的一段绘制文本：字符格坐标用于选区命中与手柄定位。
#[derive(Clone)]
pub(crate) struct DocRun {
    pub text: String,
    pub chars: Vec<char>,
    pub cs: usize,
    /// 每字符 (左坐标, 宽度)，逻辑屏幕像素
    pub cells: Vec<(i32, i32)>,
    pub top: i32,
    pub bottom: i32,
    pub size: u32,
}

/// 当前图文混排页的文本层（渲染时由 DLST 文本指令生成）。
#[derive(Clone, Default)]
pub(crate) struct DocTextLayer {
    pub book_id: String,
    pub chapter: usize,
    pub page: usize,
    pub runs: Vec<DocRun>,
    pub min_char: usize,
    pub max_char: usize,
}

#[derive(Deserialize)]
struct DlImage {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    iw: u32,
    ih: u32,
    d: String,
    #[serde(default)]
    al: Option<String>,
    #[serde(default, rename = "cl")]
    clip: Option<[f32; 4]>,
}

struct PageXf {
    ox: f32,
    oy: f32,
    s: f32,
    page_w: f32,
    page_h: f32,
    pscale: f32,
    pox: f32,
    poy: f32,
}

impl PageXf {
    fn new(canvas: &Canvas, dl_w: f32, dl_h: f32) -> Self {
        let sw = canvas.width as f32;
        let sh = canvas.height as f32;
        let w = dl_w.max(1.0);
        let h = dl_h.max(1.0);
        let s = (sw / w).min(sh / h);
        let ox = (sw - w * s) * 0.5;
        let oy = (sh - h * s) * 0.5;
        let pscale = s * canvas.scale;
        Self {
            ox,
            oy,
            s,
            page_w: w,
            page_h: h,
            pscale,
            pox: canvas.ox + ox * canvas.scale,
            poy: canvas.oy + oy * canvas.scale,
        }
    }
    #[inline]
    fn phys_x(&self, x: f32) -> f32 { self.pox + x * self.pscale }
    #[inline]
    fn phys_y(&self, y: f32) -> f32 { self.poy + y * self.pscale }
    #[inline]
    fn page_x(&self, px: f32) -> f32 { (px - self.pox) / self.pscale }
    #[inline]
    fn page_y(&self, py: f32) -> f32 { (py - self.poy) / self.pscale }
    #[inline]
    fn logical_x(&self, x: f32) -> f32 { self.ox + x * self.s }
    #[inline]
    fn logical_y(&self, y: f32) -> f32 { self.oy + y * self.s }
}

fn color_luma(c: &[u8]) -> u8 {
    if c.len() < 3 { return 0; }
    ((299u32 * c[0] as u32 + 587u32 * c[1] as u32 + 114u32 * c[2] as u32 + 500) / 1000) as u8
}

fn color_alpha(c: &[u8]) -> f32 {
    if c.len() >= 4 { c[3] as f32 / 255.0 } else { 1.0 }
}

#[inline]
fn round_box_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let hx = (w * 0.5 - r).max(0.0);
    let hy = (h * 0.5 - r).max(0.0);
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn clip_rect(xf: &PageXf, op_clip: Option<[f32; 4]>) -> [f32; 4] {
    let mut c = [0.0, 0.0, xf.page_w, xf.page_h];
    if let Some(cl) = op_clip {
        let x0 = c[0].max(cl[0]);
        let y0 = c[1].max(cl[1]);
        let x1 = (c[0] + c[2]).min(cl[0] + cl[2]);
        let y1 = (c[1] + c[3]).min(cl[1] + cl[3]);
        c = if x1 > x0 && y1 > y0 { [x0, y0, x1 - x0, y1 - y0] } else { [0.0, 0.0, 0.0, 0.0] };
    }
    c
}

fn phys_bbox(xf: &PageXf, canvas: &Canvas, rect: [f32; 4], clip: [f32; 4]) -> Option<(i32, i32, i32, i32)> {
    let x0 = rect[0].max(clip[0]);
    let y0 = rect[1].max(clip[1]);
    let x1 = (rect[0] + rect[2]).min(clip[0] + clip[2]);
    let y1 = (rect[1] + rect[3]).min(clip[1] + clip[3]);
    if x1 <= x0 || y1 <= y0 { return None; }
    let px0 = (xf.phys_x(x0).floor() as i32).max(0);
    let py0 = (xf.phys_y(y0).floor() as i32).max(0);
    let px1 = (xf.phys_x(x1).ceil() as i32).min(canvas.phys_w as i32);
    let py1 = (xf.phys_y(y1).ceil() as i32).min(canvas.phys_h as i32);
    if px1 <= px0 || py1 <= py0 { None } else { Some((px0, py0, px1, py1)) }
}

#[inline]
fn blend_at(canvas: &mut Canvas, px: i32, py: i32, gray: f32, a: f32) {
    if a <= 0.0 { return; }
    let i = py as usize * canvas.phys_w + px as usize;
    let old = canvas.buf[i] as f32;
    canvas.buf[i] = (old + (gray - old) * a).round().clamp(0.0, 255.0) as u8;
}

#[inline]
fn fill_row_span(canvas: &mut Canvas, py: i32, x0: i32, x1: i32, gray: u8, alpha: f32) {
    if x1 <= x0 || py < 0 || py >= canvas.phys_h as i32 { return; }
    let row = py as usize * canvas.phys_w;
    let start = row + x0.max(0) as usize;
    let end = row + (x1.min(canvas.phys_w as i32)).max(0) as usize;
    if end <= start { return; }
    if alpha >= 0.999 {
        canvas.buf[start..end].fill(gray);
    } else {
        let a = (alpha.clamp(0.0, 1.0) * 256.0).round() as i32;
        if a <= 0 { return; }
        let g = gray as i32;
        for i in start..end {
            let old = canvas.buf[i] as i32;
            canvas.buf[i] = (old + (((g - old) * a + 128) >> 8)).clamp(0, 255) as u8;
        }
    }
}

/// 圆角矩形在给定页面 y 处的 [左, 右] 页面坐标边界（按像素中心取样）。
fn rounded_row_bounds(x: f32, y: f32, w: f32, h: f32, r: f32, cy: f32) -> Option<(f32, f32)> {
    let rel = cy - y;
    if rel <= 0.0 || rel >= h { return None; }
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let qy = if rel < r { r - rel } else if rel > h - r { rel - (h - r) } else { 0.0 };
    if qy > r { return None; }
    let half = (w * 0.5 - r) + (r * r - qy * qy).max(0.0).sqrt();
    let cx = x + w * 0.5;
    Some((cx - half, cx + half))
}

/// 填充页面 x 范围 [a, b] 的一行，物理像素边界做覆盖率抗锯齿，内部整段 memset/混合。
fn fill_page_xrange(canvas: &mut Canvas, xf: &PageXf, py: i32, a: f32, b: f32, clip: [f32; 4], gray: u8, alpha: f32) {
    let a = a.max(clip[0]);
    let b = b.min(clip[0] + clip[2]);
    if b <= a { return; }
    let pa = xf.phys_x(a);
    let pb = xf.phys_x(b);
    if pb <= pa { return; }
    let x0 = pa.floor() as i32;
    let x1 = pb.ceil() as i32 - 1;
    let max_x = canvas.phys_w as i32 - 1;
    let x0 = x0.max(0);
    let x1 = x1.min(max_x);
    if x1 < x0 { return; }
    let mut lo = x0;
    let mut hi = x1;
    if pa > x0 as f32 {
        let cov = (x0 as f32 + 1.0 - pa).clamp(0.0, 1.0);
        blend_at(canvas, x0, py, gray as f32, cov * alpha);
        lo = x0 + 1;
    }
    if pb < x1 as f32 + 1.0 {
        let cov = (pb - x1 as f32).clamp(0.0, 1.0);
        blend_at(canvas, x1, py, gray as f32, cov * alpha);
        hi = x1 - 1;
    }
    if hi >= lo { fill_row_span(canvas, py, lo, hi + 1, gray, alpha); }
}

fn fill_page_rect(canvas: &mut Canvas, xf: &PageXf, rect: [f32; 4], clip: [f32; 4], gray: u8, alpha: f32) {
    let Some((px0, py0, px1, py1)) = phys_bbox(xf, canvas, rect, clip) else { return; };
    for py in py0..py1 {
        fill_row_span(canvas, py, px0, px1, gray, alpha);
    }
}

fn draw_dl_rect(canvas: &mut Canvas, xf: &PageXf, op: &DlBox) {
    if op.w <= 0.0 || op.h <= 0.0 { return; }
    let alpha = color_alpha(&op.c);
    if alpha <= 0.0 { return; }
    let gray = color_luma(&op.c);
    let clip = clip_rect(xf, op.clip);
    let r = op.radius.min(op.w * 0.5).min(op.h * 0.5).max(0.0);
    if r <= 0.01 {
        fill_page_rect(canvas, xf, [op.x, op.y, op.w, op.h], clip, gray, alpha);
        return;
    }
    let Some((_px0, py0, _px1, py1)) = phys_bbox(xf, canvas, [op.x, op.y, op.w, op.h], clip) else { return; };
    for py in py0..py1 {
        let cy = xf.page_y(py as f32 + 0.5);
        if let Some((a, b)) = rounded_row_bounds(op.x, op.y, op.w, op.h, r, cy) {
            fill_page_xrange(canvas, xf, py, a, b, clip, gray, alpha);
        }
    }
}

fn draw_dl_stroke(canvas: &mut Canvas, xf: &PageXf, op: &DlStroke) {
    if op.w <= 0.0 || op.h <= 0.0 || op.lw <= 0.0 { return; }
    let alpha = color_alpha(&op.c);
    if alpha <= 0.0 { return; }
    let gray = color_luma(&op.c);
    let clip = clip_rect(xf, op.clip);
    let r = op.radius.min(op.w * 0.5).min(op.h * 0.5).max(0.0);
    let hw = op.lw * 0.5;
    let (ox, oy, ow, oh, or) = (op.x - hw, op.y - hw, op.w + op.lw, op.h + op.lw, r + hw);
    let inner_ok = op.w > op.lw && op.h > op.lw;
    let (ix, iy, iw, ih, ir) = (op.x + hw, op.y + hw, (op.w - op.lw).max(0.0), (op.h - op.lw).max(0.0), (r - hw).max(0.0));
    let bbox = [ox, oy, ow, oh];
    let Some((_px0, py0, _px1, py1)) = phys_bbox(xf, canvas, bbox, clip) else { return; };
    for py in py0..py1 {
        let cy = xf.page_y(py as f32 + 0.5);
        let Some((oa, ob)) = rounded_row_bounds(ox, oy, ow, oh, or, cy) else { continue; };
        if inner_ok {
            if let Some((ia, ib)) = rounded_row_bounds(ix, iy, iw, ih, ir, cy) {
                let (ia, ib) = (ia.max(oa), ib.min(ob));
                if ib > ia {
                    if ia > oa { fill_page_xrange(canvas, xf, py, oa, ia, clip, gray, alpha); }
                    if ob > ib { fill_page_xrange(canvas, xf, py, ib, ob, clip, gray, alpha); }
                    continue;
                }
            }
        }
        fill_page_xrange(canvas, xf, py, oa, ob, clip, gray, alpha);
    }
}

fn sample_gradient(stops: &[(f32, Vec<u8>)], t: f32, repeat: bool) -> (f32, f32) {
    if stops.is_empty() { return (255.0, 0.0); }
    let mut t = t;
    if repeat {
        t = t - t.floor();
    } else {
        t = t.clamp(0.0, 1.0);
    }
    if t <= stops[0].0 {
        let c = &stops[0].1;
        return (color_luma(c) as f32, color_alpha(c));
    }
    let last = stops.len() - 1;
    if t >= stops[last].0 {
        let c = &stops[last].1;
        return (color_luma(c) as f32, color_alpha(c));
    }
    for i in 0..last {
        let (p0, c0) = &stops[i];
        let (p1, c1) = &stops[i + 1];
        if t >= *p0 && t <= *p1 {
            let span = (*p1 - *p0).max(1e-6);
            let f = ((t - *p0) / span).clamp(0.0, 1.0);
            let ch = |k: usize| -> f32 {
                let a = c0.get(k).copied().unwrap_or(0) as f32;
                let b = c1.get(k).copied().unwrap_or(0) as f32;
                a + (b - a) * f
            };
            let (r, g, b, a) = (ch(0), ch(1), ch(2), ch(3));
            let luma = (299.0 * r + 587.0 * g + 114.0 * b) / 1000.0;
            return (luma, a / 255.0);
        }
    }
    let c = &stops[last].1;
    (color_luma(c) as f32, color_alpha(c))
}

const GRAD_LUT_N: usize = 1024;
const GRAD_FULL: i32 = 1 << 24;
const GRAD_SHIFT: u32 = 14; // 24 - log2(1024)

fn build_grad_lut(stops: &[(f32, Vec<u8>)], n: usize) -> (Vec<u8>, Vec<u8>) {
    let mut gl = Vec::with_capacity(n);
    let mut al = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let (gray, a) = sample_gradient(stops, t, false);
        gl.push(gray.round().clamp(0.0, 255.0) as u8);
        al.push((a.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    (gl, al)
}

#[inline]
fn grad_tf(t: f32, repeat: bool) -> i32 {
    if repeat {
        let f = t - t.floor();
        let f = if f < 0.0 { 0.0 } else { f };
        ((f * GRAD_FULL as f32) as i32) & (GRAD_FULL - 1)
    } else {
        (t.clamp(0.0, 0.999999) * GRAD_FULL as f32) as i32
    }
}

fn draw_dl_gradient(canvas: &mut Canvas, xf: &PageXf, op: &DlGrad) {
    if op.w <= 0.0 || op.h <= 0.0 || op.st.is_empty() { return; }
    let clip = clip_rect(xf, op.clip);
    let r = op.radius.min(op.w * 0.5).min(op.h * 0.5).max(0.0);
    let Some((px0, py0, px1, py1)) = phys_bbox(xf, canvas, [op.x, op.y, op.w, op.h], clip) else { return; };
    let repeat = op.rep != 0;
    let radial = op.k == "r";
    let (dx, dy, len2) = if radial { (0.0, 0.0, 1.0) } else { (op.x1 - op.x0, op.y1 - op.y0, ((op.x1 - op.x0).powi(2) + (op.y1 - op.y0).powi(2)).max(1e-4)) };
    let rr = op.rr.max(1e-4);
    let (gl, al) = build_grad_lut(&op.st, GRAD_LUT_N);
    let opaque = al.iter().all(|&a| a == 255);
    let inv_ps = 1.0 / xf.pscale;
    let cx0 = xf.page_x(0.5);
    let cy0 = xf.page_y(0.5);
    let clip_x0 = clip[0];
    let clip_x1 = clip[0] + clip[2];
    let lin_inc = if radial { 0.0 } else { dx / len2 * inv_ps };
    let inc_f = (lin_inc * GRAD_FULL as f32).round() as i32;
    let rounded = r > 0.01;
    for py in py0..py1 {
        let cy = cy0 + py as f32 * inv_ps;
        let (a, b) = if rounded {
            match rounded_row_bounds(op.x, op.y, op.w, op.h, r, cy) {
                Some(v) => v,
                None => continue,
            }
        } else {
            (op.x, op.x + op.w)
        };
        let a = a.max(clip_x0);
        let b = b.min(clip_x1);
        if b <= a { continue; }
        let pa = xf.phys_x(a);
        let pb = xf.phys_x(b);
        let x0 = (pa.floor() as i32).max(px0);
        let x1 = (pb.ceil() as i32 - 1).min(px1 - 1);
        if x1 < x0 { continue; }
        let row_base = py as usize * canvas.phys_w;
        // 线性渐变 + 不透明 + 无圆角：定点步进直接写行切片
        if !radial && opaque && !rounded {
            let n = (x1 - x0 + 1) as usize;
            let out = &mut canvas.buf[row_base + x0 as usize..row_base + x0 as usize + n];
            let cx_start = cx0 + x0 as f32 * inv_ps;
            let mut tf = grad_tf(((cx_start - op.x0) * dx + (cy - op.y0) * dy) / len2, repeat);
            if repeat {
                let m = GRAD_FULL - 1;
                for v in out.iter_mut() {
                    *v = gl[((tf & m) >> GRAD_SHIFT) as usize];
                    tf += inc_f;
                }
            } else {
                for v in out.iter_mut() {
                    *v = gl[(tf >> GRAD_SHIFT).clamp(0, GRAD_LUT_N as i32 - 1) as usize];
                    tf += inc_f;
                    if tf < 0 { tf = 0; }
                    if tf > GRAD_FULL - 1 { tf = GRAD_FULL - 1; }
                }
            }
            continue;
        }
        for px in x0..=x1 {
            let cov = if rounded {
                let l = if px == x0 { (px as f32 + 1.0 - pa).clamp(0.0, 1.0) } else { 1.0 };
                let rc = if px == x1 { (pb - px as f32).clamp(0.0, 1.0) } else { 1.0 };
                l.min(rc)
            } else { 1.0 };
            if cov <= 0.0 { continue; }
            let cx = cx0 + px as f32 * inv_ps;
            let t = if radial {
                let ddx = cx - op.cx;
                let ddy = cy - op.cy;
                (ddx * ddx + ddy * ddy).sqrt() / rr
            } else {
                ((cx - op.x0) * dx + (cy - op.y0) * dy) / len2
            };
            let idx = (grad_tf(t, repeat) >> GRAD_SHIFT) as usize;
            let g8 = gl[idx];
            let ai = (al[idx] as i32 * 256 * (cov.clamp(0.0, 1.0) * 1000.0) as i32 / 255000).clamp(0, 256);
            if ai <= 0 { continue; }
            let i = row_base + px as usize;
            if ai >= 256 {
                canvas.buf[i] = g8;
            } else {
                let old = canvas.buf[i] as i32;
                canvas.buf[i] = (old + (((g8 as i32 - old) * ai + 128) >> 8)).clamp(0, 255) as u8;
            }
        }
    }
}

fn doc_mark_style(kind: u8) -> crate::model::HighlightStyle {
    match kind {
        0 => crate::model::HighlightStyle { fill: 0xFFD0D0D0, ..Default::default() },
        3 => crate::model::HighlightStyle { fill: 0xFFB0B0B0, ..Default::default() },
        k => crate::model::HighlightStyle {
            underline: Some(crate::model::HighlightUnderline {
                kind: Some(if k == 2 { "WAVY" } else { "SOLID" }.to_string()),
                color: 0, width: 1.5, distance: 2.0,
            }),
            ..Default::default()
        },
    }
}

fn draw_dl_text(canvas: &mut Canvas, xf: &PageXf, op: &DlText, font: &mut FontCtx, marks: &[(usize, usize, u8)]) -> Option<DocRun> {
    if op.s.is_empty() || op.fs <= 0.0 { return None; }
    let clip = clip_rect(xf, op.clip);
    if op.x + op.w < clip[0] || op.x > clip[0] + clip[2] { return None; }
    if op.bl < clip[1] || op.bl - op.fs > clip[1] + clip[3] { return None; }
    let gray = color_luma(&op.c);
    let alpha = color_alpha(&op.c);
    if alpha <= 0.0 { return None; }
    let lx = xf.logical_x(op.x).round() as i32;
    let base_y = xf.logical_y(op.bl).round() as i32;
    let fs = (op.fs * xf.s).round().clamp(1.0, 400.0) as u32;
    let spacing = op.ls * xf.s;
    let bold_px = if op.wt >= 600 {
        let w = op.wt.saturating_sub(400) as f32 / 5000.0;
        ((fs as f32) * w * 0.55).round().clamp(1.0, 4.0) as i32
    } else { 0 };
    // 把本章笔记/选区高亮换算到本文字指令的字符列（基于章节归一化文本偏移 cs/cl）
    let mut spans: Vec<HlSpan> = Vec::new();
    if op.cl > 0 && !marks.is_empty() {
        let lo = op.cs;
        let hi = op.cs + op.cl;
        for &(ms, me, kind) in marks {
            if me <= lo || ms >= hi { continue; }
            let s = ms.saturating_sub(lo);
            let e = (me - lo).min(op.cl);
            if e > s { spans.push(HlSpan { start: s, end: e, style: doc_mark_style(kind) }); }
        }
        spans.sort_by_key(|s| s.start);
    }
    let cells = font.draw_page_text_hl(canvas, lx, base_y, &op.s, fs, gray, spacing, bold_px, &spans);
    if op.ul != 0 && op.w > 0.0 {
        let rect = [op.x, op.bl + op.fs * 0.12, op.w, (op.fs * 0.06).max(1.0)];
        fill_page_rect(canvas, xf, rect, clip, gray, 1.0);
    }
    if op.cl == 0 || cells.is_empty() { return None; }
    let chars: Vec<char> = op.s.chars().filter(|&c| c != '\n' && c != '\r').collect();
    let top = xf.logical_y(op.y).round() as i32;
    let bottom = (xf.logical_y(op.y + op.lh).round() as i32).max(top + fs as i32 / 2);
    Some(DocRun { text: op.s.clone(), chars, cs: op.cs, cells, top, bottom, size: fs })
}

#[inline]
fn sample_plane(buf: &[u8], iw: usize, ih: usize, fx: f32, fy: f32) -> f32 {
    let x = fx.clamp(0.0, (iw - 1) as f32);
    let y = fy.clamp(0.0, (ih - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(iw - 1);
    let y1 = (y0 + 1).min(ih - 1);
    let wx = x - x0 as f32;
    let wy = y - y0 as f32;
    let p00 = buf[y0 * iw + x0] as f32;
    let p10 = buf[y0 * iw + x1] as f32;
    let p01 = buf[y1 * iw + x0] as f32;
    let p11 = buf[y1 * iw + x1] as f32;
    let top = p00 + (p10 - p00) * wx;
    let bot = p01 + (p11 - p01) * wx;
    top + (bot - top) * wy
}

fn draw_dl_image(canvas: &mut Canvas, xf: &PageXf, op: &DlImage, invert: bool) {
    if op.w <= 0.0 || op.h <= 0.0 || op.iw == 0 || op.ih == 0 { return; }
    let clip = clip_rect(xf, op.clip);
    let Some((px0, py0, px1, py1)) = phys_bbox(xf, canvas, [op.x, op.y, op.w, op.h], clip) else { return; };
    let Ok(gray) = base64::engine::general_purpose::STANDARD.decode(&op.d) else { return; };
    let iw = op.iw as usize;
    let ih = op.ih as usize;
    if gray.len() < iw * ih { return; }
    let alpha = op.al.as_ref().and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok()).filter(|v| v.len() >= iw * ih);
    for py in py0..py1 {
        let fy = (xf.page_y(py as f32 + 0.5) - op.y) / op.h * ih as f32 - 0.5;
        let row = py as usize * canvas.phys_w;
        for px in px0..px1 {
            let fx = (xf.page_x(px as f32 + 0.5) - op.x) / op.w * iw as f32 - 0.5;
            let g = sample_plane(&gray, iw, ih, fx, fy);
            let i = row + px as usize;
            if let Some(al) = &alpha {
                let a = sample_plane(al, iw, ih, fx, fy);
                let prem = if invert { a - g } else { g };
                let old = canvas.buf[i] as f32;
                canvas.buf[i] = (prem + old * (1.0 - a / 255.0)).round().clamp(0.0, 255.0) as u8;
            } else {
                let v = if invert { 255.0 - g } else { g };
                canvas.buf[i] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

impl App {
    /// 绘制图文混排页（DLST + JSON）并生成当前页文本层；解析失败返回 false，由调用方回退位图路径。
    pub(super) fn draw_display_list_page(&mut self, canvas: &mut Canvas, json_bytes: &[u8], book_id: &str, chapter: usize, page: usize) -> bool {
        let Ok(text) = std::str::from_utf8(json_bytes) else { return false; };
        let dl: DisplayList = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("display list parse failed: {}", e);
                return false;
            }
        };
        if dl.w <= 0.0 || dl.h <= 0.0 || dl.ops.is_empty() { return false; }
        let xf = PageXf::new(canvas, dl.w, dl.h);
        let invert = self.config.dark_mode;
        // 本章笔记/选区标记（章节归一化文本偏移）：kind 0/1/2 = 笔记样式，3 = 选区
        let mut marks: Vec<(usize, usize, u8)> = Vec::new();
        for n in self.notes.iter() {
            if n.book_id == book_id && n.chapter == chapter && n.len > 0 {
                marks.push((n.char_offset, n.char_offset + n.len, n.style.min(2)));
            }
        }
        if let Some(sel) = &self.sel {
            if sel.chapter == chapter && sel.len > 0 {
                marks.push((sel.char_offset, sel.char_offset + sel.len, 3));
            }
        }
        let mut runs: Vec<DocRun> = Vec::new();
        for op in &dl.ops {
            match op {
                DlOp::Rect(r) => draw_dl_rect(canvas, &xf, r),
                DlOp::Stroke(s) => draw_dl_stroke(canvas, &xf, s),
                DlOp::Grad(g) => draw_dl_gradient(canvas, &xf, g),
                DlOp::Text(t) => {
                    if let Some(run) = draw_dl_text(canvas, &xf, t, &mut self.font, &marks) { runs.push(run); }
                }
                DlOp::Image(im) => draw_dl_image(canvas, &xf, im, invert),
            }
        }
        let mut min_char = usize::MAX;
        let mut max_char = 0usize;
        for r in &runs {
            if r.chars.is_empty() { continue; }
            min_char = min_char.min(r.cs);
            max_char = max_char.max(r.cs + r.chars.len());
        }
        if min_char == usize::MAX { min_char = 0; }
        self.doc_text_layer = Some(DocTextLayer { book_id: book_id.to_string(), chapter, page, runs, min_char, max_char });
        true
    }
}

impl PageXf {
    /// 恒等变换：PDF 页文字坐标已换算到逻辑屏幕像素，直接按屏幕坐标绘制。
    fn screen(canvas: &Canvas) -> Self {
        Self {
            ox: 0.0, oy: 0.0, s: 1.0,
            page_w: canvas.width as f32, page_h: canvas.height as f32,
            pscale: canvas.scale, pox: canvas.ox, poy: canvas.oy,
        }
    }
}

impl App {
    /// PDF 位图页叠加文本层：overlay 块用矢量字体重绘（背景已抹白文字），其余仅建文本层；
    /// 同时生成 DocTextLayer 供长按选区、查词、笔记高亮使用。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_pdf_text_overlay(
        &mut self, canvas: &mut Canvas, book_id: &str, chapter: usize, page: usize,
        runs: &[crate::storage::PdfTextRun], px: f32, py: f32, sx: f32, sy: f32,
        color: Vec<u8>, build_layer: bool,
    ) {
        let mut marks: Vec<(usize, usize, u8)> = Vec::new();
        for n in self.notes.iter() {
            if n.book_id == book_id && n.chapter == chapter && n.len > 0 {
                marks.push((n.char_offset, n.char_offset + n.len, n.style.min(2)));
            }
        }
        if let Some(sel) = &self.sel {
            if sel.chapter == chapter && sel.len > 0 {
                marks.push((sel.char_offset, sel.char_offset + sel.len, 3));
            }
        }
        let xf = PageXf::screen(canvas);
        let mut doc_runs: Vec<DocRun> = Vec::new();
        let mut cs = 0usize;
        for run in runs {
            let chars: Vec<char> = run.text.chars().filter(|&c| c != '\n' && c != '\r').collect();
            let cl = chars.len();
            if cl == 0 { continue; }
            let x = px + run.x * sx;
            let y_top = py + run.y * sy;
            let fs = (run.fs * sy).max(1.0);
            let w = run.w * sx;
            if run.overlay {
                // 阅读器字体与 PDF 原字体字宽可能不同：超宽时按原文字块宽度等比缩小字号，保持行尾对齐
                let mut draw_fs = fs;
                if w > 1.0 {
                    let probe = fs.round().clamp(1.0, 400.0) as u32;
                    let cells = self.font.reading_line_cells(&run.text, 0, probe, 0, false, false, 0.0, 0);
                    if let (Some(f), Some(l)) = (cells.first(), cells.last()) {
                        let natural = ((l.0 + l.1) - f.0) as f32;
                        if natural > w * 1.03 && natural > 1.0 {
                            draw_fs = (fs * w / natural).max(1.0);
                        }
                    }
                }
                let baseline = y_top + fs * 0.85;
                let lh = (run.h * sy).max(draw_fs * 1.05);
                let op = DlText {
                    x, y: y_top, bl: baseline, w, fs: draw_fs, lh,
                    ls: 0.0, wt: 0, ul: 0, c: color.clone(),
                    s: run.text.clone(), clip: None, cs, cl,
                };
                if let Some(r) = draw_dl_text(canvas, &xf, &op, &mut self.font, &marks) {
                    doc_runs.push(r);
                }
            } else {
                let cell_w = ((w / cl as f32).round().max(1.0)) as i32;
                let start = x.round() as i32;
                let mut cells = Vec::with_capacity(cl);
                for i in 0..cl { cells.push((start + cell_w * i as i32, cell_w)); }
                let top = y_top.round() as i32;
                let bottom = top + (fs.round() as i32).max(1);
                // 深色底文字保留原位图，只叠加笔记/选区底色
                for &(ms, me, kind) in &marks {
                    if me <= cs || ms >= cs + cl { continue; }
                    let s = ms.saturating_sub(cs).min(cl);
                    let e = (me - cs).min(cl);
                    if e <= s { continue; }
                    let st = doc_mark_style(kind);
                    if st.fill == 0 { continue; }
                    let x0 = cells[s].0;
                    let x1 = cells[e - 1].0 + cells[e - 1].1;
                    let mut g = crate::highlight::fill_gray(st.fill);
                    if self.config.dark_mode != self.pdf_cfg.night_invert { g = 255 - g; }
                    let fh = ((bottom - top) as f32 * 1.02).round() as i32;
                    canvas.fill_rect(x0, top, (x1 - x0).max(1), fh.max(1), g);
                }
                doc_runs.push(DocRun {
                    text: run.text.clone(), chars, cs, cells, top, bottom,
                    size: fs.round().clamp(1.0, 400.0) as u32,
                });
            }
            cs += cl;
        }
        let mut min_char = usize::MAX;
        let mut max_char = 0usize;
        for r in &doc_runs {
            if r.chars.is_empty() { continue; }
            min_char = min_char.min(r.cs);
            max_char = max_char.max(r.cs + r.chars.len());
        }
        if min_char == usize::MAX { min_char = 0; }
        if build_layer {
            self.doc_text_layer = Some(DocTextLayer {
                book_id: book_id.to_string(), chapter, page, runs: doc_runs, min_char, max_char,
            });
        }
    }
}

