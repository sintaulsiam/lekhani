//! Lekhani Text Input Processor (TIP) Core COM Implementation
//! Supports ITfTextInputProcessorEx, ITfKeyEventSink, ITfCompositionSink,
//! OnceLock-shared language models, ITfContextView::GetTextExt caret positioning,
//! and out-of-process Candidate/Topbar/OSD IPC with `lekhani-gui.exe`.

#![cfg(windows)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, GetKeyboardLayoutList, GetKeyboardState, ToUnicodeEx, VK_BACK,
    VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F12, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LWIN,
    VK_MENU, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA,
    VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, SendMessageTimeoutW,
    SMTO_ABORTIFHUNG, SMTO_BLOCK, WM_COPYDATA, WM_INPUTLANGCHANGEREQUEST,
};

use crate::com::*;
use crate::guid::guid_eq;
use lekhani_core::{
    ActiveLayoutType, InputSession, KeycodeMapper, MODIFIER_ALT_GR, MODIFIER_SHIFT,
};
use lekhani_settings::{ConfigManager, LayoutManager, TsfIpcMessage};

struct SharedTipResources {
    config_mgr: ConfigManager,
    layout_mgr: LayoutManager,
    session_template: Box<InputSession>,
}

static SHARED_RESOURCES: OnceLock<RwLock<Box<SharedTipResources>>> = OnceLock::new();

#[inline(never)]
fn build_shared_resources() -> Box<SharedTipResources> {
    if let Some(dir) = crate::dll_dir() {
        lekhani_settings::set_system_base_dir(dir);
    }
    let config_mgr = ConfigManager::new();
    let mut layout_mgr = LayoutManager::new();
    layout_mgr.discover_layouts(
        ConfigManager::get_system_layout_dir(),
        config_mgr.get_user_layout_dir(),
    );
    let active_name = config_mgr.config.general.active_layout.clone();
    let session_template = Box::new(lekhani_settings::init_session_from_config(
        &config_mgr,
        &layout_mgr,
        &active_name,
    ));
    Box::new(SharedTipResources {
        config_mgr,
        layout_mgr,
        session_template,
    })
}

fn get_shared_resources() -> &'static RwLock<Box<SharedTipResources>> {
    SHARED_RESOURCES.get_or_init(|| {
        // Host UI threads (Explorer.EXE, WindowsTerminal.exe) often have a 1 MB stack.
        // Box<SharedTipResources> keeps OnceLock/RwLock/spawn frames tiny (~a few bytes),
        // while the 8 MB worker thread safely runs unoptimized debug initialization.
        let res = std::thread::Builder::new()
            .name("lekhani-tsf-init".to_string())
            .stack_size(8 * 1024 * 1024)
            .spawn(build_shared_resources)
            .ok()
            .and_then(|handle| handle.join().ok())
            .unwrap_or_else(build_shared_resources);
        RwLock::new(res)
    })
}

fn os_thread_is_bengali() -> bool {
    unsafe {
        let hkl = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout(0) as usize;
        (hkl & 0xFFFF) == 0x0845
    }
}

fn fg_belongs_to_current_process(fg: usize) -> bool {
    if fg == 0 {
        return false;
    }
    unsafe {
        extern "system" {
            fn GetCurrentProcessId() -> u32;
        }
        let mut fg_pid: u32 = 0;
        GetWindowThreadProcessId(fg as _, &mut fg_pid);
        fg_pid != 0 && fg_pid == GetCurrentProcessId()
    }
}

fn find_english_hkl() -> isize {
    unsafe {
        let count = GetKeyboardLayoutList(0, std::ptr::null_mut());
        if count <= 0 {
            return 0x0409_0409;
        }
        let mut hkls = vec![std::ptr::null_mut(); count as usize];
        let got = GetKeyboardLayoutList(count, hkls.as_mut_ptr());
        let mut fallback: isize = 0;
        for hkl in hkls.into_iter().take(got.max(0) as usize) {
            let val = hkl as isize;
            let lang = (val as usize) & 0xFFFF;
            if lang == 0x0409 {
                return val;
            }
            if lang != 0x0845 && fallback == 0 {
                fallback = val;
            }
        }
        if fallback != 0 {
            fallback
        } else {
            0x0409_0409
        }
    }
}

/// Ask Windows to switch the active input language back to English (US / first non-Bengali layout).
/// Returns true if the switch request was accepted by TSF ProfileMgr or posted to the foreground HWND.
fn switch_os_to_english() -> bool {
    let target_hkl = find_english_hkl();
    let target_lang = ((target_hkl as usize) & 0xFFFF) as u16;
    let zero_guid = GUID::from_u128(0);
    let mut switched = false;

    unsafe {
        extern "system" {
            fn CoCreateInstance(
                rclsid: *const GUID,
                p_unk_outer: *mut c_void,
                dw_cls_context: u32,
                riid: *const GUID,
                ppv: *mut *mut c_void,
            ) -> HRESULT;
        }
        const CLSCTX_INPROC_SERVER: u32 = 1;
        let mut mgr: *mut c_void = std::ptr::null_mut();
        if CoCreateInstance(
            &crate::guid::CLSID_TF_InputProcessorProfiles,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITFINPUTPROCESSORPROFILEMGR,
            &mut mgr,
        ) == S_OK
            && !mgr.is_null()
        {
            let vtbl = *(mgr as *const *const ITfInputProcessorProfileMgrVtbl);
            let scope_flag = if lekhani_settings::is_windows_per_app_input_method_enabled() {
                TF_IPPMF_FORPROCESS
            } else {
                TF_IPPMF_FORSESSION
            };
            let hr = ((*vtbl).ActivateProfile)(
                mgr,
                TF_PROFILETYPE_KEYBOARDLAYOUT,
                target_lang,
                &zero_guid,
                &zero_guid,
                target_hkl as _,
                scope_flag,
            );
            ((*vtbl).parent.Release)(mgr);
            if hr == S_OK {
                switched = true;
            }
        }

        if !switched {
            let fg = GetForegroundWindow();
            if !fg.is_null() {
                switched = PostMessageW(fg, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl) != 0;
            }
        }
    }
    switched
}

fn send_tsf_ipc_blocking(
    msg: &TsfIpcMessage,
    cached_hwnd: &mut isize,
    title_utf16: &[u16],
    payload: &mut Vec<u8>,
) {
    msg.encode_ipc(payload);
    unsafe {
        extern "system" {
            fn IsWindow(hwnd: *mut c_void) -> BOOL;
        }
        let mut hwnd = *cached_hwnd as *mut c_void;
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            hwnd = FindWindowW(std::ptr::null(), title_utf16.as_ptr());
            *cached_hwnd = hwnd as isize;
            if hwnd.is_null() {
                return;
            }
        }
        let cds = COPYDATASTRUCT {
            dwData: lekhani_settings::WINDOWS_TSF_IPC_MAGIC,
            cbData: payload.len() as u32,
            lpData: payload.as_ptr() as *mut c_void,
        };
        let mut result: usize = 0;
        if SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            0,
            &cds as *const _ as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            30,
            &mut result,
        ) == 0
        {
            *cached_hwnd = 0;
        }
    }
}

fn send_tsf_ipc(msg: TsfIpcMessage) {
    static IPC_TX: OnceLock<std::sync::mpsc::SyncSender<TsfIpcMessage>> = OnceLock::new();
    let tx = IPC_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<TsfIpcMessage>(16);
        let _ = std::thread::Builder::new()
            .name("lekhani-tsf-ipc".to_string())
            .spawn(move || {
                let title_utf16: Vec<u16> = lekhani_settings::WINDOWS_TSF_IPC_WINDOW
                    .encode_utf16()
                    .collect();
                let mut cached_hwnd: isize = 0;
                let mut payload = Vec::with_capacity(256);
                while let Ok(mut first) = rx.recv() {
                    // Coalesce back-to-back ShowCandidates frames so the GUI only renders the latest.
                    while let Ok(next) = rx.try_recv() {
                        if matches!(
                            (&first, &next),
                            (
                                TsfIpcMessage::ShowCandidates { .. },
                                TsfIpcMessage::ShowCandidates { .. }
                            )
                        ) {
                            first = next;
                        } else {
                            send_tsf_ipc_blocking(
                                &first,
                                &mut cached_hwnd,
                                &title_utf16,
                                &mut payload,
                            );
                            first = next;
                        }
                    }
                    send_tsf_ipc_blocking(&first, &mut cached_hwnd, &title_utf16, &mut payload);
                }
            });
        tx
    });
    let _ = tx.try_send(msg);
}

#[repr(C)]
pub struct LekhaniTextInputProcessor {
    pub lp_tip_ex_vtbl: *const ITfTextInputProcessorExVtbl,
    pub lp_key_sink_vtbl: *const ITfKeyEventSinkVtbl,
    pub lp_comp_sink_vtbl: *const ITfCompositionSinkVtbl,
    pub lp_layout_sink_vtbl: *const ITfTextLayoutSinkVtbl,
    pub ref_count: AtomicU32,
    pub inner: Mutex<Box<TipInner>>,
}

pub struct TipInner {
    pub thread_mgr: *mut c_void,
    pub client_id: TfClientId,
    pub session: InputSession,
    pub mapper: KeycodeMapper,
    pub bengali_active: bool,
    pub active_composition: *mut c_void,
    pub layout_context: *mut c_void,
    pub layout_cookie: u32,
    pub last_anchor: Option<[i32; 4]>,
    pub config_mgr: ConfigManager,
    pub layout_mgr: LayoutManager,
    pub active_layout_name: String,
    pub commit_counter: usize,
    pub last_config_check: Instant,
    pub last_shared_version: u32,
    pub last_layout_seq: u32,
    pub last_retro_undo: Option<(String, String)>,
}

impl Drop for TipInner {
    fn drop(&mut self) {
        unsafe {
            if !self.layout_context.is_null() {
                let c_vtbl = *(self.layout_context as *const *const IUnknownVtbl);
                ((*c_vtbl).Release)(self.layout_context);
                self.layout_context = std::ptr::null_mut();
                self.layout_cookie = TF_INVALID_COOKIE;
            }
            if !self.active_composition.is_null() {
                let c_vtbl = *(self.active_composition as *const *const IUnknownVtbl);
                ((*c_vtbl).Release)(self.active_composition);
                self.active_composition = std::ptr::null_mut();
            }
            if !self.thread_mgr.is_null() {
                let tm_vtbl = *(self.thread_mgr as *const *const IUnknownVtbl);
                ((*tm_vtbl).Release)(self.thread_mgr);
                self.thread_mgr = std::ptr::null_mut();
            }
        }
    }
}

impl TipInner {
    fn flush_learned(&self) {
        lekhani_settings::flush_learned_async(&self.session, &self.config_mgr);
    }

    fn on_commit(&mut self) {
        self.last_anchor = None;
        self.commit_counter += 1;
        if self.commit_counter.is_multiple_of(5) {
            self.flush_learned();
        }
    }

    fn set_layout(&mut self, layout_name: &str) {
        if let Some(info) = self.layout_mgr.get_layout(layout_name) {
            if let Some(json) = self.layout_mgr.load_layout_json(layout_name) {
                let layout_type = if info.layout_type == "fixed" {
                    ActiveLayoutType::Fixed
                } else {
                    ActiveLayoutType::Phonetic
                };
                self.session.set_layout(layout_type, &json);
                self.active_layout_name = layout_name.to_string();
                self.config_mgr.config.general.active_layout = layout_name.to_string();
                self.config_mgr.config.apply_to_session(&mut self.session);
            }
        }
    }

