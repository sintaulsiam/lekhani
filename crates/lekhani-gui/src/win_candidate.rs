//! Native Windows Floating Candidate / Suggestion Window
//! Displays live phonetic candidate suggestions (1..5) near the active text cursor with
//! dynamic width scaling, Indic complex font shaping (Nirmala UI), and mouse interactivity.

#![cfg(windows)]

use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, LineTo,
    MonitorFromPoint, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    SetWindowRgn, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
    GetSystemMetrics, GetWindowRect, RegisterClassW, SetWindowPos, ShowWindow, CS_DROPSHADOW,
    CS_HREDRAW, CS_VREDRAW, GUITHREADINFO, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND, WM_LBUTTONUP, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

#[derive(Clone, Default)]
pub struct CandidateData {
    pub aux_text: String,
    pub aux_width: i32,
    pub candidates: Vec<String>,
    pub item_widths: Vec<i32>,
    pub selected_index: usize,
    pub horizontal: bool,
    pub total_width: i32,
    pub height: i32,
    pub screen_pos: (i32, i32),
    pub scale: f32,
    pub is_prediction: bool,
}

static CANDIDATE_DATA: Mutex<Option<CandidateData>> = Mutex::new(None);
static CANDIDATE_HWND: Mutex<Option<usize>> = Mutex::new(None);
pub static LAST_CLICK_POS: Mutex<Option<(usize, POINT)>> = Mutex::new(None);

pub fn record_mouse_click(pt: POINT) {
    unsafe {
        let fg_hwnd = GetForegroundWindow();
        if fg_hwnd != 0 as _ {
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(fg_hwnd, &mut rect) != 0 {
                // Record mouse click if it was within the active foreground window
                if pt.x >= rect.left
                    && pt.x <= rect.right
                    && pt.y >= rect.top
                    && pt.y <= rect.bottom
                {
                    if let Ok(mut guard) = LAST_CLICK_POS.lock() {
                        *guard = Some((fg_hwnd as usize, pt));
                    }
                }
            }
        }
    }
}

pub fn clear_mouse_click() {
    if let Ok(mut guard) = LAST_CLICK_POS.lock() {
        *guard = None;
    }
}

/// Queries Windows UI Automation (IUIAutomationTextPattern2 / TextPattern) for the live
/// text caret rectangle in modern Chromium, Electron, VS Code, WinUI3, and Office apps.
unsafe fn get_uia_caret_rect() -> Option<(i32, i32, i32)> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Ole::{
        SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
        SafeArrayUnaccessData,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationTextPattern2,
        UIA_TextPattern2Id, UIA_TextPatternId,
    };

    let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let did_init = hr_init.is_ok();

    let result = (|| -> Option<(i32, i32, i32)> {
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let focused = uia.GetFocusedElement().ok()?;

        let extract_first_rect =
            |sa: *mut windows::Win32::System::Com::SAFEARRAY| -> Option<(i32, i32, i32)> {
                if sa.is_null() {
                    return None;
                }
                let lbound = SafeArrayGetLBound(sa, 1).ok()?;
                let ubound = SafeArrayGetUBound(sa, 1).ok()?;
                let count = ubound - lbound + 1;
                let mut rect_opt = None;
                if count >= 4 {
                    let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
                    if SafeArrayAccessData(sa, &mut data_ptr).is_ok() && !data_ptr.is_null() {
                        let slice =
                            std::slice::from_raw_parts(data_ptr as *const f64, count as usize);
                        let left = slice[0].round() as i32;
                        let top = slice[1].round() as i32;
                        let width = slice[2].round() as i32;
                        let height = slice[3].round() as i32;
                        if height > 2 && height < 300 && width >= 0 {
                            rect_opt = Some((left, top + height + 4, height));
                        }
                        let _ = SafeArrayUnaccessData(sa);
                    }
                }
                let _ = SafeArrayDestroy(sa);
                rect_opt
            };

        // 1. Prefer TextPattern2::GetCaretRange (exact caret even with no selection)
        if let Ok(pat2) =
            focused.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
        {
            let mut is_active = windows::core::BOOL(0);
            if let Ok(range) = pat2.GetCaretRange(&mut is_active) {
                if let Ok(sa) = range.GetBoundingRectangles() {
                    if let Some(r) = extract_first_rect(sa) {
                        return Some(r);
                    }
                }
            }
        }

        // 2. Fallback to TextPattern::GetSelection
        if let Ok(pat) = focused.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
        {
            if let Ok(sel) = pat.GetSelection() {
                if sel.Length().unwrap_or(0) > 0 {
                    if let Ok(range) = sel.GetElement(0) {
                        if let Ok(sa) = range.GetBoundingRectangles() {
                            if let Some(r) = extract_first_rect(sa) {
                                return Some(r);
                            }
                        }
                    }
                }
            }
        }

        // 3. Fallback to focused element bounding box if compact input control
        if let Ok(rc) = focused.CurrentBoundingRectangle() {
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if w > 20 && h > 10 && h < 180 {
                return Some((rc.left + 4, rc.bottom + 4, h));
            }
        }

        None
    })();

    if did_init {
        CoUninitialize();
    }
    result
}

