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
mod win_topbar;
#[cfg(windows)]
mod win_tray;

use lekhani_settings::ConfigManager;
#[cfg(unix)]
use lekhani_settings::LayoutManager;
use std::time::Duration;

#[cfg(unix)]
fn launch_settings_app(settings_child: &mut Option<std::process::Child>, tab: Option<&str>) {
    if let Some(child) = settings_child.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            return;
        }
    }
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
    match cmd.spawn() {
        Ok(child) => *settings_child = Some(child),
        Err(e) => tracing::warn!("Failed to launch lekhani-settings: {e}"),
    }
}

#[cfg(unix)]
fn cycle_layout(config_mgr: &mut ConfigManager, dir: i32) -> String {
    let mut layout_mgr = LayoutManager::new();
    layout_mgr.discover_layouts(
        ConfigManager::get_system_layout_dir(),
        config_mgr.get_user_layout_dir(),
    );
    let mut list = layout_mgr.get_layout_list();
    if list.is_empty() {
        list = vec![
            "Lekhani Phonetic (LPS)".to_string(),
            "Avro Phonetic".to_string(),
            "Lekhani Probaho".to_string(),
            "National (Jatiya)".to_string(),
            "Probhat".to_string(),
            "UniJoy".to_string(),
        ];
    }
    let cur = &config_mgr.config.general.active_layout;
    let idx = list
        .iter()
        .position(|n| n.eq_ignore_ascii_case(cur))
        .unwrap_or(0);
    let len = list.len() as isize;
    let next_idx = ((idx as isize + dir as isize).rem_euclid(len)) as usize;
    let next = list[next_idx].clone();
    config_mgr.config.general.active_layout = next.clone();
    config_mgr.save();
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "Lekhani", "-t", "1500", "Lekhani Layout", &next])
        .spawn();
    next
}

#[cfg(unix)]
fn run_linux_service(mut config_mgr: ConfigManager) -> Result<(), Box<dyn std::error::Error>> {
    use tray::TrayAction;

    let (action_tx, mut action_rx) = tokio::sync::mpsc::unbounded_channel::<TrayAction>();
    let current_layout = config_mgr.config.general.active_layout.clone();
    let tray_handle = tray::spawn_tray(current_layout.clone(), action_tx);
    let mut settings_child: Option<std::process::Child> = None;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    rt.block_on(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                Some(action) = action_rx.recv() => {
                    match action {
                        TrayAction::CycleLayout(dir) => {
                            let next = cycle_layout(&mut config_mgr, dir);
                            if let Some(ref tray) = tray_handle {
                                tray.update_layout(&next);
                            }
                        }
                        TrayAction::SelectLayout(name) => {
                            config_mgr.config.general.active_layout = name.clone();
                            config_mgr.save();
                            if let Some(ref tray) = tray_handle {
                                tray.update_layout(&name);
                            }
                        }
                        TrayAction::OpenSettings => launch_settings_app(&mut settings_child, None),
                        TrayAction::OpenViewer => {
                            launch_settings_app(&mut settings_child, Some("viewer"))
                        }
                        TrayAction::ToggleMode => {
                            let _ = std::process::Command::new("fcitx5-remote").arg("-t").spawn();
                        }
                        TrayAction::Quit => break,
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
pub fn switch_windows_indicator_mode(mode: lekhani_settings::WindowsIndicatorMode) {
    let mut cfg_mgr = ConfigManager::new();
    cfg_mgr.config.platform.windows.indicator_mode = mode;
    cfg_mgr.save();

    win_tray::set_tray_visible(mode == lekhani_settings::WindowsIndicatorMode::Tray);
    win_topbar::set_topbar_visible(mode == lekhani_settings::WindowsIndicatorMode::Topbar);
}

#[cfg(windows)]
fn run_windows_service(mut config_mgr: ConfigManager) -> Result<(), Box<dyn std::error::Error>> {
    use lekhani_settings::WindowsIndicatorMode;

    let current_layout = config_mgr.config.general.active_layout.clone();
    let desired_autostart = config_mgr.config.platform.windows.start_with_windows;
    if win_autostart::is_autostart_enabled() != desired_autostart {
        let _ = win_autostart::set_autostart(desired_autostart);
    }

    let mode = config_mgr.config.platform.windows.indicator_mode;
    let win_tray_handle =
        win_tray::spawn_windows_tray(current_layout.clone(), mode == WindowsIndicatorMode::Tray);
    win_topbar::spawn_windows_topbar(
        current_layout.clone(),
        mode == WindowsIndicatorMode::Topbar,
    );
    win_hook::spawn_windows_hook(current_layout.clone(), win_tray_handle.clone());

    if let Some(ref tray) = win_tray_handle {
        let tray_for_cb = tray.clone();
        win_hook::set_mode_change_callback(std::sync::Arc::new(move |active, layout_name| {
            tray_for_cb.update_status(active, &layout_name);
            win_topbar::update_topbar_status(active, &layout_name);
        }));
    }

    loop {
        std::thread::sleep(Duration::from_millis(250));
        if config_mgr.check_and_reload() {
            win_hook::reload_config();
            win_hook::update_active_layout(&config_mgr.config.general.active_layout);
            let mode = config_mgr.config.platform.windows.indicator_mode;
            win_tray::set_tray_visible(mode == WindowsIndicatorMode::Tray);
            win_topbar::set_topbar_visible(mode == WindowsIndicatorMode::Topbar);
            win_topbar::update_topbar_layout(&config_mgr.config.general.active_layout);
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
