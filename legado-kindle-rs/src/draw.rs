use crate::fb::{SCREEN_H, SCREEN_W};
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

/// 全局文字加深档位：0 标准 1 加深 2 极黑
static TEXT_DARKEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn set_text_darken(level: u8) { TEXT_DARKEN.store(level.min(2), std::sync::atomic::Ordering::Relaxed); }

/// 全局灰字灰度底线：灰字（非纯黑/纯白）最浅不得超过此值，保证 KPW3 等旧屏也能看清。
/// 反白字（255）与纯墨字（0）不受影响；各业务里比它浅的灰字统一收口到该灰度。
pub const TEXT_GRAY_FLOOR: u8 = 68;
#[inline]
pub fn clamp_text_gray(color: u8) -> u8 {
    if color == 0 || color == 255 { color } else { color.min(TEXT_GRAY_FLOOR) }
}

/// 低缩放设备（物理宽小于 1272）整屏等比缩小时，字形抗锯齿边缘中灰占比升高、字干变淡；
/// 按缩放缺口给覆盖率做线性增益 + 偏置补偿（scale >= 1 不处理）。返回 (gain/256, bias)。
fn scaled_cov_gain(canvas_scale: f32) -> (i32, i32) {
    let deficit = (1.0 - canvas_scale).clamp(0.0, 0.5);
    if deficit < 0.005 { return (256, 0); }
    (((1.0 + deficit * 1.6) * 256.0).round() as i32, (deficit * 80.0).round() as i32)
}

pub struct Canvas {
    /// 逻辑设计尺寸（UI 布局按 1272×1696 计算）
    pub width: usize,
    pub height: usize,
    /// 物理缓冲尺寸、等比缩放比例与居中偏移
    pub phys_w: usize,
    pub phys_h: usize,
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
    pub buf: Vec<u8>,
    /// 竖屏基准参数（横屏切换时用于还原）
    base_w: usize,
    base_h: usize,
    base_pw: usize,
    base_ph: usize,
    base_scale: f32,
    base_ox: f32,
    base_oy: f32,
}

impl Canvas {
    pub fn new() -> Self {
        Canvas {
            width: SCREEN_W, height: SCREEN_H,
            phys_w: SCREEN_W, phys_h: SCREEN_H,
            scale: 1.0, ox: 0.0, oy: 0.0,
            buf: vec![255u8; SCREEN_W * SCREEN_H],
            base_w: SCREEN_W, base_h: SCREEN_H,
            base_pw: SCREEN_W, base_ph: SCREEN_H,
            base_scale: 1.0, base_ox: 0.0, base_oy: 0.0,
        }
    }

    /// 按物理屏幕的等比变换创建画布：逻辑坐标仍是 1272×1696，底层缓冲为物理分辨率。
    pub fn from_view(v: crate::fb::ViewTransform) -> Self {
        let pw = (v.phys_w.max(1.0).round() as usize).max(1);
        let ph = (v.phys_h.max(1.0).round() as usize).max(1);
        let sc = if v.scale > 0.0001 { v.scale } else { 1.0 };
        Canvas {
            width: SCREEN_W, height: SCREEN_H,
            phys_w: pw, phys_h: ph,
            scale: sc,
            ox: v.off_x, oy: v.off_y,
            buf: vec![255u8; pw * ph],
            base_w: SCREEN_W, base_h: SCREEN_H,
            base_pw: pw, base_ph: ph,
            base_scale: sc, base_ox: v.off_x, base_oy: v.off_y,
        }
    }

    /// 阅读页横屏切换：逻辑画布 1696×1272，物理缓冲保持物理分辨率（宽高互换，scale 沿用竖屏），
    /// 字形仍按物理字号栅格化；提交时由帧缓冲无损转置 90°，不做任何缩放/插值。
    pub fn set_landscape(&mut self, on: bool) {
        if on {
            self.width = SCREEN_H; self.height = SCREEN_W;
            // 横屏物理几何：宽=竖屏高 base_ph、高=竖屏宽 base_pw；留边偏移随轴交换
            self.phys_w = self.base_ph; self.phys_h = self.base_pw;
            self.scale = self.base_scale;
            self.ox = self.base_oy; self.oy = self.base_ox;
            let n = self.base_ph * self.base_pw;
            if self.buf.len() != n { self.buf.resize(n, 255); }
        } else {
            self.width = self.base_w; self.height = self.base_h;
            self.phys_w = self.base_pw; self.phys_h = self.base_ph;
            self.scale = self.base_scale; self.ox = self.base_ox; self.oy = self.base_oy;
            let n = self.base_pw * self.base_ph;
            if self.buf.len() != n { self.buf.resize(n, 255); }
        }
    }

    /// 临时画布（状态栏/封面缓存/竖排文字）：逻辑尺寸 w×h，物理像素按同一 scale 放大。
    pub fn new_scaled(w: usize, h: usize, scale: f32) -> Self {
        let s = if scale > 0.0001 { scale } else { 1.0 };
        let pw = ((w.max(1) as f32) * s).ceil().max(1.0) as usize;
        let ph = ((h.max(1) as f32) * s).ceil().max(1.0) as usize;
        Canvas {
            width: w.max(1), height: h.max(1),
            phys_w: pw, phys_h: ph,
            scale: s, ox: 0.0, oy: 0.0,
            buf: vec![255u8; pw * ph],
            base_w: w.max(1), base_h: h.max(1),
            base_pw: pw, base_ph: ph,
            base_scale: s, base_ox: 0.0, base_oy: 0.0,
        }
    }

    /// 与当前画布同尺寸/同变换的空白临时画布
    pub fn blank_like(&self) -> Self {
        Canvas {
            width: self.width, height: self.height,
            phys_w: self.phys_w, phys_h: self.phys_h,
            scale: self.scale, ox: self.ox, oy: self.oy,
            buf: vec![255u8; self.phys_w * self.phys_h],
            base_w: self.base_w, base_h: self.base_h,
            base_pw: self.base_pw, base_ph: self.base_ph,
            base_scale: self.base_scale, base_ox: self.base_ox, base_oy: self.base_oy,
        }
    }

    pub fn clear(&mut self, gray: u8) { self.buf.fill(gray); }

