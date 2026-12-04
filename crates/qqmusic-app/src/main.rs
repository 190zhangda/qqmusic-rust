//! QQ 音乐桌面客户端（Windows 10/11）。

mod app;
mod async_rt;
mod cache;
mod covers;
mod equalizer;
mod lyrics;
mod net;
mod player;
mod queue;
mod settings;
mod shortcuts;
mod ui;
mod util;

fn main() -> eframe::Result<()> {
    let settings = settings::Settings::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 800.0])
        .with_min_inner_size([940.0, 640.0])
        .with_title("QQ 音乐 · Rust 版");
    if let Some(icon) = ui::icon::app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "QQ 音乐 · Rust 版",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))),
    )
}
