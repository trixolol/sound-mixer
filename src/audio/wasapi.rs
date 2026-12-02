use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use windows::core::{Interface, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eConsole, eRender, AudioSessionStateExpired, IAudioSessionControl, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL, STGM_READ};

use super::icons::{query_process_exe_path, IconCache};
use super::{AudioDevice, AudioSession, AudioSnapshot};

struct SessionBinding {
    simple_volume: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}

pub struct WasapiEngine {
    enumerator: Option<IMMDeviceEnumerator>,
    default_device: Option<IMMDevice>,
    endpoint_volume: Option<IAudioEndpointVolume>,
    endpoint_meter: Option<IAudioMeterInformation>,
    active_device_id: String,
    active_device_name: String,
    session_bindings: HashMap<String, Vec<SessionBinding>>,
    file_desc_cache: HashMap<String, Option<String>>,
}

impl WasapiEngine {
    pub fn new() -> Self {
        let enumerator = unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
        };
        Self {
            enumerator,
            default_device: None,
            endpoint_volume: None,
            endpoint_meter: None,
            active_device_id: String::new(),
            active_device_name: String::from("Output Device"),
            session_bindings: HashMap::new(),
            file_desc_cache: HashMap::new(),
        }
    }

    pub fn capture_full(&mut self, icon_cache: &mut IconCache) -> AudioSnapshot {
        let Some(enumerator) = &self.enumerator else {
            return AudioSnapshot::default();
        };

        let devices = enumerate_render_devices(enumerator);
        let default_device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok() };

        let mut active_id = String::new();
        let mut active_name = String::from("Output Device");
        let mut endpoint_volume = None;
        let mut endpoint_meter = None;

        if let Some(ref dev) = default_device {
            active_id = read_device_id(dev).unwrap_or_default();
            active_name = read_device_friendly_name(dev)
                .or_else(|| {
                    devices
                        .iter()
                        .find(|d| d.id == active_id)
                        .map(|d| d.name.clone())
                })
                .unwrap_or_else(|| String::from("Output Device"));
            endpoint_volume =
                unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok() };
            endpoint_meter = unsafe {
                dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                    .ok()
            };
        }

        let devices_marked = devices
            .into_iter()
            .map(|mut d| {
                d.is_default = d.id == active_id;
                d
            })
            .collect::<Vec<_>>();

        self.default_device = default_device;
        self.endpoint_volume = endpoint_volume;
        self.endpoint_meter = endpoint_meter;
        self.active_device_id = active_id.clone();
        self.active_device_name = active_name.clone();

        let (master_volume, master_muted, master_peak) = self.read_master_state();
        let (sessions, bindings) = self.enumerate_sessions(icon_cache);
        self.session_bindings = bindings;

        AudioSnapshot {
            devices: devices_marked,
            active_device_id: active_id,
            active_device_name: active_name,
            master_volume,
            master_muted,
            master_peak,
            sessions,
            icons: icon_cache.snapshot_icons(),
        }
    }

    pub fn poll_levels(&self, previous: &AudioSnapshot) -> AudioSnapshot {
        let (master_volume, master_muted, master_peak) = self.read_master_state();

        let mut next = previous.clone();
        next.master_volume = master_volume;
        next.master_muted = master_muted;
        next.master_peak = master_peak;

        for session in &mut next.sessions {
            if let Some(bindings) = self.session_bindings.get(&session.group_id) {
                let mut vol_sum = 0.0f32;
                let mut vol_count = 0usize;
                let mut all_muted = !bindings.is_empty();
                let mut max_peak = 0.0f32;

                for b in bindings {
                    if let Ok(v) = unsafe { b.simple_volume.GetMasterVolume() } {
                        vol_sum += v;
                        vol_count += 1;
                    }
                    if let Ok(m) = unsafe { b.simple_volume.GetMute() } {
                        if !m.as_bool() {
                            all_muted = false;
                        }
                    }
                    if let Some(ref meter) = b.meter {
                        if let Ok(p) = unsafe { meter.GetPeakValue() } {
                            max_peak = max_peak.max(p);
                        }
                    }
                }

                if vol_count > 0 {
                    session.volume = clamp_unit(vol_sum / vol_count as f32);
                }
                session.muted = all_muted;
                session.peak = clamp_unit(max_peak);
            }
        }

        next
    }

    pub fn set_master_volume(&self, volume: f32) {
        if let Some(ref ep) = self.endpoint_volume {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(clamp_unit(volume), std::ptr::null());
            }
        }
    }

    pub fn set_master_mute(&self, muted: bool) {
        if let Some(ref ep) = self.endpoint_volume {
            unsafe {
                let _ = ep.SetMute(muted, std::ptr::null());
            }
        }
    }

    pub fn set_session_volume(&self, group_id: &str, volume: f32) {
        if let Some(bindings) = self.session_bindings.get(group_id) {
            let clamped = clamp_unit(volume);
            for b in bindings {
                unsafe {
                    let _ = b.simple_volume.SetMasterVolume(clamped, std::ptr::null());
                }
            }
        }
    }

    pub fn set_session_mute(&self, group_id: &str, muted: bool) {
        if let Some(bindings) = self.session_bindings.get(group_id) {
            for b in bindings {
                unsafe {
                    let _ = b.simple_volume.SetMute(muted, std::ptr::null());
                }
            }
        }
    }

    fn read_master_state(&self) -> (f32, bool, f32) {
        let volume = self
            .endpoint_volume
            .as_ref()
            .and_then(|ep| unsafe { ep.GetMasterVolumeLevelScalar().ok() })
            .map(clamp_unit)
            .unwrap_or(1.0);

        let muted = self
            .endpoint_volume
            .as_ref()
            .and_then(|ep| unsafe { ep.GetMute().ok() })
            .map(|b| b.as_bool())
            .unwrap_or(false);

        let peak = self
            .endpoint_meter
            .as_ref()
            .and_then(|m| unsafe { m.GetPeakValue().ok() })
            .map(clamp_unit)
            .unwrap_or(0.0);

        (volume, muted, peak)
    }

    fn enumerate_sessions(
        &mut self,
        icon_cache: &mut IconCache,
    ) -> (Vec<AudioSession>, HashMap<String, Vec<SessionBinding>>) {
        let Some(ref dev) = self.default_device else {
            return (Vec::new(), HashMap::new());
        };

        let Ok(manager) = (unsafe { dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
        else {
            return (Vec::new(), HashMap::new());
        };

        let Ok(session_enum) = (unsafe { manager.GetSessionEnumerator() }) else {
            return (Vec::new(), HashMap::new());
        };

        let count = unsafe { session_enum.GetCount().unwrap_or(0) };
        let mut raw_entries: Vec<(RawSessionSample, SessionBinding)> = Vec::new();

        for idx in 0..count {
            let Ok(control): Result<IAudioSessionControl, _> =
                (unsafe { session_enum.GetSession(idx) })
            else {
                continue;
            };

            let state = unsafe { control.GetState() };
            if matches!(state, Ok(s) if s == AudioSessionStateExpired) {
                continue;
            }

            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(simple_volume) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let meter = control.cast::<IAudioMeterInformation>().ok();

            let is_system_sounds = unsafe { control2.IsSystemSoundsSession() }.0 == 0;
            let pid = unsafe { control2.GetProcessId().unwrap_or(0) };
            let raw_display = unsafe {
                control
                    .GetDisplayName()
                    .ok()
                    .and_then(|p| {
                        let s = p.to_string().ok();
                        windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast()));
                        s
                    })
                    .unwrap_or_default()
            };

            let exe_path = if is_system_sounds {
                None
            } else {
                query_process_exe_path(pid)
            };

            let file_desc = exe_path
                .as_deref()
                .and_then(|p| self.lookup_file_description(p));

            if let Some(ref path) = exe_path {
                let _ = icon_cache.get_or_extract(path);
            }

            let name = format_display_name(
                is_system_sounds,
                &raw_display,
                file_desc.as_deref(),
                exe_path.as_deref(),
            );

            let group_id = compute_group_id(is_system_sounds, exe_path.as_deref(), &name, pid);

            let volume = unsafe { simple_volume.GetMasterVolume().unwrap_or(1.0) };
            let muted = unsafe {
                simple_volume
                    .GetMute()
                    .map(|b| b.as_bool())
                    .unwrap_or(false)
            };
            let peak = meter
                .as_ref()
                .and_then(|m| unsafe { m.GetPeakValue().ok() })
                .unwrap_or(0.0);

            raw_entries.push((
                RawSessionSample {
                    group_id,
                    name,
                    volume: clamp_unit(volume),
                    muted,
                    peak: clamp_unit(peak),
                    is_system_sounds,
                    icon_key: exe_path,
                },
                SessionBinding {
                    simple_volume,
                    meter,
                },
            ));
        }

        let mut bindings: HashMap<String, Vec<SessionBinding>> = HashMap::new();
        let mut samples = Vec::with_capacity(raw_entries.len());
        for (sample, binding) in raw_entries {
            bindings
                .entry(sample.group_id.clone())
                .or_default()
                .push(binding);
            samples.push(sample);
        }

        let sessions = group_session_samples(samples);
        (sessions, bindings)
    }

    fn lookup_file_description(&mut self, exe_path: &str) -> Option<String> {
        if let Some(cached) = self.file_desc_cache.get(exe_path) {
            return cached.clone();
        }
        let desc = read_exe_file_description(exe_path);
        self.file_desc_cache
            .insert(exe_path.to_string(), desc.clone());
        desc
    }
}

