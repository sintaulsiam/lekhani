//! Native Windows Global Low-Level Keyboard Hook & Text Injection Engine
//! Emulates the classic Avro Keyboard system-hook architecture for universal Windows compatibility.

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, GetKeyboardLayoutList, GetKeyboardState,
    RegisterHotKey, SendInput, ToUnicodeEx, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_BACK,
    VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F12, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LWIN,
    VK_MENU, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA,
    VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    PostMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_HOTKEY, WM_INPUTLANGCHANGEREQUEST, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_USER,
};

use crate::win_candidate::CandidateWindow;
use crate::win_osd::OsdWindow;
use crate::win_tray::WindowsTray;
use lekhani_core::{ActiveLayoutType, KeycodeMapper, MODIFIER_ALT_GR, MODIFIER_SHIFT};
use lekhani_settings::{ConfigManager, LayoutManager};

static BENGALI_ACTIVE: AtomicBool = AtomicBool::new(false);
static HOOK_RUNNING: AtomicBool = AtomicBool::new(false);
static PURE_TSF_RUNNING: AtomicBool = AtomicBool::new(false);
static PURE_TSF_THREAD_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static TSF_ACTIVE_HWND: AtomicUsize = AtomicUsize::new(0);
static LAST_EXTERNAL_HWND: AtomicUsize = AtomicUsize::new(0);
static LAST_OS_SWITCH_REQUEST_MS: AtomicU64 = AtomicU64::new(0);
static PREFER_TSF: AtomicBool = AtomicBool::new(true);
// 0 = F12, 1 = Ctrl+Space, 2 = Shift+Space, 3 = Right Alt / AltGr
static TOGGLE_KEY_MODE: AtomicU8 = AtomicU8::new(0);

const WM_LEKHANI_REBIND_HOTKEYS: u32 = WM_USER + 77;
const HOTKEY_ID_TOGGLE: i32 = 1;
const HOTKEY_ID_CYCLE_CTRL: i32 = 2;
const HOTKEY_ID_CYCLE_SHIFT: i32 = 3;
const HOTKEY_ID_TOGGLE_ALT: i32 = 4;

pub fn is_hook_running() -> bool {
    HOOK_RUNNING.load(Ordering::SeqCst)
}

/// Commit candidate `idx` (0..5) inside the active TSF composition by sending synthetic `Ctrl+(1+idx)`.
pub fn send_tsf_candidate_pick(idx: usize) {
    if idx < 5 {
        inject_vk_tap(0x31 + idx as u16, true);
    }
}

#[inline]
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn find_hkl(want_bengali: bool) -> isize {
    unsafe {
        let count = GetKeyboardLayoutList(0, std::ptr::null_mut());
        if count <= 0 {
            return if want_bengali {
                0x0845_0845
            } else {
                0x0409_0409
            };
        }
        let mut hkls = vec![std::ptr::null_mut(); count as usize];
        let got = GetKeyboardLayoutList(count, hkls.as_mut_ptr());
        let mut fallback: isize = 0;
        for hkl in hkls.into_iter().take(got.max(0) as usize) {
            let val = hkl as isize;
            let lang = (val as usize) & 0xFFFF;
            if want_bengali {
                if lang == 0x0845 {
                    return val;
                }
            } else {
                if lang == 0x0409 {
                    return val;
                }
                if lang != 0x0845 && fallback == 0 {
                    fallback = val;
                }
            }
        }
        if fallback != 0 {
            fallback
        } else if want_bengali {
            0
        } else {
            0x0409_0409
        }
    }
}

/// Ask Windows to switch the active OS input language between English and Lekhani (Bangla - BD)
/// using the same `ITfInputProcessorProfileMgr::ActivateProfile` API that `Win+Space` uses,
/// falling back to `WM_INPUTLANGCHANGEREQUEST` on the foreground window if COM activation fails.
pub fn request_os_input_language(want_bengali: bool) -> bool {
    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }
    impl Guid {
        const fn from_u128(v: u128) -> Self {
            Self {
                data1: (v >> 96) as u32,
                data2: (v >> 80) as u16,
                data3: (v >> 64) as u16,
                data4: (v as u64).to_be_bytes(),
            }
        }
    }
    #[repr(C)]
    struct IUnknownVtbl {
        _qi: usize,
        _add_ref: usize,
        release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
    }
    #[repr(C)]
    struct ProfileMgrVtbl {
        parent: IUnknownVtbl,
        activate_profile: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            u32,
            u16,
            *const Guid,
            *const Guid,
            isize,
            u32,
        ) -> i32,
    }
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut std::ffi::c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut std::ffi::c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut std::ffi::c_void,
        ) -> i32;
    }

    const S_OK: i32 = 0;
    const S_FALSE: i32 = 1;
    const COINIT_APARTMENTTHREADED: u32 = 2;
    const CLSCTX_INPROC_SERVER: u32 = 1;
    const TF_PROFILETYPE_INPUTPROCESSOR: u32 = 1;
    const TF_PROFILETYPE_KEYBOARDLAYOUT: u32 = 2;
    const TF_IPPMF_FORPROCESS: u32 = 0x1000_0000;
    const TF_IPPMF_FORSESSION: u32 = 0x2000_0000;
    let scope_flag = if lekhani_settings::is_windows_per_app_input_method_enabled() {
        TF_IPPMF_FORPROCESS
    } else {
        TF_IPPMF_FORSESSION
    };
    const LANGID_BENGALI_BD: u16 = 0x0845;
    const CLSID_TF_PROFILES: Guid = Guid::from_u128(0x33c53a50_f456_4884_b049_85fd643ecfed);
    const IID_ITF_PROFILE_MGR: Guid = Guid::from_u128(0x71c6e74c_0f28_11d8_a82a_00065b84435c);
    #[cfg(not(debug_assertions))]
    const CLSID_LEKHANI_TIP: Guid = Guid::from_u128(0x7c149b90_d82a_4d7f_8bc2_d9a3e4e81a25);
    #[cfg(debug_assertions)]
    const CLSID_LEKHANI_TIP: Guid = Guid::from_u128(0x7c149b91_d82a_4d7f_8bc2_d9a3e4e81a25);
    #[cfg(not(debug_assertions))]
    const GUID_LEKHANI_PROFILE: Guid = Guid::from_u128(0x9b24d980_a4d2_475c_9a81_a6b4628df801);
    #[cfg(debug_assertions)]
    const GUID_LEKHANI_PROFILE: Guid = Guid::from_u128(0x9b24d981_a4d2_475c_9a81_a6b4628df801);
    const GUID_ZERO: Guid = Guid::from_u128(0);

    let target_hkl = find_hkl(want_bengali);
    let target_hwnd = unsafe {
        let fg = GetForegroundWindow();
        if is_external_hwnd(fg) {
            LAST_EXTERNAL_HWND.store(fg as usize, Ordering::Relaxed);
            fg
        } else {
            LAST_EXTERNAL_HWND.load(Ordering::Relaxed) as windows_sys::Win32::Foundation::HWND
        }
    };
    LAST_OS_SWITCH_REQUEST_MS.store(now_ms(), Ordering::Relaxed);

    let mut switched = false;
    unsafe {
        let hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let need_uninit = hr_init == S_OK || hr_init == S_FALSE;
        let mut mgr: *mut std::ffi::c_void = std::ptr::null_mut();
        if CoCreateInstance(
            &CLSID_TF_PROFILES,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITF_PROFILE_MGR,
            &mut mgr,
        ) == S_OK
            && !mgr.is_null()
        {
            let vtbl = *(mgr as *const *const ProfileMgrVtbl);
            let hr = if want_bengali {
                ((*vtbl).activate_profile)(
                    mgr,
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_BENGALI_BD,
                    &CLSID_LEKHANI_TIP,
                    &GUID_LEKHANI_PROFILE,
                    0,
                    scope_flag,
                )
            } else {
                let en_hkl = if target_hkl != 0 {
                    target_hkl
                } else {
                    0x0409_0409
                };
                let en_lang = ((en_hkl as usize) & 0xFFFF) as u16;
                ((*vtbl).activate_profile)(
                    mgr,
                    TF_PROFILETYPE_KEYBOARDLAYOUT,
                    en_lang,
                    &GUID_ZERO,
                    &GUID_ZERO,
                    en_hkl,
                    scope_flag,
                )
            };
            ((*vtbl).parent.release)(mgr);
            if hr == S_OK {
                switched = true;
            }
        }
        if need_uninit {
            CoUninitialize();
        }

        // Notify the focused child control (e.g. Word's `_WwG` pane) when available,
        // falling back to the top-level window. Some apps ignore WM_INPUTLANGCHANGEREQUEST
        // sent only to the frame window.
        if !target_hwnd.is_null() && target_hkl != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetGUIThreadInfo, GUITHREADINFO};
            let fg_tid = GetWindowThreadProcessId(target_hwnd, std::ptr::null_mut());
            let mut gti: GUITHREADINFO = std::mem::zeroed();
            gti.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            let focus_hwnd = if fg_tid != 0
                && GetGUIThreadInfo(fg_tid, &mut gti) != 0
                && !gti.hwndFocus.is_null()
            {
                gti.hwndFocus
            } else {
                target_hwnd
            };
            let posted = PostMessageW(focus_hwnd, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl) != 0;
            if focus_hwnd != target_hwnd {
                let _ = PostMessageW(target_hwnd, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl);
            }
            switched = switched || posted;
        }
    }
    switched
}

