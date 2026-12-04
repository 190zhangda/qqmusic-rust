//! 应用状态与主循环。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::TextureHandle;
use qqmusic_api::{
    CredentialSession, LoginEvent, Playlist, ProtocolClient, Quality, SearchPage, SearchResults,
    Track, UserProfile,
};

use crate::async_rt::{AsyncRuntime, Dispatcher};
use crate::cache;
use crate::covers::{CoverLoader, CoverSize};
use crate::equalizer::{EqPreset, EqSettings};
use crate::lyrics::{self, Lyrics};
use crate::player::{AudioPlayer, PlayRequest, PlaybackState, TrackMeta};
use crate::queue::{PlayQueue, QueueSource};
use crate::settings::Settings;
use crate::ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Search,
    /// 从搜索 / 推荐临时打开的曲目页，侧栏不保持选中。
    Tracks,
    Playlist(usize),
    Radar,
    Queue,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginPhase {
    Idle,
    Requesting,
    WaitingScan,
    WaitingConfirm,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchTab {
    Songs,
    Artists,
    Albums,
    Playlists,
}

impl SearchTab {
    pub const ALL: [Self; 4] = [Self::Songs, Self::Artists, Self::Albums, Self::Playlists];

    pub fn label(self) -> &'static str {
        match self {
            Self::Songs => "单曲",
            Self::Artists => "歌手",
            Self::Albums => "专辑",
            Self::Playlists => "歌单",
        }
    }
}

/// 曲目行右键菜单动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackAction {
    PlayNow,
    PlayNext,
    AddToQueue,
    ToggleLike,
    Download,
    ShowAlbum,
    ShowArtist,
}

pub struct App {
    pub settings: Settings,
    pub runtime: AsyncRuntime,
    pub dispatcher: Dispatcher,
    pub player: AudioPlayer,
    pub covers: CoverLoader,

    pub client: ProtocolClient,
    pub credential: Option<CredentialSession>,
    pub profile: Option<UserProfile>,

    pub login_phase: LoginPhase,
    pub login_qr: Option<TextureHandle>,
    pub login_message: Option<String>,

    pub playlists: Vec<Playlist>,
    pub playlists_loading: bool,
    pub recommended: Vec<Playlist>,
    pub recommended_loading: bool,

    pub search_query: String,
    pub search_tab: SearchTab,
    pub search_results: Option<SearchResults>,
    pub search_loading: bool,
    pub search_song_page: Option<SearchPage<Track>>,

    pub current_view: View,
    pub tracks: Vec<Track>,
    pub tracks_title: String,
    pub tracks_subtitle: String,
    pub tracks_cover: Option<String>,
    pub tracks_loading: bool,
    pub tracks_has_more: bool,
    pub tracks_next_offset: u64,
    pub tracks_source: Option<Playlist>,
    /// 雷达首屏加载失败的提示，用于在空列表里给用户重试入口。
    pub radar_error: Option<String>,

    pub queue: PlayQueue,
    pub lyrics: Lyrics,
    pub lyrics_loading: bool,
    pub lyrics_offset_ms: i64,
    pub lyrics_auto_scroll: bool,
    pub show_fullscreen_lyrics: bool,

    pub quality: Quality,
    pub volume: f32,
    pub last_volume: f32,
    pub eq_preset: EqPreset,
    pub eq: EqSettings,
    pub seek_drag: Option<f32>,

    pub liked_mids: std::collections::HashSet<String>,
    pub downloading: std::collections::HashSet<String>,

    pub status_message: Option<(String, Instant, bool)>,
    pub cache_bytes: u64,
    pub last_cache_scan: Instant,
    pub egui_ctx: egui::Context,
    pub pending_action: Option<(TrackAction, Track)>,
    pub debug_frames: u32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        ui::theme::install(&cc.egui_ctx, settings.ui_scale);

        let runtime = AsyncRuntime::new();
        let dispatcher = runtime.dispatcher();
        let quality = cache::parse_quality(&settings.quality);
        let covers = CoverLoader::new(cc.egui_ctx.clone(), crate::settings::cover_cache_dir());

