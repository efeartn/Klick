use std::borrow::Cow;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, RichText, ScrollArea,
    Sense, Stroke, SystemTheme, TextureHandle, Ui, Vec2, ViewportCommand,
};

use crate::core::clicker::{ClickEngine, ClickSettings, EngineSnapshot, StopReason};
use crate::core::config::{max_duration_for_unit, AppConfig, MAX_SEQUENCE_POINTS, PROFILE_NAMES};
use crate::core::hotkeys::{
    conflicts_with_numeric_entry, display_name as hotkey_display_name, TriggerEvent,
    TriggerListener,
};
use crate::core::input_backend::{create_native_backend, InputBackend, MouseButton};
use crate::core::installer;
use crate::core::sound::play_cue;
use crate::core::system::startup_warnings;
use crate::core::updater::{self, ReleaseInfo};
use crate::core::validation::{
    allow_float, allow_int, allow_uint, display_speed, effective_rate_hint, fmt_number,
    fmt_with_commas, parse_float, parse_int, sanitize_speed, to_interval_ms,
};
use crate::meta::{APP_EXE, APP_NAME, SETUP_EXE, VERSION, VERSION_TAG};
use crate::ui::icons::HeaderIconKind;
use crate::ui::picker::{CoordinatePicker, PickerOutcome};
use crate::ui::theme::{apply_visuals, install_native_fonts, Palette};
use crate::ui::widgets::{
    accent_button, card_frame, compact_icon_button, cps_sparkline, ghost_button,
    header_icon_button, keycap_button, number_field, row_label, section_title, segmented_control,
    status_pill, toggle_switch, warning_button, FieldAction, StatusPillState, CONTROL_H,
    WINDOW_WIDTH,
};

const STARTUP_UPDATE_DELAY_MS: u64 = 600;
const MIN_FULL_W: f32 = 380.0;
const MIN_FULL_H: f32 = 300.0;
const MIN_HUD_W: f32 = 280.0;
const MIN_HUD_H: f32 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpeedUnit {
    Ms,
    Sec,
    Min,
    Cps,
}

