#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#![allow(clippy::collapsible_if)]

#[cfg(unix)]
mod tray;
#[cfg(windows)]
mod win_autostart;
#[cfg(windows)]
mod win_candidate;
#[cfg(windows)]
mod win_gfx;
#[cfg(windows)]
mod win_hook;
#[cfg(windows)]
mod win_osd;
#[cfg(windows)]
mod win_topbar;
#[cfg(windows)]
mod win_tray;
#[cfg(windows)]
mod win_tray_menu;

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
        list = LayoutManager::canonical_fallback_layouts();
    }
    let cur = &config_mgr.config.general.active_layout;
    let idx = list
        .iter()
        .position(|n| lekhani_settings::layouts_match(n, cur))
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
fn toggle_linux_ime_mode(backend: lekhani_settings::LinuxImeBackend) {
    use lekhani_settings::LinuxImeBackend;
    use std::process::{Command, Stdio};

    let use_fcitx = match backend {
        LinuxImeBackend::Fcitx5 => true,
        LinuxImeBackend::IBus => false,
        LinuxImeBackend::Auto => Command::new("fcitx5-remote")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
    };

    if use_fcitx {
        if let Err(e) = Command::new("fcitx5-remote").arg("-t").spawn() {
            tracing::warn!("Failed to toggle Fcitx5 mode: {e}");
        }
        return;
    }

    let ibus_active = Command::new("ibus")
        .arg("address")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ibus_active {
        tracing::warn!("Neither Fcitx5 nor IBus appears to be running");
        return;
    }

    let current = Command::new("ibus")
        .arg("engine")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let target = if current.eq_ignore_ascii_case("lekhani") {
        "xkb:us::eng"
    } else {
        "lekhani"
    };
    if let Err(e) = Command::new("ibus").args(["engine", target]).spawn() {
        tracing::warn!("Failed to toggle IBus engine to {target}: {e}");
    }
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
                            let backend = config_mgr.config.platform.linux.ime_backend;
                            tokio::task::spawn_blocking(move || toggle_linux_ime_mode(backend));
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
static WINDOWS_EXIT_REQUESTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
pub fn request_windows_exit() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

    WINDOWS_EXIT_REQUESTED.store(true, std::sync::atomic::Ordering::SeqCst);
    let ev_name: Vec<u16> = lekhani_settings::WINDOWS_GUI_EXIT_EVENT
        .encode_utf16()
        .collect();
    unsafe {
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
            CloseHandle(ev);
        }
    }
    win_hook::flush_and_shutdown();
    win_tray::remove_tray_icon();
    win_topbar::close_topbar();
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
static WINDOWS_TRAY_GLOBAL: std::sync::Mutex<Option<std::sync::Arc<win_tray::WindowsTray>>> =
    std::sync::Mutex::new(None);

#[cfg(windows)]
pub fn notify_mode_from_tsf(active: bool, layout_name: &str, show_osd: bool) {
    win_hook::set_bengali_mode_external(active, layout_name);
    if let Some(ref tray) = *WINDOWS_TRAY_GLOBAL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
    {
        tray.set_bengali_active(active, layout_name);
    }
    win_topbar::update_topbar_status(active, layout_name);
    if show_osd {
        if active {
            win_osd::show_global_osd("বাংলা", &format!("Lekhani TSF • {layout_name}"), true);
        } else {
            win_osd::show_global_osd("English", "Standard Typing Mode", false);
        }
    }
}