        let eq = EqSettings {
            enabled: settings.eq_enabled,
            gains: settings.eq_gains,
            preamp_db: settings.eq_preamp_db,
        };
        // `settings` 会在结构体初始化时被移动，先取出后面还要用的字段。
        let eq_preset = settings.eq_preset;

        let mut app = Self {
            settings,
            runtime,
            dispatcher,
            player: AudioPlayer::new(),
            covers,
            client: ProtocolClient::new().expect("create protocol client"),
            credential: None,
            profile: None,
            login_phase: LoginPhase::Idle,
            login_qr: None,
            login_message: None,
            playlists: Vec::new(),
            playlists_loading: false,
            recommended: Vec::new(),
            recommended_loading: false,
            search_query: String::new(),
            search_tab: SearchTab::Songs,
            search_results: None,
            search_loading: false,
            search_song_page: None,
            current_view: View::Home,
            tracks: Vec::new(),
            tracks_title: String::new(),
            tracks_subtitle: String::new(),
            tracks_cover: None,
            tracks_loading: false,
            tracks_has_more: false,
            tracks_next_offset: 0,
            tracks_source: None,
            radar_error: None,
            queue: PlayQueue::default(),
            lyrics: Lyrics::default(),
            lyrics_loading: false,
            lyrics_offset_ms: 0,
            lyrics_auto_scroll: true,
            show_fullscreen_lyrics: false,
            quality,
            volume: 0.8,
            last_volume: 0.8,
            eq_preset,
            eq,
            seek_drag: None,
            liked_mids: std::collections::HashSet::new(),
            downloading: std::collections::HashSet::new(),
            status_message: None,
            cache_bytes: 0,
            last_cache_scan: Instant::now(),
            egui_ctx: cc.egui_ctx.clone(),
            pending_action: None,
            debug_frames: 0,
        };
        app.player.set_volume(app.volume);
        app.player.set_eq(app.eq.clone());

