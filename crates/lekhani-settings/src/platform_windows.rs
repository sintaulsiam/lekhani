//! Windows-specific TSF IPC, registry diagnostics, service lifecycle, and startup helpers.

use crate::{AppConfig, PlatformDiagnostics};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[cfg(not(debug_assertions))]
pub const WINDOWS_SETTINGS_MUTEX: &str = "Local\\LekhaniSettingsSingleton\0";
#[cfg(debug_assertions)]
pub const WINDOWS_SETTINGS_MUTEX: &str = "Local\\LekhaniDevSettingsSingleton\0";

#[cfg(not(debug_assertions))]
pub const WINDOWS_SETTINGS_WINDOW_TITLE: &str = "Lekhani Settings";
#[cfg(debug_assertions)]
pub const WINDOWS_SETTINGS_WINDOW_TITLE: &str = "Lekhani Settings (Dev)";

#[cfg(not(debug_assertions))]
pub const APP_PROJECT_NAME: &str = "lekhani";
#[cfg(debug_assertions)]
pub const APP_PROJECT_NAME: &str = "lekhani-dev";

#[cfg(not(debug_assertions))]
pub const WINDOWS_SETTINGS_WAKE_EVENT: &str = "Local\\LekhaniSettingsWakeEvent\0";
#[cfg(debug_assertions)]
pub const WINDOWS_SETTINGS_WAKE_EVENT: &str = "Local\\LekhaniDevSettingsWakeEvent\0";

#[cfg(not(debug_assertions))]
pub const WINDOWS_GUI_MUTEX: &str = "Local\\LekhaniGuiSingleton\0";
#[cfg(debug_assertions)]
pub const WINDOWS_GUI_MUTEX: &str = "Local\\LekhaniDevGuiSingleton\0";

#[cfg(not(debug_assertions))]
pub const WINDOWS_GUI_EXIT_EVENT: &str = "Local\\LekhaniGuiExitEvent\0";
#[cfg(debug_assertions)]
pub const WINDOWS_GUI_EXIT_EVENT: &str = "Local\\LekhaniDevGuiExitEvent\0";

#[cfg(not(debug_assertions))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_STATS_WRITE_MUTEX: &str = "Local\\LekhaniStatsWriteMutex\0";
#[cfg(debug_assertions)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_STATS_WRITE_MUTEX: &str = "Local\\LekhaniDevStatsWriteMutex\0";

#[cfg(not(debug_assertions))]
pub const WINDOWS_TSF_IPC_WINDOW: &str = "LekhaniCandidateIpc\0";
#[cfg(debug_assertions)]
pub const WINDOWS_TSF_IPC_WINDOW: &str = "LekhaniDevCandidateIpc\0";

pub const WINDOWS_TSF_IPC_MAGIC: usize = 0x4C4B_5453; // 'LKTS'
#[cfg(not(debug_assertions))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_SHARED_STATE_NAME: &str = "Local\\LekhaniSharedStateV1\0";
#[cfg(debug_assertions)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_SHARED_STATE_NAME: &str = "Local\\LekhaniDevSharedStateV1\0";

#[cfg(not(debug_assertions))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_TSF_CLSID_STR: &str = "{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
#[cfg(debug_assertions)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_TSF_CLSID_STR: &str = "{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}";

#[cfg(not(debug_assertions))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_TSF_PROFILE_GUID_STR: &str = "{9B24D980-A4D2-475C-9A81-A6B4628DF801}";
#[cfg(debug_assertions)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_TSF_PROFILE_GUID_STR: &str = "{9B24D981-A4D2-475C-9A81-A6B4628DF801}";
pub const SHARED_STATE_SOURCE_GUI: u32 = 1;
pub const SHARED_STATE_SOURCE_TSF: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedImeStateSnapshot {
    pub version: u32,
    pub bengali_active: bool,
    pub layout_seq: u32,
    pub source: u32,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct SharedImeStateRaw {
    version: std::sync::atomic::AtomicU32,
    bengali_active: std::sync::atomic::AtomicU32,
    layout_seq: std::sync::atomic::AtomicU32,
    source: std::sync::atomic::AtomicU32,
}

#[cfg(target_os = "windows")]
fn shared_state_ptr() -> Option<*const SharedImeStateRaw> {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
    };

    static MAPPED: OnceLock<usize> = OnceLock::new();
    let addr = *MAPPED.get_or_init(|| {
        let name: Vec<u16> = WINDOWS_SHARED_STATE_NAME.encode_utf16().collect();
        let size = std::mem::size_of::<SharedImeStateRaw>() as u32;
        unsafe {
            let h = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                size,
                name.as_ptr(),
            );
            if h.is_null() {
                return 0;
            }
            let view = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, size as usize);
            // Keep mapping handle leaked intentionally for process lifetime? No:
            // On Windows, closing the section handle keeps the mapped view valid until UnmapViewOfFile.
            CloseHandle(h);
            view.Value as usize
        }
    });
    if addr == 0 {
        None
    } else {
        Some(addr as *const SharedImeStateRaw)
    }
}

