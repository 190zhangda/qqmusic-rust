//! 可复用的小部件：卡片、曲目行、进度条、Toast、封面占位。

use egui::{Color32, CornerRadius, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use crate::app::{App, TrackAction};
use crate::covers::CoverSize;
use crate::ui::theme::{ACCENT, CARD, CARD_HOVER, DANGER, FAINT, MUTED, TEXT};

pub fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    let truncated: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{truncated}…")
}

/// 封面图；未加载完成时画占位方块。
pub fn cover(ui: &mut Ui, app: &App, url: Option<&str>, size: f32, size_kind: CoverSize) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let loaded = url.and_then(|url| app.cover(url, size_kind));
    match loaded {
        Some(texture) => {
            ui.painter().image(
                texture.id(),
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(42, 42, 52));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "♪",
                egui::FontId::proportional(size * 0.42),
                FAINT,
            );
        }
    }
    response
}

/// 歌单卡片（封面 + 标题 + 副标题）。
pub fn playlist_card(ui: &mut Ui, app: &mut App, playlist: &qqmusic_api::Playlist, width: f32) -> bool {
    let height = width + 44.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), if hovered { CARD_HOVER } else { CARD });

    let cover_rect = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(width - 16.0));
    let inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(cover_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    let mut inner = inner;
    cover(
        &mut inner,
        app,
        playlist.cover_url.as_deref(),
        width - 16.0,
        CoverSize::Small,
    );

    let title_pos = egui::pos2(rect.left() + 10.0, cover_rect.bottom() + 8.0);
    ui.painter().text(
        title_pos,
        egui::Align2::LEFT_TOP,
        truncate(&playlist.title, ((width / 8.0) as usize).max(8)),
        egui::FontId::proportional(13.0),
        TEXT,
    );
    ui.painter().text(
        title_pos + Vec2::new(0.0, 20.0),
        egui::Align2::LEFT_TOP,
        truncate(&playlist.owner, ((width / 8.0) as usize).max(8)),
        egui::FontId::proportional(11.0),
        MUTED,
    );

    if hovered {
        // 悬停时显示播放按钮。
        let button_center = cover_rect.right_bottom() + Vec2::new(-22.0, -22.0);
        ui.painter().circle_filled(button_center, 17.0, ACCENT);
        ui.painter().text(
            button_center,
            egui::Align2::CENTER_CENTER,
            "▶",
            egui::FontId::proportional(13.0),
            Color32::BLACK,
        );
    }

    response.clicked()
}

/// 曲目行。返回被点击时的 `TrackAction::PlayNow`，右键菜单通过 `app.pending_action` 回传。
pub fn track_row(
    ui: &mut Ui,
    app: &mut App,
    track: &qqmusic_api::Track,
    index: usize,
    is_current: bool,
    in_queue: bool,
) -> bool {
    let row_height = 50.0;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), row_height),
        Sense::click(),
    );
    let hovered = response.hovered();
    if hovered || is_current {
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

    // 序号 / 播放指示
    ui.painter().text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        if is_current && hovered {
            "▶".to_owned()
        } else {
            format!("{:02}", index + 1)
        },
        egui::FontId::proportional(12.0),
        if is_current { ACCENT } else { FAINT },
    );

    // 封面缩略图
    let cover_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 58.0, rect.center().y),
        Vec2::splat(36.0),
    );
    let inner = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
    let mut inner = inner;
    cover(&mut inner, app, track.cover_url.as_deref(), 36.0, CoverSize::Tiny);

    // 标题与副标题
    let text_x = rect.left() + 86.0;
    ui.painter().text(
        egui::pos2(text_x, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        truncate(&track.title, 40),
        egui::FontId::proportional(13.5),
        if is_current { ACCENT } else { TEXT },
    );
    ui.painter().text(
        egui::pos2(text_x, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        truncate(&format!("{} · {}", track.artists, track.album), 52),
        egui::FontId::proportional(11.0),
        MUTED,
    );

    // 音质标签
    let mut badge = "";
    if track.master_size_bytes.is_some() {
        badge = "臻品母带";
    } else if track.hi_res_size_bytes.is_some() {
        badge = "Hi-Res";
    } else if track.lossless_size_bytes.is_some() {
        badge = "SQ";
    } else if track.high_size_bytes.is_some() {
        badge = "HQ";
    }
    if !badge.is_empty() {
        let badge_width = badge.chars().count() as f32 * 7.0 + 10.0;
        let badge_rect = Rect::from_min_size(
            egui::pos2(rect.right() - 96.0 - badge_width, rect.center().y - 8.0),
            Vec2::new(badge_width, 16.0),
        );
        ui.painter()
            .rect_filled(badge_rect, CornerRadius::same(4), Color32::from_rgb(30, 54, 46));
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            badge,
            egui::FontId::proportional(9.5),
            ACCENT,
        );
    }

    ui.painter().text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        track.duration_label(),
        egui::FontId::proportional(11.0),
        FAINT,
    );

    if in_queue {
        ui.painter().text(
            egui::pos2(rect.right() - 108.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "≡",
            egui::FontId::proportional(12.0),
            FAINT,
        );
    }

    // 右键菜单
    response.context_menu(|ui| {
        ui.set_min_width(160.0);
        let liked = app.liked_mids.contains(&track.mid);
        let mut action = None;
        if ui.button("立即播放").clicked() {
            action = Some(TrackAction::PlayNow);
        }
        if ui.button("下一首播放").clicked() {
            action = Some(TrackAction::PlayNext);
        }
        if ui.button("加入播放队列").clicked() {
            action = Some(TrackAction::AddToQueue);
        }
        ui.separator();
        if ui.button(if liked { "取消喜欢" } else { "喜欢" }).clicked() {
            action = Some(TrackAction::ToggleLike);
        }
        if ui.button("下载").clicked() {
            action = Some(TrackAction::Download);
        }
        ui.separator();
        if ui
            .add_enabled(!track.album_mid.is_empty(), egui::Button::new("查看专辑"))
            .clicked()
        {
            action = Some(TrackAction::ShowAlbum);
        }
        if ui
            .add_enabled(
                !track.artist_details.is_empty(),
                egui::Button::new("查看歌手"),
            )
            .clicked()
        {
            action = Some(TrackAction::ShowArtist);
        }
        if let Some(action) = action {
            app.pending_action = Some((action, track.clone()));
            ui.close_menu();
        }
    });

    response.clicked()
}