impl SpeedUnit {
    fn from_cfg(s: &str) -> Self {
        match s {
            "sec" => Self::Sec,
            "min" => Self::Min,
            "cps" => Self::Cps,
            _ => Self::Ms,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Ms => "ms",
            Self::Sec => "sec",
            Self::Min => "min",
            Self::Cps => "cps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepeatMode {
    Infinite,
    Fixed,
    Timer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DurationUnit {
    Sec,
    Min,
    Hr,
}

impl DurationUnit {
    fn from_cfg(s: &str) -> Self {
        match s {
            "min" => Self::Min,
            "hr" => Self::Hr,
            _ => Self::Sec,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Sec => "sec",
            Self::Min => "min",
            Self::Hr => "hr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerTarget {
    SingleFixed,
    AppendSequence,
    ReplaceSequence(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayoutSig {
    mini_hud: bool,
    banner: bool,
    repeat_extra: bool,
    fixed_xy: bool,
    point_count: usize,
    humanize: bool,
    modal: bool,
    progress_bar: bool,
    hold_capped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickCadence {
    Single,
    Double,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PositionMode {
    Cursor,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TriggerMode {
    Toggle,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileChoice {
    Default,
    Fast,
    Humanized,
    Custom,
}

impl ProfileChoice {
    fn from_str(s: &str) -> Self {
        match s {
            "Fast" => Self::Fast,
            "Humanized" => Self::Humanized,
            "Custom" => Self::Custom,
            _ => Self::Default,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Default => PROFILE_NAMES[0],
            Self::Fast => PROFILE_NAMES[1],
            Self::Humanized => PROFILE_NAMES[2],
            Self::Custom => PROFILE_NAMES[3],
        }
    }
}

enum AppEvent {
    EngineStopped(StopReason),
    Hotkey(TriggerEvent),
    UpdateFound(ReleaseInfo, bool),
    UpdateError(String, bool),
    UpdateProgress(u64, u64),
    UpdateExtracting,
    UpdateReady(PathBuf, PathBuf, ReleaseInfo),
    SetupProgress(u64, u64),
    SetupInstalled(PathBuf),
    SetupLaunched,
    SetupError(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerTone {
    Accent,
    Neutral,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerAction {
    UpdateNow,
    RestartAndUpdate,
    Later,
    SkipUpdate,
    CancelTransfer,
    OpenReleases,
    LaunchInstalled,
    Dismiss,
}

struct BannerState {
    title: String,
    detail: String,
    tone: BannerTone,
    progress: Option<f32>,
    actions: Vec<(&'static str, BannerAction, bool)>,
    auto_hide_at: Option<Instant>,
}

enum ModalDialog {
    UpdatePrompt {
        release: ReleaseInfo,
        formatted_notes: String,
    },
    SetupPrompt {
        create_desktop_shortcut: bool,
        portable_ok: bool,
    },
    ProfileIO {
        json_buf: String,
        copied_until: Option<Instant>,
        error: Option<String>,
    },
}

pub struct StartupOptions {
    pub preview_theme: Option<String>,
    pub preview_dialog: Option<String>,
    pub screenshot_out: Option<PathBuf>,
    pub profile: Option<String>,
    pub logo_image: Option<egui::ColorImage>,
}

#[cfg(target_os = "windows")]
#[derive(Debug, Clone, Copy)]
struct ModifierResizeState {
    hwnd: isize,
    start_cursor: (i32, i32),
    start_rect: (i32, i32, i32, i32),
    edge_x: i8,
    edge_y: i8,
    min_outer: (i32, i32),
    work_area: Option<(i32, i32, i32, i32)>,
    last_rect: (i32, i32, i32, i32),
}

pub struct KlickApp {
    config: AppConfig,
    backend: Arc<dyn InputBackend>,
    engine: Arc<ClickEngine>,
    hotkeys: TriggerListener,
    events_tx: Sender<AppEvent>,
    events_rx: Receiver<AppEvent>,

    logo_texture: Option<TextureHandle>,
    picker: CoordinatePicker,
    picker_target: PickerTarget,

    // UI text buffers + validation error flash timestamps
    speed_buf: String,
    speed_err: Option<Instant>,
    repeat_buf: String,
    repeat_err: Option<Instant>,
    duration_buf: String,
    duration_err: Option<Instant>,
    x_buf: String,
    y_buf: String,
    coords_err: Option<Instant>,
    jitter_buf: String,
    pos_jitter_buf: String,
    hold_min_buf: String,
    hold_max_buf: String,
    human_err: Option<Instant>,

    // Runtime & status
    trigger_is_hold: Arc<AtomicBool>,
    sound_cue_atomic: Arc<AtomicBool>,
    pending_start_at: Option<Instant>,
    cps_history: VecDeque<f32>,
    last_cps_sample: Instant,
    recording_hotkey: bool,
    any_field_focused: bool,
    cached_hotkey_label: String,
    hotkey_conflicts_numeric: bool,
    last_hotkeys_suspended: bool,
    #[cfg(target_os = "windows")]
    modifier_resize: Option<ModifierResizeState>,
    #[cfg(target_os = "windows")]
    last_mod_lmb_at: Option<Instant>,
    mini_hud: bool,
    saved_full_size: Vec2,
    saved_user_resized: bool,
    user_resized: bool,
    last_auto_size: Option<Vec2>,
    saved_aot_before_hud: Option<bool>,
    last_window_title: String,
    last_title_update: Instant,
    last_os_dark: Option<bool>,
    last_theme_mode: String,
    last_target_h: f32,
    last_layout_sig: Option<LayoutSig>,
    auto_resize_frames: u8,
    platform_warnings_checked: bool,

    // Auto-updater & Setup state
    startup_check_at: Option<Instant>,
    update_busy: bool,
    setup_busy: bool,
    applying_update: bool,
    update_release: Option<ReleaseInfo>,
    staged_update: Option<(PathBuf, PathBuf, ReleaseInfo)>,
    transfer_cancel: Option<Arc<AtomicBool>>,
    installed_exe_path: Option<PathBuf>,
    installed_in_programs: bool,
    banner: Option<BannerState>,
    modal: Option<ModalDialog>,
    preview_mode: bool,
    screenshot_out: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_requested: bool,
}

#[derive(Clone, Copy, Hash)]
enum Field {
    Speed,
    Count,
    Duration,
    X,
    Y,
    Jitter,
    Spread,
    HoldMin,
    HoldMax,
}

impl KlickApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: StartupOptions) -> Self {
        install_native_fonts(&cc.egui_ctx);

        let preview_mode = opts.preview_dialog.is_some()
            || opts.preview_theme.is_some()
            || opts.screenshot_out.is_some();

        let mut config = if preview_mode {
            AppConfig::default()
        } else {
            AppConfig::load_default()
        };
        if let Some(t) = &opts.preview_theme {
            if matches!(t.as_str(), "Dark" | "Light" | "System") {
                config.theme = t.clone();
            }
        }

        let mut startup_banner: Option<BannerState> = None;
        if let Some(spec) = &opts.profile {
            if let Err(err) = config.apply_cli_profile(spec) {
                startup_banner = Some(BannerState {
                    title: "Could not load --profile".to_string(),
                    detail: err,
                    tone: BannerTone::Danger,
                    progress: None,
                    actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                    auto_hide_at: None,
                });
            }
        }

        let mini_hud = opts.preview_dialog.as_deref() == Some("minihud");

        let pal = Palette::for_mode(&config.theme, &cc.egui_ctx);
        apply_visuals(&cc.egui_ctx, pal);
        cc.egui_ctx
            .send_viewport_cmd(ViewportCommand::SetTheme(if pal.is_dark {
                SystemTheme::Dark
            } else {
                SystemTheme::Light
            }));
        if mini_hud {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(
                    MIN_HUD_W, MIN_HUD_H,
                )));
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(348.0, 56.0)));
        } else if config.always_on_top {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        }

        let logo_texture = opts.logo_image.map(|img| {
            cc.egui_ctx
                .load_texture("klick_logo", img, egui::TextureOptions::LINEAR)
        });
        let (events_tx, events_rx) = mpsc::channel();

        let backend: Arc<dyn InputBackend> = Arc::from(create_native_backend());
        let tx_engine = events_tx.clone();
        let egui_for_engine = cc.egui_ctx.clone();
        let engine = Arc::new(ClickEngine::with_backend(
            Arc::clone(&backend),
            Some(Arc::new(move |reason| {
                let _ = tx_engine.send(AppEvent::EngineStopped(reason));
                egui_for_engine.request_repaint();
            })),
        ));

        let tx_hk = events_tx.clone();
        let egui_for_hk = cc.egui_ctx.clone();
        let engine_for_hk = Arc::clone(&engine);
        let trigger_is_hold = Arc::new(AtomicBool::new(config.trigger_mode == "hold"));
        let hold_for_hk = Arc::clone(&trigger_is_hold);
        let sound_cue_atomic = Arc::new(AtomicBool::new(config.sound_cue));
        let sound_for_hk = Arc::clone(&sound_cue_atomic);
        let hotkeys = TriggerListener::new(
            &config.hotkey,
            Arc::new(move |ev| {
                // Stop engine directly on listener thread for sub-ms Panic / Hold release latency.
                let stopped = match &ev {
                    TriggerEvent::Panic => engine_for_hk.stop(false),
                    TriggerEvent::Up if hold_for_hk.load(Ordering::Acquire) => {
                        engine_for_hk.stop(false)
                    }
                    _ => false,
                };
                if stopped {
                    play_cue(false, sound_for_hk.load(Ordering::Acquire));
                }
                let _ = tx_hk.send(AppEvent::Hotkey(ev));
                egui_for_hk.request_repaint();
            }),
        );
        if opts.screenshot_out.is_none() {
            hotkeys.start();
        }

        let modal = match opts.preview_dialog.as_deref() {
            Some("setup") => Some(ModalDialog::SetupPrompt {
                create_desktop_shortcut: true,
                portable_ok: false,
            }),
            Some("update") => {
                let release = ReleaseInfo {
                    tag: format!("v{VERSION}"),
                    version: updater::current_version(),
                    title: format!("v{VERSION}"),
                    page_url: updater::releases_page_url(),
                    notes: "### Highlights\n- Continuous Hold button mode (1x / 2x / Hold)\n- Random & reverse multi-point sequence order\n- Unified Shift+Click picking & startup update toggle".to_string(),
                    assets: vec![],
                };
                let formatted_notes = updater::format_release_notes(&release.notes);
                Some(ModalDialog::UpdatePrompt {
                    release,
                    formatted_notes,
                })
            }
            Some("profile") => Some(ModalDialog::ProfileIO {
                json_buf: config.export_profile_json().unwrap_or_default(),
                copied_until: None,
                error: None,
            }),
            _ => None,
        };
        let banner = if opts.preview_dialog.as_deref() == Some("banner") {
            Some(BannerState {
                title: format!("You're up to date (v{VERSION})"),
                detail: format!("Latest release: v{VERSION}"),
                tone: BannerTone::Neutral,
                progress: None,
                actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                auto_hide_at: None,
            })
        } else {
            startup_banner
        };

        let startup_check_at = if !preview_mode && config.auto_update_check {
            Some(Instant::now() + Duration::from_millis(STARTUP_UPDATE_DELAY_MS))
        } else {
            None
        };

        let cached_hotkey_label = hotkey_display_name(&config.hotkey);
        let hotkey_conflicts_numeric = conflicts_with_numeric_entry(&config.hotkey);
        let s = &config.settings;
        Self {
            speed_buf: fmt_number(s.speed_value),
            repeat_buf: s.repeat_count.to_string(),
            duration_buf: fmt_number(s.duration_value),
            x_buf: s.fixed_x.to_string(),
            y_buf: s.fixed_y.to_string(),
            jitter_buf: fmt_number(s.jitter_pct),
            pos_jitter_buf: s.pos_jitter_px.to_string(),
            hold_min_buf: fmt_number(s.hold_min_ms),
            hold_max_buf: fmt_number(s.hold_max_ms),
            saved_aot_before_hud: mini_hud.then_some(config.always_on_top),
            config,
            backend,
            engine,
            hotkeys,
            events_tx,
            events_rx,
            logo_texture,
            picker: CoordinatePicker::new(),
            picker_target: PickerTarget::SingleFixed,
            speed_err: None,
            repeat_err: None,
            duration_err: None,
            coords_err: None,
            human_err: None,
            trigger_is_hold,
            sound_cue_atomic,
            pending_start_at: None,
            cps_history: VecDeque::with_capacity(36),
            last_cps_sample: Instant::now(),
            recording_hotkey: false,
            any_field_focused: false,
            cached_hotkey_label,
            hotkey_conflicts_numeric,
            last_hotkeys_suspended: false,
            #[cfg(target_os = "windows")]
            modifier_resize: None,
            #[cfg(target_os = "windows")]
            last_mod_lmb_at: None,
            mini_hud,
            saved_full_size: Vec2::new(WINDOW_WIDTH, 560.0),
            saved_user_resized: false,
            user_resized: false,
            last_auto_size: if mini_hud {
                Some(Vec2::new(348.0, 56.0))
            } else {
                None
            },
            last_window_title: APP_NAME.to_string(),
            last_title_update: Instant::now(),
            last_os_dark: Some(pal.is_dark),
            last_theme_mode: String::new(),
            last_target_h: if mini_hud { 56.0 } else { 0.0 },
            last_layout_sig: None,
            auto_resize_frames: if mini_hud { 2 } else { 3 },
            platform_warnings_checked: preview_mode,
            startup_check_at,
            update_busy: false,
            setup_busy: false,
            applying_update: false,
            update_release: None,
            staged_update: None,
            transfer_cancel: None,
            installed_exe_path: None,
            installed_in_programs: installer::is_installed_in_programs(None),
            banner,
            modal,
            preview_mode,
            screenshot_out: opts.screenshot_out,
            screenshot_frames: 0,
            screenshot_requested: false,
        }
    }

    fn refresh_hotkey_cache(&mut self) {
        self.cached_hotkey_label = hotkey_display_name(&self.config.hotkey);
        self.hotkey_conflicts_numeric = conflicts_with_numeric_entry(&self.config.hotkey);
    }

    fn sync_buffers_from_config(&mut self) {
        let s = &self.config.settings;
        self.speed_buf = fmt_number(s.speed_value);
        self.repeat_buf = s.repeat_count.to_string();
        self.duration_buf = fmt_number(s.duration_value);
        self.x_buf = s.fixed_x.to_string();
        self.y_buf = s.fixed_y.to_string();
        self.sync_humanizer();
        self.speed_err = None;
        self.repeat_err = None;
        self.duration_err = None;
        self.coords_err = None;
        self.human_err = None;
    }

    fn sync_humanizer(&mut self) {
        let s = &self.config.settings;
        self.jitter_buf = fmt_number(s.jitter_pct);
        self.pos_jitter_buf = s.pos_jitter_px.to_string();
        self.hold_min_buf = fmt_number(s.hold_min_ms);
        self.hold_max_buf = fmt_number(s.hold_max_ms);
    }

    fn commit_all_fields(&mut self) {
        self.commit_speed();
        self.commit_repeat();
        self.commit_duration();
        self.commit_coords();
        self.commit_humanizer();
    }

    fn commit_speed(&mut self) {
        if let Some(val) = sanitize_speed(&self.speed_buf, &self.config.settings.speed_unit) {
            if (val - self.config.settings.speed_value).abs() > 1e-6 {
                self.config.settings.speed_value = val;
                self.mark_custom();
            }
            self.speed_buf = fmt_number(val);
        } else {
            self.speed_err = Some(Instant::now() + Duration::from_millis(850));
            self.speed_buf = fmt_number(self.config.settings.speed_value);
        }
    }

    fn commit_repeat(&mut self) {
        if let Some(n) = parse_int(&self.repeat_buf) {
            if n >= 1 {
                let clamped = (n as u64).clamp(1, 10_000_000);
                if clamped != self.config.settings.repeat_count {
                    self.config.settings.repeat_count = clamped;
                    self.mark_custom();
                }
                self.repeat_buf = clamped.to_string();
                return;
            }
        }
        self.repeat_err = Some(Instant::now() + Duration::from_millis(850));
        self.repeat_buf = self.config.settings.repeat_count.to_string();
    }

    fn commit_duration(&mut self) {
        if let Some(val) = parse_float(&self.duration_buf) {
            if val > 0.0 {
                let max_d = max_duration_for_unit(&self.config.settings.duration_unit);
                let clamped = (val.clamp(0.1, max_d) * 100.0).round() / 100.0;
                if (clamped - self.config.settings.duration_value).abs() > 1e-6 {
                    self.config.settings.duration_value = clamped;
                    self.mark_custom();
                }
                self.duration_buf = fmt_number(clamped);
                return;
            }
        }
        self.duration_err = Some(Instant::now() + Duration::from_millis(850));
        self.duration_buf = fmt_number(self.config.settings.duration_value);
    }

    fn commit_coords(&mut self) {
        let x = parse_int(&self.x_buf);
        let y = parse_int(&self.y_buf);
        if let (Some(xv), Some(yv)) = (x, y) {
            let xc = xv.clamp(-32768, 32767);
            let yc = yv.clamp(-32768, 32767);
            if xc != self.config.settings.fixed_x || yc != self.config.settings.fixed_y {
                self.config.settings.fixed_x = xc;
                self.config.settings.fixed_y = yc;
                self.mark_custom();
            }
            self.x_buf = xc.to_string();
            self.y_buf = yc.to_string();
        } else {
            self.coords_err = Some(Instant::now() + Duration::from_millis(850));
            self.x_buf = self.config.settings.fixed_x.to_string();
            self.y_buf = self.config.settings.fixed_y.to_string();
        }
    }

    fn commit_humanizer(&mut self) {
        let j = parse_float(&self.jitter_buf);
        let pj = parse_int(&self.pos_jitter_buf);
        let hmin = parse_float(&self.hold_min_buf);
        let hmax = parse_float(&self.hold_max_buf);
        if let (Some(jv), Some(pjv), Some(minv), Some(maxv)) = (j, pj, hmin, hmax) {
            let j_c = jv.clamp(0.0, 80.0);
            let pj_c = pjv.clamp(0, 50);
            let mut lo = minv.clamp(0.0, 500.0);
            let mut hi = maxv.clamp(0.0, 500.0);
            if lo > hi {
                std::mem::swap(&mut lo, &mut hi);
            }
            let changed = (j_c - self.config.settings.jitter_pct).abs() > 1e-6
                || pj_c != self.config.settings.pos_jitter_px
                || (lo - self.config.settings.hold_min_ms).abs() > 1e-6
                || (hi - self.config.settings.hold_max_ms).abs() > 1e-6;
            self.config.settings.jitter_pct = j_c;
            self.config.settings.pos_jitter_px = pj_c;
            self.config.settings.hold_min_ms = lo;
            self.config.settings.hold_max_ms = hi;
            if changed {
                self.mark_custom();
            }
        } else {
            self.human_err = Some(Instant::now() + Duration::from_millis(850));
        }
        self.sync_humanizer();
    }

    fn edit_number(&mut self, ui: &mut Ui, p: &Palette, field: Field, width: f32, editable: bool) {
        enum Number {
            Decimal(f64, f64, f64),
            Integer(i32, i32, i32),
        }
        use Number::*;
        let s = &self.config.settings;
        let (buf, error, number) = match field {
            Field::Speed => {
                let (min_s, max_s) = match s.speed_unit.as_str() {
                    "cps" => (0.0003, 1_000.0),
                    "sec" => (0.001, 3_600.0),
                    "min" => (0.0001, 60.0),
                    _ => (1.0, 3_600_000.0),
                };
                (
                    &mut self.speed_buf,
                    &mut self.speed_err,
                    Decimal(s.speed_value, min_s, max_s),
                )
            }
            Field::Count => (
                &mut self.repeat_buf,
                &mut self.repeat_err,
                Integer(s.repeat_count as i32, 1, 10_000_000),
            ),
            Field::Duration => (
                &mut self.duration_buf,
                &mut self.duration_err,
                Decimal(
                    s.duration_value,
                    0.1,
                    max_duration_for_unit(&s.duration_unit),
                ),
            ),
            Field::X => (
                &mut self.x_buf,
                &mut self.coords_err,
                Integer(s.fixed_x, -32768, 32767),
            ),
            Field::Y => (
                &mut self.y_buf,
                &mut self.coords_err,
                Integer(s.fixed_y, -32768, 32767),
            ),
            Field::Jitter => (
                &mut self.jitter_buf,
                &mut self.human_err,
                Decimal(s.jitter_pct, 0.0, 80.0),
            ),
            Field::Spread => (
                &mut self.pos_jitter_buf,
                &mut self.human_err,
                Integer(s.pos_jitter_px, 0, 50),
            ),
            Field::HoldMin => (
                &mut self.hold_min_buf,
                &mut self.human_err,
                Decimal(s.hold_min_ms, 0.0, 500.0),
            ),
            Field::HoldMax => (
                &mut self.hold_max_buf,
                &mut self.human_err,
                Decimal(s.hold_max_ms, 0.0, 500.0),
            ),
        };
        let filter: fn(&str) -> bool = match number {
            Decimal(..) => allow_float,
            Integer(_, min, _) if min < 0 => allow_int,
            Integer(..) => allow_uint,
        };
        let (resp, action, step) = number_field(ui, p, field, buf, width, filter, editable, *error);
        self.any_field_focused |= resp.has_focus();
        if editable && resp.hovered() {
            resp.on_hover_text(
                "Up/Down to adjust · Shift for 10 steps · Enter to apply · Esc to revert",
            );
        }
        if action == FieldAction::Revert {
            *error = None;
            *buf = match number {
                Decimal(value, ..) => fmt_number(value),
                Integer(value, ..) => value.to_string(),
            };
            return;
        }
        if step != 0 {
            match number {
                Decimal(value, min, max) => Self::step_float_buf(buf, value, step, min, max),
                Integer(value, min, max) => Self::step_int_buf(buf, value, step, min, max),
            }
        } else if action != FieldAction::Commit {
            return;
        }
        *error = None;
        match field {
            Field::Speed => self.commit_speed(),
            Field::Count => self.commit_repeat(),
            Field::Duration => self.commit_duration(),
            Field::X | Field::Y => self.commit_coords(),
            _ => self.commit_humanizer(),
        }
    }

    fn step_int_buf(buf: &mut String, fallback: i32, delta: i32, min: i32, max: i32) {
        let cur = parse_int(buf).unwrap_or(fallback);
        let next = cur.saturating_add(delta).clamp(min, max);
        *buf = next.to_string();
    }

    fn step_float_buf(buf: &mut String, fallback: f64, delta: i32, min: f64, max: f64) {
        let cur = parse_float(buf).unwrap_or(fallback);
        let step_unit = if (cur <= 1.0 && delta < 0) || (cur < 0.99 && delta > 0) {
            0.1
        } else {
            1.0
        };
        let next =
            ((cur + (delta as f64) * step_unit).clamp(min, max) * 10_000.0).round() / 10_000.0;
        *buf = fmt_number(next);
    }

    fn save_config(&self) {
        if !self.preview_mode {
            let _ = self.config.save();
        }
    }

    fn mark_custom(&mut self) {
        self.config.profile = "Custom".to_string();
        self.config.custom.clone_from(&self.config.settings);
        self.save_config();
    }

    fn build_click_settings(&self) -> ClickSettings {
        let s = &self.config.settings;
        let (fixed_position, sequence_points) = if s.position_mode == "fixed" {
            if s.points.len() >= 2 {
                (None, s.points.clone())
            } else {
                (Some((s.fixed_x, s.fixed_y)), Vec::new())
            }
        } else {
            (None, Vec::new())
        };
        ClickSettings {
            interval_ms: s.interval_ms(),
            button: MouseButton::from_str_lossy(&s.button),
            double_click: s.click_type == "double",
            hold_button: s.click_type == "hold",
            repeat_count: if s.repeat_mode == "fixed" && s.click_type != "hold" {
                s.repeat_count
            } else {
                0
            },
            max_duration_secs: if s.repeat_mode == "timer" {
                s.duration_secs()
            } else {
                0.0
            },
            fixed_position,
            sequence_points,
            sequence_random: s.sequence_random,
            humanize: s.humanize,
            jitter_pct: s.jitter_pct,
            hold_min_ms: s.hold_min_ms,
            hold_max_ms: s.hold_max_ms,
            position_jitter_px: s.pos_jitter_px,
            corner_failsafe: true,
        }
    }

    fn start_from_ui(&mut self) {
        if self.engine.is_active() {
            self.stop_clicking(false);
            return;
        }
        if self.pending_start_at.is_some() {
            self.pending_start_at = None;
            return;
        }
        if self.recording_hotkey || self.picker.is_active() {
            return;
        }
        if self.config.settings.position_mode == "cursor" {
            self.commit_all_fields();
            self.pending_start_at = Some(Instant::now() + Duration::from_secs(2));
        } else {
            self.start_clicking();
        }
    }

    fn start_clicking(&mut self) {
        let armed = self.pending_start_at.take().is_some();
        if self.engine.is_active()
            || self.recording_hotkey
            || self.picker.is_active()
            || self.modal.is_some()
        {
            return;
        }
        if !armed {
            self.commit_all_fields();
        }
        let settings = self.build_click_settings();
        if self.engine.start(settings) {
            self.cps_history.clear();
            self.cps_history.push_back(0.0);
            self.last_cps_sample = Instant::now();
            play_cue(true, self.config.sound_cue);
        }
    }

    fn stop_clicking(&mut self, wait: bool) {
        self.pending_start_at = None;
        if self.engine.stop(wait) {
            play_cue(false, self.config.sound_cue);
        }
    }

    fn toggle_clicking(&mut self) {
        if self.engine.is_active() {
            self.stop_clicking(false);
        } else {
            self.start_clicking();
        }
    }

    fn cancel_hotkey_recording(&mut self) {
        if self.recording_hotkey {
            self.recording_hotkey = false;
            self.hotkeys.set_recording(false);
        }
    }

    fn enter_mini_hud(&mut self, ctx: &egui::Context) {
        if self.mini_hud {
            return;
        }
        self.cancel_hotkey_recording();
        self.modal = None;
        if let Some(sz) = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size())) {
            if sz.y > 240.0 {
                self.saved_full_size = sz;
            }
        } else if self.last_target_h > 300.0 {
            self.saved_full_size.y = self.last_target_h;
        }
        self.saved_user_resized = self.user_resized;
        self.user_resized = false;
        self.saved_aot_before_hud = Some(self.config.always_on_top);
        self.mini_hud = true;
        self.last_target_h = 0.0;
        self.auto_resize_frames = 3;
        self.last_auto_size = Some(Vec2::new(348.0, 56.0));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(
            MIN_HUD_W, MIN_HUD_H,
        )));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(348.0, 56.0)));
    }

    fn exit_mini_hud(&mut self, ctx: &egui::Context) {
        if !self.mini_hud {
            return;
        }
        self.mini_hud = false;
        let restore_aot = self
            .saved_aot_before_hud
            .take()
            .unwrap_or(self.config.always_on_top);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if restore_aot {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(
            MIN_FULL_W, MIN_FULL_H,
        )));
        let restore_w = self.saved_full_size.x.max(MIN_FULL_W);
        let restore_h = self.saved_full_size.y.clamp(MIN_FULL_H, 1600.0);
        self.user_resized = self.saved_user_resized;
        self.last_target_h = restore_h;
        self.last_auto_size = Some(Vec2::new(restore_w, restore_h));
        self.auto_resize_frames = if self.user_resized { 0 } else { 3 };
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(restore_w, restore_h)));
    }

    fn sync_window_title(&mut self, ctx: &egui::Context, snap: &EngineSnapshot) {
        if !snap.active && self.pending_start_at.is_none() && self.last_window_title == APP_NAME {
            return;
        }
        let next = if snap.active {
            if self.config.settings.click_type == "hold" {
                format!("{APP_NAME} — Holding")
            } else {
                if self.last_title_update.elapsed() < Duration::from_millis(400)
                    && self.last_window_title.contains("Running")
                {
                    return;
                }
                format!(
                    "{APP_NAME} — Running ({} CPS)",
                    fmt_with_commas(snap.cps as u64)
                )
            }
        } else if self.pending_start_at.is_some() {
            format!("{APP_NAME} — Arming...")
        } else {
            APP_NAME.to_string()
        };
        if next != self.last_window_title {
            self.last_window_title = next.clone();
            self.last_title_update = Instant::now();
            ctx.send_viewport_cmd(ViewportCommand::Title(next));
        }
    }

