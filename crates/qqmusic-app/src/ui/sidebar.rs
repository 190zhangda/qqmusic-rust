//! 左侧导航：资料库、我的歌单、播放队列。

use egui::{Align, Color32, CornerRadius, Layout, RichText, Sense, Vec2};

use crate::app::{App, View};
use crate::covers::CoverSize;
use crate::ui::theme::{ACCENT, FAINT, MUTED, PANEL};
use crate::ui::widgets::truncate;

pub fn draw(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("sidebar")
        .resizable(true)
        .default_width(224.0)
        .width_range(190.0..=320.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(10, 10)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new("资料库").size(11.0).color(FAINT));
            ui.add_space(3.0);

            if nav_item(ui, "🏠", "发现音乐", matches!(app.current_view, View::Home)) {
                app.current_view = View::Home;
            }
            if nav_item(ui, "🔎", "搜索结果", matches!(app.current_view, View::Search)) {
                app.current_view = View::Search;
            }
            if nav_item(ui, "📡", "专属雷达", matches!(app.current_view, View::Radar)) {
                app.open_radar();
            }
            if nav_item(ui, "🎵", "播放队列", matches!(app.current_view, View::Queue)) {
                app.current_view = View::Queue;
            }

            ui.add_space(10.0);
            ui.label(RichText::new("我的歌单").size(11.0).color(FAINT));
            ui.add_space(3.0);

            if app.credential.is_none() {
                ui.label(
                    RichText::new("登录后可查看你喜欢的音乐与歌单")
                        .size(11.0)
                        .color(FAINT),
                );
            } else if app.playlists_loading {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(13.0));
                    ui.label(RichText::new("加载中…").size(11.0).color(MUTED));
                });
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let playlists = app.playlists.clone();
                        for (index, playlist) in playlists.iter().enumerate() {
                            let selected = matches!(app.current_view, View::Playlist(i) if i == index);
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 44.0),
                                Sense::click(),
                            );
                            if selected || response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(7),
                                    if selected {
                                        Color32::from_rgb(34, 42, 40)
                                    } else {
                                        Color32::from_rgb(30, 30, 37)
                                    },
                                );
                            }
                            let cover_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 26.0, rect.center().y),
                                Vec2::splat(30.0),
                            );
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
                            crate::ui::widgets::cover(
                                &mut child,
                                app,
                                playlist.cover_url.as_deref(),
                                30.0,
                                CoverSize::Tiny,
                            );
                            ui.painter().text(
                                egui::pos2(rect.left() + 48.0, rect.center().y - 7.0),
                                egui::Align2::LEFT_CENTER,
                                truncate(&playlist.title, 18),
                                egui::FontId::proportional(12.0),
                                if selected { ACCENT } else { Color32::WHITE },
                            );
                            ui.painter().text(
                                egui::pos2(rect.left() + 48.0, rect.center().y + 9.0),
                                egui::Align2::LEFT_CENTER,
                                format!("{} 首", playlist.track_count),
                                egui::FontId::proportional(10.0),
                                FAINT,
                            );
                            if response.clicked() {
                                app.open_playlist(index);
                            }
                        }
                    });
            }

            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                if nav_item(ui, "⚙", "设置", matches!(app.current_view, View::Settings)) {
                    app.current_view = View::Settings;
                }
            });
        });
}

fn nav_item(ui: &mut egui::Ui, icon: &str, label: &str, selected: bool) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), Color32::from_rgb(34, 42, 40));
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), Color32::from_rgb(30, 30, 37));
    }
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(12.0),
        if selected { ACCENT } else { MUTED },
    );
    ui.painter().text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        if selected { Color32::WHITE } else { MUTED },
    );
    response.clicked()
}
