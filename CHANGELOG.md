# Changelog

All notable changes to **Klick** are documented in this file.

## [1.4.1] - 2026-12-30

### Fixed
- **Windows Programs Version Sync (`src/core/installer.rs`, `src/core/updater.rs`, `installer/portable.ps1`, `installer/Klick.iss`)**:
  - Detected and synced matching `DisplayVersion` (and `EstimatedSize` on self-update) across `HKCU`, `HKLM`, and `HKLM\Software\WOW6432Node` Uninstall keys so upgraded installs no longer stay stuck displaying an older version in Windows Installed Apps.
  - Updated `installer/portable.ps1` to check `HKLM` and `WOW6432Node` Setup registrations before installing a duplicate copy.
  - Updated `installer/Klick.iss` so elevated upgrades retire duplicate machine-wide Uninstall entries pointing at the same folder.
- **Hold Mode Config Sanitization (`src/core/config.rs`, `src/ui/app.rs`)**: Sanitized `click_type: "hold"` + `repeat_mode: "fixed"` to `"infinite"` on load/import and matched the resolved repeat mode in the UI so `Count` never appears during `Hold` mode.

### Changed & Improved
- **Cleaner UI & Hold Mode Layout (`src/ui/app.rs`, `src/ui/widgets.rs`)**:
  - Hidden the unused `Interval` row and collapsed/disabled Humanizer (`Off in Hold`) and multi-point sequence controls when `Hold` mode is active.
  - Fixed `segmented_control` font sizing so `ms | sec | min | CPS` and `1x | 2x | Hold` match neighboring controls (`12 px`).
  - Added an active accent highlight to the sequence `Order` / `Random` toggle chip and removed the redundant `(in order)` label.
  - Aligned `Jitter ±` and `Hold Duty` inputs cleanly to the same column, centered the Mini-HUD bar vertically, and skipped flat zero CPS sparkline sampling in `Hold` mode.
  - Removed the redundant version badge tooltip and guarded the header update button while clicking or arming.

### Optimized & Cleaned Up
- **Dead Code & Startup Disk Write Removal (`src/core/config.rs`, `src/core/clicker.rs`, `src/core/hotkeys.rs`, `src/core/input_backend.rs`, `src/core/system.rs`, `src/ui/app.rs`, `src/ui/widgets.rs`)**:
  - Removed unused `last_update_check` persistence (avoiding a `config.json` write on every update check), plus dead helpers (`ClickEngine::new`, `TriggerListener::set_binding`, `executable_dir`), and gated `DummyBackend::set_cursor` under `#[cfg(test)]`.
  - Changed `vk_to_name` to return `Cow<'static, str>` to eliminate heap allocations for static key names.
  - Reused `Instant::now()` snapshots in the `ClickEngine` worker hot loop, increased initial CPS timestamp queue capacity to `128`, and deduplicated progress bar, icon button, and transfer progress banner helpers.

## [1.4.0] - 2026-12-26

### Added
- **Continuous Hold Button Mode (`src/core/clicker.rs`, `src/core/config.rs`, `src/ui/app.rs`)**: Added **`Hold`** alongside `1x` and `2x` to keep a mouse button pressed continuously until stopped, released, timer expiry, or `(0, 0)` corner failsafe. Automatically disables irrelevant CPS controls and shows `HOLD` / `Holding` telemetry & window status.
- **Random & Reverse Sequence Ordering (`src/core/clicker.rs`, `src/core/config.rs`, `src/ui/app.rs`)**: Added an **`Order` / `Random`** toggle on multi-point sequences (`sequence_random` persisted in JSON profiles) plus **Reverse order** in the sequence chip right-click context menu.
- **In-App Startup Update Toggle (`src/ui/app.rs`)**: Added a `"Check for updates on startup"` checkbox directly inside the update dialog.

### Fixed & Optimized
- **Unified `Shift+Click` Sequence Picking (`src/ui/app.rs`)**: Fixed the single-target **`Pick`** button to accept `Shift+Click` directly so users can build multi-point sequences from the first target, matching the README and website walkthrough. Cleans up a lone unconfirmed point if picking is cancelled with `Esc`.
- **Portable Installer Optimization & Reliability (`src/core/installer.rs`, `installer/portable.ps1`)**: Replaced the `64 KiB` heap registry read buffer with a `1 KiB` stack buffer (`ERROR_MORE_DATA` fallback) and added brief retry handling in `Uninstall-Klick` so a freshly-exiting `--uninstall` parent process does not trigger a spurious lock error.
- **Website Profile Builder & Accessibility (`docs/index.html`, `docs/site.js`, `docs/style.css`)**: Added automatic speed unit conversion (`ms`/`sec`/`min`/`CPS`), one-click preset pills (`5-Click`, `Fast`, `Humanized`, `Hold`), `Hold button` action support, Timer unit selector (`sec`/`min`/`hr`), live collapsible JSON preview, singular/plural rate fix, and `ArrowLeft`/`ArrowRight` keyboard navigation on the screenshot switcher.

## [1.3.0] - 2026-12-24

### Windows setup and removal
- Removed the ClickForge cleanup option and automatic cleanup from portable setup. Both installers leave ClickForge alone.
- Simplified per-user setup and clarified which shortcuts and settings are kept. The uninstaller waits for you to close Klick before removing it.
- Fixed portable uninstall leaving shortcuts and an Installed Apps entry behind. It removes Klick files individually and keeps unrelated files in the same folder.
- Fixed setup and updates interfering with each other. The portable app now checks downloaded setup files against the release checksum and no longer runs a neighboring executable based on its filename.

### Website and documentation
- Moved downloads ahead of the walkthrough, added mobile navigation and expanded the Windows setup and removal guide.
- Added minute intervals and a reset button to the profile builder. Fixed the timing preview counting an extra interval after the last action and hidden fields blocking valid exports.

## [1.2.6] - 2026-12-19

