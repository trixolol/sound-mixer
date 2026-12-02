# Sound Mixer

A lightweight, native Windows volume mixer written in Rust with a frosted-glass spatial UI.

## Overview

Sound Mixer provides per-application audio control, master volume and mute toggles, live output level feedback, and fast playback device switching in a minimal floating overlay designed around Windows Desktop Acrylic composition.

## Design Characteristics

- **Frosted glass**: Native Windows 11 DWM Acrylic (`DWMSBT_TRANSIENTWINDOW`) with a Windows 10 `SetWindowCompositionAttribute` fallback.
- **Floating UI**: Frameless, borderless window with native rounded corners and elevation shadow.
- **Spatial computing aesthetic**: Translucent glass layers, subtle inner specular rims, and luminous volume bars with live peak feedback.
- **Soft rounded corners**: Capsule-shaped app rows, recessed slider tracks, and rounded panel geometry.
- **Ambient lighting**: Warm top-left surface sheen balanced with subtle lower-edge dimming.
- **Minimal typography**: System Segoe UI paired with embedded `Phosphor-Fill.ttf` vector glyphs.
- **Low resource footprint**: Reactive UI repainting and suspended WASAPI polling when hidden in the system tray.

## Requirements

- Windows 10 (1809+) or Windows 11
- Rust toolchain (`1.80+` recommended, edition 2021)

## Building and Running

```powershell
cargo build --release
.\target\release\sound-mixer.exe
```

To run tests:

```powershell
cargo test
```

## Controls and Shortcuts

| Input | Action |
| --- | --- |
| Drag header | Move the mixer window |
| Click app/device pill | Toggle mute for that stream or master output |
| Click or drag volume bar | Set volume level (`0` to `100`) |
| Mouse wheel over volume bar | Adjust volume by `2%` (`5%` with `Shift`) |
| Top-right waveform button | Switch between mixer view and output device selector |
| Pin button | Toggle always-on-top window level |
| Refresh button / `R` | Re-enumerate active audio sessions and devices |
| Close button / `Esc` | Hide window to the system tray (or exit device view) |
| Tray left-click | Show or hide the mixer window |
| Tray right-click | Context menu (`Show / Hide Volume Mixer`, `Quit`) |
| `Ctrl+Q` | Quit application |

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) for details on the threading model, WASAPI session grouping, `IPolicyConfig` endpoint switching, and DWM backdrop integration.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and pull request guidelines.

## License

Released under the [MIT License](LICENSE). Third-party font notices are documented in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
