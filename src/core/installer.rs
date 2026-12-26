use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::updater::{self, Asset, ReleaseInfo};
use crate::meta::{APP_EXE, APP_NAME, SETUP_EXE};

fn default_install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|base| base.is_absolute())
        .map(|base| base.join("Programs").join(APP_NAME))
}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

#[cfg(windows)]
fn registration_value(key: &str, name: &str) -> Option<std::ffi::OsString> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let key_w = wide(key);
    let name_w = wide(name);
    let mut stack = [0u16; 512];
    let mut size = (stack.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            name_w.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            stack.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status == 0 && size > 2 {
        return Some(OsString::from_wide(&stack[..size as usize / 2 - 1]));
    }
    if status != 234 || size <= 2 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let mut buf_size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            name_w.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut buf_size,
        )
    };
    if status != 0 || buf_size <= 2 {
        return None;
    }
    Some(OsString::from_wide(&buf[..buf_size as usize / 2 - 1]))
}

#[cfg(windows)]
fn setup_install_dir() -> Option<PathBuf> {
    registration_value(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{B4E9A21F-6C3D-4B8E-9A12-7E5C4D2F8B01}_is1",
        "InstallLocation",
    ).map(PathBuf::from)
}

// The first update to this version is applied by an older updater. Repair
// only its exact uninstall command, and only from the installed executable.
#[cfg(windows)]
pub fn repair_portable_registration() {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    let Some(dir) = default_install_dir() else {
        return;
    };
    let exe = dir.join(APP_EXE);
    if std::env::current_exe().ok().as_ref() != Some(&exe) {
        return;
    }
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Klick";
    let name = "UninstallString";
    let old = format!("cmd.exe /c rmdir /s /q \"{}\"", dir.display());
    if registration_value(key, name).as_deref() != Some(std::ffi::OsStr::new(&old)) {
        return;
    }
    let command = wide(&format!("\"{}\" --uninstall", exe.display()));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            (command.len() * 2) as u32,
        );
    }
}

pub fn is_installed_in_programs(exe_override: Option<&Path>) -> bool {
    if !cfg!(target_os = "windows") {
        return true;
    }
    let exe = match exe_override {
        Some(p) => p.to_path_buf(),
        None => match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return false,
        },
    };
    let mut candidates: Vec<_> = default_install_dir().into_iter().collect();
    #[cfg(windows)]
    candidates.extend(setup_install_dir());
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(var) {
            candidates.push(PathBuf::from(root).join(APP_NAME));
        }
    }
    candidates.iter().any(|dir| path_starts_with_ci(&exe, dir))
}

fn path_starts_with_ci(child: &Path, parent: &Path) -> bool {
    let c = child.to_string_lossy().to_ascii_lowercase();
    let p = parent
        .to_string_lossy()
        .trim_end_matches(std::path::MAIN_SEPARATOR)
        .to_ascii_lowercase();
    c == p || c.starts_with(&(p + std::path::MAIN_SEPARATOR_STR))
}

pub fn can_install_portable() -> bool {
    if !cfg!(target_os = "windows") || is_installed_in_programs(None) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    #[cfg(windows)]
    if setup_install_dir().is_some()
        || default_install_dir().is_none_or(|dir| dir.join(APP_EXE).exists())
    {
        return false;
    }
    !exe.components().any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case("target")
    })
}

pub fn select_setup_asset(release: &ReleaseInfo) -> Option<&Asset> {
    release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(SETUP_EXE))
}

pub fn launch_exe(path: &Path) -> Result<std::process::Child, String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::{Command, Stdio};
        let mut cmd = Command::new(path);
        if let Some(dir) = path.parent() {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed launching {}: {e}", path.display()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Windows installer is only supported on Windows.".to_string())
    }
}