#[cfg(windows)]
fn run_windows_service(mut config_mgr: ConfigManager) -> Result<(), Box<dyn std::error::Error>> {
    use lekhani_settings::WindowsIndicatorMode;
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, ResetEvent, WaitForSingleObject,
    };

    let mutex_name: Vec<u16> = lekhani_settings::WINDOWS_GUI_MUTEX.encode_utf16().collect();
    let instance_mutex = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if !instance_mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(instance_mutex) };
        tracing::info!("Another Lekhani instance is already running; exiting duplicate startup.");
        return Ok(());
    }
    struct HandleGuard(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CloseHandle(self.0) };
            }
        }
    }
    let _instance_guard = HandleGuard(instance_mutex);

    let exit_ev_name: Vec<u16> = lekhani_settings::WINDOWS_GUI_EXIT_EVENT
        .encode_utf16()
        .collect();
    let exit_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, exit_ev_name.as_ptr()) };
    if !exit_event.is_null() {
        unsafe { ResetEvent(exit_event) };
    }
    let _exit_ev_guard = HandleGuard(exit_event);

    let current_layout = config_mgr.config.general.active_layout.clone();
    let desired_autostart = config_mgr.config.platform.windows.start_with_windows;
    if win_autostart::is_autostart_enabled() != desired_autostart {
        let _ = win_autostart::set_autostart(desired_autostart);
    }

    let dark = config_mgr.config.ui.dark_mode;
    win_candidate::set_dark_mode(dark);
    win_osd::set_dark_mode(dark);
    let _cand_win = win_candidate::CandidateWindow::ensure_global();
    let _osd_win = win_osd::OsdWindow::ensure_global();

    let mode = config_mgr.config.platform.windows.indicator_mode;
    let win_tray_handle =
        win_tray::spawn_windows_tray(current_layout.clone(), mode == WindowsIndicatorMode::Tray);
    *WINDOWS_TRAY_GLOBAL
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = win_tray_handle.clone();
    win_topbar::spawn_windows_topbar(current_layout.clone(), mode == WindowsIndicatorMode::Topbar);

    // Launch the lightweight first-run setup screen once on fresh installs.
    if !config_mgr.config.general.setup_completed {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let settings_exe = dir.join("lekhani-settings.exe");
                if settings_exe.exists() {
                    if let Err(e) = std::process::Command::new(&settings_exe)
                        .arg("--setup")
                        .spawn()
                    {
                        tracing::error!("Failed to launch setup wizard: {e}");
                    }
                } else {
                    tracing::error!(
                        "Setup wizard binary not found at {}",
                        settings_exe.display()
                    );
                }
            }
        }
    }

    let tray_for_cb = win_tray_handle.clone();
    win_hook::set_mode_change_callback(std::sync::Arc::new(move |active, layout_name| {
        if let Some(ref tray) = tray_for_cb {
            tray.update_status(active, layout_name);
        }
        win_topbar::update_topbar_status(active, layout_name);
    }));

    // Strictly mutually exclusive engines so hook and TSF never collide:
    // - prefer_tsf = true AND TSF is registered -> Pure TSF shell (NO keyboard hook)
    // - otherwise -> Standalone Compatibility Hook (Avro-style WH_KEYBOARD_LL)
    let use_tsf = config_mgr.config.platform.windows.prefer_tsf
        && lekhani_settings::is_windows_tsf_registered();
    if config_mgr.config.platform.windows.prefer_tsf && !use_tsf {
        tracing::warn!(
            "TSF is not registered on this PC; falling back to compatibility hook engine."
        );
    }
    if use_tsf {
        lekhani_settings::ensure_user_tsf_profile_enabled();
        win_hook::spawn_pure_tsf_shell(current_layout.clone(), win_tray_handle.clone());
    } else {
        win_hook::spawn_windows_hook(current_layout.clone(), win_tray_handle.clone());
    }

    while !WINDOWS_EXIT_REQUESTED.load(Ordering::SeqCst) {
        if !exit_event.is_null() {
            if unsafe { WaitForSingleObject(exit_event, 250) } == WAIT_OBJECT_0 {
                break;
            }
        } else {
            std::thread::sleep(Duration::from_millis(250));
        }
        if WINDOWS_EXIT_REQUESTED.load(Ordering::SeqCst) {
            break;
        }
        if config_mgr.check_and_reload() {
            let desired_auto = config_mgr.config.platform.windows.start_with_windows;
            if win_autostart::is_autostart_enabled() != desired_auto {
                let _ = win_autostart::set_autostart(desired_auto);
            }
            let dark = config_mgr.config.ui.dark_mode;
            win_candidate::set_dark_mode(dark);
            win_osd::set_dark_mode(dark);

            win_hook::reload_config();
            win_hook::update_active_layout(&config_mgr.config.general.active_layout);
            let mode = config_mgr.config.platform.windows.indicator_mode;
            win_tray::set_tray_visible(mode == WindowsIndicatorMode::Tray);
            win_topbar::set_topbar_visible(mode == WindowsIndicatorMode::Topbar);
            win_topbar::update_topbar_layout(&config_mgr.config.general.active_layout);
            if let Some(ref tray) = win_tray_handle {
                tray.update_status(
                    win_hook::is_bengali_active(),
                    &config_mgr.config.general.active_layout,
                );
            }
        }
    }

    win_hook::flush_and_shutdown();
    win_tray::remove_tray_icon();
    win_topbar::close_topbar();
    Ok(())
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
