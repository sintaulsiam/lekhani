//! Native Windows Floating Topbar Pill (Pure Win32 + DWM, Zero Slint)
//! Draggable, non-activating `WS_EX_NOACTIVATE` pill at the top of the screen:
//!   [ Mode: বাংলা / EN ]  [ Active Layout ]  [ Settings ]

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
    DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect, PostMessageW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HTCAPTION, HWND_TOPMOST, MF_SEPARATOR, MF_STRING,
    MSG, SM_CXSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_NCLBUTTONDOWN,
    WM_PAINT, WM_RBUTTONUP, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const WM_TOPBAR_UPDATE: u32 = WM_USER + 201;
const WM_TOPBAR_VISIBILITY: u32 = WM_USER + 202;

const ID_TOPBAR_TOGGLE_MODE: usize = 2001;
const ID_TOPBAR_SWITCH_TRAY: usize = 2002;
const ID_TOPBAR_HIDE: usize = 2003;
const ID_TOPBAR_SETTINGS: usize = 2004;
const ID_TOPBAR_EXIT: usize = 2005;

#[derive(Clone)]
struct TopbarState {
    is_bengali: bool,
    layout_name: String,
}

static TOPBAR_STATE: Mutex<Option<TopbarState>> = Mutex::new(None);
static TOPBAR_HWND: Mutex<Option<usize>> = Mutex::new(None);
static TOPBAR_VISIBLE: AtomicBool = AtomicBool::new(true);

unsafe fn get_dpi(hwnd: HWND) -> u32 {
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    let dpi = GetDpiForWindow(hwnd);
    if dpi > 0 {
        dpi
    } else {
        96
    }
}