#[derive(Clone, Debug)]
pub struct RawSessionSample {
    pub group_id: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
    pub is_system_sounds: bool,
    pub icon_key: Option<String>,
}

pub fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

pub fn format_volume_percent(volume: f32) -> u8 {
    (clamp_unit(volume) * 100.0).round() as u8
}

pub fn compute_group_id(
    is_system_sounds: bool,
    exe_path: Option<&str>,
    resolved_name: &str,
    pid: u32,
) -> String {
    if is_system_sounds {
        return String::from("system_sounds");
    }
    if let Some(path) = exe_path {
        let lower = path.to_ascii_lowercase();
        if !lower.is_empty() {
            return format!("exe:{lower}");
        }
    }
    if !resolved_name.is_empty() {
        return format!("name:{}", resolved_name.to_ascii_lowercase());
    }
    format!("pid:{pid}")
}

pub fn format_display_name(
    is_system_sounds: bool,
    session_display_name: &str,
    file_description: Option<&str>,
    exe_path: Option<&str>,
) -> String {
    if is_system_sounds {
        return String::from("System Sounds");
    }

    let trimmed = session_display_name.trim();
    if !trimmed.is_empty() && !trimmed.starts_with('@') {
        return trimmed.to_string();
    }

    if let Some(desc) = file_description {
        let desc_trimmed = desc.trim();
        if !desc_trimmed.is_empty() {
            return desc_trimmed.to_string();
        }
    }

    if let Some(path) = exe_path {
        if let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str()) {
            return prettify_exe_stem(stem);
        }
    }

    String::from("Audio Stream")
}

