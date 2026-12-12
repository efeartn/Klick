<div align="center">

<img src="assets/icon.png" alt="Klick logo" width="84" />

# Klick

**Fast, clean, ad-free desktop auto-clicker for Windows, macOS, and Linux.**

Built in Rust for instant startup, natural human-like timing, multi-point click sequences, a compact Mini-HUD, and instant panic stops—with zero bloatware or sketchy installers.

[![Website](https://img.shields.io/badge/Website-efeartn.github.io%2FKlick-10A37F)](https://efeartn.github.io/Klick/)
[![Latest Release](https://img.shields.io/github/v/release/efeartn/Klick?color=10A37F&label=Release)](https://github.com/efeartn/Klick/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/efeartn/Klick/total?color=10A37F&label=Downloads)](https://github.com/efeartn/Klick/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20(Wayland%20%2F%20X11)-52525B)](#download--quick-start)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue.svg)](LICENSE)

[![Windows Installer](https://img.shields.io/badge/Windows%20Installer-Klick--Setup.exe-10A37F?style=for-the-badge&logo=windows)](https://github.com/efeartn/Klick/releases/latest/download/Klick-Setup.exe)
&nbsp;
[![macOS](https://img.shields.io/badge/macOS-Klick--macOS.zip-27272A?style=for-the-badge&logo=apple)](https://github.com/efeartn/Klick/releases/latest/download/Klick-macOS.zip)
&nbsp;
[![Linux](https://img.shields.io/badge/Linux-Klick--Linux.zip-27272A?style=for-the-badge&logo=linux)](https://github.com/efeartn/Klick/releases/latest/download/Klick-Linux.zip)
&nbsp;
[![Website](https://img.shields.io/badge/Project%20Site-Open-142923?style=for-the-badge)](https://efeartn.github.io/Klick/)

</div>

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <strong>Carbon Dark Mode</strong><br/><br/>
      <img src="docs/screenshots/app-dark.png" alt="Klick Carbon Dark Mode" width="360" />
    </td>
    <td align="center" width="50%">
      <strong>Carbon Light Mode</strong><br/><br/>
      <img src="docs/screenshots/app-light.png" alt="Klick Carbon Light Mode" width="360" />
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <strong>Compact Mini-HUD</strong><br/><br/>
      <img src="docs/screenshots/mini-hud.png" alt="Klick Compact Mini-HUD" width="340" />
    </td>
  </tr>
</table>

<details>
<summary>More screenshots (Windows Programs Setup &amp; Auto-Updater)</summary>
<br/>
<table>
  <tr>
    <td align="center" width="50%">
      <strong>Windows Programs Setup</strong><br/><br/>
      <img src="docs/screenshots/setup-prompt.png" alt="Klick Windows Setup Dialog" width="340" />
    </td>
    <td align="center" width="50%">
      <strong>Automatic Update Prompt</strong><br/><br/>
      <img src="docs/screenshots/update-prompt.png" alt="Klick Update Prompt" width="340" />
    </td>
  </tr>
</table>
</details>

---

## Why Klick?

- **100% Clean & Open Source (`~5 MB`):** Ships as a standalone native Rust binary with zero adware, zero bundled offers, zero telemetry, and instant startup (`< 200 ms`).
- **Natural Humanizer:** Smooth out robotic intervals with Gaussian timing jitter, realistic hold durations, and zero-drift pixel spread (`Spread ± px`).
- **Multi-Point Sequences & Timers:** Pick up to **32 screen coordinates** in order using the fullscreen crosshair picker, stop after an exact click count, or set an auto-stop timer up to `24 hr`.
- **Compact Always-On-Top Mini-HUD:** Collapse the full window into a slim floating control bar with live CPS, progress, and active `#N/M` sequence step tracking.
- **Built-In Panic Failsafes:** Press **`Esc`**, tap your trigger hotkey (**`F6`** by default, plus **`Mouse4`/`Mouse5`** support), or move your pointer to the top-left corner `(0, 0)` to stop immediately—with guaranteed button release and a 2-second arming countdown in `Follow Cursor` mode.
- **Responsive Across Desktops:** Works cleanly on Windows (including high-DPI tiling and AltSnap/Win+Alt drag-resize), macOS, and Linux (**Wayland/Hyprland** & **X11**).

---

## How Klick Compares

| Feature | **Klick** | Legacy Windows Clickers | Scripts (AHK / ydotool) |
| --- | --- | --- | --- |
| **Open source & zero adware** | Yes (`GPL-3.0`, public CI) | Closed source / ad-mirror risks | Depends on script |
| **Windows, macOS & Linux (Wayland + X11)** | Native on all three | Windows only | OS-specific rewrites |
| **Modern Dark/Light UI + Mini-HUD** | Yes + live CPS sparkline | Dated fixed dialogs | CLI / manual editing |
| **Humanizer jitter, hold duty & spread** | Built-in sliders & preset | Basic fixed intervals | Must code math yourself |
| **Multi-point click sequences (up to 32)** | Visual crosshair picker | Single coordinate only | Manual pixel editing |
| **Built-in panic failsafes & release guard** | `Esc`, corner `(0, 0)`, auto-release | Hotkey only | Must wire manually |
| **Ready in 10 seconds with no coding** | Download, launch, press `F6` | Simple UI | Requires scripting |

---

## Download & Quick Start

| Platform | Package | Notes |
| --- | --- | --- |
| **Windows (Installer)** | [`Klick-Setup.exe`](https://github.com/efeartn/Klick/releases/latest/download/Klick-Setup.exe) | **Recommended.** Installs to `%LOCALAPPDATA%\Programs\Klick`, registers Start Menu & Installed Apps without admin UAC prompts, and enables automatic self-updates. |
| **Windows (Portable)** | [`Klick-Windows.zip`](https://github.com/efeartn/Klick/releases/latest/download/Klick-Windows.zip) | Extract and run `Klick.exe`. Click **Setup** in the header anytime to install into Windows Programs. |
| **macOS** | [`Klick-macOS.zip`](https://github.com/efeartn/Klick/releases/latest/download/Klick-macOS.zip) | Unzip `Klick.app`. Grant **Accessibility** access under *System Settings → Privacy & Security* for global hotkeys and mouse injection. |
| **Linux (Wayland / Hyprland & X11)** | [`Klick-Linux.zip`](https://github.com/efeartn/Klick/releases/latest/download/Klick-Linux.zip) | Unzip and run `./Klick`. Works on **X11 / Xorg** immediately and natively on **Hyprland / Wayland** (see one-time setup below). |

### Quick Start

1. Download and launch the package for your OS (`Follow Cursor`, `10 ms` / `~100 CPS`, and `F6` work immediately).
2. Press **`F6`** (or click **START**) to begin—scaling from `1 click/hour` up to `1,000 CPS`.
3. Press **`Esc`** or fling your pointer to `(0, 0)` at the top-left of your display to panic-stop anytime.

---

## Security, SmartScreen & FAQ

- **Why does Windows SmartScreen or macOS Gatekeeper show a warning on first launch?**
  Indie open-source apps without a paid commercial code-signing certificate show an "unrecognized app" prompt while building reputation. On Windows, click **More info** → **Run anyway**. On macOS, right-click `Klick.app` → **Open** (or allow in *System Settings → Privacy & Security*). Every official download is compiled transparently from source by [GitHub Actions](https://github.com/efeartn/Klick/actions).
- **How are updates verified?**
  Klick checks GitHub Releases over HTTPS, previews `"What's New"` release notes, verifies exact byte length and **`SHA-256`** digest, and swaps Windows updates cleanly with rollback protection.
- **Where should I use (and not use) Klick?**
  Klick is built for idle/incremental/sandbox games, repetitive desktop workflows, UI testing, and reducing clicking strain. Do not use any auto-clicker in competitive multiplayer games protected by kernel anti-cheat.

---

## Linux Wayland & Hyprland Setup

Wayland isolates display clients from reading global keys or injecting synthetic clicks directly, so Klick uses Linux kernel `/dev/uinput` + `evdev` (plus direct **Hyprland socket IPC** for multi-monitor bounds and exact `Fixed XY` cursor moves):

1. Grant your user permission to read input events (`evdev` global hotkeys) and create a virtual mouse (`/dev/uinput` clicks):
   ```bash
   sudo usermod -aG input "$USER"
   echo 'KERNEL=="uinput", GROUP="input", MODE="0660"' | sudo tee /etc/udev/rules.d/99-klick.rules
   sudo udevadm control --reload-rules && sudo udevadm trigger /dev/uinput
   ```
2. Log out and log back into your session so group membership takes effect.

| Linux Backend | Clicks | Hotkeys (`Keyboard` & `Mouse4/5`) | `Fixed XY` Positioning | Notes |
| --- | --- | --- | --- | --- |
| **Hyprland (Wayland)** | `/dev/uinput` | `/dev/input/event*` | Hyprland IPC (`movecursor` + `j/monitors`) | Multi-monitor + corner failsafe supported |
| **Other Wayland** *(Sway, GNOME, KDE)* | `/dev/uinput` | `/dev/input/event*` | Virtual absolute pointer (`ABS_X/Y`) | Includes zero-drift relative Humanizer spread |
| **X11 / Xorg** | `XTest` (`x11rb`) | `RECORD` extension | Native root coordinates | Works immediately with no setup |

---

## Built-in Presets & Under the Hood

### Built-in Presets

| Preset | Rate | Position Target | Click Type & Repeat | Humanizer |
| --- | --- | --- | --- | --- |
| **Default** | `10 ms` (`~100 CPS`) | `Follow Cursor` | `Left · 1x · Infinite` | Off |
| **Fast** | `500 CPS` | Keeps current mode | `Left · 1x · Infinite` | Off |
| **Humanized** | `12 CPS` | Keeps current mode | `Left · 1x · Infinite` | `±15 % σ` jitter, `18–42 ms` hold duty, `±2 px` spread |
| **Custom** | User-defined (`ms` / `sec` / `min` / `CPS`) | `Follow Cursor` or `Fixed XY` | `Left` / `Right` / `Middle` · `1x` / `2x` · `Infinite` / `Fixed` / `Timer` | Optional |

You can also export/import JSON profiles, switch presets from the header toolbar, or launch directly into one via `--profile <Preset|File.json>`.

### Precision Timing & Native Backends
- **Windows:** Pre-built Win32 `SendInput` structs, RAII `timeBeginPeriod(1)` 1 ms multimedia timer, and low-level `WH_KEYBOARD_LL` (zero-allocation fast-path) + on-demand `WH_MOUSE_LL` (`Mouse4`/`Mouse5`) hooks.
- **macOS:** Direct CoreGraphics (`CGEventCreateMouseEvent`, `CGEventPost`, `CGEventTapCreate`) with multi-monitor `CGDisplayBounds`.
- **Linux:** Automatic runtime selection between native Wayland (`uinput` + `evdev` + Hyprland IPC) and X11 (`XTest` + `RECORD`).
- **Guaranteed Button Release:** Stopping mid-hold, pressing `Esc`, or exiting always emits `mouseUp` so buttons never stick.

---

## Build from Source

Requires the **Rust stable toolchain** ([rustup.rs](https://rustup.rs/)).

```bash
git clone https://github.com/efeartn/Klick.git
cd Klick
cargo run --release
```

On Debian/Ubuntu Linux, install the X11 & OpenGL development headers first:

```bash
sudo apt-get install -y libgl1-mesa-dev libegl1-mesa-dev libx11-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev
```

Run unit tests and headless smoke checks:

```bash
cargo test
cargo run --release -- --smoke-test
```

<details>
<summary>Project Layout</summary>

```text
Klick/
├── src/
│   ├── main.rs                 # Entrypoint, CLI (--version / --smoke-test / --profile), eframe setup
│   ├── meta.rs                 # App name, version (1.2.4), embedded icon
│   ├── core/
│   │   ├── clicker.rs          # Lock-free telemetry, Humanizer worker, corner failsafe
│   │   ├── config.rs           # Schema-validated persistent config & profile presets
│   │   ├── hotkeys.rs          # Global triggers (Win32 / macOS / evdev / X11 Record)
│   │   ├── input_backend.rs    # Mouse injection (SendInput / CoreGraphics / uinput / XTest)
│   │   ├── wayland.rs          # Linux Wayland uinput, evdev reader & Hyprland socket IPC
│   │   ├── installer.rs        # Windows Programs & Start Menu installer integration
│   │   ├── sound.rs            # Non-blocking start/stop chimes
│   │   ├── system.rs           # Multi-monitor bounds, permission checks, cleanup
│   │   ├── timing.rs           # RAII 1 ms timer guard & precision wait primitives
│   │   ├── updater.rs          # GitHub Releases updater with SHA-256 & rollback
│   │   └── validation.rs       # Numeric filters and speed/unit conversions
│   └── ui/
│       ├── app.rs              # Adaptive main window, banners & Carbon modals
│       ├── icons.rs            # Procedural vector header icons
│       ├── picker.rs           # Full-desktop transparent crosshair coordinate picker
│       ├── theme.rs            # Carbon & Precision Emerald dark/light tokens & fonts
│       └── widgets.rs          # Segmented pills, keycap button, toggle switch, numeric fields
├── assets/                     # App icons (.ico, .icns, .png, .svg)
├── docs/                       # GitHub Pages landing page, social-preview.png & screenshots
├── installer/Klick.iss         # Inno Setup 6 script for Klick-Setup.exe
├── Cargo.toml                  # Crate manifest and release optimization profile
├── build.rs                    # Windows resource & icon embedding
├── CHANGELOG.md
└── CONTRIBUTING.md
```

</details>

---

## License

Licensed under the [GNU General Public License v3.0](LICENSE).