    /// 把 alpha 覆盖度位图（物理像素）按 color 混合到画布物理坐标 (x,y)。
    pub fn blit_alpha_phys(&mut self, x: i32, y: i32, w: usize, h: usize, alpha: &[u8], color: u8) {
        if w == 0 || h == 0 || alpha.len() < w * h { return; }
        let cw = self.phys_w as i32;
        let ch = self.phys_h as i32;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w as i32).min(cw);
        let y1 = (y + h as i32).min(ch);
        if x1 <= x0 || y1 <= y0 { return; }
        let color_i = if color == 0 || color == 255 { color as i32 } else { clamp_text_gray(color) as i32 };
        for yy in y0..y1 {
            let gy = (yy - y) as usize;
            for xx in x0..x1 {
                let cov = alpha[gy * w + (xx - x) as usize] as i32;
                if cov == 0 { continue; }
                let idx = yy as usize * self.phys_w + xx as usize;
                let old = self.buf[idx] as i32;
                if color_i == 0 && old == 255 {
                    self.buf[idx] = (255 - cov) as u8;
                    continue;
                }
                if color_i == 255 && old == 0 {
                    self.buf[idx] = cov as u8;
                    continue;
                }
                let delta = (color_i - old) * cov;
                let nv = old + ((delta * 257 + 32768) >> 16);
                self.buf[idx] = nv.clamp(0, 255) as u8;
            }
        }
    }

    /// 全局 UI 默认小圆角半径：细条退化为胶囊，常规控件/卡片统一 10–12px
    pub fn ui_radius(w: i32, h: i32) -> i32 {
        let m = w.min(h) as f32;
        if m <= 0.0 { return 0; }
        (m * 0.16).clamp(2.0, 12.0).round() as i32
    }

    #[inline]
    pub fn px(&self, x: f32) -> f32 { self.ox + x * self.scale }
    #[inline]
    pub fn py(&self, y: f32) -> f32 { self.oy + y * self.scale }

    /// 逻辑矩形 -> 物理像素矩形（floor/ceil 保证覆盖完整像素）。
    pub fn phys_rect(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let x0 = self.px(x as f32).floor() as i32;
        let y0 = self.py(y as f32).floor() as i32;
        let x1 = self.px((x + w) as f32).ceil() as i32;
        let y1 = self.py((y + h) as f32).ceil() as i32;
        (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
    }

    fn touches_edge(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        x <= 0 || y <= 0 || x + w >= self.width as i32 || y + h >= self.height as i32
    }

    fn raw_fill_phys(&mut self, x: i32, y: i32, w: i32, h: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let x0 = x.max(0) as usize; let y0 = y.max(0) as usize;
        let x1 = ((x + w).max(0) as usize).min(self.phys_w);
        let y1 = ((y + h).max(0) as usize).min(self.phys_h);
        if x1 <= x0 || y1 <= y0 { return; }
        for yy in y0..y1 {
            let start = yy * self.phys_w + x0;
            self.buf[start..start + (x1 - x0)].fill(gray);
        }
    }

    fn raw_fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, gray: u8) {
        let (px, py, pw, ph) = self.phys_rect(x, y, w, h);
        self.raw_fill_phys(px, py, pw, ph, gray);
    }

    /// 圆角填充矩形；贴屏幕边缘的满幅面板/分隔条保持直角，避免露出底页
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        if self.touches_edge(x, y, w, h) {
            self.raw_fill_rect(x, y, w, h, gray);
            return;
        }
        let r = Self::ui_radius(w, h);
        self.fill_round_rect(x, y, w, h, r, gray);
    }

    /// 像素对齐的实心细条（下划线/删除线/分隔线等）：
    /// 线宽按物理像素独立取整，位置也取整到单个像素，避免小数缩放时同一线宽
    /// 随 y 坐标相位在相邻像素间跳变（表现为不同行下划线粗细不一），同时保持直角端头。
    pub fn fill_bar(&mut self, x: i32, y: i32, w: i32, h: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let x0 = self.px(x as f32).round() as i32;
        let x1 = self.px((x + w) as f32).round() as i32;
        let y0 = self.py(y as f32).round() as i32;
        let ph = ((h as f32) * self.scale).round().max(1.0) as i32;
        self.raw_fill_phys(x0, y0, (x1 - x0).max(1), ph, gray);
    }

    pub fn frame_rect(&mut self, x: i32, y: i32, w: i32, h: i32, thickness: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        if self.touches_edge(x, y, w, h) {
            self.raw_fill_rect(x, y, w, thickness, gray);
            self.raw_fill_rect(x, y + h - thickness, w, thickness, gray);
            self.raw_fill_rect(x, y, thickness, h, gray);
            self.raw_fill_rect(x + w - thickness, y, thickness, h, gray);
            return;
        }
        let r = Self::ui_radius(w, h);
        self.stroke_round_rect(x, y, w, h, r, thickness as f32, gray);
    }

    /// 物理像素混合（供内部图元与已缩放的缓存直接写入）。
    #[inline]
    pub fn blend_pixel_phys(&mut self, x: i32, y: i32, gray: u8, cov: f32) {
        if x < 0 || y < 0 || x as usize >= self.phys_w || y as usize >= self.phys_h { return; }
        let a = cov.clamp(0.0, 1.0);
        if a <= 0.0 { return; }
        let idx = y as usize * self.phys_w + x as usize;
        let old = self.buf[idx] as f32;
        let nv = old + (gray as f32 - old) * a;
        self.buf[idx] = nv.round().clamp(0.0, 255.0) as u8;
    }

    /// 逻辑坐标混合（外部少量逐像素绘制用）。
    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, gray: u8, cov: f32) {
        let px = self.px(x as f32 + 0.5).floor() as i32;
        let py = self.py(y as f32 + 0.5).floor() as i32;
        self.blend_pixel_phys(px, py, gray, cov);
    }

    #[inline]
    fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax; let vy = by - ay;
        let wx = px - ax; let wy = py - ay;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 0.0 { ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let dx = px - (ax + vx * t); let dy = py - (ay + vy * t);
        (dx * dx + dy * dy).sqrt()
    }

    fn round_box_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
        let cx = x + w * 0.5; let cy = y + h * 0.5;
        let hx = (w * 0.5 - r).max(0.0); let hy = (h * 0.5 - r).max(0.0);
        let qx = (px - cx).abs() - hx; let qy = (py - cy).abs() - hy;
        let ox = qx.max(0.0); let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn stroke_line_phys(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, gray: u8) {
        let hw = width.max(1.0) * 0.5;
        let pad = hw + 1.0;
        let x_min = ((x0.min(x1) - pad).floor() as i32).max(0);
        let y_min = ((y0.min(y1) - pad).floor() as i32).max(0);
        let x_max = ((x0.max(x1) + pad).ceil() as i32).min(self.phys_w as i32 - 1);
        let y_max = ((y0.max(y1) + pad).ceil() as i32).min(self.phys_h as i32 - 1);
        for yy in y_min..=y_max {
            let py = yy as f32 + 0.5;
            for xx in x_min..=x_max {
                let px = xx as f32 + 0.5;
                let d = Self::seg_dist(px, py, x0, y0, x1, y1);
                let cov = (hw + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend_pixel_phys(xx, yy, gray, cov); }
            }
        }
    }

    /// 抗锯齿线段（胶囊 SDF，圆头），坐标/线宽按逻辑单位传入。
    pub fn stroke_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, gray: u8) {
        let w = (width * self.scale).max(1.0);
        self.stroke_line_phys(self.px(x0), self.py(y0), self.px(x1), self.py(y1), w, gray);
    }

    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, gray: u8, closed: bool) {
        if pts.is_empty() { return; }
        let w = (width * self.scale).max(1.0);
        if pts.len() == 1 {
            self.fill_circle_phys(self.px(pts[0].0), self.py(pts[0].1), w * 0.5, gray);
            return;
        }
        for win in pts.windows(2) {
            self.stroke_line_phys(self.px(win[0].0), self.py(win[0].1), self.px(win[1].0), self.py(win[1].1), w, gray);
        }
        if closed {
            let a = pts[pts.len() - 1]; let b = pts[0];
            self.stroke_line_phys(self.px(a.0), self.py(a.1), self.px(b.0), self.py(b.1), w, gray);
        }
    }

    fn fill_circle_phys(&mut self, cx: f32, cy: f32, r: f32, gray: u8) {
        if r <= 0.0 { return; }
        let pad = r + 1.0;
        let x_min = ((cx - pad).floor() as i32).max(0);
        let y_min = ((cy - pad).floor() as i32).max(0);
        let x_max = ((cx + pad).ceil() as i32).min(self.phys_w as i32 - 1);
        let y_max = ((cy + pad).ceil() as i32).min(self.phys_h as i32 - 1);
        for yy in y_min..=y_max {
            let dy = yy as f32 + 0.5 - cy;
            for xx in x_min..=x_max {
                let dx = xx as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (r + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend_pixel_phys(xx, yy, gray, cov); }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, gray: u8) {
        let rr = r * self.scale;
        self.fill_circle_phys(self.px(cx), self.py(cy), rr, gray);
    }

    fn stroke_circle_phys(&mut self, cx: f32, cy: f32, r: f32, width: f32, gray: u8) {
        let hw = width.max(1.0) * 0.5;
        let pad = r + hw + 1.0;
        let x_min = ((cx - pad).floor() as i32).max(0);
        let y_min = ((cy - pad).floor() as i32).max(0);
        let x_max = ((cx + pad).ceil() as i32).min(self.phys_w as i32 - 1);
        let y_max = ((cy + pad).ceil() as i32).min(self.phys_h as i32 - 1);
        for yy in y_min..=y_max {
            let dy = yy as f32 + 0.5 - cy;
            for xx in x_min..=x_max {
                let dx = xx as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (hw + 0.5 - (d - r).abs()).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend_pixel_phys(xx, yy, gray, cov); }
            }
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, gray: u8) {
        let rr = r * self.scale;
        let ww = (width * self.scale).max(1.0);
        self.stroke_circle_phys(self.px(cx), self.py(cy), rr, ww, gray);
    }

    fn fill_round_rect_phys(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let rr = r.max(0).min(w / 2).min(h / 2);
        if rr <= 0 { self.raw_fill_phys(x, y, w, h, gray); return; }
        let x0 = x.max(0); let y0 = y.max(0);
        let x1 = (x + w).min(self.phys_w as i32); let y1 = (y + h).min(self.phys_h as i32);
        if x1 <= x0 || y1 <= y0 { return; }
        let cx0 = (x + rr).max(x0); let cx1 = (x + w - rr).min(x1);
        if cx1 > cx0 { self.raw_fill_phys(cx0, y0, cx1 - cx0, y1 - y0, gray); }
        let my0 = (y + rr).max(y0); let my1 = (y + h - rr).min(y1);
        if my1 > my0 {
            if cx0 > x0 { self.raw_fill_phys(x0, my0, cx0 - x0, my1 - my0, gray); }
            if x1 > cx1 { self.raw_fill_phys(cx1, my0, x1 - cx1, my1 - my0, gray); }
        }
        let rrx = rr.min(x1 - x0); let rry = rr.min(y1 - y0);
        let quads = [
            (x0, y0, x0 + rrx, y0 + rry),
            ((x + w - rr).max(x0), y0, x1, y0 + rry),
            (x0, (y + h - rr).max(y0), x0 + rrx, y1),
            ((x + w - rr).max(x0), (y + h - rr).max(y0), x1, y1),
        ];
        let (xf, yf, wf, hf, rf) = (x as f32, y as f32, w as f32, h as f32, rr as f32);
        for (cx0, cy0, cx1, cy1) in quads {
            for yy in cy0..cy1 {
                let py = yy as f32 + 0.5;
                for xx in cx0..cx1 {
                    let px = xx as f32 + 0.5;
                    let d = Self::round_box_sdf(px, py, xf, yf, wf, hf, rf);
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.0 { self.blend_pixel_phys(xx, yy, gray, cov); }
                }
            }
        }
    }

    pub fn fill_round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let (px, py, pw, ph) = self.phys_rect(x, y, w, h);
        let rr = ((r as f32) * self.scale).round().max(0.0) as i32;
        self.fill_round_rect_phys(px, py, pw, ph, rr, gray);
    }

    fn stroke_round_rect_phys(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, width: f32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let rr = r.max(0).min(w / 2).min(h / 2);
        let hw = width.max(1.0) * 0.5;
        if rr <= 0 {
            let t = (width.round() as i32).max(1);
            self.raw_fill_phys(x, y, w, t, gray);
            self.raw_fill_phys(x, y + h - t, w, t, gray);
            self.raw_fill_phys(x, y, t, h, gray);
            self.raw_fill_phys(x + w - t, y, t, h, gray);
            return;
        }
        let (xf, yf, wf, hf, rf) = (x as f32, y as f32, w as f32, h as f32, rr as f32);
        self.stroke_line_phys(xf + rf, yf, xf + wf - rf, yf, width, gray);
        self.stroke_line_phys(xf + rf, yf + hf, xf + wf - rf, yf + hf, width, gray);
        self.stroke_line_phys(xf, yf + rf, xf, yf + hf - rf, width, gray);
        self.stroke_line_phys(xf + wf, yf + rf, xf + wf, yf + hf - rf, width, gray);
        let pad = hw.ceil() as i32 + 1;
        let quads = [
            (x - pad, y - pad, x + rr, y + rr),
            (x + w - rr, y - pad, x + w + pad, y + rr),
            (x - pad, y + h - rr, x + rr, y + h + pad),
            (x + w - rr, y + h - rr, x + w + pad, y + h + pad),
        ];
        for (qx0, qy0, qx1, qy1) in quads {
            let x0 = qx0.max(0); let y0 = qy0.max(0);
            let x1 = qx1.min(self.phys_w as i32 - 1); let y1 = qy1.min(self.phys_h as i32 - 1);
            for yy in y0..=y1 {
                let py = yy as f32 + 0.5;
                for xx in x0..=x1 {
                    let px = xx as f32 + 0.5;
                    let d = Self::round_box_sdf(px, py, xf, yf, wf, hf, rf).abs() - hw;
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.0 { self.blend_pixel_phys(xx, yy, gray, cov); }
                }
            }
        }
    }

    pub fn stroke_round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, width: f32, gray: u8) {
        if w <= 0 || h <= 0 { return; }
        let (px, py, pw, ph) = self.phys_rect(x, y, w, h);
        let rr = ((r as f32) * self.scale).round().max(0.0) as i32;
        let ww = (width * self.scale).max(1.0);
        self.stroke_round_rect_phys(px, py, pw, ph, rr, ww, gray);
    }

    /// 角度制（0° 向右、90° 向下），按折线折线绘制圆弧
    pub fn stroke_arc(&mut self, cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32, width: f32, gray: u8) {
        let sweep = end_deg - start_deg;
        let steps = ((sweep.abs() / 7.0).ceil() as usize).clamp(2, 72);
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let a = (start_deg + sweep * i as f32 / steps as f32).to_radians();
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
        self.stroke_polyline(&pts, width, gray, false);
    }

    /// 偶奇规则填充多边形（2×2 超采样），按物理像素栅格化
    pub fn fill_polygon(&mut self, pts: &[(f32, f32)], gray: u8) {
        if pts.len() < 3 { return; }
        let ppts: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (self.px(x), self.py(y))).collect();
        let mut minx = f32::MAX; let mut maxx = f32::MIN;
        let mut miny = f32::MAX; let mut maxy = f32::MIN;
        for &(px, py) in &ppts {
            minx = minx.min(px); maxx = maxx.max(px);
            miny = miny.min(py); maxy = maxy.max(py);
        }
        let x_min = (minx.floor() as i32).max(0);
        let y_min = (miny.floor() as i32).max(0);
        let x_max = (maxx.ceil() as i32).min(self.phys_w as i32 - 1);
        let y_max = (maxy.ceil() as i32).min(self.phys_h as i32 - 1);
        let inside = |px: f32, py: f32| -> bool {
            let mut hit = false;
            let mut j = ppts.len() - 1;
            for i in 0..ppts.len() {
                let (xi, yi) = ppts[i]; let (xj, yj) = ppts[j];
                if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) { hit = !hit; }
                j = i;
            }
            hit
        };
        for yy in y_min..=y_max {
            for xx in x_min..=x_max {
                let mut hits = 0u8;
                for (sx, sy) in [(0.25f32, 0.25f32), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    if inside(xx as f32 + sx, yy as f32 + sy) { hits += 1; }
                }
                if hits > 0 { self.blend_pixel_phys(xx, yy, gray, hits as f32 / 4.0); }
            }
        }
    }


    /// 用内容区边缘像素延展填充留边（屏幕比例与 3:4 不完全一致时的窄边），
    /// 让顶部/底部/左右留边与相邻 UI 颜色一致（例如底部导航栏的浅灰）。
    pub fn extend_edges(&mut self) {
        let (pw, ph) = (self.phys_w, self.phys_h);
        if pw == 0 || ph == 0 { return; }
        let x_start = ((self.ox - 0.5).ceil() as i32).clamp(0, pw as i32 - 1) as usize;
        let x_end = (((self.ox + self.width as f32 * self.scale - 0.5).ceil() as i32) - 1)
            .clamp(0, pw as i32 - 1) as usize;
        let y_start = ((self.oy - 0.5).ceil() as i32).clamp(0, ph as i32 - 1) as usize;
        let y_end = (((self.oy + self.height as f32 * self.scale - 0.5).ceil() as i32) - 1)
            .clamp(0, ph as i32 - 1) as usize;
        if x_end < x_start || y_end < y_start { return; }
        // 顶部/底部留边：整行复制最近的内容行
        for y in 0..y_start {
            let (dst, src) = (y * pw, y_start * pw);
            self.buf.copy_within(src..src + pw, dst);
        }
        for y in (y_end + 1)..ph {
            let (dst, src) = (y * pw, y_end * pw);
            self.buf.copy_within(src..src + pw, dst);
        }
        // 左右留边：逐行复制最近的内容列（包含刚延展的顶部/底部行）
        for y in 0..ph {
            let row = y * pw;
            let left = self.buf[row + x_start];
            for x in 0..x_start { self.buf[row + x] = left; }
            let right = self.buf[row + x_end];
            for x in (x_end + 1)..pw { self.buf[row + x] = right; }
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, gray: u8) {
        let px = self.px(x as f32 + 0.5).floor() as i32;
        let py = self.py(y as f32 + 0.5).floor() as i32;
        if px >= 0 && py >= 0 && (px as usize) < self.phys_w && (py as usize) < self.phys_h {
            self.buf[py as usize * self.phys_w + px as usize] = gray;
        }
    }
}

