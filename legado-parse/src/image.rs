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

pub fn decode_bytes(bytes: &[u8]) -> Option<GrayImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 { return None; }
    let mut px = Vec::with_capacity((w * h) as usize);
    for p in rgba.pixels() {
        let [r, g, b, a] = p.0;
        // 标准亮度（0.299R + 0.587G + 0.114B）
        let luma = (77u32 * r as u32 + 150u32 * g as u32 + 29u32 * b as u32 + 128) >> 8;
        // 透明像素合成到白底：PNG/WebP 的透明区域不能变黑
        let v = if a == 255 { luma } else { (luma * a as u32 + 255u32 * (255u32 - a as u32) + 127) / 255 };
        px.push(v.clamp(0, 255) as u8);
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