        if let Some(credential) = Settings::load_credential() {
            app.credential = Some(CredentialSession::new(credential));
            app.load_account();
        }
        app.load_recommended();
        app
    }

    pub fn notify(&mut self, message: impl Into<String>, is_error: bool) {
        self.status_message = Some((message.into(), Instant::now(), is_error));
    }

    pub fn cover(&self, url: &str, size: CoverSize) -> Option<TextureHandle> {
        self.covers.get(url, size)
    }

    // ---------------- 登录 ----------------

    pub fn start_login(&mut self) {
        if matches!(
            self.login_phase,
            LoginPhase::Requesting | LoginPhase::WaitingScan | LoginPhase::WaitingConfirm
        ) {
            return;
        }
        self.login_phase = LoginPhase::Requesting;
        self.login_qr = None;
        self.login_message = Some("正在获取二维码…".to_owned());

        let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel::<LoginEvent>();
        let client_guid = self.settings.client_guid.clone();
        self.dispatcher.spawn(async move {
            qqmusic_api::run_qr_login(event_tx, client_guid).await;
        });

        let dispatcher = self.dispatcher.clone();
        self.dispatcher.spawn(async move {
            while let Some(event) = event_rx.recv().await {
                let ui = dispatcher.clone();
                match event {
                    LoginEvent::QrReady(png) => {
                        ui.send(Box::new(move |app| app.on_qr_ready(png)));
                    }
                    LoginEvent::WaitingScan => {
                        ui.send(Box::new(|app| {
                            app.login_phase = LoginPhase::WaitingScan;
                            app.login_message = Some("请使用手机 QQ 音乐或微信扫码".to_owned());
                        }));
                    }
                    LoginEvent::WaitingConfirm => {
                        ui.send(Box::new(|app| {
                            app.login_phase = LoginPhase::WaitingConfirm;
                            app.login_message = Some("已扫码，请在手机上确认登录".to_owned());
                        }));
                    }
                    LoginEvent::Expired => {
                        ui.send(Box::new(|app| {
                            app.login_phase = LoginPhase::Failed;
                            app.login_message = Some("二维码已过期，请重新获取".to_owned());
                            app.login_qr = None;
                        }));
                    }
                    LoginEvent::Failed(message) => {
                        ui.send(Box::new(move |app| {
                            app.login_phase = LoginPhase::Failed;
                            app.login_message = Some(message);
                        }));
                    }
                    LoginEvent::Succeeded(credential) => {
                        ui.send(Box::new(move |app| app.on_login_succeeded(credential)));
                    }
                }
            }
        });
    }

    fn on_qr_ready(&mut self, png: Vec<u8>) {
        match crate::net::decode_rgba(&png) {
            Ok((width, height, pixels)) => {
                let (width, height, pixels) = crate::net::scale_rgba(width, height, &pixels, 280);
                let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels);
                self.login_qr =
                    Some(self.egui_ctx.load_texture("login-qr", image, egui::TextureOptions::LINEAR));
                self.login_phase = LoginPhase::WaitingScan;
                self.login_message = Some("请使用手机 QQ 音乐或微信扫码".to_owned());
            }
            Err(err) => {
                self.login_phase = LoginPhase::Failed;
                self.login_message = Some(format!("二维码解析失败：{err}"));
            }
        }
    }

    fn on_login_succeeded(&mut self, credential: qqmusic_api::QqCredential) {
        Settings::save_credential(&credential);
        self.credential = Some(CredentialSession::new(credential));
        self.login_phase = LoginPhase::Idle;
        self.login_qr = None;
        self.login_message = None;
        self.notify("登录成功", false);
        self.load_account();
        self.load_recommended();
    }

    pub fn load_account(&mut self) {
        let Some(session) = self.credential.clone() else {
            return;
        };
        self.playlists_loading = true;
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let profile_dispatcher = self.dispatcher.clone();

        dispatcher.spawn(async move {
            let profile = client.user_profile(&session).await.ok();
            let playlists = client.user_playlists(&session).await;
            profile_dispatcher.send(Box::new(move |app: &mut App| {
                app.playlists_loading = false;
                app.profile = profile;
                match playlists {
                    Ok(playlists) => app.playlists = playlists,
                    Err(err) => app.notify(format!("无法加载歌单：{err:#}"), true),
                }
            }));
        });
    }

    pub fn load_recommended(&mut self) {
        let Some(session) = self.credential.clone() else {
            return;
        };
        self.recommended_loading = true;
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let page = client.recommended_playlists(&session, 0, 24).await;
            ui.send(Box::new(move |app: &mut App| {
                app.recommended_loading = false;
                if let Ok(page) = page {
                    app.recommended = page.items;
                }
            }));
        });
    }

    pub fn logout(&mut self) {
        self.credential = None;
        self.profile = None;
        self.playlists.clear();
        self.recommended.clear();
        self.liked_mids.clear();
        Settings::clear_credential();
        self.queue.clear();
        self.player.stop();
        self.lyrics = Lyrics::default();
        self.notify("已退出登录", false);
    }

    // ---------------- 搜索 ----------------

    pub fn run_search(&mut self) {
        let query = self.search_query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        if self.credential.is_none() {
            self.notify("请先扫码登录", true);
            return;
        }
        self.search_loading = true;
        self.current_view = View::Search;
        let session = self.credential.clone().expect("checked");
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = client.search(&session, &query, 30).await;
            ui.send(Box::new(move |app: &mut App| {
                app.search_loading = false;
                match result {
                    Ok(results) => {
                        app.search_song_page = Some(results.songs.clone());
                        app.search_results = Some(results);
                        app.search_tab = SearchTab::Songs;
                    }
                    Err(err) => app.notify(format!("搜索失败：{err:#}"), true),
                }
            }));
        });
    }

    pub fn load_more_search(&mut self) {
        let Some(page) = &self.search_song_page else {
            return;
        };
        if !page.has_more || self.search_loading {
            return;
        }
        let Some(session) = self.credential.clone() else {
            return;
        };
        let query = self.search_query.trim().to_owned();
        let offset = page.next_offset;
        self.search_loading = true;
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = client.search_songs(&session, &query, offset, 30).await;
            ui.send(Box::new(move |app: &mut App| {
                app.search_loading = false;
                if let Ok(next) = result {
                    if let Some(page) = &mut app.search_song_page {
                        page.items.extend(next.items.iter().cloned());
                        page.has_more = next.has_more;
                        page.next_offset = next.next_offset;
                    }
                    if let Some(results) = &mut app.search_results {
                        results.songs.items.extend(next.items);
                        results.songs.has_more = next.has_more;
                        results.songs.next_offset = next.next_offset;
                    }
                }
            }));
        });
    }

    // ---------------- 歌单 / 曲目 ----------------

    pub fn open_playlist(&mut self, index: usize) {
        let Some(playlist) = self.playlists.get(index).cloned() else {
            return;
        };
        self.current_view = View::Playlist(index);
        self.load_tracks(playlist, 0);
    }

    pub fn open_playlist_object(&mut self, playlist: Playlist) {
        self.current_view = View::Tracks;
        self.open_collection(playlist);
    }

    /// 侧栏「专属雷达」入口。
    pub fn open_radar(&mut self) {
        if self.credential.is_none() {
            self.notify("请先扫码登录", true);
            return;
        }
        self.current_view = View::Radar;
        self.load_radar(1, true);
    }

    /// 换一批：重新拉取雷达首页。
    pub fn refresh_radar(&mut self) {
        if self.credential.is_none() {
            self.notify("请先扫码登录", true);
            return;
        }
        self.current_view = View::Radar;
        self.load_radar(1, true);
    }

    /// 合集可能来自歌单、榜单、歌手、专辑或雷达，各自有不同的加载方式。
    fn open_collection(&mut self, playlist: Playlist) {
        if playlist.id == qqmusic_api::PlaylistId::Radar {
            self.load_radar(1, true);
        } else {
            self.load_tracks(playlist, 0);
        }
    }

    fn load_tracks(&mut self, playlist: Playlist, offset: u64) {
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };
        self.tracks_loading = true;
        if offset == 0 {
            self.tracks.clear();
            self.tracks_title = playlist.title.clone();
            self.tracks_subtitle = format!("{} · {} 首", playlist.owner, playlist.track_count);
            self.tracks_cover = playlist.cover_url.clone();
        }
        self.tracks_source = Some(playlist.clone());
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = client.playlist_page(&session, &playlist, offset, 100).await;
            ui.send(Box::new(move |app: &mut App| {
                app.tracks_loading = false;
                match result {
                    Ok(page) => {
                        app.tracks.extend(page.tracks);
                        app.tracks_has_more = page.has_more;
                        app.tracks_next_offset = page.next_offset;
                        if app.tracks_subtitle.ends_with(" 0 首") {
                            app.tracks_subtitle =
                                format!("{} · {} 首", playlist.owner, page.total);
                        }
                    }
                    Err(err) => app.notify(format!("加载歌单失败：{err:#}"), true),
                }
            }));
        });
    }

    pub fn load_more_tracks(&mut self) {
        if self.tracks_loading || !self.tracks_has_more {
            return;
        }
        let is_radar = self
            .tracks_source
            .as_ref()
            .is_some_and(|playlist| playlist.id == qqmusic_api::PlaylistId::Radar);
        if is_radar {
            // 雷达按页码分页，tracks_next_offset 存的是下一页页码。
            self.load_radar(self.tracks_next_offset.max(2), false);
            return;
        }
        if let Some(playlist) = self.tracks_source.clone() {
            self.load_tracks(playlist, self.tracks_next_offset);
        }
    }

    /// 雷达分页：`reset` 为真时清空现有列表并从头加载。
    fn load_radar(&mut self, page: u64, reset: bool) {
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };
        if self.tracks_loading {
            return;
        }
        self.tracks_loading = true;
        if reset {
            let radar = Playlist::radar();
            self.tracks.clear();
            self.tracks_title = radar.title.clone();
            self.tracks_subtitle = radar.description.clone();
            self.tracks_cover = None;
            self.tracks_source = Some(radar);
            self.radar_error = None;
        }
        let client = self.client.clone();
        let runner = self.dispatcher.clone();
        self.dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = client.radar_tracks(&session, page).await;
            ui.send(Box::new(move |app: &mut App| {
                app.tracks_loading = false;
                match result {
                    Ok(page) => {
                        app.tracks.extend(page.tracks);
                        app.tracks_has_more = page.has_more;
                        app.tracks_next_offset = page.next_page;
                        app.radar_error = None;
                    }
                    Err(err) => {
                        let message = format!("{err:#}");
                        if reset {
                            app.radar_error = Some(message.clone());
                        }
                        app.notify(format!("无法加载专属雷达：{message}"), true);
                    }
                }
            }));
        });
    }

    // ---------------- 播放控制 ----------------

    pub fn play_track(&mut self, track: Track) {
        let in_queue = self
            .queue
            .tracks()
            .iter()
            .any(|item| item.mid == track.mid);
        if !in_queue {
            let list = if self.tracks.is_empty() {
                vec![track.clone()]
            } else {
                self.tracks.clone()
            };
            let start = list
                .iter()
                .position(|item| item.mid == track.mid)
                .unwrap_or(0);
            self.queue.replace(
                list,
                start,
                QueueSource {
                    title: self.tracks_title.clone(),
                    playlist: self.tracks_source.clone(),
                },
            );
        } else if let Some(index) = self
            .queue
            .tracks()
            .iter()
            .position(|item| item.mid == track.mid)
        {
            self.queue.set_cursor(index);
        }
        self.play_current();
    }

    pub fn play_queue_index(&mut self, index: usize) {
        self.queue.set_cursor(index);
        self.play_current();
    }

    /// 播放队列当前曲目。
    pub fn play_current(&mut self) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };

        self.lyrics = Lyrics::default();
        self.lyrics_loading = true;
        self.lyrics_offset_ms = 0;
        self.notify(format!("正在获取“{}”…", track.title), false);

        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let quality = self.quality;
        let cache_dir = PathBuf::from(&self.settings.cache_dir);
        let meta = TrackMeta {
            title: track.title.clone(),
            artists: track.artists.clone(),
            quality: quality.badge_label().to_owned(),
            cover_url: track.cover_url.clone(),
        };

        // 歌词并行获取，不阻塞播放。
        {
            let lyrics_client = self.client.clone();
            let lyrics_session = session.clone();
            let lyrics_ui = self.dispatcher.clone();
            let track_for_lyrics = track.clone();
            self.dispatcher.spawn(async move {
                let result = lyrics_client.lyrics(&lyrics_session, &track_for_lyrics).await;
                lyrics_ui.send(Box::new(move |app: &mut App| {
                    app.lyrics_loading = false;
                    if let Ok(result) = result {
                        app.lyrics = lyrics::parse(&result.lyric, result.trans_lyric.as_deref());
                    }
                }));
            });
        }

        let runner = dispatcher.clone();

        dispatcher.spawn(async move {

            let ui = runner.clone();
            let options = match client.playback_options(&session, &track).await {
                Ok(options) => options,
                Err(err) => {
                    ui.send(Box::new(move |app: &mut App| {
                        app.notify(format!("无法获取播放地址：{err:#}"), true);
                    }));
                    return;
                }
            };
            let available: Vec<Quality> = options.iter().map(|option| option.quality).collect();
            let chosen = Quality::fallback_order(&available, quality)
                .into_iter()
                .find_map(|wanted| options.iter().find(|option| option.quality == wanted))
                .cloned();
            let Some(option) = chosen else {
                ui.send(Box::new(move |app: &mut App| {
                    app.notify("该歌曲没有可用音质（可能需要会员）", true);
                }));
                return;
            };

            let request = PlayRequest {
                cache_path: cache::cache_path(&cache_dir, &track, option.quality),
                url: option.url.clone(),
                fallback_urls: option.fallback_urls.clone(),
                ekey: option.ekey.clone(),
                meta,
            };
            ui.send(Box::new(move |app: &mut App| app.player.play(request)));
        });
    }

    pub fn play_pause(&mut self) {
        match self.player.snapshot().state {
            PlaybackState::Playing => self.player.pause(),
            PlaybackState::Paused => self.player.resume(),
            _ => {
                if self.queue.current().is_some() {
                    self.play_current();
                } else if let Some(first) = self.tracks.first().cloned() {
                    self.play_track(first);
                }
            }
        }
    }

    pub fn next_track(&mut self) {
        if self.queue.advance().is_some() {
            self.play_current();
        } else {
            self.player.stop();
        }
    }

    pub fn previous_track(&mut self) {
        if self.player.snapshot().position > Duration::from_secs(3) {
            self.player.seek(Duration::ZERO);
            return;
        }
        if self.queue.previous().is_some() {
            self.play_current();
        }
    }

    pub fn cycle_repeat(&mut self) {
        self.queue.cycle_mode();
        let label = self.queue.mode().label();
        self.notify(format!("播放模式：{label}"), false);
    }

    pub fn play_next(&mut self, track: Track) {
        self.queue.play_next(track.clone());
        self.notify(format!("已设为下一首：{}", track.title), false);
    }

    pub fn enqueue(&mut self, track: Track) {
        self.queue.append(vec![track.clone()]);
        self.notify(format!("已加入队列：{}", track.title), false);
    }

    pub fn toggle_like(&mut self, track: Track) {
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };
        let liked = !self.liked_mids.contains(&track.mid);
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let mid = track.mid.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = client.set_track_liked(&session, &track, liked).await;
            ui.send(Box::new(move |app: &mut App| match result {
                Ok(()) => {
                    if liked {
                        app.liked_mids.insert(mid);
                    } else {
                        app.liked_mids.remove(&mid);
                    }
                    app.notify(if liked { "已喜欢" } else { "已取消喜欢" }, false);
                }
                Err(err) => app.notify(format!("操作失败：{err:#}"), true),
            }));
        });
    }

    pub fn download(&mut self, track: Track) {
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };
        if !self.downloading.insert(track.mid.clone()) {
            return;
        }
        self.notify(format!("开始下载：{}", track.title), false);
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let quality = self.quality;
        let dir = PathBuf::from(&self.settings.cache_dir).join("downloads");
        let mid = track.mid.clone();
        let title = track.title.clone();
        let runner = dispatcher.clone();
        dispatcher.spawn(async move {
            let ui = runner.clone();
            let result = download_track(&client, &session, &track, quality, &dir).await;
            ui.send(Box::new(move |app: &mut App| {
                app.downloading.remove(&mid);
                match result {
                    Ok(()) => app.notify(format!("下载完成：{title}"), false),
                    Err(err) => app.notify(format!("下载失败：{err:#}"), true),
                }
            }));
        });
    }

    // ---------------- 均衡器 ----------------

    pub fn set_eq_preset(&mut self, preset: EqPreset) {
        self.eq_preset = preset;
        if preset != EqPreset::Custom {
            self.eq.gains = preset.gains();
        }
        self.eq.enabled = true;
        self.push_eq();
    }

    pub fn push_eq(&mut self) {
        self.player.set_eq(self.eq.clone());
        self.settings.eq_enabled = self.eq.enabled;
        self.settings.eq_gains = self.eq.gains;
        self.settings.eq_preamp_db = self.eq.preamp_db;
        self.settings.eq_preset = self.eq_preset;
        self.settings.save();
    }

    // ---------------- 每帧 ----------------

    pub fn poll_background(&mut self) {
        for callback in self.runtime.drain() {
            callback(self);
        }
        self.covers.poll();
        if let Some((action, track)) = self.pending_action.take() {
            match action {
                TrackAction::PlayNow => self.play_track(track),
                TrackAction::PlayNext => self.play_next(track),
                TrackAction::AddToQueue => self.enqueue(track),
                TrackAction::ToggleLike => self.toggle_like(track),
                TrackAction::Download => self.download(track),
                TrackAction::ShowAlbum => {
                    let mid = track.album_mid.clone();
                    if !mid.is_empty() {
                        self.open_playlist_object(Playlist {
                            id: qqmusic_api::PlaylistId::Album { mid },
                            title: track.album.clone(),
                            cover_url: track.cover_url.clone(),
                            description: String::new(),
                            owner: track.artists.clone(),
                            owner_avatar_url: None,
                            track_count: 0,
                        });
                    }
                }
                TrackAction::ShowArtist => {
                    if let Some(artist) = track.artist_details.first().cloned() {
                        self.open_playlist_object(artist.into_playlist());
                    }
                }
            }
        }
    }

    pub fn after_frame(&mut self) {
        if self.player.take_ended() {
            self.next_track();
        }
        if self.last_cache_scan.elapsed() > Duration::from_secs(30) {
            self.last_cache_scan = Instant::now();
            let dir = std::path::Path::new(&self.settings.cache_dir);
            crate::player::enforce_cache_limit(dir, self.settings.cache_limit_mb);
            self.cache_bytes = cache::cache_size_bytes(dir);
        }
    }
}

