<div align="center">

<a href="https://efeartn.github.io/Klick/"><img src="docs/social-preview.png" alt="Klick, a free desktop auto-clicker for Windows, macOS and Linux. Preview of the app and its compact controls." width="100%"></a>

**[Download](#download)** &nbsp; · &nbsp; [Quick start](#try-five-clicks) &nbsp; · &nbsp; [Profile builder](https://efeartn.github.io/Klick/#planner) &nbsp; · &nbsp; [Website](https://efeartn.github.io/Klick/) &nbsp; · &nbsp; [Changelog](CHANGELOG.md)

[![Build and release](https://github.com/efeartn/Klick/actions/workflows/build.yml/badge.svg)](https://github.com/efeartn/Klick/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/efeartn/Klick?color=047458)](https://github.com/efeartn/Klick/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-047458)](LICENSE)

</div>

Klick repeats mouse clicks at a pace you choose. Follow the pointer or cycle through up to 32 targets. Stop after a count, set a timer, or press **Esc** at any time.

## Download

| Platform | Latest package | Getting started |
| --- | --- | --- |
| **Windows** | [Klick-Setup.exe](https://github.com/efeartn/Klick/releases/latest/download/Klick-Setup.exe) | Install for your account and launch from the Start menu. |
| **Windows portable** | [Klick-Windows.zip](https://github.com/efeartn/Klick/releases/latest/download/Klick-Windows.zip) | Extract and run `Klick.exe`. No installation required. |
| **macOS** | [Klick-macOS.zip](https://github.com/efeartn/Klick/releases/latest/download/Klick-macOS.zip) | Unzip `Klick.app` and allow Accessibility access for hotkeys. |
| **Linux** | [Klick-Linux.zip](https://github.com/efeartn/Klick/releases/latest/download/Klick-Linux.zip) | Extract and run `./Klick`. See [X11 and Wayland setup](#linux-setup). |

<details>
<summary><strong>Windows installation, upgrades and removal</strong></summary>

The installer defaults to `%LOCALAPPDATA%\Programs\Klick`. It adds a Start menu shortcut and lets you choose whether to add a desktop shortcut. For a fresh installation, the portable app’s **Setup** button can install the extracted copy offline. Use the wizard to upgrade or repair an existing installation.

To uninstall, close Klick and choose **Settings → Apps → Installed apps → Klick → Uninstall**. Your [settings and profiles](#settings-and-updates) stay in place. If you only extracted the ZIP, close Klick and delete the extracted copy.

</details>

<details>
<summary><strong>macOS permissions and unsigned builds</strong></summary>

On macOS, open **System Settings → Privacy & Security → Accessibility** and enable Klick for global controls. Reopen Klick and test the hotkey.

Release packages are unsigned. Check the [tagged source and assets](https://github.com/efeartn/Klick/releases/latest) and [build logs](https://github.com/efeartn/Klick/actions/workflows/build.yml) if your system warns about a download. You can also [build from source](#build-from-source).

</details>

## Try five clicks

1. Start with **Default**. Set **Interval** to **500 ms**, **Repeat** to **Fixed** and **Count** to **5**. Leave **Left**, **1x** and **Follow Cursor** selected.
2. Click **Start** and move to a harmless test target during the two-second countdown. You can cancel with **Esc**. Using **F6** starts immediately.
3. Expect five clicks about half a second apart. Check the run counter, then use **Reset** to clear your session totals.

**Esc stops a run.** Test your hotkey before using Infinite mode. Where Klick can read the pointer, it also checks the top-left corner before actions. The corner check is disabled for fixed targets in or near that corner, including their configured spread.

[Open these settings in the profile builder →](https://efeartn.github.io/Klick/#planner)

## Common tasks

| I want to… | In Klick |
| --- | --- |
| Click only while holding a key | Set **Trigger** to **Hold**, then hold **F6**. Release to stop. |
| Keep a mouse button held down | Choose **Hold** beside **1x / 2x**, then start with **F6** or a **Timer**. Release or press **Esc** to let go. |
| Alternate between two positions | Choose **Fixed XY → Pick**, Shift-click the first point and click the second. Set a fixed count of **2** to visit each once (or toggle **Random**). |
| Run for 30 seconds | Set **Repeat → Timer** to **30 sec**. Choose an interval and test the stop hotkey first. |
| Keep the controls out of the way | Switch to **Mini-HUD** for a compact strip with the counter, speed and stop button. |

<details>
<summary>View the full app, Mini-HUD and target sequence</summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/app-light.png">
    <img src="docs/screenshots/app-dark.png" width="414" alt="Klick showing the default 10 ms interval, infinite repeats and Follow Cursor">
  </picture>
  <br><br>
  <img src="docs/screenshots/mini-hud.png" width="348" alt="Always-on-top Mini-HUD with CPS, status and start controls">
</p>

<p align="center">
  <img src="docs/screenshots/sequence.png" width="414" alt="Five double-clicks across two fixed targets">
</p>

</details>

## Controls

| Setting | What it does |
| --- | --- |
| Toggle / Hold | Tap **F6** to start and stop, or select **Hold** to run while pressed. Click the keycap to bind a keyboard key or Mouse4/Mouse5. |
| Interval / CPS | Enter milliseconds, seconds, minutes or actions per second. The base interval ranges from 1 ms to one hour. Actual speed depends on the OS and target app. |
| 1x / 2x / Hold | A repeat is one action. **2x** sends a pair per action, so five repeats produce ten clicks. **Hold** keeps the button pressed continuously until stopped or a timer ends. |
| Infinite / Fixed / Timer | Stop manually, after a number of actions, or after 0.1 seconds to 24 hours. A stop can interrupt a pair. |
| Fixed XY | Use **Pick** or type X and Y. **Shift+Click** from **Pick** or **+** to add multiple points in one pass, toggle **Order / Random**, and right-click sequence chips to reorder, reverse, duplicate, or remove. **Start** runs immediately in this mode. |
| Humanizer | Vary intervals, hold duration and pixel spread. The app shows when the requested hold exceeds the time available. |
| Number fields | Up and Down adjust the value. Hold Shift for ten steps. Enter applies the value and Esc reverts the edit. |
| Mini-HUD | Keep the controls on top while you work. Expand to restore the full window. |

## Profiles

**Default** resets to 10 ms and Follow Cursor. **Fast** targets 500 CPS. **Humanized** targets 12 CPS with timing variation, 18–42 ms holds and 2 px spread. Fast and Humanized keep your current target mode. Edits and imports replace **Custom**, so export it first if you want to keep it.

Use the arrows beside **Preset** to copy or import JSON. The [profile builder](https://efeartn.github.io/Klick/#planner) previews fixed, timed and infinite runs in your browser. This example matches the five-click walkthrough.

```json
{
  "speed_unit": "ms",
  "speed_value": 500,
  "repeat_mode": "fixed",
  "repeat_count": 5,
  "click_type": "single",
  "button": "left",
  "position_mode": "cursor",
  "humanize": false
}
```

Save the example as `klick.json` and launch from the folder containing the executable and profile. On Windows PowerShell use `.\Klick.exe` in place of `./Klick`.

```sh
./Klick --profile klick.json
./Klick --profile Humanized
```

Loading a profile opens the app with those settings. You still choose when to start.

## Linux setup

| Session | Input and positioning |
| --- | --- |
| X11 | XTest sends clicks and RECORD listens for hotkeys. |
| Hyprland | Wayland input devices handle clicks and hotkeys. Hyprland IPC supplies coordinates and monitor bounds. |
| Other Wayland compositors | Klick uses a virtual pointer. Exact positioning and pointer tracking depend on compositor support. |

On Wayland, Klick needs write access to `/dev/uinput` for clicks and read access to `/dev/input/event*` for hotkeys. Check the permission notice on launch. The `input` group can expose keyboard events from other apps to processes running as your user. Prefer narrowly scoped device access where available.

<details>
<summary>Group-based setup for systems using udev and the input group</summary>

Review existing device rules before changing them. If appropriate for your machine, add your user to the group and create a rule for uinput.

```sh
sudo usermod -aG input "$USER"
echo 'KERNEL=="uinput", GROUP="input", MODE="0660"' | sudo tee /etc/udev/rules.d/99-klick.rules
sudo udevadm control --reload-rules && sudo udevadm trigger /dev/uinput
```

Log out and back in for group membership to take effect.

</details>

## Settings and updates

Klick stores settings in `config.json`. Click totals are session-only. You can toggle startup release checks inside the update dialog, or close Klick and set `"auto_update_check": false` in the file.

- Windows — `%LOCALAPPDATA%\Klick\config.json`
- macOS — `~/Library/Application Support/Klick/config.json`
- Linux — `$XDG_CONFIG_HOME/Klick/config.json` or `~/.config/Klick/config.json`

The update button checks GitHub Releases. On supported Windows installations, the updater checks file size and SHA-256 when GitHub supplies them, then stages the replacement for restart. On other platforms, use the release download page.

## Build from source

Install [stable Rust](https://rustup.rs/). On Debian or Ubuntu, install the [Linux build dependencies](CONTRIBUTING.md#development-setup) first.

```sh
git clone https://github.com/efeartn/Klick.git
cd Klick
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --release -- --smoke-test
cargo run --locked --release
```

The smoke test uses a simulated mouse. The [click worker](src/core/clicker.rs), [platform backends](src/core/input_backend.rs) and [global triggers](src/core/hotkeys.rs) run separately from the [egui interface](src/ui/app.rs).

Use automation only where permitted. [Report a bug](https://github.com/efeartn/Klick/issues/new/choose) · [Contribute](CONTRIBUTING.md) · [GPL-3.0 license](LICENSE)
