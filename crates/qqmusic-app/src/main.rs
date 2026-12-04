//! QQ 音乐桌面客户端主程序。

mod app;
mod async_rt;
mod cache;
mod lyrics;
mod net;
mod player;
mod settings;
mod ui;
mod util;

fn main() -> eframe::Result<()> {
    let settings = settings::Settings::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([900.0, 620.0])
        .with_title("QQ 音乐 · Rust 版");
    if let Some(icon) = ui::icon::app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "QQ 音乐 · Rust 版",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))),
    )
}