fn prettify_exe_stem(stem: &str) -> String {
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => {
            let mut out = first.to_uppercase().to_string();
            out.push_str(chars.as_str());
            out
        }
        None => String::from("Audio Stream"),
    }
}

pub fn group_session_samples(samples: Vec<RawSessionSample>) -> Vec<AudioSession> {
    struct Accumulator {
        name: String,
        vol_sum: f32,
        count: usize,
        all_muted: bool,
        max_peak: f32,
        is_system_sounds: bool,
        icon_key: Option<String>,
    }

    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, Accumulator> = HashMap::new();

    for sample in samples {
        let entry = map.entry(sample.group_id.clone()).or_insert_with(|| {
            order.push(sample.group_id.clone());
            Accumulator {
                name: sample.name.clone(),
                vol_sum: 0.0,
                count: 0,
                all_muted: true,
                max_peak: 0.0,
                is_system_sounds: sample.is_system_sounds,
                icon_key: sample.icon_key.clone(),
            }
        });
        entry.vol_sum += clamp_unit(sample.volume);
        entry.count += 1;
        if !sample.muted {
            entry.all_muted = false;
        }
        entry.max_peak = entry.max_peak.max(clamp_unit(sample.peak));
        if entry.icon_key.is_none() && sample.icon_key.is_some() {
            entry.icon_key = sample.icon_key;
        }
    }

    let mut sessions: Vec<AudioSession> = order
        .into_iter()
        .filter_map(|group_id| {
            let acc = map.remove(&group_id)?;
            Some(AudioSession {
                group_id,
                name: acc.name,
                volume: clamp_unit(acc.vol_sum / acc.count.max(1) as f32),
                muted: acc.all_muted,
                peak: clamp_unit(acc.max_peak),
                is_system_sounds: acc.is_system_sounds,
                icon_key: acc.icon_key,
            })
        })
        .collect();

    sessions.sort_by(|a, b| {
        a.is_system_sounds.cmp(&b.is_system_sounds).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });

    sessions
}

fn enumerate_render_devices(enumerator: &IMMDeviceEnumerator) -> Vec<AudioDevice> {
    let Ok(collection) = (unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) })
    else {
        return Vec::new();
    };

    let count = unsafe { collection.GetCount().unwrap_or(0) };
    let mut devices = Vec::with_capacity(count as usize);

    for i in 0..count {
        let Ok(dev) = (unsafe { collection.Item(i) }) else {
            continue;
        };
        let Some(id) = read_device_id(&dev) else {
            continue;
        };
        let name = read_device_friendly_name(&dev).unwrap_or_else(|| String::from("Audio Device"));
        devices.push(AudioDevice {
            id,
            name,
            is_default: false,
        });
    }

    devices
}

fn read_device_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let pwstr = device.GetId().ok()?;
        let s = pwstr.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0.cast()));
        s
    }
}

fn read_device_friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let prop = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let text = prop.to_string();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