    fn hold_duty_cap_ms(&self) -> Option<(f64, f64)> {
        if !self.config.settings.humanize || self.config.settings.click_type == "hold" {
            return None;
        }
        let preview_val = sanitize_speed(&self.speed_buf, &self.config.settings.speed_unit)
            .unwrap_or(self.config.settings.speed_value);
        let interval_ms = to_interval_ms(preview_val, &self.config.settings.speed_unit);
        let clicks_per_action = if self.config.settings.click_type == "double" {
            2.0
        } else {
            1.0
        };
        let cap_ms = interval_ms * 0.6 / clicks_per_action;
        let hold_max = parse_float(&self.hold_max_buf).unwrap_or(self.config.settings.hold_max_ms);
        if hold_max > cap_ms + 0.05 {
            Some((cap_ms, interval_ms))
        } else {
            None
        }
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.events_rx.try_recv() {
            match ev {
                AppEvent::EngineStopped(reason) => {
                    if matches!(reason, StopReason::Completed | StopReason::Failsafe) {
                        play_cue(false, self.config.sound_cue);
                    }
                    if reason == StopReason::Failsafe {
                        self.banner = Some(BannerState {
                            title: "Emergency Failsafe Triggered".to_string(),
                            detail: "Pointer entered top-left screen corner.".to_string(),
                            tone: BannerTone::Danger,
                            progress: None,
                            actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                            auto_hide_at: Some(Instant::now() + Duration::from_secs(4)),
                        });
                    }
                }
                AppEvent::Hotkey(hk) => match hk {
                    TriggerEvent::Panic => {
                        self.pending_start_at = None;
                        self.picker.cancel();
                        self.stop_clicking(false);
                    }
                    TriggerEvent::Down => {
                        if self.config.trigger_mode == "hold" {
                            self.start_clicking();
                        } else {
                            self.toggle_clicking();
                        }
                    }
                    TriggerEvent::Up => {
                        if self.config.trigger_mode == "hold" {
                            self.stop_clicking(false);
                        }
                    }
                    TriggerEvent::Recorded(binding) => {
                        self.recording_hotkey = false;
                        self.hotkeys.set_recording(false);
                        self.config.hotkey = binding;
                        self.refresh_hotkey_cache();
                        self.save_config();
                    }
                    TriggerEvent::RecordCancelled => {
                        self.recording_hotkey = false;
                        self.hotkeys.set_recording(false);
                    }
                },
                AppEvent::UpdateFound(release, manual) => {
                    self.update_busy = false;
                    if let Ok(d) = SystemTime::now().duration_since(UNIX_EPOCH) {
                        self.config.last_update_check = d.as_secs_f64();
                        self.save_config();
                    }
                    if updater::is_newer(release.version, None) {
                        let ver = release.version_text();
                        self.update_release = Some(release.clone());
                        if !manual && ver == self.config.skipped_version {
                            continue;
                        }
                        if self.engine.is_active()
                            || self.pending_start_at.is_some()
                            || self.mini_hud
                            || self.modal.is_some()
                            || self.recording_hotkey
                            || self.picker.is_active()
                            || self.any_field_focused
                        {
                            self.banner = Some(BannerState {
                                title: format!("Update available: v{ver}"),
                                detail: format!("You're on v{VERSION} · Update now?"),
                                tone: BannerTone::Accent,
                                progress: None,
                                actions: vec![
                                    ("Skip", BannerAction::SkipUpdate, false),
                                    ("Later", BannerAction::Later, false),
                                    ("Update Now", BannerAction::UpdateNow, true),
                                ],
                                auto_hide_at: None,
                            });
                        } else {
                            self.cancel_hotkey_recording();
                            self.banner = None;
                            let formatted_notes = updater::format_release_notes(&release.notes);
                            self.modal = Some(ModalDialog::UpdatePrompt {
                                release,
                                formatted_notes,
                            });
                        }
                    } else {
                        self.update_release = None;
                        if manual {
                            self.banner = Some(BannerState {
                                title: format!("You're up to date (v{VERSION})"),
                                detail: format!("Latest release: v{}", release.version_text()),
                                tone: BannerTone::Neutral,
                                progress: None,
                                actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                                auto_hide_at: Some(Instant::now() + Duration::from_secs(4)),
                            });
                        }
                    }
                }
                AppEvent::UpdateError(msg, manual) => {
                    self.update_busy = false;
                    self.transfer_cancel = None;
                    if msg == "Download cancelled." {
                        self.banner = None;
                    } else if manual {
                        self.banner = Some(BannerState {
                            title: "Update check failed".to_string(),
                            detail: msg,
                            tone: BannerTone::Danger,
                            progress: None,
                            actions: vec![
                                ("Releases", BannerAction::OpenReleases, false),
                                ("Dismiss", BannerAction::Dismiss, false),
                            ],
                            auto_hide_at: None,
                        });
                    }
                }
                AppEvent::UpdateProgress(got, total) => {
                    if let Some(b) = &mut self.banner {
                        if total > 0 {
                            b.progress = Some((got as f32 / total as f32).clamp(0.0, 1.0));
                            b.detail = format!(
                                "{:.1} MB / {:.1} MB",
                                got as f64 / (1024.0 * 1024.0),
                                total as f64 / (1024.0 * 1024.0)
                            );
                        } else {
                            b.detail =
                                format!("{:.1} MB downloaded", got as f64 / (1024.0 * 1024.0));
                        }
                    }
                }
                AppEvent::UpdateExtracting => {
                    if let Some(b) = &mut self.banner {
                        b.progress = Some(1.0);
                        b.detail = "Verifying & extracting update...".to_string();
                        b.actions.clear();
                    }
                }
                AppEvent::UpdateReady(staged, workdir, release) => {
                    self.update_busy = false;
                    self.transfer_cancel = None;
                    let ver = release.version_text();
                    self.staged_update = Some((staged, workdir, release));
                    self.banner = Some(BannerState {
                        title: format!("Update v{ver} ready to install"),
                        detail: "Click Restart & Update to apply and relaunch.".to_string(),
                        tone: BannerTone::Accent,
                        progress: Some(1.0),
                        actions: vec![
                            ("Later", BannerAction::Later, false),
                            ("Restart & Update", BannerAction::RestartAndUpdate, true),
                        ],
                        auto_hide_at: None,
                    });
                }
                AppEvent::SetupProgress(got, total) => {
                    if let Some(b) = &mut self.banner {
                        if total > 0 {
                            b.progress = Some((got as f32 / total as f32).clamp(0.0, 1.0));
                            b.detail = format!(
                                "{:.1} MB / {:.1} MB",
                                got as f64 / (1024.0 * 1024.0),
                                total as f64 / (1024.0 * 1024.0)
                            );
                        } else {
                            b.detail =
                                format!("{:.1} MB downloaded", got as f64 / (1024.0 * 1024.0));
                        }
                    }
                }
                AppEvent::SetupInstalled(path) => {
                    self.setup_busy = false;
                    self.installed_in_programs = true;
                    self.installed_exe_path = Some(path);
                    self.banner = Some(BannerState {
                        title: format!("{APP_NAME} installed for your account"),
                        detail: "Available in the Start menu and Installed Apps.".to_string(),
                        tone: BannerTone::Accent,
                        progress: None,
                        actions: vec![
                            ("Dismiss", BannerAction::Dismiss, false),
                            ("Launch Installed", BannerAction::LaunchInstalled, true),
                        ],
                        auto_hide_at: None,
                    });
                }
                AppEvent::SetupLaunched => {
                    self.setup_busy = false;
                    self.transfer_cancel = None;
                    self.banner = Some(BannerState {
                        title: "Setup wizard started".to_string(),
                        detail: format!("Follow {APP_NAME} Setup to finish installing."),
                        tone: BannerTone::Accent,
                        progress: None,
                        actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                        auto_hide_at: Some(Instant::now() + Duration::from_secs(5)),
                    });
                }
                AppEvent::SetupError(msg) => {
                    self.setup_busy = false;
                    self.transfer_cancel = None;
                    if msg == "Download cancelled." {
                        self.banner = None;
                    } else {
                        self.banner = Some(BannerState {
                            title: "Setup could not complete".to_string(),
                            detail: msg,
                            tone: BannerTone::Danger,
                            progress: None,
                            actions: vec![
                                ("Releases", BannerAction::OpenReleases, false),
                                ("Dismiss", BannerAction::Dismiss, false),
                            ],
                            auto_hide_at: None,
                        });
                    }
                }
            }
        }

        if self.pending_start_at.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.pending_start_at = None;
        }
        if let Some(deadline) = self.pending_start_at {
            if Instant::now() >= deadline {
                self.start_clicking();
            }
        }
        if let Some(b) = &self.banner {
            if b.auto_hide_at.is_some_and(|t| Instant::now() >= t) {
                self.banner = None;
            }
        }
        if let Some(when) = self.startup_check_at {
            if Instant::now() >= when {
                self.startup_check_at = None;
                if !matches!(self.modal, Some(ModalDialog::SetupPrompt { .. })) {
                    self.check_for_updates(false, ctx);
                }
            }
        }
        if !self.platform_warnings_checked {
            self.platform_warnings_checked = true;
            if self.banner.is_none() {
                if let Some(warn) = startup_warnings().into_iter().next() {
                    self.banner = Some(BannerState {
                        title: "Platform Permission Notice".to_string(),
                        detail: warn,
                        tone: BannerTone::Neutral,
                        progress: None,
                        actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                        auto_hide_at: None,
                    });
                }
            }
        }
    }

    fn check_for_updates(&mut self, manual: bool, ctx: &egui::Context) {
        if self.update_busy || self.setup_busy || self.applying_update {
            return;
        }
        if manual {
            if let Some((staged, _, rel)) = &self.staged_update {
                if staged.is_dir() {
                    let ver = rel.version_text();
                    self.banner = Some(BannerState {
                        title: format!("Update v{ver} ready to install"),
                        detail: "Click Restart & Update to apply and relaunch.".to_string(),
                        tone: BannerTone::Accent,
                        progress: Some(1.0),
                        actions: vec![
                            ("Later", BannerAction::Later, false),
                            ("Restart & Update", BannerAction::RestartAndUpdate, true),
                        ],
                        auto_hide_at: None,
                    });
                    return;
                }
                self.staged_update = None;
            }
        }

        self.update_busy = true;
        if manual {
            self.banner = Some(BannerState {
                title: "Checking for updates...".to_string(),
                detail: format!("Current version: v{VERSION}"),
                tone: BannerTone::Neutral,
                progress: None,
                actions: vec![],
                auto_hide_at: None,
            });
        }

        let tx = self.events_tx.clone();
        let repaint = ctx.clone();
        thread::Builder::new()
            .name("Klick-UpdateCheck".to_string())
            .spawn(move || {
                match updater::fetch_latest() {
                    Ok(rel) => {
                        let _ = tx.send(AppEvent::UpdateFound(rel, manual));
                    }
                    Err(err) => {
                        let _ = tx.send(AppEvent::UpdateError(err, manual));
                    }
                }
                repaint.request_repaint();
            })
            .ok();
    }

    fn start_update_install(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.update_release.clone() else {
            let _ = open::that(updater::releases_page_url());
            return;
        };
        let (can_self, _) = updater::can_self_update();
        if !can_self {
            let _ = open::that(&rel.page_url);
            return;
        }
        let Some(asset) = rel.asset_for_platform().cloned() else {
            let _ = open::that(&rel.page_url);
            return;
        };

        let ver_text = rel.version_text();
        if let Some((staged, _, cached_rel)) = &self.staged_update {
            if cached_rel.version_text() == ver_text && staged.join(APP_EXE).is_file() {
                self.banner = Some(BannerState {
                    title: format!("Update v{ver_text} ready to install"),
                    detail: "Click Restart & Update to apply and relaunch.".to_string(),
                    tone: BannerTone::Accent,
                    progress: Some(1.0),
                    actions: vec![
                        ("Later", BannerAction::Later, false),
                        ("Restart & Update", BannerAction::RestartAndUpdate, true),
                    ],
                    auto_hide_at: None,
                });
                return;
            }
        }

        self.update_busy = true;
        let cancel = Arc::new(AtomicBool::new(false));
        self.transfer_cancel = Some(Arc::clone(&cancel));
        self.banner = Some(BannerState {
            title: format!("Downloading {APP_NAME} v{ver_text}..."),
            detail: "Connecting to GitHub Releases...".to_string(),
            tone: BannerTone::Accent,
            progress: Some(0.0),
            actions: vec![("Cancel", BannerAction::CancelTransfer, false)],
            auto_hide_at: None,
        });

        let tx = self.events_tx.clone();
        let repaint = ctx.clone();
        thread::Builder::new()
            .name("Klick-UpdateDownload".to_string())
            .spawn(move || {
                let workdir = std::env::temp_dir().join(format!("{APP_NAME}-update-{ver_text}"));
                let mut last_emit = Instant::now();
                let res = updater::download_asset(
                    &asset,
                    &workdir,
                    |got, total| {
                        if last_emit.elapsed() >= Duration::from_millis(60)
                            || (total > 0 && got >= total)
                        {
                            last_emit = Instant::now();
                            let _ = tx.send(AppEvent::UpdateProgress(got, total));
                            repaint.request_repaint();
                        }
                    },
                    &cancel,
                );
                match res {
                    Ok(zip_path) => {
                        let _ = tx.send(AppEvent::UpdateExtracting);
                        repaint.request_repaint();
                        match updater::stage_update(&zip_path, &workdir) {
                            Ok(staged) => {
                                let _ = tx.send(AppEvent::UpdateReady(staged, workdir, rel));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::UpdateError(e, true));
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::UpdateError(e, true));
                    }
                }
                repaint.request_repaint();
            })
            .ok();
    }

    fn handle_banner_action(&mut self, action: BannerAction, ctx: &egui::Context) {
        match action {
            BannerAction::UpdateNow => {
                self.banner = None;
                self.start_update_install(ctx);
            }
            BannerAction::RestartAndUpdate => {
                if self.applying_update {
                    return;
                }
                let launch_res = {
                    let Some((staged, workdir, rel)) = self.staged_update.as_ref() else {
                        return;
                    };
                    let ver = rel.version_text();
                    updater::launch_self_updater(staged, workdir, &ver)
                };
                if let Err(err) = launch_res {
                    self.banner = Some(BannerState {
                        title: "Could not restart updater".to_string(),
                        detail: err,
                        tone: BannerTone::Danger,
                        progress: None,
                        actions: vec![
                            ("Releases", BannerAction::OpenReleases, false),
                            ("Dismiss", BannerAction::Dismiss, false),
                        ],
                        auto_hide_at: None,
                    });
                } else {
                    self.applying_update = true;
                    self.staged_update = None;
                    self.stop_clicking(true);
                    self.hotkeys.stop();
                    let _ = self.config.save();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            BannerAction::Later | BannerAction::Dismiss => {
                self.banner = None;
            }
            BannerAction::SkipUpdate => {
                if let Some(rel) = &self.update_release {
                    self.config.skipped_version = rel.version_text();
                    let _ = self.config.save();
                }
                self.banner = None;
            }
            BannerAction::CancelTransfer => {
                if let Some(c) = &self.transfer_cancel {
                    c.store(true, std::sync::atomic::Ordering::Release);
                }
                // Wait for the worker to acknowledge cancellation before starting another transfer.
                self.banner = None;
            }
            BannerAction::OpenReleases => {
                let url = self
                    .update_release
                    .as_ref()
                    .map(|r| r.page_url.clone())
                    .unwrap_or_else(updater::releases_page_url);
                let _ = open::that(url);
            }
            BannerAction::LaunchInstalled => {
                if let Some(path) = self.installed_exe_path.clone() {
                    if installer::launch_exe(&path).is_ok() {
                        self.stop_clicking(true);
                        self.hotkeys.stop();
                        let _ = self.config.save();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn run_windows_setup(
        &mut self,
        ctx: &egui::Context,
        desktop_shortcut: bool,
        portable_ok: bool,
    ) {
        self.modal = None;
        if self.setup_busy || self.update_busy || self.applying_update {
            return;
        }
        self.setup_busy = true;
        let tx = self.events_tx.clone();
        let repaint = ctx.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.banner = Some(if portable_ok {
            BannerState {
                title: format!("Installing {APP_NAME}..."),
                detail: "Adding shortcuts and registering with Windows.".to_string(),
                tone: BannerTone::Accent,
                progress: None,
                actions: vec![],
                auto_hide_at: None,
            }
        } else {
            self.transfer_cancel = Some(Arc::clone(&cancel));
            BannerState {
                title: format!("Downloading {SETUP_EXE}..."),
                detail: "Connecting to GitHub Releases...".to_string(),
                tone: BannerTone::Accent,
                progress: Some(0.0),
                actions: vec![("Cancel", BannerAction::CancelTransfer, false)],
                auto_hide_at: None,
            }
        });
        let worker = thread::Builder::new()
            .name("Klick-Setup".to_string())
            .spawn(move || {
                let result = if portable_ok {
                    installer::install_portable_to_programs(desktop_shortcut)
                        .map(AppEvent::SetupInstalled)
                } else {
                    let mut last_emit = Instant::now();
                    installer::download_and_launch_setup(
                        |got, total| {
                            if last_emit.elapsed() >= Duration::from_millis(60)
                                || (total > 0 && got >= total)
                            {
                                last_emit = Instant::now();
                                let _ = tx.send(AppEvent::SetupProgress(got, total));
                                repaint.request_repaint();
                            }
                        },
                        &cancel,
                    )
                    .map(|()| AppEvent::SetupLaunched)
                };
                let _ = tx.send(result.unwrap_or_else(AppEvent::SetupError));
                repaint.request_repaint();
            });
        if let Err(err) = worker {
            let _ = self.events_tx.send(AppEvent::SetupError(err.to_string()));
            ctx.request_repaint();
        }
    }

    fn render_status(&self, ui: &mut Ui, p: &Palette, active: bool) {
        let state = if active {
            StatusPillState::Running
        } else if self.pending_start_at.is_some() {
            StatusPillState::Arming
        } else {
            StatusPillState::Ready
        };
        status_pill(ui, p, state);
    }

    fn render_header(&mut self, ui: &mut Ui, p: &Palette, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if let Some(tex) = &self.logo_texture {
                ui.image((tex.id(), Vec2::splat(22.0)));
            }
            if ui.available_width() >= 350.0 {
                ui.label(
                    RichText::new(APP_NAME)
                        .font(FontId::proportional(15.5))
                        .strong()
                        .color(p.text),
                );
            }
            if ui.available_width() >= 365.0 {
                ui.label(
                    RichText::new(VERSION_TAG)
                        .font(FontId::monospace(11.0))
                        .color(p.text_faint),
                )
                .on_hover_ui(|ui| {
                    ui.label(format!("{APP_NAME} {VERSION_TAG}"));
                });
            }

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let active = self.engine.is_active();
                self.render_status(ui, p, active);

                if cfg!(target_os = "windows") && !self.installed_in_programs {
                    let enabled = !self.setup_busy
                        && !self.update_busy
                        && !active
                        && self.pending_start_at.is_none();
                    let btn = ghost_button(ui, p, "Setup", Vec2::new(50.0, 28.0), enabled);
                    if btn
                        .on_hover_text("Install Klick to Windows Programs")
                        .clicked()
                    {
                        self.cancel_hotkey_recording();
                        self.modal = Some(ModalDialog::SetupPrompt {
                            create_desktop_shortcut: true,
                            portable_ok: installer::can_install_portable(),
                        });
                    }
                }

                let has_newer = self
                    .update_release
                    .as_ref()
                    .is_some_and(|r| updater::is_newer(r.version, None));
                let upd_tip: Cow<'static, str> = if has_newer {
                    let ver = self
                        .update_release
                        .as_ref()
                        .map(|r| r.version_text())
                        .unwrap_or_default();
                    Cow::Owned(format!("Update available: v{ver}"))
                } else {
                    Cow::Borrowed("Check for updates")
                };
                if header_icon_button(
                    ui,
                    p,
                    HeaderIconKind::Update,
                    false,
                    has_newer.then_some(p.accent),
                    upd_tip.as_ref(),
                )
                .clicked()
                {
                    self.check_for_updates(true, ctx);
                }

                if header_icon_button(
                    ui,
                    p,
                    HeaderIconKind::MiniHud,
                    false,
                    None,
                    "Switch to compact Mini-HUD bar",
                )
                .clicked()
                {
                    self.enter_mini_hud(ctx);
                }

                let pin_kind = if self.config.always_on_top {
                    HeaderIconKind::PinOn
                } else {
                    HeaderIconKind::PinOff
                };
                let pin_tip = if self.config.always_on_top {
                    "Always on top: On"
                } else {
                    "Always on top: Off"
                };
                if header_icon_button(ui, p, pin_kind, self.config.always_on_top, None, pin_tip)
                    .clicked()
                {
                    self.config.always_on_top = !self.config.always_on_top;
                    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                        if self.config.always_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        },
                    ));
                    self.save_config();
                }

                let (theme_kind, theme_tip) = match self.config.theme.as_str() {
                    "Light" => (HeaderIconKind::ThemeLight, "Theme: Light (click to cycle)"),
                    "Dark" => (HeaderIconKind::ThemeDark, "Theme: Dark (click to cycle)"),
                    _ => (
                        HeaderIconKind::ThemeSystem,
                        "Theme: System (click to cycle)",
                    ),
                };
                if header_icon_button(ui, p, theme_kind, false, None, theme_tip).clicked() {
                    self.config.theme = match self.config.theme.as_str() {
                        "System" => "Dark",
                        "Dark" => "Light",
                        _ => "System",
                    }
                    .to_string();
                    self.save_config();
                }

                let sound_kind = if self.config.sound_cue {
                    HeaderIconKind::SoundOn
                } else {
                    HeaderIconKind::SoundOff
                };
                let sound_tip = if self.config.sound_cue {
                    "Audio cue: On"
                } else {
                    "Audio cue: Off"
                };
                if header_icon_button(ui, p, sound_kind, self.config.sound_cue, None, sound_tip)
                    .clicked()
                {
                    self.config.sound_cue = !self.config.sound_cue;
                    self.sound_cue_atomic
                        .store(self.config.sound_cue, Ordering::Release);
                    if self.config.sound_cue {
                        play_cue(true, true);
                    }
                    self.save_config();
                }
            });
        });
    }

    fn render_banner(&mut self, ui: &mut Ui, p: &Palette, ctx: &egui::Context) {
        let mut clicked_action: Option<BannerAction> = None;
        {
            let Some(b) = self.banner.as_ref() else {
                return;
            };
            let border_col = match b.tone {
                BannerTone::Accent => p.accent,
                BannerTone::Danger => p.danger,
                BannerTone::Neutral => p.border_strong,
            };

            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(&b.title)
                            .font(FontId::proportional(12.5))
                            .strong()
                            .color(p.text),
                    );
                    if !b.detail.is_empty() {
                        ui.label(
                            RichText::new(&b.detail)
                                .font(FontId::proportional(11.5))
                                .color(p.text_muted),
                        );
                    }
                    if let Some(frac) = b.progress {
                        ui.add_space(4.0);
                        let bar_w = ui.available_width();
                        let (bar_rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 5.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(bar_rect, CornerRadius::same(3), p.field);
                        if frac > 0.0 {
                            let mut fill_rect = bar_rect;
                            fill_rect.max.x = bar_rect.min.x + bar_rect.width() * frac;
                            ui.painter()
                                .rect_filled(fill_rect, CornerRadius::same(3), p.accent);
                        }
                    }
                    if !b.actions.is_empty() {
                        ui.add_space(6.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 26.0),
                            egui::Layout::right_to_left(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for &(label, act, primary) in b.actions.iter().rev() {
                                    let w = (label.len() as f32 * 7.2 + 24.0).max(66.0);
                                    let r = if primary {
                                        accent_button(
                                            ui,
                                            p,
                                            label,
                                            Vec2::new(w, 26.0),
                                            false,
                                            11.5,
                                            6,
                                        )
                                    } else {
                                        ghost_button(ui, p, label, Vec2::new(w, 26.0), true)
                                    };
                                    if r.clicked() {
                                        clicked_action = Some(act);
                                    }
                                }
                            },
                        );
                    }
                });
        }

        if let Some(act) = clicked_action {
            self.handle_banner_action(act, ctx);
        }
        ui.add_space(8.0);
    }

    fn render_mini_hud(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        ctx: &egui::Context,
        snap: &EngineSnapshot,
    ) {
        let active = snap.active;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.available_width() >= 320.0 {
                if let Some(tex) = &self.logo_texture {
                    ui.image((tex.id(), Vec2::splat(20.0)));
                }
            }
            let seq_len = self.config.settings.points.len();
            let is_hold = self.config.settings.click_type == "hold";
            let sub: Cow<'static, str> = if snap.target > 0 {
                if snap.target > 9999 {
                    Cow::Owned(format!("{}%", snap.run_clicks * 100 / snap.target))
                } else {
                    Cow::Owned(format!("{}/{}", snap.run_clicks, snap.target))
                }
            } else if snap.target_duration_secs > 0.0 {
                let rem = (snap.target_duration_secs - snap.elapsed_secs).max(0.0);
                Cow::Owned(format!("{rem:.1}s"))
            } else if snap.active && is_hold {
                Cow::Borrowed("Holding")
            } else if snap.active && self.config.settings.position_mode == "fixed" && seq_len >= 2 {
                let pt_no = (snap.current_point_idx + 1).min(seq_len);
                Cow::Owned(format!("#{pt_no}/{seq_len}"))
            } else {
                Cow::Borrowed("CPS")
            };
            let hud_resp = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if active && is_hold {
                        ui.label(
                            RichText::new("HOLD")
                                .font(FontId::monospace(16.0))
                                .strong()
                                .color(p.accent),
                        );
                    } else {
                        ui.label(
                            RichText::new(fmt_with_commas(snap.cps as u64))
                                .font(FontId::monospace(20.0))
                                .strong()
                                .color(if active { p.accent } else { p.text }),
                        );
                    }
                    ui.label(
                        RichText::new(sub.as_ref())
                            .font(FontId::monospace(11.0))
                            .color(p.text_muted),
                    );
                })
                .response;
            if hud_resp.hovered() {
                let hk_name = &self.cached_hotkey_label;
                hud_resp.on_hover_text(format!(
                    "Total: {} clicks · Elapsed: {} · Hotkey: {hk_name}",
                    fmt_with_commas(snap.total),
                    fmt_elapsed(snap.elapsed_secs),
                ));
            }

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if compact_icon_button(
                    ui,
                    p,
                    HeaderIconKind::ExpandHud,
                    Vec2::new(28.0, 30.0),
                    true,
                    "Expand back to full window",
                )
                .clicked()
                {
                    self.exit_mini_hud(ctx);
                }

                if let Some(deadline) = self.pending_start_at {
                    let rem = deadline
                        .saturating_duration_since(Instant::now())
                        .as_secs_f32()
                        .max(0.1);
                    if warning_button(ui, p, &format!("{rem:.1}s"), Vec2::new(72.0, 30.0), 12.0, 7)
                        .on_hover_text("Click to cancel pending start")
                        .clicked()
                    {
                        self.start_from_ui();
                    }
                } else {
                    let lbl = if active { "STOP" } else { "START" };
                    if accent_button(ui, p, lbl, Vec2::new(72.0, 30.0), active, 12.0, 7).clicked() {
                        self.start_from_ui();
                    }
                }

                if ui.available_width() >= 78.0 {
                    self.render_status(ui, p, active);
                }
            });
        });

        render_progress_bar(ui, p, snap, 3.0, 4.0);
    }

    fn render_telemetry_card(&mut self, ui: &mut Ui, p: &Palette, snap: &EngineSnapshot) {
        let active = snap.active;
        let arming = self.pending_start_at.is_some();
        let is_hold = self.config.settings.click_type == "hold";

        card_frame(p, active).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if active && is_hold {
                    ui.label(
                        RichText::new("HOLD")
                            .font(FontId::monospace(22.0))
                            .strong()
                            .color(p.accent),
                    );
                } else {
                    ui.label(
                        RichText::new(fmt_with_commas(snap.cps as u64))
                            .font(FontId::monospace(27.0))
                            .strong()
                            .color(if active { p.accent } else { p.text }),
                    );
                }
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    section_title(ui, p, if active && is_hold { "CONTINUOUS HOLD" } else { "LIVE CPS" });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if snap.target > 0 {
                            let run_resp = ui.label(
                                RichText::new(format!(
                                    "Run: {} / {}",
                                    fmt_with_commas(snap.run_clicks),
                                    fmt_with_commas(snap.target)
                                ))
                                .font(FontId::monospace(11.0))
                                .color(p.text_muted),
                            );
                            if run_resp.hovered() {
                                run_resp.on_hover_text(format!(
                                    "Session total: {} clicks",
                                    fmt_with_commas(snap.total)
                                ));
                            }
                        } else {
                            ui.label(
                                RichText::new(format!("Total: {}", fmt_with_commas(snap.total)))
                                    .font(FontId::monospace(11.0))
                                    .color(p.text_muted),
                            );
                        }

                        if snap.target_duration_secs > 0.0 {
                            let dur_resp = ui.label(
                                RichText::new(format!(
                                    "· {} / {}",
                                    fmt_elapsed(snap.elapsed_secs),
                                    fmt_elapsed(snap.target_duration_secs),
                                ))
                                .font(FontId::monospace(11.0))
                                .color(p.text_faint),
                            );
                            if dur_resp.hovered() {
                                let rem = (snap.target_duration_secs - snap.elapsed_secs).max(0.0);
                                dur_resp.on_hover_text(format!("Time remaining: {:.1} s", rem));
                            }
                        } else {
                            ui.label(
                                RichText::new(format!("· {}", fmt_elapsed(snap.elapsed_secs)))
                                    .font(FontId::monospace(11.0))
                                    .color(p.text_faint),
                            )
                            .on_hover_text("Elapsed run duration");
                        }
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let can_reset = !active
                        && !arming
                        && (snap.total > 0
                            || snap.run_clicks > 0
                            || snap.target > 0
                            || snap.target_duration_secs > 0.0
                            || snap.elapsed_secs > 0.0
                            || !self.cps_history.is_empty());
                    if ghost_button(ui, p, "Reset", Vec2::new(60.0, 28.0), can_reset)
                        .on_hover_text("Reset click counter and timer")
                        .clicked()
                    {
                        self.engine.reset_stats();
                        self.cps_history.clear();
                    }
                    ui.add_space(6.0);
                    let spark_w = (ui.available_width() - 8.0).clamp(0.0, 96.0);
                    if self.cps_history.is_empty() && spark_w >= 78.0 {
                        let (action, key) = if arming {
                            ("Cancel", "Esc")
                        } else if self.config.trigger_mode == "hold" {
                            ("Hold", self.cached_hotkey_label.as_str())
                        } else {
                            ("Tap", self.cached_hotkey_label.as_str())
                        };
                        if key.chars().count() <= 8 {
                            ui.label(
                                RichText::new(format!("{action} {key}"))
                                    .size(12.0)
                                    .color(p.accent),
                            );
                        }
                    } else if spark_w >= 44.0 {
                        cps_sparkline(ui, p, &self.cps_history, active, Vec2::new(spark_w, 28.0));
                    }
                });
            });

            render_progress_bar(ui, p, snap, 3.0, 6.0);

            // 1px hairline divider
            ui.add_space(7.0);
            let div_rect = ui
                .allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover())
                .0;
            ui.painter().rect_filled(div_rect, 0, p.border);
            ui.add_space(7.0);

            // Preset selector + Import/Export JSON button
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(50.0, CONTROL_H),
                    egui::Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new("Preset")
                                .font(FontId::proportional(11.5))
                                .color(p.text_muted),
                        );
                    },
                );
                let mut choice = ProfileChoice::from_str(&self.config.profile);
                let editable = !active && !arming;
                let seg_w = (ui.available_width() - 34.0).max(160.0);
                if segmented_control(
                    ui,
                    p,
                    "preset_seg",
                    &mut choice,
                    &[
                        (ProfileChoice::Default, "Default"),
                        (ProfileChoice::Fast, "Fast"),
                        (ProfileChoice::Humanized, "Humanized"),
                        (ProfileChoice::Custom, "Custom"),
                    ],
                    editable,
                    seg_w,
                ) {
                    self.config.apply_preset(choice.as_str());
                    self.engine.clear_idle_targets();
                    self.sync_buffers_from_config();
                    self.save_config();
                }
                if compact_icon_button(
                    ui,
                    p,
                    HeaderIconKind::ProfileIO,
                    Vec2::new(28.0, CONTROL_H),
                    editable,
                    "Import or export profile JSON",
                )
                .clicked()
                    && editable
                {
                    self.commit_all_fields();
                    self.cancel_hotkey_recording();
                    self.modal = Some(ModalDialog::ProfileIO {
                        json_buf: self.config.export_profile_json().unwrap_or_default(),
                        copied_until: None,
                        error: None,
                    });
                }
            });
        });
    }

    fn render_speed_card(&mut self, ui: &mut Ui, p: &Palette) {
        let editable = !self.engine.is_active() && self.pending_start_at.is_none();
        let is_hold = self.config.settings.click_type == "hold";
        let speed_editable = editable && !is_hold;
        card_frame(p, false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, p, "SPEED & REPEAT");
            ui.add_space(6.0);

            // Speed row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let row_lbl = if self.config.settings.speed_unit == "cps" {
                    "Target CPS"
                } else {
                    "Interval"
                };
                row_label(ui, p, row_lbl, speed_editable);
                self.edit_number(ui, p, Field::Speed, 74.0, speed_editable);

                let mut unit = SpeedUnit::from_cfg(&self.config.settings.speed_unit);
                let seg_w = ui.available_width();
                if segmented_control(
                    ui,
                    p,
                    "speed_unit_seg",
                    &mut unit,
                    &[
                        (SpeedUnit::Ms, "ms"),
                        (SpeedUnit::Sec, "sec"),
                        (SpeedUnit::Min, "min"),
                        (SpeedUnit::Cps, "CPS"),
                    ],
                    speed_editable,
                    seg_w,
                ) {
                    let old_ms = to_interval_ms(
                        sanitize_speed(&self.speed_buf, &self.config.settings.speed_unit)
                            .unwrap_or(self.config.settings.speed_value),
                        &self.config.settings.speed_unit,
                    );
                    let new_unit_str = unit.as_str();
                    self.config.settings.speed_unit = new_unit_str.to_string();
                    self.config.settings.speed_value = display_speed(old_ms, new_unit_str);
                    self.speed_buf = fmt_number(self.config.settings.speed_value);
                    self.mark_custom();
                }
            });

            // Live rate hint
            let hint: Cow<'static, str> = if is_hold {
                Cow::Borrowed("Continuous press · holds until stopped or timer ends")
            } else {
                let preview_val = sanitize_speed(&self.speed_buf, &self.config.settings.speed_unit)
                    .unwrap_or(self.config.settings.speed_value);
                Cow::Owned(effective_rate_hint(
                    preview_val,
                    &self.config.settings.speed_unit,
                    self.config.settings.click_type == "double",
                ))
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(row_label_w_pad());
                ui.label(
                    RichText::new(hint.as_ref())
                        .font(FontId::monospace(11.0))
                        .color(p.text_faint),
                );
            });
            ui.add_space(6.0);

            // Repeat row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                row_label(ui, p, "Repeat", editable);
                let mut mode = match self.config.settings.repeat_mode.as_str() {
                    "fixed" if !is_hold => RepeatMode::Fixed,
                    "timer" => RepeatMode::Timer,
                    _ => RepeatMode::Infinite,
                };
                let seg_w = ui.available_width();
                let changed = if is_hold {
                    segmented_control(
                        ui,
                        p,
                        "repeat_mode_seg",
                        &mut mode,
                        &[
                            (RepeatMode::Infinite, "Infinite"),
                            (RepeatMode::Timer, "Timer"),
                        ],
                        editable,
                        seg_w,
                    )
                } else {
                    segmented_control(
                        ui,
                        p,
                        "repeat_mode_seg",
                        &mut mode,
                        &[
                            (RepeatMode::Infinite, "Infinite"),
                            (RepeatMode::Fixed, "Fixed"),
                            (RepeatMode::Timer, "Timer"),
                        ],
                        editable,
                        seg_w,
                    )
                };
                if changed {
                    self.config.settings.repeat_mode = match mode {
                        RepeatMode::Infinite => "infinite",
                        RepeatMode::Fixed => "fixed",
                        RepeatMode::Timer => "timer",
                    }
                    .to_string();
                    self.engine.clear_idle_targets();
                    self.mark_custom();
                }
            });

            match self.config.settings.repeat_mode.as_str() {
                "fixed" => {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        row_label(ui, p, "Count", editable);
                        self.edit_number(ui, p, Field::Count, 84.0, editable);
                        let n = parse_int(&self.repeat_buf)
                            .filter(|&v| v >= 1)
                            .map(|v| (v as u64).clamp(1, 10_000_000))
                            .unwrap_or(self.config.settings.repeat_count);
                        let unit_lbl: Cow<'static, str> =
                            if self.config.settings.click_type == "double" {
                                let pair_word = if n == 1 { "pair" } else { "pairs" };
                                Cow::Owned(format!(
                                    "{pair_word}  ·  {} clicks",
                                    fmt_with_commas(n * 2)
                                ))
                            } else if n == 1 {
                                Cow::Borrowed("click")
                            } else {
                                Cow::Borrowed("clicks")
                            };
                        ui.label(
                            RichText::new(unit_lbl.as_ref())
                                .font(FontId::proportional(11.5))
                                .color(p.text_muted),
                        );
                    });
                }
                "timer" => {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        row_label(ui, p, "Duration", editable);
                        self.edit_number(ui, p, Field::Duration, 74.0, editable);

                        let mut d_unit =
                            DurationUnit::from_cfg(&self.config.settings.duration_unit);
                        let seg_w = ui.available_width();
                        if segmented_control(
                            ui,
                            p,
                            "duration_unit_seg",
                            &mut d_unit,
                            &[
                                (DurationUnit::Sec, "sec"),
                                (DurationUnit::Min, "min"),
                                (DurationUnit::Hr, "hr"),
                            ],
                            editable,
                            seg_w,
                        ) {
                            let u_str = d_unit.as_str();
                            let typed = parse_float(&self.duration_buf)
                                .filter(|&v| v > 0.0)
                                .unwrap_or(self.config.settings.duration_value);
                            self.config.settings.duration_unit = u_str.to_string();
                            let clamped = (typed.clamp(0.1, max_duration_for_unit(u_str)) * 100.0)
                                .round()
                                / 100.0;
                            self.config.settings.duration_value = clamped;
                            self.duration_buf = fmt_number(clamped);
                            self.mark_custom();
                        }
                    });
                }
                _ => {}
            }
        });
    }

    fn render_target_card(&mut self, ui: &mut Ui, p: &Palette, snap: &EngineSnapshot) {
        let editable = !self.engine.is_active() && self.pending_start_at.is_none();
        card_frame(p, false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, p, "ACTION & TARGET");
            ui.add_space(6.0);

            // Button + 1x/2x row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                row_label(ui, p, "Button", editable);
                let mut btn = MouseButton::from_str_lossy(&self.config.settings.button);
                let btn_w = (ui.available_width() - 122.0).max(112.0);
                if segmented_control(
                    ui,
                    p,
                    "button_seg",
                    &mut btn,
                    &[
                        (MouseButton::Left, "Left"),
                        (MouseButton::Right, "Right"),
                        (MouseButton::Middle, "Middle"),
                    ],
                    editable,
                    btn_w,
                ) {
                    self.config.settings.button = btn.as_str().to_string();
                    self.mark_custom();
                }

                let mut cadence = match self.config.settings.click_type.as_str() {
                    "double" => ClickCadence::Double,
                    "hold" => ClickCadence::Hold,
                    _ => ClickCadence::Single,
                };
                if segmented_control(
                    ui,
                    p,
                    "cadence_seg",
                    &mut cadence,
                    &[
                        (ClickCadence::Single, "1x"),
                        (ClickCadence::Double, "2x"),
                        (ClickCadence::Hold, "Hold"),
                    ],
                    editable,
                    116.0,
                ) {
                    self.config.settings.click_type = match cadence {
                        ClickCadence::Single => "single",
                        ClickCadence::Double => "double",
                        ClickCadence::Hold => "hold",
                    }
                    .to_string();
                    if cadence == ClickCadence::Hold
                        && self.config.settings.repeat_mode == "fixed"
                    {
                        self.config.settings.repeat_mode = "infinite".to_string();
                        self.engine.clear_idle_targets();
                    }
                    self.mark_custom();
                }
            });
            ui.add_space(6.0);

            // Position mode row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                row_label(ui, p, "Position", editable);
                let mut pos_mode = if self.config.settings.position_mode == "fixed" {
                    PositionMode::Fixed
                } else {
                    PositionMode::Cursor
                };
                let seg_w = ui.available_width();
                if segmented_control(
                    ui,
                    p,
                    "pos_mode_seg",
                    &mut pos_mode,
                    &[
                        (PositionMode::Cursor, "Follow Cursor"),
                        (PositionMode::Fixed, "Fixed XY"),
                    ],
                    editable,
                    seg_w,
                ) {
                    self.config.settings.position_mode = match pos_mode {
                        PositionMode::Cursor => "cursor",
                        PositionMode::Fixed => "fixed",
                    }
                    .to_string();
                    self.mark_custom();
                }
            });

            // Adaptive Coords / Multi-Point Sequence (shown only when Fixed XY is active)
            if self.config.settings.position_mode == "fixed" {
                ui.add_space(6.0);
                if self.config.settings.points.len() < 2 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        row_label(ui, p, "Coords", editable);
                        let coord_w = if ui.available_width() < 340.0 {
                            52.0
                        } else {
                            62.0
                        };
                        ui.label(
                            RichText::new("X")
                                .font(FontId::monospace(11.0))
                                .color(p.text_muted),
                        );
                        self.edit_number(ui, p, Field::X, coord_w, editable);

                        ui.label(
                            RichText::new("Y")
                                .font(FontId::monospace(11.0))
                                .color(p.text_muted),
                        );
                        self.edit_number(ui, p, Field::Y, coord_w, editable);

                        let pick_w = (ui.available_width() - 34.0).max(58.0);
                        let pick_resp = if editable {
                            accent_button(
                                ui,
                                p,
                                "Pick",
                                Vec2::new(pick_w, CONTROL_H),
                                false,
                                12.0,
                                7,
                            )
                        } else {
                            ghost_button(ui, p, "Pick", Vec2::new(pick_w, CONTROL_H), false)
                        };
                        if pick_resp
                            .on_hover_text(
                                "Click to pick · Shift+Click to build a multi-point sequence (Esc or right-click to cancel)",
                            )
                            .clicked()
                            && editable
                        {
                            self.cancel_hotkey_recording();
                            self.picker_target = PickerTarget::SingleFixed;
                            self.picker
                                .open_with_continue(Some("Pick Target".to_string()), true);
                        }

                        if ghost_button(ui, p, "+", Vec2::new(28.0, CONTROL_H), editable)
                            .on_hover_text(
                                "Add targets to build a sequence (Shift+Click to keep adding)",
                            )
                            .clicked()
                            && editable
                        {
                            self.commit_coords();
                            self.cancel_hotkey_recording();
                            self.picker_target = PickerTarget::AppendSequence;
                            self.picker
                                .open_with_continue(Some("Add Point #2".to_string()), true);
                        }
                    });
                } else {
                    let pts_len = self.config.settings.points.len();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        row_label(ui, p, "Sequence", editable);
                        ui.label(
                            RichText::new(if self.config.settings.sequence_random {
                                format!("{pts_len} pts (random)")
                            } else {
                                format!("{pts_len} targets (in order)")
                            })
                            .font(FontId::proportional(11.5))
                            .color(p.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if ghost_button(ui, p, "Clear", Vec2::new(50.0, CONTROL_H), editable)
                                .on_hover_text("Revert to a single Fixed XY coordinate")
                                .clicked()
                                && editable
                            {
                                if let Some(&(fx, fy)) = self.config.settings.points.first() {
                                    self.config.settings.fixed_x = fx;
                                    self.config.settings.fixed_y = fy;
                                }
                                self.config.settings.points.clear();
                                self.sync_buffers_from_config();
                                self.mark_custom();
                            }

                            let can_add = editable && pts_len < MAX_SEQUENCE_POINTS;
                            let add_resp = if can_add {
                                accent_button(
                                    ui,
                                    p,
                                    "+ Pick",
                                    Vec2::new(58.0, CONTROL_H),
                                    false,
                                    11.5,
                                    7,
                                )
                            } else {
                                ghost_button(ui, p, "+ Pick", Vec2::new(58.0, CONTROL_H), false)
                            };
                            if add_resp
                                .on_hover_text(
                                    "Pick another target point (Shift+Click to keep adding)",
                                )
                                .clicked()
                                && can_add
                            {
                                self.cancel_hotkey_recording();
                                self.picker_target = PickerTarget::AppendSequence;
                                self.picker.open_with_continue(
                                    Some(format!("Add Point #{}", pts_len + 1)),
                                    true,
                                );
                            }

                            let ord_lbl = if self.config.settings.sequence_random {
                                "Random"
                            } else {
                                "Order"
                            };
                            let ord_tip = if self.config.settings.sequence_random {
                                "Visit targets in random order (click for sequential)"
                            } else {
                                "Visit targets in order (click for random order)"
                            };
                            if ghost_button(ui, p, ord_lbl, Vec2::new(56.0, CONTROL_H), editable)
                                .on_hover_text(ord_tip)
                                .clicked()
                                && editable
                            {
                                self.config.settings.sequence_random =
                                    !self.config.settings.sequence_random;
                                self.mark_custom();
                            }
                        });
                    });

                    ui.add_space(6.0);
                    enum SeqChipOp {
                        Remove(usize),
                        Replace(usize),
                        MoveLeft(usize),
                        MoveRight(usize),
                        Duplicate(usize),
                        Reverse,
                    }
                    let mut chip_op: Option<SeqChipOp> = None;

                    Frame::new()
                        .fill(p.field)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let pts = &self.config.settings.points;
                            let mut render_chips = |ui: &mut Ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                                    for (idx, &(px, py)) in pts.iter().enumerate() {
                                        let is_cur = snap.active && snap.current_point_idx == idx;
                                        let chip_id = ui.make_persistent_id(("seq_chip", idx));
                                        let chip_hov = editable
                                            && ui
                                                .ctx()
                                                .data(|d| d.get_temp::<bool>(chip_id))
                                                .unwrap_or(false);
                                        let chip_fill = if is_cur {
                                            p.accent_soft
                                        } else if chip_hov {
                                            p.hover
                                        } else {
                                            p.surface
                                        };
                                        let chip_stroke = if is_cur || chip_hov {
                                            p.accent
                                        } else {
                                            p.border_strong
                                        };
                                        let frame_resp = Frame::new()
                                            .fill(chip_fill)
                                            .stroke(Stroke::new(1.0_f32, chip_stroke))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(7, 3))
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                let lbl_resp = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "#{}  {}, {}",
                                                            idx + 1,
                                                            px,
                                                            py
                                                        ))
                                                        .font(FontId::monospace(11.0))
                                                        .color(if is_cur {
                                                            p.accent
                                                        } else {
                                                            p.text
                                                        }),
                                                    )
                                                    .sense(if editable {
                                                        egui::Sense::click()
                                                    } else {
                                                        egui::Sense::hover()
                                                    }),
                                                );
                                                if editable && lbl_resp.hovered() {
                                                    ui.ctx().set_cursor_icon(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                }
                                                let clicked_lbl = if lbl_resp.hovered() {
                                                    lbl_resp
                                                        .clone()
                                                        .on_hover_text(
                                                            "Click to re-pick · Right-click to reorder or duplicate",
                                                        )
                                                        .clicked()
                                                } else {
                                                    lbl_resp.clicked()
                                                };
                                                if clicked_lbl && editable {
                                                    chip_op = Some(SeqChipOp::Replace(idx));
                                                }
                                                if editable {
                                                    lbl_resp.context_menu(|ui| {
                                                        if ui
                                                            .add_enabled(
                                                                idx > 0,
                                                                egui::Button::new("Move earlier"),
                                                            )
                                                            .clicked()
                                                        {
                                                            chip_op =
                                                                Some(SeqChipOp::MoveLeft(idx));
                                                            ui.close_menu();
                                                        }
                                                        if ui
                                                            .add_enabled(
                                                                idx + 1 < pts.len(),
                                                                egui::Button::new("Move later"),
                                                            )
                                                            .clicked()
                                                        {
                                                            chip_op =
                                                                Some(SeqChipOp::MoveRight(idx));
                                                            ui.close_menu();
                                                        }
                                                        if ui
                                                            .add_enabled(
                                                                pts.len() < MAX_SEQUENCE_POINTS,
                                                                egui::Button::new("Duplicate"),
                                                            )
                                                            .clicked()
                                                        {
                                                            chip_op =
                                                                Some(SeqChipOp::Duplicate(idx));
                                                            ui.close_menu();
                                                        }
                                                        if ui.button("Reverse order").clicked() {
                                                            chip_op = Some(SeqChipOp::Reverse);
                                                            ui.close_menu();
                                                        }
                                                        ui.separator();
                                                        if ui.button("Re-pick").clicked() {
                                                            chip_op = Some(SeqChipOp::Replace(idx));
                                                            ui.close_menu();
                                                        }
                                                        if ui.button("Remove").clicked() {
                                                            chip_op = Some(SeqChipOp::Remove(idx));
                                                            ui.close_menu();
                                                        }
                                                    });
                                                }

                                                if editable {
                                                    let rm_id =
                                                        ui.make_persistent_id(("seq_chip_rm", idx));
                                                    let rm_hov = ui
                                                        .ctx()
                                                        .data(|d| d.get_temp::<bool>(rm_id))
                                                        .unwrap_or(false);
                                                    let rm_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new("×")
                                                                .font(FontId::monospace(11.5))
                                                                .color(if rm_hov {
                                                                    p.danger
                                                                } else {
                                                                    p.text_faint
                                                                }),
                                                        )
                                                        .sense(egui::Sense::click()),
                                                    );
                                                    if rm_resp.hovered() {
                                                        ui.ctx().set_cursor_icon(
                                                            egui::CursorIcon::PointingHand,
                                                        );
                                                    }
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rm_id, rm_resp.hovered());
                                                    });
                                                    if rm_resp
                                                        .on_hover_text("Remove point")
                                                        .clicked()
                                                    {
                                                        chip_op = Some(SeqChipOp::Remove(idx));
                                                    }
                                                }
                                            });
                                        let is_hov = editable
                                            && ui.rect_contains_pointer(frame_resp.response.rect);
                                        ui.ctx().data_mut(|d| d.insert_temp(chip_id, is_hov));
                                    }
                                });
                            };

                            if pts.len() > 6 {
                                ScrollArea::vertical()
                                    .max_height(88.0)
                                    .show(ui, render_chips);
                            } else {
                                render_chips(ui);
                            }
                        });

                    if let Some(op) = chip_op {
                        match op {
                            SeqChipOp::Remove(idx) => {
                                if idx < self.config.settings.points.len() {
                                    self.config.settings.points.remove(idx);
                                    if self.config.settings.points.len() == 1 {
                                        let (fx, fy) = self.config.settings.points[0];
                                        self.config.settings.fixed_x = fx;
                                        self.config.settings.fixed_y = fy;
                                        self.config.settings.points.clear();
                                        self.sync_buffers_from_config();
                                    }
                                    self.mark_custom();
                                }
                            }
                            SeqChipOp::Replace(idx) => {
                                self.cancel_hotkey_recording();
                                self.picker_target = PickerTarget::ReplaceSequence(idx);
                                self.picker.open(Some(format!("Move Point #{}", idx + 1)));
                            }
                            SeqChipOp::MoveLeft(idx) => {
                                if idx > 0 && idx < self.config.settings.points.len() {
                                    self.config.settings.points.swap(idx - 1, idx);
                                    self.mark_custom();
                                }
                            }
                            SeqChipOp::MoveRight(idx) => {
                                if idx + 1 < self.config.settings.points.len() {
                                    self.config.settings.points.swap(idx, idx + 1);
                                    self.mark_custom();
                                }
                            }
                            SeqChipOp::Duplicate(idx) => {
                                if idx < self.config.settings.points.len()
                                    && self.config.settings.points.len() < MAX_SEQUENCE_POINTS
                                {
                                    let pt = self.config.settings.points[idx];
                                    self.config.settings.points.insert(idx + 1, pt);
                                    self.mark_custom();
                                }
                            }
                            SeqChipOp::Reverse => {
                                self.config.settings.points.reverse();
                                self.mark_custom();
                            }
                        }
                    }
                }
            }
        });
    }

    fn render_humanizer_card(&mut self, ui: &mut Ui, p: &Palette) -> bool {
        let editable = !self.engine.is_active() && self.pending_start_at.is_none();
        let mut hold_capped = false;
        card_frame(p, false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_title(ui, p, "HUMANIZER");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let mut checked = self.config.settings.humanize;
                    if toggle_switch(ui, p, &mut checked, editable) {
                        self.config.settings.humanize = checked;
                        self.mark_custom();
                    }
                    ui.label(
                        RichText::new(if self.config.settings.humanize {
                            "Active"
                        } else {
                            "Off"
                        })
                        .font(FontId::proportional(11.5))
                        .color(if self.config.settings.humanize {
                            p.accent
                        } else {
                            p.text_faint
                        }),
                    )
                    .on_hover_text(
                        "Gaussian timing jitter, configurable Hold Duty (0 disables hold), and zero-drift spread",
                    );
                });
            });

            if self.config.settings.humanize {
                let card_w = ui.available_width();
                let spread_gap = if card_w < 395.0 { 4.0 } else { 10.0 };
                let hold_w = if card_w < 395.0 { 46.0 } else { 56.0 };
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    row_label(ui, p, "Jitter", editable);
                    ui.label(
                        RichText::new("±")
                            .font(FontId::monospace(11.0))
                            .color(p.text_muted),
                    );
                    self.edit_number(ui, p, Field::Jitter, 54.0, editable);
                    ui.label(
                        RichText::new("% σ")
                            .font(FontId::proportional(11.5))
                            .color(p.text_muted),
                    );
                    ui.add_space(spread_gap);
                    ui.label(
                        RichText::new("Spread ±")
                            .font(FontId::proportional(11.5))
                            .color(p.text_muted),
                    );
                    self.edit_number(ui, p, Field::Spread, 48.0, editable);
                    ui.label(
                        RichText::new("px")
                            .font(FontId::proportional(11.5))
                            .color(p.text_muted),
                    );
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    row_label(ui, p, "Hold Duty", editable);
                    self.edit_number(ui, p, Field::HoldMin, hold_w, editable);
                    ui.label(
                        RichText::new("to")
                            .font(FontId::proportional(11.5))
                            .color(p.text_muted),
                    );
                    self.edit_number(ui, p, Field::HoldMax, hold_w, editable);
                    ui.label(
                        RichText::new("ms (0 = off)")
                            .font(FontId::proportional(11.0))
                            .color(p.text_faint),
                    );
                });

                if let Some((cap_ms, interval_ms)) = self.hold_duty_cap_ms() {
                    hold_capped = true;
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(row_label_w_pad());
                        ui.label(
                            RichText::new(format!(
                                "Hold capped to {cap_ms:.1} ms by {interval_ms:.1} ms interval"
                            ))
                            .font(FontId::proportional(11.0))
                            .color(p.warning),
                        );
                    });
                }
            }
        });
        hold_capped
    }

    fn render_footer(&mut self, ui: &mut Ui, p: &Palette) {
        let active = self.engine.is_active();
        let editable = !active && self.pending_start_at.is_none();
        ui.horizontal(|ui| {
            let trig_w = (ui.available_width() * 0.34).clamp(104.0, 132.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.allocate_ui_with_layout(
                Vec2::new(52.0, CONTROL_H),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new("Trigger")
                            .font(FontId::proportional(12.0))
                            .color(if editable { p.text_muted } else { p.text_faint }),
                    );
                },
            );
            let mut trig = if self.config.trigger_mode == "hold" {
                TriggerMode::Hold
            } else {
                TriggerMode::Toggle
            };
            if segmented_control(
                ui,
                p,
                "trigger_mode_seg",
                &mut trig,
                &[(TriggerMode::Toggle, "Toggle"), (TriggerMode::Hold, "Hold")],
                editable,
                trig_w,
            ) {
                self.trigger_is_hold
                    .store(trig == TriggerMode::Hold, Ordering::Release);
                self.config.trigger_mode = match trig {
                    TriggerMode::Toggle => "toggle",
                    TriggerMode::Hold => "hold",
                }
                .to_string();
                self.save_config();
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new("Hotkey")
                    .font(FontId::proportional(12.0))
                    .color(if editable { p.text_muted } else { p.text_faint }),
            );

            let hk_label = if self.recording_hotkey {
                "Press key / M4-5..."
            } else {
                &self.cached_hotkey_label
            };
            let btn_w = ui.available_width().max(80.0);
            let hk_resp = keycap_button(ui, p, hk_label, self.recording_hotkey, editable, btn_w);
            if hk_resp
                .on_hover_text("Click to bind a keyboard key or Mouse4 / Mouse5")
                .clicked()
                && editable
            {
                self.recording_hotkey = !self.recording_hotkey;
                self.hotkeys.set_recording(self.recording_hotkey);
            }
        });

        ui.add_space(8.0);
        if let Some(deadline) = self.pending_start_at {
            let rem = deadline
                .saturating_duration_since(Instant::now())
                .as_secs_f32()
                .max(0.1);
            let cancel_text = format!("STARTING IN {rem:.1}s — CLICK TO CANCEL");
            if warning_button(
                ui,
                p,
                &cancel_text,
                Vec2::new(ui.available_width(), 42.0),
                13.5,
                10,
            )
            .clicked()
            {
                self.start_from_ui();
            }
        } else {
            let cta_text = if active {
                "STOP   ·   Esc"
            } else if self.recording_hotkey {
                "CANCEL RECORDING   ·   Esc"
            } else if self.config.settings.position_mode == "cursor" {
                "START   ·   2s countdown"
            } else {
                "START   ·   Fixed XY"
            };
            let cta_resp = accent_button(
                ui,
                p,
                cta_text,
                Vec2::new(ui.available_width(), 42.0),
                active,
                14.0,
                10,
            );
            let clicked = cta_resp.clicked();
            if cta_resp.hovered() {
                let tip = if active {
                    "Press Esc to stop immediately"
                } else if self.recording_hotkey {
                    "Cancel and keep your current hotkey"
                } else if self.config.settings.position_mode == "cursor" {
                    "Move to the target during the countdown. The hotkey starts immediately."
                } else {
                    "Start immediately at the selected coordinates"
                };
                cta_resp.on_hover_text(tip);
            }
            if clicked && self.recording_hotkey {
                self.cancel_hotkey_recording();
            } else if clicked {
                self.start_from_ui();
            }
        }

        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new("Esc stops clicking   ·   Use the hotkey for an instant start")
                        .font(FontId::proportional(10.5))
                        .color(p.text_faint),
                )
                .wrap(),
            );
        });
    }

    fn render_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(modal_kind) = self.modal.take() else {
            return;
        };

        let mut next_modal: Option<ModalDialog> = None;
        let mut pending_setup_run: Option<(bool, bool)> = None;
        let mut pending_update_start = false;
        let mut pending_skip_ver: Option<String> = None;
        let mut pending_profile_import: Option<String> = None;

        let mut backdrop_clicked = false;
        egui::Area::new(egui::Id::new("modal_backdrop"))
            .fixed_pos(egui::Pos2::ZERO)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_black_alpha(if p.is_dark { 165 } else { 90 }),
                );
                if ui.allocate_rect(rect, egui::Sense::click()).clicked() {
                    backdrop_clicked = true;
                }
            });

        let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        let dialog_title = match &modal_kind {
            ModalDialog::UpdatePrompt { .. } => "Klick Update",
            ModalDialog::SetupPrompt { .. } => "Klick Setup",
            ModalDialog::ProfileIO { .. } => "Klick Profile",
        };

        let modal_w = (ctx.screen_rect().width() - 36.0).clamp(300.0, WINDOW_WIDTH - 48.0);
        egui::Window::new(dialog_title)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(modal_w, 0.0))
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(18))
                    .shadow(ctx.style().visuals.window_shadow),
            )
            .show(ctx, |ui| match modal_kind {
                ModalDialog::UpdatePrompt {
                    release,
                    formatted_notes,
                } => {
                    let ver = release.version_text();
                    let (can_self, _) = updater::can_self_update();
                    let primary_lbl = if can_self {
                        "Update Now"
                    } else {
                        "Download Update"
                    };
                    let question = if can_self {
                        "Would you like to download and install this update now?"
                    } else {
                        "Would you like to open the download page for this update?"
                    };

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if let Some(tex) = &self.logo_texture {
                            ui.image((tex.id(), Vec2::splat(38.0)));
                        }
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("Update Available: v{ver}"))
                                    .font(FontId::proportional(15.5))
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(if self.preview_mode {
                                    format!("Release preview.\n{question}")
                                } else {
                                    format!("You are currently using v{VERSION}.\n{question}")
                                })
                                    .font(FontId::proportional(12.0))
                                    .color(p.text_muted),
                            );
                        });
                    });

                    ui.add_space(12.0);
                    section_title(ui, p, "WHAT'S NEW");
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(p.field)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ScrollArea::vertical().max_height(145.0).show(ui, |ui| {
                                ui.label(
                                    RichText::new(&formatted_notes)
                                        .font(FontId::proportional(11.5))
                                        .color(p.text_muted),
                                );
                            });
                        });

                    ui.add_space(10.0);
                    if ui
                        .checkbox(
                            &mut self.config.auto_update_check,
                            RichText::new("Check for updates on startup")
                                .font(FontId::proportional(11.5))
                                .color(p.text_muted),
                        )
                        .changed()
                    {
                        self.save_config();
                    }

                    ui.add_space(10.0);
                    let mut keep = true;
                    ui.horizontal(|ui| {
                        let skip_id = ui.make_persistent_id("skip_ver_hov");
                        let skip_hov = ui
                            .ctx()
                            .data(|d| d.get_temp::<bool>(skip_id))
                            .unwrap_or(false);
                        let skip_resp = ui.add(
                            egui::Label::new(
                                RichText::new("Skip Version")
                                    .font(FontId::proportional(11.5))
                                    .color(if skip_hov { p.text_muted } else { p.text_faint }),
                            )
                            .sense(Sense::click()),
                        );
                        if skip_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(skip_id, skip_resp.hovered()));
                        if skip_resp.clicked() {
                            pending_skip_ver = Some(ver.clone());
                            keep = false;
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if accent_button(
                                ui,
                                p,
                                primary_lbl,
                                Vec2::new(124.0, 32.0),
                                false,
                                12.0,
                                7,
                            )
                            .clicked()
                            {
                                pending_update_start = true;
                                keep = false;
                            }
                            if ghost_button(ui, p, "Not Now", Vec2::new(82.0, 32.0), true).clicked()
                            {
                                keep = false;
                            }
                        });
                    });
                    if keep {
                        next_modal = Some(ModalDialog::UpdatePrompt {
                            release,
                            formatted_notes,
                        });
                    }
                }
                ModalDialog::SetupPrompt {
                    mut create_desktop_shortcut,
                    portable_ok,
                } => {
                    let (subhead, action_lbl, detail) = if portable_ok {
                        (
                            format!("Install this copy of {APP_NAME} for your Windows account."),
                            "Install to Programs",
                            format!("Adds {APP_NAME} to the Start menu and Installed Apps. Uninstalling keeps your settings."),
                        )
                    } else {
                        (
                            format!("Download {SETUP_EXE} from GitHub and open the setup wizard."),
                            "Download Setup",
                            "Setup installs for your account and keeps your settings.".to_string(),
                        )
                    };

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if let Some(tex) = &self.logo_texture {
                            ui.image((tex.id(), Vec2::splat(38.0)));
                        }
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("Install {APP_NAME} for Windows"))
                                    .font(FontId::proportional(15.5))
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(subhead)
                                    .font(FontId::proportional(12.0))
                                    .color(p.text_muted),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(detail)
                            .font(FontId::proportional(11.5))
                            .color(p.text_faint),
                    );

                    if portable_ok {
                        ui.add_space(8.0);
                        ui.checkbox(&mut create_desktop_shortcut, "Create a desktop shortcut");
                    }

                    ui.add_space(14.0);
                    let mut keep = true;
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 32.0),
                        egui::Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if accent_button(
                                ui,
                                p,
                                action_lbl,
                                Vec2::new(136.0, 32.0),
                                false,
                                12.0,
                                7,
                            )
                            .clicked()
                            {
                                pending_setup_run =
                                    Some((create_desktop_shortcut, portable_ok));
                                keep = false;
                            }
                            if ghost_button(ui, p, "Cancel", Vec2::new(82.0, 32.0), true).clicked()
                            {
                                keep = false;
                            }
                        },
                    );
                    if keep {
                        next_modal = Some(ModalDialog::SetupPrompt {
                            create_desktop_shortcut,
                            portable_ok,
                        });
                    }
                }
                ModalDialog::ProfileIO {
                    mut json_buf,
                    mut copied_until,
                    mut error,
                } => {
                    ui.label(
                        RichText::new("Profile Import / Export")
                            .font(FontId::proportional(15.5))
                            .strong()
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Active ({}): {}",
                            self.config.profile,
                            self.config.settings.summary()
                        ))
                        .font(FontId::proportional(11.5))
                        .color(p.text_muted),
                    );

                    ui.add_space(10.0);
                    Frame::new()
                        .fill(p.field)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ScrollArea::vertical().max_height(155.0).show(ui, |ui| {
                                let ed = ui.add(
                                    egui::TextEdit::multiline(&mut json_buf)
                                        .font(FontId::monospace(11.0))
                                        .text_color(p.text)
                                        .frame(false)
                                        .desired_width(ui.available_width())
                                        .desired_rows(9),
                                );
                                if ed.has_focus() {
                                    self.any_field_focused = true;
                                }
                                if ed.changed() {
                                    error = None;
                                }
                            });
                        });

                    if let Some(err) = &error {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(err)
                                .font(FontId::proportional(11.5))
                                .color(p.danger),
                        );
                    }

                    ui.add_space(12.0);
                    let mut keep = true;
                    ui.horizontal(|ui| {
                        let copied_active = copied_until.is_some_and(|t| Instant::now() < t);
                        let copy_lbl = if copied_active { "Copied!" } else { "Copy JSON" };
                        if ghost_button(ui, p, copy_lbl, Vec2::new(94.0, 32.0), true).clicked() {
                            ctx.copy_text(json_buf.clone());
                            copied_until = Some(Instant::now() + Duration::from_secs(2));
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if accent_button(
                                ui,
                                p,
                                "Import Profile",
                                Vec2::new(118.0, 32.0),
                                false,
                                12.0,
                                7,
                            )
                            .clicked()
                            {
                                pending_profile_import = Some(json_buf.clone());
                            }
                            if ghost_button(ui, p, "Cancel", Vec2::new(76.0, 32.0), true).clicked()
                            {
                                keep = false;
                            }
                        });
                    });

                    if keep {
                        next_modal = Some(ModalDialog::ProfileIO {
                            json_buf,
                            copied_until,
                            error,
                        });
                    }
                }
            });

        if (backdrop_clicked || esc_pressed) && !self.preview_mode {
            next_modal = None;
        }
        self.modal = next_modal;
        if let Some(raw) = pending_profile_import {
            match self.config.import_profile_json(&raw) {
                Ok(()) => {
                    self.engine.clear_idle_targets();
                    self.sync_buffers_from_config();
                    self.save_config();
                    self.modal = None;
                    self.banner = Some(BannerState {
                        title: "Profile imported".to_string(),
                        detail: self.config.settings.summary(),
                        tone: BannerTone::Accent,
                        progress: None,
                        actions: vec![("Dismiss", BannerAction::Dismiss, false)],
                        auto_hide_at: Some(Instant::now() + Duration::from_secs(3)),
                    });
                }
                Err(err) => {
                    if let Some(ModalDialog::ProfileIO {
                        json_buf,
                        copied_until,
                        ..
                    }) = self.modal.take()
                    {
                        self.modal = Some(ModalDialog::ProfileIO {
                            json_buf,
                            copied_until,
                            error: Some(err),
                        });
                    }
                }
            }
        }
        if let Some(ver) = pending_skip_ver {
            self.config.skipped_version = ver;
            self.save_config();
        }
        if pending_update_start {
            self.start_update_install(ctx);
        }
        if let Some((desk, portable)) = pending_setup_run {
            self.run_windows_setup(ctx, desk, portable);
        }
    }
}