/// Sync the Topbar/Tray/internal mode immediately from the foreground app's real Windows HKL.
pub fn sync_mode_from_os_hkl() {
    if !PREFER_TSF.load(Ordering::Relaxed) {
        return;
    }
    // Brief grace window after we ourselves requested an async OS language switch.
    let last_req = LAST_OS_SWITCH_REQUEST_MS.load(Ordering::Relaxed);
    if last_req != 0 && now_ms().saturating_sub(last_req) < 150 {
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    if !is_external_hwnd(fg) {
        return;
    }
    LAST_EXTERNAL_HWND.store(fg as usize, Ordering::Relaxed);
    let os_bengali = unsafe {
        let tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let hkl = GetKeyboardLayout(tid) as usize;
        (hkl & 0xFFFF) == 0x0845
    };
    if os_bengali == BENGALI_ACTIVE.load(Ordering::SeqCst) {
        return;
    }
    BENGALI_ACTIVE.store(os_bengali, Ordering::SeqCst);
    let mut layout_name = String::new();
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            state.reset();
            layout_name = state.active_layout_name.clone();
            if let Some(ref tray) = state.tray {
                tray.set_bengali_active(os_bengali, &layout_name);
            }
        }
    }
    if let Ok(guard) = MODE_CALLBACK.lock() {
        if let Some(ref cb) = *guard {
            cb(os_bengali, &layout_name);
        }
    }
}

pub fn set_tsf_active_hwnd(hwnd: usize) {
    TSF_ACTIVE_HWND.store(hwnd, Ordering::Relaxed);
}

pub fn clear_tsf_active_hwnd_if_not_foreground() {
    let cur = TSF_ACTIVE_HWND.load(Ordering::Relaxed);
    if cur == 0 {
        return;
    }
    let fg = unsafe { GetForegroundWindow() as usize };
    if fg == 0 || fg == cur {
        TSF_ACTIVE_HWND.store(0, Ordering::Relaxed);
    }
}

fn is_live_tsf_foreground() -> bool {
    if !PREFER_TSF.load(Ordering::Relaxed) {
        return false;
    }
    let tsf_hwnd = TSF_ACTIVE_HWND.load(Ordering::Relaxed);
    if tsf_hwnd == 0 {
        return false;
    }
    unsafe { GetForegroundWindow() as usize == tsf_hwnd }
}

fn encode_toggle_key(s: &str) -> u8 {
    if s.eq_ignore_ascii_case("Ctrl+Space") {
        1
    } else if s.eq_ignore_ascii_case("Shift+Space") {
        2
    } else if s.eq_ignore_ascii_case("Right Alt") || s.eq_ignore_ascii_case("AltGr") {
        3
    } else {
        0
    }
}

/// Custom extra-info marker to distinguish Lekhani's synthetic keystrokes ('LEKH' in ASCII)
pub const LEKHANI_EXTRA_INFO: usize = 0x4C454B48;

pub type ModeChangeCallback = Arc<dyn Fn(bool, &str) + Send + Sync>;
static MODE_CALLBACK: Mutex<Option<ModeChangeCallback>> = Mutex::new(None);

pub fn set_mode_change_callback(cb: ModeChangeCallback) {
    *MODE_CALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = Some(cb);
}

struct HookState {
    session: lekhani_core::InputSession,
    mapper: KeycodeMapper,
    uncommitted_units: usize,
    uncommitted_graphemes: usize,
    tray: Option<Arc<WindowsTray>>,
    active_layout_name: String,
    layout_mgr: LayoutManager,
    candidate_win: Option<CandidateWindow>,
    osd_win: Option<OsdWindow>,
    config_mgr: ConfigManager,
    commit_counter: usize,
    window_modes: std::collections::HashMap<usize, bool>,
    recent_clause: String,
    lightweight: bool,
}

fn is_external_hwnd(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    if hwnd == 0 as _ {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid != 0 && pid != std::process::id()
}

fn is_grapheme_backspace_foreground() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    unsafe {
        let fg = GetForegroundWindow();
        if fg == 0 as _ {
            return false;
        }
        let mut buf = [0u16; 64];
        let len = GetClassNameW(fg, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return false;
        }
        let cls = String::from_utf16_lossy(&buf[..len as usize]);
        // winit-based GPU apps (iced, egui, etc.) and Flutter delete whole Unicode grapheme clusters on Backspace.
        cls == "Window Class" || cls.to_ascii_uppercase().starts_with("FLUTTER")
    }
}

fn count_graphemes(text: &str) -> usize {
    unicode_segmentation::UnicodeSegmentation::graphemes(text, true).count()
}

impl HookState {
    fn new(initial_layout: String) -> Self {
        let config_mgr = ConfigManager::new();
        let mut layout_mgr = LayoutManager::new();

        let system_dir = ConfigManager::get_system_layout_dir();
        let user_dir = config_mgr.get_user_layout_dir();
        layout_mgr.discover_layouts(&system_dir, &user_dir);

        let session =
            lekhani_settings::init_session_from_config(&config_mgr, &layout_mgr, &initial_layout);
        let dark = config_mgr.config.ui.dark_mode;
        crate::win_candidate::set_dark_mode(dark);
        crate::win_osd::set_dark_mode(dark);
        TOGGLE_KEY_MODE.store(
            encode_toggle_key(&config_mgr.config.general.toggle_key),
            Ordering::Relaxed,
        );
        PREFER_TSF.store(
            config_mgr.config.platform.windows.prefer_tsf
                && lekhani_settings::is_windows_tsf_registered(),
            Ordering::Relaxed,
        );

        Self {
            session,
            mapper: KeycodeMapper::new(),
            uncommitted_units: 0,
            uncommitted_graphemes: 0,
            tray: None,
            active_layout_name: initial_layout,
            layout_mgr,
            candidate_win: None,
            osd_win: None,
            config_mgr,
            commit_counter: 0,
            window_modes: std::collections::HashMap::new(),
            recent_clause: String::new(),
            lightweight: false,
        }
    }

