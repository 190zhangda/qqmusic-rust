//! 专属雷达：按听歌口味持续推荐的曲目流。

use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};

use crate::app::App;
use crate::ui::theme::{ACCENT, CARD, DANGER, FAINT, MUTED};
use crate::ui::widgets::{self, empty_state};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    hero(app, ui);
    ui.add_space(4.0);

    if app.tracks.is_empty() {
        if app.tracks_loading {
            widgets::skeleton_rows(ui, 8);
        } else if let Some(error) = app.radar_error.clone() {
            empty_state(ui, "📡", "雷达暂时没有信号", &format!("加载失败：{error}"));
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                if widgets::primary_button(ui, "重新加载").clicked() {
                    app.refresh_radar();
                }
            });
        } else {
            empty_state(ui, "📡", "雷达暂时没有信号", "换个时间再来试试");
        }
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
            } else if ui.button("继续加载").clicked() {
                app.load_more_tracks();
            }
        });
    }
}

fn hero(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        // 雷达图标：同心圆 + 扫描点，不依赖字体符号。
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(132.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), CARD);
        let center = rect.center();
        ui.painter()
            .circle_stroke(center, 46.0, Stroke::new(1.5_f32, Color32::from_rgb(40, 90, 74)));
        ui.painter()
            .circle_stroke(center, 30.0, Stroke::new(1.5_f32, Color32::from_rgb(46, 130, 100)));
        ui.painter()
            .circle_stroke(center, 14.0, Stroke::new(1.8_f32, ACCENT));
        ui.painter().circle_filled(center, 4.0, ACCENT);
        // 扫描线
        let sweep = egui::pos2(center.x + 44.0, center.y - 14.0);
        ui.painter().line_segment([center, sweep], Stroke::new(1.5_f32, ACCENT));

        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new("专属雷达")
                    .size(26.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new("根据你的听歌口味持续推荐，每次进来都是新的")
                    .size(12.0)
                    .color(MUTED),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, "▶  播放全部").clicked() && !app.tracks.is_empty() {
                    let tracks = app.tracks.clone();
                    let source = crate::queue::QueueSource {
                        title: "专属雷达".to_owned(),
                        playlist: app.tracks_source.clone(),
                    };
                    app.queue.replace(tracks, 0, source);
                    app.play_current();
                }
                let can_refresh = !app.tracks_loading;
                if ui
                    .add_enabled(can_refresh, egui::Button::new("换一批"))
                    .clicked()
                {
                    app.refresh_radar();
                }
                if ui.button("加入队列").clicked() && !app.tracks.is_empty() {
                    let tracks = app.tracks.clone();
                    app.queue.append(tracks);
                    app.notify("已加入队列", false);
                }
            });
            if let Some(error) = &app.radar_error {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("上次加载失败：{error}")).size(11.0).color(DANGER));
            }
        });
    });
    ui.add_space(6.0);
}
