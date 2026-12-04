//! 封面图片加载器：带内存缓存、并发去重与磁盘缓存。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use egui::{ColorImage, TextureHandle, TextureOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverSize {
    /// 32px，用于列表行。
    Tiny,
    /// 96px，用于卡片。
    Small,
    /// 300px，用于播放栏与大图。
    Large,
}

impl CoverSize {
    fn pixels(self) -> usize {
        match self {
            Self::Tiny => 32,
            Self::Small => 96,
            Self::Large => 300,
        }
    }
}

pub struct CoverLoader {
    ctx: egui::Context,
    cache: Arc<Mutex<HashMap<(String, CoverSize), Option<TextureHandle>>>>,
    inflight: Arc<Mutex<HashMap<(String, CoverSize), ()>>>,
    tx: Sender<((String, CoverSize), Option<ColorImage>)>,
    rx: Receiver<((String, CoverSize), Option<ColorImage>)>,
    disk_dir: PathBuf,
}

impl CoverLoader {
    pub fn new(ctx: egui::Context, disk_dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = std::fs::create_dir_all(&disk_dir);
        Self {
            ctx,
            cache: Arc::new(Mutex::new(HashMap::new())),
            inflight: Arc::new(Mutex::new(HashMap::new())),
            tx,
            rx,
            disk_dir,
        }
    }

    /// 取纹理；未命中时返回 None 并在后台加载。
    pub fn get(&self, url: &str, size: CoverSize) -> Option<TextureHandle> {
        let key = (url.to_owned(), size);
        if let Ok(cache) = self.cache.lock() {
            if let Some(hit) = cache.get(&key) {
                return hit.clone();
            }
        }
        let mut start = false;
        if let Ok(mut inflight) = self.inflight.lock() {
            if inflight.insert(key.clone(), ()).is_none() {
                start = true;
            }
        }
        if start {
            let tx = self.tx.clone();
            let disk_dir = self.disk_dir.clone();
            let url_owned = url.to_owned();
            std::thread::spawn(move || {
                let image = load_image(&url_owned, &disk_dir, size).map(|(w, h, pixels)| {
                    let (w, h, pixels) = crate::net::scale_rgba(w, h, &pixels, size.pixels());
                    ColorImage::from_rgba_unmultiplied([w, h], &pixels)
                });
                let _ = tx.send(((url_owned, size), image));
            });
        }
        None
    }

    /// 每帧调用：把已完成的后台加载转成纹理。
    pub fn poll(&self) {
        while let Ok((key, image)) = self.rx.try_recv() {
            let texture = image.map(|image| {
                self.ctx.load_texture(
                    format!("cover-{}", key.0),
                    image,
                    TextureOptions::LINEAR,
                )
            });
            if let Ok(mut inflight) = self.inflight.lock() {
                inflight.remove(&key);
            }
            if let Ok(mut cache) = self.cache.lock() {
                // 简单容量控制，避免无限增长。
                if cache.len() > 512 {
                    cache.retain(|_, value| value.is_none());
                }
                cache.insert(key, texture);
            }
        }
    }
}

fn load_image(url: &str, disk_dir: &PathBuf, size: CoverSize) -> Option<(usize, usize, Vec<u8>)> {
    let file = disk_dir.join(format!("{}-{}.img", cover_hash(url), size.pixels()));
    if let Ok(bytes) = std::fs::read(&file) {
        if let Ok(decoded) = crate::net::decode_rgba(&bytes) {
            return Some(decoded);
        }
    }
    let bytes = crate::net::fetch_image_bytes(url).ok()?;
    let _ = std::fs::write(&file, &bytes);
    crate::net::decode_rgba(&bytes).ok()
}

/// FNV-1a，用于生成稳定的磁盘文件名。
fn cover_hash(value: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}
