//! 本地配置与登录态持久化。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 音质偏好。
    pub quality: String,
    /// 缓存目录。
    pub cache_dir: String,
    /// 缓存上限（MiB），0 表示不限制。
    pub cache_limit_mb: u64,
    /// 设备标识，用于 QQ 音乐签名。
    pub client_guid: String,
    /// 界面缩放。
    pub ui_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: "lossless".to_owned(),
            cache_dir: default_cache_dir().to_string_lossy().to_string(),
            cache_limit_mb: 2048,
            client_guid: qqmusic_api::new_client_guid(),
            ui_scale: 1.0,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = dirs_config_base();
    base.join("QQMusicRust")
}

fn dirs_config_base() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata);
    }
    PathBuf::from(".")
}

fn default_cache_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("QQMusicRust").join("cache");
    }
    PathBuf::from("cache")
}

impl Settings {
    pub fn load() -> Self {
        let path = config_dir().join("settings.json");
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), text);
        }
    }

    pub fn credential_path() -> PathBuf {
        config_dir().join("credential.json")
    }

    pub fn load_credential() -> Option<qqmusic_api::QqCredential> {
        let text = std::fs::read_to_string(Self::credential_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save_credential(credential: &qqmusic_api::QqCredential) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string(credential) {
            let _ = std::fs::write(Self::credential_path(), text);
        }
    }

    pub fn clear_credential() {
        let _ = std::fs::remove_file(Self::credential_path());
    }
}
