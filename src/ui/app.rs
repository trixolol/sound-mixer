use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2};

use crate::audio::{AppIconData, AudioCommand, AudioSnapshot, AudioWorkerHandle};
use crate::platform::backdrop::hide_window;
use crate::platform::tray::TrayController;
use crate::ui::theme::*;
use crate::ui::widgets::{
    draw_device_switcher, draw_glass_canvas, draw_header, draw_mixer_row, HeaderAction,
    RowInteraction,
};

pub struct MixerApp {
    hwnd: Option<isize>,
    visible: Arc<AtomicBool>,
    quit_requested: Arc<AtomicBool>,
    audio_worker: AudioWorkerHandle,
    _tray: Option<TrayController>,
    snapshot: AudioSnapshot,
    show_devices: bool,
    always_on_top: bool,
    last_window_height: f32,
    textures: HashMap<String, TextureHandle>,
    drag_overrides: HashMap<String, f32>,
}

impl MixerApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        hwnd: Option<isize>,
        audio_worker: AudioWorkerHandle,
        tray: Option<TrayController>,
        visible: Arc<AtomicBool>,
        quit_requested: Arc<AtomicBool>,
    ) -> Self {
        let initial_snapshot = audio_worker
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.window_fill = egui::Color32::TRANSPARENT;
        cc.egui_ctx.set_visuals(visuals);

        Self {
            hwnd,
            visible,
            quit_requested,
            audio_worker,
            _tray: tray,
            snapshot: initial_snapshot,
            show_devices: false,
            always_on_top: true,
            last_window_height: 0.0,
            textures: HashMap::new(),
            drag_overrides: HashMap::new(),
        }
    }

    fn sync_snapshot(&mut self) {
        if let Ok(guard) = self.audio_worker.snapshot.lock() {
            self.snapshot = guard.clone();
        }
    }

    fn ensure_icon_textures(&mut self, ctx: &egui::Context) {
        for (key, icon) in &self.snapshot.icons {
            if !self.textures.contains_key(key) {
                let handle = upload_icon_texture(ctx, key, icon);
                self.textures.insert(key.clone(), handle);
            }
        }
    }

    fn send_audio(&self, cmd: AudioCommand) {
        let _ = self.audio_worker.tx.send(cmd);
    }

    fn hide_to_tray(&self) {
        if let Some(hwnd) = self.hwnd {
            hide_window(hwnd);
            self.visible.store(false, Ordering::SeqCst);
            self.send_audio(AudioCommand::SetVisible(false));
        }
    }

    fn target_window_height(&self) -> f32 {
        let row_count = if self.show_devices {
            self.snapshot.devices.len().max(1)
        } else {
            1 + self.snapshot.sessions.len()
        };

        let rows_height =
            row_count as f32 * ROW_HEIGHT + (row_count.saturating_sub(1)) as f32 * ROW_GAP;
        let body_height = rows_height.min(MAX_BODY_HEIGHT);

        WINDOW_PADDING_TOP + HEADER_HEIGHT + HEADER_GAP + body_height + WINDOW_PADDING_BOTTOM
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.show_devices {
                self.show_devices = false;
            } else {
                self.hide_to_tray();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.send_audio(AudioCommand::Refresh);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.quit_requested.store(true, Ordering::SeqCst);
            self.send_audio(AudioCommand::Shutdown);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for MixerApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_snapshot();
        self.ensure_icon_textures(ctx);
        self.handle_shortcuts(ctx);

        let desired_h = self.target_window_height();
        if (desired_h - self.last_window_height).abs() > 0.5 {
            self.last_window_height = desired_h;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                WINDOW_WIDTH,
                desired_h,
            )));
        }

        let panel_hovered = ctx.input(|i| i.pointer.hover_pos().is_some());

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                draw_glass_canvas(ui.painter(), panel_rect);

                let content_rect = panel_rect.shrink2(Vec2::new(WINDOW_PADDING_X, 0.0));
                let inner_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(content_rect.left(), panel_rect.top() + WINDOW_PADDING_TOP),
                    egui::Pos2::new(
                        content_rect.right(),
                        panel_rect.bottom() - WINDOW_PADDING_BOTTOM,
                    ),
                );

                ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    match draw_header(ui, self.show_devices, self.always_on_top, panel_hovered) {
                        HeaderAction::None => {}
                        HeaderAction::ToggleDeviceSwitcher => {
                            self.show_devices = !self.show_devices;
                            self.send_audio(AudioCommand::Refresh);
                        }
                        HeaderAction::ToggleAlwaysOnTop => {
                            self.always_on_top = !self.always_on_top;
                            let level = if self.always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            };
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                        }
                        HeaderAction::Refresh => {
                            self.send_audio(AudioCommand::Refresh);
                        }
                        HeaderAction::Hide => {
                            self.hide_to_tray();
                        }
                    }

                    ui.add_space(HEADER_GAP);

                    egui::ScrollArea::vertical()
                        .max_height(MAX_BODY_HEIGHT)
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                            if self.show_devices {
                                if let Some(device_id) =
                                    draw_device_switcher(ui, &self.snapshot.devices)
                                {
                                    self.send_audio(AudioCommand::SwitchDefaultDevice(device_id));
                                    self.show_devices = false;
                                }
                            } else {
                                self.render_mixer_rows(ui);
                            }
                        });
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.quit_requested.store(true, Ordering::SeqCst);
        self.audio_worker.shutdown();
    }
}