fn read_exe_file_description(exe_path: &str) -> Option<String> {
    let mut wide_path: Vec<u16> = exe_path.encode_utf16().collect();
    wide_path.push(0);

    unsafe {
        let mut dummy = 0u32;
        let size = GetFileVersionInfoSizeW(PCWSTR(wide_path.as_ptr()), Some(&mut dummy));
        if size == 0 {
            return None;
        }

        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(
            PCWSTR(wide_path.as_ptr()),
            0,
            size,
            buf.as_mut_ptr().cast::<c_void>(),
        )
        .is_err()
        {
            return None;
        }

        let mut trans_ptr: *mut c_void = std::ptr::null_mut();
        let mut trans_len = 0u32;
        let trans_query: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        if VerQueryValueW(
            buf.as_ptr().cast::<c_void>(),
            PCWSTR(trans_query.as_ptr()),
            &mut trans_ptr,
            &mut trans_len,
        )
        .as_bool()
            && trans_len >= 4
            && !trans_ptr.is_null()
        {
            let pair = std::slice::from_raw_parts(trans_ptr as *const u16, 2);
            let sub_block = format!(
                "\\StringFileInfo\\{:04x}{:04x}\\FileDescription\0",
                pair[0], pair[1]
            );
            if let Some(desc) = query_version_string(&buf, &sub_block) {
                return Some(desc);
            }
        }

        for fallback in [
            "\\StringFileInfo\\040904b0\\FileDescription\0",
            "\\StringFileInfo\\040904e4\\FileDescription\0",
        ] {
            if let Some(desc) = query_version_string(&buf, fallback) {
                return Some(desc);
            }
        }
    }

    None
}

unsafe fn query_version_string(buf: &[u8], sub_block: &str) -> Option<String> {
    let wide: Vec<u16> = sub_block.encode_utf16().collect();
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    if VerQueryValueW(
        buf.as_ptr().cast::<c_void>(),
        PCWSTR(wide.as_ptr()),
        &mut ptr,
        &mut len,
    )
    .as_bool()
        && len > 1
        && !ptr.is_null()
    {
        let slice = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let text = String::from_utf16_lossy(slice)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_clamp_and_percentage() {
        assert_eq!(format_volume_percent(-0.2), 0);
        assert_eq!(format_volume_percent(0.0), 0);
        assert_eq!(format_volume_percent(0.554), 55);
        assert_eq!(format_volume_percent(0.714), 71);
        assert_eq!(format_volume_percent(1.4), 100);
        assert_eq!(format_volume_percent(f32::NAN), 0);
    }

    #[test]
    fn display_name_resolution_order() {
        assert_eq!(
            format_display_name(
                true,
                "@%SystemRoot%\\System32\\AudioSrv.Dll,-202",
                None,
                None
            ),
            "System Sounds"
        );
        assert_eq!(
            format_display_name(
                false,
                "Spotify",
                Some("Spotify Music"),
                Some("C:\\Spotify\\Spotify.exe")
            ),
            "Spotify"
        );
        assert_eq!(
            format_display_name(
                false,
                "@%SystemRoot%\\resource.dll,-1",
                Some("Firefox"),
                Some("C:\\Program Files\\Mozilla Firefox\\firefox.exe")
            ),
            "Firefox"
        );
        assert_eq!(
            format_display_name(false, "", None, Some("C:\\Apps\\discord.exe")),
            "Discord"
        );
    }

    #[test]
    fn session_grouping_merges_multiple_streams_per_app() {
        let samples = vec![
            RawSessionSample {
                group_id: "exe:c:\\firefox.exe".into(),
                name: "Firefox".into(),
                volume: 0.50,
                muted: false,
                peak: 0.25,
                is_system_sounds: false,
                icon_key: Some("C:\\firefox.exe".into()),
            },
            RawSessionSample {
                group_id: "exe:c:\\firefox.exe".into(),
                name: "Firefox".into(),
                volume: 0.60,
                muted: true,
                peak: 0.72,
                is_system_sounds: false,
                icon_key: None,
            },
            RawSessionSample {
                group_id: "system_sounds".into(),
                name: "System Sounds".into(),
                volume: 0.80,
                muted: false,
                peak: 0.0,
                is_system_sounds: true,
                icon_key: None,
            },
            RawSessionSample {
                group_id: "exe:c:\\spotify.exe".into(),
                name: "Spotify".into(),
                volume: 0.71,
                muted: false,
                peak: 0.40,
                is_system_sounds: false,
                icon_key: Some("C:\\spotify.exe".into()),
            },
        ];

        let grouped = group_session_samples(samples);
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[0].name, "Firefox");
        assert!((grouped[0].volume - 0.55).abs() < 0.001);
        assert!(!grouped[0].muted);
        assert!((grouped[0].peak - 0.72).abs() < 0.001);
        assert_eq!(grouped[0].icon_key.as_deref(), Some("C:\\firefox.exe"));

        assert_eq!(grouped[1].name, "Spotify");
        assert_eq!(grouped[2].name, "System Sounds");
        assert!(grouped[2].is_system_sounds);
    }
}
