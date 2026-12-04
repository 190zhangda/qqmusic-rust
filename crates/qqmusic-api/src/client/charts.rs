use anyhow::{Context as _, Result};
use serde_json::json;

use super::library::parse_track;
use super::response::find_array_recursively;
use super::ProtocolClient;
use crate::{CredentialSession, Playlist, PlaylistId, PlaylistPage};

impl ProtocolClient {
    /// 加载排行榜榜单歌曲。
    pub async fn chart_page(
        &self,
        credential: &CredentialSession,
        top_id: u64,
        period: &str,
        offset: u64,
        limit: u64,
    ) -> Result<PlaylistPage> {
        let limit = limit.clamp(1, 100);
        let data = self
            .call(
                "music.musichallSong.AlbumInfoServer",
                "GetTopListDetail",
                json!({
                    "topId": top_id,
                    "period": period,
                    "begin": offset,
                    "num": limit,
                }),
                credential,
                None,
            )
            .await
            .context("无法加载排行榜")?;

        let songs = find_array_recursively(&data, &["songInfoList", "songlist", "song_list"])
            .map(Vec::as_slice)
            .unwrap_or_default();
        let tracks = songs
            .iter()
            .map(parse_track)
            .collect::<Result<Vec<_>>>()
            .context("排行榜数据格式发生了变化")?;

        let total = tracks.len() as u64;
        let playlist = Playlist {
            id: PlaylistId::Chart {
                top_id,
                period: period.to_owned(),
            },
            title: format!("排行榜 {top_id}"),
            cover_url: None,
            description: String::new(),
            owner: "QQ 音乐".to_owned(),
            owner_avatar_url: None,
            track_count: total,
        };
        Ok(PlaylistPage {
            playlist,
            has_more: false,
            next_offset: offset.saturating_add(total),
            total,
            tracks,
        })
    }
}
