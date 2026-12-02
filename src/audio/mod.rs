pub mod icons;
pub mod policy_config;
pub mod wasapi;

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use self::icons::IconCache;
use self::wasapi::WasapiEngine;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppIconData {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSession {
    pub group_id: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
    pub is_system_sounds: bool,
    pub icon_key: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioSnapshot {
    pub devices: Vec<AudioDevice>,
    pub active_device_id: String,
    pub active_device_name: String,
    pub master_volume: f32,
    pub master_muted: bool,
    pub master_peak: f32,
    pub sessions: Vec<AudioSession>,
    pub icons: HashMap<String, AppIconData>,
}

#[derive(Debug)]
pub enum AudioCommand {
    SetMasterVolume(f32),
    SetMasterMute(bool),
    SetSessionVolume { group_id: String, volume: f32 },
    SetSessionMute { group_id: String, muted: bool },
    SwitchDefaultDevice(String),
    Refresh,
    SetVisible(bool),
    Shutdown,
}

pub struct AudioWorkerHandle {
    pub tx: Sender<AudioCommand>,
    pub snapshot: Arc<Mutex<AudioSnapshot>>,
    join_handle: Option<JoinHandle<()>>,
}

impl AudioWorkerHandle {
    pub fn spawn(egui_ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(AudioSnapshot::default()));
        let snapshot_bg = Arc::clone(&snapshot);

        let join_handle = thread::Builder::new()
            .name("wasapi-worker".into())
            .spawn(move || {
                audio_worker_main(rx, snapshot_bg, egui_ctx);
            })
            .expect("failed to spawn audio worker thread");

        Self {
            tx,
            snapshot,
            join_handle: Some(join_handle),
        }
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(AudioCommand::Shutdown);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AudioWorkerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn audio_worker_main(
    rx: Receiver<AudioCommand>,
    snapshot_lock: Arc<Mutex<AudioSnapshot>>,
    egui_ctx: egui::Context,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let mut engine = WasapiEngine::new();
    let mut icon_cache = IconCache::new();
    let mut visible = true;

    let mut current = engine.capture_full(&mut icon_cache);
    publish_snapshot(&snapshot_lock, &current, &egui_ctx);

    let mut last_full_refresh = Instant::now();
    let meter_interval = Duration::from_millis(45);
    let full_refresh_interval = Duration::from_millis(1000);

    loop {
        let cmd = if visible {
            match rx.recv_timeout(meter_interval) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };

        let mut force_full = false;
        let mut should_exit = false;

        if let Some(first_cmd) = cmd {
            handle_command(
                first_cmd,
                &mut engine,
                &mut visible,
                &mut force_full,
                &mut should_exit,
            );
            while !should_exit {
                match rx.try_recv() {
                    Ok(next_cmd) => handle_command(
                        next_cmd,
                        &mut engine,
                        &mut visible,
                        &mut force_full,
                        &mut should_exit,
                    ),
                    Err(_) => break,
                }
            }
        }

        if should_exit {
            break;
        }

        if !visible {
            continue;
        }

        let updated = if force_full || last_full_refresh.elapsed() >= full_refresh_interval {
            last_full_refresh = Instant::now();
            engine.capture_full(&mut icon_cache)
        } else {
            engine.poll_levels(&current)
        };

        if snapshot_changed(&current, &updated) {
            current = updated;
            publish_snapshot(&snapshot_lock, &current, &egui_ctx);
        }
    }

    drop(engine);
    unsafe {
        CoUninitialize();
    }
}

fn handle_command(
    cmd: AudioCommand,
    engine: &mut WasapiEngine,
    visible: &mut bool,
    force_full: &mut bool,
    should_exit: &mut bool,
) {
    match cmd {
        AudioCommand::SetMasterVolume(v) => {
            engine.set_master_volume(v);
        }
        AudioCommand::SetMasterMute(m) => {
            engine.set_master_mute(m);
        }
        AudioCommand::SetSessionVolume { group_id, volume } => {
            engine.set_session_volume(&group_id, volume);
        }
        AudioCommand::SetSessionMute { group_id, muted } => {
            engine.set_session_mute(&group_id, muted);
        }
        AudioCommand::SwitchDefaultDevice(id) => {
            if policy_config::set_default_endpoint(&id) {
                *force_full = true;
            }
        }
        AudioCommand::Refresh => {
            *force_full = true;
        }
        AudioCommand::SetVisible(v) => {
            *visible = v;
            if v {
                *force_full = true;
            }
        }
        AudioCommand::Shutdown => {
            *should_exit = true;
        }
    }
}

fn publish_snapshot(
    lock: &Arc<Mutex<AudioSnapshot>>,
    snapshot: &AudioSnapshot,
    egui_ctx: &egui::Context,
) {
    if let Ok(mut guard) = lock.lock() {
        *guard = snapshot.clone();
    }
    egui_ctx.request_repaint();
}

fn snapshot_changed(prev: &AudioSnapshot, next: &AudioSnapshot) -> bool {
    if prev.active_device_id != next.active_device_id
        || prev.active_device_name != next.active_device_name
        || prev.master_muted != next.master_muted
        || (prev.master_volume - next.master_volume).abs() > 0.002
        || (prev.master_peak - next.master_peak).abs() > 0.015
        || prev.devices != next.devices
        || prev.sessions.len() != next.sessions.len()
    {
        return true;
    }

    for (a, b) in prev.sessions.iter().zip(next.sessions.iter()) {
        if a.group_id != b.group_id
            || a.name != b.name
            || a.muted != b.muted
            || a.icon_key != b.icon_key
            || (a.volume - b.volume).abs() > 0.002
            || (a.peak - b.peak).abs() > 0.015
        {
            return true;
        }
    }

    false
}
