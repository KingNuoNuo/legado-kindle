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

/// 正文图片缓存：key -> Some((hash, 宽, 高)) 表示已解码；None 表示已尝试但失败/缺失，
/// 后续同一 key 直接跳过，不再重复读压缩包、解压或解码（整本常反复引用同一张 logo/插图）。
pub type ImageSeen = std::collections::HashMap<String, Option<(String, usize, usize)>>;

/// 解码一张正文图片、限制在 1080×1600 内并按内容去重。
/// 同一 key 重复出现时直接复用已有 hash 与尺寸；无法解码返回 None。
/// 成功时把灰度原始字节追加进 images，返回 (hash, 宽, 高)。
pub fn add_body_image(
    images: &mut Vec<(String, Vec<u8>)>,
    seen: &mut ImageSeen,
    key: String,
    raw: &[u8],
) -> Option<(String, usize, usize)> {
    if let Some(v) = seen.get(&key) { return v.clone(); }
    let Some(img) = decode_bytes(raw) else {
        seen.insert(key, None);
        return None;
    };
    let img = img.resize_fit(1080, 1600);
    let hash = fnv_hex(&format!("{}:{}:{}:{}", key, raw.len(), img.w, img.h));
    images.push((hash.clone(), img.encode_raw()));
    let v = (hash, img.w, img.h);
    seen.insert(key, Some(v.clone()));
    Some(v)
}

pub fn decode_bytes(bytes: &[u8]) -> Option<GrayImage> {
    use legado_ipc::image::{linear_to_srgb, srgb_linear_lut};
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 { return None; }
    let lin = srgb_linear_lut();
    let mut px = Vec::with_capacity((w * h) as usize);
    for p in rgba.pixels() {
        let [r, g, b, a] = p.0;
        // 线性光下的 Rec.709 亮度：彩色封面（尤其是饱和色标题）转灰度后明暗更接近人眼观感，
        // 不会像直接在 sRGB 空间加权那样把亮色压暗、丢掉与底色的反差。
        let mut y = 0.2126 * lin[r as usize] + 0.7152 * lin[g as usize] + 0.0722 * lin[b as usize];
        // 透明像素合成到白底：PNG/WebP 的透明区域不能变黑
        if a != 255 { let af = a as f32 / 255.0; y = y * af + (1.0 - af); }
        px.push(linear_to_srgb(y));
    }
    Some(GrayImage { w: w as usize, h: h as usize, px })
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