    /// Lightweight shell state for pure TSF mode: avoids loading the redundant
    /// AI/dictionary stack because `lekhani_tsf.dll` owns all composition and ranking.
    fn new_lightweight(initial_layout: String) -> Self {
        let config_mgr = ConfigManager::new();
        let mut layout_mgr = LayoutManager::new();

        let system_dir = ConfigManager::get_system_layout_dir();
        let user_dir = config_mgr.get_user_layout_dir();
        layout_mgr.discover_layouts(&system_dir, &user_dir);

        let dark = config_mgr.config.ui.dark_mode;
        crate::win_candidate::set_dark_mode(dark);
        crate::win_osd::set_dark_mode(dark);
        TOGGLE_KEY_MODE.store(
            encode_toggle_key(&config_mgr.config.general.toggle_key),
            Ordering::Relaxed,
        );
        PREFER_TSF.store(
            config_mgr.config.platform.windows.prefer_tsf
                && lekhani_settings::is_windows_tsf_registered(),
            Ordering::Relaxed,
        );

        Self {
            session: lekhani_core::InputSession::new(),
            mapper: KeycodeMapper::new(),
            uncommitted_units: 0,
            uncommitted_graphemes: 0,
            tray: None,
            active_layout_name: initial_layout,
            layout_mgr,
            candidate_win: None,
            osd_win: None,
            config_mgr,
            commit_counter: 0,
            window_modes: std::collections::HashMap::new(),
            recent_clause: String::new(),
            lightweight: true,
        }
    }

    fn on_commit(&mut self) {
        self.commit_counter += 1;
        if self.commit_counter.is_multiple_of(5) {
            self.flush_learned();
        }
    }

    fn flush_learned(&self) {
        if self.lightweight {
            return;
        }
        lekhani_settings::flush_learned_async(&self.session, &self.config_mgr);
    }

    fn clear_uncommitted(&mut self) {
        self.uncommitted_units = 0;
        self.uncommitted_graphemes = 0;
    }

    fn backspace_count(&self) -> usize {
        if is_grapheme_backspace_foreground() {
            self.uncommitted_graphemes
        } else {
            self.uncommitted_units
        }
    }

    fn backspace_uncommitted(&mut self) {
        inject_backspaces(self.backspace_count());
        self.clear_uncommitted();
    }

    fn replace_preedit(&mut self, text: &str) {
        self.uncommitted_units = replace_preedit_atomic(self.backspace_count(), text);
        self.uncommitted_graphemes = count_graphemes(text);
    }

    fn reset(&mut self) {
        self.flush_learned();
        self.session.clear_context();
        self.clear_uncommitted();
        if let Some(ref win) = self.candidate_win {
            win.hide();
        }
    }

    fn update_candidate_window(
        &self,
        aux_text: &str,
        candidates: &[String],
        selected_index: usize,
    ) {
        if let Some(ref win) = self.candidate_win {
            if !self.config_mgr.config.ui.show_candidates {
                win.hide();
                return;
            }
            win.update(
                aux_text,
                candidates,
                selected_index,
                self.config_mgr.config.ui.horizontal_candidates,
            );
        }
    }

    fn set_layout(&mut self, layout_name: &str) {
        if let Some(info) = self.layout_mgr.get_layout(layout_name) {
            if let Some(val) = self.layout_mgr.load_layout_json(layout_name) {
                let l_type = if info.layout_type == "fixed" {
                    ActiveLayoutType::Fixed
                } else {
                    ActiveLayoutType::Phonetic
                };
                self.session.set_layout(l_type, &val);
                self.active_layout_name = layout_name.to_string();
                self.config_mgr.config.general.active_layout = layout_name.to_string();
                self.config_mgr.config.apply_to_session(&mut self.session);
                self.reset();
            }
        }
    }

    fn cycle_layout(&mut self) -> String {
        // Automatically commit any in-flight composing word before cycling
        if self.uncommitted_units > 0 {
            let sel = self.session.get_selected_index();
            if let Some(committed) =
                lekhani_settings::commit_with_bigram_memory(&mut self.session, sel)
            {
                self.on_commit();
                self.replace_preedit(&committed);
                self.clear_uncommitted();
            }
        }
        if let Some(next_name) = self.layout_mgr.get_next_layout(&self.active_layout_name) {
            self.set_layout(&next_name);
            self.config_mgr.config.general.active_layout = next_name.clone();
            self.config_mgr.save();
            next_name
        } else {
            self.active_layout_name.clone()
        }
    }
}

static HOOK_STATE: Mutex<Option<HookState>> = Mutex::new(None);
static HOOK_HANDLE: Mutex<Option<usize>> = Mutex::new(None);
static MOUSE_HOOK_HANDLE: Mutex<Option<usize>> = Mutex::new(None);

pub fn is_bengali_active() -> bool {
    BENGALI_ACTIVE.load(Ordering::SeqCst)
}

pub fn set_bengali_mode_external(active: bool, layout_name: &str) {
    let changed = BENGALI_ACTIVE.swap(active, Ordering::SeqCst) != active;
    if changed {
        LAST_OS_SWITCH_REQUEST_MS.store(now_ms(), Ordering::Relaxed);
    }
    if !HOOK_RUNNING.load(Ordering::SeqCst) {
        if let Ok(guard) = MODE_CALLBACK.lock() {
            if let Some(ref cb) = *guard {
                cb(active, layout_name);
            }
        }
    }
}

pub fn toggle_bengali_mode() {
    let new_state = !BENGALI_ACTIVE.load(Ordering::SeqCst);
    set_bengali_mode(new_state);
}

pub fn set_bengali_mode(active: bool) {
    BENGALI_ACTIVE.store(active, Ordering::SeqCst);
    if PREFER_TSF.load(Ordering::Relaxed) {
        let _ = request_os_input_language(active);
    }
    let _ = lekhani_settings::write_shared_ime_state(
        Some(active),
        false,
        lekhani_settings::SHARED_STATE_SOURCE_GUI,
    );

    let mut layout_name = String::new();
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            if state.config_mgr.check_and_reload() {
                let cfg = state.config_mgr.config.clone();
                cfg.apply_to_session(&mut state.session);
                let current_layout = cfg.general.active_layout.clone();
                if current_layout != state.active_layout_name {
                    state.set_layout(&current_layout);
                }
            }
            state.reset();
            if !PREFER_TSF.load(Ordering::Relaxed) {
                let fg = unsafe { GetForegroundWindow() };
                if is_external_hwnd(fg) {
                    state.window_modes.insert(fg as usize, active);
                }
            }
            layout_name = state.active_layout_name.clone();
            let show_osd = state.config_mgr.config.general.show_osd;
            if let Some(ref tray) = state.tray {
                tray.set_bengali_active(active, &layout_name);
            }
            if show_osd {
                if let Some(ref osd) = state.osd_win {
                    if active {
                        osd.show("বাংলা", &format!("Lekhani • {}", layout_name), true);
                    } else {
                        osd.show("English", "Standard Typing Mode", false);
                    }
                }
            }
        }
    }

    if let Ok(guard) = MODE_CALLBACK.lock() {
        if let Some(ref cb) = *guard {
            cb(active, &layout_name);
        }
    }
}

pub fn update_active_layout(name: &str) {
    let active = BENGALI_ACTIVE.load(Ordering::SeqCst);
    let _ = lekhani_settings::write_shared_ime_state(
        Some(active),
        true,
        lekhani_settings::SHARED_STATE_SOURCE_GUI,
    );
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            state.set_layout(name);
            if let Some(ref tray) = state.tray {
                tray.set_bengali_active(active, name);
            }
            if state.config_mgr.config.general.show_osd && active {
                if let Some(ref osd) = state.osd_win {
                    osd.show("বাংলা", &format!("Lekhani • {}", name), true);
                }
            }
        }
    }
    if let Ok(guard) = MODE_CALLBACK.lock() {
        if let Some(ref cb) = *guard {
            cb(active, name);
        }
    }
}