/// 页面标题区：大封面 + 标题 + 副标题 + 操作按钮。
pub fn hero(ui: &mut Ui, app: &mut App, title: &str, subtitle: &str, cover_url: Option<&str>) {
    ui.horizontal(|ui| {
        cover(ui, app, cover_url, 132.0, CoverSize::Large);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new(title)
                    .size(26.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(2.0);
            ui.label(RichText::new(subtitle).size(12.0).color(MUTED));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "▶  播放全部").clicked() && !app.tracks.is_empty() {
                    let tracks = app.tracks.clone();
                    let source = crate::queue::QueueSource {
                        title: title.to_owned(),
                        playlist: app.tracks_source.clone(),
                    };
                    app.queue.replace(tracks, 0, source);
                    app.play_current();
                }
                if ui.button("加入队列").clicked() && !app.tracks.is_empty() {
                    let tracks = app.tracks.clone();
                    app.queue.append(tracks);
                    app.notify("已加入队列", false);
                }
            });
        });
    });
    ui.add_space(6.0);
}

/// 主按钮样式。
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).color(Color32::BLACK).strong())
        .fill(ACCENT)
        .corner_radius(CornerRadius::same(16))
        .min_size(Vec2::new(108.0, 32.0));
    ui.add(button)
}

/// 加载骨架行。
pub fn skeleton_rows(ui: &mut Ui, rows: usize) {
    for _ in 0..rows {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::hover());
        ui.painter()
            .rect_filled(rect.shrink2(Vec2::new(0.0, 6.0)), CornerRadius::same(7), CARD);
    }
}

/// 顶部悬浮提示。
pub fn draw_toast(app: &mut App, ctx: &egui::Context) {
    let Some((message, at, is_error)) = app.status_message.clone() else {
        return;
    };
    if at.elapsed().as_secs_f32() > 4.5 {
        app.status_message = None;
        return;
    }
    let color = if is_error { DANGER } else { ACCENT };
    egui::Area::new("toast".into())
        .anchor(egui::Align2::CENTER_TOP, [0.0_f32, 64.0_f32])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(30, 30, 38))
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.7)))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(egui::Margin::symmetric(18, 10))
                .show(ui, |ui| {
                    ui.label(RichText::new(message).color(color).size(13.0));
                });
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(300));
}

/// 空状态提示。
pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        ui.label(RichText::new(icon).size(44.0).color(FAINT));
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(15.0).color(MUTED));
        ui.label(RichText::new(hint).size(12.0).color(FAINT));
    });
}
