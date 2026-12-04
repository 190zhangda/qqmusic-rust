//! 搜索页：分 Tab 展示单曲 / 歌手 / 专辑 / 歌单。

use egui::{Color32, CornerRadius, RichText, Sense, Vec2};

use crate::app::{App, SearchTab};
use crate::covers::CoverSize;
use crate::ui::theme::{FAINT, MUTED};
use crate::ui::widgets::{self, empty_state};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    // Tab 栏
    ui.horizontal(|ui| {
        for tab in SearchTab::ALL {
            let selected = app.search_tab == tab;
            let count = app
                .search_results
                .as_ref()
                .map(|results| match tab {
                    SearchTab::Songs => results.songs.items.len(),
                    SearchTab::Artists => results.artists.items.len(),
                    SearchTab::Albums => results.albums.items.len(),
                    SearchTab::Playlists => results.playlists.items.len(),
                })
                .unwrap_or(0);
            let label = if count > 0 {
                format!("{} {count}", tab.label())
            } else {
                tab.label().to_owned()
            };
            let text = if selected {
                RichText::new(label).color(Color32::WHITE).strong().size(13.0)
            } else {
                RichText::new(label).color(MUTED).size(13.0)
            };
            let button = egui::Button::new(text)
                .fill(if selected {
                    Color32::from_rgb(40, 40, 50)
                } else {
                    Color32::TRANSPARENT
                })
                .corner_radius(CornerRadius::same(14));
            if ui.add(button).clicked() {
                app.search_tab = tab;
            }
        }
    });
    ui.add_space(10.0);

    if app.search_loading && app.search_results.is_none() {
        widgets::skeleton_rows(ui, 6);
        return;
    }

    let Some(results) = app.search_results.clone() else {
        empty_state(ui, "🔍", "搜索你想听的音乐", "在上方输入关键词，支持歌曲、歌手、专辑与歌单");
        return;
    };

    match app.search_tab {
        SearchTab::Songs => draw_songs(app, ui),
        SearchTab::Artists => draw_artists(app, ui, &results),
        SearchTab::Albums => draw_albums(app, ui, &results),
        SearchTab::Playlists => draw_playlists(app, ui, &results),
    }
}

fn draw_songs(app: &mut App, ui: &mut egui::Ui) {
    let Some(results) = app.search_results.clone() else {
        return;
    };
    if results.songs.items.is_empty() {
        empty_state(ui, "🎵", "没有找到相关歌曲", "换个关键词试试");
        return;
    }

    let mut to_play = None;
    let current_mid = app.queue.current().map(|track| track.mid.clone());
    let queue_mids: std::collections::HashSet<String> = app
        .queue
        .tracks()
        .iter()
        .map(|track| track.mid.clone())
        .collect();

    for (index, track) in results.songs.items.iter().enumerate() {
        let is_current = current_mid.as_deref() == Some(track.mid.as_str());
        let in_queue = queue_mids.contains(&track.mid);
        if widgets::track_row(ui, app, track, index, is_current, in_queue) {
            to_play = Some(track.clone());
        }
    }
    if let Some(track) = to_play {
        // 搜索结果是临时列表：同步曲目集并清空来源，避免队列沿用上一次打开的歌单 / 雷达。
        app.tracks = results.songs.items.clone();
        app.tracks_title = format!("搜索：{}", app.search_query);
        app.tracks_source = None;
        app.play_track(track);
    }

    if results.songs.has_more {
        ui.add_space(8.0);
        if app.search_loading {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new("加载中…").size(11.0).color(FAINT));
            });
        } else if ui.button("加载更多").clicked() {
            app.load_more_search();
        }
    }
}

fn draw_artists(app: &mut App, ui: &mut egui::Ui, results: &qqmusic_api::SearchResults) {
    let artists = results.artists.items.clone();
    if artists.is_empty() {
        empty_state(ui, "🎤", "没有找到相关歌手", "换个关键词试试");
        return;
    }
    let width = ((ui.available_width() - 50.0) / 6.0).clamp(96.0, 140.0);
    ui.horizontal_wrapped(|ui| {
        for artist in &artists {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 34.0), Sense::click());
            let hovered = response.hovered();
            if hovered {
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(10),
                    crate::ui::theme::CARD,
                );
            }
            let avatar_rect = egui::Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(width - 16.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(avatar_rect));
            widgets::cover(
                &mut child,
                app,
                artist.cover_url.as_deref(),
                width - 16.0,
                CoverSize::Small,
            );
            ui.painter().text(
                egui::pos2(rect.center().x, avatar_rect.bottom() + 12.0),
                egui::Align2::CENTER_CENTER,
                widgets::truncate(&artist.name, 10),
                egui::FontId::proportional(12.0),
                Color32::WHITE,
            );
            if response.clicked() {
                app.open_playlist_object(artist.clone().into_playlist());
            }
        }
    });
}

fn draw_albums(app: &mut App, ui: &mut egui::Ui, results: &qqmusic_api::SearchResults) {
    let albums = results.albums.items.clone();
    if albums.is_empty() {
        empty_state(ui, "💿", "没有找到相关专辑", "换个关键词试试");
        return;
    }
    let width = ((ui.available_width() - 50.0) / 6.0).clamp(96.0, 140.0);
    ui.horizontal_wrapped(|ui| {
        for album in &albums {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 46.0), Sense::click());
            let hovered = response.hovered();
            if hovered {
                ui.painter().rect_filled(rect, CornerRadius::same(10), crate::ui::theme::CARD);
            }
            let cover_rect = egui::Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(width - 16.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
            widgets::cover(
                &mut child,
                app,
                album.cover_url.as_deref(),
                width - 16.0,
                CoverSize::Small,
            );
            ui.painter().text(
                egui::pos2(rect.left() + 10.0, cover_rect.bottom() + 8.0),
                egui::Align2::LEFT_TOP,
                widgets::truncate(&album.title, 12),
                egui::FontId::proportional(12.0),
                Color32::WHITE,
            );
            ui.painter().text(
                egui::pos2(rect.left() + 10.0, cover_rect.bottom() + 26.0),
                egui::Align2::LEFT_TOP,
                widgets::truncate(&album.artist, 12),
                egui::FontId::proportional(10.5),
                MUTED,
            );
            if response.clicked() {
                app.open_playlist_object(album.clone().into_playlist());
            }
        }
    });
}

fn draw_playlists(app: &mut App, ui: &mut egui::Ui, results: &qqmusic_api::SearchResults) {
    let playlists = results.playlists.items.clone();
    if playlists.is_empty() {
        empty_state(ui, "📚", "没有找到相关歌单", "换个关键词试试");
        return;
    }
    let width = ((ui.available_width() - 60.0) / 5.0).clamp(120.0, 172.0);
    ui.horizontal_wrapped(|ui| {
        for playlist in &playlists {
            if widgets::playlist_card(ui, app, playlist, width) {
                app.open_playlist_object(playlist.clone());
            }
            ui.add_space(2.0);
        }
    });
}