    fn sync_config_if_needed(&mut self, force: bool) {
        let mut force_reload = force;
        if let Some(shared) = lekhani_settings::read_shared_ime_state() {
            if shared.version != self.last_shared_version {
                self.last_shared_version = shared.version;
                // Only sync layout changes and config reloads via shared memory.
                // Per-window Bengali/English mode is owned by Windows' own HKL/TSF state so a
                // toggle made in one window never leaks into another or overrides Win+Space.
                if shared.layout_seq != self.last_layout_seq {
                    self.last_layout_seq = shared.layout_seq;
                    force_reload = true;
                }
            }
        }
        if !force_reload && self.last_config_check.elapsed() < Duration::from_millis(2000) {
            return;
        }
        self.last_config_check = Instant::now();
        if self.config_mgr.check_and_reload() || force_reload {
            self.config_mgr.config.apply_to_session(&mut self.session);
            let desired = self.config_mgr.config.general.active_layout.clone();
            if desired != self.active_layout_name {
                self.set_layout(&desired);
            }
        }
    }

    fn publish_shared_state(&mut self, bump_layout: bool) {
        if let Some(snap) = lekhani_settings::write_shared_ime_state(
            Some(self.bengali_active),
            bump_layout,
            lekhani_settings::SHARED_STATE_SOURCE_TSF,
        ) {
            self.last_shared_version = snap.version;
            self.last_layout_seq = snap.layout_seq;
        }
    }

    fn build_candidate_ipc(&mut self, anchor_rect: Option<[i32; 4]>) -> Option<TsfIpcMessage> {
        if !self.config_mgr.config.ui.show_candidates
            || self.session.active_layout_type != ActiveLayoutType::Phonetic
        {
            self.last_anchor = None;
            return None;
        }
        lekhani_settings::boost_session_bigram_memory(&mut self.session);
        let cands = self.session.get_candidates();
        if cands.is_empty() {
            self.last_anchor = None;
            return None;
        }
        self.last_anchor = anchor_rect;
        let aux = if self.session.is_prediction_mode() {
            String::new()
        } else {
            self.session.get_auxiliary_text()
        };
        Some(TsfIpcMessage::ShowCandidates {
            aux,
            candidates: cands.iter().take(5).cloned().collect(),
            selected: self.session.get_selected_index(),
            horizontal: self.config_mgr.config.ui.horizontal_candidates,
            anchor_rect,
        })
    }
}

impl LekhaniTextInputProcessor {
    #[inline(never)]
    fn clone_shared_state() -> (ConfigManager, LayoutManager, Box<InputSession>) {
        let lock = get_shared_resources()
            .read()
            .unwrap_or_else(|e| e.into_inner());
        (
            lock.config_mgr.clone(),
            lock.layout_mgr.clone(),
            Box::new((*lock.session_template).clone()),
        )
    }

    #[inline(never)]
    fn make_inner_from_session(
        config_mgr: ConfigManager,
        layout_mgr: LayoutManager,
        session: Box<InputSession>,
    ) -> Box<TipInner> {
        let active_layout_name = config_mgr.config.general.active_layout.clone();
        Box::new(TipInner {
            thread_mgr: std::ptr::null_mut(),
            client_id: 0,
            session: *session,
            mapper: KeycodeMapper::new(),
            bengali_active: true,
            active_composition: std::ptr::null_mut(),
            layout_context: std::ptr::null_mut(),
            layout_cookie: TF_INVALID_COOKIE,
            last_anchor: None,
            config_mgr,
            layout_mgr,
            active_layout_name,
            commit_counter: 0,
            last_config_check: Instant::now(),
            last_shared_version: lekhani_settings::read_shared_ime_state()
                .map(|s| s.version)
                .unwrap_or(0),
            last_layout_seq: lekhani_settings::read_shared_ime_state()
                .map(|s| s.layout_seq)
                .unwrap_or(0),
            last_retro_undo: None,
        })
    }

    pub fn new() -> *mut Self {
        // Clone InputSession (~66 KB unoptimized in debug) on an 8 MB worker thread
        // so host UI threads (Explorer.EXE, WindowsTerminal.exe) never hit STATUS_STACK_OVERFLOW.
        let (config_mgr, layout_mgr, session) = std::thread::Builder::new()
            .name("lekhani-tsf-tip".to_string())
            .stack_size(8 * 1024 * 1024)
            .spawn(Self::clone_shared_state)
            .ok()
            .and_then(|handle| handle.join().ok())
            .unwrap_or_else(Self::clone_shared_state);

        let inner = Self::make_inner_from_session(config_mgr, layout_mgr, session);

        let obj = Box::new(Self {
            lp_tip_ex_vtbl: &TIP_EX_VTBL,
            lp_key_sink_vtbl: &KEY_SINK_VTBL,
            lp_comp_sink_vtbl: &COMP_SINK_VTBL,
            lp_layout_sink_vtbl: &LAYOUT_SINK_VTBL,
            ref_count: AtomicU32::new(1),
            inner: Mutex::new(inner),
        });

        crate::factory::SERVER_LOCK_COUNT.fetch_add(1, Ordering::SeqCst);
        Box::into_raw(obj)
    }
}

// ── Vtables ──────────────────────────────────────────────────────────────────

static TIP_EX_VTBL: ITfTextInputProcessorExVtbl = ITfTextInputProcessorExVtbl {
    parent: ITfTextInputProcessorVtbl {
        parent: IUnknownVtbl {
            QueryInterface: tip_query_interface,
            AddRef: tip_add_ref,
            Release: tip_release,
        },
        Activate: tip_activate,
        Deactivate: tip_deactivate,
    },
    ActivateEx: tip_activate_ex,
};

static KEY_SINK_VTBL: ITfKeyEventSinkVtbl = ITfKeyEventSinkVtbl {
    parent: IUnknownVtbl {
        QueryInterface: key_sink_query_interface,
        AddRef: key_sink_add_ref,
        Release: key_sink_release,
    },
    OnSetFocus: key_sink_on_set_focus,
    OnTestKeyDown: key_sink_on_test_key_down,
    OnTestKeyUp: key_sink_on_test_key_up,
    OnKeyDown: key_sink_on_key_down,
    OnKeyUp: key_sink_on_key_up,
    OnPreservedKey: key_sink_on_preserved_key,
};

static COMP_SINK_VTBL: ITfCompositionSinkVtbl = ITfCompositionSinkVtbl {
    parent: IUnknownVtbl {
        QueryInterface: comp_sink_query_interface,
        AddRef: comp_sink_add_ref,
        Release: comp_sink_release,
    },
    OnCompositionTerminated: comp_sink_on_composition_terminated,
};

static LAYOUT_SINK_VTBL: ITfTextLayoutSinkVtbl = ITfTextLayoutSinkVtbl {
    parent: IUnknownVtbl {
        QueryInterface: layout_sink_query_interface,
        AddRef: layout_sink_add_ref,
        Release: layout_sink_release,
    },
    OnLayoutChange: layout_sink_on_layout_change,
};

// ── IUnknown Implementations ─────────────────────────────────────────────────

unsafe extern "system" fn tip_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    let p_this = this as *mut LekhaniTextInputProcessor;
    let iid = &*riid;

    if guid_eq(iid, &IID_IUNKNOWN)
        || guid_eq(iid, &IID_ITFTEXTINPUTPROCESSOR)
        || guid_eq(iid, &IID_ITFTEXTINPUTPROCESSOREX)
    {
        *ppv = this;
    } else if guid_eq(iid, &IID_ITFKEYEVENTSINK) {
        *ppv = &mut (*p_this).lp_key_sink_vtbl as *mut _ as *mut c_void;
    } else if guid_eq(iid, &IID_ITFCOMPOSITIONSINK) {
        *ppv = &mut (*p_this).lp_comp_sink_vtbl as *mut _ as *mut c_void;
    } else if guid_eq(iid, &IID_ITFTEXTLAYOUTSINK) {
        *ppv = &mut (*p_this).lp_layout_sink_vtbl as *mut _ as *mut c_void;
    } else {
        *ppv = std::ptr::null_mut();
        return E_NOINTERFACE;
    }

    (*p_this).ref_count.fetch_add(1, Ordering::SeqCst);
    S_OK
}

unsafe extern "system" fn tip_add_ref(this: *mut c_void) -> u32 {
    let p_this = this as *mut LekhaniTextInputProcessor;
    (*p_this).ref_count.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn tip_release(this: *mut c_void) -> u32 {
    let p_this = this as *mut LekhaniTextInputProcessor;
    let prev = (*p_this).ref_count.fetch_sub(1, Ordering::SeqCst);
    if prev == 1 {
        let _ = Box::from_raw(p_this);
        crate::factory::SERVER_LOCK_COUNT.fetch_sub(1, Ordering::SeqCst);
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn key_sink_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_query_interface(base, riid, ppv)
}

unsafe extern "system" fn key_sink_add_ref(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_add_ref(base)
}

unsafe extern "system" fn key_sink_release(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_release(base)
}

unsafe extern "system" fn comp_sink_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_comp_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_query_interface(base, riid, ppv)
}

unsafe extern "system" fn comp_sink_add_ref(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_comp_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_add_ref(base)
}

unsafe extern "system" fn comp_sink_release(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_comp_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_release(base)
}

unsafe extern "system" fn layout_sink_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_layout_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_query_interface(base, riid, ppv)
}

unsafe extern "system" fn layout_sink_add_ref(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_layout_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_add_ref(base)
}

unsafe extern "system" fn layout_sink_release(this: *mut c_void) -> u32 {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_layout_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut c_void;
    tip_release(base)
}

unsafe fn release_layout_sink_pair(ctx: *mut c_void, cookie: u32) {
    if ctx.is_null() {
        return;
    }
    let c_unk = *(ctx as *const *const IUnknownVtbl);
    if cookie != TF_INVALID_COOKIE {
        let mut src: *mut c_void = std::ptr::null_mut();
        if ((*c_unk).QueryInterface)(ctx, &IID_ITFSOURCE, &mut src) == S_OK && !src.is_null() {
            let src_vtbl = *(src as *const *const ITfSourceVtbl);
            let _ = ((*src_vtbl).UnadviseSink)(src, cookie);
            ((*src_vtbl).parent.Release)(src);
        }
    }
    ((*c_unk).Release)(ctx);
}

unsafe fn unadvise_layout_sink(base: *mut LekhaniTextInputProcessor) {
    let (old_ctx, old_cookie) = {
        let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = inner.layout_context;
        let cookie = inner.layout_cookie;
        inner.layout_context = std::ptr::null_mut();
        inner.layout_cookie = TF_INVALID_COOKIE;
        (ctx, cookie)
    };
    release_layout_sink_pair(old_ctx, old_cookie);
}

unsafe fn ensure_layout_sink_advised(base: *mut LekhaniTextInputProcessor, pic: *mut c_void) {
    if pic.is_null() {
        return;
    }
    let prev = {
        let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.layout_context == pic && inner.layout_cookie != TF_INVALID_COOKIE {
            return;
        }
        let old = (inner.layout_context, inner.layout_cookie);
        inner.layout_context = std::ptr::null_mut();
        inner.layout_cookie = TF_INVALID_COOKIE;
        old
    };
    release_layout_sink_pair(prev.0, prev.1);

    let c_unk = *(pic as *const *const IUnknownVtbl);
    let mut src: *mut c_void = std::ptr::null_mut();
    if ((*c_unk).QueryInterface)(pic, &IID_ITFSOURCE, &mut src) == S_OK && !src.is_null() {
        let src_vtbl = *(src as *const *const ITfSourceVtbl);
        let layout_sink = &mut (*base).lp_layout_sink_vtbl as *mut _ as *mut c_void;
        let mut cookie = TF_INVALID_COOKIE;
        if ((*src_vtbl).AdviseSink)(src, &IID_ITFTEXTLAYOUTSINK, layout_sink, &mut cookie) == S_OK
            && cookie != TF_INVALID_COOKIE
        {
            ((*c_unk).AddRef)(pic);
            let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.layout_context.is_null() {
                inner.layout_context = pic;
                inner.layout_cookie = cookie;
            } else {
                drop(inner);
                release_layout_sink_pair(pic, cookie);
            }
        }
        ((*src_vtbl).parent.Release)(src);
    }
}

