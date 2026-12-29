//! 灰度图片与图片标记（解析库、worker 与主程序共用）。
use std::sync::OnceLock;

pub const IMG_MARK_START: char = '\u{FFFC}';

/// 正文图片缓存配额：每本 128MB，全库 512MB；超限按 mtime（访问时间）LRU 淘汰。
pub const BOOK_IMAGE_CACHE_CAP_BYTES: u64 = 128 * 1024 * 1024;
pub const GLOBAL_IMAGE_CACHE_CAP_BYTES: u64 = 512 * 1024 * 1024;
/// PDF 单页渲染单边像素硬上限（引擎渲染与 UI 重渲染请求共用）
pub const PDF_RENDER_MAX_SIDE: u32 = 2400;

/// sRGB 8 位值 → 线性光强度（0.0–1.0）查找表。灰度缩放与彩色转灰度都在线性光下计算，
/// 避免直接在 sRGB 空间平均导致的暗部发闷、亮部发灰。
pub fn srgb_linear_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0f32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *slot = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        t
    })
}

/// 线性光强度 → sRGB 8 位值（4097 级查找表，误差 < 1 级）。
pub fn linear_to_srgb(y: f32) -> u8 {
    static LUT: OnceLock<[u8; 4097]> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut t = [0u8; 4097];
        for (i, slot) in t.iter_mut().enumerate() {
            let c = i as f32 / 4096.0;
            let s = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
            *slot = (s * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    });
    let idx = (y.clamp(0.0, 1.0) * 4096.0).round() as usize;
    lut[idx]
}
pub const IMG_MARK_END: char = '\u{FFFD}';
const RAW_MAGIC: &[u8; 4] = b"YDR1";

#[derive(Clone, Debug)]
pub struct GrayImage {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl GrayImage {
    pub fn new(w: usize, h: usize, px: Vec<u8>) -> Self {
        GrayImage { w, h, px }
    }

    pub fn encode_raw(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + self.px.len());
        out.extend_from_slice(RAW_MAGIC);
        out.extend_from_slice(&(self.w as u32).to_le_bytes());
        out.extend_from_slice(&(self.h as u32).to_le_bytes());
        out.extend_from_slice(&self.px);
        out
    }

    pub fn decode_raw(data: &[u8]) -> Option<Self> {
        if data.len() < 12 || &data[0..4] != RAW_MAGIC { return None; }
        let w = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
        let h = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
        if w == 0 || h == 0 || w.saturating_mul(h) > 24_000_000 { return None; }
        let px = &data[12..];
        if px.len() < w * h { return None; }
        Some(GrayImage { w, h, px: px[..w * h].to_vec() })
    }

    pub fn resize_fit(&self, max_w: usize, max_h: usize) -> Self {
        if self.w <= max_w && self.h <= max_h { return self.clone(); }
        let (nw, nh) = fit_dims(self.w, self.h, max_w, max_h);
        self.resize_area(nw, nh)
    }

    /// 面积平均缩放：缩小图片时按目标像素覆盖的源像素面积加权，避免点采样锯齿与细线丢失；
    /// 放大时回退整数双线性插值。
    pub fn resize_area(&self, nw: usize, nh: usize) -> Self {
        if nw == 0 || nh == 0 { return GrayImage::new(nw, nh, Vec::new()); }
        if self.w == nw && self.h == nh { return self.clone(); }
        if self.w == 0 || self.h == 0 || self.px.len() < self.w * self.h {
            return GrayImage::new(nw, nh, vec![255; nw * nh]);
        }
        if nw > self.w || nh > self.h { return self.resize_bilinear(nw, nh); }
        let taps = |len: usize, out_len: usize| -> Vec<Vec<(usize, f32)>> {
            let scale = len as f32 / out_len as f32;
            let mut res = Vec::with_capacity(out_len);
            for o in 0..out_len {
                let s0 = o as f32 * scale;
                let s1 = (o + 1) as f32 * scale;
                let i0 = (s0.floor() as usize).min(len - 1);
                let i1 = ((s1.ceil() as usize).saturating_sub(1)).min(len - 1);
                let mut v: Vec<(usize, f32)> = Vec::with_capacity(i1 - i0 + 2);
                let mut total = 0f32;
                for i in i0..=i1 {
                    let lo = s0.max(i as f32);
                    let hi = s1.min((i + 1) as f32);
                    if hi > lo { let w = hi - lo; v.push((i, w)); total += w; }
                }
                if total <= 0.0 { v.push((i0, 1.0)); total = 1.0; }
                for t in v.iter_mut() { t.1 /= total; }
                res.push(v);
            }
            res
        };
        let xt = taps(self.w, nw);
        let yt = taps(self.h, nh);
        let mut out = vec![255u8; nw * nh];
        for y in 0..nh {
            let yv = &yt[y];
            for x in 0..nw {
                let xv = &xt[x];
                let mut acc = 0f32;
                for &(sy, wy) in yv {
                    let row = sy * self.w;
                    for &(sx, wx) in xv {
                        acc += self.px[row + sx] as f32 * wx * wy;
                    }
                }
                out[y * nw + x] = acc.round().clamp(0.0, 255.0) as u8;
            }
        }
        GrayImage { w: nw, h: nh, px: out }
    }

