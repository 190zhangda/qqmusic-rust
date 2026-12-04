//! 底部播放栏。

use egui::{Color32, CornerRadius, RichText, Vec2};

use crate::app::App;
use crate::covers::CoverSize;
use crate::player::PlaybackState;
use crate::ui::theme::{ACCENT, CARD, FAINT, MUTED, PANEL};
use crate::ui::widgets::{cover, truncate};

pub fn draw(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("player")
        .exact_height(92.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(16, 8))
                .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(30, 30, 37))),
        )
        .show(ctx, |ui| {
            let snapshot = app.player.snapshot();
            ui.horizontal(|ui| {
                // 左：当前曲目
                ui.allocate_ui_with_layout(
                    Vec2::new(250.0, 72.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        cover(
                            ui,
                            app,
                            snapshot.cover_url.as_deref(),
                            52.0,
                            CoverSize::Large,
                        );
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            let title = if snapshot.title.is_empty() {
                                "未在播放".to_owned()
                            } else {
                                truncate(&snapshot.title, 18)
                            };
                            ui.label(
                                RichText::new(title)
                                    .size(13.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            let subtitle = if snapshot.artists.is_empty() {
                                snapshot.state.as_str().to_owned()
                            } else {
                                truncate(&snapshot.artists, 22)
                            };
                            ui.label(RichText::new(subtitle).size(11.0).color(MUTED));
                        });
                    },
                );

                // 中：控制 + 进度
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(ui.available_width() * 0.34);
                        // 播放模式
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(app.queue.mode().icon()).size(14.0),
                                )
                                .frame(false),
                            )
                            .on_hover_text(app.queue.mode().label())
                            .clicked()
                        {
                            app.cycle_repeat();
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("⏮").size(15.0)).frame(false))
                            .clicked()
                        {
                            app.previous_track();
                        }

                        let playing = snapshot.state == PlaybackState::Playing;
                        let label = if playing { "⏸" } else { "▶" };
                        let button = egui::Button::new(
                            RichText::new(label).size(17.0).color(Color32::BLACK),
                        )
                        .fill(ACCENT)
                        .corner_radius(CornerRadius::same(16))
                        .min_size(Vec2::splat(32.0));
                        if ui.add(button).clicked() {
                            app.play_pause();
                        }

                        if ui
                            .add(egui::Button::new(RichText::new("⏭").size(15.0)).frame(false))
                            .clicked()
                        {
                            app.next_track();
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("≡").size(14.0)).frame(false))
                            .on_hover_text("播放队列")
                            .clicked()
                        {
                            app.current_view = crate::app::View::Queue;
                        }
                    });

                    // 进度条
                    let duration = snapshot.duration.as_secs_f32().max(0.001);
                    let mut value =
                        app.seek_drag.unwrap_or(snapshot.position.as_secs_f32()).clamp(0.0, duration);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(crate::util::format_ms(
                                (snapshot.position.as_millis() as u64).min(u64::MAX),
                            ))
                            .size(10.0)
                            .color(FAINT),
                        );
                        let slider = ui.add(
                            egui::Slider::new(&mut value, 0.0..=duration)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        if slider.drag_started() || slider.dragged() {
                            app.seek_drag = Some(value);
                        }
                        if slider.drag_stopped() {
                            app.player
                                .seek(std::time::Duration::from_secs_f32(value));
                            app.seek_drag = None;
                        }
                        ui.label(
                            RichText::new(crate::util::format_ms(
                                (snapshot.duration.as_millis() as u64).min(u64::MAX),
                            ))
                            .size(10.0)
                            .color(FAINT),
                        );
                        if snapshot.from_cache {
                            ui.label(RichText::new("缓存").size(9.5).color(ACCENT));
                        }
                        if !snapshot.quality.is_empty() {
                            ui.label(RichText::new(&snapshot.quality).size(9.5).color(FAINT));
                        }
                    });
                });

                // 右：音量 / 歌词 / 均衡器
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut volume = app.volume;
                    if ui
                        .add_sized(
                            [90.0, 18.0],
                            egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false),
                        )
                        .changed()
                    {
                        app.volume = volume;
                        app.player.set_volume(volume);
                        app.settings.volume = volume;
                    }
                    let icon = if app.volume <= 0.01 { "🔇" } else { "🔊" };
                    if ui
                        .add(egui::Button::new(RichText::new(icon).size(13.0)).frame(false))
                        .clicked()
                    {
                        if app.volume > 0.01 {
                            app.last_volume = app.volume;
                            app.volume = 0.0;
                        } else {
                            app.volume = if app.last_volume > 0.01 {
                                app.last_volume
                            } else {
                                0.8
                            };
                        }
                        app.player.set_volume(app.volume);
                    }
                    ui.add_space(8.0);
                    if ui
                        .selectable_label(app.show_fullscreen_lyrics, RichText::new("词").size(12.0))
                        .clicked()
                    {
                        app.show_fullscreen_lyrics = !app.show_fullscreen_lyrics;
                    }
                    if ui
                        .add(egui::Button::new(RichText::new("EQ").size(11.0)).frame(false))
                        .on_hover_text("均衡器")
                        .clicked()
                    {
                        app.current_view = crate::app::View::Settings;
                    }
                });

                let _ = CARD;
            });

            if let Some(error) = &snapshot.error {
                ui.label(
                    RichText::new(truncate(error, 90))
                        .size(10.0)
                        .color(crate::ui::theme::DANGER),
                );
            }
        });
}

/// 播放队列按钮区域用的小图标按钮。
#[allow(dead_code)]
fn icon_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).size(14.0)).frame(false))
}
