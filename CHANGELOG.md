# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added
- Native Windows WASAPI audio engine with master output control, per-application session grouping, and live peak meters.
- Default output device enumeration and switching via Windows `IPolicyConfig`.
- Frosted-glass spatial UI using Windows 11 DWM Desktop Acrylic (`DWMSBT_TRANSIENTWINDOW`) with a Windows 10 `SetWindowCompositionAttribute` fallback.
- Rounded capsule layout with mute-on-click app pills, luminous volume bars, mouse-wheel fine adjustment, and extracted executable icons.
- Embedded `Phosphor-Fill.ttf` icon font and system Segoe UI typography.
- Single-instance enforcement and Win32 system tray integration with zero-polling idle suspension when hidden.