// ── ITfTextInputProcessor(Ex) Implementations ─────────────────────────────────

unsafe extern "system" fn tip_activate(
    this: *mut c_void,
    ptim: *mut c_void,
    tid: TfClientId,
) -> HRESULT {
    tip_activate_ex(this, ptim, tid, 0)
}

unsafe extern "system" fn tip_activate_ex(
    this: *mut c_void,
    ptim: *mut c_void,
    tid: TfClientId,
    _dw_flags: u32,
) -> HRESULT {
    if ptim.is_null() {
        return E_INVALIDARG;
    }
    let p_this = this as *mut LekhaniTextInputProcessor;
    let key_sink = &mut (*p_this).lp_key_sink_vtbl as *mut _ as *mut c_void;

    // Retain ThreadMgr and advise ITfKeyEventSink so Windows routes keystrokes here.
    let tm_unk = *(ptim as *const *const IUnknownVtbl);
    ((*tm_unk).AddRef)(ptim);

    let mut key_mgr: *mut c_void = std::ptr::null_mut();
    if ((*tm_unk).QueryInterface)(ptim, &IID_ITFKEYSTROKEMGR, &mut key_mgr) == S_OK
        && !key_mgr.is_null()
    {
        let km_vtbl = *(key_mgr as *const *const ITfKeystrokeMgrVtbl);
        let _ = ((*km_vtbl).AdviseKeyEventSink)(key_mgr, tid, key_sink, 1);
        ((*km_vtbl).parent.Release)(key_mgr);
    }

    let fg_now = GetForegroundWindow() as usize;
    let is_fg = fg_belongs_to_current_process(fg_now);
    let mode_msg = {
        let mut inner = (*p_this).inner.lock().unwrap_or_else(|e| e.into_inner());
        if !inner.thread_mgr.is_null() {
            let prev_vtbl = *(inner.thread_mgr as *const *const IUnknownVtbl);
            ((*prev_vtbl).Release)(inner.thread_mgr);
        }
        inner.thread_mgr = ptim;
        inner.client_id = tid;
        inner.sync_config_if_needed(true);
        // When Windows activates the Lekhani Bengali TSF profile, Bengali typing is always ON.
        inner.bengali_active = true;
        if is_fg {
            inner.publish_shared_state(false);
        }
        TsfIpcMessage::ModeChanged {
            is_bengali: true,
            layout_name: inner.active_layout_name.clone(),
            show_osd: false,
        }
    };
    if is_fg {
        send_tsf_ipc(TsfIpcMessage::TipFocus {
            fg_hwnd: fg_now,
            active: true,
        });
        send_tsf_ipc(mode_msg);
    }

    tracing::info!("Lekhani TSF TIP Activated with ClientId: {}", tid);
    S_OK
}

unsafe extern "system" fn tip_deactivate(this: *mut c_void) -> HRESULT {
    let p_this = this as *mut LekhaniTextInputProcessor;
    unadvise_layout_sink(p_this);
    let (ptim, tid, layout_name) = {
        let mut inner = (*p_this).inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.flush_learned();
        if !inner.active_composition.is_null() {
            let c_vtbl = *(inner.active_composition as *const *const IUnknownVtbl);
            ((*c_vtbl).Release)(inner.active_composition);
            inner.active_composition = std::ptr::null_mut();
        }
        inner.last_anchor = None;
        inner.last_retro_undo = None;
        inner.bengali_active = false;
        inner.session.clear_context();
        let tm = inner.thread_mgr;
        let id = inner.client_id;
        inner.thread_mgr = std::ptr::null_mut();
        inner.client_id = 0;
        (tm, id, inner.active_layout_name.clone())
    };

    if !ptim.is_null() {
        let tm_unk = *(ptim as *const *const IUnknownVtbl);
        if tid != 0 {
            let mut key_mgr: *mut c_void = std::ptr::null_mut();
            if ((*tm_unk).QueryInterface)(ptim, &IID_ITFKEYSTROKEMGR, &mut key_mgr) == S_OK
                && !key_mgr.is_null()
            {
                let km_vtbl = *(key_mgr as *const *const ITfKeystrokeMgrVtbl);
                let _ = ((*km_vtbl).UnadviseKeyEventSink)(key_mgr, tid);
                ((*km_vtbl).parent.Release)(key_mgr);
            }
        }
        ((*tm_unk).Release)(ptim);
    }

    let fg_now = GetForegroundWindow() as usize;
    let is_fg_or_none = fg_now == 0 || fg_belongs_to_current_process(fg_now);
    if is_fg_or_none {
        send_tsf_ipc(TsfIpcMessage::TipFocus {
            fg_hwnd: 0,
            active: false,
        });
        send_tsf_ipc(TsfIpcMessage::HideCandidates);
        send_tsf_ipc(TsfIpcMessage::ModeChanged {
            is_bengali: false,
            layout_name,
            show_osd: false,
        });
    }
    tracing::info!("Lekhani TSF TIP Deactivated");
    S_OK
}

// ── ITfKeyEventSink Implementations ──────────────────────────────────────────

unsafe extern "system" fn key_sink_on_set_focus(this: *mut c_void, f_foreground: BOOL) -> HRESULT {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut LekhaniTextInputProcessor;

    let msgs: Vec<TsfIpcMessage> = {
        let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
        if f_foreground == 0 {
            inner.session.clear_context();
            inner.last_anchor = None;
            inner.last_retro_undo = None;
            vec![
                TsfIpcMessage::TipFocus {
                    fg_hwnd: 0,
                    active: false,
                },
                TsfIpcMessage::HideCandidates,
            ]
        } else {
            inner.sync_config_if_needed(true);
            let fg_now = GetForegroundWindow() as usize;
            let os_bn = os_thread_is_bengali();
            inner.bengali_active = os_bn;
            if fg_belongs_to_current_process(fg_now) {
                vec![
                    TsfIpcMessage::TipFocus {
                        fg_hwnd: fg_now,
                        active: os_bn,
                    },
                    TsfIpcMessage::ModeChanged {
                        is_bengali: os_bn,
                        layout_name: inner.active_layout_name.clone(),
                        show_osd: false,
                    },
                ]
            } else {
                Vec::new()
            }
        }
    };

    if f_foreground == 0 {
        unadvise_layout_sink(base);
    }

    for m in msgs {
        send_tsf_ipc(m);
    }
    S_OK
}

struct KeyMods {
    is_alt_gr: bool,
    real_ctrl: bool,
    real_alt: bool,
    shift: bool,
    win: bool,
    caps: bool,
}

unsafe fn read_key_mods() -> KeyMods {
    let is_alt_gr = (GetKeyState(VK_RMENU as i32) & 0x8000u16 as i16) != 0;
    let l_ctrl = (GetKeyState(VK_LCONTROL as i32) & 0x8000u16 as i16) != 0;
    let r_ctrl = (GetKeyState(VK_RCONTROL as i32) & 0x8000u16 as i16) != 0;
    let l_alt = (GetKeyState(VK_LMENU as i32) & 0x8000u16 as i16) != 0;
    let shift = (GetKeyState(VK_SHIFT as i32) & 0x8000u16 as i16) != 0;
    let win = ((GetKeyState(VK_LWIN as i32) | GetKeyState(VK_RWIN as i32)) & 0x8000u16 as i16) != 0;
    let caps = (GetKeyState(VK_CAPITAL as i32) & 1) != 0;
    KeyMods {
        is_alt_gr,
        real_ctrl: r_ctrl || (l_ctrl && !is_alt_gr),
        real_alt: l_alt,
        shift,
        win,
        caps,
    }
}

fn is_toggle_key(vk: u16, mods: &KeyMods, toggle_cfg: &str) -> bool {
    if toggle_cfg.eq_ignore_ascii_case("Ctrl+Space") {
        (vk == VK_SPACE && mods.real_ctrl && !mods.real_alt && !mods.win)
            || (vk == VK_F12 && !mods.real_ctrl && !mods.shift && !mods.real_alt && !mods.win)
    } else if toggle_cfg.eq_ignore_ascii_case("Shift+Space") {
        (vk == VK_SPACE && mods.shift && !mods.real_ctrl && !mods.real_alt && !mods.win)
            || (vk == VK_F12 && !mods.real_ctrl && !mods.shift && !mods.real_alt && !mods.win)
    } else if toggle_cfg.eq_ignore_ascii_case("Right Alt")
        || toggle_cfg.eq_ignore_ascii_case("AltGr")
    {
        (vk == VK_RMENU && !mods.real_ctrl && !mods.win)
            || (vk == VK_F12 && !mods.real_ctrl && !mods.shift && !mods.real_alt && !mods.win)
    } else {
        (vk == VK_F12 && !mods.real_ctrl && !mods.shift && !mods.real_alt && !mods.win)
            || (vk == VK_SPACE && mods.real_ctrl && !mods.real_alt && !mods.win)
    }
}

fn is_sensitive_input_scope(scope: i32) -> bool {
    matches!(
        scope,
        IS_PASSWORD
            | IS_PRIVATE
            | IS_NUMERIC_PIN
            | IS_ALPHANUMERIC_PIN
            | IS_URL
            | IS_EMAIL_SMTPEMAILADDRESS
    )
}

unsafe fn query_input_scope_sensitive(context: *mut c_void, ec: TfEditCookie) -> bool {
    use windows_sys::Win32::System::Com::CoTaskMemFree;

    let ctx_vtbl = *(context as *const *const ITfContextVtbl);
    let mut prop: *mut c_void = std::ptr::null_mut();
    if ((*ctx_vtbl).GetProperty)(context, &GUID_PROP_INPUTSCOPE, &mut prop) != S_OK
        || prop.is_null()
    {
        return false;
    }

    let mut sel = TF_SELECTION {
        range: std::ptr::null_mut(),
        style: TF_SELECTIONSTYLE {
            ase: 0,
            fInterimChar: 0,
        },
    };
    let mut fetched: u32 = 0;
    let mut sensitive = false;
    if ((*ctx_vtbl).GetSelection)(context, ec, TF_DEFAULT_SELECTION, 1, &mut sel, &mut fetched)
        == S_OK
        && fetched > 0
        && !sel.range.is_null()
    {
        let prop_vtbl = *(prop as *const *const ITfReadOnlyPropertyVtbl);
        let mut var = TsfVariant::default();
        if ((*prop_vtbl).GetValue)(prop, ec, sel.range, &mut var) == S_OK && var.vt == VT_UNKNOWN {
            let punk = var.punk_val();
            if !punk.is_null() {
                let punk_vtbl = *(punk as *const *const IUnknownVtbl);
                let mut input_scope: *mut c_void = std::ptr::null_mut();
                if ((*punk_vtbl).QueryInterface)(punk, &IID_ITFINPUTSCOPE, &mut input_scope) == S_OK
                    && !input_scope.is_null()
                {
                    let is_vtbl = *(input_scope as *const *const ITfInputScopeVtbl);
                    let mut scopes: *mut i32 = std::ptr::null_mut();
                    let mut count: u32 = 0;
                    if ((*is_vtbl).GetInputScopes)(input_scope, &mut scopes, &mut count) == S_OK
                        && !scopes.is_null()
                    {
                        let slice = std::slice::from_raw_parts(scopes, count as usize);
                        sensitive = slice.iter().copied().any(is_sensitive_input_scope);
                        CoTaskMemFree(scopes as *const c_void);
                    }
                    ((*is_vtbl).parent.Release)(input_scope);
                }
                ((*punk_vtbl).Release)(punk);
            }
        }
        let r_vtbl = *(sel.range as *const *const IUnknownVtbl);
        ((*r_vtbl).Release)(sel.range);
    }

    let prop_unk = *(prop as *const *const IUnknownVtbl);
    ((*prop_unk).Release)(prop);
    sensitive
}

