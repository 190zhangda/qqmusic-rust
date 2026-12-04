//! 应用图标（程序内生成，无外部资源依赖）。

use egui::IconData;

pub fn app_icon() -> Option<IconData> {
    const SIZE: usize = 64;
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    let accent = [31u8, 200, 140, 255];
    let dark = [22u8, 22, 28, 255];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let index = (y * SIZE + x) * 4;
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let radius = (dx * dx + dy * dy).sqrt();
            let is_note_body = radius < 15.0;
            let is_note_stem =
                x >= 38 && x <= 43 && y >= 14 && y <= 40;
            let is_note_flag = (x >= 40 && x <= 51) && (y >= 14 && y <= 26) && (x as f32 - 40.0) < (26.0 - y as f32) * 1.3;

            if radius < 30.0 {
                pixels[index..index + 4].copy_from_slice(&dark);
                if is_note_body || is_note_stem || is_note_flag {
                    pixels[index..index + 4].copy_from_slice(&accent);
                }
            } else {
                pixels[index + 3] = 0;
            }
        }
    }

    Some(IconData {
        rgba: pixels,
        width: SIZE as u32,
        height: SIZE as u32,
    })
}
