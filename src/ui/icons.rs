use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

pub const PHOSPHOR_FONT_BYTES: &[u8] = include_bytes!("../../assets/Phosphor-Fill.ttf");
pub const ICON_FONT_FAMILY: &str = "phosphor-fill";

pub const SPEAKER_HIGH: char = '\u{E44A}';
pub const SPEAKER_LOW: char = '\u{E44C}';
pub const SPEAKER_NONE: char = '\u{E44E}';
pub const SPEAKER_SLASH: char = '\u{E45A}';
pub const SPEAKER_HIFI: char = '\u{EA08}';
pub const SLIDERS_HORIZONTAL: char = '\u{E434}';
pub const WAVE_SINE: char = '\u{EA9A}';
pub const HEADPHONES: char = '\u{E2A6}';
pub const MONITOR: char = '\u{E32E}';
pub const MUSIC_NOTE: char = '\u{E33C}';
pub const CHECK_CIRCLE: char = '\u{E184}';
pub const X: char = '\u{E4F6}';
pub const ARROWS_CLOCKWISE: char = '\u{E094}';
pub const PUSH_PIN: char = '\u{E3E2}';
pub const PUSH_PIN_SLASH: char = '\u{E3E4}';

#[cfg(test)]
pub const ALL_USED_CODEPOINTS: &[char] = &[
    SPEAKER_HIGH,
    SPEAKER_LOW,
    SPEAKER_NONE,
    SPEAKER_SLASH,
    SPEAKER_HIFI,
    SLIDERS_HORIZONTAL,
    WAVE_SINE,
    HEADPHONES,
    MONITOR,
    MUSIC_NOTE,
    CHECK_CIRCLE,
    X,
    ARROWS_CLOCKWISE,
    PUSH_PIN,
    PUSH_PIN_SLASH,
];

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Some(ui_bytes) = load_windows_ui_font() {
        fonts.font_data.insert(
            "segoe-ui".to_owned(),
            Arc::new(FontData::from_owned(ui_bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe-ui".to_owned());
    }

    fonts.font_data.insert(
        ICON_FONT_FAMILY.to_owned(),
        Arc::new(FontData::from_static(PHOSPHOR_FONT_BYTES)),
    );
    fonts.families.insert(
        FontFamily::Name(ICON_FONT_FAMILY.into()),
        vec![ICON_FONT_FAMILY.to_owned()],
    );

    ctx.set_fonts(fonts);
}

fn load_windows_ui_font() -> Option<Vec<u8>> {
    for path in [
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

pub fn icon_font_id(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name(ICON_FONT_FAMILY.into()))
}

pub fn speaker_icon_for(volume: f32, muted: bool) -> char {
    if muted {
        SPEAKER_SLASH
    } else if volume <= 0.01 {
        SPEAKER_NONE
    } else if volume < 0.50 {
        SPEAKER_LOW
    } else {
        SPEAKER_HIGH
    }
}

pub fn device_icon_for(device_name: &str) -> char {
    let lower = device_name.to_ascii_lowercase();
    if lower.contains("headphone")
        || lower.contains("headset")
        || lower.contains("airpod")
        || lower.contains("earbud")
        || lower.contains("hands-free")
    {
        HEADPHONES
    } else if lower.contains("hdmi")
        || lower.contains("display")
        || lower.contains("monitor")
        || lower.contains("nvidia")
        || lower.contains("amd")
    {
        MONITOR
    } else {
        SPEAKER_HIFI
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ttf_cmap_contains(font_bytes: &[u8], target_cp: u32) -> bool {
        let num_tables = u16::from_be_bytes([font_bytes[4], font_bytes[5]]) as usize;
        let mut cmap_offset = None;
        for i in 0..num_tables {
            let off = 12 + i * 16;
            if &font_bytes[off..off + 4] == b"cmap" {
                cmap_offset = Some(u32::from_be_bytes([
                    font_bytes[off + 8],
                    font_bytes[off + 9],
                    font_bytes[off + 10],
                    font_bytes[off + 11],
                ]) as usize);
                break;
            }
        }
        let Some(cmap) = cmap_offset else {
            return false;
        };

        let nsub = u16::from_be_bytes([font_bytes[cmap + 2], font_bytes[cmap + 3]]) as usize;
        for i in 0..nsub {
            let rec = cmap + 4 + i * 8;
            let sub_off = u32::from_be_bytes([
                font_bytes[rec + 4],
                font_bytes[rec + 5],
                font_bytes[rec + 6],
                font_bytes[rec + 7],
            ]) as usize;
            let sub = cmap + sub_off;
            let fmt = u16::from_be_bytes([font_bytes[sub], font_bytes[sub + 1]]);
            if fmt == 4 {
                let seg_count =
                    (u16::from_be_bytes([font_bytes[sub + 6], font_bytes[sub + 7]]) / 2) as usize;
                let end_base = sub + 14;
                let start_base = end_base + 2 + seg_count * 2;
                for s in 0..seg_count {
                    let ec = u16::from_be_bytes([
                        font_bytes[end_base + s * 2],
                        font_bytes[end_base + s * 2 + 1],
                    ]) as u32;
                    let sc = u16::from_be_bytes([
                        font_bytes[start_base + s * 2],
                        font_bytes[start_base + s * 2 + 1],
                    ]) as u32;
                    if sc <= target_cp && target_cp <= ec && sc != 0xFFFF {
                        return true;
                    }
                }
            } else if fmt == 12 {
                let ngroups = u32::from_be_bytes([
                    font_bytes[sub + 12],
                    font_bytes[sub + 13],
                    font_bytes[sub + 14],
                    font_bytes[sub + 15],
                ]) as usize;
                for g in 0..ngroups {
                    let g_off = sub + 16 + g * 12;
                    let start = u32::from_be_bytes([
                        font_bytes[g_off],
                        font_bytes[g_off + 1],
                        font_bytes[g_off + 2],
                        font_bytes[g_off + 3],
                    ]);
                    let end = u32::from_be_bytes([
                        font_bytes[g_off + 4],
                        font_bytes[g_off + 5],
                        font_bytes[g_off + 6],
                        font_bytes[g_off + 7],
                    ]);
                    if start <= target_cp && target_cp <= end {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[test]
    fn embedded_phosphor_font_has_all_required_glyphs() {
        assert!(!PHOSPHOR_FONT_BYTES.is_empty());
        assert_eq!(&PHOSPHOR_FONT_BYTES[0..4], &[0x00, 0x01, 0x00, 0x00]);
        for &cp in ALL_USED_CODEPOINTS {
            assert!(
                ttf_cmap_contains(PHOSPHOR_FONT_BYTES, cp as u32),
                "missing glyph for codepoint U+{:04X}",
                cp as u32
            );
        }
    }

    #[test]
    fn speaker_and_device_icon_mapping() {
        assert_eq!(speaker_icon_for(0.8, true), SPEAKER_SLASH);
        assert_eq!(speaker_icon_for(0.0, false), SPEAKER_NONE);
        assert_eq!(speaker_icon_for(0.25, false), SPEAKER_LOW);
        assert_eq!(speaker_icon_for(0.75, false), SPEAKER_HIGH);

        assert_eq!(device_icon_for("Sony WH-1000XM5 Headphones"), HEADPHONES);
        assert_eq!(
            device_icon_for("LG UltraGear (NVIDIA High Definition Audio)"),
            MONITOR
        );
        assert_eq!(device_icon_for("Speakers (Realtek Audio)"), SPEAKER_HIFI);
    }
}