    /// 整数权重双线性缩放（比逐像素 f32 采样快数倍），用于封面与正文图片缓存。
    pub fn resize_bilinear(&self, nw: usize, nh: usize) -> Self {
        if nw == 0 || nh == 0 { return GrayImage::new(nw, nh, Vec::new()); }
        if self.w == nw && self.h == nh { return self.clone(); }
        if self.w == 0 || self.h == 0 || self.px.len() < self.w * self.h {
            return GrayImage::new(nw, nh, vec![255; nw * nh]);
        }
        let sw = self.w; let sh = self.h;
        let mut xs: Vec<(usize, usize, u32)> = Vec::with_capacity(nw);
        for x in 0..nw {
            let sx = ((x as f32 + 0.5) * sw as f32 / nw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = ((sx - x0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
            xs.push((x0, x1, wx));
        }
        let mut out = vec![255u8; nw * nh];
        for y in 0..nh {
            let sy = ((y as f32 + 0.5) * sh as f32 / nh as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
            let y0 = sy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = ((sy - y0 as f32) * 256.0).round().clamp(0.0, 256.0) as u32;
            let wy0 = 256 - wy;
            let r0 = y0 * sw; let r1 = y1 * sw;
            let orow = y * nw;
            for x in 0..nw {
                let (x0, x1, wx) = xs[x];
                let wx0 = 256 - wx;
                let p00 = self.px[r0 + x0] as u32; let p10 = self.px[r0 + x1] as u32;
                let p01 = self.px[r1 + x0] as u32; let p11 = self.px[r1 + x1] as u32;
                let top = (p00 * wx0 + p10 * wx + 128) >> 8;
                let bot = (p01 * wx0 + p11 * wx + 128) >> 8;
                out[orow + x] = ((top * wy0 + bot * wy + 128) >> 8) as u8;
            }
        }
        GrayImage { w: nw, h: nh, px: out }
    }

    /// 像素域裁剪（x0/y0 为左上角源像素，w/h 为目标宽高）。越界自动收敛。
    pub fn crop(&self, x0: usize, y0: usize, w: usize, h: usize) -> GrayImage {
        let x0 = x0.min(self.w);
        let y0 = y0.min(self.h);
        let w = w.min(self.w.saturating_sub(x0));
        let h = h.min(self.h.saturating_sub(y0));
        if w == 0 || h == 0 || self.px.len() < self.w * self.h {
            return GrayImage::new(1, 1, vec![255]);
        }
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let src = (y0 + y) * self.w + x0;
            px.extend_from_slice(&self.px[src..src + w]);
        }
        GrayImage::new(w, h, px)
    }
}

/// 计算 resize_fit 后的目标尺寸（不分配像素）：懒加载时无需解码整张图即可生成同样的宽高标记。
pub fn fit_dims(w: usize, h: usize, max_w: usize, max_h: usize) -> (usize, usize) {
    if w <= max_w && h <= max_h { return (w.max(1), h.max(1)); }
    let sw = w.max(1); let sh = h.max(1);
    let scale = (max_w as f32 / sw as f32).min(max_h as f32 / sh as f32);
    (((sw as f32 * scale).round() as usize).clamp(1, max_w), ((sh as f32 * scale).round() as usize).clamp(1, max_h))
}

/// 生成图片标记段落文本（整段只含标记）。
pub fn image_marker(hash: &str, w: usize, h: usize) -> String {
    format!("{}{}:{}:{}{}", IMG_MARK_START, hash, w, h, IMG_MARK_END)
}

pub struct MarkerInfo<'a> {
    pub hash: &'a str,
    pub w: usize,
    pub h: usize,
}

/// 识别整行图片标记，返回 (hash, 宽, 高)。普通文本行返回 None。
pub fn parse_marker(line: &str) -> Option<MarkerInfo<'_>> {
    let s = line.trim();
    if !s.starts_with(IMG_MARK_START) || !s.ends_with(IMG_MARK_END) { return None; }
    let inner = &s[IMG_MARK_START.len_utf8()..s.len() - IMG_MARK_END.len_utf8()];
    let mut it = inner.split(':');
    let hash = it.next()?;
    let w: usize = it.next()?.parse().ok()?;
    let h: usize = it.next()?.parse().ok()?;
    if it.next().is_some() || hash.is_empty() || w == 0 || h == 0 { return None; }
    Some(MarkerInfo { hash, w, h })
}

/// 按版心宽度与页面可用高度计算图片显示尺寸与占用行数（分页和绘制必须一致）。
pub fn image_layout(w: usize, h: usize, max_w: i32, avail_h: f32, line_h: i32) -> (i32, i32, usize) {
    if w == 0 || h == 0 || max_w <= 0 || line_h <= 0 {
        return (0, 0, 1);
    }
    // 小图不放大；大图限制在版心宽度内，过高时等比缩小避免变形
    let mut dw = max_w.max(1).min(w as i32).max(1);
    let mut dh = (dw as f32 * h as f32 / w as f32).round() as i32;
    let max_dh = (avail_h * 0.62).round().max(line_h as f32 * 2.0) as i32;
    if dh > max_dh {
        let scale = max_dh as f32 / dh as f32;
        dw = ((dw as f32 * scale).round() as i32).max(1);
        dh = max_dh;
    }
    dh = dh.max((line_h / 2).max(1));
    let slots = ((dh as f32 / line_h as f32).ceil() as usize).max(1);
    (dw, dh, slots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_clamps_to_bounds() {
        let img = GrayImage::new(4, 3, (0..12).collect());
        let c = img.crop(1, 1, 2, 2);
        assert_eq!((c.w, c.h), (2, 2));
        assert_eq!(c.px, vec![5, 6, 9, 10]);
        let oob = img.crop(10, 10, 5, 5);
        assert_eq!((oob.w, oob.h), (1, 1));
        assert_eq!(oob.px, vec![255]);
    }

    #[test]
    fn srgb_linear_roundtrip_is_stable() {
        for v in [0u8, 1, 16, 64, 128, 200, 254, 255] {
            let back = linear_to_srgb(srgb_linear_lut()[v as usize]);
            assert!((back as i32 - v as i32).abs() <= 1, "v={} back={}", v, back);
        }
    }
}
