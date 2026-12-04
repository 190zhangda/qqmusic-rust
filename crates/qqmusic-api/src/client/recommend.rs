//! 专属雷达：按用户口味持续推荐的歌曲流。

use anyhow::{Context as _, Result};
use serde_json::json;

use super::library::parse_track;
use super::response::{bool_field, find_array_recursively};
use super::ProtocolClient;
use crate::{CredentialSession, RadarTrackPage, Track};

impl ProtocolClient {
    /// 加载专属雷达的一页推荐歌曲；页码从 1 开始。
    pub async fn radar_tracks(&self, credential: &CredentialSession, page: u64) -> Result<RadarTrackPage> {
        let page = page.max(1);
        let data = self
            .call(
                "music.recommend.TrackRelationServer",
                "GetRadarSong",
                json!({
                    "Page": page,
                    "ReqType": 0,
                    "FavSongs": [],
                    "EntranceSongs": [],
                }),
                credential,
                None,
            )
            .await
            .context("无法加载 QQ 音乐专属雷达")?;
        let tracks = recommendation_tracks(&data, &["VecSongs", "vecSongs"])
            .context("专属雷达数据格式发生了变化")?;
        Ok(RadarTrackPage {
            has_more: radar_has_more(&data, tracks.len()),
            tracks,
            next_page: page.saturating_add(1),
        })
    }
}

/// 服务端未明确告知是否还有下一页时，只要本页有歌就允许继续翻。
fn radar_has_more(data: &serde_json::Value, track_count: usize) -> bool {
    bool_field(data, &["HasMore", "hasMore", "has_more"]).unwrap_or(track_count > 0)
}

/// 推荐类接口把歌曲包在 `Track` / `track` 里，层级与大小写都不固定。
fn recommendation_tracks(data: &serde_json::Value, keys: &[&str]) -> Result<Vec<Track>> {
    let values = find_array_recursively(data, keys).context("推荐结果缺少歌曲列表")?;
    values.iter().map(parse_track).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_recommendation_track_envelopes() {
        let radar = recommendation_tracks(
            &json!({
                "VecSongs": [{
                    "Track": {
                        "mid": "radar-mid",
                        "title": "Radar Song",
                        "interval": 180
                    }
                }]
            }),
            &["VecSongs", "vecSongs"],
        )
        .unwrap();
        assert_eq!(radar[0].mid, "radar-mid");
        assert_eq!(radar[0].title, "Radar Song");
        assert_eq!(radar[0].duration_seconds, 180);
    }

    #[test]
    fn accepts_lowercase_key_and_flat_track() {
        let tracks = recommendation_tracks(
            &json!({
                "data": {
                    "vecSongs": [
                        { "mid": "flat-mid", "title": "Flat Song" }
                    ]
                }
            }),
            &["VecSongs", "vecSongs"],
        )
        .unwrap();
        assert_eq!(tracks[0].mid, "flat-mid");
    }

    #[test]
    fn rejects_missing_song_list() {
        assert!(recommendation_tracks(&json!({ "code": 0 }), &["VecSongs"]).is_err());
    }

    #[test]
    fn has_more_prefers_explicit_flag_over_track_count() {
        // 显式标记优先，即便本页有歌也尊重服务端说“没有下一页”。
        assert!(!radar_has_more(&json!({ "HasMore": false }), 20));
        assert!(radar_has_more(&json!({ "has_more": "1" }), 0));
        // 缺省时按本页是否有歌判断。
        assert!(radar_has_more(&json!({}), 10));
        assert!(!radar_has_more(&json!({}), 0));
    }
}