impl eframe::App for KlickApp {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.screenshot_out.is_some() {
            // Keep transient hover states, tooltips and physical input out of previews.
            input
                .events
                .retain(|event| matches!(event, egui::Event::Screenshot { .. }));
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events(ctx);

        // Coordinate picker fullscreen viewport
        match self.picker.show(ctx, &self.backend) {
            PickerOutcome::Picked(x, y) => {
                let xc = x.clamp(-32768, 32767);
                let yc = y.clamp(-32768, 32767);
                self.config.settings.position_mode = "fixed".to_string();
                match self.picker_target {
                    PickerTarget::SingleFixed => {
                        self.config.settings.fixed_x = xc;
                        self.config.settings.fixed_y = yc;
                        self.x_buf = xc.to_string();
                        self.y_buf = yc.to_string();
                    }
                    PickerTarget::AppendSequence => {
                        if self.config.settings.points.is_empty() {
                            self.config
                                .settings
                                .points
                                .push((self.config.settings.fixed_x, self.config.settings.fixed_y));
                        }
                        if self.config.settings.points.len() < MAX_SEQUENCE_POINTS {
                            self.config.settings.points.push((xc, yc));
                        }
                    }
                    PickerTarget::ReplaceSequence(idx) => {
                        if let Some(slot) = self.config.settings.points.get_mut(idx) {
                            *slot = (xc, yc);
                        }
                    }
                }
                self.picker_target = PickerTarget::SingleFixed;
                self.mark_custom();
            }
            PickerOutcome::PickedContinue(x, y) => {
                let xc = x.clamp(-32768, 32767);
                let yc = y.clamp(-32768, 32767);
                self.config.settings.position_mode = "fixed".to_string();
                if matches!(self.picker_target, PickerTarget::SingleFixed) {
                    self.config.settings.fixed_x = xc;
                    self.config.settings.fixed_y = yc;
                    self.x_buf = xc.to_string();
                    self.y_buf = yc.to_string();
                    self.config.settings.points = vec![(xc, yc)];
                    self.picker_target = PickerTarget::AppendSequence;
                } else {
                    if self.config.settings.points.is_empty() {
                        self.config
                            .settings
                            .points
                            .push((self.config.settings.fixed_x, self.config.settings.fixed_y));
                    }
                    if self.config.settings.points.len() < MAX_SEQUENCE_POINTS {
                        self.config.settings.points.push((xc, yc));
                    }
                }
                self.mark_custom();
                if self.config.settings.points.len() >= MAX_SEQUENCE_POINTS {
                    self.picker.cancel();
                    self.picker_target = PickerTarget::SingleFixed;
                } else {
                    self.picker.set_prompt_label(Some(format!(
                        "Add Point #{}",
                        self.config.settings.points.len() + 1
                    )));
                }
            }
            PickerOutcome::Cancelled => {
                if self.config.settings.points.len() == 1 {
                    self.config.settings.points.clear();
                }
                self.picker_target = PickerTarget::SingleFixed;
            }
            PickerOutcome::Pending => {}
        }