unsafe fn tsf_is_sensitive_input_scope(pic: *mut c_void, client_id: TfClientId) -> bool {
    if pic.is_null() || client_id == 0 {
        return false;
    }
    let mut sensitive = false;
    let es = Box::into_raw(Box::new(LekhaniEditSession {
        vtbl: &EDIT_SESSION_VTBL,
        ref_count: AtomicU32::new(1),
        alive: AtomicBool::new(true),
        context: pic,
        comp_sink: std::ptr::null_mut(),
        comp_ptr: std::ptr::null_mut(),
        text_utf16: Vec::new(),
        kind: EditSessionKind::QueryInputScope,
        anchor_out: std::ptr::null_mut(),
        surrounding_out: std::ptr::null_mut(),
        sensitive_out: &mut sensitive as *mut bool,
        replace_back: 0,
    }));
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut hr_session: HRESULT = S_OK;
    let hr_req = ((*ctx_vtbl).RequestEditSession)(
        pic,
        client_id,
        es as *mut c_void,
        TF_ES_SYNC | TF_ES_READ,
        &mut hr_session,
    );
    log_edit_session_result(EditSessionKind::QueryInputScope, hr_req, hr_session);
    (*es).alive.store(false, Ordering::Release);
    edit_session_release(es as *mut c_void);
    sensitive
}

unsafe fn is_context_disabled_or_private(pic: *mut c_void, client_id: TfClientId) -> bool {
    if pic.is_null() {
        return false;
    }
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut status = TS_STATUS::default();
    if ((*ctx_vtbl).GetStatus)(pic, &mut status) == S_OK
        && (status.dwDynamicFlags & TS_SD_READONLY) != 0
    {
        return true;
    }

    let ctx_unk = *(pic as *const *const IUnknownVtbl);
    let mut comp_mgr: *mut c_void = std::ptr::null_mut();
    if ((*ctx_unk).QueryInterface)(pic, &IID_ITFCOMPARTMENTMGR, &mut comp_mgr) == S_OK
        && !comp_mgr.is_null()
    {
        let mgr_vtbl = *(comp_mgr as *const *const ITfCompartmentMgrVtbl);
        let mut disabled = false;
        for guid in [
            &GUID_COMPARTMENT_KEYBOARD_DISABLED,
            &GUID_COMPARTMENT_EMPTYCONTEXT,
        ] {
            let mut comp: *mut c_void = std::ptr::null_mut();
            if ((*mgr_vtbl).GetCompartment)(comp_mgr, guid, &mut comp) == S_OK && !comp.is_null() {
                let comp_vtbl = *(comp as *const *const ITfCompartmentVtbl);
                let mut var = TsfVariant::default();
                if ((*comp_vtbl).GetValue)(comp, &mut var) == S_OK
                    && var.vt == VT_I4
                    && var.i32_val() != 0
                {
                    disabled = true;
                }
                ((*comp_vtbl).parent.Release)(comp);
                if disabled {
                    break;
                }
            }
        }
        ((*mgr_vtbl).parent.Release)(comp_mgr);
        if disabled {
            return true;
        }
    }

    tsf_is_sensitive_input_scope(pic, client_id)
}

