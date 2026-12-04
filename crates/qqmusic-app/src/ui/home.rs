//! 发现页：登录引导 + 推荐歌单。

use egui::{Color32, CornerRadius, RichText, Vec2};

use crate::app::{App, LoginPhase};
use crate::ui::theme::{ACCENT, CARD, CARD_HOVER, FAINT, MUTED};
use crate::ui::widgets::{self, empty_state};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    if app.credential.is_none() {
        login_card(app, ui);
        ui.add_space(18.0);
    } else {
        radar_entry(app, ui);
        ui.add_space(18.0);
    }

    if !app.recommended.is_empty() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("推荐歌单")
                    .size(17.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.label(RichText::new("根据你的口味挑选").size(11.0).color(FAINT));
        });
        ui.add_space(8.0);

        let available = ui.available_width();
        let card_width = ((available - 4.0 * 12.0) / 4.5).clamp(120.0, 178.0);
        let recommended = app.recommended.clone();
        ui.horizontal_wrapped(|ui| {
            for playlist in &recommended {
                if widgets::playlist_card(ui, app, playlist, card_width) {
                    app.open_playlist_object(playlist.clone());
                }
                ui.add_space(2.0);
            }
        });
    } else if app.recommended_loading {
        ui.add_space(8.0);
        widgets::skeleton_rows(ui, 2);
    } else if app.credential.is_some() {
        empty_state(
            ui,
            "🎧",
            "还没有推荐歌单",
            "登录后可在「发现音乐」看到为你推荐的歌单",
        );
    }
}

fn radar_entry(app: &mut App, ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 88.0),
        egui::Sense::click(),
    );
    let hovered = response.hovered();
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), if hovered { CARD_HOVER } else { CARD });

    let center = egui::pos2(rect.left() + 48.0, rect.center().y);
    ui.painter()
        .circle_filled(center, 26.0, Color32::from_rgb(30, 62, 52));
    ui.painter()
        .circle_stroke(center, 17.0, egui::Stroke::new(1.5_f32, ACCENT));
    ui.painter()
        .circle_stroke(center, 9.0, egui::Stroke::new(1.5_f32, ACCENT));
    ui.painter().circle_filled(center, 3.0, ACCENT);
    ui.painter().text(
        egui::pos2(rect.left() + 90.0, rect.center().y - 10.0),
        egui::Align2::LEFT_CENTER,
        "专属雷达",
        egui::FontId::proportional(17.0),
        Color32::WHITE,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 90.0, rect.center().y + 12.0),
        egui::Align2::LEFT_CENTER,
        "根据你的听歌口味持续推荐，每次进来都是新的",
        egui::FontId::proportional(11.5),
        MUTED,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 20.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "进入  ›",
        egui::FontId::proportional(12.0),
        ACCENT,
    );

    if response.clicked() {
        app.open_radar();
    }
}

fn login_card(app: &mut App, ui: &mut egui::Ui) {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(340.0);
                    ui.label(
                        RichText::new("扫码登录 QQ 音乐")
                            .size(19.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "登录后可播放你喜欢的音乐、成员歌单与无损音质。\n\
                             登录凭据仅保存在本机，不会上传。",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.add_space(14.0);
                    if matches!(app.login_phase, LoginPhase::Idle | LoginPhase::Failed) {
                        if widgets::primary_button(ui, "获取登录二维码").clicked() {
                            app.start_login();
                        }
                    }
                });

                ui.add_space(28.0);

                match &app.login_qr {
                    Some(texture) => {
                        ui.vertical_centered(|ui| {
                            egui::Frame::new()
                                .fill(Color32::WHITE)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.image((texture.id(), Vec2::splat(210.0)));
                                });
                        });
                    }
                    None => {
                        if matches!(
                            app.login_phase,
                            LoginPhase::Requesting
                                | LoginPhase::WaitingScan
                                | LoginPhase::WaitingConfirm
                        ) {
                            ui.vertical_centered(|ui| {
                                ui.add_space(40.0);
                                ui.add(egui::Spinner::new().size(26.0));
                            });
                        }
                    }
                }
            });

            if let Some(message) = &app.login_message {
                ui.add_space(8.0);
                let color = if app.login_phase == LoginPhase::Failed {
                    crate::ui::theme::DANGER
                } else {
                    MUTED
                };
                ui.label(RichText::new(message).size(12.0).color(color));
            }
        });
}