unsafe fn apply_dwm_pill_style(hwnd: HWND) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    let lib = LoadLibraryA(c"dwmapi.dll".as_ptr() as *const u8);
    if lib != 0 as _ {
        if let Some(dwm_set_attr) =
            GetProcAddress(lib, c"DwmSetWindowAttribute".as_ptr() as *const u8)
        {
            type DwmSetAttrFn =
                unsafe extern "system" fn(HWND, u32, *const std::ffi::c_void, u32) -> i32;
            let set_attr: DwmSetAttrFn = std::mem::transmute(dwm_set_attr);
            let dark_val: u32 = 1;
            set_attr(
                hwnd,
                20,
                &dark_val as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let corner_pref: u32 = 2; // DWMWCP_ROUND
            set_attr(
                hwnd,
                33,
                &corner_pref as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

fn short_layout_label(name: &str) -> &str {
    if name.contains("LPS") {
        "LPS"
    } else if name.contains("Avro") {
        "Avro"
    } else if name.contains("Probaho") {
        "Probaho"
    } else if name.contains("National") || name.contains("Jatiya") {
        "National"
    } else if name.contains("Probhat") {
        "Probhat"
    } else if name.contains("UniJoy") {
        "UniJoy"
    } else {
        name
    }
}

unsafe extern "system" fn topbar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_TOPBAR_UPDATE => {
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_TOPBAR_VISIBILITY => {
            let show = wparam != 0;
            if show {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE_AND_SIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut rc);
            let width = rc.right - rc.left;
            let x = (lparam & 0xFFFF) as i16 as i32;

            let dpi = get_dpi(hwnd);
            let scale = dpi as f32 / 96.0;
            let mode_zone_w = (76.0 * scale) as i32;
            let gear_zone_x = width - (38.0 * scale) as i32;

            if x <= mode_zone_w {
                let next_bn = !TOPBAR_STATE
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.is_bengali))
                    .unwrap_or(false);
                crate::win_hook::set_bengali_mode(next_bn);
            } else if x >= gear_zone_x {
                crate::win_tray::open_settings();
            } else {
                // Drag the pill by its middle layout area
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
            }
            0
        }
        WM_RBUTTONUP => {
            let is_bn = TOPBAR_STATE
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.is_bengali))
                .unwrap_or(false);
            let toggle_label: Vec<u16> = if is_bn {
                "Switch to English (F12)\0".encode_utf16().collect()
            } else {
                "Switch to Bengali (F12)\0".encode_utf16().collect()
            };
            let switch_tray_label: Vec<u16> = "Switch to System Tray\0".encode_utf16().collect();
            let hide_label: Vec<u16> = "Hide Indicator\0".encode_utf16().collect();
            let settings_label: Vec<u16> = "Settings...\0".encode_utf16().collect();
            let exit_label: Vec<u16> = "Exit Lekhani\0".encode_utf16().collect();

            let hmenu = CreatePopupMenu();
            AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TOPBAR_TOGGLE_MODE,
                toggle_label.as_ptr(),
            );
            AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TOPBAR_SWITCH_TRAY,
                switch_tray_label.as_ptr(),
            );
            AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_HIDE, hide_label.as_ptr());
            AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TOPBAR_SETTINGS,
                settings_label.as_ptr(),
            );
            AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_EXIT, exit_label.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            ) as usize;
            DestroyMenu(hmenu);

            match cmd {
                ID_TOPBAR_TOGGLE_MODE => crate::win_hook::toggle_bengali_mode(),
                ID_TOPBAR_SWITCH_TRAY => crate::switch_windows_indicator_mode(
                    lekhani_settings::WindowsIndicatorMode::Tray,
                ),
                ID_TOPBAR_HIDE => crate::switch_windows_indicator_mode(
                    lekhani_settings::WindowsIndicatorMode::Hidden,
                ),
                ID_TOPBAR_SETTINGS => crate::win_tray::open_settings(),
                ID_TOPBAR_EXIT => {
                    PostQuitMessage(0);
                    std::process::exit(0);
                }
                _ => {}
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);

            let dpi = get_dpi(hwnd);
            let scale = dpi as f32 / 96.0;
            let pad = (4.0 * scale) as i32;
            let mode_w = (72.0 * scale) as i32;
            let gear_w = (34.0 * scale) as i32;
            let radius = (10.0 * scale) as i32;

            let bg_brush = CreateSolidBrush(0x0015_100D); // #0D1015 (BGR)
            FillRect(hdc, &rc, bg_brush);

            // Subtle Windows 11-style 1px border around pill
            let pill_pen = CreatePen(PS_SOLID as i32, 1, 0x0038_2B24);
            let old_pill_brush = SelectObject(hdc, bg_brush as _);
            let old_pill_pen = SelectObject(hdc, pill_pen as _);
            RoundRect(hdc, 0, 0, rc.right, rc.bottom, radius, radius);
            SelectObject(hdc, old_pill_brush);
            SelectObject(hdc, old_pill_pen);
            DeleteObject(pill_pen as _);
            DeleteObject(bg_brush as _);

            let state = TOPBAR_STATE
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .unwrap_or(TopbarState {
                    is_bengali: false,
                    layout_name: "Avro Phonetic".to_string(),
                });

            SetBkMode(hdc, TRANSPARENT as i32);

            // 1. Mode badge (Emerald when Bengali, Slate when EN)
            let mode_color = if state.is_bengali {
                0x0081_B910 // #10B981
            } else {
                0x0033_251E // #1E2533
            };
            let mode_brush = CreateSolidBrush(mode_color);
            let mode_pen = CreatePen(PS_SOLID as i32, 1, mode_color);
            let old_brush = SelectObject(hdc, mode_brush as _);
            let old_pen = SelectObject(hdc, mode_pen as _);
            RoundRect(hdc, pad, pad, pad + mode_w, rc.bottom - pad, radius, radius);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(mode_brush as _);
            DeleteObject(mode_pen as _);

            let font_h = -(13.0 * scale) as i32;
            let mut face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            let font = CreateFontW(
                font_h,
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                face.as_mut_ptr(),
            );
            let old_font = SelectObject(hdc, font as _);

            // Mode text
            SetTextColor(hdc, 0x00FF_FFFF);
            let mut mode_rc = RECT {
                left: pad,
                top: pad,
                right: pad + mode_w,
                bottom: rc.bottom - pad,
            };
            let mut mode_wstr: Vec<u16> = if state.is_bengali {
                "বাংলা\0"
            } else {
                "EN\0"
            }
            .encode_utf16()
            .collect();
            DrawTextW(
                hdc,
                mode_wstr.as_mut_ptr(),
                -1,
                &mut mode_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // 2. Active layout label (middle)
            SetTextColor(hdc, 0x00F5_F0ED);
            let mut mid_rc = RECT {
                left: pad + mode_w + pad,
                top: 0,
                right: rc.right - gear_w - pad,
                bottom: rc.bottom,
            };
            let short = short_layout_label(&state.layout_name);
            let mut mid_wstr: Vec<u16> = format!("{short}\0").encode_utf16().collect();
            DrawTextW(
                hdc,
                mid_wstr.as_mut_ptr(),
                -1,
                &mut mid_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // 3. Settings button (clean geometric menu dots, avoids emoji font inconsistency)
            SetTextColor(hdc, 0x00A2_938A);
            let mut gear_rc = RECT {
                left: rc.right - gear_w - pad,
                top: 0,
                right: rc.right - pad,
                bottom: rc.bottom,
            };
            let mut gear_wstr: Vec<u16> = "•••\0".encode_utf16().collect();
            DrawTextW(
                hdc,
                gear_wstr.as_mut_ptr(),
                -1,
                &mut gear_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            SelectObject(hdc, old_font);
            DeleteObject(font as _);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

const SWP_NOMOVE_AND_SIZE: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;

pub fn spawn_windows_topbar(initial_layout: String, initial_visible: bool) {
    TOPBAR_VISIBLE.store(initial_visible, Ordering::SeqCst);
    *TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(TopbarState {
        is_bengali: false,
        layout_name: initial_layout,
    });

    std::thread::spawn(move || unsafe {
        let class_name: Vec<u16> = "LekhaniTopbarPill\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(topbar_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: 0 as _,
            hIcon: 0 as _,
            hCursor: 0 as _,
            hbrBackground: 0 as _,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let pill_w = 236;
        let pill_h = 36;
        let x = (screen_w - pill_w) / 2;
        let y = 12;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            x,
            y,
            pill_w,
            pill_h,
            0 as _,
            0 as _,
            0 as _,
            std::ptr::null(),
        );
        if hwnd == 0 as _ {
            return;
        }
        apply_dwm_pill_style(hwnd);
        *TOPBAR_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);

        if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
            ShowWindow(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
            );
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn update_topbar_status(is_bengali: bool, layout_name: &str) {
    if let Ok(mut guard) = TOPBAR_STATE.lock() {
        if let Some(ref mut st) = *guard {
            st.is_bengali = is_bengali;
            st.layout_name = layout_name.to_string();
        }
    }
    if let Ok(guard) = TOPBAR_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_TOPBAR_UPDATE, 0, 0);
            }
        }
    }
}

pub fn update_topbar_layout(layout_name: &str) {
    if let Ok(mut guard) = TOPBAR_STATE.lock() {
        if let Some(ref mut st) = *guard {
            st.layout_name = layout_name.to_string();
        }
    }
    if let Ok(guard) = TOPBAR_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_TOPBAR_UPDATE, 0, 0);
            }
        }
    }
}

pub fn set_topbar_visible(visible: bool) {
    TOPBAR_VISIBLE.store(visible, Ordering::SeqCst);
    if let Ok(guard) = TOPBAR_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(
                    hwnd_val as HWND,
                    WM_TOPBAR_VISIBILITY,
                    if visible { 1 } else { 0 },
                    0,
                );
            }
        }
    }
}
