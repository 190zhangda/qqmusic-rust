use serde::{Deserialize, Serialize};

/// 歌词结果。
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct LyricResult {
    pub id: String,
    pub lyric: String,
    pub trans_lyric: Option<String>,
    pub roma_lyric: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserProfile {
    pub id: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaylistId {
    Liked,
    /// 专属雷达：按用户口味持续生成的推荐流，分页以页码而非偏移量推进。
    Radar,
    Created { tid: u64, dir_id: u64 },
    Favorite { diss_id: u64 },
    Recommended { diss_id: u64 },
    Artist { mid: String },
    Album { mid: String },
    Chart { top_id: u64, period: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playlist {
    pub id: PlaylistId,
    pub title: String,
    pub cover_url: Option<String>,
    pub description: String,
    pub owner: String,
    pub owner_avatar_url: Option<String>,
    pub track_count: u64,
}

impl Playlist {
    pub fn liked() -> Self {
        Self {
            id: PlaylistId::Liked,
            title: "我喜欢的音乐".to_owned(),
            cover_url: None,
            description: "QQ 音乐中已收藏的歌曲".to_owned(),
            owner: String::new(),
            owner_avatar_url: None,
            track_count: 0,
        }
    }

    pub fn radar() -> Self {
        Self {
            id: PlaylistId::Radar,
            title: "专属雷达".to_owned(),
            cover_url: None,
            description: "根据你的听歌口味持续更新".to_owned(),
            owner: "QQ 音乐".to_owned(),
            owner_avatar_url: None,
            track_count: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlaylistPage {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
    pub total: u64,
    pub has_more: bool,
    pub next_offset: u64,
}

/// 专属雷达一页推荐歌曲。
#[derive(Clone, Debug)]
pub struct RadarTrackPage {
    pub tracks: Vec<Track>,
    pub has_more: bool,
    pub next_page: u64,
}

#[derive(Clone, Debug)]
pub struct SearchPage<T> {
    pub items: Vec<T>,
    pub has_more: bool,
    pub next_offset: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SearchArtist {
    pub mid: String,
    pub name: String,
    pub cover_url: Option<String>,
}

impl SearchArtist {
    pub fn into_playlist(self) -> Playlist {
        Playlist {
            id: PlaylistId::Artist { mid: self.mid },
            title: self.name,
            cover_url: self.cover_url,
            description: String::new(),
            owner: "歌手".to_owned(),
            owner_avatar_url: None,
            track_count: 0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SearchAlbum {
    pub mid: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub artist: String,
}

impl SearchAlbum {
    pub fn into_playlist(self) -> Playlist {
        Playlist {
            id: PlaylistId::Album { mid: self.mid },
            title: self.title,
            cover_url: self.cover_url,
            description: String::new(),
            owner: self.artist,
            owner_avatar_url: None,
            track_count: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub songs: SearchPage<Track>,
    pub artists: SearchPage<SearchArtist>,
    pub albums: SearchPage<SearchAlbum>,
    pub playlists: SearchPage<Playlist>,
}

impl<T> Default for SearchPage<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            has_more: false,
            next_offset: 0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Track {
    pub song_id: Option<u64>,
    #[serde(default)]
    pub song_type: u64,
    pub mid: String,
    pub media_mid: Option<String>,
    pub standard_size_bytes: Option<u64>,
    pub high_size_bytes: Option<u64>,
    pub lossless_size_bytes: Option<u64>,
    pub hi_res_size_bytes: Option<u64>,
    pub atmos_stereo_size_bytes: Option<u64>,
    pub atmos_surround_size_bytes: Option<u64>,
    pub master_size_bytes: Option<u64>,
    pub title: String,
    pub artists: String,
    #[serde(default)]
    pub artist_details: Vec<SearchArtist>,
    pub album: String,
    pub album_mid: String,
    pub cover_url: Option<String>,
    pub duration_seconds: u64,
}

impl Track {
    pub fn metadata_allows_quality(&self, quality: Quality) -> bool {
        let size = match quality {
            Quality::Standard => self.standard_size_bytes,
            Quality::High => self.high_size_bytes,
            Quality::Lossless => self.lossless_size_bytes,
            Quality::HiRes => self.hi_res_size_bytes,
            Quality::AtmosStereo => self.atmos_stereo_size_bytes,
            Quality::AtmosSurround => self.atmos_surround_size_bytes,
            Quality::Master => self.master_size_bytes,
        };
        size != Some(0)
    }

    pub fn duration_label(&self) -> String {
        format!(
            "{:02}:{:02}",
            self.duration_seconds / 60,
            self.duration_seconds % 60
        )
    }
}

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    #[default]
    Standard,
    High,
    Lossless,
    HiRes,
    AtmosStereo,
    AtmosSurround,
    Master,
}

impl Quality {
    pub const ALL: [Self; 7] = [
        Self::Standard,
        Self::High,
        Self::Lossless,
        Self::HiRes,
        Self::AtmosStereo,
        Self::AtmosSurround,
        Self::Master,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "标准品质",
            Self::High => "HQ 高品质",
            Self::Lossless => "SQ 无损品质",
            Self::HiRes => "Hi-Res 无损品质",
            Self::AtmosStereo => "臻品音质",
            Self::AtmosSurround => "臻品全景声",
            Self::Master => "臻品母带",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Standard => "标准",
            Self::High => "HQ",
            Self::Lossless => "SQ",
            Self::HiRes => "Hi-Res",
            Self::AtmosStereo => "臻品音质",
            Self::AtmosSurround => "臻品全景声",
            Self::Master => "臻品母带",
        }
    }

    /// 从可用音质中按“最接近且不高于偏好”的顺序回退。
    pub fn fallback_order(available: &[Self], preferred: Self) -> Vec<Self> {
        let lower_end = available.partition_point(|quality| *quality <= preferred);
        if lower_end > 0 {
            return available[..lower_end].iter().rev().copied().collect();
        }
        available.iter().copied().next().into_iter().collect()
    }

    pub(crate) fn file_parts(self) -> (&'static str, &'static str) {
        match self {
            Self::Standard => ("M500", ".mp3"),
            Self::High => ("M800", ".mp3"),
            Self::Lossless => ("F000", ".flac"),
            Self::HiRes => ("RS01", ".flac"),
            Self::AtmosStereo => ("Q000", ".flac"),
            Self::AtmosSurround => ("Q001", ".flac"),
            Self::Master => ("AI00", ".flac"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlaybackOption {
    pub quality: Quality,
    pub url: String,
    pub fallback_urls: Vec<String>,
    pub encrypted: bool,
    pub ekey: Option<String>,
}

impl PlaybackOption {
    pub fn urls(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.url.as_str()).chain(self.fallback_urls.iter().map(String::as_str))
    }
}

#[cfg(test)]
mod tests {
    use super::Quality;

    #[test]
    fn quality_maps_to_expected_qq_file_type() {
        assert_eq!(Quality::Standard.file_parts(), ("M500", ".mp3"));
        assert_eq!(Quality::High.file_parts(), ("M800", ".mp3"));
        assert_eq!(Quality::Lossless.file_parts(), ("F000", ".flac"));
        assert_eq!(Quality::HiRes.file_parts(), ("RS01", ".flac"));
        assert_eq!(Quality::AtmosStereo.file_parts(), ("Q000", ".flac"));
        assert_eq!(Quality::AtmosSurround.file_parts(), ("Q001", ".flac"));
        assert_eq!(Quality::Master.file_parts(), ("AI00", ".flac"));
    }

    #[test]
    fn quality_fallback_prefers_the_closest_lower_tier() {
        assert!(Quality::ALL.is_sorted());
        let available = [Quality::Standard, Quality::High, Quality::Lossless];
        assert_eq!(
            Quality::fallback_order(&available, Quality::High)
                .into_iter()
                .next(),
            Some(Quality::High)
        );
        assert_eq!(
            Quality::fallback_order(&available, Quality::Master)
                .into_iter()
                .next(),
            Some(Quality::Lossless)
        );
        assert_eq!(
            Quality::fallback_order(&[Quality::Standard, Quality::Lossless], Quality::High)
                .into_iter()
                .next(),
            Some(Quality::Standard)
        );
        assert_eq!(
            Quality::fallback_order(&[], Quality::High)
                .into_iter()
                .next(),
            None
        );
    }
}