/// Read the cross-process shared IME mode state (lock-free, ~2 ns on Windows).
pub fn read_shared_ime_state() -> Option<SharedImeStateSnapshot> {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering;
        let ptr = shared_state_ptr()?;
        unsafe {
            let s = &*ptr;
            let version = s.version.load(Ordering::Acquire);
            if version == 0 {
                return None;
            }
            Some(SharedImeStateSnapshot {
                version,
                bengali_active: s.bengali_active.load(Ordering::Relaxed) != 0,
                layout_seq: s.layout_seq.load(Ordering::Relaxed),
                source: s.source.load(Ordering::Relaxed),
            })
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Update the cross-process shared IME mode state and return the new snapshot.
pub fn write_shared_ime_state(
    bengali_active: Option<bool>,
    bump_layout: bool,
    source: u32,
) -> Option<SharedImeStateSnapshot> {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::Ordering;
        let ptr = shared_state_ptr()?;
        unsafe {
            let s = &*ptr;
            let next_active = if let Some(active) = bengali_active {
                s.bengali_active
                    .store(if active { 1 } else { 0 }, Ordering::Relaxed);
                active
            } else {
                s.bengali_active.load(Ordering::Relaxed) != 0
            };
            let layout_seq = if bump_layout {
                s.layout_seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
            } else {
                s.layout_seq.load(Ordering::Relaxed)
            };
            s.source.store(source, Ordering::Relaxed);
            let version = s.version.fetch_add(1, Ordering::Release).wrapping_add(1);
            Some(SharedImeStateSnapshot {
                version,
                bengali_active: next_active,
                layout_seq,
                source,
            })
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (bengali_active, bump_layout, source);
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TsfIpcMessage {
    ShowCandidates {
        aux: String,
        candidates: Vec<String>,
        selected: usize,
        horizontal: bool,
        anchor_rect: Option<[i32; 4]>,
    },
    HideCandidates,
    ModeChanged {
        is_bengali: bool,
        layout_name: String,
        show_osd: bool,
    },
    CandidateSelected {
        index: usize,
    },
    TipFocus {
        fg_hwnd: usize,
        active: bool,
    },
    Toast {
        title: String,
        subtitle: String,
    },
}

impl TsfIpcMessage {
    /// Encodes `self` into a compact little-endian binary frame into `out` (zero JSON overhead).
    pub fn encode_ipc(&self, out: &mut Vec<u8>) {
        out.clear();
        let write_str = |buf: &mut Vec<u8>, s: &str| {
            let b = s.as_bytes();
            let len = b.len().min(u16::MAX as usize) as u16;
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(&b[..len as usize]);
        };
        match self {
            Self::HideCandidates => out.push(0),
            Self::ShowCandidates {
                aux,
                candidates,
                selected,
                horizontal,
                anchor_rect,
            } => {
                out.push(1);
                write_str(out, aux);
                let count = candidates.len().min(u8::MAX as usize) as u8;
                out.push(count);
                for c in candidates.iter().take(count as usize) {
                    write_str(out, c);
                }
                out.push((*selected).min(u8::MAX as usize) as u8);
                out.push(u8::from(*horizontal));
                if let Some(rc) = anchor_rect {
                    out.push(1);
                    for v in rc {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                } else {
                    out.push(0);
                }
            }
            Self::ModeChanged {
                is_bengali,
                layout_name,
                show_osd,
            } => {
                out.push(2);
                out.push(u8::from(*is_bengali));
                out.push(u8::from(*show_osd));
                write_str(out, layout_name);
            }
            Self::CandidateSelected { index } => {
                out.push(3);
                out.push((*index).min(u8::MAX as usize) as u8);
            }
            Self::TipFocus { fg_hwnd, active } => {
                out.push(4);
                out.extend_from_slice(&(*fg_hwnd as u64).to_le_bytes());
                out.push(u8::from(*active));
            }
            Self::Toast { title, subtitle } => {
                out.push(5);
                write_str(out, title);
                write_str(out, subtitle);
            }
        }
    }

    /// Decodes a compact little-endian binary IPC frame produced by `encode_ipc`.
    pub fn decode_ipc(bytes: &[u8]) -> Option<Self> {
        let mut pos = 0usize;
        let read_u8 = |p: &mut usize| -> Option<u8> {
            let v = *bytes.get(*p)?;
            *p += 1;
            Some(v)
        };
        let read_i32 = |p: &mut usize| -> Option<i32> {
            let s = bytes.get(*p..*p + 4)?;
            *p += 4;
            Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        };
        let read_u64 = |p: &mut usize| -> Option<u64> {
            let s = bytes.get(*p..*p + 8)?;
            *p += 8;
            Some(u64::from_le_bytes([
                s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
            ]))
        };
        let read_str = |p: &mut usize| -> Option<String> {
            let len_s = bytes.get(*p..*p + 2)?;
            *p += 2;
            let len = u16::from_le_bytes([len_s[0], len_s[1]]) as usize;
            let data = bytes.get(*p..*p + len)?;
            *p += len;
            std::str::from_utf8(data).ok().map(ToOwned::to_owned)
        };

        match read_u8(&mut pos)? {
            0 => Some(Self::HideCandidates),
            1 => {
                let aux = read_str(&mut pos)?;
                let count = read_u8(&mut pos)? as usize;
                let mut candidates = Vec::with_capacity(count);
                for _ in 0..count {
                    candidates.push(read_str(&mut pos)?);
                }
                let selected = read_u8(&mut pos)? as usize;
                let horizontal = read_u8(&mut pos)? != 0;
                let anchor_rect = match read_u8(&mut pos)? {
                    1 => Some([
                        read_i32(&mut pos)?,
                        read_i32(&mut pos)?,
                        read_i32(&mut pos)?,
                        read_i32(&mut pos)?,
                    ]),
                    _ => None,
                };
                Some(Self::ShowCandidates {
                    aux,
                    candidates,
                    selected,
                    horizontal,
                    anchor_rect,
                })
            }
            2 => {
                let is_bengali = read_u8(&mut pos)? != 0;
                let show_osd = read_u8(&mut pos)? != 0;
                let layout_name = read_str(&mut pos)?;
                Some(Self::ModeChanged {
                    is_bengali,
                    layout_name,
                    show_osd,
                })
            }
            3 => Some(Self::CandidateSelected {
                index: read_u8(&mut pos)? as usize,
            }),
            4 => {
                let fg_hwnd = read_u64(&mut pos)? as usize;
                let active = read_u8(&mut pos)? != 0;
                Some(Self::TipFocus { fg_hwnd, active })
            }
            5 => {
                let title = read_str(&mut pos)?;
                let subtitle = read_str(&mut pos)?;
                Some(Self::Toast { title, subtitle })
            }
            _ => None,
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn detect_windows_diagnostics(config: &AppConfig) -> PlatformDiagnostics {
    let tsf_reg = is_windows_tsf_registered();
    let active_ime = match (config.platform.windows.prefer_tsf, tsf_reg) {
        (true, true) => "TSF (Active)".to_string(),
        (true, false) => "Compatibility Hook (TSF Not Registered)".to_string(),
        (false, _) => "Compatibility Hook".to_string(),
    };
    PlatformDiagnostics {
        os_name: "Windows",
        display_server: "Win32 / DWM".to_string(),
        active_ime,
        autostart_enabled: config.platform.windows.start_with_windows,
    }
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub(crate) fn detect_windows_diagnostics(_config: &AppConfig) -> PlatformDiagnostics {
    PlatformDiagnostics::default()
}

#[cfg(target_os = "windows")]
fn resolve_windows_gui_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("lekhani-gui.exe")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("lekhani-gui.exe"))
}

/// Returns `true` when the Windows `lekhani-gui.exe` background service is running.
pub fn is_windows_service_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::OpenMutexW;
        const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
        let name: Vec<u16> = WINDOWS_GUI_MUTEX.encode_utf16().collect();
        unsafe {
            let h = OpenMutexW(SYNCHRONIZE_ACCESS, 0, name.as_ptr());
            if !h.is_null() {
                CloseHandle(h);
                true
            } else {
                false
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Start `lekhani-gui.exe` on Windows if not already running.
pub fn start_windows_service() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if is_windows_service_running() {
            return Ok(());
        }
        let exe = resolve_windows_gui_exe();
        std::process::Command::new(exe)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to start lekhani-gui.exe: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Only supported on Windows".to_string())
    }
}

/// Gracefully stop the running `lekhani-gui.exe` service on Windows.
pub fn stop_windows_service() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
        let ev_name: Vec<u16> = WINDOWS_GUI_EXIT_EVENT.encode_utf16().collect();
        unsafe {
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if ev.is_null() {
                return Err("Lekhani service is not running".to_string());
            }
            let ok = SetEvent(ev) != 0;
            CloseHandle(ev);
            if !ok {
                return Err("Failed to signal Lekhani service exit".to_string());
            }
        }
        for _ in 0..25 {
            if !is_windows_service_running() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Only supported on Windows".to_string())
    }
}

/// Returns `true` if Windows Run-key startup entry for `Lekhani` is present.
pub fn is_windows_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        };
        unsafe {
            let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
                .encode_utf16()
                .collect();
            let value_name: Vec<u16> = "Lekhani\0".encode_utf16().collect();
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
                == ERROR_SUCCESS
            {
                let mut data_type = 0;
                let mut data_len = 0;
                let res = RegQueryValueExW(
                    hkey,
                    value_name.as_ptr(),
                    std::ptr::null_mut(),
                    &mut data_type,
                    std::ptr::null_mut(),
                    &mut data_len,
                );
                RegCloseKey(hkey);
                res == ERROR_SUCCESS && data_len > 0
            } else {
                false
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Enable or disable `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Lekhani` pointing to `lekhani-gui.exe`.
pub fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            KEY_WRITE, REG_SZ,
        };
        unsafe {
            let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
                .encode_utf16()
                .collect();
            let value_name: Vec<u16> = "Lekhani\0".encode_utf16().collect();
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey)
                != ERROR_SUCCESS
            {
                return Err("Could not open Windows startup registry key".to_string());
            }
            let res = if enabled {
                let exe = resolve_windows_gui_exe();
                let path_str = format!("\"{}\" --tray\0", exe.to_string_lossy());
                let path_utf16: Vec<u16> = path_str.encode_utf16().collect();
                if RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    path_utf16.as_ptr() as *const u8,
                    (path_utf16.len() * 2) as u32,
                ) == ERROR_SUCCESS
                {
                    Ok(())
                } else {
                    Err("Failed to write Windows startup entry".to_string())
                }
            } else {
                let _ = RegDeleteValueW(hkey, value_name.as_ptr());
                Ok(())
            };
            RegCloseKey(hkey);
            res
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn read_reg_sz(root: windows_sys::Win32::System::Registry::HKEY, subkey: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, KEY_READ, REG_EXPAND_SZ, REG_SZ,
    };
    let subkey_w: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes: u32 = (buf.len() * 2) as u32;
        let mut ty: u32 = 0;
        let res = RegQueryValueExW(
            hkey,
            std::ptr::null(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut bytes,
        );
        RegCloseKey(hkey);
        if res != 0 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
            return None;
        }
        let count = (bytes as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..count]);
        Some(s.trim_end_matches('\0').to_string())
    }
}

#[cfg(target_os = "windows")]
fn reg_key_exists(root: windows_sys::Win32::System::Registry::HKEY, subkey: &str) -> bool {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, KEY_READ};
    let subkey_w: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
            RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

/// Returns `true` when `lekhani_tsf.dll` COM server and Windows CTF Bengali profile are registered.
pub fn is_windows_tsf_registered() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        };
        let clsid_hkcr = format!("CLSID\\{WINDOWS_TSF_CLSID_STR}\\InprocServer32");
        let clsid_hkcu =
            format!("Software\\Classes\\CLSID\\{WINDOWS_TSF_CLSID_STR}\\InprocServer32");
        let dll_path = read_reg_sz(HKEY_CLASSES_ROOT, &clsid_hkcr)
            .or_else(|| read_reg_sz(HKEY_CURRENT_USER, &clsid_hkcu));
        let Some(path) = dll_path else {
            return false;
        };
        if !std::path::Path::new(&path).exists() {
            return false;
        }
        let profile_subkey = format!(
            "SOFTWARE\\Microsoft\\CTF\\TIP\\{WINDOWS_TSF_CLSID_STR}\\LanguageProfile\\0x00000845\\{WINDOWS_TSF_PROFILE_GUID_STR}"
        );
        reg_key_exists(HKEY_LOCAL_MACHINE, &profile_subkey)
            || reg_key_exists(HKEY_CURRENT_USER, &profile_subkey)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Ensures the current logged-in user's `HKCU` profile has `Enable=1` and is listed via
/// `InstallLayoutOrTip`. Needed when an admin-elevated installer registered TSF under a
/// different admin account's `HKCU`.
pub fn ensure_user_tsf_profile_enabled() {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{FreeLibrary, ERROR_SUCCESS};
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            REG_DWORD,
        };
        let subkey = format!(
            "SOFTWARE\\Microsoft\\CTF\\TIP\\{WINDOWS_TSF_CLSID_STR}\\LanguageProfile\\0x00000845\\{WINDOWS_TSF_PROFILE_GUID_STR}"
        );
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let val_w: Vec<u16> = "Enable\0".encode_utf16().collect();
        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegCreateKeyW(HKEY_CURRENT_USER, subkey_w.as_ptr(), &mut hkey) != ERROR_SUCCESS {
                return;
            }
            let mut data: u32 = 0;
            let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
            let mut reg_type: u32 = 0;
            let already_enabled = RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null(),
                &mut reg_type,
                (&mut data as *mut u32) as *mut u8,
                &mut data_len,
            ) == ERROR_SUCCESS
                && data == 1;
            if already_enabled {
                RegCloseKey(hkey);
                return;
            }
            let one: u32 = 1;
            let _ = RegSetValueExW(
                hkey,
                val_w.as_ptr(),
                0,
                REG_DWORD,
                (&one as *const u32) as *const u8,
                std::mem::size_of::<u32>() as u32,
            );
            RegCloseKey(hkey);

            let lib_name: Vec<u16> = "input.dll\0".encode_utf16().collect();
            let lib = LoadLibraryW(lib_name.as_ptr());
            if !lib.is_null() {
                if let Some(proc_ptr) =
                    GetProcAddress(lib, c"InstallLayoutOrTip".as_ptr() as *const u8)
                {
                    type InstallLayoutOrTipFn = unsafe extern "system" fn(*const u16, u32) -> i32;
                    let func: InstallLayoutOrTipFn = std::mem::transmute(proc_ptr);
                    let tip_id =
                        format!("0845:{WINDOWS_TSF_CLSID_STR}{WINDOWS_TSF_PROFILE_GUID_STR}\0");
                    let tip_w: Vec<u16> = tip_id.encode_utf16().collect();
                    let _ = func(tip_w.as_ptr(), 0);
                }
                FreeLibrary(lib);
            }
        }
    }
}

