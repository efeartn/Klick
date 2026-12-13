pub const APP_NAME: &str = "Klick";
pub const APP_EXE: &str = "Klick.exe";
pub const SETUP_EXE: &str = "Klick-Setup.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const VERSION_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const REPO: &str = "efeartn/Klick";
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
