//! Native Windows Floating Mode-Switch On-Screen Display (OSD / HUD Toast)
//! Displays a transient, modern HUD confirming language mode toggles (e.g. বাংলা / English).

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MonitorFromWindow,
    RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, DT_CENTER, DT_SINGLELINE,
    DT_VCENTER, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT,
    TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, KillTimer, PostMessageW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND, WM_PAINT, WM_TIMER, WM_USER, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const OSD_TIMER_ID: usize = 0x105D;
const OSD_DURATION_MS: u32 = 850;
const WM_OSD_SHOW: u32 = WM_USER + 101;
const WM_OSD_HIDE: u32 = WM_USER + 102;

#[derive(Clone, Default)]
struct OsdData {
    title: String,
    subtitle: String,
    is_bengali: bool,
}

static OSD_DATA: Mutex<Option<OsdData>> = Mutex::new(None);
static OSD_HWND: Mutex<Option<usize>> = Mutex::new(None);
static OSD_DARK_MODE: AtomicBool = AtomicBool::new(true);
static OSD_HAS_DWM_CORNERS: AtomicBool = AtomicBool::new(false);

pub fn set_dark_mode(dark: bool) {
    OSD_DARK_MODE.store(dark, Ordering::SeqCst);
}

pub struct OsdWindow {
    pub hwnd: HWND,
}

unsafe impl Send for OsdWindow {}
unsafe impl Sync for OsdWindow {}

unsafe fn get_osd_dpi(hwnd: HWND) -> u32 {
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    let dpi = GetDpiForWindow(hwnd);
    if dpi > 0 {
        return dpi;
    }
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, ReleaseDC, LOGPIXELSY};
    let hdc = GetDC(hwnd);
    if hdc != 0 as _ {
        let dpi = GetDeviceCaps(hdc, LOGPIXELSY as _);
        ReleaseDC(hwnd, hdc);
        if dpi > 0 {
            return dpi as u32;
        }
    }
    96
}

