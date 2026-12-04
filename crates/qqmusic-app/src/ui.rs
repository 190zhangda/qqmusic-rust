//! 界面渲染。

use egui::{Align, Color32, Layout, RichText, Sense, Stroke, Vec2};

use crate::app::{App, LoginPhase, View};
use crate::player::PlaybackState;

pub mod icon;

const ACCENT: Color32 = Color32::from_rgb(31, 200, 140);
const MUTED: Color32 = Color32::from_rgb(150, 150, 162);
const PANEL: Color32 = Color32::from_rgb(22, 22, 28);
const CARD: Color32 = Color32::from_rgb(31, 31, 39);
const CARD_HOVER: Color32 = Color32::from_rgb(40, 40, 50);

pub fn draw(app: &mut App, ctx: &egui::Context) {
    draw_sidebar(app, ctx);
    draw_playback_bar(app, ctx);

    egui::TopBottomPanel::top("top")
        .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 8)))
        .show(ctx, |ui| draw_top_bar(app, ui));

    if app.show_lyrics_panel && app.player.snapshot().state.is_active() {
        egui::SidePanel::right("lyrics")
            .resizable(true)
            .default_width(340.0)
            .width_range(260.0..=520.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| draw_lyrics(app, ui));
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::from_rgb(18, 18, 22)).inner_margin(egui::Margin::same(14)))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| draw_main(app, ui));
        });

    draw_status_toast(app, ctx);
}

fn draw_status_toast(app: &mut App, ctx: &egui::Context) {
    let Some((message, at, is_error)) = app.status_message.clone() else {
        return;
    };
    if at.elapsed().as_secs_f32() > 5.0 {
        app.status_message = None;
        return;
    }
    let color = if is_error {
        Color32::from_rgb(230, 110, 110)
    } else {
        ACCENT
    };
    egui::Area::new("toast".into())
        .anchor(egui::Align2::CENTER_TOP, [0.0_f32, 54.0_f32])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(34, 34, 42))
                .stroke(Stroke::new(1.0_f32, color))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.label(RichText::new(message).color(color));
                });
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(400));
}

fn draw_top_bar(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("QQ 音乐")
                .size(20.0)
                .strong()
                .color(Color32::WHITE),
        );
        ui.label(RichText::new("Rust 重制版").size(12.0).color(MUTED));

        ui.add_space(24.0);

        let search = ui.add_sized(
            [380.0, 30.0],
            egui::TextEdit::singleline(&mut app.search_query)
                .hint_text("搜索歌曲、歌手、专辑、歌单…")
                .margin(egui::Margin::symmetric(8, 6)),
        );
        if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            app.run_search();
        }
        if ui.button("搜索").clicked() {
            app.run_search();
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.credential.is_some() {
                if ui.button("退出登录").clicked() {
                    app.logout();
                }
                if let Some(profile) = &app.profile {
                    ui.label(RichText::new(profile.nickname.clone()).color(Color32::WHITE));
                    if let Some(url) = profile.avatar_url.clone() {
                        if let Some(texture) = app.cover_texture(&url) {
                            ui.image((texture.id(), Vec2::splat(28.0)));
                        }
                    }
                }
            } else if ui.button("扫码登录").clicked() {
                app.start_login();
            }
            ui.label(
                RichText::new(format!("缓存 {}", crate::cache::format_size(app.cache_bytes)))
                    .size(11.0)
                    .color(MUTED),
            );
        });
    });
}