### Fixed
- **Responsive Slow-Interval Corner Failsafe (`src/core/clicker.rs`)**: Sliced inter-click waits over `100 ms` into `100 ms` failsafe checks so moving to `(0, 0)` stops slow (`sec`/`min`) runs promptly instead of waiting for the full interval.
- **Follow-Cursor Spread Self-Failsafe Guard (`src/core/clicker.rs`)**: Prevented Humanizer pixel spread from nudging a safe anchor into the top-left failsafe corner and self-stopping the run.
- **Numeric Field Focus & Stepping (`src/ui/widgets.rs`, `src/ui/app.rs`)**: Suppressed the duplicate next-frame `lost_focus()` commit after `Enter`/`Escape`, fixed `step_float_buf` stepping down smoothly from `1` to `0.9` instead of jumping, and enforced unit-aware min/max bounds for `Field::Speed`.
- **Updater Hardening (`src/core/updater.rs`)**: Removed partial download files on read/write errors and enforced a cumulative extracted size cap (`MAX_DOWNLOAD_BYTES`) in `safe_extract` to guard against zip bombs.
- **Startup Banner Preservation (`src/ui/app.rs`)**: Avoided overwriting a `--profile` startup error banner with platform permission notices.

### Added & Improved
- **Rapid `Shift+Click` Sequence Picking & Chip Context Menu (`src/ui/picker.rs`, `src/ui/app.rs`)**: Added continuous multi-point picking (`Shift+Click` keeps the crosshair open until a regular click or `Esc`), right-click sequence chip menu (`Move earlier`, `Move later`, `Duplicate`, `Re-pick`, `Remove`), synced picker crosshair accent colors with `Palette::DARK`, widened the idle hotkey hint to 8 characters (`Mouse4`/`Mouse5`/`Space`), and added live preview + singular/plural grammar for `Fixed` count.
- **Website Profile Builder Upgrade (`docs/index.html`, `docs/site.js`, `docs/style.css`)**: Added unit selector (`ms`/`sec`/`CPS`), repeat mode (`Fixed`/`Timer`/`Infinite`), mouse button (`Left`/`Right`/`Middle`), Humanizer preset toggle, estimated run duration, and a one-click **Copy JSON** button.

### Optimized
- Pre-allocated the click engine CPS timestamp queue (`reserve(64)`), removed per-frame `String` allocations in `render_footer`/`render_mini_hud`/`render_header`, reused `has_newer` for update tooltips, and gated telemetry/sequence hover tooltip formatting behind `hovered()`.

## [1.2.5] - 2026-12-13

### App
- Timers now cut short a long mouse hold or the pause between clicks when the run ends.
- Holding a trigger through Esc or the end of a fixed run no longer re-arms it on key repeat. Release the key before starting again.
- Dark and light themes have clearer selections, aligned fields and more legible labels. Start shows the countdown or fixed-target mode, and double-click runs show the total number of clicks.
- Esc reverts a numeric edit even after focus changes. Humanizer edits preserve feedback in other fields. Single-point JSON profiles use the supplied coordinates.
- Update prompts stay out of the way during edits, countdowns and Mini-HUD use.

### Performance and maintenance
- Shared the editing logic across nine numeric fields, reused the click interval and CPS buffer, and reduced redraws during background work.
- Added regression tests for timers, hotkeys, keyboard editing, rate previews and imports. The smoke check waits for exactly three simulated clicks.

### Website and documentation
- Added a local profile builder with a live rate preview and JSON export, platform-aware downloads, and fresh screenshots.
- Rewrote the quick start around a five-click example and clarified Linux permissions and stop controls.

## [1.2.4] - 2026-12-10

### Changed & Restored
- **Classic Cursor Logo Restored (`assets/icon.png`, `assets/icon.ico`, `assets/icon.icns`, `assets/logo.svg`)**: Restored the sharp high-contrast `v1.2.2` cursor logo across Windows, macOS, Linux, and documentation.

### Fixed
- **Windows AltSnap / `Win`+`Alt` Drag-Move & 9-Zone Resize (`src/ui/app.rs`)**: Added direct `Win`/`Alt` + Left-drag (`ViewportCommand::StartDrag` with native Aero Snap), `Win`/`Alt` + Double-Left-Click maximize/restore toggle, and `Win`/`Alt` + Right-drag 9-zone Win32 `SetWindowPos` resizing inside the Klick window while suppressing menu activation via synthetic `0xFF` (`INJECTED_MARKER`) keystrokes and excluding `AltGr` (`Ctrl+Alt`); refined with frame-accurate non-client minimum bounds, process-guarded `HWND` lookup, `12 px` magnetic monitor work-area edge snapping (`Shift` to bypass), skipped no-op `SetWindowPos` calls, clean unmaximize before right-drag resize, and `~120 Hz` repaint pacing.
- **Config Speed Clamping & Escape Revert (`src/core/config.rs`, `src/ui/widgets.rs`, `src/ui/app.rs`)**: Clamped `speed_value` into the valid interval bounds for `speed_unit` during `ProfileSettings::sanitize()`, fixed pressing `Escape` inside numeric fields so it cleanly reverts to the saved config value instead of committing on focus loss, preserved unsaved typed duration values across `sec`/`min`/`hr` unit switches, avoided pre-populating a dangling 1-point `Fixed XY` sequence before picker confirmation, cleared stale validation flashes on config sync, and rewrote `fmt_elapsed` using integer tenths with hour formatting above 60 minutes.

### Changed & Optimized
- **Engine, Audio & UI Efficiency (`src/core/clicker.rs`, `src/core/sound.rs`, `src/core/config.rs`, `src/core/hotkeys.rs`, `src/core/validation.rs`, `src/main.rs`, `src/ui/theme.rs`, `src/ui/widgets.rs`, `src/ui/app.rs`)**:
  - Throttled failsafe corner queries in `KlickWorker` to `20 ms` and reused the sampled cursor position for Humanizer `Spread ± px`.
  - Replaced per-cue thread spawns with a single persistent non-blocking `Klick-AudioCue` worker channel (`sync_channel(1)`).
  - Decoded the embedded icon PNG once at startup (`load_startup_icons`), cached wide Win32 registry strings for theme polling, cached hotkey display/conflict lookups and modal release notes, added zero-allocation idle title, header badge/tooltip, and single-pass `hold_duty_cap_ms` fast-paths, eliminated per-frame banner/sequence/sparkline clones, gated `set_suspended` updates on state changes, and evaluated hover tooltip strings lazily.
  - Formatted slow `< 0.01 CPS` rate hints in `clicks/min` and `clicks/hr` instead of `0.00 CPS`.