        // Sync palette with Light/Dark/System theme
        let p = Palette::for_mode(&self.config.theme, ctx);
        if self.config.theme != self.last_theme_mode || self.last_os_dark != Some(p.is_dark) {
            self.last_theme_mode.clone_from(&self.config.theme);
            self.last_os_dark = Some(p.is_dark);
            apply_visuals(ctx, p);
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(if p.is_dark {
                SystemTheme::Dark
            } else {
                SystemTheme::Light
            }));
        }

        let snap = self.engine.snapshot();
        if snap.active && self.last_cps_sample.elapsed() >= Duration::from_millis(120) {
            if self.cps_history.len() >= 36 {
                self.cps_history.pop_front();
            }
            self.cps_history.push_back(snap.cps as f32);
            self.last_cps_sample = Instant::now();
        }
        self.sync_window_title(ctx, &snap);

        let (maximized, fullscreen, cur_size) = ctx.input(|i| {
            let vp = i.viewport();
            (
                vp.maximized == Some(true),
                vp.fullscreen == Some(true),
                vp.inner_rect.map(|r| r.size()),
            )
        });
        let modifier_drag_active = self.handle_modifier_drag_and_resize(ctx, maximized);

        self.any_field_focused = false;
        let mut measured_h = 0.0_f32;
        let mut humanizer_hold_capped = false;

