use std::collections::HashSet;

use anyhow::{bail, Context as _, Result};
use reqwest::header::{COOKIE, REFERER};
use serde_json::{json, Value};

use super::response::{
    bool_field, bool_value, find_array_recursively, find_object_recursively, find_string_in_object,
    find_string_recursively, integer_array_field, integer_field, string_field,
};
use super::ProtocolClient;
use crate::account::is_credential_rejected;
use crate::signing::hash33;
use crate::{
    CredentialSession, Playlist, PlaylistId, PlaylistPage, QqCredential, SearchArtist, SearchPage,
    Track, UserProfile,
};

const PROFILE_URL: &str = "https://c6.y.qq.com/rsc/fcgi-bin/fcg_get_profile_homepage.fcg";

impl ProtocolClient {
    pub(crate) async fn ensure_encrypted_uin(
        &self,
        mut credential: QqCredential,
    ) -> Result<QqCredential> {
        if credential.encrypted_uin.trim().is_empty() {
            credential.encrypted_uin = self
                .fetch_encrypted_uin(&credential)
                .await
                .context("无法补全“我喜欢的音乐”所需的用户标识")?;
        }
        Ok(credential)
    }

    pub async fn logout(&self, credential: &QqCredential) -> Result<()> {
        self.call_with_credential(
            "music.login.LoginServer",
            "Logout",
            json!({}),
            credential,
            Some(json!({ "tmeLoginType": credential.login_type })),
        )
        .await
        .map(|_| ())
    }

    pub async fn user_profile(&self, credential: &CredentialSession) -> Result<UserProfile> {
        let current = credential.ensure_fresh().await?;
        let primary = match self
            .call_with_session(
                "music.UserInfo.userInfoServer",
                "GetLoginUserInfo",
                json!({}),
                credential,
                &current,
                None,
            )
            .await
        {
            Ok(profile) => Some(profile),
            Err(error) if is_credential_rejected(&error) => return Err(error),
            Err(_) => None,
        };
        // 是否请求旧资料接口沿用字段存在性判断；空白值在显示字段选择时处理。
        let primary_is_complete = primary.as_ref().is_some_and(|profile| {
            find_string_recursively(profile, &["nickname", "nick", "userName"]).is_some()
                && find_string_recursively(
                    profile,
                    &[
                        "avatarUrl",
                        "headurl",
                        "headUrl",
                        "headpic",
                        "headPic",
                        "logo",
                    ],
                )
                .is_some()
        });
        let legacy = if primary_is_complete {
            None
        } else {
            self.fetch_legacy_profile(&current).await.ok()
        };
        let profiles = [primary.as_ref(), legacy.as_ref()];

        let nickname = profiles
            .into_iter()
            .flatten()
            .find_map(|profile| {
                find_string_recursively(profile, &["nickname", "nick", "userName"])
                    .filter(|value| !value.trim().is_empty())
            })
            .unwrap_or_else(|| "QQ 音乐用户".to_owned());
        let avatar_url = profiles
            .into_iter()
            .flatten()
            .find_map(|profile| {
                find_string_recursively(
                    profile,
                    &[
                        "avatarUrl",
                        "headurl",
                        "headUrl",
                        "headpic",
                        "headPic",
                        "logo",
                    ],
                )
                .filter(|value| !value.trim().is_empty())
            })
            .map(force_https)
            .or_else(|| {
                Some(format!(
                    "https://q1.qlogo.cn/g?b=qq&nk={}&s=100",
                    current.music_id
                ))
            });
        let id = profiles
            .into_iter()
            .flatten()
            .find_map(|profile| {
                find_string_recursively(profile, &["str_musicid", "musicid", "music_id", "uin"])
                    .filter(|value| value != "0")
            })
            .unwrap_or_else(|| current.music_id.to_string());

        Ok(UserProfile {
            id,
            nickname,
            avatar_url,
        })
    }