- **UI Polish (`src/ui/widgets.rs`, `src/ui/app.rs`)**: Added interpolated track colors and thumb rim strokes to `toggle_switch`, pressed states and active segment borders in `segmented_control`, a breathing halo border while recording hotkeys in `keycap_button`, Mini-HUD `#N/M` multi-point sequence indicator, interactive `"Skip Version"` hover feedback, and keyboard/CTA tooltips.

## [1.2.3] - 2026-12-10

### Added & Redesigned
- **Redesigned App Icon (`assets/icon.png`, `assets/icon.ico`, `assets/icon.icns`, `assets/logo.svg`)**: Replaced the app icon across Windows, macOS, Linux, and documentation with a sharper stemmed precision pointer and dual emerald pulse rings in a dark Carbon squircle designed for crisp readability from `16 px` taskbars up to `512 px`.

### Fixed
- **Unit-Aware Timer Clamping (`src/core/config.rs`, `src/ui/app.rs`)**: Added `max_duration_for_unit` (`24 hr` / `1,440 min` / `86,400 sec`), validated `duration_unit` before clamping `duration_value` on config load, and enforced unit-aware bounds on manual edits, arrow-key stepping, and unit switches so switching units or saving `hr`/`min` values no longer silently truncates above 24 hours.
- **Mini-HUD CPS Sparkline Sampling (`src/ui/app.rs`)**: Moved the `120 ms` CPS history sampling loop out of `render_telemetry_card` into `KlickApp::update()` so expanding out of Mini-HUD displays the full live CPS waveform recorded during the run.

### Changed & Improved
- **Tactile Controls & Visual Polish (`src/ui/widgets.rs`, `src/ui/app.rs`, `src/ui/picker.rs`)**: Added `Enter` (commit + blur) and `Escape` (blur) focus release to `number_field`, pressed-state fills (`header_icon_button`, `accent_button`, `warning_button`), subtle `1 px` rim highlight on `accent_button`, unified `render_progress_bar()` with `% complete` / remaining hover tooltips in full and Mini-HUD views, hover highlights on multi-point sequence chips (`×` turns danger red), elevated drop shadows on modals, and a dark contrast halo behind the Coordinate Picker crosshair center dot for visibility over bright windows.

## [1.2.2] - 2026-12-05

### Fixed
- **Windows AltSnap Compatibility & Resize Preservation (`src/main.rs`, `src/ui/app.rs`, `src/core/hotkeys.rs`)**:
  - Lowered full-mode minimum window bounds to `380 × 300` and Mini-HUD minimum bounds to `280 × 44` so AltSnap can shrink, snap, and tile Klick on high-DPI displays without hitting `WM_GETMINMAXINFO` floor locks.
  - Preserved manual/AltSnap window sizes, maximized, and fullscreen states instead of fighting external resizes across layout updates, while restoring full width/height when expanding out of Mini-HUD.
  - Disabled unneeded OLE drag-and-drop registration (`with_drag_and_drop(false)` / `WS_EX_ACCEPTFILES`) and explicit standard frame hints (`with_decorations(true)`, `with_app_id(APP_NAME)`), and avoided redundant startup `WindowLevel` calls.
  - Added a lock-free, zero-allocation `WH_KEYBOARD_LL` fast-path (`binding_fast_vk`) so Alt/modifier keys and non-bound keys pass straight to `CallNextHookEx` with zero mutex contention.
- **Sub-Second Timer Accuracy & Arming Reset Guard (`src/core/config.rs`, `src/ui/app.rs`)**: Fixed `ProfileSettings::duration_secs()` clamping sub-second timers up to `1.0 s` instead of `0.1 s`, and disabled the telemetry `Reset` button during the `Follow Cursor` arming countdown.

### Changed & Improved
- **Responsive Compact UI & Polish (`src/ui/app.rs`, `src/ui/widgets.rs`)**: Hid the version badge below `415 px` width, adapted button/field widths in `Action & Target`, `Humanizer`, `Footer`, and centered modals so narrow AltSnap-tiled windows render cleanly without clipping, wrapped the footer panic-stop hint, and added informative hover tooltips to `StatusPill` and the Mini-HUD CPS/counter cluster.

## [1.2.1] - 2026-12-05

### Fixed
- **Localized Hotkey Keycaps & Laptop `Fn` Filtering (`src/core/hotkeys.rs`)**: Ignored synthetic `0` / `VK_PACKET` (`0xE7`) / laptop `Fn` prefix (`0xFF`) hook events so `Fn + F6` binds cleanly instead of recording `Vk255`, healed stored `vk0`/`vk255` configs on load, mapped remaining standard browser/launch/clear VK codes (`12`, `16`, `166..172`, `180..183`, `223`, `226`), and resolved OEM / `vkNNN` labels via Win32 `MapVirtualKeyW` + `GetKeyNameTextW` so localized layouts display the true printed keycap (never raw `Vk186`).
- **Modal Hotkey Suspension & Timer Double-Click Guard (`src/ui/app.rs`, `src/core/clicker.rs`)**: Suspended global triggers whenever a modal dialog (including Profile JSON import/export) is open, automatically cancelled active hotkey recording when opening Mini-HUD, modals, or Coordinate Picker, and checked Timer `end_deadline` before the second click of a `2x` double-click.