async fn download_track(
    client: &ProtocolClient,
    session: &CredentialSession,
    track: &Track,
    quality: Quality,
    dir: &std::path::Path,
) -> anyhow::Result<()> {
    use anyhow::Context as _;

    let options = client.playback_options(session, track).await?;
    let available: Vec<Quality> = options.iter().map(|option| option.quality).collect();
    let chosen = Quality::fallback_order(&available, quality)
        .into_iter()
        .find_map(|wanted| options.iter().find(|option| option.quality == wanted))
        .cloned()
        .context("没有可用音质")?;

    let bytes = reqwest::get(&chosen.url)
        .await?
        .error_for_status()?
        .bytes()
        .await?
        .to_vec();
    let data = match chosen.ekey.as_deref() {
        Some(ekey) => {
            let mut data = bytes;
            let mut cipher = qqmusic_decrypt::QmcCipher::from_ekey(ekey)
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            cipher.decrypt(&mut data, 0);
            data
        }
        None => bytes,
    };
    std::fs::create_dir_all(dir)?;
    let extension = if chosen.encrypted { "flac" } else { "mp3" };
    let name = format!(
        "{} - {}.{}",
        sanitize_filename(&track.artists),
        sanitize_filename(&track.title),
        extension
    );
    std::fs::write(dir.join(name), data)?;
    Ok(())
}

fn sanitize_filename(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();
        crate::shortcuts::handle(self, ctx);
        ui::draw(self, ctx);
        self.handle_debug_screenshot(ctx);

        let snapshot = self.player.snapshot();
        if matches!(snapshot.state, PlaybackState::Playing | PlaybackState::Loading) {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        self.after_frame();
    }
}

impl App {
    /// 调试用：设置 `QQMUSIC_SCREENSHOT=<路径>` 后，启动约 2 秒自动截图并退出。
    fn handle_debug_screenshot(&mut self, ctx: &egui::Context) {
        let Ok(path) = std::env::var("QQMUSIC_SCREENSHOT") else {
            return;
        };
        self.debug_frames = self.debug_frames.wrapping_add(1);
        if self.debug_frames == 90 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let captured = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = captured {
            let width = image.size[0] as u32;
            let height = image.size[1] as u32;
            let pixels: Vec<u8> = image
                .pixels
                .iter()
                .flat_map(|color| color.to_array())
                .collect();
            if let Some(buffer) = image::RgbaImage::from_raw(width, height, pixels) {
                let _ = buffer.save(&path);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
