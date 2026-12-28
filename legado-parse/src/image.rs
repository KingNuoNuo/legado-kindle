//! 图片解码（依赖 image crate）与 legado-ipc 共享图片类型的再导出。
pub use legado_ipc::image::{image_layout, image_marker, parse_marker, GrayImage, MarkerInfo, IMG_MARK_END, IMG_MARK_START};

/// 将灰度图编码为 PNG（Web 封面接口 / worker 图片输出使用）。
pub fn encode_png(img: &GrayImage) -> Option<Vec<u8>> {
    use image::ImageEncoder as _;
    let mut out: Vec<u8> = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&img.px, img.w as u32, img.h as u32, image::ExtendedColorType::L8)
        .ok()?;
    Some(out)
}

fn fnv_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}

/// 正文图片缓存文件名（16 位 hash）：与 add_body_image 使用同一公式，
/// 懒加载导入时只读图片头拿到宽高也能算出同样的 hash。
pub fn body_image_hash(key: &str, raw_len: usize, w: usize, h: usize) -> String {
    fnv_hex(&format!("{}:{}:{}:{}", key, raw_len, w, h))
}

/// 只读图片头解析原始宽高（不解码像素）；用于导入时只建图片索引、不抽图。
pub fn image_dims(raw: &[u8]) -> Option<(usize, usize)> {
    let reader = image::ImageReader::new(std::io::Cursor::new(raw)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 { None } else { Some((w as usize, h as usize)) }
}

/// 正文图片缓存：key -> Some((hash, 宽, 高)) 表示已解码；None 表示已尝试但失败/缺失，
/// 后续同一 key 直接跳过，不再重复读压缩包、解压或解码（整本常反复引用同一张 logo/插图）。
pub type ImageSeen = std::collections::HashMap<String, Option<(String, usize, usize)>>;

/// 解码一张正文图片、限制在 1080×1600 内并按 key 去重。
/// 同一 key 重复出现时直接复用已有 hash 与尺寸；无法解码返回 None。
/// 首次成功返回 (hash, 宽, 高, Some(YDR1 raw))，命中缓存返回 (hash, 宽, 高, None)。
pub fn add_body_image(
    seen: &mut ImageSeen,
    key: String,
    raw: &[u8],
) -> Option<(String, usize, usize, Option<Vec<u8>>)> {
    if let Some(v) = seen.get(&key) { return v.clone().map(|(h, w, ht)| (h, w, ht, None)); }
    let Some(img) = decode_bytes(raw) else {
        seen.insert(key, None);
        return None;
    };
    let img = img.resize_fit(1080, 1600);
    let hash = body_image_hash(&key, raw.len(), img.w, img.h);
    let data = img.encode_raw();
    let v = (hash.clone(), img.w, img.h);
    seen.insert(key, Some(v.clone()));
    Some((hash, img.w, img.h, Some(data)))
}

/// 灰度转换用的整数查找表：线性光 Rec.709 亮度（16 位定点）+ 线性→sRGB 反查表。
/// 每像素只做三次查表、一次加法和一次反查，避免在慢 CPU / 软件浮点环境里逐像素算 f32。
struct LumaTables {
    r: [u32; 256],
    g: [u32; 256],
    b: [u32; 256],
    inv: Vec<u8>,
}

fn luma_tables() -> &'static LumaTables {
    use legado_ipc::image::{linear_to_srgb, srgb_linear_lut};
    static T: std::sync::OnceLock<LumaTables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let lin = srgb_linear_lut();
        let mut r = [0u32; 256];
        let mut g = [0u32; 256];
        let mut b = [0u32; 256];
        for i in 0..256 {
            r[i] = (0.2126 * lin[i] * 65535.0).round() as u32;
            g[i] = (0.7152 * lin[i] * 65535.0).round() as u32;
            b[i] = (0.0722 * lin[i] * 65535.0).round() as u32;
        }
        let mut inv = vec![0u8; 65536];
        for (i, slot) in inv.iter_mut().enumerate() {
            *slot = linear_to_srgb(i as f32 / 65535.0);
        }
        LumaTables { r, g, b, inv }
    })
}

#[inline]
fn luma_index(t: &LumaTables, r: u8, g: u8, b: u8) -> usize {
    ((t.r[r as usize] + t.g[g as usize] + t.b[b as usize]) as usize).min(65535)
}

#[inline]
fn blend_white(y: usize, a: u8) -> usize {
    if a == 255 { y } else {
        let a = a as usize;
        // 透明像素合成到白底：PNG/WebP 的透明区域不能变黑
        ((y * a + 65535 * (255 - a)) / 255).min(65535)
    }
}

pub fn decode_bytes(bytes: &[u8]) -> Option<GrayImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let t = luma_tables();
    match img {
        image::DynamicImage::ImageLuma8(g) => {
            let (w, h) = g.dimensions();
            if w == 0 || h == 0 { return None; }
            Some(GrayImage { w: w as usize, h: h as usize, px: g.into_raw() })
        }
        image::DynamicImage::ImageLumaA8(la) => {
            let (w, h) = la.dimensions();
            if w == 0 || h == 0 { return None; }
            let raw = la.into_raw();
            let mut px = Vec::with_capacity((w * h) as usize);
            for c in raw.chunks_exact(2) {
                let y = blend_white(luma_index(t, c[0], c[0], c[0]), c[1]);
                px.push(t.inv[y]);
            }
            Some(GrayImage { w: w as usize, h: h as usize, px })
        }
        image::DynamicImage::ImageRgb8(rgb) => {
            let (w, h) = rgb.dimensions();
            if w == 0 || h == 0 { return None; }
            let raw = rgb.into_raw();
            let mut px = Vec::with_capacity((w * h) as usize);
            for c in raw.chunks_exact(3) {
                px.push(t.inv[luma_index(t, c[0], c[1], c[2])]);
            }
            Some(GrayImage { w: w as usize, h: h as usize, px })
        }
        image::DynamicImage::ImageRgba8(rgba) => {
            let (w, h) = rgba.dimensions();
            if w == 0 || h == 0 { return None; }
            let raw = rgba.into_raw();
            let mut px = Vec::with_capacity((w * h) as usize);
            for c in raw.chunks_exact(4) {
                let y = blend_white(luma_index(t, c[0], c[1], c[2]), c[3]);
                px.push(t.inv[y]);
            }
            Some(GrayImage { w: w as usize, h: h as usize, px })
        }
        other => {
            let rgba = other.to_rgba8();
            let (w, h) = rgba.dimensions();
            if w == 0 || h == 0 { return None; }
            let raw = rgba.into_raw();
            let mut px = Vec::with_capacity((w * h) as usize);
            for c in raw.chunks_exact(4) {
                let y = blend_white(luma_index(t, c[0], c[1], c[2]), c[3]);
                px.push(t.inv[y]);
            }
            Some(GrayImage { w: w as usize, h: h as usize, px })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_encode_decode_round_trip() {
        let img = GrayImage::new(4, 6, vec![128; 24]);
        let png = encode_png(&img).expect("encode png");
        let back = decode_bytes(&png).expect("decode png");
        assert_eq!((back.w, back.h), (4, 6));
        assert!(back.px.iter().all(|&v| v == 128));
    }
}