        if self.mini_hud {
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(p.bg)
                        .inner_margin(Margin::symmetric(10, 10)),
                )
                .show(ctx, |ui| {
                    let inner = ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        self.render_mini_hud(ui, p, ctx, &snap);
                    });
                    measured_h = (inner.response.rect.height() + 20.0).ceil();
                });
        } else {
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(p.bg)
                        .inner_margin(Margin::symmetric(14, 11)),
                )
                .show(ctx, |ui| {
                    let scroll_res =
                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let inner = ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    self.render_header(ui, p, ctx);
                                    ui.add_space(9.0);
                                    self.render_banner(ui, p, ctx);
                                    self.render_telemetry_card(ui, p, &snap);
                                    ui.add_space(9.0);
                                    self.render_speed_card(ui, p);
                                    ui.add_space(9.0);
                                    self.render_target_card(ui, p, &snap);
                                    ui.add_space(9.0);
                                    humanizer_hold_capped = self.render_humanizer_card(ui, p);
                                    ui.add_space(10.0);
                                    self.render_footer(ui, p);
                                });
                                inner.response.rect.height()
                            });
                    measured_h = (scroll_res.inner + 24.0).ceil();
                });

            // Modal dialog overlay if any
            self.render_modal(ctx, p);
        }

        // Sync hotkey suspension only when state transitions
        let suspend = (self.any_field_focused && self.hotkey_conflicts_numeric)
            || self.recording_hotkey
            || self.picker.is_active()
            || self.modal.is_some();
        if suspend != self.last_hotkeys_suspended {
            self.last_hotkeys_suspended = suspend;
            self.hotkeys.set_suspended(suspend);
        }

        // Adapt window height only when sections collapse/expand, preserving manual/AltSnap resizes.
        if self.auto_resize_frames == 0 && !maximized && !fullscreen && !modifier_drag_active {
            if let (Some(cur), Some(last)) = (cur_size, self.last_auto_size) {
                if (cur.x - last.x).abs() > 6.0 || (cur.y - last.y).abs() > 6.0 {
                    self.user_resized = true;
                }
            }
        }

        let layout_sig = LayoutSig {
            mini_hud: self.mini_hud,
            banner: self.banner.is_some(),
            repeat_extra: self.config.settings.repeat_mode != "infinite",
            fixed_xy: self.config.settings.position_mode == "fixed",
            point_count: self.config.settings.points.len(),
            humanize: self.config.settings.humanize,
            modal: self.modal.is_some(),
            progress_bar: snap.target > 0 || snap.target_duration_secs > 0.0,
            hold_capped: humanizer_hold_capped,
        };
        if self.last_layout_sig != Some(layout_sig) {
            self.last_layout_sig = Some(layout_sig);
            if !self.user_resized && !maximized && !fullscreen {
                self.auto_resize_frames = 3;
            }
        }
        if self.auto_resize_frames > 0 {
            if maximized || fullscreen || self.user_resized || modifier_drag_active {
                self.auto_resize_frames = 0;
            } else {
                self.auto_resize_frames -= 1;
                if self.mini_hud {
                    let target_h = measured_h.clamp(48.0, 96.0);
                    let cur_w = 348.0;
                    if (target_h - self.last_target_h).abs() >= 1.5
                        || cur_size.is_some_and(|s| (s.x - cur_w).abs() >= 1.5)
                    {
                        self.last_target_h = target_h;
                        self.last_auto_size = Some(Vec2::new(cur_w, target_h));
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                            cur_w, target_h,
                        )));
                    }
                } else {
                    let min_h = if self.modal.is_some() { 380.0 } else { 490.0 };
                    let target_h = measured_h.clamp(min_h, 880.0);
                    if (target_h - self.last_target_h).abs() >= 1.5 {
                        let cur_w = self
                            .last_auto_size
                            .map(|s| s.x)
                            .or_else(|| cur_size.map(|s| s.x))
                            .unwrap_or(WINDOW_WIDTH)
                            .max(MIN_FULL_W);
                        self.last_target_h = target_h;
                        self.last_auto_size = Some(Vec2::new(cur_w, target_h));
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                            cur_w, target_h,
                        )));
                    }
                }
                if self.auto_resize_frames == 0 && self.last_auto_size.is_none() {
                    self.last_auto_size = cur_size;
                }
            }
        }

        // Transfers wake us via their event senders. Other timeouts only need a frame at expiry.
        if let Some(ModalDialog::ProfileIO {
            copied_until: Some(t),
            ..
        }) = &self.modal
        {
            if *t > Instant::now() {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
        }
        let now = Instant::now();
        for deadline in [
            self.startup_check_at,
            self.banner.as_ref().and_then(|b| b.auto_hide_at),
        ]
        .into_iter()
        .flatten()
        {
            ctx.request_repaint_after(deadline.saturating_duration_since(now));
        }
        for deadline in [
            self.speed_err,
            self.repeat_err,
            self.duration_err,
            self.coords_err,
            self.human_err,
        ]
        .into_iter()
        .flatten()
        {
            if deadline > now {
                ctx.request_repaint_after(deadline - now);
            }
        }

        // Event-driven 0% idle CPU when settled; throttled repaints when active or minimized.
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        if self.auto_resize_frames > 0 {
            ctx.request_repaint();
        } else if self.screenshot_out.is_some() || self.picker.is_active() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.engine.is_active()
            || self.pending_start_at.is_some()
            || self.recording_hotkey
        {
            if minimized {
                ctx.request_repaint_after(Duration::from_millis(250));
            } else if self.pending_start_at.is_some() || self.recording_hotkey {
                ctx.request_repaint_after(Duration::from_millis(33));
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        } else if self.config.theme == "System" && !minimized {
            ctx.request_repaint_after(Duration::from_millis(2000));
        }

        if let Some(out_path) = self.screenshot_out.clone() {
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Screenshot { image, .. } => Some(Arc::clone(image)),
                    _ => None,
                })
            });
            if let Some(img) = captured {
                let raw: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .collect();
                let _ = image::save_buffer(
                    &out_path,
                    &raw,
                    img.size[0] as u32,
                    img.size[1] as u32,
                    image::ColorType::Rgba8,
                );
                self.screenshot_out = None;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                self.screenshot_frames += 1;
                if self.screenshot_frames >= 6 && !self.screenshot_requested {
                    self.screenshot_requested = true;
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_clicking(true);
        self.hotkeys.stop();
        self.save_config();
    }
}