/// Cycle to the next installed keyboard layout in sequence, activating Bengali mode if inactive.
pub fn cycle_layout() -> Option<String> {
    let mut next_layout = None;
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            let next_name = state.cycle_layout();
            next_layout = Some(next_name.clone());
            BENGALI_ACTIVE.store(true, Ordering::SeqCst);
            if let Some(ref tray) = state.tray {
                tray.set_bengali_active(true, &next_name);
            }
            if state.config_mgr.config.general.show_osd {
                if let Some(ref osd) = state.osd_win {
                    osd.show("বাংলা", &format!("Lekhani • {}", next_name), true);
                }
            }
        }
    }

    if let Some(ref layout) = next_layout {
        let _ = lekhani_settings::write_shared_ime_state(
            Some(true),
            true,
            lekhani_settings::SHARED_STATE_SOURCE_GUI,
        );
        if PREFER_TSF.load(Ordering::Relaxed) {
            let _ = request_os_input_language(true);
        }
        if let Ok(guard) = MODE_CALLBACK.lock() {
            if let Some(ref cb) = *guard {
                cb(true, layout);
            }
        }
    }

    next_layout
}

pub fn reload_config() {
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            state.config_mgr.load();
            state.config_mgr.config.apply_to_session(&mut state.session);
            let dark = state.config_mgr.config.ui.dark_mode;
            crate::win_candidate::set_dark_mode(dark);
            if !state.config_mgr.config.ui.show_candidates {
                if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
            }
            crate::win_osd::set_dark_mode(dark);
            TOGGLE_KEY_MODE.store(
                encode_toggle_key(&state.config_mgr.config.general.toggle_key),
                Ordering::Relaxed,
            );
            PREFER_TSF.store(
                state.config_mgr.config.platform.windows.prefer_tsf
                    && lekhani_settings::is_windows_tsf_registered(),
                Ordering::Relaxed,
            );
            tracing::info!(
                "HookState reloaded configuration: toggle_key = {}",
                state.config_mgr.config.general.toggle_key
            );
        }
    }
    let tid = PURE_TSF_THREAD_ID.load(Ordering::Relaxed);
    if PURE_TSF_RUNNING.load(Ordering::Relaxed) && tid != 0 {
        unsafe {
            PostThreadMessageW(tid, WM_LEKHANI_REBIND_HOTKEYS, 0, 0);
        }
    }
}

unsafe fn unregister_tsf_hotkeys() {
    UnregisterHotKey(0 as _, HOTKEY_ID_TOGGLE);
    UnregisterHotKey(0 as _, HOTKEY_ID_TOGGLE_ALT);
    UnregisterHotKey(0 as _, HOTKEY_ID_CYCLE_CTRL);
    UnregisterHotKey(0 as _, HOTKEY_ID_CYCLE_SHIFT);
}

unsafe fn register_tsf_hotkeys(mode: u8) {
    unregister_tsf_hotkeys();
    // Bind only the configured toggle_key (zero WH_KEYBOARD_LL hook!).
    match mode {
        1 => {
            let _ = RegisterHotKey(
                0 as _,
                HOTKEY_ID_TOGGLE,
                MOD_CONTROL | MOD_NOREPEAT,
                VK_SPACE as u32,
            );
        }
        2 => {
            let _ = RegisterHotKey(
                0 as _,
                HOTKEY_ID_TOGGLE,
                MOD_SHIFT | MOD_NOREPEAT,
                VK_SPACE as u32,
            );
        }
        3 => {
            // Right Alt / AltGr is handled by the active TSF TIP directly;
            // RegisterHotKey does not support a standalone modifier key.
        }
        _ => {
            let _ = RegisterHotKey(0 as _, HOTKEY_ID_TOGGLE, MOD_NOREPEAT, VK_F12 as u32);
        }
    }
    let _ = RegisterHotKey(
        0 as _,
        HOTKEY_ID_CYCLE_CTRL,
        MOD_CONTROL | MOD_NOREPEAT,
        VK_F12 as u32,
    );
    let _ = RegisterHotKey(
        0 as _,
        HOTKEY_ID_CYCLE_SHIFT,
        MOD_SHIFT | MOD_NOREPEAT,
        VK_F12 as u32,
    );
}

/// Pure TSF shell mode: zero `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks.
/// Uses `RegisterHotKey` for global toggle/layout hotkeys and `EVENT_SYSTEM_FOREGROUND`
/// for instant OS HKL sync, so Windows `Win+Space` / TSF is the single typing owner.
pub fn spawn_pure_tsf_shell(initial_layout: String, tray: Option<Arc<WindowsTray>>) {
    if PURE_TSF_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    HOOK_RUNNING.store(false, Ordering::SeqCst);
    PREFER_TSF.store(true, Ordering::Relaxed);
    let cand_win = CandidateWindow::ensure_global();
    let osd_win = OsdWindow::ensure_global();
    {
        let mut state = HookState::new_lightweight(initial_layout);
        TOGGLE_KEY_MODE.store(
            encode_toggle_key(&state.config_mgr.config.general.toggle_key),
            Ordering::Relaxed,
        );
        state.tray = tray;
        state.candidate_win = cand_win;
        state.osd_win = osd_win;
        let mut guard = HOOK_STATE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(state);
    }

    std::thread::spawn(|| unsafe {
        extern "system" {
            fn GetCurrentThreadId() -> u32;
        }
        let tid = GetCurrentThreadId();
        PURE_TSF_THREAD_ID.store(tid, Ordering::Relaxed);

        let focus_hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            0 as _,
            Some(win_event_foreground_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );

        register_tsf_hotkeys(TOGGLE_KEY_MODE.load(Ordering::Relaxed));
        sync_mode_from_os_hkl();
        tracing::info!("Pure TSF shell mode active (no low-level keyboard/mouse hooks)");

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
            match msg.message {
                WM_HOTKEY => match msg.wParam as i32 {
                    HOTKEY_ID_TOGGLE | HOTKEY_ID_TOGGLE_ALT => {
                        toggle_bengali_mode();
                    }
                    HOTKEY_ID_CYCLE_CTRL | HOTKEY_ID_CYCLE_SHIFT => {
                        cycle_layout();
                    }
                    _ => {}
                },
                WM_LEKHANI_REBIND_HOTKEYS => {
                    register_tsf_hotkeys(TOGGLE_KEY_MODE.load(Ordering::Relaxed));
                }
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }

        unregister_tsf_hotkeys();
        if focus_hook != 0 as _ {
            UnhookWinEvent(focus_hook);
        }
        PURE_TSF_THREAD_ID.store(0, Ordering::Relaxed);
        PURE_TSF_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn flush_and_shutdown() {
    let was_running = HOOK_RUNNING.swap(false, Ordering::SeqCst);
    let was_pure_tsf = PURE_TSF_RUNNING.swap(false, Ordering::SeqCst);
    if was_pure_tsf {
        let tid = PURE_TSF_THREAD_ID.swap(0, Ordering::Relaxed);
        if tid != 0 {
            unsafe {
                // WM_QUIT = 0x0012
                PostThreadMessageW(tid, 0x0012, 0, 0);
            }
        }
    }
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            state.flush_learned();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
            if let Some(ref osd) = state.osd_win {
                osd.hide();
            }
        }
        *guard = None;
    }
    if was_running {
        unsafe {
            if let Some(h) = HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()).take() {
                UnhookWindowsHookEx(h as HHOOK);
            }
            if let Some(mh) = MOUSE_HOOK_HANDLE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
            {
                UnhookWindowsHookEx(mh as HHOOK);
            }
        }
    }
}