fn draw_sidebar(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("nav")
        .resizable(true)
        .default_width(212.0)
        .width_range(180.0..=300.0)
        .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            ui.label(RichText::new("资料库").size(12.0).color(MUTED));
            ui.add_space(4.0);

            if nav_item(ui, "发现音乐", matches!(app.current_view, View::Home), true) {
                app.current_view = View::Home;
            }
            if nav_item(
                ui,
                "搜索结果",
                matches!(app.current_view, View::Search),
                app.search_results.is_some(),
            ) {
                app.current_view = View::Search;
            }
            if nav_item(ui, "设置", matches!(app.current_view, View::Settings), true) {
                app.current_view = View::Settings;
            }

            ui.add_space(10.0);
            ui.label(RichText::new("我的歌单").size(12.0).color(MUTED));
            ui.add_space(4.0);

            if app.credential.is_none() {
                ui.label(
                    RichText::new("登录后可查看你喜欢的音乐与歌单")
                        .size(12.0)
                        .color(MUTED),
                );
            } else if app.playlists_loading {
                ui.add(egui::Spinner::new().size(16.0));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height() - 8.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let playlists = app.playlists.clone();
                        for (index, playlist) in playlists.iter().enumerate() {
                            let selected = matches!(app.current_view, View::Playlist(i) if i == index);
                            let label = format!(
                                "{}  ({})",
                                playlist.title,
                                playlist.track_count
                            );
                            if nav_item(ui, &label, selected, true) {
                                app.open_playlist(index);
                            }
                        }
                    });
            }
        });
}

fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool, enabled: bool) -> bool {
    let text = RichText::new(label).color(if selected {
        Color32::WHITE
    } else if enabled {
        Color32::from_rgb(196, 196, 206)
    } else {
        Color32::from_rgb(110, 110, 120)
    });
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(text)
            .frame(false)
            .min_size(Vec2::new(ui.available_width(), 26.0)),
    );
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(ui.min_rect().left(), response.rect.top() - 2.0),
                Vec2::new(ui.available_width() + 24.0, response.rect.height() + 4.0),
            ),
            6.0,
            Color32::from_rgb(38, 38, 48),
        );
    }
    response.clicked() && enabled
}

fn draw_main(app: &mut App, ui: &mut egui::Ui) {
    match app.current_view {
        View::Home => {
            if app.credential.is_none() {
                draw_login_panel(app, ui);
            }
            draw_recommended(app, ui);
        }
        View::Search => draw_search_results(app, ui),
        View::Playlist(_) => draw_track_list(app, ui),
        View::Settings => draw_settings(app, ui),
    }
}

fn draw_login_panel(app: &mut App, ui: &mut egui::Ui) {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("扫码登录 QQ 音乐")
                            .size(18.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "登录后可播放你喜欢的音乐、成员歌单与无损音质。\n\
                             登录凭据仅保存在本机配置目录。",
                        )
                        .color(MUTED),
                    );
                    ui.add_space(12.0);
                    if ui.button("获取登录二维码").clicked() {
                        app.start_login();
                    }
                });

                ui.add_space(24.0);

                if let Some(texture) = &app.login_qr {
                    ui.image((texture.id(), Vec2::splat(200.0)));
                } else if matches!(
                    app.login_phase,
                    LoginPhase::Requesting | LoginPhase::WaitingScan | LoginPhase::WaitingConfirm
                ) {
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Spinner::new().size(28.0));
                    });
                }

                if let Some(message) = &app.login_message {
                    ui.label(RichText::new(message).color(MUTED));
                }
            });
        });
    ui.add_space(16.0);
}

fn draw_recommended(app: &mut App, ui: &mut egui::Ui) {
    if app.recommended.is_empty() {
        return;
    }
    ui.label(
        RichText::new("推荐歌单")
            .size(17.0)
            .strong()
            .color(Color32::WHITE),
    );
    ui.add_space(8.0);

    let recommended = app.recommended.clone();
    ui.horizontal_wrapped(|ui| {
        for playlist in recommended.iter().take(12) {
            card(ui, app, playlist);
        }
    });
}

