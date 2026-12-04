//! 应用状态与主界面。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Color32, TextureHandle};
use qqmusic_api::{
    CredentialSession, LoginEvent, Playlist, ProtocolClient, Quality, SearchResults, Track,
    UserProfile,
};

use crate::async_rt::{AsyncRuntime, Dispatcher};
use crate::cache;
use crate::lyrics::{self, Lyrics};
use crate::player::{AudioPlayer, PlayRequest, PlaybackState, TrackMeta};
use crate::settings::Settings;
use crate::ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Search,
    Playlist(usize),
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

pub struct App {
    pub settings: Settings,
    pub runtime: AsyncRuntime,
    pub dispatcher: Dispatcher,
    pub player: AudioPlayer,

    pub client: ProtocolClient,
    pub credential: Option<CredentialSession>,
    pub profile: Option<UserProfile>,

    pub login_phase: LoginPhase,
    pub login_qr: Option<TextureHandle>,
    pub login_message: Option<String>,

    pub playlists: Vec<Playlist>,
    pub playlists_loading: bool,
    pub recommended: Vec<Playlist>,

    pub search_query: String,
    pub search_results: Option<SearchResults>,
    pub search_loading: bool,

    pub current_view: View,
    pub tracks: Vec<Track>,
    pub tracks_title: String,
    pub tracks_loading: bool,
    pub tracks_has_more: bool,
    pub tracks_next_offset: u64,
    pub tracks_source: Option<Playlist>,

    pub lyrics: Lyrics,
    pub lyrics_loading: bool,
    pub current_track_key: Option<String>,

    pub quality: Quality,
    pub volume: f32,
    pub dragging_position: Option<f32>,

    pub status_message: Option<(String, Instant, bool)>,
    pub covers: HashMap<String, Option<TextureHandle>>,
    pub cover_inflight: HashMap<String, ()>,
    pub show_lyrics_panel: bool,
    pub cache_bytes: u64,
    pub last_cache_scan: Instant,
    pub egui_ctx: egui::Context,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        configure_fonts(&cc.egui_ctx);
        configure_style(&cc.egui_ctx, settings.ui_scale);

        let runtime = AsyncRuntime::new();
        let dispatcher = runtime.dispatcher();
        let quality = cache::parse_quality(&settings.quality);

        let mut app = Self {
            settings,
            runtime,
            dispatcher,
            player: AudioPlayer::new(),
            client: ProtocolClient::new().expect("create protocol client"),
            credential: None,
            profile: None,
            login_phase: LoginPhase::Idle,
            login_qr: None,
            login_message: None,
            playlists: Vec::new(),
            playlists_loading: false,
            recommended: Vec::new(),
            search_query: String::new(),
            search_results: None,
            search_loading: false,
            current_view: View::Home,
            tracks: Vec::new(),
            tracks_title: String::new(),
            tracks_loading: false,
            tracks_has_more: false,
            tracks_next_offset: 0,
            tracks_source: None,
            lyrics: Lyrics::default(),
            lyrics_loading: false,
            current_track_key: None,
            quality,
            volume: 0.8,
            dragging_position: None,
            status_message: None,
            covers: HashMap::new(),
            cover_inflight: HashMap::new(),
            show_lyrics_panel: true,
            cache_bytes: 0,
            last_cache_scan: Instant::now(),
            egui_ctx: cc.egui_ctx.clone(),
        };
        app.player.set_volume(app.volume);

