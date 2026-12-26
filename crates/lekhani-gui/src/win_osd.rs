//! Native Windows Floating Mode-Switch On-Screen Display (OSD / HUD Toast)
//! Displays a transient, modern HUD confirming language mode toggles (e.g. বাংলা / English).

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MonitorFromWindow,
    SelectObject, SetBkMode, SetTextColor, SetWindowRgn, DT_SINGLELINE,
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

            // DWMWA_BORDER_COLOR (34): Subtle neutral border matching Topbar & Candidate strip.
            let _ = is_bengali;
            let border_color: u32 = if dark { 0x0046372C } else { 0x00E1D5CB };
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
    let (title_text, sub_text) = {
        let guard = OSD_DATA.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .map(|d| (d.title.clone(), d.subtitle.clone()))
            .unwrap_or_default()
    };
    let clean_sub = sub_text
        .strip_prefix("Lekhani • ")
        .or_else(|| sub_text.strip_prefix("Lekhani TSF • "))
        .unwrap_or(&sub_text);
    let display_title = if title_text == "English" {
        "ENG".to_string()
    } else {
        title_text.clone()
    };
    let display_sub = if clean_sub == "Standard Typing Mode" {
        "US Keyboard"
    } else {
        clean_sub
    };
    // Measure exact pixel widths so left & right padding are symmetrical.
    let mut measured_w = (160.0 * scale).round() as i32;
    let hdc_screen = windows_sys::Win32::Graphics::Gdi::GetDC(0 as _);
    if hdc_screen != 0 as _ {
        let is_bn = OSD_DATA
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|d| d.is_bengali);
        let t_name: Vec<u16> = if is_bn {
            "Nirmala UI\0".encode_utf16().collect()
        } else {
            "Segoe UI\0".encode_utf16().collect()
        };
        let t_font = CreateFontW(
            (-14.0 * scale).round() as i32,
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
            4,
            0,
            t_name.as_ptr(),
        );
        let s_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let s_font = CreateFontW(
            (-12.5 * scale).round() as i32,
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
            4,
            0,
            s_name.as_ptr(),
        );
        let old_f = SelectObject(hdc_screen, t_font as _);
        let t_u16: Vec<u16> = display_title.encode_utf16().collect();
        let mut t_sz = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
        windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W(
            hdc_screen,
            t_u16.as_ptr(),
            t_u16.len() as i32,
            &mut t_sz,
        );
        let mut total = t_sz.cx;
        if !display_sub.is_empty() {
            SelectObject(hdc_screen, s_font as _);
            let s_u16: Vec<u16> = display_sub.encode_utf16().collect();
            let mut s_sz = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
            windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W(
                hdc_screen,
                s_u16.as_ptr(),
                s_u16.len() as i32,
                &mut s_sz,
            );
            total += (21.0 * scale).round() as i32 + s_sz.cx;
        }
        SelectObject(hdc_screen, old_f);
        DeleteObject(t_font as _);
        DeleteObject(s_font as _);
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(0 as _, hdc_screen);
        measured_w = total + (32.0 * scale).round() as i32; // 16px left + 16px right
    }
    let width = measured_w.max((92.0 * scale).round() as i32);
    let height = (40.0 * scale).round() as i32;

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
    let win_w = client_rect.right - client_rect.left;
    let win_h = client_rect.bottom - client_rect.top;
    if win_w <= 0 || win_h <= 0 {
        return;
    }
    let bg_color = if dark { 0x0024_2020 } else { 0x00FB_F9F9 };
    let border_color = if dark { 0x003D_3A3A } else { 0x00E4_E4E4 };

    // Top-down 32-bit BGRA DIB for anti-aliased status dot and subtle border.
    let mem_dc = windows_sys::Win32::Graphics::Gdi::CreateCompatibleDC(hdc);
    if mem_dc == 0 as _ {
        return;
    }
    let bmi = windows_sys::Win32::Graphics::Gdi::BITMAPINFO {
        bmiHeader: windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>()
                as u32,
            biWidth: win_w,
            biHeight: -win_h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: windows_sys::Win32::Graphics::Gdi::BI_RGB,
            ..std::mem::zeroed()
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mut dib_bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let mem_bmp = windows_sys::Win32::Graphics::Gdi::CreateDIBSection(
        mem_dc,
        &bmi,
        windows_sys::Win32::Graphics::Gdi::DIB_RGB_COLORS,
        &mut dib_bits,
        0 as _,
        0,
    );
    if mem_bmp == 0 as _ || dib_bits.is_null() {
        if mem_bmp != 0 as _ {
            DeleteObject(mem_bmp as _);
        }
        windows_sys::Win32::Graphics::Gdi::DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);
    let px_slice: &mut [u32] =
        std::slice::from_raw_parts_mut(dib_bits as *mut u32, (win_w * win_h) as usize);
    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &client_rect, bg_brush);
    DeleteObject(bg_brush as _);

    if !OSD_HAS_DWM_CORNERS.load(Ordering::SeqCst) {
        crate::win_gfx::draw_aa_round_rect_bgra(
            px_slice,
            win_w,
            win_h,
            client_rect,
            8.0 * scale,
            None,
            Some(border_color),
            1.0,
        );
    }

    // Option B — Native Win11 monochrome flyout: [বাংলা | Avro Phonetic] / [ENG | US Keyboard]
    SetBkMode(mem_dc, TRANSPARENT as _);

    let title_font_name: Vec<u16> = if data.is_bengali {
        "Nirmala UI\0".encode_utf16().collect()
    } else {
        "Segoe UI\0".encode_utf16().collect()
    };
    let title_font = CreateFontW(
        (-14.0 * scale).round() as i32,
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
        4,
        0,
        title_font_name.as_ptr(),
    );
    let sub_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let sub_font = CreateFontW(
        (-12.5 * scale).round() as i32,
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
        4,
        0,
        sub_name.as_ptr(),
    );

    let display_title = if data.title == "English" {
        "ENG"
    } else {
        &data.title
    };
    let raw_sub = data
        .subtitle
        .strip_prefix("Lekhani • ")
        .or_else(|| data.subtitle.strip_prefix("Lekhani TSF • "))
        .unwrap_or(&data.subtitle);
    let display_sub = if raw_sub == "Standard Typing Mode" {
        "US Keyboard"
    } else {
        raw_sub
    };

    let old_font = SelectObject(mem_dc, title_font as _);
    SetTextColor(mem_dc, if dark { 0x00FF_FFFF } else { 0x001B_1818 });
    let mut title_utf16: Vec<u16> = display_title.encode_utf16().collect();
    let mut title_sz = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
    windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W(
        mem_dc,
        title_utf16.as_ptr(),
        title_utf16.len() as i32,
        &mut title_sz,
    );
    let pad_x = (16.0 * scale).round() as i32;
    let mut title_rect = RECT {
        left: pad_x,
        top: 0,
        right: pad_x + title_sz.cx,
        bottom: win_h,
    };
    DrawTextW(
        mem_dc,
        title_utf16.as_mut_ptr(),
        title_utf16.len() as i32,
        &mut title_rect,
        windows_sys::Win32::Graphics::Gdi::DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    if !display_sub.is_empty() {
        let div_x = title_rect.right + (10.0 * scale).round() as i32;
        let div_h = (14.0 * scale).round() as i32;
        let div_y0 = (win_h - div_h) / 2;
        let div_pen = windows_sys::Win32::Graphics::Gdi::CreatePen(
            windows_sys::Win32::Graphics::Gdi::PS_SOLID,
            1,
            if dark { 0x004A_4646 } else { 0x00D4_D4D4 },
        );
        let old_pen = SelectObject(mem_dc, div_pen as _);
        windows_sys::Win32::Graphics::Gdi::MoveToEx(mem_dc, div_x, div_y0, std::ptr::null_mut());
        windows_sys::Win32::Graphics::Gdi::LineTo(mem_dc, div_x, div_y0 + div_h);
        SelectObject(mem_dc, old_pen);
        DeleteObject(div_pen as _);

        SelectObject(mem_dc, sub_font as _);
        SetTextColor(mem_dc, if dark { 0x00C2_B8B4 } else { 0x0070_655F });
        let mut sub_utf16: Vec<u16> = display_sub.encode_utf16().collect();
        let mut sub_rect = RECT {
            left: div_x + (11.0 * scale).round() as i32,
            top: 0,
            right: win_w - pad_x,
            bottom: win_h,
        };
        DrawTextW(
            mem_dc,
            sub_utf16.as_mut_ptr(),
            sub_utf16.len() as i32,
            &mut sub_rect,
            windows_sys::Win32::Graphics::Gdi::DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    SelectObject(mem_dc, old_font);
    DeleteObject(title_font as _);
    DeleteObject(sub_font as _);

    let _ = windows_sys::Win32::Graphics::Gdi::BitBlt(
        hdc,
        0,
        0,
        win_w,
        win_h,
        mem_dc,
        0,
        0,
        windows_sys::Win32::Graphics::Gdi::SRCCOPY,
    );
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    windows_sys::Win32::Graphics::Gdi::DeleteDC(mem_dc);
}