fn inject_vk_tap(vk: u16, with_ctrl: bool) {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(4);
    let push_key = |v: &mut Vec<INPUT>, key: u16, flags: u32| {
        v.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: LEKHANI_EXTRA_INFO,
                },
            },
        });
    };
    if with_ctrl {
        // Use VK_LCONTROL so GetKeyState(VK_LCONTROL) in TSF's read_key_mods() sees Ctrl held.
        push_key(&mut inputs, VK_LCONTROL, 0);
    }
    push_key(&mut inputs, vk, 0);
    push_key(&mut inputs, vk, KEYEVENTF_KEYUP);
    if with_ctrl {
        push_key(&mut inputs, VK_LCONTROL, KEYEVENTF_KEYUP);
    }
    unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

/// Commit candidate by explicit index (e.g. from mouse click or shortcut)
pub fn commit_candidate_by_index(idx: usize) {
    if is_live_tsf_foreground() {
        if idx < 5 {
            // Forward click selection to active TSF TIP via Ctrl+(1..5)
            inject_vk_tap(0x31 + idx as u16, true);
        }
        return;
    }
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            let candidates = state.session.get_candidates();
            if idx < candidates.len() {
                if let Some(committed) =
                    lekhani_settings::commit_with_bigram_memory(&mut state.session, idx)
                {
                    state.on_commit();
                    state.replace_preedit(&committed);
                    state.clear_uncommitted();
                    if state.config_mgr.config.ui.show_candidates
                        && state
                            .config_mgr
                            .config
                            .phonetic
                            .enable_predictive_next_words
                    {
                        if state.session.populate_predictions() {
                            let preds = state.session.get_candidates();
                            state.update_candidate_window("", preds, 0);
                        } else if let Some(ref win) = state.candidate_win {
                            win.hide();
                        }
                    } else if let Some(ref win) = state.candidate_win {
                        win.hide();
                    }
                }
            }
        }
    }
}

pub fn spawn_windows_hook(initial_layout: String, tray: Option<Arc<WindowsTray>>) {
    if HOOK_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let cand_win = CandidateWindow::ensure_global();
    let osd_win = OsdWindow::ensure_global();
    {
        let mut state = HookState::new(initial_layout.clone());
        state.tray = tray;
        state.candidate_win = cand_win;
        state.osd_win = osd_win;
        let mut guard = HOOK_STATE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(state);
    }

    std::thread::spawn(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        let hmod = GetModuleHandleW(std::ptr::null());

        let kbd_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0);
        let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), hmod, 0);
        let focus_hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            0 as _,
            Some(win_event_foreground_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );

        if kbd_hook != 0 as _ {
            *HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(kbd_hook as usize);
            if mouse_hook != 0 as _ {
                *MOUSE_HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(mouse_hook as usize);
            }
            tracing::info!(
                "Windows Low-Level Keyboard, Mouse & Focus Hooks installed successfully"
            );

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
                DispatchMessageW(&msg);
            }

            if let Some(h) = *HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) {
                UnhookWindowsHookEx(h as HHOOK);
            }
            if let Some(mh) = *MOUSE_HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) {
                UnhookWindowsHookEx(mh as HHOOK);
            }
            if focus_hook != 0 as _ {
                UnhookWinEvent(focus_hook);
            }
        } else {
            tracing::error!(
                "Failed to install Windows Low-Level Keyboard Hook: {}",
                windows_sys::Win32::Foundation::GetLastError()
            );
        }
    });
}

unsafe extern "system" fn win_event_foreground_proc(
    _h_win_event_hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: windows_sys::Win32::Foundation::HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    crate::win_candidate::clear_mouse_click();
    crate::win_topbar::dismiss_dropdown();
    if is_external_hwnd(hwnd) {
        LAST_EXTERNAL_HWND.store(hwnd as usize, Ordering::Relaxed);
        // Clear pending toggle grace window so Alt+Tab syncs the Topbar instantaneously.
        LAST_OS_SWITCH_REQUEST_MS.store(0, Ordering::Relaxed);
    }
    let mut mode_sync: Option<(bool, String)> = None;
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(ref mut state) = *guard {
            if state.uncommitted_units > 0 || state.session.is_prediction_mode() {
                let sel = state.session.get_selected_index();
                lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
                state.on_commit();
                state.clear_uncommitted();
                if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
            }
            if PREFER_TSF.load(Ordering::Relaxed) && is_external_hwnd(hwnd) {
                let os_bengali = {
                    let tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
                    let hkl = GetKeyboardLayout(tid) as usize;
                    (hkl & 0xFFFF) == 0x0845
                };
                if os_bengali != BENGALI_ACTIVE.load(Ordering::SeqCst) {
                    BENGALI_ACTIVE.store(os_bengali, Ordering::SeqCst);
                    state.reset();
                    let layout_name = state.active_layout_name.clone();
                    if let Some(ref tray) = state.tray {
                        tray.set_bengali_active(os_bengali, &layout_name);
                    }
                    mode_sync = Some((os_bengali, layout_name));
                }
            } else if state
                .config_mgr
                .config
                .platform
                .windows
                .remember_window_mode
                && is_external_hwnd(hwnd)
            {
                let target_active = *state.window_modes.get(&(hwnd as usize)).unwrap_or(&false);
                if target_active != BENGALI_ACTIVE.load(Ordering::SeqCst) {
                    BENGALI_ACTIVE.store(target_active, Ordering::SeqCst);
                    state.reset();
                    let layout_name = state.active_layout_name.clone();
                    if let Some(ref tray) = state.tray {
                        tray.set_bengali_active(target_active, &layout_name);
                    }
                    mode_sync = Some((target_active, layout_name));
                }
            }
        }
    }
    if let Some((active, layout_name)) = mode_sync {
        if let Ok(guard) = MODE_CALLBACK.lock() {
            if let Some(ref cb) = *guard {
                cb(active, &layout_name);
            }
        }
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code < 0 {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let msg = w_param as u32;
    if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN {
        let mouse_struct = *(l_param as *const MSLLHOOKSTRUCT);
        let pt = mouse_struct.pt;
        crate::win_topbar::dismiss_dropdown_if_outside(pt.x, pt.y);

        // Check if user clicked inside the candidate window
        let mut clicked_cand_idx = None;
        let mut is_inside_cand_win = false;
        if let Ok(guard) = HOOK_STATE.lock() {
            if let Some(ref state) = *guard {
                if let Some(ref cand_win) = state.candidate_win {
                    if cand_win.is_visible() {
                        is_inside_cand_win = cand_win.is_point_inside(pt.x, pt.y);
                        clicked_cand_idx = cand_win.hit_test(pt.x, pt.y);
                    }
                }
            }
        }

        if let Some(idx) = clicked_cand_idx {
            commit_candidate_by_index(idx);
            return 1; // Consume click event to select candidate
        }

        if is_inside_cand_win {
            return 1; // Consume stray click on candidate window padding/border so it does not dismiss
        }

        // Record click position to provide high-precision caret anchoring for modern apps
        if msg == WM_LBUTTONDOWN {
            crate::win_candidate::record_mouse_click(pt);
        }

        // Click outside candidate window:
        // Safely commit uncommitted preedit and hide candidate window so subsequent typing
        // in the newly clicked window does not send backspaces or corrupted preedit!
        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(ref mut state) = *guard {
                if state.uncommitted_units > 0 || state.session.is_prediction_mode() {
                    let sel = state.session.get_selected_index();
                    lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
                    state.on_commit();
                    state.clear_uncommitted();
                    if let Some(ref win) = state.candidate_win {
                        win.hide();
                    }
                }
            }
        }
    }

    CallNextHookEx(0 as _, n_code, w_param, l_param)
}

