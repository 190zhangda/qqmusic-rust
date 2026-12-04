//! 曲目缓存路径与缓存索引。

use std::path::{Path, PathBuf};

use qqmusic_api::{Quality, Track};

/// 缓存文件名：音质 + 歌曲 mid，便于定位与清理。
pub fn cache_path(cache_dir: &Path, track: &Track, quality: Quality) -> PathBuf {
    let key = format!("{}-{}", quality_key(quality), sanitize(&track.mid));
    cache_dir.join(format!("{key}.audio"))
}

pub fn quality_key(quality: Quality) -> &'static str {
    match quality {
        Quality::Standard => "standard",
        Quality::High => "high",
        Quality::Lossless => "lossless",
        Quality::HiRes => "hires",
        Quality::AtmosStereo => "atmos-stereo",
        Quality::AtmosSurround => "atmos-surround",
        Quality::Master => "master",
    }
}

pub fn parse_quality(value: &str) -> Quality {
    match value {
        "standard" => Quality::Standard,
        "high" => Quality::High,
        "hires" => Quality::HiRes,
        "atmos-stereo" => Quality::AtmosStereo,
        "atmos-surround" => Quality::AtmosSurround,
        "master" => Quality::Master,
        _ => Quality::Lossless,
    }
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// 缓存目录大小（字节）。
pub fn cache_size_bytes(dir: &Path) -> u64 {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return 0;
    };
    read_dir
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

pub fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / MB / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / MB)
    }
}