unsafe extern "system" fn key_sink_on_test_key_down(
    this: *mut c_void,
    pic: *mut c_void,
    w_param: WPARAM,
    _l_param: LPARAM,
    pf_eaten: *mut BOOL,
) -> HRESULT {
    if pf_eaten.is_null() {
        return E_POINTER;
    }

    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut LekhaniTextInputProcessor;
    let vk = w_param as u16;
    let mods = read_key_mods();

    let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.sync_config_if_needed(false);

    if vk == VK_F12 && (mods.real_ctrl || mods.shift) && !mods.real_alt && !mods.win {
        *pf_eaten = 1;
        return S_OK;
    }

    if is_toggle_key(vk, &mods, &inner.config_mgr.config.general.toggle_key) {
        *pf_eaten = 1;
        return S_OK;
    }

    if !inner.bengali_active || is_context_disabled_or_private(pic, inner.client_id) {
        *pf_eaten = 0;
        return S_OK;
    }

    if inner.config_mgr.config.phonetic.enable_lps_chip_shortcut
        && mods.real_alt
        && !mods.real_ctrl
        && !mods.shift
        && !mods.win
        && (vk == 0x31 || vk == 0x32)
        && (!inner.active_composition.is_null() || inner.session.is_active())
    {
        *pf_eaten = 1;
        return S_OK;
    }

    if mods.real_ctrl && !mods.real_alt && !mods.shift && !mods.win && (0x31..=0x35).contains(&vk) {
        let target_idx = (vk - 0x31) as usize;
        if target_idx < inner.session.get_candidates().len().min(5) {
            *pf_eaten = 1;
            return S_OK;
        }
    }

    if mods.real_ctrl || mods.real_alt || mods.win {
        *pf_eaten = 0;
        return S_OK;
    }

    if vk == VK_LEFT || vk == VK_RIGHT {
        *pf_eaten = 0;
        return S_OK;
    }

    if vk == VK_BACK
        && inner.last_retro_undo.is_some()
        && inner.active_composition.is_null()
        && !inner.session.is_active()
    {
        *pf_eaten = 1;
        return S_OK;
    }

    let composing = !inner.active_composition.is_null() || inner.session.is_active();
    if composing {
        if !mods.shift && (0x31..=0x35).contains(&vk) {
            *pf_eaten = 1;
            return S_OK;
        }
        match vk {
            VK_BACK | VK_RETURN | VK_SPACE | VK_ESCAPE | VK_TAB | VK_DOWN | VK_UP => {
                *pf_eaten = 1;
                return S_OK;
            }
            _ => {}
        }
    }

    if inner.session.is_prediction_mode() {
        match vk {
            VK_TAB | VK_DOWN | VK_UP => {
                *pf_eaten = 1;
                return S_OK;
            }
            VK_SPACE | VK_RETURN if inner.session.is_prediction_navigated() => {
                *pf_eaten = 1;
                return S_OK;
            }
            _ => {}
        }
    }

    if vk_to_char(vk, mods.shift, mods.caps).is_some() {
        *pf_eaten = 1;
        return S_OK;
    }

    *pf_eaten = 0;
    S_OK
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditSessionKind {
    SetPreedit,
    CommitAndEnd,
    QueryAnchor,
    ReadSurrounding,
    ReplaceSuffix,
    QueryInputScope,
}

#[repr(C)]
struct LekhaniEditSession {
    vtbl: *const ITfEditSessionVtbl,
    ref_count: AtomicU32,
    alive: AtomicBool,
    context: *mut c_void,
    comp_sink: *mut c_void,
    comp_ptr: *mut *mut c_void,
    text_utf16: Vec<u16>,
    kind: EditSessionKind,
    anchor_out: *mut Option<[i32; 4]>,
    surrounding_out: *mut Option<String>,
    sensitive_out: *mut bool,
    replace_back: i32,
}

static EDIT_SESSION_VTBL: ITfEditSessionVtbl = ITfEditSessionVtbl {
    parent: IUnknownVtbl {
        QueryInterface: edit_session_qi,
        AddRef: edit_session_add_ref,
        Release: edit_session_release,
    },
    DoEditSession: edit_session_do,
};

unsafe extern "system" fn edit_session_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    let iid = &*riid;
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_ITFEDITSESSION) {
        *ppv = this;
        edit_session_add_ref(this);
        S_OK
    } else {
        *ppv = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn edit_session_add_ref(this: *mut c_void) -> u32 {
    let es = this as *mut LekhaniEditSession;
    (*es).ref_count.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn edit_session_release(this: *mut c_void) -> u32 {
    let es = this as *mut LekhaniEditSession;
    let prev = (*es).ref_count.fetch_sub(1, Ordering::SeqCst);
    if prev == 1 {
        let _ = Box::from_raw(es);
        0
    } else {
        prev - 1
    }
}

unsafe fn collapse_and_select_end(ctx: *mut c_void, ec: TfEditCookie, range: *mut c_void) {
    let r_vtbl = *(range as *const *const ITfRangeVtbl);
    let _ = ((*r_vtbl).Collapse)(range, ec, TF_ANCHOR_END);
    let sel = TF_SELECTION {
        range,
        style: TF_SELECTIONSTYLE {
            // Per TSF spec, a collapsed (empty) caret selection must use TF_AE_NONE (0).
            ase: TF_AE_NONE,
            fInterimChar: 0,
        },
    };
    let ctx_vtbl = *(ctx as *const *const ITfContextVtbl);
    let _ = ((*ctx_vtbl).SetSelection)(ctx, ec, 1, &sel);
}

unsafe fn normalize_rect_to_physical_dpi(
    hwnd: windows_sys::Win32::Foundation::HWND,
    rc: &mut RECT,
) -> f32 {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

    let mut scale = 1.0_f32;
    if hwnd == 0 as _ {
        return scale;
    }

    let user32_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let user32 = GetModuleHandleW(user32_name.as_ptr());
    if !user32.is_null() {
        if let Some(p_l2p) = GetProcAddress(
            user32,
            c"LogicalToPhysicalPointForPerMonitorDPI".as_ptr() as *const u8,
        ) {
            type L2PFn =
                unsafe extern "system" fn(windows_sys::Win32::Foundation::HWND, *mut POINT) -> BOOL;
            let l2p: L2PFn = std::mem::transmute(p_l2p);
            let mut tl = POINT {
                x: rc.left,
                y: rc.top,
            };
            let mut br = POINT {
                x: rc.right,
                y: rc.bottom,
            };
            if l2p(hwnd, &mut tl) != 0 && l2p(hwnd, &mut br) != 0 {
                rc.left = tl.x;
                rc.top = tl.y;
                rc.right = br.x;
                rc.bottom = br.y;
            }
        }
        if let Some(p_dpi) = GetProcAddress(user32, c"GetDpiForWindow".as_ptr() as *const u8) {
            type GetDpiFn = unsafe extern "system" fn(windows_sys::Win32::Foundation::HWND) -> u32;
            let get_dpi: GetDpiFn = std::mem::transmute(p_dpi);
            let dpi = get_dpi(hwnd);
            if dpi > 0 {
                scale = (dpi as f32 / 96.0).max(1.0);
            }
        }
    }
    scale
}

unsafe fn query_range_ext(
    ctx: *mut c_void,
    ec: TfEditCookie,
    range: *mut c_void,
) -> Option<[i32; 4]> {
    if ctx.is_null() || range.is_null() {
        return None;
    }
    let ctx_vtbl = *(ctx as *const *const ITfContextVtbl);
    let mut view: *mut c_void = std::ptr::null_mut();
    if ((*ctx_vtbl).GetActiveView)(ctx, &mut view) != S_OK || view.is_null() {
        return None;
    }
    let view_vtbl = *(view as *const *const ITfContextViewVtbl);
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut clipped: BOOL = 0;
    let hr = ((*view_vtbl).GetTextExt)(view, ec, range, &mut rc, &mut clipped);
    let mut view_hwnd: windows_sys::Win32::Foundation::HWND = 0 as _;
    let _ = ((*view_vtbl).GetWnd)(view, &mut view_hwnd);
    ((*view_vtbl).parent.Release)(view);
    if hr == S_OK && rc.right >= rc.left && rc.bottom >= rc.top && (rc.left != 0 || rc.top != 0) {
        let scale = normalize_rect_to_physical_dpi(view_hwnd, &mut rc);
        let h = rc.bottom - rc.top;
        // CUAS / IMM32 bridges (e.g. Qt) can return a 0-height point rect from CFS_POINT,
        // or fall back to an entire multi-line box. Scale thresholds to the host view's DPI.
        let max_line_h = (96.0 * scale).round() as i32;
        if h > max_line_h {
            return None;
        }
        let default_h = (22.0 * scale).round() as i32;
        let bottom = if h == 0 {
            rc.top + default_h
        } else {
            rc.bottom
        };
        Some([rc.left, rc.top, rc.right.max(rc.left + 2), bottom])
    } else {
        None
    }
}

unsafe fn insert_at_selection(ctx: *mut c_void, ec: TfEditCookie, utf16: &[u16]) {
    if utf16.is_empty() {
        return;
    }
    let ctx_vtbl = *(ctx as *const *const IUnknownVtbl);
    let mut insert_at_sel: *mut c_void = std::ptr::null_mut();
    let hr = ((*ctx_vtbl).QueryInterface)(ctx, &IID_ITFINSERTATSELECTION, &mut insert_at_sel);
    if hr == S_OK && !insert_at_sel.is_null() {
        let ias_vtbl = *(insert_at_sel as *const *const ITfInsertAtSelectionVtbl);
        let mut range: *mut c_void = std::ptr::null_mut();
        let _ = ((*ias_vtbl).InsertTextAtSelection)(
            insert_at_sel,
            ec,
            TF_IAS_NOQUERY,
            utf16.as_ptr(),
            utf16.len() as i32,
            &mut range,
        );
        if !range.is_null() {
            let r_vtbl = *(range as *const *const IUnknownVtbl);
            ((*r_vtbl).Release)(range);
        }
        ((*ias_vtbl).parent.Release)(insert_at_sel);
    }
}

unsafe fn read_surrounding_in_session(context: *mut c_void, ec: TfEditCookie) -> Option<String> {
    let ctx_vtbl = *(context as *const *const ITfContextVtbl);
    let mut sel = TF_SELECTION {
        range: std::ptr::null_mut(),
        style: TF_SELECTIONSTYLE {
            ase: 0,
            fInterimChar: 0,
        },
    };
    let mut fetched: u32 = 0;
    if ((*ctx_vtbl).GetSelection)(context, ec, TF_DEFAULT_SELECTION, 1, &mut sel, &mut fetched)
        == S_OK
        && fetched > 0
        && !sel.range.is_null()
    {
        let r_vtbl = *(sel.range as *const *const ITfRangeVtbl);
        let _ = ((*r_vtbl).Collapse)(sel.range, ec, 0); // TF_ANCHOR_START
        let mut shifted: i32 = 0;
        let mut out = None;
        if ((*r_vtbl).ShiftStart)(sel.range, ec, -64, &mut shifted, std::ptr::null()) == S_OK
            && shifted < 0
        {
            let mut buf = [0u16; 96];
            let mut cch: u32 = 0;
            if ((*r_vtbl).GetText)(
                sel.range,
                ec,
                0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut cch,
            ) == S_OK
                && cch > 0
            {
                out = Some(String::from_utf16_lossy(&buf[..cch as usize]));
            }
        }
        ((*r_vtbl).parent.Release)(sel.range);
        return out;
    }
    None
}

unsafe extern "system" fn edit_session_do(this: *mut c_void, ec: TfEditCookie) -> HRESULT {
    let es = &*(this as *mut LekhaniEditSession);
    if !es.alive.load(Ordering::Acquire) || es.context.is_null() {
        return S_OK;
    }
    let comp_slot = es.comp_ptr;
    let active_comp = if comp_slot.is_null() {
        std::ptr::null_mut()
    } else {
        *comp_slot
    };

    match es.kind {
        EditSessionKind::SetPreedit => {
            if active_comp.is_null() {
                let ctx_vtbl = *(es.context as *const *const ITfContextVtbl);
                let mut sel = TF_SELECTION {
                    range: std::ptr::null_mut(),
                    style: TF_SELECTIONSTYLE {
                        ase: 0,
                        fInterimChar: 0,
                    },
                };
                let mut fetched: u32 = 0;
                if ((*ctx_vtbl).GetSelection)(
                    es.context,
                    ec,
                    TF_DEFAULT_SELECTION,
                    1,
                    &mut sel,
                    &mut fetched,
                ) == S_OK
                    && fetched > 0
                    && !sel.range.is_null()
                {
                    let mut ctx_comp: *mut c_void = std::ptr::null_mut();
                    let hr = ((*ctx_vtbl).parent.QueryInterface)(
                        es.context,
                        &IID_ITFCONTEXTCOMPOSITION,
                        &mut ctx_comp,
                    );
                    if hr == S_OK && !ctx_comp.is_null() {
                        let cc_vtbl = *(ctx_comp as *const *const ITfContextCompositionVtbl);
                        let mut new_comp: *mut c_void = std::ptr::null_mut();
                        let hr_start = ((*cc_vtbl).StartComposition)(
                            ctx_comp,
                            ec,
                            sel.range,
                            es.comp_sink,
                            &mut new_comp,
                        );
                        if hr_start == S_OK && !new_comp.is_null() && !comp_slot.is_null() {
                            *comp_slot = new_comp;
                            let c_vtbl = *(new_comp as *const *const ITfCompositionVtbl);
                            let mut comp_range: *mut c_void = std::ptr::null_mut();
                            if ((*c_vtbl).GetRange)(new_comp, &mut comp_range) == S_OK
                                && !comp_range.is_null()
                            {
                                let r_vtbl = *(comp_range as *const *const ITfRangeVtbl);
                                let _ = ((*r_vtbl).SetText)(
                                    comp_range,
                                    ec,
                                    0,
                                    es.text_utf16.as_ptr(),
                                    es.text_utf16.len() as i32,
                                );
                                if !es.anchor_out.is_null() {
                                    *es.anchor_out = query_range_ext(es.context, ec, comp_range);
                                }
                                collapse_and_select_end(es.context, ec, comp_range);
                                ((*r_vtbl).parent.Release)(comp_range);
                            }
                        }
                        ((*cc_vtbl).parent.Release)(ctx_comp);
                    }
                    let r_vtbl = *(sel.range as *const *const IUnknownVtbl);
                    ((*r_vtbl).Release)(sel.range);
                }
            } else {
                let c_vtbl = *(active_comp as *const *const ITfCompositionVtbl);
                let mut comp_range: *mut c_void = std::ptr::null_mut();
                if ((*c_vtbl).GetRange)(active_comp, &mut comp_range) == S_OK
                    && !comp_range.is_null()
                {
                    let r_vtbl = *(comp_range as *const *const ITfRangeVtbl);
                    let _ = ((*r_vtbl).SetText)(
                        comp_range,
                        ec,
                        TF_ST_CORRECTION,
                        es.text_utf16.as_ptr(),
                        es.text_utf16.len() as i32,
                    );
                    if !es.anchor_out.is_null() {
                        *es.anchor_out = query_range_ext(es.context, ec, comp_range);
                    }
                    collapse_and_select_end(es.context, ec, comp_range);
                    ((*r_vtbl).parent.Release)(comp_range);
                }
            }
        }
        EditSessionKind::CommitAndEnd => {
            if !active_comp.is_null() {
                let c_vtbl = *(active_comp as *const *const ITfCompositionVtbl);
                let mut comp_range: *mut c_void = std::ptr::null_mut();
                if ((*c_vtbl).GetRange)(active_comp, &mut comp_range) == S_OK
                    && !comp_range.is_null()
                {
                    let r_vtbl = *(comp_range as *const *const ITfRangeVtbl);
                    let _ = ((*r_vtbl).SetText)(
                        comp_range,
                        ec,
                        0,
                        es.text_utf16.as_ptr(),
                        es.text_utf16.len() as i32,
                    );
                    collapse_and_select_end(es.context, ec, comp_range);
                    if !es.anchor_out.is_null() {
                        *es.anchor_out = query_range_ext(es.context, ec, comp_range);
                    }
                    ((*r_vtbl).parent.Release)(comp_range);
                }
                if !comp_slot.is_null() {
                    *comp_slot = std::ptr::null_mut();
                }
                let _ = ((*c_vtbl).EndComposition)(active_comp, ec);
                ((*c_vtbl).parent.Release)(active_comp);
            } else {
                insert_at_selection(es.context, ec, &es.text_utf16);
            }
            if !es.surrounding_out.is_null() {
                *es.surrounding_out = read_surrounding_in_session(es.context, ec);
            }
        }
        EditSessionKind::QueryAnchor => {
            if !active_comp.is_null() {
                let c_vtbl = *(active_comp as *const *const ITfCompositionVtbl);
                let mut comp_range: *mut c_void = std::ptr::null_mut();
                if ((*c_vtbl).GetRange)(active_comp, &mut comp_range) == S_OK
                    && !comp_range.is_null()
                {
                    let r_vtbl = *(comp_range as *const *const IUnknownVtbl);
                    if !es.anchor_out.is_null() {
                        *es.anchor_out = query_range_ext(es.context, ec, comp_range);
                    }
                    ((*r_vtbl).Release)(comp_range);
                }
            }
        }
        EditSessionKind::ReadSurrounding => {
            let ctx_vtbl = *(es.context as *const *const ITfContextVtbl);
            let mut sel = TF_SELECTION {
                range: std::ptr::null_mut(),
                style: TF_SELECTIONSTYLE {
                    ase: 0,
                    fInterimChar: 0,
                },
            };
            let mut fetched: u32 = 0;
            if ((*ctx_vtbl).GetSelection)(
                es.context,
                ec,
                TF_DEFAULT_SELECTION,
                1,
                &mut sel,
                &mut fetched,
            ) == S_OK
                && fetched > 0
                && !sel.range.is_null()
            {
                let r_vtbl = *(sel.range as *const *const ITfRangeVtbl);
                let _ = ((*r_vtbl).Collapse)(sel.range, ec, 0); // TF_ANCHOR_START
                let mut shifted: i32 = 0;
                if ((*r_vtbl).ShiftStart)(sel.range, ec, -64, &mut shifted, std::ptr::null())
                    == S_OK
                    && shifted < 0
                {
                    let mut buf = [0u16; 96];
                    let mut cch: u32 = 0;
                    if ((*r_vtbl).GetText)(
                        sel.range,
                        ec,
                        0,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut cch,
                    ) == S_OK
                        && cch > 0
                    {
                        let text = String::from_utf16_lossy(&buf[..cch as usize]);
                        if !es.surrounding_out.is_null() {
                            *es.surrounding_out = Some(text);
                        }
                    }
                }
                ((*r_vtbl).parent.Release)(sel.range);
            }
        }
        EditSessionKind::ReplaceSuffix => {
            if es.replace_back > 0 {
                let ctx_vtbl = *(es.context as *const *const ITfContextVtbl);
                let mut sel = TF_SELECTION {
                    range: std::ptr::null_mut(),
                    style: TF_SELECTIONSTYLE {
                        ase: 0,
                        fInterimChar: 0,
                    },
                };
                let mut fetched: u32 = 0;
                if ((*ctx_vtbl).GetSelection)(
                    es.context,
                    ec,
                    TF_DEFAULT_SELECTION,
                    1,
                    &mut sel,
                    &mut fetched,
                ) == S_OK
                    && fetched > 0
                    && !sel.range.is_null()
                {
                    let r_vtbl = *(sel.range as *const *const ITfRangeVtbl);
                    let _ = ((*r_vtbl).Collapse)(sel.range, ec, 0); // TF_ANCHOR_START
                    let mut shifted: i32 = 0;
                    if ((*r_vtbl).ShiftStart)(
                        sel.range,
                        ec,
                        -es.replace_back,
                        &mut shifted,
                        std::ptr::null(),
                    ) == S_OK
                        && shifted == -es.replace_back
                    {
                        let _ = ((*r_vtbl).SetText)(
                            sel.range,
                            ec,
                            TF_ST_CORRECTION,
                            es.text_utf16.as_ptr(),
                            es.text_utf16.len() as i32,
                        );
                        collapse_and_select_end(es.context, ec, sel.range);
                    }
                    ((*r_vtbl).parent.Release)(sel.range);
                }
            }
        }
        EditSessionKind::QueryInputScope => {
            if !es.sensitive_out.is_null() {
                *es.sensitive_out = query_input_scope_sensitive(es.context, ec);
            }
        }
    }
    S_OK
}

#[inline]
fn log_edit_session_result(kind: EditSessionKind, hr_req: HRESULT, hr_session: HRESULT) {
    if hr_session == TF_E_SYNCHRONOUS || hr_req == TF_E_SYNCHRONOUS {
        // Hosts may decline TF_ES_SYNC locks during reentrant/busy states.
        // We never retry async when LekhaniEditSession holds borrowed stack out-pointers.
        tracing::debug!(
            "TSF edit session {:?} declined synchronous lock (TF_E_SYNCHRONOUS)",
            kind
        );
    } else if hr_req != S_OK || hr_session != S_OK {
        tracing::debug!(
            "TSF edit session {:?} returned hr_req=0x{:08X}, hr_session=0x{:08X}",
            kind,
            hr_req as u32,
            hr_session as u32
        );
    }
}

unsafe fn run_edit_session(
    pic: *mut c_void,
    client_id: TfClientId,
    comp_sink: *mut c_void,
    comp_ptr: *mut *mut c_void,
    text: &str,
    kind: EditSessionKind,
) -> Option<[i32; 4]> {
    if pic.is_null() || client_id == 0 {
        return None;
    }
    let mut anchor: Option<[i32; 4]> = None;
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let es = Box::into_raw(Box::new(LekhaniEditSession {
        vtbl: &EDIT_SESSION_VTBL,
        ref_count: AtomicU32::new(1),
        alive: AtomicBool::new(true),
        context: pic,
        comp_sink,
        comp_ptr,
        text_utf16: utf16,
        kind,
        anchor_out: &mut anchor as *mut Option<[i32; 4]>,
        surrounding_out: std::ptr::null_mut(),
        sensitive_out: std::ptr::null_mut(),
        replace_back: 0,
    }));
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut hr_session: HRESULT = S_OK;
    let flags = if kind == EditSessionKind::QueryAnchor || kind == EditSessionKind::ReadSurrounding
    {
        TF_ES_SYNC | TF_ES_READ
    } else {
        TF_ES_SYNC | TF_ES_READWRITE
    };
    let hr_req =
        ((*ctx_vtbl).RequestEditSession)(pic, client_id, es as *mut c_void, flags, &mut hr_session);
    log_edit_session_result(kind, hr_req, hr_session);
    (*es).alive.store(false, Ordering::Release);
    edit_session_release(es as *mut c_void);
    anchor
}

unsafe fn tsf_read_surrounding(pic: *mut c_void, client_id: TfClientId) -> Option<String> {
    if pic.is_null() || client_id == 0 {
        return None;
    }
    let mut surrounding: Option<String> = None;
    let es = Box::into_raw(Box::new(LekhaniEditSession {
        vtbl: &EDIT_SESSION_VTBL,
        ref_count: AtomicU32::new(1),
        alive: AtomicBool::new(true),
        context: pic,
        comp_sink: std::ptr::null_mut(),
        comp_ptr: std::ptr::null_mut(),
        text_utf16: Vec::new(),
        kind: EditSessionKind::ReadSurrounding,
        anchor_out: std::ptr::null_mut(),
        surrounding_out: &mut surrounding as *mut Option<String>,
        sensitive_out: std::ptr::null_mut(),
        replace_back: 0,
    }));
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut hr_session: HRESULT = S_OK;
    let hr_req = ((*ctx_vtbl).RequestEditSession)(
        pic,
        client_id,
        es as *mut c_void,
        TF_ES_SYNC | TF_ES_READ,
        &mut hr_session,
    );
    log_edit_session_result(EditSessionKind::ReadSurrounding, hr_req, hr_session);
    (*es).alive.store(false, Ordering::Release);
    edit_session_release(es as *mut c_void);
    surrounding
}

unsafe fn tsf_replace_suffix(
    pic: *mut c_void,
    client_id: TfClientId,
    chars_back: usize,
    replacement: &str,
) {
    if pic.is_null() || client_id == 0 || chars_back == 0 {
        return;
    }
    let utf16: Vec<u16> = replacement.encode_utf16().collect();
    let es = Box::into_raw(Box::new(LekhaniEditSession {
        vtbl: &EDIT_SESSION_VTBL,
        ref_count: AtomicU32::new(1),
        alive: AtomicBool::new(true),
        context: pic,
        comp_sink: std::ptr::null_mut(),
        comp_ptr: std::ptr::null_mut(),
        text_utf16: utf16,
        kind: EditSessionKind::ReplaceSuffix,
        anchor_out: std::ptr::null_mut(),
        surrounding_out: std::ptr::null_mut(),
        sensitive_out: std::ptr::null_mut(),
        replace_back: chars_back as i32,
    }));
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut hr_session: HRESULT = S_OK;
    let hr_req = ((*ctx_vtbl).RequestEditSession)(
        pic,
        client_id,
        es as *mut c_void,
        TF_ES_SYNC | TF_ES_READWRITE,
        &mut hr_session,
    );
    log_edit_session_result(EditSessionKind::ReplaceSuffix, hr_req, hr_session);
    (*es).alive.store(false, Ordering::Release);
    edit_session_release(es as *mut c_void);
}

unsafe fn tsf_set_preedit(
    pic: *mut c_void,
    client_id: TfClientId,
    comp_sink: *mut c_void,
    comp_ptr: *mut *mut c_void,
    text: &str,
) -> Option<[i32; 4]> {
    run_edit_session(
        pic,
        client_id,
        comp_sink,
        comp_ptr,
        text,
        EditSessionKind::SetPreedit,
    )
}

unsafe fn tsf_commit_text_and_read(
    pic: *mut c_void,
    client_id: TfClientId,
    comp_ptr: *mut *mut c_void,
    text: &str,
    read_surrounding: bool,
) -> (Option<[i32; 4]>, Option<String>) {
    if pic.is_null() || client_id == 0 {
        return (None, None);
    }
    let mut anchor: Option<[i32; 4]> = None;
    let mut surrounding: Option<String> = None;
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let es = Box::into_raw(Box::new(LekhaniEditSession {
        vtbl: &EDIT_SESSION_VTBL,
        ref_count: AtomicU32::new(1),
        alive: AtomicBool::new(true),
        context: pic,
        comp_sink: std::ptr::null_mut(),
        comp_ptr,
        text_utf16: utf16,
        kind: EditSessionKind::CommitAndEnd,
        anchor_out: &mut anchor as *mut Option<[i32; 4]>,
        surrounding_out: if read_surrounding {
            &mut surrounding as *mut Option<String>
        } else {
            std::ptr::null_mut()
        },
        sensitive_out: std::ptr::null_mut(),
        replace_back: 0,
    }));
    let ctx_vtbl = *(pic as *const *const ITfContextVtbl);
    let mut hr_session: HRESULT = S_OK;
    let hr_req = ((*ctx_vtbl).RequestEditSession)(
        pic,
        client_id,
        es as *mut c_void,
        TF_ES_SYNC | TF_ES_READWRITE,
        &mut hr_session,
    );
    log_edit_session_result(EditSessionKind::CommitAndEnd, hr_req, hr_session);
    (*es).alive.store(false, Ordering::Release);
    edit_session_release(es as *mut c_void);
    (anchor, surrounding)
}

unsafe fn tsf_commit_text(
    pic: *mut c_void,
    client_id: TfClientId,
    comp_ptr: *mut *mut c_void,
    text: &str,
) -> Option<[i32; 4]> {
    run_edit_session(
        pic,
        client_id,
        std::ptr::null_mut(),
        comp_ptr,
        text,
        EditSessionKind::CommitAndEnd,
    )
}

unsafe extern "system" fn key_sink_on_key_down(
    this: *mut c_void,
    pic: *mut c_void,
    w_param: WPARAM,
    _l_param: LPARAM,
    pf_eaten: *mut BOOL,
) -> HRESULT {
    if pf_eaten.is_null() {
        return E_POINTER;
    }

    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_key_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut LekhaniTextInputProcessor;
    let comp_sink = &mut (*base).lp_comp_sink_vtbl as *mut _ as *mut c_void;

    let vk = w_param as u16;
    let mods = read_key_mods();
    let mut ipc_events: Vec<TsfIpcMessage> = Vec::new();
    let mut eaten = false;
    let mut deferred_switch_english: Option<(String, bool)> = None;

    if !pic.is_null() {
        ensure_layout_sink_advised(base, pic);
    }

    {
        let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.sync_config_if_needed(false);

        if vk == VK_F12 && (mods.real_ctrl || mods.shift) && !mods.real_alt && !mods.win {
            if !inner.active_composition.is_null() {
                let sel = inner.session.get_selected_index();
                if let Some(committed) =
                    lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                {
                    inner.on_commit();
                    let cid = inner.client_id;
                    let cp = &mut inner.active_composition as *mut *mut c_void;
                    tsf_commit_text(pic, cid, cp, &committed);
                }
            }
            if let Some(next_name) = inner.layout_mgr.get_next_layout(&inner.active_layout_name) {
                inner.set_layout(&next_name);
                inner.config_mgr.save();
            }
            inner.bengali_active = true;
            inner.publish_shared_state(true);
            inner.session.clear_context();
            let show_osd = inner.config_mgr.config.general.show_osd;
            ipc_events.push(TsfIpcMessage::HideCandidates);
            ipc_events.push(TsfIpcMessage::ModeChanged {
                is_bengali: true,
                layout_name: inner.active_layout_name.clone(),
                show_osd,
            });
            eaten = true;
        } else if is_toggle_key(vk, &mods, &inner.config_mgr.config.general.toggle_key) {
            if !inner.active_composition.is_null() {
                let sel = inner.session.get_selected_index();
                if let Some(committed) =
                    lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                {
                    inner.on_commit();
                    let cid = inner.client_id;
                    let cp = &mut inner.active_composition as *mut *mut c_void;
                    tsf_commit_text(pic, cid, cp, &committed);
                }
            }
            inner.session.clear_context();
            let show_osd = inner.config_mgr.config.general.show_osd;
            let layout_name = inner.active_layout_name.clone();
            // Defer OS profile switch until AFTER `inner` mutex is released to avoid
            // self-deadlock if Windows invokes `tip_deactivate` synchronously on this thread.
            deferred_switch_english = Some((layout_name, show_osd));
            eaten = true;
        } else if inner.bengali_active && is_context_disabled_or_private(pic, inner.client_id) {
            inner.session.clear_context();
            inner.last_retro_undo = None;
            ipc_events.push(TsfIpcMessage::HideCandidates);
            eaten = false;
        } else if inner.bengali_active {
            // Undo last retro-correction immediately on Backspace when idle
            if vk == VK_BACK
                && inner.active_composition.is_null()
                && !inner.session.is_active()
                && !mods.real_ctrl
                && !mods.real_alt
                && !mods.win
            {
                if let Some((orig, repl)) = inner.last_retro_undo.take() {
                    let back_utf16 = repl.encode_utf16().count() + 1;
                    let mut restored = orig.clone();
                    restored.push(' ');
                    tsf_replace_suffix(pic, inner.client_id, back_utf16, &restored);
                    inner.session.phonetic.last_committed_word = Some(orig.clone());
                    if inner.config_mgr.config.general.show_osd {
                        ipc_events.push(TsfIpcMessage::Toast {
                            title: "Reverted".to_string(),
                            subtitle: format!("{repl} → {orig}"),
                        });
                    }
                    eaten = true;
                }
            } else if vk != VK_SHIFT && vk != VK_CONTROL && vk != VK_MENU {
                inner.last_retro_undo = None;
            }
            // Alt+1 / Alt+2 applies the active LPS letter chip in-flight (opt-in)
            if eaten {
            } else if inner.config_mgr.config.phonetic.enable_lps_chip_shortcut
                && mods.real_alt
                && !mods.real_ctrl
                && !mods.shift
                && !mods.win
                && (vk == 0x31 || vk == 0x32)
                && (!inner.active_composition.is_null() || inner.session.is_active())
            {
                let alt_idx = if vk == 0x31 { 0 } else { 1 };
                if inner.session.apply_lps_chip(alt_idx) {
                    let preedit = inner.session.get_preedit_text();
                    let cid = inner.client_id;
                    let cp = &mut inner.active_composition as *mut *mut c_void;
                    let anchor = tsf_set_preedit(pic, cid, comp_sink, cp, &preedit);
                    if let Some(msg) = inner.build_candidate_ipc(anchor) {
                        ipc_events.push(msg);
                    }
                    eaten = true;
                }
            }
            // Ctrl+1..5 quick candidate selection
            else if inner.config_mgr.config.ui.show_candidates
                && mods.real_ctrl
                && !mods.real_alt
                && !mods.shift
                && !mods.win
                && (0x31..=0x35).contains(&vk)
            {
                let idx = (vk - 0x31) as usize;
                if idx < inner.session.get_candidates().len().min(5) {
                    if let Some(committed) =
                        lekhani_settings::commit_with_bigram_memory(&mut inner.session, idx)
                    {
                        inner.on_commit();
                        let cid = inner.client_id;
                        let cp = &mut inner.active_composition as *mut *mut c_void;
                        let anchor = tsf_commit_text(pic, cid, cp, &committed);
                        if inner.config_mgr.config.ui.show_candidates
                            && inner
                                .config_mgr
                                .config
                                .phonetic
                                .enable_predictive_next_words
                            && inner.session.populate_predictions()
                        {
                            if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                ipc_events.push(msg);
                            }
                        } else {
                            ipc_events.push(TsfIpcMessage::HideCandidates);
                        }
                        eaten = true;
                    }
                }
            } else if (mods.real_ctrl || mods.real_alt || mods.win)
                && !matches!(
                    vk,
                    VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_SHIFT | 0xA0 | 0xA1
                )
            {
                if !inner.active_composition.is_null() {
                    let sel = inner.session.get_selected_index();
                    let committed =
                        lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                            .unwrap_or_default();
                    let cid = inner.client_id;
                    let cp = &mut inner.active_composition as *mut *mut c_void;
                    tsf_commit_text(pic, cid, cp, &committed);
                }
                inner.session.clear_context();
                ipc_events.push(TsfIpcMessage::HideCandidates);
                eaten = false;
            } else if vk == VK_LEFT || vk == VK_RIGHT {
                if !inner.active_composition.is_null() {
                    let sel = inner.session.get_selected_index();
                    if let Some(committed) =
                        lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                    {
                        inner.on_commit();
                        let cid = inner.client_id;
                        let cp = &mut inner.active_composition as *mut *mut c_void;
                        tsf_commit_text(pic, cid, cp, &committed);
                    }
                }
                inner.session.clear_context();
                ipc_events.push(TsfIpcMessage::HideCandidates);
                eaten = false;
            } else if !inner.active_composition.is_null() || inner.session.is_active() {
                if inner.config_mgr.config.ui.show_candidates
                    && !mods.shift
                    && (0x31..=0x35).contains(&vk)
                {
                    let idx = (vk - 0x31) as usize;
                    if let Some(committed) =
                        lekhani_settings::commit_with_bigram_memory(&mut inner.session, idx)
                    {
                        inner.on_commit();
                        let cid = inner.client_id;
                        let cp = &mut inner.active_composition as *mut *mut c_void;
                        let anchor = tsf_commit_text(pic, cid, cp, &committed);
                        if inner.config_mgr.config.ui.show_candidates
                            && inner
                                .config_mgr
                                .config
                                .phonetic
                                .enable_predictive_next_words
                            && inner.session.populate_predictions()
                        {
                            if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                ipc_events.push(msg);
                            }
                        } else {
                            ipc_events.push(TsfIpcMessage::HideCandidates);
                        }
                        eaten = true;
                    }
                } else {
                    match vk {
                        VK_BACK => {
                            let consumed = inner.session.process_backspace();
                            if consumed {
                                let cid = inner.client_id;
                                let cp = &mut inner.active_composition as *mut *mut c_void;
                                let preedit = inner.session.get_preedit_text();
                                if !preedit.is_empty() {
                                    let anchor = tsf_set_preedit(pic, cid, comp_sink, cp, &preedit);
                                    if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                        ipc_events.push(msg);
                                    } else {
                                        ipc_events.push(TsfIpcMessage::HideCandidates);
                                    }
                                } else {
                                    tsf_commit_text(pic, cid, cp, "");
                                    ipc_events.push(TsfIpcMessage::HideCandidates);
                                }
                                eaten = true;
                            }
                        }
                        VK_RETURN => {
                            let sel = inner.session.get_selected_index();
                            if let Some(committed) =
                                lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                            {
                                inner.on_commit();
                                let cid = inner.client_id;
                                let cp = &mut inner.active_composition as *mut *mut c_void;
                                tsf_commit_text(pic, cid, cp, &committed);
                            }
                            ipc_events.push(TsfIpcMessage::HideCandidates);
                            eaten = true;
                        }
                        VK_SPACE => {
                            let sel = inner.session.get_selected_index();
                            if let Some(mut committed) =
                                lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                            {
                                inner.on_commit();
                                committed.push(' ');
                                let cid = inner.client_id;
                                let cp = &mut inner.active_composition as *mut *mut c_void;
                                let want_retro =
                                    inner.config_mgr.config.phonetic.enable_retro_correction
                                        && !inner
                                            .config_mgr
                                            .config
                                            .effective_classic_mode(&inner.active_layout_name);
                                let (anchor, surrounding_opt) =
                                    tsf_commit_text_and_read(pic, cid, cp, &committed, want_retro);
                                // Retro-correction (পশ্চাৎ-শোধন) using surrounding text read in the same edit session
                                if let Some(surrounding) = surrounding_opt {
                                    let trimmed = surrounding.trim_end();
                                    let trailing_ws = &surrounding[trimmed.len()..];
                                    if let Some(corr) = inner.session.get_retro_correction(trimmed)
                                    {
                                        let back_utf16 = corr.chars_to_backspace as usize
                                            + trailing_ws.encode_utf16().count();
                                        let mut repl = corr.text_to_commit;
                                        repl.push_str(trailing_ws);
                                        tsf_replace_suffix(pic, cid, back_utf16, &repl);
                                        if inner.config_mgr.config.general.show_osd {
                                            ipc_events.push(TsfIpcMessage::Toast {
                                                title: "Auto-fixed".to_string(),
                                                subtitle: format!(
                                                    "{} → {}",
                                                    corr.original_word, corr.replacement_word
                                                ),
                                            });
                                        }
                                        inner.session.phonetic.last_committed_word =
                                            Some(corr.replacement_word.clone());
                                        inner.last_retro_undo =
                                            Some((corr.original_word, corr.replacement_word));
                                    }
                                }
                                if inner.config_mgr.config.ui.show_candidates
                                    && inner
                                        .config_mgr
                                        .config
                                        .phonetic
                                        .enable_predictive_next_words
                                    && inner.session.populate_predictions()
                                {
                                    if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                        ipc_events.push(msg);
                                    }
                                } else {
                                    ipc_events.push(TsfIpcMessage::HideCandidates);
                                }
                                eaten = true;
                            }
                        }
                        VK_ESCAPE => {
                            inner.session.clear_context();
                            let cid = inner.client_id;
                            let cp = &mut inner.active_composition as *mut *mut c_void;
                            tsf_commit_text(pic, cid, cp, "");
                            ipc_events.push(TsfIpcMessage::HideCandidates);
                            eaten = true;
                        }
                        VK_TAB | VK_DOWN | VK_UP => {
                            let visible = if inner.config_mgr.config.ui.show_candidates {
                                inner.session.get_candidates().len().min(5)
                            } else {
                                0
                            };
                            if visible > 0 {
                                if vk == VK_UP || (vk == VK_TAB && mods.shift) {
                                    inner.session.select_prev();
                                    while inner.session.get_selected_index() >= visible {
                                        inner.session.select_prev();
                                    }
                                } else {
                                    inner.session.select_next();
                                    if inner.session.get_selected_index() >= visible {
                                        while inner.session.get_selected_index() != 0 {
                                            inner.session.select_next();
                                        }
                                    }
                                }
                                let preedit = inner.session.get_preedit_text();
                                let cid = inner.client_id;
                                let cp = &mut inner.active_composition as *mut *mut c_void;
                                let anchor = tsf_set_preedit(pic, cid, comp_sink, cp, &preedit);
                                if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                    ipc_events.push(msg);
                                }
                                eaten = true;
                            }
                        }
                        _ => {}
                    }
                }
            } else if inner.config_mgr.config.ui.show_candidates
                && inner.session.is_prediction_mode()
            {
                let visible = inner.session.get_candidates().len().min(5);
                match vk {
                    VK_TAB | VK_DOWN | VK_UP if visible > 0 => {
                        if vk == VK_UP || (vk == VK_TAB && mods.shift) {
                            inner.session.select_prev();
                            while inner.session.get_selected_index() >= visible {
                                inner.session.select_prev();
                            }
                        } else {
                            inner.session.select_next();
                            if inner.session.get_selected_index() >= visible {
                                while inner.session.get_selected_index() != 0 {
                                    inner.session.select_next();
                                }
                            }
                        }
                        if let Some(msg) = inner.build_candidate_ipc(None) {
                            ipc_events.push(msg);
                        }
                        eaten = true;
                    }
                    VK_SPACE if inner.session.is_prediction_navigated() => {
                        let idx = inner.session.get_selected_index();
                        if let Some(mut committed) =
                            lekhani_settings::commit_with_bigram_memory(&mut inner.session, idx)
                        {
                            inner.on_commit();
                            committed.push(' ');
                            let cid = inner.client_id;
                            let cp = &mut inner.active_composition as *mut *mut c_void;
                            let anchor = tsf_commit_text(pic, cid, cp, &committed);
                            if inner.config_mgr.config.ui.show_candidates
                                && inner
                                    .config_mgr
                                    .config
                                    .phonetic
                                    .enable_predictive_next_words
                                && inner.session.populate_predictions()
                            {
                                if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                    ipc_events.push(msg);
                                }
                            } else {
                                ipc_events.push(TsfIpcMessage::HideCandidates);
                            }
                            eaten = true;
                        }
                    }
                    VK_RETURN if inner.session.is_prediction_navigated() => {
                        let idx = inner.session.get_selected_index();
                        if let Some(committed) =
                            lekhani_settings::commit_with_bigram_memory(&mut inner.session, idx)
                        {
                            inner.on_commit();
                            let cid = inner.client_id;
                            let cp = &mut inner.active_composition as *mut *mut c_void;
                            tsf_commit_text(pic, cid, cp, &committed);
                            ipc_events.push(TsfIpcMessage::HideCandidates);
                            eaten = true;
                        }
                    }
                    _ => {
                        inner.session.reset();
                        ipc_events.push(TsfIpcMessage::HideCandidates);
                    }
                }
            }

            if !eaten {
                if let Some(ch) = vk_to_char(vk, mods.shift, mods.caps) {
                    // Seed preceding word from document when starting composition with empty context
                    if !inner.session.is_active()
                        && inner.session.phonetic.last_committed_word.is_none()
                    {
                        if let Some(surrounding) = tsf_read_surrounding(pic, inner.client_id) {
                            if let Some(prev) = surrounding
                                .trim_end()
                                .split([' ', '\t', '\n', '।', '?', '!'])
                                .next_back()
                                .filter(|w| !w.is_empty())
                            {
                                inner.session.phonetic.last_committed_word = Some(prev.to_string());
                            }
                        }
                    }
                    let keycode = inner.mapper.map_keyval(ch as u32);
                    let mut mod_mask = 0;
                    if mods.shift {
                        mod_mask |= MODIFIER_SHIFT;
                    }
                    if mods.is_alt_gr {
                        mod_mask |= MODIFIER_ALT_GR;
                    }
                    let consumed = inner.session.process_key(keycode, mod_mask);
                    if consumed {
                        let preedit = inner.session.get_preedit_text();
                        if !preedit.is_empty() {
                            let cid = inner.client_id;
                            let cp = &mut inner.active_composition as *mut *mut c_void;
                            let anchor = tsf_set_preedit(pic, cid, comp_sink, cp, &preedit);
                            if let Some(msg) = inner.build_candidate_ipc(anchor) {
                                ipc_events.push(msg);
                            } else {
                                ipc_events.push(TsfIpcMessage::HideCandidates);
                            }
                            eaten = true;
                        }
                    } else if !inner.active_composition.is_null() {
                        let sel = inner.session.get_selected_index();
                        let committed =
                            lekhani_settings::commit_with_bigram_memory(&mut inner.session, sel)
                                .unwrap_or_default();
                        let cid = inner.client_id;
                        let cp = &mut inner.active_composition as *mut *mut c_void;
                        tsf_commit_text(pic, cid, cp, &committed);
                        ipc_events.push(TsfIpcMessage::HideCandidates);
                    }
                }
            }
        }
    }

    if let Some((layout_name, show_osd)) = deferred_switch_english {
        let switched = switch_os_to_english();
        let new_active = {
            let mut inner = (*base).inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.bengali_active = if switched {
                false
            } else {
                !inner.bengali_active
            };
            inner.publish_shared_state(false);
            inner.bengali_active
        };
        if switched {
            ipc_events.push(TsfIpcMessage::TipFocus {
                fg_hwnd: 0,
                active: false,
            });
        }
        ipc_events.push(TsfIpcMessage::HideCandidates);
        ipc_events.push(TsfIpcMessage::ModeChanged {
            is_bengali: new_active,
            layout_name,
            show_osd,
        });
    }

    for msg in ipc_events {
        send_tsf_ipc(msg);
    }

    *pf_eaten = if eaten { 1 } else { 0 };
    S_OK
}