/// 全角标点分类（直接搬运开源阅读 PunctuationCompressRule 的字符表）
pub const PUNCT_OPEN: &str = "“‘（〔［｛〈《「『【〖〝﹁﹃";
pub const PUNCT_CLOSE: &str = "”’）〕］｝〉》」』】〗〞﹂﹄。，、；：！？．";

pub fn punct_class(ch: char) -> u8 {
    if PUNCT_OPEN.contains(ch) { 1 } else if PUNCT_CLOSE.contains(ch) { 2 } else { 0 }
}

pub fn compress_adjacent_class(cur: u8, prev: u8, next: u8) -> bool {
    match cur { 2 => next != 0, 1 => prev == 2 || next == 1, _ => false }
}

pub struct Glyph { pub metrics: Metrics, pub bitmap: Vec<u8> }

/// 字体行度量（逻辑像素，已按 UI 档位缩放）。`descent` 为正数（基线以下高度）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineBox {
    pub ascent: i32,
    pub descent: i32,
    pub line_gap: i32,
    pub height: i32,
}

/// UI 文字缩放后的最小逻辑字号：注释组收口到 FS_META=26 后，按档位缩放仍不低于 30（KPW3 约 6.1pt）。
pub const MIN_UI_EFF_PX: u32 = 30;
/// 全局界面文字最小行距（逻辑像素）：用于按字形墨迹高度堆叠的多行文字（行盒度量本身已含约 0.27em 内建行距，不再重复叠加）
pub const MIN_UI_LINE_GAP: i32 = crate::typography::SPACE_MIN;
const GLYPH_CACHE_CAP: usize = 6000;
const GLYPH_CACHE_EVICT: usize = 750;
const ADV_CACHE_CAP: usize = 20000;
const COVERAGE_CAP: usize = 8000;

pub struct FontCtx {
    pub font: Font,
    /// 主字体缺字时的系统回退字体（懒惰加载，首次缺字才解析，避免启动多占内存）
    fallback: Option<Box<FontCtx>>,
    fallback_path: Option<String>,
    /// 字形位图缓存：value 为 (字形, 最近使用序号)，满时淘汰最久未用的 1/8，避免整表清空导致卡顿
    cache: HashMap<(char, u32), (Glyph, u64)>,
    glyph_tick: u64,
    space_cache: HashMap<u32, f32>,
    /// 只缓存字形度量（advance），分页量宽时不栅格化位图
    adv_cache: HashMap<(char, u32), f32>,
    /// 字符是否有真实字形，用于 UI 子集字体回退到正文字体
    coverage: HashMap<char, bool>,
    /// 调试：字形栅格化累计耗时/次数（微秒）
    /// 正文行绘制临时缓冲（复用，避免每行多次堆分配）
    scratch_chars: Vec<char>,
    scratch_marks: Vec<Option<(f32, f32)>>,
    scratch_adv: Vec<f32>,
    scratch_weights: Vec<f32>,
    scratch_xs: Vec<i32>,
    scratch_ws: Vec<i32>,
    scratch_styles: Vec<Option<usize>>,
    scratch_cls: Vec<u8>,
    scratch_compressed: Vec<bool>,
    /// UI 文字缩放系数：只作用于 draw_text/text_width/measure_ink/wrap_text 等界面文本接口，
    /// 正文阅读排版走 advance/draw_reading_line 不受影响。
    pub scale: f32,
    /// 缩放后的最小逻辑字号（0 表示不限制）；封面固定美术绘制期间临时置 0 以保持原尺寸。
    pub(crate) min_eff_px: u32,
    /// 画布缩放补偿（逻辑像素）：物理分辨率小于 1272 逻辑宽时整屏等比缩小，
    /// 界面字号统一加补偿量以保持物理字号；`min_eff_px == 0`（封面固定美术）时不生效。
    pub(crate) eff_boost_px: u32,
}

/// 单行输入框裁剪后的可视文本窗口（供绘制与点击定位光标共用）。
pub struct CursorWindow {
    pub shown: String,
    /// 光标在 shown 中的字符下标（右端省略号之前）
    pub caret_chars: usize,
    pub start: usize,
    pub end: usize,
    pub left_mark: bool,
    pub right_mark: bool,
    pub total: usize,
}

impl CursorWindow {
    /// 把 shown 中的字符边界映射回原始文本的字符下标。
    pub fn orig_index(&self, boundary: usize) -> usize {
        let shown_len = self.shown.chars().count();
        let b = boundary.min(shown_len);
        if self.left_mark && b == 0 { return 0; }
        if self.right_mark && b >= shown_len { return self.total; }
        let lead = if self.left_mark { 1 } else { 0 };
        let in_text = b.saturating_sub(lead).min(self.end.saturating_sub(self.start));
        (self.start + in_text).min(self.total)
    }
}

/// 以只读 mmap 持有字体文件字节：零拷贝、按需缺页，释放时 munmap。
struct MmapFont {
    ptr: *const u8,
    len: usize,
}

unsafe impl Send for MmapFont {}
unsafe impl Sync for MmapFont {}

impl fontdue::FontBytes for MmapFont {
    fn bytes(&self) -> &[u8] {
        if self.len == 0 { return &[]; }
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for MmapFont {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.len > 0 {
            unsafe { libc::munmap(self.ptr as *mut libc::c_void, self.len); }
        }
    }
}

fn map_font_file(path: &str) -> Option<std::sync::Arc<dyn fontdue::FontBytes>> {
    use std::os::unix::io::AsRawFd;
    let f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len == 0 { return None; }
    let ptr = unsafe {
        libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0)
    };
    if ptr == libc::MAP_FAILED || ptr.is_null() { return None; }
    Some(std::sync::Arc::new(MmapFont { ptr: ptr as *const u8, len }))
}