    pub async fn user_playlists(
        &self,
        credential: &CredentialSession,
    ) -> Result<Vec<Playlist>> {
        let current = credential.ensure_fresh().await?;
        let liked_data = self
            .playlist_data(credential, &PlaylistId::Liked, 0, 1)
            .await
            .context("无法读取“我喜欢的音乐”概要")?;
        let mut liked = playlist_from_detail(&liked_data, Playlist::liked());
        liked.track_count =
            integer_field(&liked_data, &["total_song_num", "total"]).unwrap_or_default();

        let created_data = self
            .call_with_session(
                "music.musicasset.PlaylistBaseRead",
                "GetPlaylistByUin",
                json!({ "uin": current.music_id.to_string() }),
                credential,
                &current,
                None,
            )
            .await
            .context("无法加载用户创建的歌单")?;
        let created = find_array_recursively(&created_data, &["v_playlist", "playlist"])
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(parse_created_playlist)
            .collect::<Vec<_>>();

        let mut favorites = Vec::new();
        let mut offset = 0_u64;
        loop {
            let data = self
                .call_with_session(
                    "music.musicasset.PlaylistFavRead",
                    "CgiGetPlaylistFavInfo",
                    json!({
                        "uin": current.encrypted_uin,
                        "offset": offset,
                        "size": 100,
                    }),
                    credential,
                    &current,
                    None,
                )
                .await
                .context("无法加载用户收藏的歌单")?;
            let page = find_array_recursively(&data, &["v_list", "playlist"])
                .map(Vec::as_slice)
                .unwrap_or_default();
            favorites.extend(page.iter().filter_map(parse_favorite_playlist));
            let has_more = bool_field(&data, &["hasmore", "has_more"]).unwrap_or(false);
            if !has_more || page.is_empty() {
                break;
            }
            offset = offset.saturating_add(page.len() as u64);
        }

        let mut seen = HashSet::new();
        let mut playlists = Vec::with_capacity(1 + created.len() + favorites.len());
        seen.insert(liked.id.clone());
        playlists.push(liked);
        for playlist in created.into_iter().chain(favorites) {
            if seen.insert(playlist.id.clone()) {
                playlists.push(playlist);
            }
        }
        Ok(playlists)
    }

    pub async fn recommended_playlists(
        &self,
        credential: &CredentialSession,
        offset: u64,
        limit: u64,
    ) -> Result<SearchPage<Playlist>> {
        let limit = limit.clamp(1, 100);
        let data = self
            .call(
                "music.playlist.PlaylistSquare",
                "GetRecommendFeed",
                json!({
                    "From": offset,
                    "Size": limit,
                }),
                credential,
                None,
            )
            .await
            .context("无法加载推荐歌单")?;
        parse_recommended_playlist_page(&data, offset)
    }

    pub async fn playlist_page(
        &self,
        credential: &CredentialSession,
        playlist: &Playlist,
        offset: u64,
        limit: u64,
    ) -> Result<PlaylistPage> {
        let limit = limit.clamp(1, 100);
        let data = match &playlist.id {
            PlaylistId::Chart { top_id, period } => {
                return self
                    .chart_page(credential, *top_id, period, offset, limit)
                    .await;
            }
            PlaylistId::Artist { mid } => {
                self.call(
                    "music.musichallSong.SongListInter",
                    "GetSingerSongList",
                    json!({
                        "singerMid": mid,
                        "begin": offset,
                        "num": limit,
                        "order": 1,
                    }),
                    credential,
                    None,
                )
                .await
            }
            PlaylistId::Radar => bail!("专属雷达请使用 radar_tracks 按页码加载"),
            PlaylistId::Album { mid } => {
                self.call(
                    "music.musichallAlbum.AlbumSongList",
                    "GetAlbumSongList",
                    json!({
                        "albumMid": mid,
                        "begin": offset,
                        "num": limit,
                        "order": 2,
                    }),
                    credential,
                    None,
                )
                .await
            }
            _ => {
                self.playlist_data(credential, &playlist.id, offset, limit)
                    .await
            }
        }
        .with_context(|| format!("无法加载歌单“{}”", playlist.title))?;
        parse_playlist_page(&data, playlist, offset)
    }

    pub async fn track_liked(&self, credential: &CredentialSession, mid: &str) -> Result<bool> {
        let data = self
            .call(
                "music.musicasset.SongFavRead",
                "IsSongFanByMid",
                json!({ "v_songMid": [mid] }),
                credential,
                None,
            )
            .await
            .with_context(|| format!("无法读取歌曲 {mid} 的喜欢状态"))?;
        parse_track_liked(&data, mid).context("喜欢状态响应格式发生变化")
    }

