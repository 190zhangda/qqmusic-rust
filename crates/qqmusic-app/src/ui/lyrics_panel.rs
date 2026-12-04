//! 歌词：右侧面板与全屏模式。

use egui::{Color32, CornerRadius, RichText, Sense, Vec2};

use crate::app::App;
use crate::covers::CoverSize;
use crate::ui::theme::{ACCENT, FAINT, MUTED, PANEL};
use crate::ui::widgets::{cover, truncate};

pub fn current_time_ms(app: &App) -> u64 {
    let position = app.player.snapshot().position.as_millis() as i64;
    (position + app.lyrics_offset_ms).max(0) as u64
}

pub fn draw_side(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::right("lyrics")
        .resizable(true)
        .default_width(330.0)
        .width_range(250.0..=520.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(14, 12)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("歌词")
                        .size(14.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("全屏").size(10.0)).frame(false))
                        .clicked()
                    {
                        app.show_fullscreen_lyrics = true;
                    }
                    offset_control(app, ui);
                });
            });
            ui.add_space(4.0);
            lyric_body(app, ui, 14.0, 13.0);
        });
}

pub fn draw_fullscreen(app: &mut App, ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    egui::Area::new("fullscreen-lyrics".into())
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(10, 10, 14))
                .inner_margin(egui::Margin::same(0))
                .show(ui, |ui| {
                    ui.set_min_size(screen.size());
                    ui.horizontal(|ui| {
                        // 左侧封面与曲目信息
                        ui.allocate_ui_with_layout(
                            Vec2::new(screen.width() * 0.36, screen.height()),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.add_space(screen.height() * 0.2);
                                let snapshot = app.player.snapshot();
                                cover(
                                    ui,
                                    app,
                                    snapshot.cover_url.as_deref(),
                                    260.0,
                                    CoverSize::Large,
                                );
                                ui.add_space(20.0);
                                ui.label(
                                    RichText::new(truncate(&snapshot.title, 26))
                                        .size(21.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.label(
                                    RichText::new(truncate(&snapshot.artists, 30))
                                        .size(13.0)
                                        .color(MUTED),
                                );
                                ui.add_space(18.0);
                                ui.horizontal(|ui| {
                                    if ui.button("⏮").clicked() {
                                        app.previous_track();
                                    }
                                    if ui.button("⏯").clicked() {
                                        app.play_pause();
                                    }
                                    if ui.button("⏭").clicked() {
                                        app.next_track();
                                    }
                                    if ui.button("关闭").clicked() {
                                        app.show_fullscreen_lyrics = false;
                                    }
                                });
                            },
                        );

                        // 右侧歌词
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(28, 24))
                            .show(ui, |ui| {
                                ui.set_min_height(screen.height() - 40.0);
                                lyric_body(app, ui, 22.0, 20.0);
                            });
                    });
                });
        });
}

fn offset_control(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new(RichText::new("−0.5s").size(9.5)).frame(false))
            .clicked()
        {
            app.lyrics_offset_ms -= 500;
        }
        ui.label(
            RichText::new(format!("{:+.1}s", app.lyrics_offset_ms as f32 / 1000.0))
                .size(9.5)
                .color(FAINT),
        );
        if ui
            .add(egui::Button::new(RichText::new("+0.5s").size(9.5)).frame(false))
            .clicked()
        {
            app.lyrics_offset_ms += 500;
        }
    });
}

fn lyric_body(app: &mut App, ui: &mut egui::Ui, active_size: f32, normal_size: f32) {
    if app.lyrics_loading {
        ui.add_space(20.0);
        ui.add(egui::Spinner::new().size(18.0));
        return;
    }
    if !app.lyrics.has_content {
        ui.add_space(20.0);
        ui.label(RichText::new("暂无歌词").size(12.0).color(FAINT));
        return;
    }

    let time_ms = current_time_ms(app);
    let active = app.lyrics.active_line(time_ms);
    let lines = app.lyrics.lines.clone();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .vertical_scroll_offset(scroll_offset(app, active, active_size))
        .show(ui, |ui| {
            for (index, line) in lines.iter().enumerate() {
                let is_active = active == Some(index);
                if line.text.trim().is_empty() && line.translation.is_none() {
                    ui.add_space(6.0);
                    continue;
                }
                let color = if is_active {
                    ACCENT
                } else if active.is_some_and(|active| index < active) {
                    Color32::from_rgb(96, 96, 108)
                } else {
                    MUTED
                };
                let mut text = RichText::new(&line.text)
                    .size(if is_active { active_size } else { normal_size })
                    .color(color);
                if is_active {
                    text = text.strong();
                }
                let response = ui.add(
                    egui::Label::new(text)
                        .sense(Sense::click())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
                if let Some(translation) = &line.translation {
                    ui.label(
                        RichText::new(translation)
                            .size(if is_active { normal_size } else { normal_size - 2.0 })
                            .color(if is_active {
                                Color32::from_rgb(180, 232, 212)
                            } else {
                                FAINT
                            }),
                    );
                }
                if response.clicked() {
                    app.player
                        .seek(std::time::Duration::from_millis(line.time_ms));
                }
                ui.add_space(if is_active { 10.0 } else { 6.0 });
            }
        });
}

/// 粗略估算滚动位置，让当前行保持在面板中部。
fn scroll_offset(app: &App, active: Option<usize>, line_height: f32) -> f32 {
    if !app.lyrics_auto_scroll {
        return 0.0;
    }
    let Some(active) = active else {
        return 0.0;
    };
    // 前面若有空行会略高一些，这里按 1.4 倍行高估算。
    (active as f32 * line_height * 1.55 - 150.0).max(0.0)
}

/// 悬浮迷你歌词（供后续扩展）。
#[allow(dead_code)]
pub fn mini_line(app: &App) -> String {
    let time_ms = current_time_ms(app);
    app.lyrics
        .active_line(time_ms)
        .and_then(|index| app.lyrics.lines.get(index))
        .map(|line| line.text.clone())
        .unwrap_or_default()
}

#[allow(dead_code)]
fn _unused(_: CornerRadius) {}