unsafe extern "system" fn key_sink_on_test_key_up(
    _this: *mut c_void,
    _pic: *mut c_void,
    _w_param: WPARAM,
    _l_param: LPARAM,
    pf_eaten: *mut BOOL,
) -> HRESULT {
    if !pf_eaten.is_null() {
        *pf_eaten = 0;
    }
    S_OK
}

unsafe extern "system" fn key_sink_on_key_up(
    _this: *mut c_void,
    _pic: *mut c_void,
    _w_param: WPARAM,
    _l_param: LPARAM,
    pf_eaten: *mut BOOL,
) -> HRESULT {
    if !pf_eaten.is_null() {
        *pf_eaten = 0;
    }
    S_OK
}

unsafe extern "system" fn key_sink_on_preserved_key(
    _this: *mut c_void,
    _pic: *mut c_void,
    _rguid: *const GUID,
    pf_eaten: *mut BOOL,
) -> HRESULT {
    if !pf_eaten.is_null() {
        *pf_eaten = 0;
    }
    S_OK
}

// ── ITfCompositionSink Implementation ────────────────────────────────────────

unsafe extern "system" fn layout_sink_on_layout_change(
    this: *mut c_void,
    pic: *mut c_void,
    lcode: i32,
    _p_view: *mut c_void,
) -> HRESULT {
    if lcode != TF_LC_CHANGE || pic.is_null() {
        return S_OK;
    }
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_layout_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut LekhaniTextInputProcessor;

    // Use try_lock so synchronous OnLayoutChange callbacks inside an active key_down edit session
    // never deadlock; we only refresh asynchronously after Chromium/Electron/Firefox DOM reflows.
    let query_args = {
        let Ok(inner) = (*base).inner.try_lock() else {
            return S_OK;
        };
        if !inner.bengali_active
            || !inner.config_mgr.config.ui.show_candidates
            || inner.active_composition.is_null()
            || inner.client_id == 0
        {
            return S_OK;
        }
        let c_unk = *(inner.active_composition as *const *const IUnknownVtbl);
        ((*c_unk).AddRef)(inner.active_composition);
        (inner.client_id, inner.active_composition, inner.last_anchor)
    };

    let mut comp_slot = query_args.1;
    let new_anchor = run_edit_session(
        pic,
        query_args.0,
        std::ptr::null_mut(),
        &mut comp_slot as *mut *mut c_void,
        "",
        EditSessionKind::QueryAnchor,
    );
    if !comp_slot.is_null() {
        let c_unk = *(comp_slot as *const *const IUnknownVtbl);
        ((*c_unk).Release)(comp_slot);
    }

    if let Some(rc) = new_anchor {
        if Some(rc) != query_args.2 {
            let msg_opt = {
                let Ok(mut inner) = (*base).inner.try_lock() else {
                    return S_OK;
                };
                if inner.active_composition.is_null() {
                    None
                } else {
                    inner.last_anchor = Some(rc);
                    inner.build_candidate_ipc(Some(rc))
                }
            };
            if let Some(msg) = msg_opt {
                send_tsf_ipc(msg);
            }
        }
    }
    S_OK
}