    pub async fn set_track_liked(
        &self,
        credential: &CredentialSession,
        track: &Track,
        liked: bool,
    ) -> Result<()> {
        let song_id = track
            .song_id
            .with_context(|| format!("歌曲“{}”缺少数字 ID，无法修改喜欢状态", track.title))?;
        let method = if liked { "AddSonglist" } else { "DelSonglist" };
        let data = self
            .call(
                "music.musicasset.PlaylistDetailWrite",
                method,
                json!({
                    "dirId": 201,
                    "bFmtUtf8": true,
                    "v_songInfo": [{
                        "songId": song_id,
                    }],
                }),
                credential,
                None,
            )
            .await
            .with_context(|| {
                format!(
                    "无法{}歌曲“{}”",
                    if liked { "喜欢" } else { "取消喜欢" },
                    track.title
                )
            })?;
        let ret_code = integer_field(&data, &["retCode", "ret_code"]).unwrap_or_default();
        if ret_code != 0 {
            bail!("歌单写入接口返回错误码 {ret_code}");
        }
        Ok(())
    }

    async fn playlist_data(
        &self,
        credential: &CredentialSession,
        id: &PlaylistId,
        offset: u64,
        limit: u64,
    ) -> Result<Value> {
        let current = credential.ensure_fresh().await?;
        let (diss_id, dir_id, encrypted_uin) = match id {
            PlaylistId::Liked => (0, 201, Some(current.encrypted_uin.as_str())),
            PlaylistId::Created { tid, .. } => (*tid, 0, None),
            PlaylistId::Favorite { diss_id } | PlaylistId::Recommended { diss_id } => {
                (*diss_id, 0, None)
            }
            PlaylistId::Artist { .. }
            | PlaylistId::Chart { .. }
            | PlaylistId::Album { .. } => {
                bail!("该媒体集合不使用歌单详情接口")
            }
            PlaylistId::Radar => bail!("专属雷达需按页码分页加载"),
        };
        let mut param = json!({
            "disstid": diss_id,
            "dirid": dir_id,
            "tag": 1,
            "song_begin": offset,
            "song_num": limit.clamp(1, 100),
            "userinfo": 1,
            "orderlist": 1,
            "onlysonglist": 0,
        });
        if let Some(encrypted_uin) = encrypted_uin {
            param
                .as_object_mut()
                .expect("playlist params are always an object")
                .insert("enc_host_uin".to_owned(), encrypted_uin.into());
        }
        self.call_with_session(
            "music.srfDissInfo.DissInfo",
            "CgiGetDiss",
            param,
            credential,
            &current,
            None,
        )
        .await
    }

    async fn fetch_encrypted_uin(&self, credential: &QqCredential) -> Result<String> {
        let response = self.fetch_legacy_profile(credential).await?;
        find_string_recursively(&response, &["encryptUin", "encrypt_uin"])
            .filter(|value| !value.trim().is_empty())
            .context("用户资料没有包含加密用户标识")
    }

    async fn fetch_legacy_profile(&self, credential: &QqCredential) -> Result<Value> {
        self.client
            .get(PROFILE_URL)
            .header(COOKIE, credential.cookie())
            .header(REFERER, "https://y.qq.com/")
            .query(&[
                ("ct", "19".to_owned()),
                ("cv", "2201".to_owned()),
                ("format", "json".to_owned()),
                ("cid", "205360838".to_owned()),
                ("userid", credential.music_id.to_string()),
                ("uin", credential.music_id.to_string()),
                ("g_tk", hash33(&credential.music_key).to_string()),
                ("guid", credential.client_guid.clone()),
            ])
            .send()
            .await
            .context("用户资料请求失败")?
            .error_for_status()
            .context("用户资料接口拒绝了请求")?
            .json::<Value>()
            .await
            .context("用户资料不是有效 JSON")
    }
}

// 分页游标按服务端原始条目数前进；过滤无 mid 的歌曲不能改变分页位置。
pub(crate) fn parse_playlist_page(
    data: &Value,
    playlist: &Playlist,
    offset: u64,
) -> Result<PlaylistPage> {
    let songs = find_array_recursively(data, &["songlist", "song_list"])
        .map(Vec::as_slice)
        .unwrap_or_default();
    let tracks = songs
        .iter()
        .filter(|value| {
            let value = value
                .get("songInfo")
                .or_else(|| value.get("track"))
                .or_else(|| value.get("Track"))
                .unwrap_or(value);
            string_field(value, &["mid", "songmid"]).is_some_and(|mid| !mid.is_empty())
        })
        .map(parse_track)
        .collect::<Result<Vec<_>>>()
        .with_context(|| format!("歌单“{}”的数据格式发生了变化", playlist.title))?;
    let total = integer_field(data, &["total_song_num", "total", "totalNum", "total_num"])
        .unwrap_or_else(|| offset.saturating_add(songs.len() as u64));
    let next_offset = offset.saturating_add(songs.len() as u64);
    let has_more = bool_field(data, &["hasmore", "has_more"]).unwrap_or(next_offset < total)
        && !songs.is_empty();

    let mut resolved_playlist = playlist_from_detail(data, playlist.clone());
    if resolved_playlist.track_count == 0 {
        resolved_playlist.track_count = total;
    }
    Ok(PlaylistPage {
        playlist: resolved_playlist,
        tracks,
        total,
        has_more,
        next_offset,
    })
}

