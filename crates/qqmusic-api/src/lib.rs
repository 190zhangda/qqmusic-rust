//! QQ 音乐协议与登录实现（纯 Rust，不依赖 WebView）。
//!
//! 覆盖扫码登录（MQTT over WebSocket）、搜索、歌单、播放地址（含加密音质 ekey）与歌词。

mod account;
mod client;
mod error;
mod login;
mod models;
mod signing;

pub use account::{
    new_client_guid, run_qr_login, CredentialError, CredentialSession, LoginEvent, QqCredential,
};
pub use client::{CdnCache, ProtocolClient};
pub use error::{LoginError, LoginResult};
pub use models::{
    LyricResult, PlaybackOption, Playlist, PlaylistId, PlaylistPage, Quality, RadarTrackPage,
    SearchAlbum, SearchArtist, SearchPage, SearchResults, Track, UserProfile,
};

/// 是否是明确的登录凭据失效错误。
pub fn is_credential_rejected(error: &anyhow::Error) -> bool {
    account::is_credential_rejected(error)
}
