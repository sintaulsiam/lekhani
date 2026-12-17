//! Windows Autostart Registry Helper
//! Delegates to shared `lekhani_settings` helpers for HKCU Run registry synchronization.

#![cfg(windows)]

pub fn is_autostart_enabled() -> bool {
    lekhani_settings::is_windows_autostart_enabled()
}

pub fn set_autostart(enable: bool) -> bool {
    lekhani_settings::set_windows_autostart(enable).is_ok()
}