### Changed & Optimized
- **Zero-Wakeup Idle & Lock-Free Spin Timing (`src/core/timing.rs`, `src/core/clicker.rs`, `src/ui/app.rs`)**: Added an `AtomicBool` fast-path to `StopSignal::is_set()`, hoisted Humanizer RNG distributions outside the worker click loop, switched Light/Dark idle mode to event-driven zero-wakeup rendering (throttling minimized active telemetry to `250 ms` and `System` theme polling to `2,000 ms`), reused a single `EngineSnapshot` per UI frame, and cached `is_installed_in_programs`.
- **Lower RAM & Smaller Release Build (`src/ui/theme.rs`, `src/main.rs`, `src/ui/app.rs`, `Cargo.toml`)**: Removed unused bundled emoji and fallback TTFs once native OS UI/monospace fonts load, downscaled embedded icon PNG textures (`64×64` window icon / `96×96` UI logo), allocated CPS timestamp queues lazily with automatic capacity shrinking, and enabled `lto = "fat"`.

## [1.2.0] - 2026-12-04

### Added
- **Stop-After Timer Mode (`src/core/clicker.rs`, `src/core/config.rs`, `src/ui/app.rs`)**: Added a `Timer` repeat mode (`sec` / `min` / `hr`) alongside `Infinite` and `Fixed`, complete with `elapsed / target` readout, remaining-time tooltip, and emerald progress bar.
- **Compact Mini-HUD Mode (`src/ui/app.rs`, `src/ui/icons.rs`)**: Added a header toggle button collapsing Klick into an always-on-top floating `348 px` bar with live CPS, progress indicator, `StatusPill`, `START` / `STOP` / `CANCEL`, and an expand toggle.
- **Multi-Point Fixed XY Click Sequences (`src/core/clicker.rs`, `src/ui/app.rs`, `src/ui/picker.rs`)**: Added `+` / `+ Pick` in `Fixed XY` mode to build ordered sequences of up to 32 screen targets with active target highlighting, click-to-move re-picking, per-chip removal, and context prompts in the Coordinate Picker HUD.
- **Profile JSON Import/Export & `--profile` CLI Flag (`src/core/config.rs`, `src/main.rs`, `src/ui/app.rs`)**: Added a Profile JSON modal next to `Preset` (`Copy JSON` / `Import Profile` with validation and one-line summary) plus `--profile <Preset|File.json>` and `--help` CLI options.
- **Keyboard & Telemetry QOL (`src/ui/widgets.rs`, `src/ui/app.rs`)**: Added Up/Down arrow stepping (`Shift` for ×10) in focused numeric inputs, Peak & Avg CPS tooltips on the sparkline, live window/taskbar status titles (`Klick — Running (X CPS)` / `Arming...`), and smart disabled `Reset` state when idle & zeroed.

