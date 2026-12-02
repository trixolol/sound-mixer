# Architecture

## Overview

Sound Mixer separates window rendering, Win32 system tray management, and COM audio interaction onto dedicated threads so the UI remains responsive and idle background overhead remains near zero.

```text
+-------------------+      AudioCommand       +----------------------+
|   egui / eframe   | ----------------------> |  WASAPI Worker (MTA) |
|    UI Thread      |                         |  - IMMDeviceEnum     |
|                   | <---------------------- |  - AudioSessions     |
+-------------------+   Arc<Mutex<Snapshot>>  |  - IconCache (GDI)   |
         ^                                    +----------------------+
         | HWND / Repaint
+-------------------+
| Win32 Tray Thread |
|  Shell_NotifyIcon |
+-------------------+
```

## Module Breakdown

### `src/main.rs`
Configures the borderless, transparent, fixed-width `eframe` viewport (`glow` OpenGL backend), acquires the `Local\SoundMixerSingleInstance` named mutex so launching a second instance focuses the existing window, applies the native backdrop, and boots the audio and tray workers.

### `src/platform/`
- **`backdrop.rs`**: Extracts the Win32 `HWND` via `raw-window-handle`, extends the DWM frame into the client area (`DwmExtendFrameIntoClientArea` with `-1` margins), enables rounded corners (`DWMWCP_ROUND`), suppresses the system border (`DWMWA_COLOR_NONE`), and sets `DWMWA_SYSTEMBACKDROP_TYPE` to `DWMSBT_TRANSIENTWINDOW`. On older Windows 10 builds where `DWMWA_SYSTEMBACKDROP_TYPE` is unsupported, it dynamically resolves `SetWindowCompositionAttribute` from `user32.dll` and applies `ACCENT_ENABLE_ACRYLICBLURBEHIND`.
- **`single_instance.rs`**: Uses `CreateMutexW` and `FindWindowW` to enforce single-instance execution.
- **`tray.rs`**: Runs a minimal Win32 message loop (`GetMessageW` / `DispatchMessageW`) managing a `Shell_NotifyIconW` icon generated programmatically with `CreateIconIndirect`. Left-clicks toggle window visibility and wake/sleep the audio poller; right-clicks present a native Win32 popup menu.

### `src/audio/`
- **`mod.rs`**: Owns the `wasapi-worker` thread initialized with `COINIT_MULTITHREADED`. While the mixer window is hidden (`visible == false`), the worker blocks indefinitely on `mpsc::Receiver::recv()`, consuming 0% CPU. While visible, it polls peak meters and volume levels every 45 ms and refreshes full session/device enumeration every 1000 ms (or immediately on command), notifying `egui` only when visible state changes.
- **`wasapi.rs`**: Queries `IMMDeviceEnumerator` for active `eRender` endpoints and default `eConsole` output, reads `IAudioEndpointVolume` and `IAudioMeterInformation`, and enumerates `IAudioSessionManager2` sessions. Sessions belonging to the same executable path (such as multi-process browsers) are grouped into a single mixer row with averaged volume and peak maximum, while volume and mute commands fan out across all grouped `ISimpleAudioVolume` instances. Display names resolve in priority order: System Sounds label, session display name (ignoring indirect `@` resource strings), executable `FileDescription` version info, and formatted executable stem.
- **`policy_config.rs`**: Implements a minimal COM vtable wrapper around Windows `IPolicyConfig` (`SetDefaultEndpoint` across `eConsole`, `eMultimedia`, and `eCommunications`) for switching the default system playback device without external dependencies.
- **`icons.rs`**: Resolves process image paths (`QueryFullProcessImageNameW`), extracts 32x32 icons via `SHGetFileInfoW`, converts `ICONINFO` bitmaps (`GetDIBits` + monochrome mask fallback) to RGBA, and caches them once per executable path.

### `src/ui/`
- **`icons.rs`**: Embeds `assets/Phosphor-Fill.ttf` into the binary and loads system `SegUIVar.ttf` / `segoeui.ttf` for proportional text.
- **`theme.rs`**: Defines translucent glass washes, warm ambient lighting overlays, specular borders, and luminous capsule colors.
- **`widgets.rs`**: Renders custom side-by-side glass pills, recessed slider tracks with left-aligned numeric readouts, subtle live peak luminescence, and the inline output device switcher.
- **`app.rs`**: Synchronizes snapshots, caches GPU `TextureHandle` instances per executable icon, holds local drag overrides to eliminate slider jitter, and dynamically resizes viewport height to match active rows.