impl KlickApp {
    fn handle_modifier_drag_and_resize(&mut self, ctx: &egui::Context, maximized: bool) -> bool {
        #[cfg(target_os = "windows")]
        {
            if self.recording_hotkey || self.picker.is_active() {
                self.modifier_resize = None;
                return false;
            }

            if let Some(mut rs) = self.modifier_resize {
                if !win_drag::rbutton_down() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.modifier_resize = None;
                    return false;
                }
                if let Some(cur) = self.backend.position() {
                    let dx = cur.0 - rs.start_cursor.0;
                    let dy = cur.1 - rs.start_cursor.1;
                    let (orig_l, orig_t, orig_r, orig_b) = rs.start_rect;
                    let (min_w, min_h) = rs.min_outer;
                    const SNAP_PX: i32 = 12;
                    let snap = !win_drag::shift_down();

                    let (new_l, new_r) = if rs.edge_x < 0 {
                        let mut l = orig_l + dx;
                        if snap {
                            if let Some((wl, _, _, _)) = rs.work_area {
                                if (l - wl).abs() <= SNAP_PX {
                                    l = wl;
                                }
                            }
                        }
                        (l.min(orig_r - min_w), orig_r)
                    } else if rs.edge_x > 0 {
                        let mut r = orig_r + dx;
                        if snap {
                            if let Some((_, _, wr, _)) = rs.work_area {
                                if (r - wr).abs() <= SNAP_PX {
                                    r = wr;
                                }
                            }
                        }
                        (orig_l, r.max(orig_l + min_w))
                    } else {
                        (orig_l, orig_r)
                    };

                    let (new_t, new_b) = if rs.edge_y < 0 {
                        let mut t = orig_t + dy;
                        if snap {
                            if let Some((_, wt, _, _)) = rs.work_area {
                                if (t - wt).abs() <= SNAP_PX {
                                    t = wt;
                                }
                            }
                        }
                        (t.min(orig_b - min_h), orig_b)
                    } else if rs.edge_y > 0 {
                        let mut b = orig_b + dy;
                        if snap {
                            if let Some((_, _, _, wb)) = rs.work_area {
                                if (b - wb).abs() <= SNAP_PX {
                                    b = wb;
                                }
                            }
                        }
                        (orig_t, b.max(orig_t + min_h))
                    } else {
                        (orig_t, orig_b)
                    };

                    let next_rect = (new_l, new_t, new_r, new_b);
                    if next_rect != rs.last_rect {
                        win_drag::set_window_pos(
                            rs.hwnd,
                            new_l,
                            new_t,
                            new_r - new_l,
                            new_b - new_t,
                        );
                        rs.last_rect = next_rect;
                        self.modifier_resize = Some(rs);
                    }
                    self.user_resized = true;
                    self.auto_resize_frames = 0;
                    let icon = match (rs.edge_x, rs.edge_y) {
                        (-1, -1) => CursorIcon::ResizeNorthWest,
                        (1, -1) => CursorIcon::ResizeNorthEast,
                        (-1, 1) => CursorIcon::ResizeSouthWest,
                        (1, 1) => CursorIcon::ResizeSouthEast,
                        (-1, 0) => CursorIcon::ResizeWest,
                        (1, 0) => CursorIcon::ResizeEast,
                        (0, -1) => CursorIcon::ResizeNorth,
                        _ => CursorIcon::ResizeSouth,
                    };
                    ctx.set_cursor_icon(icon);
                    ctx.request_repaint_after(Duration::from_millis(8));
                }
                return true;
            }

            let (win_down, alt_only) = win_drag::modifier_drag_active();
            if !(win_down || alt_only) {
                return false;
            }

            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("mod_drag_shield"))
                .fixed_pos(egui::Pos2::ZERO)
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    let resp = ui.allocate_rect(screen, Sense::click_and_drag());
                    let pointer_inside =
                        ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| screen.contains(p)));
                    if resp.hovered() || pointer_inside {
                        ctx.set_cursor_icon(CursorIcon::Grab);
                        let (lmb_pressed, rmb_pressed) = ctx.input(|i| {
                            (i.pointer.primary_pressed(), i.pointer.secondary_pressed())
                        });
                        if lmb_pressed {
                            win_drag::suppress_modifier_menu();
                            if self
                                .last_mod_lmb_at
                                .is_some_and(|t| t.elapsed() < Duration::from_millis(350))
                            {
                                self.last_mod_lmb_at = None;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                            } else {
                                self.last_mod_lmb_at = Some(Instant::now());
                                self.auto_resize_frames = 0;
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        } else if rmb_pressed {
                            win_drag::suppress_modifier_menu();
                            if maximized {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                            } else if let Some(cur) = self.backend.position() {
                                let hwnd = win_drag::root_hwnd_at(cur);
                                if let Some(rect) = win_drag::get_window_rect(hwnd) {
                                    let (l, t, r, b) = rect;
                                    let w = (r - l).max(1) as f32;
                                    let h = (b - t).max(1) as f32;
                                    let rx = (cur.0 - l) as f32 / w;
                                    let ry = (cur.1 - t) as f32 / h;
                                    let mut edge_x: i8 = if rx < 0.33 {
                                        -1
                                    } else if rx > 0.67 {
                                        1
                                    } else {
                                        0
                                    };
                                    let mut edge_y: i8 = if ry < 0.33 {
                                        -1
                                    } else if ry > 0.67 {
                                        1
                                    } else {
                                        0
                                    };
                                    if edge_x == 0 && edge_y == 0 {
                                        edge_x = 1;
                                        edge_y = 1;
                                    }
                                    let ppp = ctx.pixels_per_point().max(1.0);
                                    let (min_w_log, min_h_log) = if self.mini_hud {
                                        (MIN_HUD_W, MIN_HUD_H)
                                    } else {
                                        (MIN_FULL_W, MIN_FULL_H)
                                    };
                                    let (nc_w, nc_h) = win_drag::client_size(hwnd)
                                        .map(|(cw, ch)| ((r - l - cw).max(0), (b - t - ch).max(0)))
                                        .unwrap_or((0, 0));
                                    let min_outer = (
                                        (min_w_log * ppp).round() as i32 + nc_w,
                                        (min_h_log * ppp).round() as i32 + nc_h,
                                    );
                                    self.modifier_resize = Some(ModifierResizeState {
                                        hwnd,
                                        start_cursor: cur,
                                        start_rect: rect,
                                        edge_x,
                                        edge_y,
                                        min_outer,
                                        work_area: win_drag::monitor_work_area(hwnd),
                                        last_rect: rect,
                                    });
                                    self.user_resized = true;
                                    self.auto_resize_frames = 0;
                                    ctx.request_repaint_after(Duration::from_millis(8));
                                }
                            }
                        }
                    }
                });
            true
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (ctx, maximized);
            false
        }
    }
}

