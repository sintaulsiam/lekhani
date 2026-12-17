#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::collapsible_if)]

#[cfg(unix)]
mod tray;
#[cfg(windows)]
mod win_autostart;
#[cfg(windows)]
mod win_candidate;
#[cfg(windows)]
mod win_hook;
#[cfg(windows)]
mod win_osd;
#[cfg(windows)]
mod win_tray;

use lekhani_settings::ConfigManager;
use std::time::Duration;

#[cfg(unix)]
fn launch_settings_app(tab: Option<&str>) {
    let mut cmd = if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("lekhani-settings");
            if sibling.exists() {
                std::process::Command::new(sibling)
            } else {
                std::process::Command::new("lekhani-settings")
            }
        } else {
            std::process::Command::new("lekhani-settings")
        }
    } else {
        std::process::Command::new("lekhani-settings")
    };
    if let Some(t) = tab {
        cmd.env("LEKHANI_TAB", t);
    }
    if let Err(e) = cmd.spawn() {
        tracing::warn!("Failed to launch lekhani-settings: {e}");
    }
}

#[cfg(unix)]
fn run_linux_service(mut config_mgr: ConfigManager) -> Result<(), Box<dyn std::error::Error>> {
    use tray::TrayAction;

    let (action_tx, mut action_rx) = tokio::sync::mpsc::unbounded_channel::<TrayAction>();
    let current_layout = config_mgr.config.general.active_layout.clone();
    let tray_handle = tray::spawn_tray(current_layout.clone(), action_tx);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    rt.block_on(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                Some(action) = action_rx.recv() => {
                    match action {
                        TrayAction::OpenSettings => launch_settings_app(None),
                        TrayAction::OpenViewer => launch_settings_app(Some("viewer")),
                        TrayAction::ToggleMode => {
                            let _ = std::process::Command::new("fcitx5-remote").arg("-t").spawn();
                        }
                    }
                }
                _ = interval.tick() => {
                    if config_mgr.check_and_reload() {
                        if let Some(ref tray) = tray_handle {
                            tray.update_layout(&config_mgr.config.general.active_layout);
                        }
                    }
                }
            }
        }
    });

    Ok(())
}

#[cfg(windows)]
fn run_windows_service(mut config_mgr: ConfigManager) -> Result<(), Box<dyn std::error::Error>> {
    let current_layout = config_mgr.config.general.active_layout.clone();
    let desired_autostart = config_mgr.config.platform.windows.start_with_windows;
    if win_autostart::is_autostart_enabled() != desired_autostart {
        let _ = win_autostart::set_autostart(desired_autostart);
    }

    let win_tray_handle = win_tray::spawn_windows_tray(current_layout.clone());
    win_hook::spawn_windows_hook(current_layout.clone(), win_tray_handle.clone());

    if let Some(ref tray) = win_tray_handle {
        let tray_for_cb = tray.clone();
        win_hook::set_mode_change_callback(std::sync::Arc::new(move |active, layout_name| {
            tray_for_cb.update_status(active, &layout_name);
        }));
    }

    loop {
        std::thread::sleep(Duration::from_millis(250));
        if config_mgr.check_and_reload() {
            win_hook::reload_config();
            win_hook::update_active_layout(&config_mgr.config.general.active_layout);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let config_mgr = ConfigManager::new();

    #[cfg(unix)]
    {
        run_linux_service(config_mgr)
    }
    #[cfg(windows)]
    {
        run_windows_service(config_mgr)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = config_mgr;
        Ok(())
    }
}
