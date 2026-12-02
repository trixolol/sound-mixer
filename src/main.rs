#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod platform;
mod ui;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use eframe::egui;

use crate::platform::backdrop::{apply_frosted_glass, extract_hwnd};
use crate::platform::single_instance::SingleInstanceGuard;
use crate::ui::app::{create_audio_and_tray, MixerApp};
use crate::ui::icons::install_fonts;
use crate::ui::theme::WINDOW_WIDTH;

const WINDOW_TITLE: &str = "Volume Mixer";

fn main() -> eframe::Result<()> {
    let Some(_instance_guard) = SingleInstanceGuard::acquire(WINDOW_TITLE) else {
        return Ok(());
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([WINDOW_WIDTH, 240.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);

            let hwnd = extract_hwnd(cc);
            if let Some(h) = hwnd {
                apply_frosted_glass(h);
            }

            let visible = Arc::new(AtomicBool::new(true));
            let quit_requested = Arc::new(AtomicBool::new(false));

            let (audio_worker, tray, _) =
                create_audio_and_tray(cc, hwnd, Arc::clone(&visible), Arc::clone(&quit_requested));

            Ok(Box::new(MixerApp::new(
                cc,
                hwnd,
                audio_worker,
                tray,
                visible,
                quit_requested,
            )))
        }),
    )
}
