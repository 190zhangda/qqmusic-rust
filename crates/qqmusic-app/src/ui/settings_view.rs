//! 设置页：音质、缓存、均衡器、快捷键说明。

use egui::{Color32, CornerRadius, RichText};

use crate::app::App;
use crate::equalizer::{EqPreset, BANDS};
use crate::ui::theme::{ACCENT, CARD, FAINT, MUTED};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    ui.label(
        RichText::new("设置")
            .size(19.0)
            .strong()
            .color(Color32::WHITE),
    );
    ui.add_space(10.0);

    section(ui, "播放", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("默认音质").size(12.0).color(MUTED));
            let mut quality = app.quality;
            egui::ComboBox::from_id_salt("quality")
                .selected_text(quality.label())
                .width(190.0)
                .show_ui(ui, |ui| {
                    for candidate in qqmusic_api::Quality::ALL {
                        if ui
                            .selectable_value(&mut quality, candidate, candidate.label())
                            .clicked()
                        {
                            app.quality = candidate;
                            app.settings.quality = crate::cache::quality_key(candidate).to_owned();
                            app.settings.save();
                        }
                    }
                });
            ui.label(
                RichText::new("实际可用音质取决于账号权限")
                    .size(10.5)
                    .color(FAINT),
            );
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("歌词面板").size(12.0).color(MUTED));
            let mut show = app.settings.show_lyrics_panel;
            if ui.checkbox(&mut show, "显示").changed() {
                app.settings.show_lyrics_panel = show;
                app.settings.save();
            }
        });
    });

    section(ui, "缓存", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("缓存目录").size(12.0).color(MUTED));
            ui.label(RichText::new(&app.settings.cache_dir).monospace().size(11.0));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("占用空间").size(12.0).color(MUTED));
            ui.label(
                RichText::new(crate::cache::format_size(app.cache_bytes))
                    .size(12.0)
                    .color(Color32::WHITE),
            );
            if ui.button("清理缓存").clicked() {
                let dir = std::path::Path::new(&app.settings.cache_dir);
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        if entry.metadata().map(|meta| meta.is_file()).unwrap_or(false) {
                            let _ = std::fs::remove_file(entry.path());
                        }
                    }
                }
                app.cache_bytes = 0;
                app.notify("缓存已清理", false);
            }
            if ui.button("打开目录").clicked() {
                let _ = std::process::Command::new("explorer")
                    .arg(&app.settings.cache_dir)
                    .spawn();
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("上限").size(12.0).color(MUTED));
            let mut limit = app.settings.cache_limit_mb as f32 / 1024.0;
            if ui
                .add(egui::Slider::new(&mut limit, 0.5..=32.0).suffix(" GB").step_by(0.5))
                .changed()
            {
                app.settings.cache_limit_mb = (limit * 1024.0) as u64;
                app.settings.save();
            }
        });
    });

    section(ui, "均衡器", |ui| {
        ui.horizontal(|ui| {
            let mut enabled = app.eq.enabled;
            if ui.checkbox(&mut enabled, "启用 10 段均衡器").changed() {
                app.eq.enabled = enabled;
                app.push_eq();
            }
            if slot(ui, "重置").clicked() {
                app.eq.gains = [0.0; 10];
                app.eq_preset = EqPreset::Flat;
                app.push_eq();
            }
        });

        ui.horizontal_wrapped(|ui| {
            for preset in EqPreset::ALL {
                let selected = app.eq_preset == preset;
                let text = RichText::new(preset.label())
                    .size(11.0)
                    .color(if selected { Color32::BLACK } else { MUTED });
                let button = egui::Button::new(text)
                    .fill(if selected { ACCENT } else { CARD })
                    .corner_radius(CornerRadius::same(11));
                if ui.add(button).clicked() {
                    app.set_eq_preset(preset);
                }
            }
        });
        ui.add_space(6.0);

        // 10 段推子
        ui.horizontal(|ui| {
            for (index, band) in BANDS.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    let value_label = format!("{:+.0}", app.eq.gains[index]);
                    ui.label(
                        RichText::new(value_label)
                            .size(9.5)
                            .color(if app.eq.gains[index].abs() > 0.5 {
                                ACCENT
                            } else {
                                FAINT
                            }),
                    );
                    let mut gain = app.eq.gains[index];
                    let slider = ui.add_sized(
                        [22.0, 120.0],
                        egui::Slider::new(&mut gain, -12.0..=12.0)
                            .vertical()
                            .show_value(false),
                    );
                    if slider.changed() {
                        app.eq.gains[index] = gain;
                        app.eq_preset = EqPreset::Custom;
                        app.eq.enabled = true;
                        app.push_eq();
                    }
                    ui.label(
                        RichText::new(if *band >= 1000.0 {
                            format!("{:.0}k", band / 1000.0)
                        } else {
                            format!("{band:.0}")
                        })
                        .size(9.0)
                        .color(FAINT),
                    );
                });
                ui.add_space(2.0);
            }
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("前级增益").size(12.0).color(MUTED));
            let mut preamp = app.eq.preamp_db;
            if ui
                .add(egui::Slider::new(&mut preamp, -12.0..=6.0).suffix(" dB"))
                .changed()
            {
                app.eq.preamp_db = preamp;
                app.push_eq();
            }
            ui.label(
                RichText::new("提升频段时建议降低前级，避免削波")
                    .size(10.5)
                    .color(FAINT),
            );
        });
    });

    section(ui, "快捷键", |ui| {
        let shortcuts = [
            ("空格", "播放 / 暂停"),
            ("Ctrl + ← / →", "上一首 / 下一首"),
            ("Ctrl + ↑ / ↓", "音量调节"),
            ("Ctrl + L", "全屏歌词"),
            ("Esc", "退出全屏歌词"),
        ];
        for (keys, action) in shortcuts {
            ui.horizontal(|ui| {
                ui.label(RichText::new(keys).monospace().size(11.0).color(ACCENT));
                ui.add_space(6.0);
                ui.label(RichText::new(action).size(11.0).color(MUTED));
            });
        }
    });

    section(ui, "关于", |ui| {
        ui.label(
            RichText::new(
                "QQMusicRust · 用 Rust 重写的 QQ 音乐桌面客户端\n\
                 界面：egui / eframe　音频：rodio　协议：QQ 音乐 Web 接口\n\
                 本项目仅用于学习，音乐版权归腾讯所有。",
            )
            .size(11.0)
            .color(MUTED),
        );
    });
}

fn section(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.label(
                RichText::new(title)
                    .size(13.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            content(ui);
        });
    ui.add_space(6.0);
}

fn slot(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.0))
            .corner_radius(CornerRadius::same(11)),
    )
}
