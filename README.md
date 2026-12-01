<div align="center">

# WindowWings

**Native Windows utility for virtual display zones, fast window snapping, and GPU-accelerated region sharing.**

[![Windows CI](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml/badge.svg)](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0078D4)
![Rust](https://img.shields.io/badge/rust-1.84%2B-orange)

**English** · [简体中文](README.zh-CN.md)

</div>

---

**WindowWings** is a lightweight, native Windows desktop tool written in Rust (Win32 + Direct2D). It divides your monitors into custom zones so maximized and compatible borderless-fullscreen windows stay contained within their assigned region—without installing any virtual display driver.

<p align="center">
  <img src="docs/images/flyout-en.png" alt="WindowWings Tray Flyout in Light and Dark themes" width="760">
</p>

## Features

- **Zone-Contained Maximize & Fullscreen** — Keep maximized windows (including title-bar double-click) and compatible borderless-fullscreen apps inside their zone, and cleanly restore them to their previous size and position.
- **2D Visual Layout Editor** — Includes built-in presets (`100%`, `50 / 50`, equal thirds, and `25 / 50 / 25`) plus a visual editor with vertical/horizontal splits, merging, quick templates, draggable shared dividers, and live desktop preview.
- **Shift+Drag Snapping & Global Hotkeys** — Hold `Shift` while dragging a window title bar to highlight and snap into any zone, or move windows across zones and monitors with customizable hotkeys.
- **Region Sharing (Mirror Windows)** — Share one or more zones across monitors as standalone GPU-cropped mirror windows (via Windows Graphics Capture or DXGI Desktop Duplication) that work directly with Zoom, Microsoft Teams, Google Meet, and OBS. Local overlays and badges are excluded from capture.
- **Multi-Monitor & Mixed-DPI Ready** — Configure layouts, enable/disable zoning, and toggle taskbar coverage independently per monitor, with automatic handling for monitor hot-plugging and DPI changes.
- **Lightweight Native UI** — Ships as a portable single executable with Light/Dark/System themes, 6 accent colors, customizable zone borders, system tray controls, and English / Simplified Chinese UI.

## Screenshots

### 2D Layout Editor

Split, merge, and drag shared dividers with pixel-accurate dimensions and live desktop preview.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-en-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/editor-en-light.png">
    <img src="docs/images/editor-en-light.png" alt="WindowWings 2D Layout Editor" width="840">
  </picture>
</p>

### Multi-Monitor Settings

Inspect physical display topology and configure layouts, zoning, and taskbar coverage independently per monitor.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-monitors-en-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/settings-monitors-en-light.png">
    <img src="docs/images/settings-monitors-en-light.png" alt="WindowWings Multi-Monitor Settings" width="800">
  </picture>
</p>

## Getting Started

### Download

Choose a Windows 10 or 11 (x64) download from [GitHub Releases](https://github.com/ssp97/WindowWings/releases/latest).

- **Installer** (`WindowWings-Setup-x64.exe`, when available). Installs for the current user and adds a Start menu shortcut. Run a newer installer to upgrade, or remove the app from Windows Settings under **Apps**. Uninstalling keeps your WindowWings settings.
- **Portable** (`WindowWings.exe`). Download and run it directly.

For development builds, open the latest passing `main` run and look for `WindowWings-setup-windows-x64` and `WindowWings-windows-x64` in **Artifacts**. [Windows CI](https://github.com/ssp97/WindowWings/actions/workflows/ci.yml)

### Build from Source

**Requirements:** Windows 10 or 11 (x64), Rust 1.84+ (`x86_64-pc-windows-msvc` toolchain), MSVC linker, and the Windows SDK.

```powershell
git clone https://github.com/ssp97/WindowWings.git
cd WindowWings
cargo build --release
.\target\release\WindowWings.exe
```

To build the installer, install Inno Setup 6.3 or newer and run the following from the repository root.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
.\installer\build.ps1
```

The installer is written to `target/installer/WindowWings-Setup-x64.exe`. Pushing a `vX.Y.Z` tag that matches the Cargo package version publishes both executables to GitHub Releases after CI passes.

## Quick Start

1. **Choose a layout** — On first launch, every monitor defaults to `100%` so your desktop remains untouched. Click the WindowWings tray icon to pick a layout (such as `50 / 50`) or open the **Layout Editor** to create your own.
2. **Snap and arrange windows** — Hold `Shift` and drag any window's title bar into a zone, or use `Ctrl + Alt + W/A/S/D` to move the active window between zones and monitors.
3. **Maximize inside a zone** — Double-click a regular window's title bar to maximize it within its current zone; double-click again to restore its original size and position.
4. **Share a zone** — Click a zone in the tray flyout preview (or press `Ctrl + Alt + 1`–`3`) to start or stop a mirror window for that region, then select the mirror window in your meeting or streaming app.

The interface follows the Windows display language by default. Choose English or Simplified Chinese in **Settings → Appearance → Interface Language** to switch immediately.

## Default Shortcuts

All keyboard shortcuts can be rebound or unbound in **Settings → Hotkeys** (with built-in conflict detection).

| Shortcut | Action |
| --- | --- |
| `Shift` + Drag | Highlight target zone and snap window on release |
| `Ctrl + Alt + W / A / S / D` | Move active window Up / Left / Down / Right (supports cross-monitor) |
| `Ctrl + Alt + R` | Toggle zone enforcement (Active / Paused) |
| `Ctrl + Alt + Z` | Toggle desktop zone borders |
| `Ctrl + Alt + C` | Cycle layout on the active monitor |
| `Ctrl + Alt + 1 / 2 / 3` | Toggle region sharing for Zone 1 / 2 / 3 on the active monitor |

## Managing Elevated Windows

Because of Windows UIPI restrictions, managing windows that run as Administrator (such as Task Manager) requires WindowWings to run with elevated privileges:

- **One-time elevation:** Right-click the WindowWings system tray icon, choose **Restart as Administrator**, and approve the Windows UAC prompt.
- **Automatic on startup:** Enable **Run as administrator on startup** under **Settings → General**. If you cancel the UAC prompt on launch, WindowWings will still start normally with standard privileges.

## Configuration & Migration

- **Data location:** Settings (`settings.json`) and diagnostic logs are stored in `%APPDATA%\WindowWings`.
- **Upgrading from SplitSpace:** WindowWings automatically imports your existing SplitSpace settings on first launch. If launch-on-login was previously enabled, placing `WindowWings.exe` in the same directory automatically updates the Windows startup entry.

## Compatibility & Roadmap

WindowWings operates purely on window geometry without installing a virtual display driver, keeping your Windows display topology intact. DirectX exclusive fullscreen apps are outside the scope of this driverless approach.

For the full feature baseline, browser fullscreen and conferencing app acceptance criteria, and development milestones, see the [Development Roadmap](docs/roadmap.md) *(in Chinese)*.

## Acknowledgments

WindowWings is an independent Rust implementation inspired by the desktop workflow publicly documented by [VirtualZones](https://virtualzones.cc/docs/), built from scratch with its own native Win32/Direct2D interface and visual design.