#[cfg(target_os = "windows")]
mod win_drag {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetActiveWindow, GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
        KEYEVENTF_KEYUP, VK_CONTROL, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RWIN, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetClientRect, GetWindowRect, GetWindowThreadProcessId, SetWindowPos,
        WindowFromPoint, GA_ROOT, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    };

    use crate::core::input_backend::INJECTED_MARKER;

    pub fn modifier_drag_active() -> (bool, bool) {
        unsafe {
            let win_down =
                GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0;
            let alt_down = GetAsyncKeyState(VK_MENU as i32) < 0;
            let ctrl_down = GetAsyncKeyState(VK_CONTROL as i32) < 0;
            // Exclude Ctrl+Alt (AltGr on international keyboards) from triggering drag mode.
            (win_down, alt_down && !ctrl_down)
        }
    }

    pub fn rbutton_down() -> bool {
        unsafe { GetAsyncKeyState(VK_RBUTTON as i32) < 0 }
    }

    pub fn shift_down() -> bool {
        unsafe { GetAsyncKeyState(VK_SHIFT as i32) < 0 }
    }

    pub fn suppress_modifier_menu() {
        let mk = |flags: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0xFF,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: INJECTED_MARKER,
                },
            },
        };
        let inputs = [mk(0), mk(KEYEVENTF_KEYUP)];
        unsafe {
            SendInput(2, inputs.as_ptr(), size_of::<INPUT>() as i32);
        }
    }

    fn is_own_window(hwnd: HWND) -> bool {
        if hwnd.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        pid == std::process::id()
    }

    pub fn root_hwnd_at(cur: (i32, i32)) -> isize {
        unsafe {
            let under = WindowFromPoint(POINT { x: cur.0, y: cur.1 });
            if !under.is_null() {
                let root = GetAncestor(under, GA_ROOT);
                if is_own_window(root) {
                    return root as isize;
                }
            }
            let active = GetActiveWindow();
            if !active.is_null() {
                let root = GetAncestor(active, GA_ROOT);
                if is_own_window(root) {
                    return root as isize;
                }
            }
            0
        }
    }

    pub fn get_window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe { GetWindowRect(hwnd as HWND, &mut r) };
        if ok != 0 {
            Some((r.left, r.top, r.right, r.bottom))
        } else {
            None
        }
    }

    pub fn client_size(hwnd: isize) -> Option<(i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe { GetClientRect(hwnd as HWND, &mut r) };
        if ok != 0 {
            Some((r.right - r.left, r.bottom - r.top))
        } else {
            None
        }
    }

    pub fn monitor_work_area(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        unsafe {
            let mon = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
            if mon.is_null() {
                return None;
            }
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &mut mi) != 0 {
                let w = mi.rcWork;
                Some((w.left, w.top, w.right, w.bottom))
            } else {
                None
            }
        }
    }

    pub fn set_window_pos(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                std::ptr::null_mut(),
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

const fn row_label_w_pad() -> f32 {
    crate::ui::widgets::ROW_LABEL_W + 6.0
}

fn render_progress_bar(
    ui: &mut Ui,
    p: &Palette,
    snap: &EngineSnapshot,
    height: f32,
    space_before: f32,
) {
    let frac = if snap.target > 0 {
        Some((snap.run_clicks as f32 / snap.target as f32).clamp(0.0, 1.0))
    } else if snap.target_duration_secs > 0.0 {
        Some((snap.elapsed_secs as f32 / snap.target_duration_secs as f32).clamp(0.0, 1.0))
    } else {
        None
    };
    if let Some(frac) = frac {
        ui.add_space(space_before);
        let bar_w = ui.available_width();
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(bar_w, height), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(2), p.field);
        if frac > 0.0 {
            let mut fill_rect = bar_rect;
            fill_rect.max.x = bar_rect.min.x + bar_rect.width() * frac;
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(2), p.accent);
        }
        if bar_resp.hovered() {
            let pct = (frac * 100.0).round() as u32;
            let tip = if snap.target > 0 {
                format!(
                    "{pct}% complete · {} / {} clicks",
                    fmt_with_commas(snap.run_clicks),
                    fmt_with_commas(snap.target)
                )
            } else {
                let rem = (snap.target_duration_secs - snap.elapsed_secs).max(0.0);
                format!("{pct}% complete · {rem:.1} s remaining")
            };
            bar_resp.on_hover_text(tip);
        }
    }
}

fn fmt_elapsed(secs_total: f64) -> String {
    let total_tenths = (secs_total.max(0.0) * 10.0).round() as u64;
    let tenths = total_tenths % 10;
    let total_secs = total_tenths / 10;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}.{tenths}")
    } else {
        format!("{mins:02}:{secs:02}.{tenths}")
    }
}

#[cfg(test)]
mod tests {
    use super::{fmt_elapsed, KlickApp};

    #[test]
    fn elapsed_formatting_handles_rollover_and_hours() {
        assert_eq!(fmt_elapsed(0.0), "00:00.0");
        assert_eq!(fmt_elapsed(-1.5), "00:00.0");
        assert_eq!(fmt_elapsed(59.97), "01:00.0");
        assert_eq!(fmt_elapsed(3661.4), "1:01:01.4");
    }

    #[test]
    fn step_float_buf_steps_smoothly_below_one() {
        let mut buf = "1".to_string();
        KlickApp::step_float_buf(&mut buf, 1.0, -1, 0.001, 3_600.0);
        assert_eq!(buf, "0.9");
        KlickApp::step_float_buf(&mut buf, 1.0, -1, 0.001, 3_600.0);
        assert_eq!(buf, "0.8");
        KlickApp::step_float_buf(&mut buf, 1.0, 1, 0.001, 3_600.0);
        assert_eq!(buf, "0.9");
        KlickApp::step_float_buf(&mut buf, 1.0, 1, 0.001, 3_600.0);
        assert_eq!(buf, "1");
    }
}