unsafe fn apply_dwm_osd_styling(hwnd: HWND, dark: bool, is_bengali: bool) -> bool {
    let mut has_dwm_corners = false;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    let lib = LoadLibraryA(c"dwmapi.dll".as_ptr() as *const u8);
    if lib != 0 as _ {
        let fn_ptr = GetProcAddress(lib, c"DwmSetWindowAttribute".as_ptr() as *const u8);
        if let Some(dwm_set_attr) = fn_ptr {
            type DwmSetAttrFn =
                unsafe extern "system" fn(HWND, u32, *const std::ffi::c_void, u32) -> i32;
            let set_attr: DwmSetAttrFn = std::mem::transmute(dwm_set_attr);

            // DWMWA_USE_IMMERSIVE_DARK_MODE (20)
            let dark_val: u32 = if dark { 1 } else { 0 };
            set_attr(
                hwnd,
                20,
                &dark_val as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );

            // DWMWA_WINDOW_CORNER_PREFERENCE (33): DWMWCP_ROUND (2)
            let corner_pref: u32 = 2;
            let res = set_attr(
                hwnd,
                33,
                &corner_pref as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            if res == 0 {
                has_dwm_corners = true;
            }

            // DWMWA_BORDER_COLOR (34): Emerald accent when Bengali is active, slate otherwise
            let border_color: u32 = if is_bengali {
                0x0081B910 // #10B981
            } else if dark {
                0x0046372C
            } else {
                0x00E1D5CB
            };
            set_attr(
                hwnd,
                34,
                &border_color as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        FreeLibrary(lib);
    }
    has_dwm_corners
}

impl OsdWindow {
    pub fn ensure_global() -> Option<Self> {
        if let Some(hwnd) = *OSD_HWND.lock().unwrap_or_else(|e| e.into_inner()) {
            if hwnd != 0 {
                return Some(Self { hwnd: hwnd as HWND });
            }
        }
        Self::new()
    }

    pub fn new() -> Option<Self> {
        if let Some(hwnd) = *OSD_HWND.lock().unwrap_or_else(|e| e.into_inner()) {
            if hwnd != 0 {
                return Some(Self { hwnd: hwnd as HWND });
            }
        }
        let (tx, rx) = std::sync::mpsc::channel::<Option<usize>>();
        std::thread::spawn(move || unsafe {
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            let hmod = GetModuleHandleW(std::ptr::null());

            let class_name: Vec<u16> = "LekhaniOsdWin\0".encode_utf16().collect();
            let wnd_class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(osd_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hmod,
                hIcon: 0 as _,
                hCursor: 0 as _,
                hbrBackground: 0 as _,
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wnd_class);

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                240,
                54,
                0 as _,
                0 as _,
                hmod,
                std::ptr::null(),
            );

            if hwnd == 0 as _ {
                let _ = tx.send(None);
                return;
            }

            let has_dwm_corners =
                apply_dwm_osd_styling(hwnd, OSD_DARK_MODE.load(Ordering::SeqCst), false);
            OSD_HAS_DWM_CORNERS.store(has_dwm_corners, Ordering::SeqCst);
            *OSD_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);
            let _ = tx.send(Some(hwnd as usize));

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });

        rx.recv().ok().flatten().map(|hwnd_val| Self {
            hwnd: hwnd_val as HWND,
        })
    }

    /// Show the mode-switch OSD HUD with the given layout title and language state (non-blocking)
    pub fn show(&self, title: &str, subtitle: &str, is_bengali: bool) {
        {
            let mut data = OSD_DATA.lock().unwrap_or_else(|e| e.into_inner());
            *data = Some(OsdData {
                title: title.to_string(),
                subtitle: subtitle.to_string(),
                is_bengali,
            });
        }
        unsafe {
            PostMessageW(self.hwnd, WM_OSD_SHOW, 0, 0);
        }
    }

    #[allow(dead_code)]
    pub fn hide(&self) {
        {
            let mut data = OSD_DATA.lock().unwrap_or_else(|e| e.into_inner());
            *data = None;
        }
        unsafe {
            PostMessageW(self.hwnd, WM_OSD_HIDE, 0, 0);
        }
    }
}

unsafe fn perform_osd_show(hwnd: HWND) {
    let scale = (get_osd_dpi(hwnd) as f32 / 96.0).max(1.0);
    let width = (240.0 * scale).round() as i32;
    let height = (54.0 * scale).round() as i32;

    // Target the active monitor where the foreground window is located
    let fg_hwnd = GetForegroundWindow();
    let mut monitor_info: MONITORINFO = std::mem::zeroed();
    monitor_info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;

    let h_monitor = if fg_hwnd != 0 as _ {
        MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST)
    } else {
        let pt = POINT { x: 0, y: 0 };
        MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY)
    };

    let (work_left, work_top, work_right, work_bottom) =
        if h_monitor != 0 as _ && GetMonitorInfoW(h_monitor, &mut monitor_info) != 0 {
            (
                monitor_info.rcWork.left,
                monitor_info.rcWork.top,
                monitor_info.rcWork.right,
                monitor_info.rcWork.bottom,
            )
        } else {
            (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            )
        };

    let work_w = work_right - work_left;
    let work_h = work_bottom - work_top;

    // Centered horizontally, positioned ~15% from the bottom of the active monitor
    let pos_x = work_left + (work_w - width) / 2;
    let pos_y = work_bottom - (work_h / 5) - height;

    let dark = OSD_DARK_MODE.load(Ordering::SeqCst);
    let is_bengali = OSD_DATA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|d| d.is_bengali);
    let has_dwm_corners = apply_dwm_osd_styling(hwnd, dark, is_bengali);
    OSD_HAS_DWM_CORNERS.store(has_dwm_corners, Ordering::SeqCst);

    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        pos_x,
        pos_y,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );

    if has_dwm_corners {
        SetWindowRgn(hwnd, 0 as _, 1);
    } else {
        let corner_r = (10.0 * scale).round() as i32;
        let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, corner_r, corner_r);
        if rgn != 0 as _ {
            SetWindowRgn(hwnd, rgn, 1);
        }
    }

    InvalidateRect(hwnd, std::ptr::null(), 1);

    // Reset auto-hide timer
    KillTimer(hwnd, OSD_TIMER_ID);
    SetTimer(hwnd, OSD_TIMER_ID, OSD_DURATION_MS, None);
}

#[allow(dead_code)]
pub fn show_global_osd(title: &str, subtitle: &str, is_bengali: bool) {
    if let Ok(guard) = OSD_HWND.lock() {
        if let Some(hwnd) = *guard {
            let osd = OsdWindow { hwnd: hwnd as HWND };
            osd.show(title, subtitle, is_bengali);
        }
    }
}

