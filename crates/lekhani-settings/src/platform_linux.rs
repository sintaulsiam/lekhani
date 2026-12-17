//! Linux-specific IME diagnostics, tray control, and autostart helpers.

use crate::{AppConfig, LinuxImeBackend, PlatformDiagnostics};
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub(crate) fn detect_linux_diagnostics(config: &AppConfig) -> PlatformDiagnostics {
    let display_server = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if desktop.is_empty() {
            "Wayland".to_string()
        } else {
            format!("Wayland ({desktop})")
        }
    } else if std::env::var_os("DISPLAY").is_some() {
        "X11".to_string()
    } else {
        "Unknown".to_string()
    };

    let fcitx_running = std::process::Command::new("fcitx5-remote")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let ibus_running = std::process::Command::new("ibus")
        .arg("address")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    let active_ime = match (fcitx_running, ibus_running) {
        (true, _) => "Fcitx5 (Running)".to_string(),
        (false, true) => "IBus (Running)".to_string(),
        (false, false) => "Not running".to_string(),
    };

    PlatformDiagnostics {
        os_name: "Linux",
        display_server,
        active_ime,
        autostart_enabled: config.platform.linux.autostart,
    }
}

#[cfg(not(target_os = "linux"))]
#[allow(dead_code)]
pub(crate) fn detect_linux_diagnostics(_config: &AppConfig) -> PlatformDiagnostics {
    PlatformDiagnostics::default()
}

pub fn is_linux_tray_running() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("pgrep")
            .args(["-x", "lekhani-gui"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn toggle_linux_tray() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        if is_linux_tray_running() {
            let _ = std::process::Command::new("pkill")
                .args(["-x", "lekhani-gui"])
                .status();
            Ok(false)
        } else {
            let cmd = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("lekhani-gui")))
                .filter(|p| p.exists())
                .unwrap_or_else(|| PathBuf::from("lekhani-gui"));
            std::process::Command::new(cmd)
                .spawn()
                .map_err(|e| format!("Failed to start lekhani-gui: {e}"))?;
            Ok(true)
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Only supported on Linux".to_string())
    }
}

pub fn set_linux_tray_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let base_dirs = directories::BaseDirs::new()
            .ok_or_else(|| "Could not resolve home directory".to_string())?;
        let autostart_dir = base_dirs.config_dir().join("autostart");
        let desktop_path = autostart_dir.join("io.github.lekhani.tray.desktop");
        if enabled {
            std::fs::create_dir_all(&autostart_dir)
                .map_err(|e| format!("Failed to create autostart dir: {e}"))?;
            let content = "[Desktop Entry]\nType=Application\nName=Lekhani Tray\nExec=lekhani-gui\nIcon=lekhani\nTerminal=false\nX-GNOME-Autostart-enabled=true\n";
            std::fs::write(&desktop_path, content)
                .map_err(|e| format!("Failed to write autostart entry: {e}"))?;
        } else if desktop_path.exists() {
            std::fs::remove_file(&desktop_path)
                .map_err(|e| format!("Failed to remove autostart entry: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = enabled;
        Ok(())
    }
}

pub fn reload_linux_ime(backend: LinuxImeBackend) -> Result<&'static str, String> {
    #[cfg(target_os = "linux")]
    {
        let use_fcitx = match backend {
            LinuxImeBackend::Fcitx5 => true,
            LinuxImeBackend::IBus => false,
            LinuxImeBackend::Auto => std::process::Command::new("fcitx5-remote")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false),
        };
        if use_fcitx {
            let status = std::process::Command::new("fcitx5-remote")
                .arg("-r")
                .status()
                .map_err(|e| format!("fcitx5-remote failed: {e}"))?;
            if status.success() {
                return Ok("Reloaded Fcitx5");
            }
            return Err("fcitx5-remote -r returned non-zero".to_string());
        } else {
            let status = std::process::Command::new("ibus")
                .arg("restart")
                .status()
                .map_err(|e| format!("ibus restart failed: {e}"))?;
            if status.success() {
                return Ok("Restarted IBus");
            }
            return Err("ibus restart returned non-zero".to_string());
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = backend;
        Err("Only supported on Linux".to_string())
    }
}