### Fixed
- **Multi-Monitor Corner Failsafe (`src/core/clicker.rs`, `src/core/input_backend.rs`)**: Scoped failsafe detection to `(0..=2, 0..=2)` and the virtual desktop origin `(vx..=vx+2, vy..=vy+2)` so negative secondary-monitor coordinates no longer false-trigger emergency stops.
- **Stop Audio Cue on `Esc` Panic & `Hold` Release (`src/core/clicker.rs`, `src/ui/app.rs`)**: Returned `was_active` from `ClickEngine::stop()` and shared `sound_cue` atomically with the hotkey thread so panic stops and hold releases always play the stop chime cleanly.
- **Inno Setup `DisplayVersion` Sync on Self-Update (`src/core/updater.rs`)**: Updated `apply_update.ps1` to sync `DisplayVersion` on both Inno Setup's `{B4E9A21F-6C3D-4B8E-9A12-7E5C4D2F8B01}_is1` and portable `Uninstall\Klick` registry keys.
- **4-Decimal `min` Speed Precision & `2x` Accuracy (`src/core/validation.rs`, `src/core/config.rs`, `src/ui/app.rs`)**: Preserved 4 fractional digits when converting intervals to `min` (fixing `10 ms` clamping to `60 ms`), reflected `2x` cadence throughput in the rate hint and Fixed label, allowed `0 ms` Humanizer Hold Duty to disable hold without disabling jitter/spread, and cleared stale `Run: X / Y` targets when switching presets or back to `Infinite`.
- **OEM / Numpad Hotkey Names & Win32 Hook Queue Init (`src/core/hotkeys.rs`)**: Mapped Windows OEM punctuation keys (`` ` ``, `-`, `=`, `[`, `]`, etc.), added macOS and Linux X11 Numpad key mappings, and primed the Win32 hook message queue with `PeekMessageW` before exposing the thread ID.

## [1.1.0] - 2026-11-28

### Added
- **Live CPS Sparkline & Fixed Progress Bar (`src/ui/widgets.rs`, `src/ui/app.rs`)**: Added a compact 120 ms rolling CPS trend sparkline beside `Reset` and a 3 px emerald progress bar beneath telemetry during `Fixed` repeat runs.
- **Breathing Active Status Pill & Picker Target Pulse**: Added a subtle breathing halo on the header `Running` / `Arming` status dot and a pulsing target ring in the Coordinate Picker overlay.
- **Humanizer Hold Cap Warning**: Displays an inline amber notice when `Hold Duty` exceeds the automatic interval safety cap (`60%` of click period).
- **Legacy ClickForge Cleanup (`installer/Klick.iss`, `src/core/installer.rs`)**: Added a default-checked cleanup task in `Klick-Setup.exe` and portable installer cleanup to remove legacy `ClickForge` Programs folders, shortcuts, and Uninstall registry entries.

### Changed
- **Cursor-Anchored Coordinate Picker HUD (`src/ui/picker.rs`)**: Anchored the floating `X / Y` HUD pill near the active cursor with automatic edge flipping instead of centering across dual-monitor bezels.
- **UI & Font Polish (`src/ui/icons.rs`, `src/ui/theme.rs`)**: Rebuilt the Dark Mode crescent moon with exact circle-circle intersection geometry (eliminating the cusp seam), centered the unpinned Pushpin icon, cached Windows System theme registry checks for `1.5 s`, added macOS `SFNSMono`/`Menlo`/`Monaco` font fallbacks, and renamed internal font keys to `klick_ui`/`klick_mono`.
- **Streamlined Legacy Config Baggage (`src/core/config.rs`, `src/core/system.rs`, `src/core/updater.rs`)**: Removed legacy `ClickForge/config.json` path migration and dead `_internal` / `.cfbak` cleanup code.

### Fixed
- **Follow-Cursor UI Start Self-Click (`src/ui/app.rs`)**: Clicking **START** with the mouse in `Follow Cursor` mode now triggers a 2-second cancellable **Arming** countdown (amber button / `Esc` to cancel) so Klick never clicks its own **STOP** button, while global hotkeys and `Fixed XY` remain instant (`0 ms`).
- **Per-Run Fixed Repeat & Double-Click Counters (`src/core/clicker.rs`)**: Tracked `run_clicks` separately from session `total` and scaled `target` by `2x` cadence so repeated `Fixed` runs show `Run: 10 / 10` instead of `14 / 10` or `20 / 10`.

## [1.0.0] - 2026-11-28

### Added & Changed
- **Klick Initial Release (Rebranded from ClickForge)**: Pure native Rust (`egui` / `eframe`) auto-clicker shipping as a standalone `~5 MB` executable with zero runtime dependencies and no version codenames.
- **Cross-Platform Native Engines**:
  - **Windows**: `SendInput` + `timeBeginPeriod(1)` 1 ms multimedia timer, `WH_KEYBOARD_LL` + on-demand `WH_MOUSE_LL` (`Mouse4`/`Mouse5`) triggers, per-user Programs & Start Menu installer (`Klick-Setup.exe`), and verified PowerShell in-place updater.
  - **macOS**: CoreGraphics (`CGEventCreateMouseEvent` / `CGEventPost` / `CGEventTapCreate`) with multi-monitor `CGDisplayBounds`.
  - **Linux (Wayland / Hyprland & X11)**: `/dev/uinput` + `/dev/input/event*` `evdev` hotkeys + Hyprland socket IPC (`movecursor`, `cursorpos`, `j/monitors`) with automatic X11 (`XTest` + `RECORD`) fallback.
- **Seamless Legacy Migration**: Automatically imports existing `ClickForge/config.json` settings into `Klick/config.json` on first run.

### Fixed
- **Banner & Setup Prompt Layout**: Bounded right-aligned button rows so update banners and modals never stretch vertically across the entire window.
- **Windows AltSnap Compatibility**: Restored standard resizable Win32 frame flags (`WS_THICKFRAME`), wrapped the workspace in a scroll-safe container, and restricted auto-height resizing to layout transitions so AltSnap move, snap, and resize work smoothly.
- **Engine & Modal Fixes**: Preserved stop-time elapsed duration across `Esc` panic + UI `stop()` calls, added `Esc` & backdrop-click modal dismissal, and added chunked transfer progress in `SetupProgress`.

---

<details>
<summary>Legacy ClickForge History (v1.0.0 – v4.1.1)</summary>

## [4.1.1] - 2026-11-27 — "Ferrous"

### Fixed
- **Windows In-App Auto-Updater Reliability (`src/core/updater.rs`, `src/ui/app.rs`)**:
  - Replaced the fragile `cmd.exe` + `CREATE_NO_WINDOW | DETACHED_PROCESS` helper (`tasklist | findstr`) with a dedicated PowerShell updater (`apply_update.ps1`, `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`) using kernel `Process.WaitForExit(30000)`, atomic `.cfbak` rename-then-copy swap with retries, post-copy `SHA-256` verification, automatic Windows `Uninstall\ClickForge` `DisplayVersion` registry update, and rollback protection.
  - Added immediate `egui::Context::request_repaint()` notifications across all background update/setup threads, per-version temp staging folders, explicit `Accept-Encoding: identity` download header, `UpdateExtracting` progress feedback, `applying_update` re-entrancy protection, and startup cleanup of any leftover `.cfbak` files.

## [4.1.0] - 2026-11-27 — "Ferrous"

### Added
- **Native Linux Wayland & Hyprland Support (`src/core/wayland.rs`)**:
  - Added pure-`libc` `/dev/uinput` virtual mouse & absolute pointer devices plus direct `/dev/input/event*` `evdev` global keyboard & `Mouse4`/`Mouse5` hotkey listener on Wayland sessions (with automatic X11 fallback).
  - Added direct **Hyprland UNIX socket IPC** (`cursorpos`, `dispatch movecursor`, `j/monitors`) for exact multi-monitor virtual bounds, pointer readout, and `Fixed XY` clicking on Hyprland.
  - Added relative zero-drift **Humanizer Spread (`± px`)** cleanly restoring pointer deltas when absolute cursor coordinates aren't exposed by a Wayland compositor, and fullscreen Wayland mode for `CoordinatePicker`.
  - Replaced generic Wayland warnings with actionable `/dev/uinput` and `input` group diagnostics (silent when configured).

### Fixed
- **Sub-Millisecond Panic & Hold-Release Latency**: `Esc` panic stop and `Hold`-mode trigger release now stop `ClickEngine` directly on the listener thread instead of waiting for UI frame delivery.
- **Coordinate Picker Esc Cancellation**: Pressing global `Esc` while the crosshair overlay is open now cancels picking immediately alongside stopping any run.
- **No Spurious `Custom` Preset Switch**: Committing unchanged Humanizer fields on blur or `Start` no longer marks `Default`, `Fast`, or `Humanized` presets as `Custom`.
- **Immediate Windows Idle Hook Detach**: Clearing hotkey recording state immediately detaches Windows' low-level mouse hook after recording finishes.

## [4.0.0] - 2026-11-27 — "Ferrous"

### Changed (Complete Pure Rust Migration)
- **Full Rust Rewrite (`egui` / `eframe`)**: Migrated ClickForge completely from Python + CustomTkinter + PyInstaller to a pure native Rust binary (`4.97 MB` standalone Windows executable, `~172 ms` startup, zero Python runtime or `_internal/` directory).
- **Native Per-OS Input & Hotkey Engines**:
  - **Windows**: Direct Win32 `SendInput` (`INJECTED_MARKER` tagging), `SetCursorPos`/`GetCursorPos`, RAII `timeBeginPeriod(1)` multimedia timing, `WH_KEYBOARD_LL` + on-demand `WH_MOUSE_LL` hooks (`Mouse4`/`Mouse5`), and native registry + Start Menu Programs integration.
  - **macOS**: Direct CoreGraphics (`CGEventCreateMouseEvent` / `CGEventPost` / `CGEventTapCreate`) mouse injection, multi-monitor `CGDisplayBounds`, and listen-only global hotkeys.
  - **Linux (X11)**: Direct `x11rb` XTest input injection and X11 Record extension global hotkeys with headless-safe fallback.
- **Preserved Carbon & Precision Emerald UX**: Procedural vector header icons (`src/ui/icons.rs`), adaptive compact window sizing, live `LIVE CPS` telemetry + `MM:SS.d` elapsed duration, `Default` (`10 ms`, `Follow Cursor`), `Fast`, `Humanized`, and `Custom` presets, anchored zero-drift Humanizer spread, fullscreen crosshair coordinate picker, and `v3.3.x -> v4.0.0` seamless auto-updater & Inno Setup migration (cleaning obsolete `_internal/` folders automatically).

## [3.3.2] - 2026-11-22 — "Carbon"

### Fixed
- **In-App Update Restart / Partial Destroy Bug (`Restart & Update`)**: Removed unsafe root `self.after_cancel(...)` iteration during `_on_close()` that removed child widgets' Tcl commands behind CustomTkinter's back (`_tclCommands`), which had caused `Tk.destroy()` to throw `TclError: can't delete Tcl command` halfway through shutdown—destroying the upper header UI while leaving the window open. Added re-entrancy guards, deferred `_on_close()` cleanly outside `CTkButton._on_release`, added Tcl-level timer cleanup in `_on_close()`, and added retry resilience to the Windows updater script (`_INSTALLER_CMD`).
- **`NumberEntry.flash_error()` Lifecycle Safety**: Tracked active error-flash timer IDs, checked widget existence before refocusing, and cancelled pending timers in `NumberEntry.destroy()`.

### Changed & Polished
- **Update Banner Action Layout**: Stacked longer/multi-button update banners (`Restart & Update`, `Later`) cleanly with a right-aligned bottom button bar (`[Later] [Restart & Update]`) so titles and messages never wrap into tight columns.
- **Light Mode Switch Contrast & Telemetry Polish**: Added explicit `SWITCH_TRACK` / `SWITCH_THUMB` / `SWITCH_THUMB_HOVER` palette tokens in [theme.py](clickforge/ui/theme.py), formatted duration concisely (`· MM:SS.d`), highlighted the telemetry card border in emerald while clicking is active, and added hover tooltips to `Reset`, `Pick`, and `Hotkey`.

## [3.3.1] - 2026-11-19 — "Carbon"

### Fixed
- **macOS & Linux Hotkey KeyCode Collisions**: Resolved non-special `KeyCode` bindings via character before platform virtual-key numbers on macOS and Linux X11 in [hotkeys.py](clickforge/core/hotkeys.py), preventing keys like `-` (macOS `vk=27`) or `u` (X11 `vk=117`) from misfiring as Windows `Esc` or `F6`.
- **macOS & Linux Release Bundle Packaging**: Updated `.github/workflows/build.yml` to package macOS `.app` bundles with `ditto --sequesterRsrc` and Linux bundles with `zip -ry` + `chmod +x`, preserving framework and shared library symlinks, and added CI frozen-binary `--smoke-test` validation on Windows, macOS, and Linux.
- **macOS & Linux Picker, Screen Bounds, Audio & Backend**: Added CoreGraphics multi-monitor bounds on macOS, enabled desktop grabs and parent `<Escape>` + global panic cancellation in `CoordinatePicker`, extended macOS `afplay` timeout and added `canberra-gtk-play`/`paplay` cue playback on Linux, and overrode `PynputBackend.click()` to emit direct single clicks.
- **Follow-Cursor Jitter Drift & Tooltip Auto-Hide**: Anchored follow-cursor Humanizer spread (`position_jitter_px`) to prevent Brownian cursor drift when stationary (re-anchoring smoothly when the user moves the pointer), and auto-hid tooltips after 6s or when losing window focus/mapping.
- **Cross-Platform Header Polishing**: Guarded Windows-only `.ico` timers so macOS and Linux avoid unnecessary delayed callbacks.

### Changed & Optimized
- **Cross-Platform 2x Vector Header Icons**: Added [icons.py](clickforge/ui/icons.py) to render cached 4x-supersampled `14x14` (`@2x`) PIL/CTkImage icons for Sound, Theme, Pin, and Update across Windows, macOS, and Linux instead of falling back to wide text buttons off Windows.
- **Live Speed Preview & Lower Idle Overhead**: Updated effective CPS / interval preview live while typing (`<KeyRelease>`), relaxed event polling from `20 ms` to `35 ms` when idle, and added lightweight `--version` and `--smoke-test` CLI switches.

## [3.3.0] - 2026-11-16 — "Carbon"

### Changed
- **Carbon & Precision Emerald UI Overhaul**: Replaced the violet dark/light palette with neutral carbon/graphite dark surfaces (`#0A0B0D` / `#121418`), clean alabaster light mode surfaces, and restrained Precision Emerald accents (`#10A37F` / `#10B981`). Regenerated matching `.png`, `.ico`, `.icns`, and `.svg` icons plus the full-desktop coordinate picker overlay, styled the global hotkey selector as a tactile keycap button, changed idle status pill copy to **Ready**, and added a 1px divider between telemetry and presets.
- **Adaptive & Compact Layout**: Dynamically collapses `Fixed XY` coordinates while in `Follow Cursor` mode, collapses `Humanizer` controls when disabled (showing an `Off` / `Active` state pill), and hides the fixed repeat count input in `Infinite` mode (`~614` logical px default height with High-DPI safe screen centering).

### Added
- **Live Run Telemetry**: Added fixed-repeat progress formatting (`Total: X / Y`), an active/last-run `Elapsed: MM:SS.d` timer, and zero-allocation shared hover tooltips across header icons and version metadata.

### Fixed
- **Instant Stop CPS Reset**: Reset the `LIVE CPS` display immediately to `0` when clicking stops instead of letting rolling timestamps decay for up to a second.
- **Follow-Cursor Humanizer Spread**: Fixed `Spread ± px` (`position_jitter_px`) so humanizer cursor spread now works cleanly in both `Follow Cursor` and `Fixed XY` modes.
- **Idle CPU & RAM Optimizations**: Skipped redundant UI telemetry polling while idle/settled, freed the full 512x512 PIL logo buffer immediately after creating a 68x68 thumbnail, lazy-loaded modal dialog artwork, removed redundant multi-size `PhotoImage` allocations on Windows, and trimmed unused stdlib/Pillow modules from the PyInstaller bundle (`clickforge.spec`).

## [3.2.1] - 2026-11-14 — "Velocity"

### Fixed
- **Windows / CustomTkinter Invisible Launch Fix**: Removed premature `self.withdraw()` / `self.deiconify()` calls from `ClickForgeWindow.__init__()` so `CTk.mainloop()` does not leave the main window permanently hidden after setting the Windows title bar (`ClickForge.exe` previously ran in the background with no visible window).
- **Regression Coverage**: Added a `mainloop()` visibility test verifying the main window reaches `state() == "normal"` and maps cleanly on startup.

## [3.2.0] - 2026-11-13 — "Velocity"

### Changed
- **Unified Single Interface (Pro Mode Only):** Removed the Simple vs. Pro mode switcher so every user immediately gets the complete, uncluttered ClickForge workspace (Live CPS telemetry, multi-unit speed control, Target & Fixed XY picker, Humanizer, Trigger mode, and sound toggle) without extra clicks.
- **Snappier Out-of-the-Box Defaults:** Changed the factory default interval to **`10 ms` (`~100 CPS`)** and explicitly enforced **`Follow Cursor`** on the `Default` preset (`Fast` preset raised to `500 CPS`).
- **Faster First-Launch Paint & Slimmer Bundle:** Withdrew window construction until layout settles, cached resized window/logo bitmaps instead of decoding icons multiple times during startup, and excluded dev-only modules from the PyInstaller spec while keeping full `1,000 CPS` timer precision.

### Added
- **Windows Setup Installer (`ClickForge-Setup.exe`) & In-App `Setup` Button:** Added an Inno Setup 6 script (`installer/ClickForge.iss`) and CI packaging so ClickForge can be installed cleanly per-user into `%LOCALAPPDATA%\Programs\ClickForge` (registered in Start Menu and Windows Installed Apps / Programs without UAC prompts, with automatic updates still enabled). Portable Windows builds also include a header **Setup** button (`clickforge/core/installer.py`) to install directly into Programs or launch `ClickForge-Setup.exe`.

### Fixed
- **`F6` / `VK117` & `Esc` Hotkey Bug on Windows:** Fixed `TriggerListener._key_name()` calling `pynput`'s `canonical(key)` before checking `isinstance(key, keyboard.Key)`, which stripped `Key.f6` -> `KeyCode(vk=117)` and `Key.esc` -> `KeyCode(vk=27)`. Added `normalize_binding()` and a virtual-key lookup table so `F6` and `Esc` work immediately out of the box, recording `F6` saves `"f6"` cleanly, and legacy `"vk117"` configs auto-heal to `"f6"`.
- **Legacy Config Safety Migration (`Schema 5`):** Automatically upgrades `"vk117"` bindings, heals accidental `(0, 0)` Fixed XY traps from removed Simple Mode back to `Follow Cursor`, and refreshes untouched `Default` speeds to `10 ms`.

---

## [3.1.0] - 2026-11-13 — "Beacon"

### Added
- **Every-Launch Automatic Update Check:** Removed the 6-hour startup suppression window so ClickForge automatically checks GitHub Releases shortly after opening (`600 ms`) whenever `auto_update_check` is enabled.
- **Interactive Update Prompt Dialog (`UpdatePromptDialog`):** Added a themed modal prompt centered on the app window (including multi-monitor desktops) displaying version details, formatted `"What's New"` release notes, and clear choices (**Update Now** / **Not Now** / **Skip Version**).
- **Non-Intrusive Active-Clicking Fallback:** If the click engine is already active when an update check finishes, ClickForge displays the inline `UpdateBanner` instead of popping a dialog over active clicking; starting via hotkey also dismisses any open prompt cleanly.

### Fixed
- **Clean Shutdown Timer Cancellation:** Tracked and canceled scheduled startup, icon, and polling `after` timers in `_on_close()` and `UpdatePromptDialog.close()` to prevent late Tkinter callbacks during rapid exit.

---

## [3.0.0] - 2026-11-12 — "Obsidian"

### Added
- **Dual UI Modes (Simple vs. Pro):** Integrated an Apple-style segmented mode switcher. **Simple Mode** presents a minimal, frictionless interface for casual users with quick CPS pills (`5 CPS`, `10 CPS`, `20 CPS`, `Custom`), Left/Right button choice, clean repeat controls, and dynamic content-fit window resizing. **Pro Mode** expands full controls for power users (Gaussian jitter, hold duty cycle, coordinate picker, multi-unit intervals, and preset profiles).
- **In-App Release Codename Display:** Promoted the major milestone to **v3.0.0 ("Obsidian")** and embedded the release name directly in the application header (`v3.0.0 · Obsidian`).
- **Apple-Inspired Minimalist Brand Mark & Design Language:** Crafted a new minimalist geometric logo featuring a deep obsidian-to-graphite squircle, ambient violet glow, concentric precision touch rings, and a sculpted chevron pointer. Upgraded UI surfaces with Apple-style neutral tokens, refined specular borders, and softer corner radii (`RADIUS = 10`).
- **Auditory Feedback Cues:** Added subtle, non-blocking auditory chimes when clicking starts (1320 Hz) and stops (880 Hz) so users get instant feedback in fullscreen apps, toggleable via a new header icon button (`Sound` / `Mute`).
- **Profile Preset Export & Import:** Added JSON profile export and import capabilities in `Config` to back up, share, and migrate auto-clicking profiles.
- **Tracked Unit Test Suite & CI Integration:** Added a comprehensive test suite in `tests/test_clickforge.py` (20 unit tests) covering configuration, migration, input parsing, timing conversions, engine lifecycles, hotkeys, and updater logic, with automatic test verification wired into `.github/workflows/build.yml`.

### Fixed
- **Window Positioning on Dynamic Layout Shifts:** Fixed `_fit_to_content` when resizing between Simple and Pro modes so the window preserves its exact on-screen position instead of jumping.
- **Update Banner Attachment Safety:** Fixed update banner layout anchoring so notifications attach safely above content even when Pro telemetry cards are unpacked.

---

## [2.4.0] - 2026-11-10 — "Sentinel"

### Changed
- **License Migrated to GPL-3.0:** Relicensed ClickForge from MIT to the **GNU General Public License v3.0 (`GPL-3.0`)** to keep derivatives open-source.
- **Instant Hotkey Trigger While Editing:** Pressing a non-conflicting hotkey (such as `F6` or `Mouse4`/`Mouse5`) while a numeric field is focused now commits the edited value and starts clicking immediately instead of ignoring the trigger.
- **Numpad Virtual-Key Labels:** Numpad bindings (`vk96`–`vk111`) now render with clean labels (`Num 0`–`Num 9`, `Num +`, `Num -`, `Num *`, `Num /`, `Num .`).
- **Click-to-Cancel Hotkey Recording:** Clicking the hotkey button a second time while recording cancels the recording cleanly.

### Fixed
- **Corner Failsafe in Fixed XY Mode:** Moving the pointer to `(0, 0)` between clicks now halts Fixed XY runs as well (unless `(0, 0)` itself is the configured target).
- **Double-Click Cadence (`2x`):** Added a minimum inter-click gap for non-humanized double-clicks so target apps never drop or coalesce the second click.
- **Thread-Safe Button Release & Listener Shutdown:** Synchronized held-button release with an explicit lock so `stop(wait=True)` and worker exit never emit duplicate `mouseUp` events, and hardened `TriggerListener.stop()` / `reset_trigger_state()` against race conditions.
- **Config Profile Clamping & Temp Cleanup:** `_validate_profile` now clamps out-of-range values in hand-edited `config.json` files, and `Config.save()` removes orphaned `.tmp` files if `os.replace` fails.

---

## [2.3.0] - 2026-11-07 — "Vanguard"

### Added
- **Verified In-App Auto-Updater (`clickforge/core/updater.py`):** Background and manual GitHub Releases update checker with HTTPS enforcement, size & `SHA-256` digest verification, ZipSlip extraction guards, and a detached Windows self-installer with automatic `.cfbak` rollback.
- **Inline Update Banner (`UpdateBanner`):** Non-blocking header notification bar with live download progress (`MB` / `%`), **Update**, **Later**, **Skip**, and **Restart & Update** controls.
- **macOS Bundle Icon (`assets/icon.icns`):** Deterministic `1024x1024` master icon generated via `scripts/generate_assets.py` and wired into `clickforge.spec`.
- **Release Archive Flag (`build.py --zip`):** Packages folder builds directly into platform release `.zip` archives.

### Fixed
- **DPI Window Clipping:** Replaced fixed `460x690` window geometry with dynamic content-fit sizing (`_fit_to_content`) so scaled displays never clip the footer.
- **Preset Selection Persistence:** Starting the clicker on `Default`, `Fast`, or `Humanized` no longer flips the active preset to `Custom` unless settings were modified.
- **Hold-Mode Release & Panic Stop Latency:** `Hold` trigger release and `Esc` panic stop now halt `ClickEngine` directly on the listener thread instead of waiting on the UI poll queue.
- **Rapid Re-Toggle Race:** `ClickEngine.start()` cleanly joins an unwinding worker thread so rapid stop/start hotkey taps are not dropped.

---

## [2.2.0] - 2026-08-20 — "Precision"

### Added
- **Native Win32 `SendInput` Backend:** Pre-allocated `ctypes` input structures on Windows with portable `pynput` fallback on macOS and Linux.
- **Hybrid Sub-Millisecond Timer:** `winmm.timeBeginPeriod(1)` 1 ms scheduler resolution paired with interruptible sleeps and a final spin-wait window.
- **Gaussian Humanizer:** Clamped Gaussian interval jitter (`± % σ`), triangular hold duration (`min–max ms`), and fixed-position pixel spread (`± px`).
- **Fluent / Linear UI Overhaul:** High-contrast dark/light theme tokens, segmented controls, live rolling 1-second CPS telemetry, and fullscreen crosshair coordinate picker.
- **Mouse Side Button Triggers:** Support for `Mouse4` (`XButton1`) and `Mouse5` (`XButton2`) in both `Toggle` and `Hold` modes.

---

## [2.1.0] - 2026-09-20 — "Refine"

### Fixed
- Fixed coordinate input validation for negative screen positions.
- Fixed double-click metric tracking cadence and counter consistency.
- Fixed macOS bundle icon compatibility and added write permissions to release pipelines.

---

## [2.0.0] - 2026-08-20 — "Genesis"

### Added
- Complete rewrite from legacy Tkinter to modern CustomTkinter with Bento Grid layout.
- Added Gaussian Humanize Mode, multi-platform CI build pipeline, and custom theme auto-detection.
- Hotkey configuration and multi-button click support (Left, Right, Middle).
- Interval speed units (ms, sec, min, CPS) and repeat counters.

---

## [1.0.0] - 2026-08-19 — "Origin"

### Added
- Initial public release of ClickForge desktop auto-clicker.
- Core threading architecture, background click loop, and global hotkey listener.

</details>