impl MixerApp {
    fn render_mixer_rows(&mut self, ui: &mut egui::Ui) {
        let master_vol = self
            .drag_overrides
            .get("__master__")
            .copied()
            .unwrap_or(self.snapshot.master_volume);
        let master_muted = self.snapshot.master_muted;
        let master_label = if self.snapshot.active_device_name.is_empty() {
            "Master Audio"
        } else {
            &self.snapshot.active_device_name
        };

        match draw_mixer_row(
            ui,
            "__master__",
            master_label,
            master_vol,
            master_muted,
            self.snapshot.master_peak,
            true,
            None,
        ) {
            RowInteraction::None => {}
            RowInteraction::ToggleMute => {
                self.send_audio(AudioCommand::SetMasterMute(!master_muted));
            }
            RowInteraction::SetVolume(v) => {
                self.drag_overrides.insert(String::from("__master__"), v);
                self.send_audio(AudioCommand::SetMasterVolume(v));
                if master_muted && v > 0.01 {
                    self.send_audio(AudioCommand::SetMasterMute(false));
                }
            }
            RowInteraction::DragEnded => {
                self.drag_overrides.remove("__master__");
            }
        }

        let sessions = self.snapshot.sessions.clone();
        for session in sessions {
            ui.add_space(ROW_GAP);

            let effective_vol = self
                .drag_overrides
                .get(&session.group_id)
                .copied()
                .unwrap_or(session.volume);
            let icon_tex = session
                .icon_key
                .as_deref()
                .and_then(|k| self.textures.get(k));

            match draw_mixer_row(
                ui,
                &session.group_id,
                &session.name,
                effective_vol,
                session.muted,
                session.peak,
                false,
                icon_tex,
            ) {
                RowInteraction::None => {}
                RowInteraction::ToggleMute => {
                    self.send_audio(AudioCommand::SetSessionMute {
                        group_id: session.group_id,
                        muted: !session.muted,
                    });
                }
                RowInteraction::SetVolume(v) => {
                    self.drag_overrides.insert(session.group_id.clone(), v);
                    self.send_audio(AudioCommand::SetSessionVolume {
                        group_id: session.group_id.clone(),
                        volume: v,
                    });
                    if session.muted && v > 0.01 {
                        self.send_audio(AudioCommand::SetSessionMute {
                            group_id: session.group_id,
                            muted: false,
                        });
                    }
                }
                RowInteraction::DragEnded => {
                    self.drag_overrides.remove(&session.group_id);
                }
            }
        }
    }
}

pub fn create_audio_and_tray(
    cc: &eframe::CreationContext<'_>,
    hwnd: Option<isize>,
    visible: Arc<AtomicBool>,
    quit_requested: Arc<AtomicBool>,
) -> (
    AudioWorkerHandle,
    Option<TrayController>,
    Sender<AudioCommand>,
) {
    let audio_worker = AudioWorkerHandle::spawn(cc.egui_ctx.clone());
    let tx = audio_worker.tx.clone();
    let tray = hwnd.and_then(|h| {
        TrayController::spawn(
            h,
            Arc::clone(&visible),
            Arc::clone(&quit_requested),
            tx.clone(),
            cc.egui_ctx.clone(),
        )
    });
    (audio_worker, tray, tx)
}

fn upload_icon_texture(ctx: &egui::Context, key: &str, icon: &AppIconData) -> TextureHandle {
    let image = ColorImage::from_rgba_unmultiplied([icon.width, icon.height], &icon.rgba);
    ctx.load_texture(format!("app_icon_{key}"), image, TextureOptions::LINEAR)
}
