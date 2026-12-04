//! 歌单曲目列表页。

use egui::{Color32, RichText};

use crate::app::App;
use crate::ui::theme::FAINT;
use crate::ui::widgets::{self, empty_state};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let title = app.tracks_title.clone();
    let subtitle = app.tracks_subtitle.clone();
    let cover = app.tracks_cover.clone();
    widgets::hero(ui, app, &title, &subtitle, cover.as_deref());
    ui.add_space(4.0);

    if app.tracks_loading && app.tracks.is_empty() {
        widgets::skeleton_rows(ui, 8);
        return;
    }
    if app.tracks.is_empty() {
        empty_state(ui, "🎵", "这个歌单还没有歌曲", "换一个歌单试试");
        return;
    }

    let current_mid = app.queue.current().map(|track| track.mid.clone());
    let queue_mids: std::collections::HashSet<String> = app
        .queue
        .tracks()
        .iter()
        .map(|track| track.mid.clone())
        .collect();

    let tracks = app.tracks.clone();
    let mut to_play = None;
    for (index, track) in tracks.iter().enumerate() {
        let is_current = current_mid.as_deref() == Some(track.mid.as_str());
        let in_queue = queue_mids.contains(&track.mid);
        if widgets::track_row(ui, app, track, index, is_current, in_queue) {
            to_play = Some(track.clone());
        }
    }
    if let Some(track) = to_play {
        app.play_track(track);
    }

    if app.tracks_has_more {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if app.tracks_loading {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new("加载中…").size(11.0).color(FAINT));
            } else if ui.button("加载更多").clicked() {
                app.load_more_tracks();
            }
        });
    }
    let _ = Color32::WHITE;
}