unsafe extern "system" fn comp_sink_on_composition_terminated(
    this: *mut c_void,
    _ec_write: TfEditCookie,
    p_composition: *mut c_void,
) -> HRESULT {
    let offset = std::mem::offset_of!(LekhaniTextInputProcessor, lp_comp_sink_vtbl);
    let base = (this as *mut u8).sub(offset) as *mut LekhaniTextInputProcessor;
    let mut cleared = false;
    if let Ok(mut inner) = (*base).inner.try_lock() {
        if !inner.active_composition.is_null()
            && (p_composition.is_null() || p_composition == inner.active_composition)
        {
            let comp = inner.active_composition;
            inner.active_composition = std::ptr::null_mut();
            inner.last_anchor = None;
            inner.session.clear_context();
            cleared = true;
            drop(inner);
            let c_vtbl = *(comp as *const *const IUnknownVtbl);
            ((*c_vtbl).Release)(comp);
        }
    }
    if cleared {
        send_tsf_ipc(TsfIpcMessage::HideCandidates);
    }
    S_OK
}

fn vk_to_char(vk: u16, shift: bool, caps: bool) -> Option<char> {
    unsafe {
        let mut key_state = [0u8; 256];
        if GetKeyboardState(key_state.as_mut_ptr()) != 0 {
            key_state[VK_SHIFT as usize] = if shift { 0x80 } else { 0 };
            key_state[VK_CAPITAL as usize] = if caps { 0x01 } else { 0 };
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
            // Only consult ToUnicodeEx when the underlying HKL is non-Bengali (primary LANGID != 0x45),
            // preserving dead-key buffers via flag 4 and respecting QWERTZ/AZERTY/UK hardware layouts.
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
    map_vk(vk, shift, caps)
}

fn map_vk(vk: u16, shift: bool, caps: bool) -> Option<char> {
    match vk {
        0x41..=0x5A => {
            let base = (vk - 0x41) as u8;
            if shift ^ caps {
                Some((b'A' + base) as char)
            } else {
                Some((b'a' + base) as char)
            }
        }
        0x30..=0x39 => {
            if shift {
                let shift_digits = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
                Some(shift_digits[(vk - 0x30) as usize])
            } else {
                Some((b'0' + (vk - 0x30) as u8) as char)
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edit_session_dead_guard_never_derefs_dangling() {
        // Simulate a host (e.g. SearchHost/Chrome) invoking DoEditSession *after*
        // RequestEditSession already returned and stack pointers are gone.
        let mut es = LekhaniEditSession {
            vtbl: &EDIT_SESSION_VTBL,
            ref_count: AtomicU32::new(1),
            alive: AtomicBool::new(false),
            context: 0xDEAD_BEEF as *mut c_void, // intentionally invalid pointer
            comp_sink: std::ptr::null_mut(),
            comp_ptr: 0xDEAD_BEEF as *mut *mut c_void,
            text_utf16: vec![b'a' as u16],
            kind: EditSessionKind::CommitAndEnd,
            anchor_out: 0xDEAD_BEEF as *mut Option<[i32; 4]>,
            surrounding_out: 0xDEAD_BEEF as *mut Option<String>,
            sensitive_out: std::ptr::null_mut(),
            replace_back: 5,
        };
        let hr = unsafe { edit_session_do((&mut es as *mut LekhaniEditSession).cast(), 1) };
        assert_eq!(hr, S_OK);
    }

    #[test]
    fn test_normalize_rect_null_hwnd_and_negative_monitor_coords() {
        let mut rc = RECT {
            left: -1920,
            top: -120,
            right: -1910,
            bottom: -98,
        };
        let scale = unsafe { normalize_rect_to_physical_dpi(0 as _, &mut rc) };
        assert_eq!(scale, 1.0);
        assert_eq!(rc.left, -1920);
        assert_eq!(rc.top, -120);
        assert_eq!(rc.right, -1910);
        assert_eq!(rc.bottom, -98);
    }

    #[test]
    fn test_vk_map_edge_cases() {
        // Shift + Caps xor logic
        assert_eq!(map_vk(0x41, false, false), Some('a'));
        assert_eq!(map_vk(0x41, true, false), Some('A'));
        assert_eq!(map_vk(0x41, false, true), Some('A'));
        assert_eq!(map_vk(0x41, true, true), Some('a'));
        // Digits with/without Shift
        assert_eq!(map_vk(0x31, false, false), Some('1'));
        assert_eq!(map_vk(0x31, true, false), Some('!'));
        // Out-of-range VKs return None cleanly
        assert_eq!(map_vk(0x00, false, false), None);
        assert_eq!(map_vk(0xFFFF, true, true), None);
    }
}