unsafe extern "system" fn osd_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_OSD_SHOW => {
            perform_osd_show(hwnd);
            0
        }
        WM_OSD_HIDE => {
            KillTimer(hwnd, OSD_TIMER_ID);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            paint_osd(hwnd, hdc);

            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if wparam == OSD_TIMER_ID {
                KillTimer(hwnd, OSD_TIMER_ID);
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_osd(hwnd: HWND, hdc: HDC) {
    let data = {
        let guard = OSD_DATA.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };

    let Some(data) = data else {
        return;
    };

    let scale = (get_osd_dpi(hwnd) as f32 / 96.0).max(1.0);
    let mut client_rect: RECT = std::mem::zeroed();
    windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client_rect);

    let dark = OSD_DARK_MODE.load(Ordering::SeqCst);
    let bg_color = if dark { 0x001D1411 } else { 0x00FCFAF8 };
    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(hdc, &client_rect, bg_brush);
    DeleteObject(bg_brush as _);

    // Accent border fallback only when Windows 10 lacks DWM rounded frame corners
    if !OSD_HAS_DWM_CORNERS.load(Ordering::SeqCst) {
        let border_color = if data.is_bengali {
            0x0081B910 // Emerald green (#10B981)
        } else if dark {
            0x0046372C
        } else {
            0x00E1D5CB
        };

        let border_radius = (10.0 * scale).round() as i32;
        let inner_radius = (8.0 * scale).round() as i32;

        let border_brush = CreateSolidBrush(border_color);
        let old_brush = SelectObject(hdc, border_brush as _);
        RoundRect(
            hdc,
            client_rect.left,
            client_rect.top,
            client_rect.right,
            client_rect.bottom,
            border_radius,
            border_radius,
        );
        SelectObject(hdc, old_brush);
        DeleteObject(border_brush as _);

        let inner_brush = CreateSolidBrush(bg_color);
        let old_inner = SelectObject(hdc, inner_brush as _);
        RoundRect(
            hdc,
            client_rect.left + 1,
            client_rect.top + 1,
            client_rect.right - 1,
            client_rect.bottom - 1,
            inner_radius,
            inner_radius,
        );
        SelectObject(hdc, old_inner);
        DeleteObject(inner_brush as _);
    }

    SetBkMode(hdc, TRANSPARENT as _);

    // Primary Title (e.g. "বাংলা" or "English")
    let font_name: Vec<u16> = if data.is_bengali {
        "Nirmala UI\0".encode_utf16().collect()
    } else {
        "Segoe UI\0".encode_utf16().collect()
    };
    let font_size_title = (-18.0 * scale).round() as i32;
    let title_font = CreateFontW(
        font_size_title,
        0,
        0,
        0,
        700,
        0,
        0,
        0,
        1,
        0,
        0,
        4, // ANTIALIASED_QUALITY
        0,
        font_name.as_ptr(),
    );
    let old_font = SelectObject(hdc, title_font as _);

    if data.is_bengali {
        SetTextColor(hdc, if dark { 0x00A1E3A6 } else { 0x00699605 });
    } else {
        SetTextColor(hdc, if dark { 0x00F4D6CD } else { 0x002A170F });
    }

    let mut title_utf16: Vec<u16> = data.title.encode_utf16().collect();
    let pad_x = (8.0 * scale).round() as i32;
    let title_h = (24.0 * scale).round() as i32;
    let pad_top = (4.0 * scale).round() as i32;
    let mut title_rect = RECT {
        left: client_rect.left + pad_x,
        top: client_rect.top + pad_top,
        right: client_rect.right - pad_x,
        bottom: client_rect.top + pad_top + title_h,
    };
    DrawTextW(
        hdc,
        title_utf16.as_mut_ptr(),
        title_utf16.len() as i32,
        &mut title_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Subtitle (e.g. "Avro Phonetic" or "Standard US")
    let sub_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let font_size_sub = (-11.0 * scale).round() as i32;
    let sub_font = CreateFontW(
        font_size_sub,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        4, // ANTIALIASED_QUALITY
        0,
        sub_name.as_ptr(),
    );
    SelectObject(hdc, sub_font as _);
    SetTextColor(hdc, if dark { 0x00B8A394 } else { 0x00695547 });

    let mut sub_utf16: Vec<u16> = data.subtitle.encode_utf16().collect();
    let mut sub_rect = RECT {
        left: client_rect.left + pad_x,
        top: title_rect.bottom,
        right: client_rect.right - pad_x,
        bottom: client_rect.bottom - pad_top,
    };
    DrawTextW(
        hdc,
        sub_utf16.as_mut_ptr(),
        sub_utf16.len() as i32,
        &mut sub_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    SelectObject(hdc, old_font);
    DeleteObject(title_font as _);
    DeleteObject(sub_font as _);
}
