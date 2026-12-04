//! 本地配置与登录态持久化。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::equalizer::EqPreset;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub quality: String,
    pub cache_dir: String,
    pub cache_limit_mb: u64,
    pub client_guid: String,
    pub ui_scale: f32,
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub eq_preamp_db: f32,
    pub eq_preset: EqPreset,
    pub volume: f32,
    pub show_lyrics_panel: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: "lossless".to_owned(),
            cache_dir: default_cache_dir().to_string_lossy().to_string(),
            cache_limit_mb: 4096,
            client_guid: qqmusic_api::new_client_guid(),
            ui_scale: 1.0,
            eq_enabled: false,
            eq_gains: [0.0; 10],
            eq_preamp_db: -3.0,
            eq_preset: EqPreset::Flat,
            volume: 0.8,
            show_lyrics_panel: true,
        }
    }
}

pub fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".to_owned())).join("QQMusicRust")
}

pub fn cover_cache_dir() -> PathBuf {
    config_dir().join("covers")
}

fn default_cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_owned()))
        .join("QQMusicRust")
        .join("cache")
}

impl Settings {
    fn path() -> PathBuf {
        config_dir().join("settings.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), text);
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