fn card(ui: &mut egui::Ui, app: &mut App, playlist: &qqmusic_api::Playlist) {
    let size = Vec2::new(146.0, 196.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();
    ui.painter().rect_filled(
        rect,
        10.0,
        if hovered { CARD_HOVER } else { CARD },
    );

    let cover_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
        Vec2::splat(130.0),
    );
    let mut has_cover = false;
    if let Some(url) = playlist.cover_url.clone() {
        if let Some(texture) = app.cover_texture(&url) {
            ui.painter().image(
                texture.id(),
                cover_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            has_cover = true;
        }
    }
    if !has_cover {
        ui.painter().rect_filled(cover_rect, 8.0, Color32::from_rgb(48, 48, 60));
        ui.painter().text(
            cover_rect.center(),
            egui::Align2::CENTER_CENTER,
            "♪",
            egui::FontId::proportional(40.0),
            MUTED,
        );
    }

    ui.painter().text(
        egui::pos2(rect.left() + 10.0, cover_rect.bottom() + 10.0),
        egui::Align2::LEFT_TOP,
        truncate(&playlist.title, 13),
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, cover_rect.bottom() + 32.0),
        egui::Align2::LEFT_TOP,
        truncate(&playlist.owner, 16),
        egui::FontId::proportional(11.0),
        MUTED,
    );

    if response.clicked() {
        app.open_playlist_object(playlist.clone());
    }
}

fn draw_search_results(app: &mut App, ui: &mut egui::Ui) {
    if app.search_loading {
        ui.add(egui::Spinner::new());
        return;
    }
    let Some(results) = app.search_results.clone() else {
        ui.label(RichText::new("输入关键词开始搜索").color(MUTED));
        return;
    };

    ui.label(
        RichText::new(format!("歌曲 · {} 条", results.songs.items.len()))
            .size(16.0)
            .strong()
            .color(Color32::WHITE),
    );
    ui.add_space(6.0);
    let mut to_play = None;
    for (index, track) in results.songs.items.iter().enumerate() {
        if track_row(ui, app, track, index, false) {
            to_play = Some(track.clone());
        }
    }
    if let Some(track) = to_play {
        app.play_track(track);
    }

    if !results.artists.items.is_empty() {
        ui.add_space(14.0);
        ui.label(
            RichText::new("歌手")
                .size(16.0)
                .strong()
                .color(Color32::WHITE),
        );
        let artists = results.artists.items.clone();
        ui.horizontal_wrapped(|ui| {
            for artist in artists {
                let label = format!("{}\n（{} 张专辑）", artist.name, "");
                let response = ui.add_sized(
                    [120.0, 46.0],
                    egui::Button::new(RichText::new(truncate(&label, 24)).size(12.0)),
                );
                if response.clicked() {
                    let mut playlist = artist.into_playlist();
                    playlist.track_count = 0;
                    app.open_playlist_object(playlist);
                }
            }
        });
    }

    if !results.albums.items.is_empty() {
        ui.add_space(14.0);
        ui.label(
            RichText::new("专辑")
                .size(16.0)
                .strong()
                .color(Color32::WHITE),
        );
        let albums = results.albums.items.clone();
        ui.horizontal_wrapped(|ui| {
            for album in albums {
                let response = ui.add_sized(
                    [150.0, 46.0],
                    egui::Button::new(
                        RichText::new(format!("{}\n{}", truncate(&album.title, 12), album.artist))
                            .size(12.0),
                    ),
                );
                if response.clicked() {
                    app.open_playlist_object(album.into_playlist());
                }
            }
        });
    }

    if !results.playlists.items.is_empty() {
        ui.add_space(14.0);
        ui.label(
            RichText::new("歌单")
                .size(16.0)
                .strong()
                .color(Color32::WHITE),
        );
        let playlists = results.playlists.items.clone();
        ui.horizontal_wrapped(|ui| {
            for playlist in playlists {
                card(ui, app, &playlist);
            }
        });
    }
}

