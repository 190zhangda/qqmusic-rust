//! 键盘快捷键。
//!
//! - 空格：播放/暂停
//! - Ctrl + ←/→：上一首 / 下一首
//! - Ctrl + ↑/↓：音量
//! - Ctrl + F：聚焦搜索框
//! - Ctrl + L：歌词面板
//! - Esc：关闭全屏歌词

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::app::App;

pub fn handle(app: &mut App, ctx: &egui::Context) {
    // 输入框获得焦点时不拦截按键，避免影响打字。
    if ctx.memory(|memory| memory.focused().is_some()) {
        return;
    }

    let pressed = |shortcut: KeyboardShortcut| ctx.input_mut(|input| input.consume_shortcut(&shortcut));

    if pressed(KeyboardShortcut::new(Modifiers::NONE, Key::Space)) {
        app.play_pause();
    }
    if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::ArrowRight)) {
        app.next_track();
    }
    if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::ArrowLeft)) {
        app.previous_track();
    }
    if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::ArrowUp)) {
        app.volume = (app.volume + 0.05).min(1.0);
        app.player.set_volume(app.volume);
        app.settings.volume = app.volume;
    }
    if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::ArrowDown)) {
        app.volume = (app.volume - 0.05).max(0.0);
        app.player.set_volume(app.volume);
        app.settings.volume = app.volume;
    }
    if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::L)) {
        app.show_fullscreen_lyrics = !app.show_fullscreen_lyrics;
    }
    if ctx.input(|input| input.key_pressed(Key::Escape)) {
        app.show_fullscreen_lyrics = false;
    }
}