        // 恢复上次登录。
        if let Some(credential) = Settings::load_credential() {
            let session = CredentialSession::new(credential);
            app.credential = Some(session);
            app.login_phase = LoginPhase::Idle;
            app.load_account();
        }
        app.load_recommended();
        app
    }

    pub fn notify(&mut self, message: impl Into<String>, is_error: bool) {
        self.status_message = Some((message.into(), Instant::now(), is_error));
    }

    // ---- 登录 ----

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

        let dispatcher = self.dispatcher.clone();
        let client_guid = self.settings.client_guid.clone();
        let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel::<LoginEvent>();

        dispatcher.spawn(async move {
            qqmusic_api::run_qr_login(event_tx, client_guid).await;
        });

        // 把事件流转成 UI 回调。
        let ui_dispatcher = self.dispatcher.clone();
        self.runtime.dispatcher().spawn(async move {
            while let Some(event) = event_rx.recv().await {
                let ui = ui_dispatcher.clone();
                match event {
                    LoginEvent::QrReady(png) => {
                        ui.send(Box::new(move |app| app.on_qr_ready(png)));
                    }
                    LoginEvent::WaitingScan => {
                        ui.send(Box::new(|app| {
                            app.login_phase = LoginPhase::WaitingScan;
                            app.login_message = Some("请使用手机 QQ 或微信扫码".to_owned());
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
                let (width, height, pixels) = crate::net::scale_rgba(width, height, &pixels, 260);
                let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels);
                self.login_qr = Some(self.ctx_texture("login-qr", image));
                self.login_phase = LoginPhase::WaitingScan;
                self.login_message = Some("请使用手机 QQ 或微信扫码".to_owned());
            }
            Err(err) => {
                self.login_phase = LoginPhase::Failed;
                self.login_message = Some(format!("二维码解析失败：{err}"));
            }
        }
    }

    fn on_login_succeeded(&mut self, credential: qqmusic_api::QqCredential) {
        Settings::save_credential(&credential);
        let session = CredentialSession::new(credential);
        self.credential = Some(session);
        self.login_phase = LoginPhase::Idle;
        self.login_qr = None;
        self.login_message = None;
        self.notify("登录成功", false);
        self.load_account();
    }

    fn ctx_texture(&self, _name: &str, image: egui::ColorImage) -> TextureHandle {
        self.egui_ctx
            .load_texture(_name, image, egui::TextureOptions::LINEAR)
    }

    pub fn load_account(&mut self) {
        let Some(session) = self.credential.clone() else {
            return;
        };
        self.playlists_loading = true;
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let ui = self.dispatcher.clone();
        dispatcher.spawn(async move {
            let profile = client.user_profile(&session).await.ok();
            let playlists = client.user_playlists(&session).await;
            ui.send(Box::new(move |app| {
                app.playlists_loading = false;
                app.profile = profile;
                match playlists {
                    Ok(playlists) => {
                        app.playlists = playlists;
                    }
                    Err(err) => {
                        app.notify(format!("无法加载歌单：{err:#}"), true);
                    }
                }
            }));
        });
    }

    pub fn load_recommended(&mut self) {
        let Some(session) = self.credential.clone() else {
            return;
        };
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let ui = self.dispatcher.clone();
        dispatcher.spawn(async move {
            if let Ok(page) = client.recommended_playlists(&session, 0, 18).await {
                ui.send(Box::new(move |app| {
                    app.recommended = page.items;
                }));
            }
        });
    }

    pub fn logout(&mut self) {
        self.credential = None;
        self.profile = None;
        self.playlists.clear();
        self.recommended.clear();
        Settings::clear_credential();
        self.player.stop();
        self.current_track_key = None;
        self.lyrics = Lyrics::default();
        self.notify("已退出登录", false);
    }

    // ---- 搜索 ----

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
        let session = self.credential.clone().expect("checked");
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let ui = self.dispatcher.clone();
        dispatcher.spawn(async move {
            let result = client.search(&session, &query, 30).await;
            ui.send(Box::new(move |app| {
                app.search_loading = false;
                match result {
                    Ok(results) => {
                        app.search_results = Some(results);
                        app.current_view = View::Search;
                    }
                    Err(err) => app.notify(format!("搜索失败：{err:#}"), true),
                }
            }));
        });
    }

    // ---- 曲目列表 ----

    pub fn open_playlist(&mut self, index: usize) {
        let Some(playlist) = self.playlists.get(index).cloned() else {
            return;
        };
        self.current_view = View::Playlist(index);
        self.load_tracks(playlist, 0);
    }

    pub fn open_playlist_object(&mut self, playlist: Playlist) {
        self.current_view = View::Home;
        self.load_tracks(playlist, 0);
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
        }
        self.tracks_source = Some(playlist.clone());
        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let ui = self.dispatcher.clone();
        let title = playlist.title.clone();
        dispatcher.spawn(async move {
            let result = client.playlist_page(&session, &playlist, offset, 100).await;
            ui.send(Box::new(move |app| {
                app.tracks_loading = false;
                match result {
                    Ok(page) => {
                        app.tracks.extend(page.tracks);
                        app.tracks_has_more = page.has_more;
                        app.tracks_next_offset = page.next_offset;
                        app.tracks_title = title;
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
        if let Some(playlist) = self.tracks_source.clone() {
            self.load_tracks(playlist, self.tracks_next_offset);
        }
    }

    pub fn play_track(&mut self, track: Track) {
        let Some(session) = self.credential.clone() else {
            self.notify("请先扫码登录", true);
            return;
        };
        self.current_track_key = Some(format!(
            "{}:{}",
            track.mid,
            cache::quality_key(self.quality)
        ));
        self.lyrics = Lyrics::default();
        self.lyrics_loading = true;
        self.notify(format!("正在获取“{}”…", track.title), false);

        let client = self.client.clone();
        let dispatcher = self.dispatcher.clone();
        let ui = self.dispatcher.clone();
        let quality = self.quality;
        let cache_dir = PathBuf::from(&self.settings.cache_dir);
        let meta = TrackMeta {
            title: track.title.clone(),
            artists: track.artists.clone(),
            quality: quality.badge_label().to_owned(),
            cover_url: track.cover_url.clone(),
        };

        // 歌词与播放地址并行请求，互不阻塞。
        {
            let lyrics_client = self.client.clone();
            let lyrics_session = self.credential.clone().expect("checked");
            let lyrics_ui = self.dispatcher.clone();
            let track_for_lyrics = track.clone();
            dispatcher.spawn(async move {
                let result = lyrics_client.lyrics(&lyrics_session, &track_for_lyrics).await;
                lyrics_ui.send(Box::new(move |app: &mut App| {
                    app.lyrics_loading = false;
                    if let Ok(result) = result {
                        app.lyrics = lyrics::parse(&result.lyric, result.trans_lyric.as_deref());
                    }
                }));
            });
        }

        dispatcher.spawn(async move {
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
            let order = Quality::fallback_order(&available, quality);
            let chosen = order
                .iter()
                .find_map(|wanted| options.iter().find(|option| option.quality == *wanted));
            let Some(option) = chosen.cloned() else {
                ui.send(Box::new(move |app: &mut App| {
                    app.notify("该歌曲没有可用音质（可能需要会员）", true);
                }));
                return;
            };

            let path = cache::cache_path(&cache_dir, &track, option.quality);
            let request = PlayRequest {
                cache_path: path,
                url: option.url.clone(),
                fallback_urls: option.fallback_urls.clone(),
                ekey: option.ekey.clone(),
                meta,
            };
            ui.send(Box::new(move |app: &mut App| {
                app.player.play(request);
            }));
        });
    }

    // ---- 封面 ----

    pub fn cover_texture(&mut self, url: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.covers.get(url) {
            return cached.clone();
        }
        if self.cover_inflight.contains_key(url) {
            return None;
        }
        self.cover_inflight.insert(url.to_owned(), ());
        let url_owned = url.to_owned();
        let dispatcher = self.dispatcher.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let texture = crate::net::fetch_image_bytes(&url_owned)
                .and_then(|bytes| {
                    let (width, height, pixels) = crate::net::decode_rgba(&bytes)?;
                    Ok((width, height, pixels))
                })
                .ok()
                .map(|(width, height, pixels)| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels);
                    ctx.load_texture(url_owned.clone(), image, egui::TextureOptions::LINEAR)
                });
            dispatcher.send(Box::new(move |app: &mut App| {
                app.cover_inflight.remove(&url_owned);
                app.covers.insert(url_owned, texture);
            }));
        });
        None
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.egui_ctx = ctx.clone();

        // 执行后台回调。
        for callback in self.runtime.drain() {
            callback(self);
        }

        // 自然播放结束 → 自动播放下一首。
        if self.player.take_ended() {
            self.play_next();
        }

        // 缓存体积统计（低频），顺带按上限清理。
        if self.last_cache_scan.elapsed() > Duration::from_secs(30) {
            self.last_cache_scan = Instant::now();
            let dir = std::path::Path::new(&self.settings.cache_dir);
            crate::player::enforce_cache_limit(dir, self.settings.cache_limit_mb);
            self.cache_bytes = cache::cache_size_bytes(dir);
        }

        ui::draw(self, ctx);

        let snapshot = self.player.snapshot();
        if snapshot.state == PlaybackState::Loading || snapshot.state == PlaybackState::Playing {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}

fn configure_style(ctx: &egui::Context, scale: f32) {
    ctx.set_zoom_factor(scale.clamp(0.75, 2.0));
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = Color32::from_rgb(18, 18, 22);
    style.visuals.window_fill = Color32::from_rgb(24, 24, 30);
    style.visuals.extreme_bg_color = Color32::from_rgb(14, 14, 18);
    style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(28, 28, 34);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 36, 44);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 46, 56);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(31, 180, 120);
    style.visuals.selection.bg_fill = Color32::from_rgb(31, 180, 120);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    ctx.set_style(style);
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Windows 自带中文字体，直接按路径加载，避免打包字体文件。
    let candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhl.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\simsun.ttc",
    ];
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "cjk".to_owned());
        }
        break;
    }
    ctx.set_fonts(fonts);
}