fn draw_track_list(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&app.tracks_title)
                .size(19.0)
                .strong()
                .color(Color32::WHITE),
        );
        if let Some(source) = &app.tracks_source {
            ui.label(
                RichText::new(format!("{} 首", source.track_count))
                    .size(12.0)
                    .color(MUTED),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("播放全部").clicked() && !app.tracks.is_empty() {
                let first = app.tracks[0].clone();
                app.play_track(first);
            }
        });
    });
    ui.add_space(8.0);

    if app.tracks_loading && app.tracks.is_empty() {
        ui.add(egui::Spinner::new());
        return;
    }
    if app.tracks.is_empty() {
        ui.label(RichText::new("这里还没有歌曲").color(MUTED));
        return;
    }

    let mut to_play = None;
    let playing_mid = app
        .player
        .snapshot()
        .title
        .clone();
    let tracks = app.tracks.clone();
    for (index, track) in tracks.iter().enumerate() {
        let is_current = app
            .current_track_key
            .as_deref()
            .is_some_and(|key| key.starts_with(track.mid.as_str()));
        let _ = &playing_mid;
        if track_row(ui, app, track, index, is_current) {
            to_play = Some(track.clone());
        }
    }

    if app.tracks_has_more {
        ui.add_space(8.0);
        if app.tracks_loading {
            ui.add(egui::Spinner::new());
        } else if ui.button("加载更多").clicked() {
            app.load_more_tracks();
        }
    }

    if let Some(track) = to_play {
        app.play_track(track);
    }
}

fn track_row(
    ui: &mut egui::Ui,
    _app: &mut App,
    track: &qqmusic_api::Track,
    index: usize,
    is_current: bool,
) -> bool {
    let row_height = 46.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::click());

    if response.hovered() {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, CARD);
    }
    let number_color = if is_current {
        ACCENT
    } else {
        Color32::from_rgb(120, 120, 132)
    };
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{:02}", index + 1),
        egui::FontId::proportional(12.0),
        number_color,
    );

    let title_x = rect.left() + 44.0;
    ui.painter().text(
        egui::pos2(title_x, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        truncate(&track.title, 42),
        egui::FontId::proportional(13.0),
        if is_current {
            ACCENT
        } else {
            Color32::WHITE
        },
    );
    ui.painter().text(
        egui::pos2(title_x, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        truncate(&format!("{} · {}", track.artists, track.album), 52),
        egui::FontId::proportional(11.0),
        MUTED,
    );

    let mut badges = String::new();
    if track.master_size_bytes.is_some() {
        badges.push_str("臻品母带 ");
    } else if track.lossless_size_bytes.is_some() {
        badges.push_str("SQ ");
    } else if track.high_size_bytes.is_some() {
        badges.push_str("HQ ");
    }
    if !badges.is_empty() {
        ui.painter().text(
            egui::pos2(rect.right() - 70.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            badges.trim(),
            egui::FontId::proportional(10.0),
            Color32::from_rgb(120, 200, 160),
        );
    }
    ui.painter().text(
        egui::pos2(rect.right() - 12.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        track.duration_label(),
        egui::FontId::proportional(11.0),
        MUTED,
    );

    response.clicked()
}

fn draw_lyrics(app: &mut App, ui: &mut egui::Ui) {
    ui.label(
        RichText::new("歌词")
            .size(14.0)
            .strong()
            .color(Color32::WHITE),
    );
    ui.add_space(8.0);

    if app.lyrics_loading {
        ui.add(egui::Spinner::new().size(18.0));
        return;
    }
    if !app.lyrics.has_content {
        ui.label(RichText::new("暂无歌词").color(MUTED));
        return;
    }

    let position = app.player.snapshot().position.as_millis() as u64;
    let active = app.lyrics.active_line(position);
    let lines = app.lyrics.lines.clone();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, line) in lines.iter().enumerate() {
                let is_active = active == Some(index);
                if line.text.trim().is_empty() && line.translation.is_none() {
                    ui.add_space(8.0);
                    continue;
                }
                let color = if is_active { ACCENT } else { MUTED };
                let size = if is_active { 15.0 } else { 13.0 };
                let mut text = RichText::new(&line.text).size(size).color(color);
                if is_active {
                    text = text.strong();
                }
                let response = ui.add(
                    egui::Label::new(text)
                        .sense(Sense::click())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
                if let Some(translation) = &line.translation {
                    ui.label(RichText::new(translation).size(11.0).color(
                        if is_active {
                            Color32::from_rgb(180, 230, 210)
                        } else {
                            Color32::from_rgb(110, 110, 122)
                        },
                    ));
                }
                if response.clicked() {
                    app.player
                        .seek(std::time::Duration::from_millis(line.time_ms));
                }
                ui.add_space(6.0);
            }
        });
}

fn draw_settings(app: &mut App, ui: &mut egui::Ui) {
    ui.label(
        RichText::new("设置")
            .size(19.0)
            .strong()
            .color(Color32::WHITE),
    );
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        ui.label(RichText::new("默认音质").color(MUTED));
        let mut quality = app.quality;
        egui::ComboBox::from_id_salt("quality")
            .selected_text(quality.label())
            .show_ui(ui, |ui| {
                for candidate in qqmusic_api::Quality::ALL {
                    if ui
                        .selectable_value(&mut quality, candidate, candidate.label())
                        .clicked()
                    {
                        app.quality = candidate;
                        app.settings.quality = crate::cache::quality_key(candidate).to_owned();
                        app.settings.save();
                    }
                }
            });
    });

    ui.horizontal(|ui| {
        ui.label(RichText::new("歌词面板").color(MUTED));
        if ui.checkbox(&mut app.show_lyrics_panel, "显示").changed() {
            app.settings.save();
        }
    });

    ui.horizontal(|ui| {
        ui.label(RichText::new("缓存目录").color(MUTED));
        ui.label(RichText::new(&app.settings.cache_dir).monospace());
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("缓存占用").color(MUTED));
        ui.label(crate::cache::format_size(app.cache_bytes));
        if ui.button("清理缓存").clicked() {
            let dir = std::path::Path::new(&app.settings.cache_dir);
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    if entry.metadata().map(|m| m.is_file()).unwrap_or(false) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
            app.cache_bytes = 0;
            app.notify("缓存已清理", false);
        }
    });

    ui.add_space(12.0);
    ui.label(
        RichText::new(
            "音质说明：SQ 无损与 HQ 高品质资源来自 QQ 音乐加密格式（.mflac/.mgg），\
             客户端会在播放时使用 ekey 在本机解密。",
        )
        .size(11.0)
        .color(MUTED),
    );
}