fn settings_tab_request_path() -> PathBuf {
    if let Some(p) = ProjectDirs::from("io.github", "lekhani", APP_PROJECT_NAME) {
        let dir = p.data_dir().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        dir.join("settings_tab.req")
    } else {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".to_string());
        PathBuf::from(base).join("Lekhani").join("settings_tab.req")
    }
}

/// Write a pending tab navigation request for an already-running Settings window.
pub fn write_settings_tab_request(tab: Option<&str>) {
    let path = settings_tab_request_path();
    let payload = tab.unwrap_or("").trim();
    let _ = std::fs::write(path, payload);
}

/// Consume and clear a pending tab navigation request if present.
pub fn take_settings_tab_request() -> Option<String> {
    let path = settings_tab_request_path();
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Check Windows' "Let me use a different input method for each app window" setting
/// via the official `SPI_GETTHREADLOCALINPUTSETTINGS` (`0x104E`) Win32 API.
pub fn is_windows_per_app_input_method_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
        const SPI_GETTHREADLOCALINPUTSETTINGS: u32 = 0x104E;
        let mut enabled: i32 = 0;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETTHREADLOCALINPUTSETTINGS,
                0,
                &mut enabled as *mut i32 as *mut std::ffi::c_void,
                0,
            )
        };
        ok != 0 && enabled != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Open Windows Typing / Advanced Keyboard Settings where users can toggle
/// per-app input language switching.
pub fn open_windows_keyboard_settings() {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:typing")
            .spawn();
    }
}