impl FontCtx {
    pub fn load(path: &str) -> Result<Self, String> {
        // 优先 mmap：10MB 级中文字体若整份读入堆内存，在内存紧张的设备上会触发回收导致 1s+ 卡顿；
        // mmap 后只按需缺页加载真正用到的表与字形，也不再占用匿名内存。失败时退回整份读入。
        let data: std::sync::Arc<dyn fontdue::FontBytes> = match map_font_file(path) {
            Some(m) => m,
            None => {
                let bytes = std::fs::read(path).map_err(|e| format!("read font {}: {}", path, e))?;
                std::sync::Arc::new(bytes)
            }
        };
        let font = Font::from_shared(data, FontSettings::default()).map_err(|e| format!("parse font: {}", e))?;
        Ok(FontCtx { font, fallback: None, fallback_path: None, cache: HashMap::new(), glyph_tick: 0, space_cache: HashMap::new(), adv_cache: HashMap::new(), coverage: HashMap::new(), scratch_chars: Vec::new(), scratch_marks: Vec::new(), scratch_adv: Vec::new(), scratch_weights: Vec::new(), scratch_xs: Vec::new(), scratch_ws: Vec::new(), scratch_styles: Vec::new(), scratch_cls: Vec::new(), scratch_compressed: Vec::new(), scale: 1.0, min_eff_px: MIN_UI_EFF_PX, eff_boost_px: 0 })
    }

    /// 挂载系统字体作为缺字回退（避开当前正文字体自身）。字体文件不存在时禁用回退。
    pub fn attach_system_fallback(&mut self, current_path: &str) {
        for c in [
            "/usr/java/lib/fonts/STHeitiMedium.ttf",
            "/usr/java/lib/fonts/STSongMedium.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/mnt/us/fonts/AlibabaPuHuiTi-3-55-Regular.ttf",
        ] {
            if c != current_path && std::path::Path::new(c).is_file() {
                self.fallback = None;
                self.fallback_path = Some(c.to_string());
                return;
            }
        }
        self.fallback = None;
        self.fallback_path = None;
    }

    fn ensure_fallback(&mut self) {
        if self.fallback.is_some() { return; }
        let Some(p) = self.fallback_path.take() else { return; };
        if let Ok(mut f) = FontCtx::load(&p) {
            f.scale = self.scale;
            f.min_eff_px = self.min_eff_px;
            f.eff_boost_px = self.eff_boost_px;
            self.fallback = Some(Box::new(f));
        }
    }

    /// 仅查主字体自身是否有该字形（空白/控制字符视为可用）。
    fn has_primary_glyph(&mut self, ch: char) -> bool {
        if ch == ' ' || ch == '\n' || ch == '\t' { return true; }
        if let Some(&v) = self.coverage.get(&ch) { return v; }
        let ok = self.font.lookup_glyph_index(ch) != 0;
        if self.coverage.len() >= COVERAGE_CAP { self.coverage.clear(); }
        self.coverage.insert(ch, ok);
        ok
    }

    /// 当前字体是否包含该字符的真实字形（含缺字回退字体；空白/控制字符视为可用）。
    pub fn has_glyph(&mut self, ch: char) -> bool {
        if self.has_primary_glyph(ch) { return true; }
        self.ensure_fallback();
        self.fallback.as_mut().map(|fb| fb.has_glyph(ch)).unwrap_or(false)
    }

    pub fn supports_all(&mut self, text: &str) -> bool {
        text.chars().all(|c| self.has_glyph(c))
    }

    fn glyph(&mut self, ch: char, size_px: u32) -> &Glyph {
        // 主字体缺字时回退系统字体，避免渲染出 .notdef 方框
        if !self.has_primary_glyph(ch) {
            self.ensure_fallback();
            if let Some(fb) = self.fallback.as_mut() {
                if fb.has_glyph(ch) { return fb.glyph(ch, size_px); }
            }
        }
        let key = (ch, size_px);
        self.glyph_tick = self.glyph_tick.wrapping_add(1);
        let tick = self.glyph_tick;
        if self.cache.len() >= GLYPH_CACHE_CAP && !self.cache.contains_key(&key) {
            // 批量淘汰最久未使用的字形，保留当前页/常用字号的热点字形
            let mut ages: Vec<(u64, (char, u32))> = self.cache.iter().map(|(k, v)| (v.1, *k)).collect();
            ages.sort_unstable_by_key(|x| x.0);
            for (_, k) in ages.into_iter().take(GLYPH_CACHE_EVICT) { self.cache.remove(&k); }
        }
        match self.cache.entry(key) {
            std::collections::hash_map::Entry::Occupied(mut e) => {
                e.get_mut().1 = tick;
                &e.into_mut().0
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                let (metrics, bitmap) = self.font.rasterize(ch, size_px as f32);
                &e.insert((Glyph { metrics, bitmap }, tick)).0
            }
        }
    }

    pub fn advance(&mut self, ch: char, size_px: u32) -> f32 {
        if ch == ' ' {
            if let Some(w) = self.space_cache.get(&size_px) { return *w; }
            let adv = self.font.metrics(' ', size_px as f32).advance_width;
            let adv = if adv > 0.0 { adv } else { size_px as f32 * 0.45 };
            self.space_cache.insert(size_px, adv);
            return adv;
        }
        if !self.has_primary_glyph(ch) {
            self.ensure_fallback();
            if let Some(fb) = self.fallback.as_mut() {
                if fb.has_glyph(ch) { return fb.advance(ch, size_px); }
            }
        }
        let key = (ch, size_px);
        if let Some(w) = self.adv_cache.get(&key) { return *w; }
        // 分页量宽只需要 advance；位图等真正绘制到画布时再按需栅格化
        let m = self.font.metrics(ch, size_px as f32);
        let adv = if m.advance_width > 0.0 { m.advance_width } else { size_px as f32 };
        if self.adv_cache.len() >= ADV_CACHE_CAP { self.adv_cache.clear(); }
        self.adv_cache.insert(key, adv);
        adv
    }

    fn eff(&self, size_px: u32) -> u32 {
        let scaled = if (self.scale - 1.0).abs() < 0.001 { size_px as f32 }
            else { ((size_px as f32) * self.scale).round() };
        let base = scaled.max(self.min_eff_px as f32).max(1.0) as u32;
        if self.min_eff_px == 0 { base } else { base + self.eff_boost_px }
    }

    /// 当前字号经档位缩放与最小字号下限后的实际逻辑像素。
    pub(crate) fn effective_px(&self, size_px: u32) -> u32 { self.eff(size_px) }

    fn text_width_raw(&mut self, text: &str, size_px: u32) -> usize {
        let mut w = 0f32;
        for ch in text.chars() { w += self.advance(ch, size_px); }
        w.ceil() as usize
    }

    pub fn text_width(&mut self, text: &str, size_px: u32) -> usize {
        let sz = self.eff(size_px);
        self.text_width_raw(text, sz)
    }

    /// 实际字体度量（ascent/descent/line_gap），尺寸为已应用档位缩放后的逻辑像素。
    fn line_box_raw(&self, size_px: u32) -> LineBox {
        let sz = size_px.max(1) as f32;
        if let Some(m) = self.font.horizontal_line_metrics(sz) {
            let ascent = m.ascent.max(0.0).ceil() as i32;
            let descent = (-m.descent).max(0.0).ceil() as i32;
            let line_gap = m.line_gap.max(0.0).ceil() as i32;
            let height = (ascent + descent + line_gap).max(1);
            LineBox { ascent, descent, line_gap, height }
        } else {
            // 字体缺少 hhea/OS2 行度量时的保守回退（约 1em 上、0.25em 下）
            let ascent = (sz * 0.85).ceil() as i32;
            let descent = (sz - ascent as f32).ceil().max(1.0) as i32;
            LineBox { ascent, descent, line_gap: 0, height: ascent + descent }
        }
    }

    /// 行度量（输入为基础字号，内部按当前 UI 档位缩放）
    pub fn line_box(&self, size_px: u32) -> LineBox { self.line_box_raw(self.eff(size_px)) }
    pub fn line_height(&self, size_px: u32) -> i32 { self.line_box(size_px).height }

    /// 多行文本块高度：按实际行度量 * 换行行数。
    pub fn text_block_height(&mut self, text: &str, size_px: u32, max_w: i32) -> i32 {
        let sz = self.eff(size_px);
        let lines = self.wrap_text_raw(text, sz, max_w.max(1) as usize);
        let n = lines.len().max(1) as i32;
        self.line_box_raw(sz).height * n
    }

