//! 图片解码、缩放、灰度缓存与 EPUB 图片标记。
use crate::draw::Canvas;

pub use legado_ipc::image::{image_layout, parse_marker, GrayImage, IMG_MARK_END, IMG_MARK_START};
#[cfg(test)]
pub use legado_ipc::image::image_marker;

pub fn read_raw_file(path: &std::path::Path) -> Option<GrayImage> {
    let data = std::fs::read(path).ok()?;
    GrayImage::decode_raw(&data)
}

pub fn write_raw_file(path: &std::path::Path, img: &GrayImage) -> std::io::Result<()> {
    crate::fsutil::write_atomic(path, &img.encode_raw())
}

/// 等比铺满目标矩形时，需要从原图裁出的源尺寸（保持目标宽高比，不拉伸）。
fn cover_source_size(iw: usize, ih: usize, dw: i32, dh: i32) -> (f32, f32) {
    let iw = iw.max(1) as f32; let ih = ih.max(1) as f32;
    let scale = (dw as f32 / iw).max(dh as f32 / ih);
    ((dw as f32 / scale).min(iw), (dh as f32 / scale).min(ih))
}

fn round_box_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + w * 0.5; let cy = y + h * 0.5;
    let hx = (w * 0.5 - r).max(0.0); let hy = (h * 0.5 - r).max(0.0);
    let qx = (px - cx).abs() - hx; let qy = (py - cy).abs() - hy;
    let ox = qx.max(0.0); let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// 等比铺满圆角目标矩形（居中裁切），用于书架封面；圆角外的像素按同一圆角轮廓裁掉。
/// 内部像素走整数双线性采样，仅四个圆角区域计算 SDF，显著减少每帧浮点运算。
pub fn blit_fill(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, dw: i32, dh: i32, radius: i32, invert: bool) {
    blit_fill_contrast(canvas, img, dx, dy, dw, dh, radius, invert, 1.0);
}

fn area_taps_range(s0: f32, s1: f32, limit: usize) -> Vec<(usize, f32)> {
    if limit == 0 || s1 <= s0 { return Vec::new(); }
    let s0 = s0.clamp(0.0, limit as f32);
    let s1 = s1.clamp(0.0, limit as f32);
    if s1 <= s0 { return Vec::new(); }
    let i0 = (s0.floor() as usize).min(limit - 1);
    let i1 = ((s1.ceil() as usize).saturating_sub(1)).min(limit - 1);
    let mut taps = Vec::with_capacity(i1 - i0 + 2);
    let mut total = 0f32;
    for i in i0..=i1 {
        let lo = s0.max(i as f32);
        let hi = s1.min((i + 1) as f32);
        if hi > lo { let w = hi - lo; taps.push((i, w)); total += w; }
    }
    if total <= 0.0 { return vec![(i0, 1.0)]; }
    for t in taps.iter_mut() { t.1 /= total; }
    taps
}

