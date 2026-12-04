//! 网络辅助：封面图下载与二维码渲染。

use std::time::Duration;

use anyhow::{Context as _, Result};

/// 下载图片并解码为 egui 纹理源数据。
pub fn fetch_image_bytes(url: &str) -> Result<Vec<u8>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) qqmusic-rust")
        .build()?;
    let bytes = client
        .get(url)
        .header("Referer", "https://y.qq.com/")
        .send()
        .context("封面请求失败")?
        .error_for_status()
        .context("封面请求被拒绝")?
        .bytes()
        .context("读取封面数据失败")?;
    Ok(bytes.to_vec())
}

/// 把 PNG 字节解码成 RGBA 图像。
pub fn decode_rgba(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let image = image::load_from_memory(bytes).context("无法解码图片")?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok((width as usize, height as usize, rgba.into_raw()))
}

/// 把二维码 PNG 放大到指定尺寸（最近邻，保持锐利）。
pub fn scale_rgba(
    width: usize,
    height: usize,
    pixels: &[u8],
    target: usize,
) -> (usize, usize, Vec<u8>) {
    if width == 0 || height == 0 {
        return (1, 1, vec![255, 255, 255, 255]);
    }
    let mut out = vec![0u8; target * target * 4];
    for y in 0..target {
        let source_y = y * height / target;
        for x in 0..target {
            let source_x = x * width / target;
            let source_index = (source_y * width + source_x) * 4;
            let target_index = (y * target + x) * 4;
            out[target_index..target_index + 4]
                .copy_from_slice(&pixels[source_index..source_index + 4]);
        }
    }
    (target, target, out)
}
