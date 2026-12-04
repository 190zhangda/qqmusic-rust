//! 播放队列面板。

use egui::{Color32, CornerRadius, RichText, Sense, Vec2};

use crate::app::App;
use crate::covers::CoverSize;
use crate::ui::theme::{ACCENT, CARD, FAINT, MUTED};
use crate::ui::widgets::{cover, empty_state, truncate};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mode = app.queue.mode();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("播放队列")
                .size(19.0)
                .strong()
                .color(Color32::WHITE),
        );
        ui.label(
            RichText::new(format!("{} 首", app.queue.len()))
                .size(11.0)
                .color(FAINT),
        );
        if let Some((index, total)) = app.queue.position() {
            ui.label(
                RichText::new(format!("第 {index} / {total} 首"))
                    .size(11.0)
                    .color(FAINT),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("清空").clicked() {
                app.queue.clear();
                app.player.stop();
            }
            // 模式按钮点开后直接选，避免只能循环切换。
            egui::ComboBox::from_id_salt("repeat-mode")
                .selected_text(
                    RichText::new(format!("{} {}", mode.icon(), mode.label())).size(12.0),
                )
                .show_ui(ui, |ui| {
                    for candidate in crate::queue::RepeatMode::ALL {
                        let selected = candidate == mode;
                        if ui
                            .selectable_label(
                                selected,
                                format!("{} {}", candidate.icon(), candidate.label()),
                            )
                            .clicked()
                            && !selected
                        {
                            app.queue.set_mode(candidate);
                            let label = candidate.label();
                            app.notify(format!("播放模式：{label}"), false);
                        }
                    }
                });
            if !app.queue.source.title.is_empty() {
                let source_playlist = app.queue.source.playlist.clone();
                let title = app.queue.source.title.clone();
                if let Some(playlist) = source_playlist {
                    // 回到队列来源：歌单、榜单、搜索或雷达。
                    if ui
                        .link(RichText::new(format!("来自：{title}")).size(11.0).color(MUTED))
                        .on_hover_text("点击返回来源")
                        .clicked()
                    {
                        app.open_playlist_object(playlist);
                    }
                } else {
                    ui.label(
                        RichText::new(format!("来自：{title}")).size(11.0).color(MUTED),
                    );
                }
            }
        });
    });
    ui.add_space(8.0);

    if app.queue.is_empty() {
        empty_state(ui, "🎶", "播放队列是空的", "在歌单中点击歌曲即可开始播放");
        return;
    }

    let current = app.queue.current_index();
    let tracks = app.queue.tracks().to_vec();
    let mut to_play = None;
    let mut to_remove = None;

    for (index, track) in tracks.iter().enumerate() {
        let is_current = current == Some(index);
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 46.0),
            Sense::click(),
        );
        if response.hovered() || is_current {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(7),
                if is_current {
                    Color32::from_rgb(32, 40, 38)
                } else {
                    CARD
                },
            );
        }
        let cover_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 30.0, rect.center().y),
            Vec2::splat(34.0),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
        cover(&mut child, app, track.cover_url.as_deref(), 34.0, CoverSize::Tiny);

        ui.painter().text(
            egui::pos2(rect.left() + 56.0, rect.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            truncate(&track.title, 34),
            egui::FontId::proportional(13.0),
            if is_current { ACCENT } else { Color32::WHITE },
        );
        ui.painter().text(
            egui::pos2(rect.left() + 56.0, rect.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            truncate(&track.artists, 30),
            egui::FontId::proportional(10.5),
            MUTED,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 44.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            track.duration_label(),
            egui::FontId::proportional(10.5),
            FAINT,
        );

        if response.clicked() {
            to_play = Some(index);
        }
        response.context_menu(|ui| {
            if ui.button("立即播放").clicked() {
                to_play = Some(index);
                ui.close_menu();
            }
            if ui.button("从队列移除").clicked() {
                to_remove = Some(index);
                ui.close_menu();
            }
        });

        // 悬停时显示移除按钮
        if response.hovered() {
            let button_center = egui::pos2(rect.right() - 18.0, rect.center().y);
            ui.painter().text(
                button_center,
                egui::Align2::CENTER_CENTER,
                "✕",
                egui::FontId::proportional(11.0),
                FAINT,
            );
        }
    }

    // “接下来播放”预览：按当前播放模式给出后续曲目顺序。
    let upcoming = app.queue.upcoming();
    if !upcoming.is_empty() {
        ui.add_space(14.0);
        ui.label(
            RichText::new(format!("接下来播放 · {} 首", upcoming.len()))
                .size(12.0)
                .color(MUTED),
        );
        ui.add_space(4.0);
        for (index, track) in upcoming.into_iter().take(12) {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 30.0),
                Sense::hover(),
            );
            ui.painter().text(
                egui::pos2(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("{:02}", index + 1),
                egui::FontId::proportional(10.5),
                FAINT,
            );
            ui.painter().text(
                egui::pos2(rect.left() + 40.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                truncate(&track.title, 30),
                egui::FontId::proportional(12.0),
                Color32::from_rgb(200, 200, 210),
            );
            ui.painter().text(
                egui::pos2(rect.right() - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                track.duration_label(),
                egui::FontId::proportional(10.0),
                FAINT,
            );
        }
    }

    if let Some(index) = to_remove {
        app.queue.remove(index);
    }
    if let Some(index) = to_play {
        app.play_queue_index(index);
    }
}