// 不同端点复用歌曲数据但包装和字段名不同；保留首个存在字段优先的规则。
pub(crate) fn parse_track(value: &Value) -> Result<Track> {
    let wrapper = value;
    let value = wrapper
        .get("songInfo")
        .or_else(|| value.get("track"))
        .or_else(|| value.get("Track"))
        .unwrap_or(value);
    let mid = string_field(value, &["mid", "songmid"])
        .filter(|value| !value.is_empty())
        .context("歌曲缺少 mid")?;
    let title = string_field(value, &["title", "name"])
        .filter(|value| !value.is_empty())
        .context("歌曲缺少标题")?;

    let file = value.get("file").unwrap_or(&Value::Null);
    let media_mid =
        string_field(file, &["media_mid", "mediaMid"]).filter(|value| !value.is_empty());
    let standard_size_bytes = integer_field(file, &["size_128mp3", "size128"]);
    let high_size_bytes = integer_field(file, &["size_320mp3", "size320"]);
    let lossless_size_bytes = integer_field(file, &["size_flac", "sizeflac"]);
    let hi_res_size_bytes = integer_field(file, &["size_hires", "sizeHires"]);
    let master_size_bytes = integer_array_field(file, &["size_new", "sizeNew"], 0);
    let atmos_stereo_size_bytes = integer_array_field(file, &["size_new", "sizeNew"], 1);
    let atmos_surround_size_bytes = integer_array_field(file, &["size_new", "sizeNew"], 2);
    let artist_values = value
        .get("singer")
        .or_else(|| value.get("singers"))
        .and_then(Value::as_array);
    let artists = artist_values
        .map(|artists| {
            artists
                .iter()
                .filter_map(|artist| string_field(artist, &["name", "title"]))
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .unwrap_or_default();
    let artist_details = artist_values
        .map(|artists| {
            artists
                .iter()
                .filter_map(|artist| {
                    let mid =
                        string_field(artist, &["singerMID", "singerMid", "singer_mid", "mid"])
                            .filter(|mid| !mid.trim().is_empty())?;
                    let name = string_field(artist, &["name", "title", "singerName"])
                        .filter(|name| !name.trim().is_empty())?;
                    let cover_url = string_field(artist, &["singerPic", "picUrl", "pic"])
                        .filter(|url| !url.trim().is_empty())
                        .map(force_https)
                        .or_else(|| singer_cover_url(&mid));
                    Some(SearchArtist {
                        mid,
                        name,
                        cover_url,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let album = value.get("album").unwrap_or(&Value::Null);
    let album_name = string_field(album, &["name", "title"]).unwrap_or_default();
    let album_mid = string_field(album, &["mid", "pmid", "albumMid", "albummid"])
        .or_else(|| string_field(value, &["albumMid", "albummid"]))
        .unwrap_or_default();
    let cover_url = string_field(album, &["coverUrl", "picUrl", "picurl"])
        .filter(|value| !value.is_empty())
        .map(force_https)
        .or_else(|| album_cover_url(&album_mid));

    Ok(Track {
        song_id: integer_field(value, &["id", "songid", "songId"]),
        song_type: integer_field(value, &["type", "songtype", "songType"]).unwrap_or_default(),
        mid,
        media_mid,
        standard_size_bytes,
        high_size_bytes,
        lossless_size_bytes,
        hi_res_size_bytes,
        atmos_stereo_size_bytes,
        atmos_surround_size_bytes,
        master_size_bytes,
        title,
        artists,
        artist_details,
        album: album_name,
        album_mid,
        cover_url,
        duration_seconds: integer_field(value, &["interval"]).unwrap_or_default(),
    })
}

fn parse_created_playlist(value: &Value) -> Option<Playlist> {
    let tid = integer_field(value, &["tid", "id", "dissid"])?;
    let dir_id = integer_field(value, &["dirId", "dirid"]).unwrap_or_default();
    if dir_id == 201 {
        return None;
    }
    parse_playlist_summary(value, PlaylistId::Created { tid, dir_id })
}

fn parse_favorite_playlist(value: &Value) -> Option<Playlist> {
    let diss_id = integer_field(value, &["dissid", "tid", "id"])?;
    parse_playlist_summary(value, PlaylistId::Favorite { diss_id })
}

fn parse_recommended_playlist_page(data: &Value, offset: u64) -> Result<SearchPage<Playlist>> {
    let entries = data
        .get("List")
        .and_then(Value::as_array)
        .context("推荐歌单结果缺少 List")?;
    let mut seen = HashSet::new();
    let items = entries
        .iter()
        .filter_map(|entry| {
            entry
                .get("Playlist")
                .and_then(|playlist| playlist.get("basic"))
        })
        .filter_map(parse_recommended_playlist)
        .filter(|playlist| seen.insert(playlist.id.clone()))
        .collect::<Vec<_>>();
    // 服务端游标可能跨过过滤/去重的条目，不能用最终 items 数量替代。
    let next_offset = integer_field(data, &["FromLimit", "fromLimit", "from_limit"])
        .unwrap_or_else(|| offset.saturating_add(entries.len() as u64));
    let has_more =
        bool_field(data, &["HasMore", "hasMore", "has_more"]).unwrap_or(!items.is_empty());
    Ok(SearchPage {
        items,
        has_more,
        next_offset,
    })
}

fn parse_recommended_playlist(value: &Value) -> Option<Playlist> {
    let diss_id = integer_field(value, &["tid", "dissid", "dissId", "id"])?;
    let title = string_field(value, &["title", "dissname", "dissName", "name"])
        .filter(|title| !title.trim().is_empty())?;
    let cover_url = value
        .get("cover")
        .and_then(|cover| string_field(cover, &["default_url", "defaultUrl", "url"]))
        .or_else(|| string_field(value, &["imgurl", "imgUrl", "picUrl", "logo"]))
        .filter(|url| !url.trim().is_empty())
        .map(force_https);
    Some(Playlist {
        id: PlaylistId::Recommended { diss_id },
        title,
        cover_url,
        description: string_field(value, &["desc", "description", "subtitle"]).unwrap_or_default(),
        owner: playlist_owner_name(value).unwrap_or_default(),
        owner_avatar_url: playlist_owner_avatar_url(value),
        track_count: integer_field(
            value,
            &[
                "song_cnt",
                "songNum",
                "songnum",
                "song_count",
                "total_song_num",
            ],
        )
        .unwrap_or_default(),
    })
}

fn parse_playlist_summary(value: &Value, id: PlaylistId) -> Option<Playlist> {
    let title = string_field(value, &["dirName", "dirname", "dissname", "title", "name"])
        .filter(|value| !value.trim().is_empty())?;
    let cover_url = string_field(
        value,
        &["bigpicUrl", "picUrl", "picurl", "coverUrl", "logo"],
    )
    .filter(|value| !value.trim().is_empty())
    .map(force_https);
    Some(Playlist {
        id,
        title,
        cover_url,
        description: string_field(value, &["desc", "description"]).unwrap_or_default(),
        owner: playlist_owner_name(value).unwrap_or_default(),
        owner_avatar_url: playlist_owner_avatar_url(value),
        track_count: integer_field(value, &["songNum", "songnum", "total_song_num"])
            .unwrap_or_default(),
    })
}

fn playlist_from_detail(data: &Value, fallback: Playlist) -> Playlist {
    let Some(info) = find_object_recursively(data, &["dirinfo", "info"]) else {
        return fallback;
    };
    let value = Value::Object(info.clone());
    let mut playlist =
        parse_playlist_summary(&value, fallback.id.clone()).unwrap_or_else(|| fallback.clone());
    playlist.title = fallback.title;
    playlist.cover_url = fallback.cover_url.or(playlist.cover_url);
    if playlist.description.is_empty() {
        playlist.description = fallback.description;
    }
    if playlist.owner.is_empty() {
        playlist.owner = playlist_owner_name(data).unwrap_or(fallback.owner);
    }
    if playlist.owner_avatar_url.is_none() {
        playlist.owner_avatar_url = playlist_owner_avatar_url(data).or(fallback.owner_avatar_url);
    }
    if playlist.track_count == 0 {
        playlist.track_count = fallback.track_count;
    }
    playlist
}

pub(super) fn playlist_owner_name(value: &Value) -> Option<String> {
    const DIRECT_KEYS: &[&str] = &[
        "creatorName",
        "creator_name",
        "host_nick",
        "hostname",
        "nickname",
        "nick",
    ];
    const CREATOR_KEYS: &[&str] = &["name", "nickname", "nick", "host_nick", "hostname"];

    string_field(value, DIRECT_KEYS)
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            find_object_recursively(value, &["creator", "creatorInfo", "creator_info"])
                .and_then(|creator| find_string_in_object(creator, CREATOR_KEYS))
                .filter(|name| !name.trim().is_empty())
        })
}

pub(super) fn playlist_owner_avatar_url(value: &Value) -> Option<String> {
    const AVATAR_KEYS: &[&str] = &[
        "avatar",
        "avatarUrl",
        "avatarurl",
        "avatar_url",
        "headurl",
        "headUrl",
        "head_url",
        "headpic",
        "headPic",
        "creatorAvatar",
        "creatorAvatarUrl",
    ];

    string_field(value, AVATAR_KEYS)
        .filter(|url| !url.trim().is_empty())
        .or_else(|| {
            find_object_recursively(value, &["creator", "creatorInfo", "creator_info"])
                .and_then(|creator| find_string_in_object(creator, AVATAR_KEYS))
                .filter(|url| !url.trim().is_empty())
        })
        .map(force_https)
}

pub(super) fn album_cover_url(album_mid: &str) -> Option<String> {
    (!album_mid.trim().is_empty()).then(|| {
        format!(
            "https://y.gtimg.cn/music/photo_new/T002R300x300M000{}.jpg?max_age=2592000",
            album_mid.trim()
        )
    })
}

pub(super) fn singer_cover_url(singer_mid: &str) -> Option<String> {
    (!singer_mid.trim().is_empty()).then(|| {
        format!(
            "https://y.gtimg.cn/music/photo_new/T001R300x300M000{}.jpg?max_age=2592000",
            singer_mid.trim()
        )
    })
}

pub(super) fn force_https(url: String) -> String {
    url.strip_prefix("http://")
        .map(|url| format!("https://{url}"))
        .or_else(|| url.strip_prefix("//").map(|url| format!("https://{url}")))
        .unwrap_or(url)
}

fn parse_track_liked(value: &Value, mid: &str) -> Option<bool> {
    value
        .get("m_fan")
        .and_then(Value::as_object)
        .and_then(|liked| liked.get(mid))
        .and_then(bool_value)
}

#[cfg(test)]
mod tests {
    use super::super::playback::playback_filename;
    use super::*;
    use crate::Quality;

    #[test]
    fn test_playlist_filtering_and_cursor() {
        let playlist = Playlist::liked();
        let page = parse_playlist_page(
            &json!({
                "songlist": [{"title": "missing mid"}, {"songInfo": {"mid": "song", "title": "Song"}}, null],
                "total_song_num": 100
            }),
            &playlist,
            20,
        )
        .unwrap();
        assert_eq!(
            (
                page.tracks.len(),
                page.next_offset,
                page.total,
                page.has_more
            ),
            (1, 23, 100, true)
        );
    }

    #[test]
    fn parses_liked_track_and_preserves_media_mid() {
        let track = parse_track(&json!({
            "type": 13,
            "mid": "song-mid",
            "title": "A Song",
            "interval": 245,
            "singer": [
                { "name": "Artist A", "mid": "artist-a" },
                { "name": "Artist B", "mid": "artist-b" }
            ],
            "album": { "name": "Album", "mid": "album-mid" },
            "file": { "media_mid": "different-media-mid" }
        }))
        .unwrap();

        assert_eq!(track.mid, "song-mid");
        assert_eq!(track.song_type, 13);
        assert_eq!(track.media_mid.as_deref(), Some("different-media-mid"));
        assert_eq!(track.artists, "Artist A / Artist B");
        assert_eq!(
            playback_filename(&track, Quality::High),
            "M800different-media-mid.mp3"
        );
    }

    #[test]
    fn parses_track_liked_response() {
        assert_eq!(
            parse_track_liked(&json!({ "m_fan": { "song-mid": true } }), "song-mid"),
            Some(true)
        );
        assert_eq!(
            parse_track_liked(&json!({ "m_fan": { "song-mid": 0 } }), "song-mid"),
            Some(false)
        );
    }

    #[test]
    fn normalizes_qq_image_urls_to_https() {
        assert_eq!(
            force_https("//y.gtimg.cn/music/photo.jpg".to_owned()),
            "https://y.gtimg.cn/music/photo.jpg"
        );
    }
}