unsafe fn get_window_dpi(hwnd: HWND) -> u32 {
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

pub struct CandidateWindow {
    pub hwnd: HWND,
}

unsafe impl Send for CandidateWindow {}
unsafe impl Sync for CandidateWindow {}

impl CandidateWindow {
    pub fn new() -> Option<Self> {
        unsafe {
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            let hmod = GetModuleHandleW(std::ptr::null());

            let class_name: Vec<u16> = "LekhaniCandidateWin\0".encode_utf16().collect();
            let wnd_class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(candidate_wnd_proc),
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
                320,
                38,
                0 as _,
                0 as _,
                hmod,
                std::ptr::null(),
            );

            if hwnd == 0 as _ {
                return None;
            }

            apply_dwm_modern_styling(hwnd, is_windows_dark_mode());

            *CANDIDATE_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);
            Some(Self { hwnd })
        }
    }

    pub fn is_visible(&self) -> bool {
        let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().is_some_and(|d| !d.candidates.is_empty())
    }

    pub fn is_point_inside(&self, screen_x: i32, screen_y: i32) -> bool {
        let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref data) = *guard {
            let (win_x, win_y) = data.screen_pos;
            screen_x >= win_x
                && screen_x <= win_x + data.total_width
                && screen_y >= win_y
                && screen_y <= win_y + data.height
        } else {
            false
        }
    }

    pub fn hit_test(&self, screen_x: i32, screen_y: i32) -> Option<usize> {
        let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
        let data = guard.as_ref()?;
        hit_test_data(data, screen_x, screen_y)
    }

    pub fn update(
        &self,
        aux_text: &str,
        candidates: &[String],
        selected_index: usize,
        horizontal: bool,
    ) {
        if candidates.is_empty() {
            self.hide();
            return;
        }

        let fg_hwnd = unsafe { GetForegroundWindow() };
        let dpi_hwnd = if fg_hwnd != 0 as _ {
            fg_hwnd
        } else {
            self.hwnd
        };
        let scale = unsafe { (get_window_dpi(dpi_hwnd) as f32 / 96.0).max(1.0) };
        let display_cands: Vec<String> = candidates.iter().take(5).cloned().collect();
        let count = display_cands.len().max(1);

        let is_prediction = aux_text.is_empty();
        let badge_text = if is_prediction {
            "প্রস্তাবনা".to_string()
        } else {
            aux_text.to_string()
        };

        // Dynamically compute precise width per candidate using GDI font metrics (GetTextExtentPoint32W)
        // scaled to monitor DPI to prevent clipping complex Bengali conjuncts/juktoborno.
        let mut aux_width = 0;
        let mut item_widths = Vec::with_capacity(count);
        unsafe {
            let hdc_screen = GetDC(0 as _);
            let font_name: Vec<u16> = "Nirmala UI\0".encode_utf16().collect();
            let font_size = (-13.5 * scale).round() as i32;
            let font = CreateFontW(
                font_size,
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
                5, // CLEARTYPE_QUALITY
                0,
                font_name.as_ptr(),
            );
            let old_font = SelectObject(hdc_screen, font as _);

            for (i, c) in display_cands.iter().enumerate() {
                let label = format!("{}. {}", i + 1, c);
                let label_utf16: Vec<u16> = label.encode_utf16().collect();
                let mut sz: SIZE = std::mem::zeroed();
                GetTextExtentPoint32W(
                    hdc_screen,
                    label_utf16.as_ptr(),
                    label_utf16.len() as i32,
                    &mut sz,
                );
                let min_w = (58.0 * scale).round() as i32;
                let pad = (18.0 * scale).round() as i32;
                let w = (sz.cx + pad).max(min_w);
                item_widths.push(w);
            }

            if !badge_text.is_empty() {
                let segoe_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
                let segoe_size = (-11.5 * scale).round() as i32;
                let segoe_font = CreateFontW(
                    segoe_size,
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
                    5,
                    0,
                    segoe_name.as_ptr(),
                );
                SelectObject(hdc_screen, segoe_font as _);
                let aux_utf16: Vec<u16> = badge_text.encode_utf16().collect();
                let mut sz_aux: SIZE = std::mem::zeroed();
                GetTextExtentPoint32W(
                    hdc_screen,
                    aux_utf16.as_ptr(),
                    aux_utf16.len() as i32,
                    &mut sz_aux,
                );
                let pad_aux = (16.0 * scale).round() as i32;
                aux_width = (sz_aux.cx + pad_aux).max((36.0 * scale).round() as i32);
                DeleteObject(segoe_font as _);
            }

            SelectObject(hdc_screen, old_font);
            DeleteObject(font as _);
            ReleaseDC(0 as _, hdc_screen);
        }

        let (total_width, height) = if horizontal {
            let sum_w: i32 = item_widths.iter().sum();
            let spacing = (count.saturating_sub(1) as i32) * (5.0 * scale).round() as i32;
            let aux_extra = if aux_width > 0 {
                aux_width + (9.0 * scale).round() as i32
            } else {
                0
            };
            (
                sum_w + spacing + aux_extra + (14.0 * scale).round() as i32,
                (30.0 * scale).round() as i32,
            )
        } else {
            let default_w = (150.0 * scale).round() as i32;
            let min_col_w = (160.0 * scale).round() as i32;
            let max_w = item_widths
                .iter()
                .cloned()
                .max()
                .unwrap_or(default_w)
                .max(min_col_w)
                .max(aux_width + (24.0 * scale).round() as i32);
            let pad = (14.0 * scale).round() as i32;
            let row_h = (26.0 * scale).round() as i32;
            let header_h = if aux_width > 0 {
                (24.0 * scale).round() as i32
            } else {
                0
            };
            let margin = (10.0 * scale).round() as i32;
            (max_w + pad, (count as i32 * row_h) + header_h + margin)
        };

        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            let mut fg_rect: RECT = std::mem::zeroed();
            let fg_valid = fg_hwnd != 0 as _ && GetWindowRect(fg_hwnd, &mut fg_rect) != 0;

            let mut caret_found = false;
            let mut caret_h = (20.0 * scale).round() as i32;

            // 1. First-class Win32 Foreground Caret Resolution
            if fg_hwnd != 0 as _ {
                let mut thread_id = 0;
                let fg_thread =
                    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                        fg_hwnd,
                        &mut thread_id,
                    );

                let mut gui_info: GUITHREADINFO = std::mem::zeroed();
                gui_info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;

                let gui_ok = if fg_thread != 0 {
                    GetGUIThreadInfo(fg_thread, &mut gui_info) != 0
                } else {
                    GetGUIThreadInfo(0, &mut gui_info) != 0
                };

                if gui_ok {
                    let rc = gui_info.rcCaret;
                    let has_valid_rc = (rc.right > rc.left || rc.bottom > rc.top)
                        && (rc.bottom - rc.top > 2)
                        && (rc.bottom - rc.top < 300);

                    // Support both hwndCaret and hwndFocus
                    let target_hwnd = if gui_info.hwndCaret != 0 as _ {
                        gui_info.hwndCaret
                    } else if gui_info.hwndFocus != 0 as _ {
                        gui_info.hwndFocus
                    } else {
                        fg_hwnd
                    };

                    if has_valid_rc && target_hwnd != 0 as _ {
                        let mut test_pt = POINT {
                            x: rc.left,
                            y: rc.bottom + 4,
                        };
                        ClientToScreen(target_hwnd, &mut test_pt);

                        // Verify test_pt is within or close to foreground window boundaries
                        let is_plausible = if fg_valid {
                            test_pt.x >= fg_rect.left - 50
                                && test_pt.x <= fg_rect.right + 50
                                && test_pt.y >= fg_rect.top - 50
                                && test_pt.y <= fg_rect.bottom + 50
                        } else {
                            true
                        };

                        if is_plausible {
                            pt = test_pt;
                            caret_h = (rc.bottom - rc.top).max((16.0 * scale).round() as i32);
                            caret_found = true;
                        }
                    }
                }
            }

            // 2. UI Automation Caret Resolution (Chrome, Edge, VS Code, Electron, Win11 Notepad, Office)
            if !caret_found {
                if let Some((uia_x, uia_y, uia_h)) = get_uia_caret_rect() {
                    let is_plausible = if fg_valid {
                        uia_x >= fg_rect.left - 50
                            && uia_x <= fg_rect.right + 50
                            && uia_y >= fg_rect.top - 50
                            && uia_y <= fg_rect.bottom + 50
                    } else {
                        true
                    };
                    if is_plausible {
                        pt = POINT { x: uia_x, y: uia_y };
                        caret_h = uia_h.max((16.0 * scale).round() as i32);
                        caret_found = true;
                    }
                }
            }

            // 3. High-precision Last Click Hint for apps without UIA TextPattern
            if !caret_found && fg_valid {
                if let Ok(guard) = LAST_CLICK_POS.lock() {
                    if let Some((hint_hwnd, hint_pt)) = *guard {
                        if hint_hwnd == fg_hwnd as usize {
                            let inside_fg = hint_pt.x >= fg_rect.left
                                && hint_pt.x <= fg_rect.right
                                && hint_pt.y >= fg_rect.top
                                && hint_pt.y <= fg_rect.bottom;
                            if inside_fg {
                                // User clicked right here in the foreground window to start typing!
                                pt.x = hint_pt.x;
                                pt.y = hint_pt.y + (22.0 * scale).round() as i32;
                                caret_h = (20.0 * scale).round() as i32;
                                caret_found = true;
                            }
                        }
                    }
                }
            }

            // 3. Fallback: Focused Child Control bounds (e.g. Search Box, Input Field)
            if !caret_found && fg_hwnd != 0 as _ {
                let mut gui_info: GUITHREADINFO = std::mem::zeroed();
                gui_info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
                if GetGUIThreadInfo(0, &mut gui_info) != 0
                    && gui_info.hwndFocus != 0 as _
                    && gui_info.hwndFocus != fg_hwnd
                {
                    let mut focus_rect: RECT = std::mem::zeroed();
                    if GetWindowRect(gui_info.hwndFocus, &mut focus_rect) != 0 {
                        let w = focus_rect.right - focus_rect.left;
                        let h = focus_rect.bottom - focus_rect.top;
                        if w > 20 && h > 10 && h < 200 {
                            pt.x = focus_rect.left + 4;
                            pt.y = focus_rect.bottom + 4;
                            caret_found = true;
                        }
                    }
                }
            }

            // 5. Fallback: Predictable foreground window anchor (avoid jumping to stray mouse cursor)
            if !caret_found {
                if fg_valid {
                    pt.x = fg_rect.left + (40.0 * scale).round() as i32;
                    pt.y = fg_rect.top + (80.0 * scale).round() as i32;
                } else {
                    GetCursorPos(&mut pt);
                    pt.y += (22.0 * scale).round() as i32;
                }
            }

            // Multi-monitor aware screen boundary clamping using MonitorFromPoint & rcWork
            let mut monitor_info: MONITORINFO = std::mem::zeroed();
            monitor_info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let h_monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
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

            if pt.x + total_width > work_right - 8 {
                pt.x = (work_right - total_width - 8).max(work_left + 8);
            }
            if pt.x < work_left + 8 {
                pt.x = work_left + 8;
            }

            if pt.y + height > work_bottom - 8 {
                // If it overflows bottom of the screen, flip above the caret
                pt.y = (pt.y - caret_h - height - 8).max(work_top + 8);
            }
            if pt.y < work_top + 8 {
                pt.y = work_top + 8;
            }

            {
                let mut data = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                *data = Some(CandidateData {
                    aux_text: badge_text,
                    aux_width,
                    candidates: display_cands,
                    item_widths,
                    selected_index,
                    horizontal,
                    total_width,
                    height,
                    screen_pos: (pt.x, pt.y),
                    scale,
                    is_prediction,
                });
            }

            let has_dwm_corners = apply_dwm_modern_styling(self.hwnd, is_windows_dark_mode());

            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                pt.x,
                pt.y,
                total_width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );

            // On Windows 11, DWM renders hardware anti-aliased corners and fluid drop shadows.
            // Calling SetWindowRgn disables DWM window composition; only fall back to SetWindowRgn on Windows 10/7.
            if !has_dwm_corners {
                let corner_r = (10.0 * scale).round() as i32;
                let rgn = CreateRoundRectRgn(0, 0, total_width + 1, height + 1, corner_r, corner_r);
                if rgn != 0 as _ {
                    SetWindowRgn(self.hwnd, rgn, 1);
                }
            } else {
                SetWindowRgn(self.hwnd, 0 as _, 1);
            }

            InvalidateRect(self.hwnd, std::ptr::null(), 1);
        }
    }

    pub fn hide(&self) {
        {
            let mut data = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
            *data = None;
        }
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

fn hit_test_data(data: &CandidateData, screen_x: i32, screen_y: i32) -> Option<usize> {
    let (win_x, win_y) = data.screen_pos;
    if screen_x < win_x || screen_x > win_x + data.total_width {
        return None;
    }
    if screen_y < win_y || screen_y > win_y + data.height {
        return None;
    }

    let rel_x = screen_x - win_x;
    let rel_y = screen_y - win_y;
    let scale = data.scale.max(1.0);
    let count = data.candidates.len().min(5);
    if count == 0 {
        return None;
    }

    if data.horizontal {
        let aux_offset = if data.aux_width > 0 {
            data.aux_width + (9.0 * scale).round() as i32
        } else {
            0
        };
        let mut cur_x = (6.0 * scale).round() as i32 + aux_offset;
        let pad_x = (5.0 * scale).round() as i32;
        for (i, &w) in data.item_widths.iter().take(count).enumerate() {
            if rel_x >= cur_x && rel_x <= cur_x + w + pad_x {
                return Some(i);
            }
            cur_x += w + pad_x;
        }
        if rel_x < (6.0 * scale).round() as i32 + aux_offset {
            return Some(0);
        }
        Some(count - 1)
    } else {
        let header_h = if data.aux_width > 0 {
            (24.0 * scale).round() as i32
        } else {
            0
        };
        let item_h = (26.0 * scale).round() as i32;
        let pad_top = (4.0 * scale).round() as i32 + header_h;
        for i in 0..count {
            let top = pad_top + (i as i32 * item_h);
            if rel_y >= top && rel_y <= top + item_h {
                return Some(i);
            }
        }
        Some(0)
    }
}

#[allow(dead_code)]
pub fn hide_candidate_window() {
    if let Ok(guard) = CANDIDATE_HWND.lock() {
        if let Some(hwnd) = *guard {
            unsafe {
                ShowWindow(hwnd as HWND, SW_HIDE);
            }
        }
    }
    if let Ok(mut data) = CANDIDATE_DATA.lock() {
        *data = None;
    }
}

unsafe extern "system" fn candidate_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_candidates(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            ClientToScreen(hwnd, &mut pt);

            let cand_idx = {
                let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                guard.as_ref().and_then(|d| hit_test_data(d, pt.x, pt.y))
            };

            if let Some(idx) = cand_idx {
                crate::win_hook::commit_candidate_by_index(idx);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn is_windows_dark_mode() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyW, RegQueryValueExW, HKEY_CURRENT_USER, REG_DWORD,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();

    if RegOpenKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut hkey) == 0 {
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let mut val_type: u32 = 0;
        let res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut val_type,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if res == 0 && val_type == REG_DWORD {
            return data == 0; // 0 = dark mode, 1 = light mode
        }
    }
    true // default to dark mode
}

unsafe fn apply_dwm_modern_styling(hwnd: HWND, dark: bool) -> bool {
    let mut has_dwm_corners = false;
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

            // DWMWA_BORDER_COLOR (34): Emerald/Slate border
            let border_color: u32 = if dark { 0x003B442F } else { 0x00CBD5E1 };
            set_attr(
                hwnd,
                34,
                &border_color as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    has_dwm_corners
}

unsafe fn paint_candidates(hwnd: HWND, hdc: HDC) {
    let data = {
        let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };

    let Some(data) = data else {
        return;
    };

    let scale = data.scale.max(1.0);
    let mut client_rect: RECT = std::mem::zeroed();
    windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client_rect);
    let win_w = client_rect.right - client_rect.left;
    let win_h = client_rect.bottom - client_rect.top;
    if win_w <= 0 || win_h <= 0 {
        return;
    }

    let dark = is_windows_dark_mode();

    // Create double-buffer off-screen memory DC to prevent flicker
    let mem_dc = CreateCompatibleDC(hdc);
    if mem_dc == 0 as _ {
        return;
    }
    let mem_bmp = CreateCompatibleBitmap(hdc, win_w, win_h);
    if mem_bmp == 0 as _ {
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    // Theme colors (in 0x00BBGGRR format for GDI):
    // Dark: #0d1612 (rich deep emerald slate), Light: #f8fafc (clean frosted white)
    let bg_color = if dark { 0x0012160D } else { 0x00FCFAF8 };
    // Border: #263b31 (subtle emerald border) or #cbd5e1 (soft light slate)
    let border_color = if dark { 0x00313B26 } else { 0x00E1D5CB };
    // Active pill: Emerald brand #10b981 (R=16, G=185, B=129 -> 0x0081B910)
    let active_pill_color = 0x0081B910;
    // Active pill text: White in both modes for optimal contrast
    let active_text_color = 0x00FFFFFF;
    // Inactive text: #f1f5f9 (light text on dark bg) or #0f172a (dark slate text on light bg)
    let inactive_text_color = if dark { 0x00F9F5F1 } else { 0x002A170F };

    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &client_rect, bg_brush);
    DeleteObject(bg_brush as _);

    let border_brush = CreateSolidBrush(border_color);
    windows_sys::Win32::Graphics::Gdi::FrameRect(mem_dc, &client_rect, border_brush);
    DeleteObject(border_brush as _);

    SetBkMode(mem_dc, TRANSPARENT as _);

    // Prefer Nirmala UI (standard Indic font on Windows 10/11)
    let font_name: Vec<u16> = "Nirmala UI\0".encode_utf16().collect();
    let font_size = (-13.5 * scale).round() as i32;
    let font = CreateFontW(
        font_size,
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
        5, // CLEARTYPE_QUALITY
        0,
        font_name.as_ptr(),
    );

    // Segoe UI font for English phonetic input / Prediction badge
    let segoe_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let segoe_size = (-11.5 * scale).round() as i32;
    let segoe_font = CreateFontW(
        segoe_size,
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
        5, // CLEARTYPE_QUALITY
        0,
        segoe_name.as_ptr(),
    );

    let count = data.candidates.len().min(5);
    let mut cur_x = (6.0 * scale).round() as i32;
    let item_height = (22.0 * scale).round() as i32;
    let pad_y = (4.0 * scale).round() as i32;
    let pad_x = (5.0 * scale).round() as i32;
    let radius = (6.0 * scale).round() as i32;
    let row_h = (26.0 * scale).round() as i32;

    // Badge styling
    let is_prediction = data.is_prediction;
    let aux_bg_color = if is_prediction {
        if dark {
            0x00332211
        } else {
            0x00F5EBE0
        }
    } else if dark {
        0x00262114
    } else {
        0x00E8EDF2
    };
    let aux_border_color = if is_prediction {
        if dark {
            0x00664422
        } else {
            0x00D0B89C
        }
    } else if dark {
        0x004A3C20
    } else {
        0x00CBD5E1
    };
    let aux_text_color = if is_prediction {
        if dark {
            0x00FAC878
        } else {
            0x008A4B1A
        }
    } else if dark {
        0x00F8BD38
    } else {
        0x000284C7
    };
    let sep_color = if dark { 0x00313B26 } else { 0x00CBD5E1 };

    // 1. Paint Badge (if non-empty)
    if data.horizontal && data.aux_width > 0 && !data.aux_text.is_empty() {
        let aux_rect = RECT {
            left: cur_x,
            top: pad_y,
            right: cur_x + data.aux_width,
            bottom: pad_y + item_height,
        };

        let aux_brush = CreateSolidBrush(aux_bg_color);
        let old_brush = SelectObject(mem_dc, aux_brush as _);
        let aux_pen = CreatePen(PS_SOLID as _, 1, aux_border_color);
        let old_pen = SelectObject(mem_dc, aux_pen as _);
        RoundRect(
            mem_dc,
            aux_rect.left,
            aux_rect.top,
            aux_rect.right,
            aux_rect.bottom,
            radius,
            radius,
        );
        SelectObject(mem_dc, old_pen);
        DeleteObject(aux_pen as _);
        SelectObject(mem_dc, old_brush);
        DeleteObject(aux_brush as _);

        let old_f = SelectObject(mem_dc, segoe_font as _);
        SetTextColor(mem_dc, aux_text_color);
        let mut aux_utf16: Vec<u16> = data.aux_text.encode_utf16().collect();
        let mut draw_rect = aux_rect;
        DrawTextW(
            mem_dc,
            aux_utf16.as_mut_ptr(),
            aux_utf16.len() as i32,
            &mut draw_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(mem_dc, old_f);

        cur_x += data.aux_width + (4.0 * scale).round() as i32;

        let sep_pen = CreatePen(PS_SOLID as _, 1, sep_color);
        let old_pen = SelectObject(mem_dc, sep_pen as _);
        MoveToEx(
            mem_dc,
            cur_x,
            pad_y + (2.0 * scale).round() as i32,
            std::ptr::null_mut(),
        );
        LineTo(
            mem_dc,
            cur_x,
            pad_y + item_height - (2.0 * scale).round() as i32,
        );
        SelectObject(mem_dc, old_pen);
        DeleteObject(sep_pen as _);

        cur_x += (5.0 * scale).round() as i32;
    }

    let mut header_offset = 0;
    if !data.horizontal && data.aux_width > 0 && !data.aux_text.is_empty() {
        let header_h = (22.0 * scale).round() as i32;
        let header_rect = RECT {
            left: (8.0 * scale).round() as i32,
            top: (4.0 * scale).round() as i32,
            right: client_rect.right - (8.0 * scale).round() as i32,
            bottom: (4.0 * scale).round() as i32 + header_h,
        };

        let old_f = SelectObject(mem_dc, segoe_font as _);
        SetTextColor(mem_dc, aux_text_color);
        let header_str = format!("{}  ›", data.aux_text);
        let mut header_utf16: Vec<u16> = header_str.encode_utf16().collect();
        let mut draw_rect = header_rect;
        DrawTextW(
            mem_dc,
            header_utf16.as_mut_ptr(),
            header_utf16.len() as i32,
            &mut draw_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(mem_dc, old_f);

        let sep_y = (4.0 * scale).round() as i32 + header_h + (2.0 * scale).round() as i32;
        let sep_pen = CreatePen(PS_SOLID as _, 1, sep_color);
        let old_pen = SelectObject(mem_dc, sep_pen as _);
        MoveToEx(
            mem_dc,
            (6.0 * scale).round() as i32,
            sep_y,
            std::ptr::null_mut(),
        );
        LineTo(
            mem_dc,
            client_rect.right - (6.0 * scale).round() as i32,
            sep_y,
        );
        SelectObject(mem_dc, old_pen);
        DeleteObject(sep_pen as _);

        header_offset = header_h + (4.0 * scale).round() as i32;
    }

    // 2. Paint Candidates with numbering
    let old_font = SelectObject(mem_dc, font as _);

    for i in 0..count {
        let item_w = data
            .item_widths
            .get(i)
            .copied()
            .unwrap_or((52.0 * scale).round() as i32);
        let item_rect = if data.horizontal {
            let r = RECT {
                left: cur_x,
                top: pad_y,
                right: cur_x + item_w,
                bottom: pad_y + item_height,
            };
            cur_x += item_w + pad_x;
            r
        } else {
            RECT {
                left: (6.0 * scale).round() as i32,
                top: pad_y + header_offset + (i as i32 * row_h),
                right: client_rect.right - (6.0 * scale).round() as i32,
                bottom: pad_y + header_offset + (i as i32 * row_h) + item_height,
            }
        };

        if i == data.selected_index {
            let active_brush = CreateSolidBrush(active_pill_color);
            let old_brush = SelectObject(mem_dc, active_brush as _);
            RoundRect(
                mem_dc,
                item_rect.left,
                item_rect.top,
                item_rect.right,
                item_rect.bottom,
                radius,
                radius,
            );
            SelectObject(mem_dc, old_brush);
            DeleteObject(active_brush as _);

            SetTextColor(mem_dc, active_text_color);
        } else {
            SetTextColor(mem_dc, inactive_text_color);
        }

        let label = format!("{}. {}", i + 1, data.candidates[i]);
        let mut label_utf16: Vec<u16> = label.encode_utf16().collect();

        let mut text_rect = item_rect;
        let align_flags = if data.horizontal {
            DT_CENTER | DT_VCENTER | DT_SINGLELINE
        } else {
            text_rect.left += (8.0 * scale).round() as i32;
            DT_VCENTER | DT_SINGLELINE
        };
        DrawTextW(
            mem_dc,
            label_utf16.as_mut_ptr(),
            label_utf16.len() as i32,
            &mut text_rect,
            align_flags,
        );
    }

    SelectObject(mem_dc, old_font);
    DeleteObject(font as _);
    DeleteObject(segoe_font as _);

    // Blit from double-buffered memory DC to screen HDC in one atomic hardware operation
    BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);

    // Clean up memory DC and bitmap
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}