pub fn download_and_launch_setup<F>(on_progress: F, cancel: &AtomicBool) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    let release = updater::fetch_latest()?;
    let asset = select_setup_asset(&release)
        .ok_or_else(|| format!("Release does not include {SETUP_EXE}."))?;
    if asset.sha256.is_none() {
        return Err("The release has no setup checksum. Open Releases to install manually.".into());
    }
    let workdir = std::env::temp_dir().join(format!("klick-setup-{:016x}", rand::random::<u64>()));
    std::fs::create_dir(&workdir).map_err(|e| format!("Could not prepare setup folder: {e}"))?;
    let result = updater::download_asset(asset, &workdir, on_progress, cancel).and_then(|path| {
        if cancel.load(Ordering::Acquire) {
            return Err("Download cancelled.".into());
        }
        launch_exe(&path)
    });
    let cleanup = move || {
        let _ = std::fs::remove_file(workdir.join(SETUP_EXE));
        let _ = std::fs::remove_dir(&workdir);
    };
    match result {
        Ok(mut child) => {
            let _ = std::thread::Builder::new()
                .name("Klick-SetupCleanup".into())
                .spawn(move || {
                    let _ = child.wait();
                    cleanup();
                });
            Ok(())
        }
        Err(err) => {
            cleanup();
            Err(err)
        }
    }
}

#[cfg(windows)]
fn portable_command(action: &str) -> Result<std::process::Command, String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    let windows = std::env::var_os("SystemRoot").ok_or("Windows folder unavailable.")?;
    let system = PathBuf::from(windows).join("System32");
    let mut cmd = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"));
    // Never keep the install directory open while removing it.
    cmd.current_dir(system)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "{}\n{action}",
            include_str!("../../installer/portable.ps1")
        ))
        .env(
            "KLICK_SOURCE",
            std::env::current_exe().map_err(|e| e.to_string())?,
        )
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null());
    Ok(cmd)
}

pub fn install_portable_to_programs(create_desktop_shortcut: bool) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let dir = default_install_dir().ok_or("Windows app folder unavailable.")?;
        let output = portable_command(
            r#"
            try { Install-Klick } catch {
                [Console]::Error.WriteLine($_.Exception.Message)
                exit 1
            }
        "#,
        )?
        .env(
            "KLICK_DESKTOP",
            if create_desktop_shortcut { "1" } else { "0" },
        )
        .env("KLICK_VERSION", crate::meta::VERSION)
        .output()
        .map_err(|e| format!("Could not start setup: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Installation failed. {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(dir.join(APP_EXE))
    }
    #[cfg(not(windows))]
    {
        let _ = create_desktop_shortcut;
        Err("Windows Programs installation is only supported on Windows.".to_string())
    }
}

#[cfg(windows)]
pub fn uninstall_portable() -> Result<(), String> {
    // The helper must outlive this process so Windows releases Klick.exe.
    portable_command(r#"
        if ($shell.Popup('Remove Klick and its shortcuts? Your settings and saved profiles will be kept.', 0, 'Uninstall Klick', 292) -ne 6) { exit }
        try {
            Uninstall-Klick
            $shell.Popup('Klick was removed.', 0, 'Uninstall Klick', 64) | Out-Null
        } catch {
            $shell.Popup(('Close Klick and try again. ' + $_.Exception.Message), 0, 'Could not remove Klick', 16) | Out-Null
        }
    "#)?
    .spawn()
    .map_err(|e| format!("Could not start uninstall: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn portable_install_round_trip() {
        let root =
            std::env::temp_dir().join(format!("Klick's test {:016x}", rand::random::<u64>()));
        std::fs::create_dir(&root).unwrap();
        let result = portable_command(include_str!("../../installer/test-portable.ps1"))
            .unwrap()
            .env("KLICK_TEST_ROOT", &root)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(root);
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }

    #[test]
    fn programs_detection_works() {
        let target = default_install_dir().unwrap_or_default().join(APP_EXE);
        assert!(is_installed_in_programs(Some(&target)));
        if cfg!(target_os = "windows") {
            let desktop = PathBuf::from(r"C:\Temp\Klick\Klick.exe");
            assert!(!is_installed_in_programs(Some(&desktop)));
        }
    }

    #[test]
    fn select_setup_finds_asset() {
        let rel = ReleaseInfo {
            tag: "v1.1.0".to_string(),
            version: (1, 1, 0),
            title: "v1.1.0".to_string(),
            page_url: String::new(),
            notes: String::new(),
            assets: vec![Asset {
                name: SETUP_EXE.to_string(),
                url: "https://example.com/setup.exe".to_string(),
                size: 123,
                sha256: None,
            }],
        };
        assert!(select_setup_asset(&rel).is_some());
    }
}
