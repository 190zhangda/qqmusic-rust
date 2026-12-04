//! 界面渲染入口与视图分发。

pub mod icon;
pub mod theme;
pub mod widgets;

mod home;
mod lyrics_panel;
mod player_bar;
mod queue_panel;
mod radar;
mod search;
mod settings_view;
mod sidebar;
mod tracklist;
mod topbar;

use crate::app::{App, View};

pub fn draw(app: &mut App, ctx: &egui::Context) {
    topbar::draw(app, ctx);
    sidebar::draw(app, ctx);
    player_bar::draw(app, ctx);

    if app.show_fullscreen_lyrics {
        lyrics_panel::draw_fullscreen(app, ctx);
        return;
    }

    if app.settings.show_lyrics_panel {
        lyrics_panel::draw_side(app, ctx);
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG)
                .inner_margin(egui::Margin::symmetric(18, 14)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match app.current_view {
                    View::Home => home::draw(app, ui),
                    View::Search => search::draw(app, ui),
                    View::Tracks | View::Playlist(_) => tracklist::draw(app, ui),
                    View::Radar => radar::draw(app, ui),
                    View::Queue => queue_panel::draw(app, ui),
                    View::Settings => settings_view::draw(app, ui),
                });
        });

    widgets::draw_toast(app, ctx);
}