    /// 原始尺寸下的单行省略（保持字号不变，仅裁去放不下的尾部字符）。
    fn ellipsize_raw(&mut self, text: &str, sz: u32, max_w: usize) -> String {
        if max_w == 0 { return String::new(); }
        if self.text_width_raw(text, sz) <= max_w { return text.to_string(); }
        let chars: Vec<char> = text.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            n -= 1;
            let mut s: String = chars[..n].iter().collect();
            s.push('…');
            if n == 0 || self.text_width_raw(&s, sz) <= max_w { return s; }
        }
        String::new()
    }

    /// 单行输入框的可视窗口：围绕光标裁剪超长文本，两端以「…」提示被省略的部分。
    pub fn cursor_window(&mut self, text: &str, cursor_chars: usize, size_px: u32, max_w: i32) -> CursorWindow {
        let chars: Vec<char> = text.chars().collect();
        let total = chars.len();
        let cursor = cursor_chars.min(total);
        if max_w <= 0 {
            return CursorWindow { shown: String::new(), caret_chars: 0, start: cursor, end: cursor, left_mark: false, right_mark: false, total };
        }
        let build = |start: usize, end: usize| -> String {
            let mut s = String::new();
            if start > 0 { s.push('…'); }
            s.extend(chars[start..end].iter());
            if end < total { s.push('…'); }
            s
        };
        let mut start = 0usize;
        let mut end = total;
        if self.text_width(&build(start, end), size_px) > max_w as usize {
            while start < end {
                let mid = (start + end) / 2;
                let can_left = start < cursor;
                let can_right = end > cursor;
                if !can_left && !can_right { break; }
                if cursor > mid && can_left {
                    start += 1;
                } else if can_right {
                    end -= 1;
                } else if can_left {
                    start += 1;
                } else {
                    break;
                }
                if self.text_width(&build(start, end), size_px) <= max_w as usize { break; }
            }
        }
        let shown = build(start, end);
        let lead = if start > 0 { 1 } else { 0 };
        let caret_chars = lead + cursor.saturating_sub(start).min(end.saturating_sub(start));
        CursorWindow { shown, caret_chars, start, end, left_mark: start > 0, right_mark: end < total, total }
    }

    pub fn draw_text(&mut self, canvas: &mut Canvas, x: i32, line_top: i32, text: &str, size_px: u32, color: u8) {
        let sz = self.eff(size_px);
        self.draw_text_raw(canvas, x, line_top, text, sz, color);
    }

    /// 以逻辑基线 y 绘制单行文字（配合 `line_box()` 的 ascent/descent 做内容驱动布局，
    /// 不依赖调用方手工写死行高/偏移）。x 为笔位左沿。
    pub fn draw_text_baseline(&mut self, canvas: &mut Canvas, x: i32, baseline_y: i32, text: &str, size_px: u32, color: u8) {
        let sz = self.eff(size_px);
        self.draw_text_raw(canvas, x, baseline_y - sz as i32, text, sz, color);
    }

    fn draw_text_raw(&mut self, canvas: &mut Canvas, x: i32, line_top: i32, text: &str, size_px: u32, color: u8) {
        let color = clamp_text_gray(color);
        // 字形按物理像素尺寸直接栅格化，位置映射到物理坐标，避免整幅位图缩放导致发虚
        let psize = ((size_px as f32) * canvas.scale).round().max(1.0) as u32;
        let (cov_gain, cov_bias) = scaled_cov_gain(canvas.scale);
        let mut pen_x = canvas.px(x as f32);
        let baseline = canvas.py(line_top as f32) + psize as f32;
        let pw = canvas.phys_w as i32;
        let ph = canvas.phys_h as i32;
        for ch in text.chars() {
            if ch == ' ' { pen_x += self.advance(ch, psize); continue; }
            if ch == '\n' { continue; }
            {
                let g = self.glyph(ch, psize);
                let (gw, gh, gxmin, gymin) =
                    (g.metrics.width, g.metrics.height, g.metrics.xmin, g.metrics.ymin);
                if gw > 0 && gh > 0 {
                let left = pen_x.round() as i32 + gxmin;
                let top = baseline.round() as i32 - gh as i32 - gymin;
                let cx0 = left.max(0);
                let cx1 = (left + gw as i32).min(pw);
                let cy0 = top.max(0);
                let cy1 = (top + gh as i32).min(ph);
                if cx1 > cx0 && cy1 > cy0 {
                    let col0 = (cx0 - left) as usize;
                    let cols = (cx1 - cx0) as usize;
                    let color_i = color as i32;
                    for yy in cy0..cy1 {
                        let gy = (yy - top) as usize;
                        let row_off = gy * gw + col0;
                        let base = yy as usize * canvas.phys_w + cx0 as usize;
                        let src = &g.bitmap[row_off..row_off + cols];
                        let dst = &mut canvas.buf[base..base + cols];
                        for i in 0..cols {
                            let cov = src[i] as i32;
                            if cov == 0 { continue; }
                            let cov = if cov_gain == 256 && cov_bias == 0 { cov }
                                else { (((cov * cov_gain) >> 8) + cov_bias).min(255) };
                            let old = dst[i] as i32;
                            if color_i == 0 && old == 255 { dst[i] = (255 - cov) as u8; continue; }
                            if color_i == 255 && old == 0 { dst[i] = cov as u8; continue; }
                            let delta = (color_i - old) * cov;
                            let nv = old + ((delta * 257 + 32768) >> 16);
                            dst[i] = nv.clamp(0, 255) as u8;
                        }
                    }
                }
                }
            }
            pen_x += self.advance(ch, psize);
        }
    }

    /// 标点分类与挤压规则，移植自开源阅读 PunctuationCompressRule / PunctuationCompressMode。
    pub fn punct_trim(&mut self, ch: char, size_px: u32) -> Option<(f32, f32)> {
        let cls = punct_class(ch);
        if cls == 0 { return None; }
        let adv = self.advance(ch, size_px);
        let em = self.advance('我', size_px);
        if em <= 0.0 || adv < em * 0.9 { return None; }
        let (xmin, gw) = {
            let g = self.glyph(ch, size_px);
            (g.metrics.xmin as f32, g.metrics.width as f32)
        };
        let left = xmin.max(0.0);
        let right = (adv - (xmin + gw)).max(0.0);
        let side = if right >= left * 2.0 { 0 } else if left >= right * 2.0 { 1 } else { 2 };
        let space = match side { 0 => right, 1 => left, _ => 2.0 * left.min(right) };
        let trim = (adv * 0.5).min(space.max(0.0));
        if trim <= 0.75 { return None; }
        let offset = match side { 0 => 0.0, 1 => -trim, _ => -trim / 2.0 };
        Some((trim, offset))
    }

    fn reading_punct_marks(&mut self, chars: &[char], size_px: u32, mode: u8, allow_line_end: bool, marks: &mut Vec<Option<(f32, f32)>>) {
        let n = chars.len();
        marks.clear();
        marks.resize(n, None);
        if mode == 0 || n == 0 { return; }
        let mut cls = std::mem::take(&mut self.scratch_cls);
        cls.clear();
        cls.extend(chars.iter().map(|&c| punct_class(c)));
        if mode == 2 || mode == 3 || mode == 4 {
            let mut compressed = std::mem::take(&mut self.scratch_compressed);
            compressed.clear();
            compressed.resize(n, false);
            for i in 0..n {
                let cur = cls[i];
                if cur == 0 { continue; }
                let mut prev = 0u8;
                let mut j = i;
                while j > 0 {
                    j -= 1;
                    if chars[j].is_whitespace() { continue; }
                    prev = cls[j];
                    break;
                }
                let mut next = 0u8;
                let mut k = i + 1;
                while k < n {
                    if chars[k].is_whitespace() { k += 1; continue; }
                    next = cls[k];
                    break;
                }
                let hit = mode == 4 || compress_adjacent_class(cur, prev, next);
                if hit {
                    if let Some(m) = self.punct_trim(chars[i], size_px) {
                        marks[i] = Some(m);
                        compressed[i] = true;
                    }
                }
            }
            if mode == 3 && allow_line_end {
                if let Some(i) = (0..n).rev().find(|&j| !chars[j].is_whitespace()) {
                    if cls[i] == 2 && !compressed[i] {
                        marks[i] = self.punct_trim(chars[i], size_px);
                    }
                }
            }
            self.scratch_compressed = compressed;
        } else if mode == 1 && allow_line_end {
            if let Some(i) = (0..n).rev().find(|&j| !chars[j].is_whitespace()) {
                if cls[i] == 2 { marks[i] = self.punct_trim(chars[i], size_px); }
            }
        }
        self.scratch_cls = cls;
    }

    /// 正文行字符级布局：填充 marks / adv / weights / xs / ws。
    /// draw_reading_line 与选区手柄/命中检测（reading_line_cells）共用，保证坐标与字形一致。
    #[allow(clippy::too_many_arguments)]
    fn reading_line_layout(
        &mut self, chars: &[char], x: i32, size_px: u32, target_w: i32, justify: bool,
        allow_line_end: bool, spacing_px: f32, punct_mode: u8,
        marks: &mut Vec<Option<(f32, f32)>>, adv: &mut Vec<f32>, weights: &mut Vec<f32>,
        xs: &mut Vec<i32>, ws: &mut Vec<i32>,
    ) {
        let n = chars.len();
        self.reading_punct_marks(chars, size_px, punct_mode, allow_line_end, marks);
        adv.clear();
        adv.resize(n, 0.0);
        let mut natural = 0f32;
        for i in 0..n {
            let ch = chars[i];
            let mut a = self.advance(ch, size_px);
            if ch != ' ' && ch != '\u{3000}' { a += spacing_px; }
            if let Some((trim, _)) = marks[i] { a -= trim; }
            if a < 0.0 { a = 0.0; }
            adv[i] = a;
            natural += a;
        }
        let lead = chars.iter().take_while(|&&c| c == '\u{3000}').count();
        let is_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '\'' | '’' | '-' | '_' | '@' | '#');
        let no_start = |c: char| matches!(c, '，' | '。' | '、' | '；' | '：' | '！' | '？' | '）' | '》' | '」' | '』' | '】' | '〉' | '〕' | '〗' | '｝' | '”' | '’' | '…' | '—' | '～' | '·' | '％' | '‰' | '℃' | '°' | '′' | '″' | '〃' | '©' | '®' | '™' | '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '%');
        let no_end = |c: char| matches!(c, '（' | '《' | '「' | '『' | '【' | '〈' | '〔' | '〖' | '｛' | '“' | '‘' | '〝' | '〞' | '［' | '｟' | '‹' | '(' | '[' | '{' | '￥' | '$');
        weights.clear();
        weights.resize(n, 0.0);
        let mut total_w = 0f32;
        for i in 0..n {
            if i < lead || i + 1 >= n { continue; }
            let cur = chars[i];
            let next = chars[i + 1];
            if cur == ' ' { continue; }
            if next == ' ' { weights[i] = 1.0; total_w += 1.0; continue; }
            if is_word(cur) && is_word(next) { continue; }
            if no_start(next) || no_end(cur) { continue; }
            weights[i] = 1.0;
            total_w += 1.0;
        }
        // 两端对齐限幅：单处间隙过大（如绕排/短行被拉到版心宽）时放弃对齐，避免字间出现夸张空白
        let extra = if justify && target_w > 0 && total_w > 0.0 && natural < target_w as f32 - 1.0 {
            let e = (target_w as f32 - natural) / total_w;
            let cap = (target_w as f32 * 0.25).min(size_px as f32 * 2.0);
            if e <= cap { e } else { 0.0 }
        } else { 0.0 };
        xs.clear();
        xs.resize(n, 0);
        ws.clear();
        ws.resize(n, 0);
        let mut pen = x as f32;
        for i in 0..n {
            let ox = marks[i].map(|(_, o)| o).unwrap_or(0.0);
            let px = (pen + ox).round() as i32;
            let w = (adv[i] + extra * weights[i]).round().max(0.0) as i32;
            xs[i] = px;
            ws[i] = w;
            pen += adv[i] + extra * weights[i];
        }
    }

    /// 正文行每个字符的绘制左坐标与宽度（含标点挤压与两端对齐），与 draw_reading_line 完全一致。
    /// 选区手柄、选区命中检测按此定位，避免与两端对齐/标点挤压后的实际字形错位。
    #[allow(clippy::too_many_arguments)]
    pub fn reading_line_cells(
        &mut self, text: &str, x: i32, size_px: u32, target_w: i32, justify: bool,
        allow_line_end: bool, spacing_px: f32, punct_mode: u8,
    ) -> Vec<(i32, i32)> {
        let chars: Vec<char> = text.chars().filter(|&c| c != '\n' && c != '\r').collect();
        if chars.is_empty() { return Vec::new(); }
        let mut marks = Vec::new();
        let mut adv = Vec::new();
        let mut weights = Vec::new();
        let mut xs = Vec::new();
        let mut ws = Vec::new();
        self.reading_line_layout(&chars, x, size_px, target_w, justify, allow_line_end, spacing_px, punct_mode,
            &mut marks, &mut adv, &mut weights, &mut xs, &mut ws);
        xs.into_iter().zip(ws).collect()
    }

    fn blit_glyph(&mut self, canvas: &mut Canvas, ch: char, px: i32, baseline: i32, size_px: u32, color: u8, clamp_color: bool) {
        let psize = ((size_px as f32) * canvas.scale).round().max(1.0) as u32;
        let g = self.glyph(ch, psize);
        let (gw, gh, gxmin, gymin) = (g.metrics.width, g.metrics.height, g.metrics.xmin, g.metrics.ymin);
        if gw == 0 || gh == 0 { return; }
        let left = canvas.px(px as f32).round() as i32 + gxmin;
        let baseline_p = canvas.py(baseline as f32).round() as i32;
        let top = baseline_p - gh as i32 - gymin as i32;
        let cw = canvas.phys_w as i32;
        let chh = canvas.phys_h as i32;
        let cx0 = left.max(0);
        let cx1 = (left + gw as i32).min(cw);
        let cy0 = top.max(0);
        let cy1 = (top + gh as i32).min(chh);
        if cx1 <= cx0 || cy1 <= cy0 { return; }
        let col0 = (cx0 - left) as usize;
        let cols = (cx1 - cx0) as usize;
        let color_i = if clamp_color { clamp_text_gray(color) as i32 } else { color as i32 };
        let bitmap = &g.bitmap;
        let stride = gw;
        let dark = TEXT_DARKEN.load(std::sync::atomic::Ordering::Relaxed);
        for yy in cy0..cy1 {
            let gy = (yy - top) as usize;
            let row_off = gy * stride + col0;
            let base = yy as usize * canvas.phys_w + cx0 as usize;
            let src = &bitmap[row_off..row_off + cols];
            let dst = &mut canvas.buf[base..base + cols];
            for i in 0..cols {
                let mut cov = src[i] as i32;
                if cov == 0 { continue; }
                if dark == 1 { cov = (cov * 5 / 4 + 14).min(255); }
                else if dark == 2 { cov = (cov * 3 / 2 + 30).min(255); }
                let old = dst[i] as i32;
                if color_i == 0 && old == 255 {
                    dst[i] = (255 - cov) as u8;
                    continue;
                }
                if color_i == 255 && old == 0 {
                    dst[i] = cov as u8;
                    continue;
                }
                let delta = (color_i - old) * cov;
                let nv = old + ((delta * 257 + 32768) >> 16);
                dst[i] = nv.clamp(0, 255) as u8;
            }
        }
    }

    /// 正文行绘制：支持字间距、仿粗体字重、移植自开源阅读的标点挤压、中文避头尾两端对齐。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_reading_line(&mut self, canvas: &mut Canvas, x: i32, line_top: i32, text: &str, size_px: u32, color: u8, target_w: i32, justify: bool, allow_line_end: bool, spacing_px: f32, weight: i32, punct_mode: u8, hl: &[crate::model::HlSpan], global_ul: Option<crate::model::GlobalUnderline>) {
        let mut chars = std::mem::take(&mut self.scratch_chars);
        chars.clear();
        chars.extend(text.chars().filter(|&c| c != '\n' && c != '\r'));
        if chars.is_empty() { self.scratch_chars = chars; return; }
        let n = chars.len();
        let mut marks = std::mem::take(&mut self.scratch_marks);
        let mut adv = std::mem::take(&mut self.scratch_adv);
        let mut weights = std::mem::take(&mut self.scratch_weights);
        let mut xs = std::mem::take(&mut self.scratch_xs);
        let mut ws = std::mem::take(&mut self.scratch_ws);
        self.reading_line_layout(&chars, x, size_px, target_w, justify, allow_line_end, spacing_px, punct_mode,
            &mut marks, &mut adv, &mut weights, &mut xs, &mut ws);
        let baseline = line_top + size_px as i32;
        let bold_px = if weight > 0 {
            ((size_px as f32) * (weight as f32 / 1000.0) * 0.55).round().clamp(0.0, 6.0) as i32
        } else { 0 };

        // 高亮样式按字符列展开（存 span 下标，避免借用冲突）
        let mut styles = std::mem::take(&mut self.scratch_styles);
        styles.clear();
        styles.resize(n, None);
        if !hl.is_empty() {
            for (idx, sp) in hl.iter().enumerate() {
                if sp.end <= sp.start { continue; }
                let s = sp.start.min(n);
                let e = sp.end.min(n);
                for col in s..e { styles[col] = Some(idx); }
            }
        }
        // 1) 底色（合并相邻同底色列）
        let fill_top = line_top + (size_px as f32 * 0.06).round() as i32;
        let fill_h = (size_px as f32 * 1.02).round() as i32;
        let mut i = 0usize;
        while i < n {
            let st = styles[i].and_then(|idx| { let s = &hl[idx].style; if s.fill != 0 { Some(s) } else { None } });
            if let Some(style) = st {
                let start = i;
                let mut j = i + 1;
                while j < n {
                    let same = styles[j].map(|idx| { let s = &hl[idx].style; s.fill == style.fill && s.fill_shape == style.fill_shape }).unwrap_or(false);
                    if !same { break; }
                    j += 1;
                }
                let x0 = xs[start];
                let x1 = xs[j - 1] + ws[j - 1];
                let gray = crate::highlight::fill_gray(style.fill);
                let shape = style.fill_shape.as_deref().unwrap_or("RECTANGLE").to_uppercase();
                if shape == "ROUNDED" || shape == "PILL" {
                    canvas.fill_round_rect(x0 - 1, fill_top, (x1 - x0 + 2).max(1), fill_h, 4, gray);
                } else if shape == "HALF" || shape == "BASELINE" {
                    let top2 = baseline - (size_px as f32 * 0.45) as i32;
                    canvas.fill_rect(x0, top2, (x1 - x0).max(1), (baseline + 3 - top2).max(1), gray);
                } else {
                    canvas.fill_rect(x0, fill_top, (x1 - x0).max(1), fill_h, gray);
                }
                i = j;
            } else {
                i += 1;
            }
        }
        // 2) 字形（支持字色与仿粗体）
        for i in 0..n {
            let ch = chars[i];
            if ch != ' ' && ch != '\u{3000}' {
                let mut col = color;
                let mut bpx = bold_px;
                if let Some(idx) = styles[i] {
                    let s = &hl[idx].style;
                    if s.text_color != 0 { col = crate::highlight::argb_gray(s.text_color); }
                    if s.bold { bpx = bpx.max(((size_px as f32 * 0.045).round() as i32).max(1)); }
                }
                for dx in 0..=bpx {
                    // 正文不套用界面灰字下限：正文颜色由排版决定，深底反白/浅色字保持原色
                    self.blit_glyph(canvas, ch, xs[i] + dx, baseline, size_px, col, false);
                }
            }
        }
        // 3) 下划线 / 删除线 / 边框 / 着重号
        let deco_color = |c: i64| if c != 0 { crate::highlight::argb_gray(c) } else { color };
        for sp in hl {
            let s = sp.start.min(n);
            let e = sp.end.min(n);
            if s >= e { continue; }
            let style = &sp.style;
            let x0 = xs[s];
            let x1 = xs[e - 1] + ws[e - 1];
            if x1 <= x0 { continue; }
            if let Some(u) = &style.underline {
                let gray = deco_color(u.color);
                let width = ((u.width * size_px as f32 / 22.0).round() as i32).clamp(1, 6);
                let dist = ((u.distance * size_px as f32 / 22.0).round() as i32).max(2);
                let y = baseline + dist;
                let kind = u.kind.as_deref().unwrap_or("SOLID").to_uppercase();
                match kind.as_str() {
                    "DOUBLE" => {
                        let sep = width + 2;
                        canvas.fill_bar(x0, y - sep / 2, x1 - x0, width, gray);
                        canvas.fill_bar(x0, y + (sep - sep / 2), x1 - x0, width, gray);
                    }
                    "DASHED" => {
                        let dash = (size_px as f32 * 0.22).round().max(4.0) as i32;
                        let gap = (size_px as f32 * 0.14).round().max(3.0) as i32;
                        let mut xx = x0;
                        while xx < x1 {
                            let w = dash.min(x1 - xx);
                            canvas.fill_bar(xx, y, w, width, gray);
                            xx += dash + gap;
                        }
                    }
                    "DOTTED" => {
                        let step = (size_px as f32 * 0.18).round().max(5.0) as i32;
                        let dot = width.max(2);
                        let mut xx = x0;
                        while xx < x1 {
                            let w = dot.min(x1 - xx);
                            canvas.fill_bar(xx, y, w, width, gray);
                            xx += step;
                        }
                    }
                    "WAVY" => {
                        let amp = ((size_px as f32 * 0.045).round() as i32).clamp(1, 3);
                        let step = 3;
                        let mut xx = x0;
                        let mut k = 0;
                        while xx < x1 {
                            let dy = match k % 4 { 0 => 0, 1 => amp, 2 => 0, _ => -amp };
                            let w = step.min(x1 - xx);
                            canvas.fill_bar(xx, y + dy, w, width, gray);
                            xx += step;
                            k += 1;
                        }
                    }
                    _ => { canvas.fill_bar(x0, y, x1 - x0, width, gray); }
                }
            }
            if let Some(d) = &style.strike {
                let gray = deco_color(d.color);
                let sy = baseline - (size_px as f32 * 0.28).round() as i32;
                let width = ((size_px as f32 / 28.0).round() as i32).max(1);
                canvas.fill_bar(x0, sy, x1 - x0, width, gray);
            }
            if let Some(d) = &style.box_deco {
                let gray = deco_color(d.color);
                let bx0 = x0 - 2;
                let by0 = line_top + (size_px as f32 * 0.08).round() as i32;
                let bw = (x1 - x0 + 4).max(1);
                let bh = (size_px as f32 * 0.98).round() as i32;
                canvas.frame_rect(bx0, by0, bw, bh, 1, gray);
            }
            if let Some(d) = &style.emphasis {
                let gray = deco_color(d.color);
                let ey = baseline + ((size_px as f32 * 0.14).round() as i32).max(3);
                for col in s..e {
                    let cx = xs[col] + ws[col] / 2;
                    let r = ((size_px as f32 * 0.035).round() as i32).clamp(1, 3);
                    canvas.fill_rect(cx - r, ey, r * 2, r * 2, gray);
                }
            }
        }
        // 全局下划线：整行连续绘制，高亮规则自带下划线的区间让位（高亮优先）
        if let Some(gu) = global_ul {
            let mut skip = vec![false; n];
            if !hl.is_empty() {
                for col in 0..n {
                    if let Some(idx) = styles[col] {
                        if hl[idx].style.underline.is_some() { skip[col] = true; }
                    }
                }
            }
            let width = ((gu.width * size_px as f32 / 22.0).round() as i32).clamp(1, 6);
            let dist = ((gu.distance * size_px as f32 / 22.0).round() as i32).max(2);
            let y = baseline + dist;
            let mut i = 0usize;
            while i < n {
                if skip[i] { i += 1; continue; }
                let s = i;
                while i < n && !skip[i] { i += 1; }
                let e = i;
                let x0 = xs[s];
                let x1 = xs[e - 1] + ws[e - 1];
                if x1 <= x0 { continue; }
                match gu.mode {
                    2 => {
                        let dash = (size_px as f32 * 0.22).round().max(4.0) as i32;
                        let gap = (size_px as f32 * 0.14).round().max(3.0) as i32;
                        let mut xx = x0;
                        while xx < x1 {
                            let w = dash.min(x1 - xx);
                            canvas.fill_bar(xx, y, w, width, color);
                            xx += dash + gap;
                        }
                    }
                    3 => {
                        let step = (size_px as f32 * 0.18).round().max(5.0) as i32;
                        let dot = width.max(2);
                        let mut xx = x0;
                        while xx < x1 {
                            let w = dot.min(x1 - xx);
                            canvas.fill_bar(xx, y, w, width, color);
                            xx += step;
                        }
                    }
                    4 => {
                        let sep = width + 2;
                        canvas.fill_bar(x0, y - sep / 2, x1 - x0, width, color);
                        canvas.fill_bar(x0, y + (sep - sep / 2), x1 - x0, width, color);
                    }
                    5 => {
                        let amp = ((size_px as f32 * 0.045).round() as i32).clamp(1, 3);
                        let mut xx = x0;
                        let mut k = 0;
                        while xx < x1 {
                            let dy = match k % 4 { 0 => 0, 1 => amp, 2 => 0, _ => -amp };
                            let w = 3.min(x1 - xx);
                            canvas.fill_bar(xx, y + dy, w, width, color);
                            xx += 3;
                            k += 1;
                        }
                    }
                    6 => {
                        let dash = (size_px as f32 * 0.22).round().max(4.0) as i32;
                        let gap = (size_px as f32 * 0.14).round().max(3.0) as i32;
                        let sep = width + 2;
                        for yy in [y - sep / 2, y + (sep - sep / 2)] {
                            let mut xx = x0;
                            while xx < x1 {
                                let w = dash.min(x1 - xx);
                                canvas.fill_bar(xx, yy, w, width, color);
                                xx += dash + gap;
                            }
                        }
                    }
                    _ => { canvas.fill_bar(x0, y, x1 - x0, width, color); }
                }
            }
        }
        // 归还临时缓冲
        self.scratch_chars = chars;
        self.scratch_marks = marks;
        self.scratch_adv = adv;
        self.scratch_weights = weights;
        self.scratch_xs = xs;
        self.scratch_ws = ws;
        self.scratch_styles = styles;
    }

    /// 图文混排页文字：按原色灰度绘制（不做界面灰字下限收口），支持字距与仿粗体，
    /// 基线与大小使用页面坐标换算后的逻辑像素，保证深色底上的反白字可见。
    pub fn draw_page_text(&mut self, canvas: &mut Canvas, x: i32, baseline: i32, text: &str, size_px: u32, gray: u8, spacing_px: f32, bold_px: i32) {
        let mut chars = std::mem::take(&mut self.scratch_chars);
        chars.clear();
        chars.extend(text.chars().filter(|&c| c != '\n' && c != '\r'));
        if chars.is_empty() { self.scratch_chars = chars; return; }
        let n = chars.len();
        let mut marks = std::mem::take(&mut self.scratch_marks);
        let mut adv = std::mem::take(&mut self.scratch_adv);
        let mut weights = std::mem::take(&mut self.scratch_weights);
        let mut xs = std::mem::take(&mut self.scratch_xs);
        let mut ws = std::mem::take(&mut self.scratch_ws);
        self.reading_line_layout(&chars, x, size_px, 0, false, false, spacing_px, 0,
            &mut marks, &mut adv, &mut weights, &mut xs, &mut ws);
        let bpx = bold_px.max(0);
        for i in 0..n {
            let ch = chars[i];
            if ch == ' ' || ch == '\u{3000}' { continue; }
            for dx in 0..=bpx {
                self.blit_glyph(canvas, ch, xs[i] + dx, baseline, size_px, gray, false);
            }
        }
        self.scratch_chars = chars;
        self.scratch_marks = marks;
        self.scratch_adv = adv;
        self.scratch_weights = weights;
        self.scratch_xs = xs;
        self.scratch_ws = ws;
    }

    /// 图文混排页文字 + 笔记/选区高亮：与 draw_page_text 同样按阅读器字体重排绘制，
    /// 按字符列返回 (左坐标, 宽度) 供文本层选区命中与手柄定位。
    #[allow(clippy::too_many_arguments)]
    pub fn draw_page_text_hl(&mut self, canvas: &mut Canvas, x: i32, baseline: i32, text: &str, size_px: u32, gray: u8, spacing_px: f32, bold_px: i32, hl: &[crate::model::HlSpan]) -> Vec<(i32, i32)> {
        let chars: Vec<char> = text.chars().filter(|&c| c != '\n' && c != '\r').collect();
        if chars.is_empty() { return Vec::new(); }
        let n = chars.len();
        let mut marks = Vec::new();
        let mut adv = Vec::new();
        let mut weights = Vec::new();
        let mut xs = Vec::new();
        let mut ws = Vec::new();
        self.reading_line_layout(&chars, x, size_px, 0, false, false, spacing_px, 0,
            &mut marks, &mut adv, &mut weights, &mut xs, &mut ws);
        let mut styles: Vec<Option<usize>> = vec![None; n];
        for (idx, sp) in hl.iter().enumerate() {
            if sp.end <= sp.start { continue; }
            let s = sp.start.min(n);
            let e = sp.end.min(n);
            for col in s..e { styles[col] = Some(idx); }
        }
        // 1) 底色（合并相邻同底色列）
        let fill_top = baseline - size_px as i32 + (size_px as f32 * 0.06).round() as i32;
        let fill_h = (size_px as f32 * 1.02).round() as i32;
        let mut i = 0usize;
        while i < n {
            let st = styles[i].and_then(|idx| { let s = &hl[idx].style; if s.fill != 0 { Some(s) } else { None } });
            if let Some(style) = st {
                let start = i;
                let mut j = i + 1;
                while j < n {
                    let same = styles[j].map(|idx| hl[idx].style.fill == style.fill).unwrap_or(false);
                    if !same { break; }
                    j += 1;
                }
                let x0 = xs[start];
                let x1 = xs[j - 1] + ws[j - 1];
                if x1 > x0 { canvas.fill_rect(x0, fill_top, x1 - x0, fill_h, crate::highlight::fill_gray(style.fill)); }
                i = j;
            } else { i += 1; }
        }
        // 2) 字形（支持高亮字色与加粗）
        let bpx = bold_px.max(0);
        for i in 0..n {
            let ch = chars[i];
            if ch == ' ' || ch == '\u{3000}' { continue; }
            let mut col = gray;
            let mut b = bpx;
            if let Some(idx) = styles[i] {
                let s = &hl[idx].style;
                if s.text_color != 0 { col = crate::highlight::argb_gray(s.text_color); }
                if s.bold { b = b.max(((size_px as f32 * 0.045).round() as i32).max(1)); }
            }
            for dx in 0..=b {
                self.blit_glyph(canvas, ch, xs[i] + dx, baseline, size_px, col, false);
            }
        }
        // 3) 下划线（实线/波浪线）
        for sp in hl {
            let s = sp.start.min(n);
            let e = sp.end.min(n);
            if s >= e { continue; }
            let Some(u) = &sp.style.underline else { continue; };
            let x0 = xs[s];
            let x1 = xs[e - 1] + ws[e - 1];
            if x1 <= x0 { continue; }
            let ug = if u.color != 0 { crate::highlight::argb_gray(u.color) } else { gray };
            let width = ((u.width * size_px as f32 / 22.0).round() as i32).clamp(1, 6);
            let dist = ((u.distance * size_px as f32 / 22.0).round() as i32).max(2);
            let y = baseline + dist;
            let kind = u.kind.as_deref().unwrap_or("SOLID").to_uppercase();
            if kind == "WAVY" {
                let amp = ((size_px as f32 * 0.045).round() as i32).clamp(1, 3);
                let step = 3;
                let mut xx = x0;
                let mut k = 0;
                while xx < x1 {
                    let dy = match k % 4 { 0 => 0, 1 => amp, 2 => 0, _ => -amp };
                    let w = step.min(x1 - xx);
                    canvas.fill_bar(xx, y + dy, w, width, ug);
                    xx += step;
                    k += 1;
                }
            } else {
                canvas.fill_bar(x0, y, x1 - x0, width, ug);
            }
        }
        xs.into_iter().zip(ws).collect()
    }

    /// 测量一段文字的实际墨迹范围：(墨迹左沿相对笔位, 墨迹宽, 相对基线上沿, 相对基线下沿)
    pub fn measure_ink(&mut self, text: &str, size_px: u32) -> (i32, i32, i32, i32) {
        let sz = self.eff(size_px);
        self.measure_ink_raw(text, sz)
    }

    pub fn measure_ink_raw(&mut self, text: &str, size_px: u32) -> (i32, i32, i32, i32) {
        let mut pen_x = 0i32;
        let mut min_x = i32::MAX; let mut max_x = i32::MIN;
        let mut min_y = i32::MAX; let mut max_y = i32::MIN;
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' { continue; }
            let adv = self.advance(ch, size_px).round() as i32;
            if ch != ' ' {
                let mut m = self.font.metrics(ch, size_px as f32);
                if !self.has_primary_glyph(ch) {
                    self.ensure_fallback();
                    if let Some(fb) = self.fallback.as_mut() {
                        if fb.has_glyph(ch) { m = fb.font.metrics(ch, size_px as f32); }
                    }
                }
                if m.width > 0 && m.height > 0 {
                    let left = pen_x + m.xmin;
                    let right = left + m.width as i32;
                    let top_rel = -(m.height as i32) - m.ymin;
                    let bottom_rel = -m.ymin;
                    min_x = min_x.min(left); max_x = max_x.max(right);
                    min_y = min_y.min(top_rel); max_y = max_y.max(bottom_rel);
                }
            }
            pen_x += adv;
        }
        if min_x == i32::MAX {
            (0, self.text_width_raw(text, size_px) as i32, -(size_px as i32) / 2, size_px as i32 / 2)
        } else {
            (min_x, max_x - min_x, min_y, max_y)
        }
    }

    /// 单行墨迹居中（原始尺寸）
    fn draw_text_ink_centered_raw(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, sz: u32, color: u8) {
        if text.is_empty() { return; }
        let (ink_left, ink_w, min_y, max_y) = self.measure_ink_raw(text, sz);
        let tx = x + (w - ink_w) / 2 - ink_left;
        let baseline = y + h / 2 - (min_y + max_y) / 2;
        self.draw_text_raw(canvas, tx, baseline - sz as i32, text, sz, color);
    }

    /// 按字形墨迹在 (x,y,w,h) 内做水平+垂直居中绘制：
    /// - 水平放不下时优先按实际字形高度换行（最多占满高度），保持用户字号不缩小；
    /// - 换行仍放不下时才对单行做尾部省略，避免文字溢出覆盖相邻组件。
    pub fn draw_text_box_centered(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, text: &str, size_px: u32, color: u8) {
        if text.is_empty() { return; }
        let sz = self.eff(size_px);
        let w = w.max(1);
        let h = h.max(1);
        let text_w = self.text_width_raw(text, sz) as i32;
        // 字到框左右内边距至少 SPACE_PAD_X
        let pad_x = if w >= 24 { crate::typography::SPACE_PAD_X } else { 0 };
        if text_w <= w - pad_x * 2 {
            self.draw_text_ink_centered_raw(canvas, x, y, w, h, text, sz, color);
            return;
        }
        let inner_w = (w - pad_x * 2).max(8) as usize;
        let lines = self.wrap_text_raw(text, sz, inner_w);
        if lines.len() > 1 {
            let mut heights = Vec::with_capacity(lines.len());
            for line in &lines {
                let (_l, _w, mn, mx) = self.measure_ink_raw(line, sz);
                heights.push((mx - mn).max(1));
            }
            let gap = if h >= 24 { MIN_UI_LINE_GAP } else { 0 };
            let total: i32 = heights.iter().sum::<i32>() + gap * (lines.len() as i32 - 1);
            if total <= h {
                let mut band_top = y + (h - total) / 2;
                for (line, lh) in lines.iter().zip(heights.iter()) {
                    self.draw_text_ink_centered_raw(canvas, x, band_top, w, *lh, line, sz, color);
                    band_top += *lh + gap;
                }
                return;
            }
        }
        let ell = self.ellipsize_raw(text, sz, inner_w);
        self.draw_text_ink_centered_raw(canvas, x, y, w, h, &ell, sz, color);
    }

    /// 指定墨迹左沿与垂直中心，用于“图标 + 文字”组合按钮的居中排版
    pub fn draw_text_ink_left_center_y(&mut self, canvas: &mut Canvas, ink_left_x: i32, center_y: i32, text: &str, size_px: u32, color: u8) {
        if text.is_empty() { return; }
        let sz = self.eff(size_px);
        let (ink_left, _ink_w, min_y, max_y) = self.measure_ink_raw(text, sz);
        let tx = ink_left_x - ink_left;
        let baseline = center_y - (min_y + max_y) / 2;
        self.draw_text_raw(canvas, tx, baseline - sz as i32, text, sz, color);
    }

    /// 指定笔位左沿与垂直中心：与 text_width 同一坐标系，供输入框文字与光标/点击定位对齐。
    pub fn draw_text_left_center_y(&mut self, canvas: &mut Canvas, pen_x: i32, center_y: i32, text: &str, size_px: u32, color: u8) {
        if text.is_empty() { return; }
        let sz = self.eff(size_px);
        let (_ink_left, _ink_w, min_y, max_y) = self.measure_ink_raw(text, sz);
        let baseline = center_y - (min_y + max_y) / 2;
        self.draw_text_raw(canvas, pen_x, baseline - sz as i32, text, sz, color);
    }

    pub fn wrap_text(&mut self, text: &str, size_px: u32, max_width: usize) -> Vec<String> {
        let sz = self.eff(size_px);
        self.wrap_text_raw(text, sz, max_width)
    }

    fn wrap_text_raw(&mut self, text: &str, size_px: u32, max_width: usize) -> Vec<String> {
        let max_w = max_width.max(1) as f32;
        let mut lines: Vec<String> = Vec::new();
        // 把段落切成可断行片段：连续 ASCII 非空白（路径、英文单词、数值串）保持整体；
        // 空白作为边界；中文等非 ASCII 字符逐字可断。片段整体放不下时才逐字硬拆。
        fn segments(para: &str) -> Vec<String> {
            let mut segs: Vec<String> = Vec::new();
            let mut ascii_run = String::new();
            for ch in para.chars() {
                if ch == ' ' || ch == '\t' {
                    if !ascii_run.is_empty() { segs.push(std::mem::take(&mut ascii_run)); }
                    if segs.last().map(|s| s == " ").unwrap_or(false) { continue; }
                    segs.push(" ".to_string());
                } else if ch.is_ascii() {
                    ascii_run.push(ch);
                } else {
                    if !ascii_run.is_empty() { segs.push(std::mem::take(&mut ascii_run)); }
                    segs.push(ch.to_string());
                }
            }
            if !ascii_run.is_empty() { segs.push(ascii_run); }
            segs
        }
        for para in text.split('\n') {
            let para = para.trim();
            if para.is_empty() { continue; }
            let mut line = String::new();
            let mut line_w = 0f32;
            for seg in segments(para) {
                if seg == " " {
                    if line.is_empty() { continue; }
                    let adv = self.advance(' ', size_px);
                    if line_w + adv <= max_w {
                        line.push(' ');
                        line_w += adv;
                    }
                    continue;
                }
                let mut seg_w = 0f32;
                for ch in seg.chars() { seg_w += self.advance(ch, size_px); }
                if !line.is_empty() && line_w + seg_w > max_w {
                    lines.push(line.trim_end().to_string());
                    line.clear();
                    line_w = 0.0;
                }
                if seg_w <= max_w {
                    line.push_str(&seg);
                    line_w += seg_w;
                    continue;
                }
                // 片段自身超过整行宽度：逐字硬拆
                for ch in seg.chars() {
                    let adv = self.advance(ch, size_px);
                    if line_w + adv > max_w && !line.is_empty() {
                        lines.push(line.trim_end().to_string());
                        line.clear();
                        line_w = 0.0;
                    }
                    line.push(ch);
                    line_w += adv;
                }
            }
            if !line.trim().is_empty() { lines.push(line.trim_end().to_string()); }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::uniform_view_transform;

    #[test]
    fn landscape_canvas_keeps_physical_geometry() {
        // PW4 1072×1448：竖屏有 9.3px 上下留边，横屏应保留物理分辨率和 scale，偏移随轴交换
        let v = uniform_view_transform(1072, 1448);
        let mut c = Canvas::from_view(v);
        assert_eq!((c.phys_w, c.phys_h), (1072, 1448));
        let base_scale = c.scale;
        let base_oy = c.oy;
        assert!(base_oy > 8.0 && base_oy < 10.0);
        c.set_landscape(true);
        assert_eq!((c.width, c.height), (SCREEN_H, SCREEN_W));
        assert_eq!((c.phys_w, c.phys_h), (1448, 1072));
        assert_eq!(c.buf.len(), 1072 * 1448);
        assert!((c.scale - base_scale).abs() < 1e-6, "横屏必须沿用竖屏 scale");
        assert!((c.ox - base_oy).abs() < 1e-6);
        assert!(c.oy.abs() < 1e-6);
        // 横屏逻辑右/下边界映射到物理缓冲内容区边缘
        assert!((c.px(1696.0) - (1448.0 - base_oy)).abs() < 1e-3);
        assert!((c.py(1272.0) - 1072.0).abs() < 1e-3);
        // 切回竖屏完全还原
        c.set_landscape(false);
        assert_eq!((c.width, c.height), (SCREEN_W, SCREEN_H));
        assert_eq!((c.phys_w, c.phys_h), (1072, 1448));
        assert!((c.scale - base_scale).abs() < 1e-6);
        assert!((c.oy - base_oy).abs() < 1e-6);
    }

    #[test]
    fn scribe_landscape_renders_at_native_scale() {
        // Scribe 1860×2480 3:4：scale=1.4623，横屏物理缓冲 2480×1860，字形按 1.4623 倍物理字号栅格化
        let v = uniform_view_transform(1860, 2480);
        let mut c = Canvas::from_view(v);
        c.set_landscape(true);
        assert_eq!((c.phys_w, c.phys_h), (2480, 1860));
        assert!((c.scale - 1860.0 / 1272.0).abs() < 1e-4);
        assert!(c.ox.abs() < 1e-3 && c.oy.abs() < 1e-3);
        assert_eq!(c.buf.len(), 1860 * 2480);
        // 横屏逻辑 (x,y) 映射到横屏物理缓冲同比例坐标（不再固定 1:1）
        assert!((c.px(100.0) - 100.0 * c.scale).abs() < 1e-3);
        assert!((c.py(100.0) - 100.0 * c.scale).abs() < 1e-3);
    }

    #[test]
    fn underline_bar_keeps_constant_physical_thickness() {
        // 非整数缩放设备上，同一逻辑线宽在任意 y 位置都应呈现相同的物理像素粗细
        for (pw, ph) in [(1072usize, 1448usize), (1236, 1648), (1860, 2480)] {
            let v = uniform_view_transform(pw, ph);
            let mut c = Canvas::from_view(v);
            let expected = ((3.0f32 * c.scale).round() as i32).max(1);
            let xp = c.px(300.0).round() as i32 as usize;
            for k in 0..24 {
                c.clear(255);
                let y = 60 + k * 67;
                c.fill_bar(80, y, 400, 3, 0);
                let th = (0..c.phys_h).filter(|&yy| c.buf[yy * c.phys_w + xp] == 0).count();
                assert_eq!(th, expected as usize, "{}x{} y={} 下划线粗细跳变", pw, ph, y);
            }
        }
    }
}