/// 封面绘制：等比铺满圆角矩形（居中裁切），并做墨水屏专用增强：
/// 1. 缩小按线性光面积平均，避免暗部发闷、细笔画变浅；
/// 2. 按目标图直方图自动色阶（两端各裁 0.5% 极值）+ 轻微 S 曲线，近白收敛到纯白；
/// 3. 3×3 十字 USM 锐化，弥补缩到小尺寸后的边缘发虚；
/// 4. 量化到硬件 16 级（17 的倍数）并用 Floyd–Steinberg 误差扩散抖动，只作用于封面区域。
/// contrast 为 1.0 时完全走自动色阶，其它值在自动色阶后再按中灰线性拉伸。
/// 圆角外的像素按同一圆角轮廓裁掉，invert 用于夜间模式。
pub fn blit_fill_contrast(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, dw: i32, dh: i32, radius: i32, invert: bool, contrast: f32) {
    if dw <= 0 || dh <= 0 || img.w == 0 || img.h == 0 { return; }
    if img.px.len() < img.w * img.h { return; }
    let (px0, py0, pw, ph) = canvas.phys_rect(dx, dy, dw, dh);
    if pw <= 0 || ph <= 0 { return; }
    let (sw, sh) = cover_source_size(img.w, img.h, pw, ph);
    let ox = (img.w as f32 - sw) * 0.5; let oy = (img.h as f32 - sh) * 0.5;
    let iw = img.w;
    let shrink = sw > pw as f32 * 1.02 || sh > ph as f32 * 1.02;
    let mut vals = vec![255u8; (pw * ph) as usize];
    if shrink {
        let x_taps: Vec<Vec<(usize, f32)>> = (0..pw).map(|xx| {
            let s0 = ox + xx as f32 * sw / pw as f32;
            let s1 = ox + (xx + 1) as f32 * sw / pw as f32;
            area_taps_range(s0, s1, img.w)
        }).collect();
        let y_taps: Vec<Vec<(usize, f32)>> = (0..ph).map(|yy| {
            let s0 = oy + yy as f32 * sh / ph as f32;
            let s1 = oy + (yy + 1) as f32 * sh / ph as f32;
            area_taps_range(s0, s1, img.h)
        }).collect();
        let lin = legado_ipc::image::srgb_linear_lut();
        for yy in 0..ph {
            let yt = &y_taps[yy as usize];
            for xx in 0..pw {
                let xt = &x_taps[xx as usize];
                let mut acc = 0f32;
                for &(syi, wyf) in yt {
                    let row = syi * iw;
                    for &(sxi, wxf) in xt {
                        acc += lin[img.px[row + sxi] as usize] * wxf * wyf;
                    }
                }
                vals[(yy * pw + xx) as usize] = legado_ipc::image::linear_to_srgb(acc);
            }
        }
    } else {
        let mut xs: Vec<(usize, usize, u32)> = Vec::with_capacity(pw as usize);
        for xx in 0..pw {
            let sx = (ox + (xx as f32 + 0.5) * sw / pw as f32 - 0.5).clamp(0.0, (img.w - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(img.w - 1);
            let wx = ((sx - x0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
            xs.push((x0, x1, wx));
        }
        for yy in 0..ph {
            let sy = (oy + (yy as f32 + 0.5) * sh / ph as f32 - 0.5).clamp(0.0, (img.h - 1) as f32);
            let y0 = sy.floor() as usize;
            let y1 = (y0 + 1).min(img.h - 1);
            let wy = ((sy - y0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
            let wy0 = 256 - wy;
            let r0 = y0 * iw; let r1 = y1 * iw;
            for xx in 0..pw {
                let (x0, x1, wx) = xs[xx as usize];
                let wx0 = 256 - wx;
                let p00 = img.px[r0 + x0] as u32; let p10 = img.px[r0 + x1] as u32;
                let p01 = img.px[r1 + x0] as u32; let p11 = img.px[r1 + x1] as u32;
                let top = (p00 * wx0 + p10 * wx + 128) >> 8;
                let bot = (p01 * wx0 + p11 * wx + 128) >> 8;
                vals[(yy * pw + xx) as usize] = ((top * wy0 + bot * wy + 128) >> 8) as u8;
            }
        }
    }
    enhance_cover(&mut vals, pw as usize, ph as usize, contrast);
    let r = ((radius.max(0) as f32) * canvas.scale).round().max(0.0).min((pw.min(ph) / 2) as f32);
    let (xf, yf, wf, hf) = (px0 as f32, py0 as f32, pw as f32, ph as f32);
    let cw = canvas.phys_w as i32;
    let chh = canvas.phys_h as i32;
    let w = pw as usize;
    for yy in 0..ph {
        let py = py0 + yy;
        if py < 0 || py >= chh { continue; }
        let pyc = py as f32 + 0.5;
        let in_y_band = r <= 0.0 || (pyc >= yf + r && pyc <= yf + hf - r);
        for xx in 0..pw {
            let px = px0 + xx;
            if px < 0 || px >= cw { continue; }
            let pxc = px as f32 + 0.5;
            let inside = r <= 0.0 || in_y_band || (pxc >= xf + r && pxc <= xf + wf - r);
            let cov = if inside {
                1.0
            } else {
                let sdf = round_box_sdf(pxc, pyc, xf, yf, wf, hf, r);
                (0.5 - sdf).clamp(0.0, 1.0)
            };
            if cov <= 0.0 { continue; }
            let q = vals[yy as usize * w + xx as usize];
            let v = if invert { 255 - q } else { q };
            if cov >= 0.999 {
                canvas.buf[py as usize * canvas.phys_w + px as usize] = v;
            } else {
                canvas.blend_pixel_phys(px, py, v, cov);
            }
        }
    }
}

/// 对目标尺寸的封面灰度缓冲做自动色阶、锐化与 16 级误差扩散抖动（见 blit_fill_contrast）。
fn enhance_cover(vals: &mut [u8], pw: usize, ph: usize, contrast: f32) {
    if pw == 0 || ph == 0 || vals.len() < pw * ph { return; }
    let n = pw * ph;
    // 自动色阶：两端各裁 0.5% 极值，把有效动态范围拉到 0–255
    let mut hist = [0u32; 256];
    for &v in vals.iter().take(n) { hist[v as usize] += 1; }
    let total = n as u32;
    let clip = ((total as f32 * 0.005).round() as u32).max(1);
    let mut lo = 0usize; let mut acc = 0u32;
    while lo < 255 { acc += hist[lo]; if acc > clip { break; } lo += 1; }
    let mut hi = 255usize; let mut acc_hi = 0u32;
    while hi > 0 { acc_hi += hist[hi]; if acc_hi > clip { break; } hi -= 1; }
    if hi > lo + 8 {
        let range = (hi - lo) as f32;
        let mut lut = [0u8; 256];
        for (i, slot) in lut.iter_mut().enumerate() {
            let t = ((i as f32 - lo as f32) / range).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            let mut u = 0.80 * t + 0.20 * s;
            if (contrast - 1.0).abs() > 0.001 { u = ((u - 0.5) * contrast + 0.5).clamp(0.0, 1.0); }
            let mut v = (u * 255.0).round() as i32;
            if v >= 248 { v = 255; }
            if v <= 8 { v = 0; }
            *slot = v as u8;
        }
        for v in vals.iter_mut().take(n) { *v = lut[*v as usize]; }
    }
    // 3×3 十字 USM 锐化：缩到 70–100px 宽后补回边缘清晰度
    let src: Vec<u8> = vals.iter().take(n).copied().collect();
    let amount = 0.65f32;
    for yy in 0..ph {
        let y0 = yy.saturating_sub(1); let y1 = (yy + 1).min(ph - 1);
        for xx in 0..pw {
            let x0 = xx.saturating_sub(1); let x1 = (xx + 1).min(pw - 1);
            let c = src[yy * pw + xx] as f32;
            let avg = (src[yy * pw + x0] as f32 + src[yy * pw + x1] as f32
                + src[y0 * pw + xx] as f32 + src[y1 * pw + xx] as f32) * 0.25;
            let v = c + amount * (c - avg);
            vals[yy * pw + xx] = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    // Floyd–Steinberg 误差扩散量化到硬件 16 级（17 的倍数），蛇形扫描减轻方向性纹理
    let mut buf: Vec<i32> = vals.iter().take(n).map(|&v| v as i32).collect();
    for yy in 0..ph {
        let rev = yy % 2 == 1;
        for xi in 0..pw {
            let xx = if rev { pw - 1 - xi } else { xi };
            let idx = yy * pw + xx;
            let old = buf[idx].clamp(0, 255);
            let q = ((old + 8) / 17).clamp(0, 15) * 17;
            let err = old - q;
            buf[idx] = q;
            let dir: i32 = if rev { -1 } else { 1 };
            let nx = xx as i32 + dir;
            if nx >= 0 && nx < pw as i32 { buf[yy * pw + nx as usize] += err * 7 / 16; }
            if yy + 1 < ph {
                let ny = (yy + 1) * pw;
                let lx = xx as i32 - dir;
                if lx >= 0 && lx < pw as i32 { buf[ny + lx as usize] += err * 3 / 16; }
                buf[ny + xx] += err * 5 / 16;
                let rx = xx as i32 + dir;
                if rx >= 0 && rx < pw as i32 { buf[ny + rx as usize] += err * 1 / 16; }
            }
        }
    }
    for (i, v) in vals.iter_mut().take(n).enumerate() { *v = buf[i].clamp(0, 255) as u8; }
}

/// 将图片按给定宽高拉伸铺到画布（整数双线性采样）。
pub fn blit_scaled(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, dw: i32, dh: i32, invert: bool) {
    blit_scaled_inner(canvas, img, dx, dy, dw, dh, invert, None);
}

/// 在逻辑裁剪矩形内拉伸绘制图片；clip 为画布逻辑坐标 (x, y, w, h)。
#[allow(clippy::too_many_arguments)]
pub fn blit_scaled_clip(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, dw: i32, dh: i32, invert: bool, clip: (i32, i32, i32, i32)) {
    blit_scaled_inner(canvas, img, dx, dy, dw, dh, invert, Some(clip));
}

#[allow(clippy::too_many_arguments)]
fn blit_scaled_inner(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, dw: i32, dh: i32, invert: bool, clip: Option<(i32, i32, i32, i32)>) {
    if dw <= 0 || dh <= 0 || img.w == 0 || img.h == 0 { return; }
    if img.px.len() < img.w * img.h { return; }
    let (px0, py0, pw, ph) = canvas.phys_rect(dx, dy, dw, dh);
    if pw <= 0 || ph <= 0 { return; }
    let cw = canvas.phys_w as i32;
    let chh = canvas.phys_h as i32;
    let (clip_x0, clip_y0, clip_x1, clip_y1) = match clip {
        Some((cx, cy, cw_l, ch_l)) => {
            let (cpx, cpy, cpw, cph) = canvas.phys_rect(cx, cy, cw_l, ch_l);
            (cpx.max(0), cpy.max(0), (cpx + cpw).min(cw), (cpy + cph).min(chh))
        }
        None => (0, 0, cw, chh),
    };
    if clip_x1 <= clip_x0 || clip_y1 <= clip_y0 { return; }
    // 物理目标尺寸与源图一致时直接 1:1 拷贝（scale=1 的常规路径）
    if pw as usize == img.w && ph as usize == img.h {
        for yy in 0..ph {
            let py = py0 + yy;
            if py < clip_y0 || py >= clip_y1 { continue; }
            let x_start = px0.max(clip_x0);
            let x_end = (px0 + pw).min(clip_x1);
            if x_end <= x_start { continue; }
            let cols = (x_end - x_start) as usize;
            let sx0 = (x_start - px0) as usize;
            let src_off = yy as usize * img.w + sx0;
            let dst_off = py as usize * canvas.phys_w + x_start as usize;
            if invert {
                for i in 0..cols { canvas.buf[dst_off + i] = 255 - img.px[src_off + i]; }
            } else {
                canvas.buf[dst_off..dst_off + cols].copy_from_slice(&img.px[src_off..src_off + cols]);
            }
        }
        return;
    }
    let iw = img.w;
    let mut xs: Vec<(usize, usize, u32)> = Vec::with_capacity(pw as usize);
    for xx in 0..pw {
        let sx = ((xx as f32 + 0.5) * iw as f32 / pw as f32 - 0.5).clamp(0.0, (iw - 1) as f32);
        let x0 = sx.floor() as usize;
        let x1 = (x0 + 1).min(iw - 1);
        let wx = ((sx - x0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
        xs.push((x0, x1, wx));
    }
    let xx_start = (clip_x0 - px0).max(0).min(pw);
    let xx_end = (clip_x1 - px0).max(0).min(pw);
    if xx_end <= xx_start { return; }
    for yy in 0..ph {
        let py = py0 + yy;
        if py < clip_y0 || py >= clip_y1 { continue; }
        let sy = ((yy as f32 + 0.5) * img.h as f32 / ph as f32 - 0.5).clamp(0.0, (img.h - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(img.h - 1);
        let wy = ((sy - y0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
        let wy0 = 256 - wy;
        let r0 = y0 * iw; let r1 = y1 * iw;
        let row = py as usize * canvas.phys_w;
        for xx in xx_start..xx_end {
            let px = px0 + xx;
            let (x0, x1, wx) = xs[xx as usize];
            let wx0 = 256 - wx;
            let p00 = img.px[r0 + x0] as u32; let p10 = img.px[r0 + x1] as u32;
            let p01 = img.px[r1 + x0] as u32; let p11 = img.px[r1 + x1] as u32;
            let top = (p00 * wx0 + p10 * wx + 128) >> 8;
            let bot = (p01 * wx0 + p11 * wx + 128) >> 8;
            let v = ((top * wy0 + bot * wy + 128) >> 8) as u8;
            canvas.buf[row + px as usize] = if invert { 255 - v } else { v };
        }
    }
}

/// 已缩放到目标尺寸的图片做 1:1 拷贝（仅裁边），用于正文图片缩放缓存。
pub fn blit_copy(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, invert: bool) {
    if img.w == 0 || img.h == 0 || img.px.len() < img.w * img.h { return; }
    blit_scaled(canvas, img, dx, dy, img.w as i32, img.h as i32, invert);
}

/// 已缩放图片在指定逻辑裁剪矩形内做 1:1 拷贝，用于横屏双页并排时隔离两页视口。
pub fn blit_copy_clip(canvas: &mut Canvas, img: &GrayImage, dx: i32, dy: i32, invert: bool, clip: (i32, i32, i32, i32)) {
    if img.w == 0 || img.h == 0 || img.px.len() < img.w * img.h { return; }
    blit_scaled_clip(canvas, img, dx, dy, img.w as i32, img.h as i32, invert, clip);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_roundtrip_and_marker() {
        let img = GrayImage::new(2, 2, vec![0, 85, 170, 255]);
        let raw = img.encode_raw();
        let back = GrayImage::decode_raw(&raw).unwrap();
        assert_eq!((back.w, back.h, back.px.clone()), (2, 2, vec![0, 85, 170, 255]));
        let m = image_marker("abc123", 640, 480);
        let info = parse_marker(&m).unwrap();
        assert_eq!(info.hash, "abc123");
        assert_eq!((info.w, info.h), (640, 480));
        assert!(parse_marker("普通文本").is_none());
    }

    #[test]
    fn cover_crop_preserves_aspect_and_never_exceeds_source() {
        // 600×800 封面放入 272×420 卡片：源裁剪区必须保持 272:420，且不能超过原图
        let (sw, sh) = cover_source_size(600, 800, 272, 420);
        assert!(sw <= 600.0 + 0.01 && sh <= 800.0 + 0.01, "sw={} sh={}", sw, sh);
        assert!((sw / sh - 272.0 / 420.0).abs() < 0.001, "sw={} sh={}", sw, sh);
        // 宽图放入竖卡：应裁左右而不是把原图当源区域放大
        let (sw2, sh2) = cover_source_size(1200, 600, 272, 420);
        assert!((sw2 / sh2 - 272.0 / 420.0).abs() < 0.001, "sw2={} sh2={}", sw2, sh2);
        assert!(sw2 <= 1200.0 && sh2 <= 600.0);
    }

    #[test]
    fn rounded_clip_masks_cover_corners() {
        // 圆角矩形外角 sdf > 0，中心为负；确保封面填充能识别四角并裁切
        let r = 12.0;
        assert!(round_box_sdf(0.5, 0.5, 0.0, 0.0, 100.0, 160.0, r) > 0.0);
        assert!(round_box_sdf(50.0, 80.0, 0.0, 0.0, 100.0, 160.0, r) < 0.0);
        assert!(round_box_sdf(0.5, 80.0, 0.0, 0.0, 100.0, 160.0, r) < 0.0);
        assert!(round_box_sdf(99.5, 0.5, 0.0, 0.0, 100.0, 160.0, r) > 0.0);
    }

    #[test]
    fn blit_fill_and_copy_render_expected() {
        let mut c = crate::draw::Canvas::new();
        let img = GrayImage::new(2, 2, vec![0, 255, 0, 255]);
        blit_fill(&mut c, &img, 10, 10, 20, 20, 4, false);
        // 方图无裁切：左右边缘接近原图列值，圆角外保持白底
        assert!(c.buf[20 * 1272 + 10] < 40);
        assert!(c.buf[20 * 1272 + 29] > 215);
        assert_eq!(c.buf[10 * 1272 + 10], 255);
        // 1:1 拷贝：负偏移裁边 + 反色
        let mut c2 = crate::draw::Canvas::new();
        let img2 = GrayImage::new(2, 2, vec![10, 20, 30, 40]);
        blit_copy(&mut c2, &img2, -1, -1, true);
        assert_eq!(c2.buf[0], 255 - 40);
        assert_eq!(c2.buf[1272 + 1], 255);
    }

    #[test]
    fn resize_bilinear_preserves_solid_color() {
        let img = GrayImage::new(2, 2, vec![77u8; 4]);
        let r = img.resize_bilinear(5, 3);
        assert_eq!((r.w, r.h), (5, 3));
        assert!(r.px.iter().all(|&v| v == 77), "solid color should stay 77: {:?}", r.px);
        let same = img.resize_bilinear(2, 2);
        assert_eq!(same.px, img.px);
    }

    #[test]
    fn image_layout_caps_height_and_slots() {
        let (dw, dh, slots) = image_layout(1000, 2000, 1000, 2000.0, 72);
        assert!(dh <= 1240 && dh >= 72);
        // 高度封顶时宽度必须等比缩小，不能把竖图压扁/拉宽
        assert!((dw as f32 / dh as f32 - 0.5).abs() < 0.02, "dw={} dh={}", dw, dh);
        assert_eq!(slots, ((dh as f32 / 72.0).ceil()) as usize);
        // 小图保持原始尺寸，不放大铺满版心
        let (sw, sh, _) = image_layout(240, 240, 1000, 2000.0, 72);
        assert_eq!((sw, sh), (240, 240));
        // 宽图限制在版心宽度
        let (lw, _lh, _) = image_layout(1600, 800, 1000, 2000.0, 72);
        assert_eq!(lw, 1000);
    }

    #[test]
    fn cover_enhance_stretches_levels_and_quantizes_16() {
        // 低对比渐变 40..120：自动色阶后应拉开到接近全动态范围，且全部落在 16 级网格上
        let (pw, ph) = (64usize, 64usize);
        let mut v = vec![0u8; pw * ph];
        for y in 0..ph {
            for x in 0..pw {
                v[y * pw + x] = (40.0 + x as f32 / pw as f32 * 80.0) as u8;
            }
        }
        enhance_cover(&mut v, pw, ph, 1.0);
        let mn = *v.iter().min().unwrap();
        let mx = *v.iter().max().unwrap();
        assert!(mn <= 17 && mx >= 238, "mn={} mx={}", mn, mx);
        assert!(v.iter().all(|&x| x % 17 == 0), "cover pixels must stay on the 16-level grid");
    }

    #[test]
    fn cover_enhance_keeps_white_clean() {
        let mut v = vec![255u8; 64 * 64];
        enhance_cover(&mut v, 64, 64, 1.0);
        assert!(v.iter().all(|&x| x == 255));
    }
}
