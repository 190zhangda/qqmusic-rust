//! 视觉主题：配色、圆角、字体与全局样式。

use egui::{Color32, CornerRadius, Stroke};

pub const BG: Color32 = Color32::from_rgb(16, 16, 20);
pub const PANEL: Color32 = Color32::from_rgb(21, 21, 26);
pub const CARD: Color32 = Color32::from_rgb(28, 28, 35);
pub const CARD_HOVER: Color32 = Color32::from_rgb(38, 38, 47);
pub const ACCENT: Color32 = Color32::from_rgb(31, 205, 145);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(24, 132, 96);
pub const TEXT: Color32 = Color32::from_rgb(233, 233, 240);
pub const MUTED: Color32 = Color32::from_rgb(148, 148, 162);
pub const FAINT: Color32 = Color32::from_rgb(104, 104, 118);
pub const DANGER: Color32 = Color32::from_rgb(230, 106, 106);

pub const RADIUS: u8 = 8;

pub fn install(ctx: &egui::Context, scale: f32) {
    ctx.set_zoom_factor(scale.clamp(0.75, 2.0));
    install_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    let visuals = &mut style.visuals;
    visuals.dark_mode = true;
    visuals.panel_fill = PANEL;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = Color32::from_rgb(12, 12, 15);
    visuals.faint_bg_color = Color32::from_rgb(24, 24, 30);
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(40, 40, 48));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(34, 34, 42);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(34, 34, 42);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 48, 58);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 48, 58);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS);
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS);
    visuals.widgets.open.bg_fill = CARD_HOVER;

    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll = egui::style::ScrollStyle::solid();

    ctx.set_style(style);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Windows 自带中文字体；找不到时退回默认字体（仍可显示英文）。
    let candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhl.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\Deng.ttf",
    ];
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "cjk".to_owned());
        }
        break;
    }
    ctx.set_fonts(fonts);
}