unsafe fn is_focused_password_field() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindowLongW, ES_PASSWORD, GUITHREADINFO, GWL_STYLE,
    };
    let fg = GetForegroundWindow();
    if fg.is_null() {
        return false;
    }
    let tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
    if tid == 0 {
        return false;
    }
    let mut gti: GUITHREADINFO = std::mem::zeroed();
    gti.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    if GetGUIThreadInfo(tid, &mut gti) == 0 || gti.hwndFocus.is_null() {
        return false;
    }
    (GetWindowLongW(gti.hwndFocus, GWL_STYLE) & ES_PASSWORD) != 0
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code < 0 {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let kbd = *(l_param as *const KBDLLHOOKSTRUCT);

    // Ignore synthetic/injected keystrokes to prevent recursive feedback loop
    if (kbd.flags & 0x10) != 0 || kbd.dwExtraInfo == LEKHANI_EXTRA_INFO {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let is_key_down = (w_param as u32) == WM_KEYDOWN || (w_param as u32) == WM_SYSKEYDOWN;
    if !is_key_down {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let vk = kbd.vkCode as u16;

    if vk == VK_ESCAPE && crate::win_topbar::is_dropdown_visible() {
        crate::win_topbar::dismiss_dropdown();
        return 1;
    }

    // Only yield keystrokes when a live, newly-built Lekhani TSF TIP owns the current foreground window.
    if is_live_tsf_foreground() {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let is_alt_gr = (GetAsyncKeyState(VK_RMENU as i32) as u16 & 0x8000) != 0;
    let l_ctrl_down = (GetAsyncKeyState(VK_LCONTROL as i32) as u16 & 0x8000) != 0;
    let r_ctrl_down = (GetAsyncKeyState(VK_RCONTROL as i32) as u16 & 0x8000) != 0;
    let l_alt_down = (GetAsyncKeyState(VK_LMENU as i32) as u16 & 0x8000) != 0;
    let shift_down = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
    let win_down = ((GetAsyncKeyState(VK_LWIN as i32) | GetAsyncKeyState(VK_RWIN as i32)) as u16
        & 0x8000)
        != 0;

    // Distinguish genuine shortcuts (Ctrl+C, Alt+Tab, Win+Key) from AltGr (VK_RMENU)
    let real_ctrl_down = r_ctrl_down || (l_ctrl_down && !is_alt_gr);
    let real_alt_down = l_alt_down;

    // Layout cycling hotkey: Ctrl+F12 or Shift+F12 to cycle through installed Bengali layouts
    let is_cycle_layout =
        vk == VK_F12 && (real_ctrl_down || shift_down) && !real_alt_down && !win_down;
    if is_cycle_layout {
        cycle_layout();
        return 1;
    }

    // Check cached toggle hotkey with zero lock acquisition on hot path
    let toggle_mode = TOGGLE_KEY_MODE.load(Ordering::Relaxed);
    let is_toggle = match toggle_mode {
        1 => {
            (vk == VK_SPACE && real_ctrl_down && !real_alt_down && !win_down)
                || (vk == VK_F12 && !real_ctrl_down && !shift_down && !real_alt_down && !win_down)
        }
        2 => {
            (vk == VK_SPACE && shift_down && !real_ctrl_down && !real_alt_down && !win_down)
                || (vk == VK_F12 && !real_ctrl_down && !shift_down && !real_alt_down && !win_down)
        }
        3 => {
            (vk == VK_RMENU && !real_ctrl_down && !win_down)
                || (vk == VK_F12 && !real_ctrl_down && !shift_down && !real_alt_down && !win_down)
        }
        _ => {
            (vk == VK_F12 && !real_ctrl_down && !shift_down && !real_alt_down && !win_down)
                || (vk == VK_SPACE && real_ctrl_down && !real_alt_down && !win_down)
        }
    };

    if is_toggle {
        toggle_bengali_mode();
        return 1;
    }

    if !BENGALI_ACTIVE.load(Ordering::SeqCst) {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    if is_focused_password_field() {
        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(ref mut state) = *guard {
                if state.uncommitted_units > 0 || state.session.is_prediction_mode() {
                    state.reset();
                }
            }
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Optional instant candidate selection via Ctrl+1..Ctrl+5
    if real_ctrl_down && !real_alt_down && !shift_down && !win_down && (0x31..=0x35).contains(&vk) {
        let target_idx = (vk - 0x31) as usize;
        let mut committed_candidate = false;
        if let Ok(guard) = HOOK_STATE.lock() {
            if let Some(ref s) = *guard {
                if s.config_mgr.config.ui.show_candidates {
                    let candidates = s.session.get_candidates();
                    let visible_count = candidates.len().min(5);
                    if target_idx < visible_count {
                        committed_candidate = true;
                    }
                }
            }
        }
        if committed_candidate {
            commit_candidate_by_index(target_idx);
            return 1;
        }
    }

    // Opt-in Alt+1 / Alt+2 LPS letter-chip swap
    if real_alt_down && !real_ctrl_down && !shift_down && !win_down && (vk == 0x31 || vk == 0x32) {
        let mut applied = false;
        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(ref mut state) = *guard {
                if state.config_mgr.config.phonetic.enable_lps_chip_shortcut
                    && state.uncommitted_units > 0
                {
                    let alt_idx = if vk == 0x31 { 0 } else { 1 };
                    if state.session.apply_lps_chip(alt_idx) {
                        let new_preedit = state.session.get_preedit_text();
                        let old_len = state.uncommitted_units;
                        let new_len = new_preedit.chars().count();
                        state.uncommitted_units = new_len;
                        drop(guard);
                        replace_preedit_atomic(old_len, &new_preedit);
                        applied = true;
                    }
                }
            }
        }
        if applied {
            return 1;
        }
    }

    // If a genuine Ctrl, Alt, or Win shortcut is held down, pass through to native OS
    if real_ctrl_down || real_alt_down || win_down {
        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(ref mut state) = *guard {
                state.reset();
            }
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    let mut guard = match HOOK_STATE.lock() {
        Ok(g) => g,
        Err(_) => return CallNextHookEx(0 as _, n_code, w_param, l_param),
    };

    let state = match guard.as_mut() {
        Some(s) => s,
        None => return CallNextHookEx(0 as _, n_code, w_param, l_param),
    };

    let caps_locked = (GetKeyState(VK_CAPITAL as i32) & 1) != 0;

    // Candidate Navigation in Phonetic Mode (Uncommitted Preedit)
    if state.config_mgr.config.ui.show_candidates
        && state.session.active_layout_type == ActiveLayoutType::Phonetic
        && state.uncommitted_units > 0
    {
        let candidates = state.session.get_candidates();
        if !candidates.is_empty() {
            let visible_count = candidates.len().min(5);

            // Left / Right Arrow while composing:
            // Commit active candidate, close suggestion window, and pass through to OS so the text cursor moves naturally!
            if vk == VK_LEFT || vk == VK_RIGHT {
                let sel = state.session.get_selected_index();
                lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
                state.on_commit();
                state.clear_uncommitted();
                if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
                return CallNextHookEx(0 as _, n_code, w_param, l_param);
            }

            // Candidate navigation strictly via Tab / Shift+Tab / Down
            if vk == VK_TAB || vk == VK_DOWN {
                if shift_down {
                    state.session.select_prev();
                    while state.session.get_selected_index() >= visible_count {
                        state.session.select_prev();
                    }
                } else {
                    state.session.select_next();
                    if state.session.get_selected_index() >= visible_count {
                        while state.session.get_selected_index() != 0 {
                            state.session.select_next();
                        }
                    }
                }
                let candidate = state.session.get_preedit_text();
                if !candidate.is_empty() {
                    state.replace_preedit(&candidate);
                }
                let aux = state.session.get_auxiliary_text();
                state.update_candidate_window(
                    &aux,
                    state.session.get_candidates(),
                    state.session.get_selected_index(),
                );
                return 1;
            }

            // Candidate navigation via Up
            if vk == VK_UP {
                state.session.select_prev();
                while state.session.get_selected_index() >= visible_count {
                    state.session.select_prev();
                }
                let candidate = state.session.get_preedit_text();
                if !candidate.is_empty() {
                    state.replace_preedit(&candidate);
                }
                let aux = state.session.get_auxiliary_text();
                state.update_candidate_window(
                    &aux,
                    state.session.get_candidates(),
                    state.session.get_selected_index(),
                );
                return 1;
            }
        }
    }

    // Prediction Mode Navigation (Zero Uncommitted Preedit)
    if state.config_mgr.config.ui.show_candidates
        && state.session.active_layout_type == ActiveLayoutType::Phonetic
        && state.uncommitted_units == 0
        && state.session.is_prediction_mode()
    {
        let candidates = state.session.get_candidates();
        if !candidates.is_empty() {
            let visible_count = candidates.len().min(5);

            // Left / Right / Home / End / PageUp / PageDown in Prediction Mode:
            // Dismiss suggestions and pass through so the user moves their text cursor smoothly!
            if vk == VK_LEFT || vk == VK_RIGHT || vk == 0x24 /* VK_HOME */ || vk == 0x23 /* VK_END */
                || vk == 0x21 /* VK_PRIOR */ || vk == 0x22
            /* VK_NEXT */
            {
                state.session.reset();
                if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
                return CallNextHookEx(0 as _, n_code, w_param, l_param);
            }

            // Tab / Shift+Tab / Down navigation
            if vk == VK_TAB || vk == VK_DOWN {
                if shift_down {
                    state.session.select_prev();
                    while state.session.get_selected_index() >= visible_count {
                        state.session.select_prev();
                    }
                } else {
                    state.session.select_next();
                    if state.session.get_selected_index() >= visible_count {
                        while state.session.get_selected_index() != 0 {
                            state.session.select_next();
                        }
                    }
                }
                let aux = state.session.get_auxiliary_text();
                state.update_candidate_window(
                    &aux,
                    state.session.get_candidates(),
                    state.session.get_selected_index(),
                );
                return 1;
            }

            // Up navigation
            if vk == VK_UP {
                state.session.select_prev();
                while state.session.get_selected_index() >= visible_count {
                    state.session.select_prev();
                }
                let aux = state.session.get_auxiliary_text();
                state.update_candidate_window(
                    &aux,
                    state.session.get_candidates(),
                    state.session.get_selected_index(),
                );
                return 1;
            }
        }
    }

    // Handle Backspace
    if vk == VK_BACK {
        if state.uncommitted_units > 0 {
            state.session.process_backspace();
            let candidate = state.session.get_preedit_text();
            if !candidate.is_empty() {
                state.replace_preedit(&candidate);
                if state.session.active_layout_type == ActiveLayoutType::Phonetic {
                    let aux = state.session.get_auxiliary_text();
                    lekhani_settings::boost_session_bigram_memory(&mut state.session);
                    state.update_candidate_window(
                        &aux,
                        state.session.get_candidates(),
                        state.session.get_selected_index(),
                    );
                }
            } else {
                state.backspace_uncommitted();
                if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
            }
            return 1;
        } else if state.session.is_prediction_mode() {
            state.session.reset();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Handle Space
    if vk == VK_SPACE {
        if state.uncommitted_units > 0 {
            let sel = state.session.get_selected_index();
            let committed_word =
                lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
            state.on_commit();
            state.clear_uncommitted();
            inject_unicode_str(" ");
            if let Some(word) = committed_word {
                if !state.recent_clause.is_empty() {
                    state.recent_clause.push(' ');
                }
                state.recent_clause.push_str(&word);
                if state.recent_clause.chars().count() > 96 {
                    let drop_n = state.recent_clause.chars().count() - 96;
                    if let Some((byte_idx, _)) = state.recent_clause.char_indices().nth(drop_n) {
                        state.recent_clause.drain(..byte_idx);
                    }
                }
                if state.config_mgr.config.phonetic.enable_retro_correction
                    && !state
                        .config_mgr
                        .config
                        .effective_classic_mode(&state.active_layout_name)
                {
                    if let Some(corr) = state.session.get_retro_correction(&state.recent_clause) {
                        let back_units = corr.chars_to_backspace as usize + 1;
                        let mut repl = corr.text_to_commit.clone();
                        repl.push(' ');
                        replace_preedit_atomic(back_units, &repl);
                        if state.config_mgr.config.general.show_osd {
                            crate::win_osd::show_global_osd(
                                "Auto-fixed",
                                &format!("{} → {}", corr.original_word, corr.replacement_word),
                                true,
                            );
                        }
                        state.session.phonetic.last_committed_word =
                            Some(corr.replacement_word.clone());
                        if let Some(pos) = state.recent_clause.rfind(&corr.original_word) {
                            state.recent_clause.replace_range(
                                pos..pos + corr.original_word.len(),
                                &corr.replacement_word,
                            );
                        }
                    }
                }
            }
            if state.config_mgr.config.ui.show_candidates
                && state
                    .config_mgr
                    .config
                    .phonetic
                    .enable_predictive_next_words
            {
                if state.session.populate_predictions() {
                    let preds = state.session.get_candidates();
                    state.update_candidate_window("", preds, 0);
                } else if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
            } else if let Some(ref win) = state.candidate_win {
                win.hide();
            }
            return 1;
        } else if state.session.is_prediction_mode() {
            if state.session.is_prediction_navigated() {
                let idx = state.session.get_selected_index();
                if let Some(committed) =
                    lekhani_settings::commit_with_bigram_memory(&mut state.session, idx)
                {
                    state.on_commit();
                    inject_unicode_str(&committed);
                    inject_unicode_str(" ");
                    if state.config_mgr.config.ui.show_candidates
                        && state
                            .config_mgr
                            .config
                            .phonetic
                            .enable_predictive_next_words
                    {
                        if state.session.populate_predictions() {
                            let preds = state.session.get_candidates();
                            state.update_candidate_window("", preds, 0);
                        } else if let Some(ref win) = state.candidate_win {
                            win.hide();
                        }
                    } else if let Some(ref win) = state.candidate_win {
                        win.hide();
                    }
                    return 1;
                }
            }
            state.session.reset();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Handle Enter
    if vk == VK_RETURN {
        crate::win_candidate::clear_mouse_click();
        crate::win_topbar::dismiss_dropdown();
        if state.uncommitted_units > 0 {
            let sel = state.session.get_selected_index();
            lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
            state.on_commit();
            state.clear_uncommitted();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        } else if state.session.is_prediction_mode() {
            if state.session.is_prediction_navigated() {
                let idx = state.session.get_selected_index();
                if let Some(committed) =
                    lekhani_settings::commit_with_bigram_memory(&mut state.session, idx)
                {
                    state.on_commit();
                    inject_unicode_str(&committed);
                    if let Some(ref win) = state.candidate_win {
                        win.hide();
                    }
                    return 1;
                }
            }
            state.session.reset();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Handle Escape
    if vk == VK_ESCAPE {
        crate::win_candidate::clear_mouse_click();
        crate::win_topbar::dismiss_dropdown();
        if state.uncommitted_units > 0 || state.session.is_prediction_mode() {
            if state.uncommitted_units > 0 {
                state.backspace_uncommitted();
            }
            state.session.clear_context();
            state.clear_uncommitted();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
            return 1;
        }
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Standalone modifier keys (Shift, CapsLock, Ctrl, Alt, Win) must pass through
    // without committing or altering active uncommitted preedit text
    if is_modifier_key(vk) {
        return CallNextHookEx(0 as _, n_code, w_param, l_param);
    }

    // Cursor-movement keys invalidate any previous mouse click anchor
    if matches!(vk, 0x21..=0x28) {
        crate::win_candidate::clear_mouse_click();
        crate::win_topbar::dismiss_dropdown();
    }

    // Translate Virtual Key to character
    if let Some(ch) = vk_to_char(vk, shift_down, caps_locked) {
        if state.session.is_prediction_mode() && state.uncommitted_units == 0 {
            state.session.reset();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        }
        let keycode = state.mapper.map_keyval(ch as u32);
        let mut modifier_mask = 0;
        if shift_down {
            modifier_mask |= MODIFIER_SHIFT;
        }
        if is_alt_gr {
            modifier_mask |= MODIFIER_ALT_GR;
        }

        let consumed = state.session.process_key(keycode, modifier_mask);
        if consumed {
            let candidate = state.session.get_preedit_text();
            if !candidate.is_empty() {
                state.replace_preedit(&candidate);
                if state.session.active_layout_type == ActiveLayoutType::Phonetic {
                    let aux = state.session.get_auxiliary_text();
                    lekhani_settings::boost_session_bigram_memory(&mut state.session);
                    state.update_candidate_window(
                        &aux,
                        state.session.get_candidates(),
                        state.session.get_selected_index(),
                    );
                } else if let Some(ref win) = state.candidate_win {
                    win.hide();
                }
                return 1;
            }
        } else if state.uncommitted_units > 0 {
            let sel = state.session.get_selected_index();
            lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
            state.on_commit();
            state.clear_uncommitted();
            if let Some(ref win) = state.candidate_win {
                win.hide();
            }
        }
    } else if state.uncommitted_units > 0 {
        let sel = state.session.get_selected_index();
        lekhani_settings::commit_with_bigram_memory(&mut state.session, sel);
        state.on_commit();
        state.clear_uncommitted();
        if let Some(ref win) = state.candidate_win {
            win.hide();
        }
    }

    CallNextHookEx(0 as _, n_code, w_param, l_param)
}

fn vk_to_char(vk: u16, shift: bool, caps: bool) -> Option<char> {
    // 1. Try Win32 ToUnicode with active keyboard state for international layouts (UK, AZERTY, QWERTZ)
    unsafe {
        let mut key_state = [0u8; 256];
        if GetKeyboardState(key_state.as_mut_ptr()) != 0 {
            if shift {
                key_state[VK_SHIFT as usize] = 0x80;
            } else {
                key_state[VK_SHIFT as usize] = 0;
            }
            if caps {
                key_state[VK_CAPITAL as usize] = 0x01;
            } else {
                key_state[VK_CAPITAL as usize] = 0;
            }
            // Clear Ctrl/Alt so AltGr or Ctrl states don't suppress base character conversion
            key_state[VK_CONTROL as usize] = 0;
            key_state[VK_LCONTROL as usize] = 0;
            key_state[VK_RCONTROL as usize] = 0;
            key_state[VK_MENU as usize] = 0;
            key_state[VK_LMENU as usize] = 0;
            key_state[VK_RMENU as usize] = 0;

            let fg = GetForegroundWindow();
            let fg_tid = if fg != 0 as _ {
                GetWindowThreadProcessId(fg, std::ptr::null_mut())
            } else {
                0
            };
            let hkl = GetKeyboardLayout(fg_tid);
            let lang_id = (hkl as usize & 0x03FF) as u16;
            if lang_id != 0x45 {
                let mut buf = [0u16; 4];
                let res = ToUnicodeEx(
                    vk as u32,
                    0,
                    key_state.as_ptr(),
                    buf.as_mut_ptr(),
                    4,
                    4,
                    hkl,
                );
                if res > 0 {
                    if let Some(Ok(c)) =
                        char::decode_utf16(buf[..res as usize].iter().cloned()).next()
                    {
                        if !c.is_control() && c.is_ascii() {
                            return Some(c);
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback to standard US QWERTY mapping
    fallback_vk_to_char(vk, shift, caps)
}

fn fallback_vk_to_char(vk: u16, shift: bool, caps: bool) -> Option<char> {
    match vk {
        0x41..=0x5A => {
            let base = (vk - 0x41) as u8;
            let uppercase = shift ^ caps;
            if uppercase {
                Some((b'A' + base) as char)
            } else {
                Some((b'a' + base) as char)
            }
        }
        0x30..=0x39 => {
            if shift {
                let shift_digits = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
                let idx = (vk - 0x30) as usize;
                Some(shift_digits[idx])
            } else {
                let base = (vk - 0x30) as u8;
                Some((b'0' + base) as char)
            }
        }
        // Numpad 0..9
        0x60..=0x69 => {
            let base = (vk - 0x60) as u8;
            Some((b'0' + base) as char)
        }
        0x6A => Some('*'), // VK_MULTIPLY
        0x6B => Some('+'), // VK_ADD
        0x6D => Some('-'), // VK_SUBTRACT
        0x6E => Some('.'), // VK_DECIMAL
        0x6F => Some('/'), // VK_DIVIDE
        VK_OEM_1 => Some(if shift { ':' } else { ';' }),
        VK_OEM_PLUS => Some(if shift { '+' } else { '=' }),
        VK_OEM_COMMA => Some(if shift { '<' } else { ',' }),
        VK_OEM_MINUS => Some(if shift { '_' } else { '-' }),
        VK_OEM_PERIOD => Some(if shift { '>' } else { '.' }),
        VK_OEM_2 => Some(if shift { '?' } else { '/' }),
        VK_OEM_3 => Some(if shift { '~' } else { '`' }),
        VK_OEM_4 => Some(if shift { '{' } else { '[' }),
        VK_OEM_5 => Some(if shift { '|' } else { '\\' }),
        VK_OEM_6 => Some(if shift { '}' } else { ']' }),
        VK_OEM_7 => Some(if shift { '"' } else { '\'' }),
        _ => None,
    }
}

fn is_modifier_key(vk: u16) -> bool {
    matches!(
        vk,
        VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN | VK_CAPITAL | 0xA0..=0xA5 // VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU
    )
}

fn push_backspace_events(inputs: &mut Vec<INPUT>, count: usize) {
    for _ in 0..count {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: 0,
                    dwFlags: 0,
                    time: 0,
                    dwExtraInfo: LEKHANI_EXTRA_INFO,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: LEKHANI_EXTRA_INFO,
                },
            },
        });
    }
}

fn push_unicode_events(inputs: &mut Vec<INPUT>, text: &str) -> usize {
    let mut len = 0;
    for unit in text.encode_utf16() {
        len += 1;
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: LEKHANI_EXTRA_INFO,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: LEKHANI_EXTRA_INFO,
                },
            },
        });
    }
    len
}

fn send_input_batch(inputs: &mut [INPUT]) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

fn inject_backspaces(count: usize) {
    if count == 0 {
        return;
    }
    let mut inputs: Vec<INPUT> = Vec::with_capacity(count * 2);
    push_backspace_events(&mut inputs, count);
    send_input_batch(&mut inputs);
}

fn inject_unicode_str(text: &str) -> usize {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    let len = push_unicode_events(&mut inputs, text);
    send_input_batch(&mut inputs);
    len
}

fn replace_preedit_atomic(backspaces: usize, text: &str) -> usize {
    let mut inputs: Vec<INPUT> = Vec::with_capacity((backspaces + text.len()) * 2);
    push_backspace_events(&mut inputs, backspaces);
    let len = push_unicode_events(&mut inputs, text);
    send_input_batch(&mut inputs);
    len
}
