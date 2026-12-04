//! 顶栏：搜索框、登录状态。

use egui::{Align, Color32, CornerRadius, Layout, RichText, Vec2};

use crate::app::{App, LoginPhase};
use crate::covers::CoverSize;
use crate::ui::theme::{CARD, FAINT, MUTED, PANEL};
use crate::ui::widgets::truncate;

pub fn draw(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::top("topbar")
        .exact_height(54.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(16, 9)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("QQ 音乐")
                        .size(19.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.add_space(2.0);
                ui.label(RichText::new("Rust").size(10.0).color(FAINT));

                ui.add_space(22.0);

                // 搜索框
                let frame = egui::Frame::new()
                    .fill(CARD)
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(12, 4));
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("🔍").size(12.0).color(FAINT));
                        let response = ui.add_sized(
                            [300.0, 24.0],
                            egui::TextEdit::singleline(&mut app.search_query)
                                .hint_text("搜索歌曲、歌手、专辑、歌单")
                                .frame(false)
                                .desired_width(300.0),
                        );
                        if response.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            app.run_search();
                        }
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.credential.is_some() {
                        if let Some(profile) = app.profile.clone() {
                            ui.label(
                                RichText::new(truncate(&profile.nickname, 14))
                                    .size(12.0)
                                    .color(MUTED),
                            );
                            if let Some(url) = profile.avatar_url.as_deref() {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                                if let Some(texture) = app.cover(url, CoverSize::Tiny) {
                                    ui.painter().image(
                                        texture.id(),
                                        rect,
                                        egui::Rect::from_min_max(
                                            egui::pos2(0.0, 0.0),
                                            egui::pos2(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                }
                            }
                        }
                        if ui.button("退出").clicked() {
                            app.logout();
                        }
                    } else if matches!(
                        app.login_phase,
                        LoginPhase::Idle | LoginPhase::Failed
                    ) {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("扫码登录").color(Color32::BLACK).strong(),
                                )
                                .fill(crate::ui::theme::ACCENT)
                                .corner_radius(CornerRadius::same(14))
                                .min_size(Vec2::new(84.0, 28.0)),
                            )
                            .clicked()
                        {
                            app.start_login();
                        }
                    } else {
                        ui.add(egui::Spinner::new().size(16.0));
                        ui.label(RichText::new("等待扫码…").size(11.0).color(MUTED));
                    }
                });
            });
        });
}
