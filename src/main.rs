#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod meta;
mod ui;

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Vec2, ViewportBuilder};

use crate::core::clicker::{ClickEngine, ClickSettings, StopReason};
use crate::core::config::AppConfig;
use crate::core::hotkeys::normalize_binding;
use crate::core::input_backend::DummyBackend;
use crate::core::system::cleanup_update_backups;
use crate::core::updater::parse_version;
use crate::meta::{APP_NAME, ICON_PNG, VERSION};
use crate::ui::app::{KlickApp, StartupOptions};
use crate::ui::widgets::WINDOW_WIDTH;

fn run_smoke_test() -> i32 {
    let backend = Arc::new(DummyBackend::new((240, 240)));
    let (tx, rx) = std::sync::mpsc::channel();
    let engine = Arc::new(ClickEngine::with_backend(
        backend,
        Some(Arc::new(move |reason| {
            let _ = tx.send(reason);
        })),
    ));
    let ok = engine.start(ClickSettings {
        interval_ms: 2.0,
        repeat_count: 3,
        corner_failsafe: false,
        ..Default::default()
    });
    if !ok {
        return 1;
    }
    let reason = rx.recv_timeout(std::time::Duration::from_secs(2));
    engine.stop(true);
    if reason != Ok(StopReason::Completed) || engine.snapshot().total != 3 {
        return 1;
    }
    if normalize_binding("VK117", "f6") != "f6" {
        return 1;
    }
    if parse_version(&format!("v{VERSION}")).is_none() {
        return 1;
    }
    if image::load_from_memory(ICON_PNG).is_err() {
        return 1;
    }
    let _cfg = AppConfig::default();
    let _ = writeln!(std::io::stdout(), "{APP_NAME} v{VERSION} smoke-test OK");
    0
}

fn load_startup_icons() -> (Option<egui::IconData>, Option<egui::ColorImage>) {
    let Ok(decoded) = image::load_from_memory(ICON_PNG) else {
        return (None, None);
    };
    let win_rgba = decoded
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (ww, wh) = win_rgba.dimensions();
    let win_icon = egui::IconData {
        rgba: win_rgba.into_raw(),
        width: ww,
        height: wh,
    };
    let logo_rgba = decoded
        .resize_exact(96, 96, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (lw, lh) = logo_rgba.dimensions();
    let logo_image =
        egui::ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], &logo_rgba);
    (Some(win_icon), Some(logo_image))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    #[cfg(windows)]
    if args.get(1).is_some_and(|arg| arg == "--uninstall") {
        if let Err(err) = core::installer::uninstall_portable() {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            let message: Vec<_> = err.encode_utf16().chain(Some(0)).collect();
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    windows_sys::core::w!("Uninstall Klick"),
                    MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        let _ = writeln!(
            std::io::stdout(),
            "{APP_NAME} v{VERSION}\n\
             Usage: Klick [OPTIONS]\n\n\
             Options:\n\
             \x20 -h, --help                Show this help message\n\
             \x20 -V, --version             Print version and exit\n\
             \x20     --smoke-test          Run headless self-checks and exit\n\
             \x20     --profile <NAME|JSON> Start with preset (Default|Fast|Humanized|Custom) or JSON file"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        let _ = writeln!(std::io::stdout(), "{APP_NAME} v{VERSION}");
        return Ok(());
    }
    if args.iter().any(|a| a == "--smoke-test") {
        let code = run_smoke_test();
        std::process::exit(code);
    }

    #[cfg(windows)]
    core::installer::repair_portable_registration();
    cleanup_update_backups();

    let mut preview_theme: Option<String> = None;
    let mut preview_dialog: Option<String> = None;
    let mut screenshot_out: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut idx = 1;
    while idx < args.len() {
        match args[idx].as_str() {
            "--preview-theme" if idx + 1 < args.len() => {
                preview_theme = Some(args[idx + 1].clone());
                idx += 2;
            }
            "--preview-dialog" if idx + 1 < args.len() => {
                preview_dialog = Some(args[idx + 1].clone());
                idx += 2;
            }
            "--screenshot-out" if idx + 1 < args.len() => {
                screenshot_out = Some(PathBuf::from(&args[idx + 1]));
                idx += 2;
            }
            "--profile" if idx + 1 < args.len() => {
                profile = Some(args[idx + 1].clone());
                idx += 2;
            }
            _ => idx += 1,
        }
    }

    let mut viewport = ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id(APP_NAME)
        .with_inner_size(Vec2::new(WINDOW_WIDTH, 560.0))
        .with_min_inner_size(Vec2::new(380.0, 300.0))
        .with_decorations(true)
        .with_resizable(true)
        .with_drag_and_drop(false);

    let (window_icon, mut logo_image) = load_startup_icons();
    if let Some(icon) = window_icon {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            Ok(Box::new(KlickApp::new(
                cc,
                StartupOptions {
                    preview_theme,
                    preview_dialog,
                    screenshot_out,
                    profile,
                    logo_image: logo_image.take(),
                },
            )))
        }),
    )
}