fn draw_playback_bar(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("playback")
        .exact_height(96.0)
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(24, 24, 30))
                .inner_margin(egui::Margin::symmetric(16, 10)),
        )
        .show(ctx, |ui| {
            let snapshot = app.player.snapshot();
            ui.horizontal(|ui| {
                // 封面与标题
                let cover_size = 58.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(cover_size), Sense::hover());
                let mut drawn = false;
                if let Some(url) = snapshot.cover_url.clone() {
                    if let Some(texture) = app.cover_texture(&url) {
                        ui.painter().image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        drawn = true;
                    }
                }
                if !drawn {
                    ui.painter().rect_filled(rect, 8.0, Color32::from_rgb(46, 46, 58));
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "♪",
                        egui::FontId::proportional(24.0),
                        MUTED,
                    );
                }

                ui.add_space(4.0);
                ui.vertical(|ui| {
                    let title = if snapshot.title.is_empty() {
                        "未在播放".to_owned()
                    } else {
                        snapshot.title.clone()
                    };
                    ui.label(
                        RichText::new(truncate(&title, 26))
                            .size(14.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    let subtitle = if snapshot.artists.is_empty() {
                        snapshot.state.as_str().to_owned()
                    } else {
                        format!("{} · {}", snapshot.artists, snapshot.state.as_str())
                    };
                    ui.label(RichText::new(truncate(&subtitle, 34)).size(11.0).color(MUTED));
                });

                ui.add_space(20.0);

                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let can_prev = !app.tracks.is_empty() && snapshot.state != PlaybackState::Idle;
                        if ui.add_enabled(can_prev, egui::Button::new("⏮")).clicked() {
                            app.play_previous();
                        }

                        let playing = snapshot.state == PlaybackState::Playing;
                        let label = if playing { "⏸" } else { "▶" };
                        if ui.button(RichText::new(label).size(16.0)).clicked() {
                            match snapshot.state {
                                PlaybackState::Playing => app.player.pause(),
                                PlaybackState::Paused => app.player.resume(),
                                _ => {
                                    if let Some(track) = app.tracks.first().cloned() {
                                        app.play_track(track);
                                    }
                                }
                            }
                        }

                        if ui.button("⏭").clicked() {
                            app.play_next();
                        }
                        if ui.button("⏹").clicked() {
                            app.player.stop();
                        }
                    });

                    // 进度
                    let duration = snapshot.duration.as_secs_f32().max(1.0);
                    let mut value = app.dragging_position.unwrap_or(
                        snapshot.position.as_secs_f32().clamp(0.0, duration),
                    );
                    let progress = ui.add(
                        egui::Slider::new(&mut value, 0.0..=duration)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if progress.drag_started() {
                        app.dragging_position = Some(value);
                    }
                    if progress.dragged() {
                        app.dragging_position = Some(value);
                    }
                    if progress.drag_stopped() || progress.lost_focus() {
                        app.player
                            .seek(std::time::Duration::from_secs_f32(value));
                        app.dragging_position = None;
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                format_duration(snapshot.position),
                                format_duration(snapshot.duration)
                            ))
                            .size(10.0)
                            .color(MUTED),
                        );
                        if snapshot.from_cache {
                            ui.label(RichText::new("缓存").size(10.0).color(ACCENT));
                        }
                        if !snapshot.quality.is_empty() {
                            ui.label(RichText::new(&snapshot.quality).size(10.0).color(MUTED));
                        }
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut volume = app.volume;
                    if ui
                        .add(
                            egui::Slider::new(&mut volume, 0.0..=1.0)
                                .show_value(false)
                                .text("音量"),
                        )
                        .changed()
                    {
                        app.volume = volume;
                        app.player.set_volume(volume);
                    }
                    if ui
                        .selectable_label(app.show_lyrics_panel, "歌词")
                        .clicked()
                    {
                        app.show_lyrics_panel = !app.show_lyrics_panel;
                    }
                });

                if let Some(error) = &snapshot.error {
                    ui.label(RichText::new(truncate(error, 30)).size(10.0).color(
                        Color32::from_rgb(220, 110, 110),
                    ));
                }
            });
        });
}

impl App {
    pub fn play_next(&mut self) {
        let Some(current) = self.current_track_key.clone() else {
            return;
        };
        let mid = current.split(':').next().unwrap_or_default().to_owned();
        let index = self
            .tracks
            .iter()
            .position(|track| track.mid == mid);
        let Some(index) = index else {
            return;
        };
        if let Some(next) = self.tracks.get(index + 1).cloned() {
            self.play_track(next);
        } else if self.tracks_has_more {
            self.load_more_tracks();
        }
    }

    pub fn play_previous(&mut self) {
        let Some(current) = self.current_track_key.clone() else {
            return;
        };
        let mid = current.split(':').next().unwrap_or_default().to_owned();
        let index = self.tracks.iter().position(|track| track.mid == mid);
        if let Some(index) = index {
            if index > 0 {
                if let Some(previous) = self.tracks.get(index - 1).cloned() {
                    self.play_track(previous);
                }
            }
        }
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    crate::util::format_ms(duration.as_millis() as u64)
}

fn truncate(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars {
        return value.to_owned();
    }
    let truncated: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{truncated}…")
}
