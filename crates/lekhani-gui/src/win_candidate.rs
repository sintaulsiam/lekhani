//! Native Windows Floating Candidate / Suggestion Window
//! Displays live phonetic candidate suggestions (1..5) near the active text cursor with
//! dynamic width scaling, Indic complex font shaping (Nirmala UI), and mouse interactivity.

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, LineTo,
    MonitorFromPoint, MoveToEx, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
    SetWindowRgn, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW, GetClientRect, GetCursorPos,
    GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetSystemMetrics, GetWindowRect,
    LoadCursorW, PostMessageW, RegisterClassW, SendMessageTimeoutW, SetCursor, SetWindowPos,
    ShowWindow, TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, GUITHREADINFO,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, MSG, SMTO_ABORTIFHUNG, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_COPYDATA, WM_ERASEBKGND, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE_EVT: u32 = 0x02A3;
const WM_CANDIDATE_SHOW: u32 = WM_USER + 111;
const WM_CANDIDATE_HIDE: u32 = WM_USER + 112;
const WM_CANDIDATE_REPOSITION: u32 = WM_USER + 113;

#[derive(Clone)]
struct PendingCandidateUpdate {
    aux_text: String,
    candidates: Vec<String>,
    selected_index: usize,
    horizontal: bool,
    fg_hwnd: usize,
    anchor_override: Option<[i32; 4]>,
}

#[derive(Clone, Copy)]
struct CaretProbeRequest {
    fg_hwnd: usize,
    caret_hwnd: usize,
    focus_hwnd: usize,
    scale: f32,
}

#[derive(Clone, Copy)]
struct CachedCaretResult {
    fg_hwnd: usize,
    caret_rect: Option<RECT>,
    control_rect: Option<RECT>,
    updated_at: Instant,
}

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
static PENDING_UPDATE: Mutex<Option<PendingCandidateUpdate>> = Mutex::new(None);
static CANDIDATE_HWND: Mutex<Option<usize>> = Mutex::new(None);
static CANDIDATE_DARK_MODE: AtomicBool = AtomicBool::new(true);
static CANDIDATE_HAS_DWM_CORNERS: AtomicBool = AtomicBool::new(false);
static CANDIDATE_HOVER: Mutex<Option<usize>> = Mutex::new(None);
static CANDIDATE_TRACKING: AtomicBool = AtomicBool::new(false);
static CACHED_ASYNC_CARET: Mutex<Option<CachedCaretResult>> = Mutex::new(None);
static CARET_PROBE_TX: OnceLock<SyncSender<CaretProbeRequest>> = OnceLock::new();

pub fn set_dark_mode(dark: bool) {
    CANDIDATE_DARK_MODE.store(dark, Ordering::SeqCst);
}
pub static LAST_CLICK_POS: Mutex<Option<(usize, POINT)>> = Mutex::new(None);

fn get_caret_probe_sender() -> &'static SyncSender<CaretProbeRequest> {
    CARET_PROBE_TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<CaretProbeRequest>(1);
        std::thread::spawn(move || unsafe {
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_MULTITHREADED,
            };
            use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

            // Run COM in Multithreaded Apartment (MTA) so Electron/Chromium RPC calls
            // never enter an STA modal message loop or deadlock input hooks.
            let did_init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let uia: Option<IUIAutomation> =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();

            while let Ok(mut req) = rx.recv() {
                // Coalesce bursty typing events so we always resolve only the latest frame.
                while let Ok(newer) = rx.try_recv() {
                    req = newer;
                }

                let mut caret_rect = None;
                for hwnd in [req.caret_hwnd, req.focus_hwnd, req.fg_hwnd] {
                    if hwnd == 0 {
                        continue;
                    }
                    if let Some(rc) = get_msaa_caret_rect(hwnd as HWND, req.scale) {
                        caret_rect = Some(rc);
                        break;
                    }
                }

                let mut control_rect = None;
                if caret_rect.is_none() {
                    if let Some(ref uia_inst) = uia {
                        let (uia_caret, uia_ctrl) = get_uia_caret_rect(uia_inst, req.scale);
                        caret_rect = uia_caret;
                        control_rect = uia_ctrl;
                    }
                }

                {
                    let mut cached = CACHED_ASYNC_CARET.lock().unwrap_or_else(|e| e.into_inner());
                    *cached = Some(CachedCaretResult {
                        fg_hwnd: req.fg_hwnd,
                        caret_rect,
                        control_rect,
                        updated_at: Instant::now(),
                    });
                }

                if caret_rect.is_some() || control_rect.is_some() {
                    if let Some(cand_hwnd) =
                        *CANDIDATE_HWND.lock().unwrap_or_else(|e| e.into_inner())
                    {
                        PostMessageW(cand_hwnd as HWND, WM_CANDIDATE_REPOSITION, req.fg_hwnd, 0);
                    }
                }
            }

            drop(uia);
            if did_init {
                CoUninitialize();
            }
        });
        tx
    })
}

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

fn anchor_from_control_rect(ctrl_rc: RECT, scale: f32) -> RECT {
    let h = ctrl_rc.bottom - ctrl_rc.top;
    if h > (48.0 * scale).round() as i32 {
        // Multi-line inputs (e.g. Qt QPlainTextEdit) without caret telemetry should anchor
        // near the first line inside the box rather than dropping below the entire widget.
        let pad_x = (8.0 * scale).round() as i32;
        let top_pad = (6.0 * scale).round() as i32;
        let line_h = (22.0 * scale).round() as i32;
        RECT {
            left: ctrl_rc.left + pad_x,
            top: ctrl_rc.top + top_pad,
            right: ctrl_rc.left + pad_x + 2,
            bottom: (ctrl_rc.top + top_pad + line_h).min(ctrl_rc.bottom),
        }
    } else {
        ctrl_rc
    }
}

unsafe fn is_rect_plausible(rc: RECT, fg_valid: bool, fg_rect: RECT) -> bool {
    if rc.right < rc.left || rc.bottom <= rc.top {
        return false;
    }
    if !fg_valid {
        return true;
    }
    let margin = 80;
    rc.left >= fg_rect.left - margin
        && rc.left <= fg_rect.right + margin
        && rc.top >= fg_rect.top - margin
        && rc.bottom <= fg_rect.bottom + margin
}

/// Queries MSAA (`OBJID_CARET` -> `IAccessible::accLocation`) on the dedicated MTA resolver thread.
unsafe fn get_msaa_caret_rect(hwnd: HWND, scale: f32) -> Option<RECT> {
    use windows::core::Interface;
    use windows::Win32::Foundation::HWND as WinHwnd;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
    use windows::Win32::UI::WindowsAndMessaging::OBJID_CARET;

    if hwnd == 0 as _ {
        return None;
    }

    let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = AccessibleObjectFromWindow(
        WinHwnd(hwnd as _),
        OBJID_CARET.0 as u32,
        &IAccessible::IID,
        &mut ptr,
    );
    if hr.is_err() || ptr.is_null() {
        return None;
    }
    let acc = IAccessible::from_raw(ptr);
    let mut px = 0i32;
    let mut py = 0i32;
    let mut pw = 0i32;
    let mut ph = 0i32;
    let child_self = VARIANT::from(0i32);
    if acc
        .accLocation(&mut px, &mut py, &mut pw, &mut ph, &child_self)
        .is_err()
    {
        return None;
    }
    let max_caret_h = (96.0 * scale).round() as i32;
    if (px == 0 && py == 0) || ph <= 2 || ph >= max_caret_h {
        return None;
    }
    Some(RECT {
        left: px,
        top: py,
        right: px + pw.max(2),
        bottom: py + ph,
    })
}

/// Queries Windows UI Automation (`IUIAutomationTextPattern2` / `TextPattern`) on the dedicated MTA thread.
unsafe fn get_uia_caret_rect(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    scale: f32,
) -> (Option<RECT>, Option<RECT>) {
    use windows::Win32::System::Ole::{
        SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
        SafeArrayUnaccessData,
    };
    use windows::Win32::UI::Accessibility::{
        IUIAutomationTextPattern, IUIAutomationTextPattern2, IUIAutomationTextRange,
        TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start, TextUnit_Character,
        UIA_TextPattern2Id, UIA_TextPatternId,
    };

    let max_line_h = (72.0 * scale).round() as i32;
    let Ok(focused) = uia.GetFocusedElement() else {
        return (None, None);
    };

    let focused_bounds = focused.CurrentBoundingRectangle().ok().and_then(|rc| {
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w > 20 && h > 10 {
            Some(RECT {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            })
        } else {
            None
        }
    });
    let control_rect =
        focused_bounds.filter(|rc| (rc.bottom - rc.top) < (220.0 * scale).round() as i32);
    let fallback_line_left = focused_bounds.map(|rc| rc.left + (8.0 * scale).round() as i32);

    let extract_rect = |sa: *mut windows::Win32::System::Com::SAFEARRAY,
                        take_last: bool|
     -> Option<RECT> {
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
                let slice = std::slice::from_raw_parts(data_ptr as *const f64, count as usize);
                let mut iter = slice.as_chunks::<4>().0.iter().filter_map(|c| {
                    let left = c[0].round() as i32;
                    let top = c[1].round() as i32;
                    let width = c[2].round() as i32;
                    let height = c[3].round() as i32;
                    // Accept only genuine single-line caret/selection rects, never multi-line boxes.
                    if height > 2 && height < max_line_h && width >= 0 && (left != 0 || top != 0) {
                        Some(RECT {
                            left,
                            top,
                            right: left + width.max(2),
                            bottom: top + height,
                        })
                    } else {
                        None
                    }
                });
                rect_opt = if take_last {
                    iter.next_back()
                } else {
                    iter.next()
                };
                let _ = SafeArrayUnaccessData(sa);
            }
        }
        let _ = SafeArrayDestroy(sa);
        rect_opt
    };

    let resolve_range_caret_rect = |range: &IUIAutomationTextRange| -> Option<RECT> {
        if let Ok(sa) = range.GetBoundingRectangles() {
            if let Some(rc) = extract_rect(sa, false) {
                return Some(rc);
            }
        }

        // Many UIA providers (including Qt QPlainTextEdit / RichEdit) return an empty
        // bounding array for a degenerate (collapsed) caret range. Expand by 1 character
        // around the caret to obtain the exact line height and X coordinate.
        if let Ok(prev) = range.Clone() {
            if prev
                .MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -1)
                .unwrap_or(0)
                != 0
            {
                let prev_text = prev.GetText(8).map(|b| b.to_string()).unwrap_or_default();
                let is_newline = prev_text.ends_with('\n') || prev_text.ends_with('\r');
                let prev_rc = prev
                    .GetBoundingRectangles()
                    .ok()
                    .and_then(|sa| extract_rect(sa, true))
                    .or_else(|| {
                        if is_newline
                            && prev
                                .MoveEndpointByUnit(
                                    TextPatternRangeEndpoint_Start,
                                    TextUnit_Character,
                                    -1,
                                )
                                .unwrap_or(0)
                                != 0
                        {
                            prev.GetBoundingRectangles()
                                .ok()
                                .and_then(|sa| extract_rect(sa, true))
                        } else {
                            None
                        }
                    });

                if let Some(rc) = prev_rc {
                    if is_newline {
                        let line_h = (rc.bottom - rc.top).max((18.0 * scale).round() as i32);
                        let left = fallback_line_left.unwrap_or(rc.left);
                        return Some(RECT {
                            left,
                            top: rc.bottom,
                            right: left + 2,
                            bottom: rc.bottom + line_h,
                        });
                    }
                    return Some(RECT {
                        left: rc.right,
                        top: rc.top,
                        right: rc.right + 2,
                        bottom: rc.bottom,
                    });
                }
            }
        }

        if let Ok(next) = range.Clone() {
            if next
                .MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, 1)
                .unwrap_or(0)
                > 0
            {
                if let Ok(sa) = next.GetBoundingRectangles() {
                    if let Some(rc) = extract_rect(sa, false) {
                        return Some(RECT {
                            left: rc.left,
                            top: rc.top,
                            right: rc.left + 2,
                            bottom: rc.bottom,
                        });
                    }
                }
            }
        }

        None
    };

    let try_element_caret = |elem: &windows::Win32::UI::Accessibility::IUIAutomationElement| {
        if let Ok(pat2) = elem.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
        {
            let mut is_active = windows::core::BOOL(0);
            if let Ok(range) = pat2.GetCaretRange(&mut is_active) {
                if let Some(rc) = resolve_range_caret_rect(&range) {
                    return Some(rc);
                }
            }
        }
        if let Ok(pat) = elem.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            if let Ok(sel) = pat.GetSelection() {
                if sel.Length().unwrap_or(0) > 0 {
                    if let Ok(range) = sel.GetElement(0) {
                        if let Some(rc) = resolve_range_caret_rect(&range) {
                            return Some(rc);
                        }
                    }
                }
            }
        }
        None
    };

    let mut caret_rect = try_element_caret(&focused);
    if caret_rect.is_none() {
        // Some toolkits (e.g. Qt scroll viewports) focus an inner viewport while TextPattern
        // is hosted on its immediate parent element.
        if let Ok(walker) = uia.ControlViewWalker() {
            if let Ok(parent) = walker.GetParentElement(&focused) {
                caret_rect = try_element_caret(&parent);
            }
        }
    }

    (caret_rect, control_rect)
}

/// Fast non-COM caret resolution for Win32 `Edit` and `RichEdit` controls when `GetGUIThreadInfo`
/// reports an empty `rcCaret`. Checks window class strictly because `EM_POSFROMCHAR` differs by ABI.
unsafe fn get_edit_caret_rect(hwnd: HWND, scale: f32) -> Option<RECT> {
    if hwnd == 0 as _ {
        return None;
    }
    let mut cls_buf = [0u16; 64];
    let cls_len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
    if cls_len <= 0 {
        return None;
    }
    let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]).to_ascii_lowercase();
    let is_edit = cls == "edit";
    let is_richedit = cls.contains("richedit");
    if !is_edit && !is_richedit {
        return None;
    }

    const EM_GETSEL: u32 = 0x00B0;
    const EM_POSFROMCHAR: u32 = 0x00D6;

    let mut sel_start: u32 = 0;
    let mut sel_end: u32 = 0;
    let mut msg_res: usize = 0;
    if SendMessageTimeoutW(
        hwnd,
        EM_GETSEL,
        &mut sel_start as *mut u32 as WPARAM,
        &mut sel_end as *mut u32 as LPARAM,
        SMTO_ABORTIFHUNG,
        25,
        &mut msg_res,
    ) == 0
    {
        return None;
    }

    let mut client_rc: RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut client_rc) == 0 {
        return None;
    }

    let caret_idx = sel_end;
    let mut pt = POINT { x: 0, y: 0 };
    let mut x_advance = 0;

    if is_richedit {
        let ok = SendMessageTimeoutW(
            hwnd,
            EM_POSFROMCHAR,
            &mut pt as *mut POINT as WPARAM,
            caret_idx as LPARAM,
            SMTO_ABORTIFHUNG,
            25,
            &mut msg_res,
        ) != 0;
        if !ok {
            return None;
        }
    } else {
        let mut raw_res: usize = 0;
        let ok = SendMessageTimeoutW(
            hwnd,
            EM_POSFROMCHAR,
            caret_idx as WPARAM,
            0,
            SMTO_ABORTIFHUNG,
            25,
            &mut raw_res,
        ) != 0;
        let packed = raw_res as i32;
        if ok && packed != -1 {
            pt.x = (packed & 0xFFFF) as i16 as i32;
            pt.y = ((packed >> 16) & 0xFFFF) as i16 as i32;
        } else if caret_idx > 0
            && SendMessageTimeoutW(
                hwnd,
                EM_POSFROMCHAR,
                (caret_idx - 1) as WPARAM,
                0,
                SMTO_ABORTIFHUNG,
                25,
                &mut raw_res,
            ) != 0
            && (raw_res as i32) != -1
        {
            let prev = raw_res as i32;
            pt.x = (prev & 0xFFFF) as i16 as i32;
            pt.y = ((prev >> 16) & 0xFFFF) as i16 as i32;
            x_advance = (8.0 * scale).round() as i32;
        } else {
            return None;
        }
    }

    if pt.x < client_rc.left - 8
        || pt.x > client_rc.right + 8
        || pt.y < client_rc.top - 8
        || pt.y > client_rc.bottom + 8
    {
        return None;
    }

    pt.x += x_advance;
    ClientToScreen(hwnd, &mut pt);
    let line_h = (20.0 * scale).round() as i32;
    Some(RECT {
        left: pt.x,
        top: pt.y,
        right: pt.x + 2,
        bottom: pt.y + line_h,
    })
}

/// Positions the candidate popup below or cleanly above `anchor` without ever covering `[anchor.top, anchor.bottom]`.
fn place_popup_non_overlapping(
    anchor: RECT,
    total_width: i32,
    height: i32,
    work: RECT,
    scale: f32,
) -> (i32, i32) {
    let margin = 8;
    let gap = (6.0 * scale).round() as i32;

    let mut x = anchor.left;
    if x + total_width > work.right - margin {
        x = (work.right - total_width - margin).max(work.left + margin);
    }
    if x < work.left + margin {
        x = work.left + margin;
    }

    let below_y = anchor.bottom + gap;
    let above_y = anchor.top - height - gap;

    let mut y = if below_y + height <= work.bottom - margin {
        below_y
    } else if above_y >= work.top + margin {
        above_y
    } else {
        // Pick whichever side has more vertical room, then clamp
        let space_below = work.bottom - anchor.bottom;
        let space_above = anchor.top - work.top;
        if space_below >= space_above {
            (work.bottom - height - margin).max(work.top + margin)
        } else {
            work.top + margin
        }
    };

    // If vertical clamping forced the popup onto the caret line band, move horizontally beside the caret
    let pad_band = (2.0 * scale).round() as i32;
    let overlaps_vertically = y < anchor.bottom + pad_band && (y + height) > anchor.top - pad_band;
    if overlaps_vertically {
        let side_gap = (14.0 * scale).round() as i32;
        if anchor.right + side_gap + total_width <= work.right - margin {
            x = anchor.right + side_gap;
        } else if anchor.left - side_gap - total_width >= work.left + margin {
            x = anchor.left - side_gap - total_width;
        }
    }

    y = y.clamp(
        work.top + margin,
        (work.bottom - height - margin).max(work.top + margin),
    );
    (x, y)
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
    pub fn ensure_global() -> Option<Self> {
        if let Some(hwnd) = *CANDIDATE_HWND.lock().unwrap_or_else(|e| e.into_inner()) {
            if hwnd != 0 {
                return Some(Self { hwnd: hwnd as HWND });
            }
        }
        Self::new()
    }

    pub fn new() -> Option<Self> {
        if let Some(hwnd) = *CANDIDATE_HWND.lock().unwrap_or_else(|e| e.into_inner()) {
            if hwnd != 0 {
                return Some(Self { hwnd: hwnd as HWND });
            }
        }
        let _ = get_caret_probe_sender();
        let (tx, rx) = std::sync::mpsc::channel::<Option<usize>>();
        std::thread::spawn(move || unsafe {
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            let hmod = GetModuleHandleW(std::ptr::null());

            let class_name: Vec<u16> = "LekhaniCandidateWin\0".encode_utf16().collect();
            let ipc_title: Vec<u16> = lekhani_settings::WINDOWS_TSF_IPC_WINDOW
                .encode_utf16()
                .collect();
            let wnd_class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(candidate_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hmod,
                hIcon: 0 as _,
                hCursor: LoadCursorW(0 as _, IDC_ARROW),
                hbrBackground: 0 as _,
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wnd_class);

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                ipc_title.as_ptr(),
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
                let _ = tx.send(None);
                return;
            }

            apply_dwm_modern_styling(hwnd, CANDIDATE_DARK_MODE.load(Ordering::SeqCst));
            *CANDIDATE_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);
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

        let fg_hwnd = unsafe { GetForegroundWindow() } as usize;
        {
            let mut pending = PENDING_UPDATE.lock().unwrap_or_else(|e| e.into_inner());
            *pending = Some(PendingCandidateUpdate {
                aux_text: aux_text.to_string(),
                candidates: candidates.iter().take(5).cloned().collect(),
                selected_index,
                horizontal,
                fg_hwnd,
                anchor_override: None,
            });
        }
        unsafe {
            PostMessageW(self.hwnd, WM_CANDIDATE_SHOW, 0, 0);
        }
    }

    pub fn update_from_tsf(
        &self,
        aux_text: String,
        candidates: Vec<String>,
        selected_index: usize,
        horizontal: bool,
        anchor_override: Option<[i32; 4]>,
    ) {
        if candidates.is_empty() {
            self.hide();
            return;
        }
        let fg_hwnd = unsafe { GetForegroundWindow() } as usize;
        {
            let mut pending = PENDING_UPDATE.lock().unwrap_or_else(|e| e.into_inner());
            *pending = Some(PendingCandidateUpdate {
                aux_text,
                candidates: candidates.into_iter().take(5).collect(),
                selected_index,
                horizontal,
                fg_hwnd,
                anchor_override,
            });
        }
        unsafe {
            PostMessageW(self.hwnd, WM_CANDIDATE_SHOW, 0, 0);
        }
    }

    pub fn hide(&self) {
        {
            let mut pending = PENDING_UPDATE.lock().unwrap_or_else(|e| e.into_inner());
            *pending = None;
        }
        {
            let mut data = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
            *data = None;
        }
        unsafe {
            PostMessageW(self.hwnd, WM_CANDIDATE_HIDE, 0, 0);
        }
    }
}

unsafe fn compute_popup_position(
    fg_hwnd: HWND,
    cand_hwnd: HWND,
    total_width: i32,
    height: i32,
    scale: f32,
    allow_async_probe: bool,
) -> (i32, i32) {
    let mut fg_rect: RECT = std::mem::zeroed();
    let fg_valid = fg_hwnd != 0 as _ && GetWindowRect(fg_hwnd, &mut fg_rect) != 0;

    let mut anchor_rect: Option<RECT> = None;
    let mut gui_info: GUITHREADINFO = std::mem::zeroed();
    gui_info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    let mut gui_ok = false;

    // 1. Fast Win32 Foreground Caret Resolution (GetGUIThreadInfo, non-COM)
    if fg_hwnd != 0 as _ {
        let mut thread_id = 0;
        let fg_thread = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
            fg_hwnd,
            &mut thread_id,
        );

        gui_ok = if fg_thread != 0 {
            GetGUIThreadInfo(fg_thread, &mut gui_info) != 0
        } else {
            GetGUIThreadInfo(0, &mut gui_info) != 0
        };

        if gui_ok {
            let rc = gui_info.rcCaret;
            let has_valid_rc = (rc.right > rc.left || rc.bottom > rc.top)
                && (rc.bottom - rc.top > 2)
                && (rc.bottom - rc.top < (120.0 * scale).round() as i32);

            let target_hwnd = if gui_info.hwndCaret != 0 as _ {
                gui_info.hwndCaret
            } else if gui_info.hwndFocus != 0 as _ {
                gui_info.hwndFocus
            } else {
                fg_hwnd
            };

            if has_valid_rc && target_hwnd != 0 as _ {
                let mut top_left = POINT {
                    x: rc.left,
                    y: rc.top,
                };
                let mut bottom_right = POINT {
                    x: rc.right.max(rc.left + 2),
                    y: rc.bottom,
                };
                ClientToScreen(target_hwnd, &mut top_left);
                ClientToScreen(target_hwnd, &mut bottom_right);
                let screen_rc = RECT {
                    left: top_left.x,
                    top: top_left.y,
                    right: bottom_right.x,
                    bottom: bottom_right.y,
                };
                if is_rect_plausible(screen_rc, fg_valid, fg_rect) {
                    anchor_rect = Some(screen_rc);
                }
            } else if gui_info.hwndFocus != 0 as _ {
                if let Some(rc) = get_edit_caret_rect(gui_info.hwndFocus, scale) {
                    if is_rect_plausible(rc, fg_valid, fg_rect) {
                        anchor_rect = Some(rc);
                    }
                }
            }
        }
    }

    // 2. Recent asynchronous MSAA / UIA result (non-blocking)
    let mut async_control_rect: Option<RECT> = None;
    if anchor_rect.is_none() && fg_hwnd != 0 as _ {
        if let Ok(guard) = CACHED_ASYNC_CARET.lock() {
            if let Some(res) = *guard {
                if res.fg_hwnd == fg_hwnd as usize
                    && res.updated_at.elapsed() < Duration::from_secs(3)
                {
                    if let Some(rc) = res.caret_rect {
                        if is_rect_plausible(rc, fg_valid, fg_rect) {
                            anchor_rect = Some(rc);
                        }
                    }
                    async_control_rect = res.control_rect;
                }
            }
        }
        // Trigger non-blocking background MSAA/UIA resolution on dedicated MTA thread
        if allow_async_probe {
            let _ = get_caret_probe_sender().try_send(CaretProbeRequest {
                fg_hwnd: fg_hwnd as usize,
                caret_hwnd: if gui_ok {
                    gui_info.hwndCaret as usize
                } else {
                    0
                },
                focus_hwnd: if gui_ok {
                    gui_info.hwndFocus as usize
                } else {
                    0
                },
                scale,
            });
        }
    }

    // 3. High-precision Last Click Hint for apps where UIA has not responded yet
    if anchor_rect.is_none() && fg_valid {
        if let Ok(guard) = LAST_CLICK_POS.lock() {
            if let Some((hint_hwnd, hint_pt)) = *guard {
                if hint_hwnd == fg_hwnd as usize
                    && hint_pt.x >= fg_rect.left
                    && hint_pt.x <= fg_rect.right
                    && hint_pt.y >= fg_rect.top
                    && hint_pt.y <= fg_rect.bottom
                {
                    let half_line = (12.0 * scale).round() as i32;
                    anchor_rect = Some(RECT {
                        left: hint_pt.x,
                        top: hint_pt.y - half_line,
                        right: hint_pt.x + 2,
                        bottom: hint_pt.y + half_line,
                    });
                }
            }
        }
    }

    // 4. Focused Input Control Bounds
    if anchor_rect.is_none() {
        if let Some(ctrl_rc) = async_control_rect {
            if is_rect_plausible(ctrl_rc, fg_valid, fg_rect) {
                anchor_rect = Some(anchor_from_control_rect(ctrl_rc, scale));
            }
        }
    }
    if anchor_rect.is_none()
        && gui_ok
        && gui_info.hwndFocus != 0 as _
        && gui_info.hwndFocus != fg_hwnd
    {
        let mut focus_rect: RECT = std::mem::zeroed();
        if GetWindowRect(gui_info.hwndFocus, &mut focus_rect) != 0 {
            let w = focus_rect.right - focus_rect.left;
            let h = focus_rect.bottom - focus_rect.top;
            if w > 20 && h > 10 && h < (220.0 * scale).round() as i32 {
                anchor_rect = Some(anchor_from_control_rect(focus_rect, scale));
            }
        }
    }

    let ref_pt = anchor_rect
        .map(|r| POINT {
            x: r.left,
            y: r.bottom,
        })
        .unwrap_or_else(|| {
            if fg_valid {
                POINT {
                    x: fg_rect.right - 24,
                    y: fg_rect.bottom - 24,
                }
            } else {
                let mut cur = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cur);
                cur
            }
        });
    let mut monitor_info: MONITORINFO = std::mem::zeroed();
    monitor_info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let h_monitor = if ref_pt.x != 0 || ref_pt.y != 0 {
        MonitorFromPoint(ref_pt, MONITOR_DEFAULTTONEAREST)
    } else {
        MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST)
    };
    let work_rect = if h_monitor != 0 as _ && GetMonitorInfoW(h_monitor, &mut monitor_info) != 0 {
        monitor_info.rcWork
    } else {
        let _ = cand_hwnd;
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        }
    };

    if let Some(anchor) = anchor_rect {
        place_popup_non_overlapping(anchor, total_width, height, work_rect, scale)
    } else if fg_valid {
        let margin = 16;
        let x = (fg_rect.right - total_width - margin).clamp(
            work_rect.left + 8,
            (work_rect.right - total_width - 8).max(work_rect.left + 8),
        );
        let y = (fg_rect.bottom - height - margin).clamp(
            work_rect.top + 8,
            (work_rect.bottom - height - 8).max(work_rect.top + 8),
        );
        (x, y)
    } else {
        let margin = 16;
        (
            (work_rect.right - total_width - margin).max(work_rect.left + 8),
            (work_rect.bottom - height - margin).max(work_rect.top + 8),
        )
    }
}

unsafe fn perform_candidate_show(hwnd: HWND) {
    let pending = {
        let mut guard = PENDING_UPDATE.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    let Some(pending) = pending else {
        return;
    };
    if pending.candidates.is_empty() {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }

    let fg_hwnd = if pending.fg_hwnd != 0 {
        pending.fg_hwnd as HWND
    } else {
        GetForegroundWindow()
    };
    let dpi_hwnd = if fg_hwnd != 0 as _ { fg_hwnd } else { hwnd };
    let scale = (get_window_dpi(dpi_hwnd) as f32 / 96.0).max(1.0);
    let display_cands = pending.candidates;
    let is_prediction = pending.aux_text.is_empty();
    let display_cands = if is_prediction {
        lekhani_settings::filter_prediction_candidates(&display_cands)
    } else {
        display_cands
    };
    if display_cands.is_empty() {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    let count = display_cands.len().max(1);
    let badge_text = if is_prediction {
        "✦".to_string()
    } else {
        pending.aux_text
    };

    let mut aux_width = 0;
    let mut item_widths = Vec::with_capacity(count);
    let hdc_screen = GetDC(0 as _);
    if hdc_screen != 0 as _ {
        let (font, segoe_font) = get_cached_candidate_fonts(scale);
        let old_font = SelectObject(hdc_screen, font as _);

        for (i, c) in display_cands.iter().enumerate() {
            let label = format!("{} {}", i + 1, c);
            let label_utf16: Vec<u16> = label.encode_utf16().collect();
            let mut sz: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(
                hdc_screen,
                label_utf16.as_ptr(),
                label_utf16.len() as i32,
                &mut sz,
            );
            let min_w = (34.0 * scale).round() as i32;
            let pad = (10.0 * scale).round() as i32;
            let w = (sz.cx + pad).max(min_w);
            item_widths.push(w);
        }

        if !badge_text.is_empty() {
            SelectObject(hdc_screen, segoe_font as _);
            let aux_utf16: Vec<u16> = badge_text.encode_utf16().collect();
            let mut sz_aux: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(
                hdc_screen,
                aux_utf16.as_ptr(),
                aux_utf16.len() as i32,
                &mut sz_aux,
            );
            let pad_aux = if is_prediction {
                (8.0 * scale).round() as i32
            } else {
                (10.0 * scale).round() as i32
            };
            let min_aux = if is_prediction {
                (22.0 * scale).round() as i32
            } else {
                (26.0 * scale).round() as i32
            };
            aux_width = (sz_aux.cx + pad_aux).max(min_aux);
        }

        SelectObject(hdc_screen, old_font);
        ReleaseDC(0 as _, hdc_screen);
    } else {
        let fallback_w = (54.0 * scale).round() as i32;
        item_widths.resize(count, fallback_w);
        if !badge_text.is_empty() {
            aux_width = (30.0 * scale).round() as i32;
        }
    }

    let (total_width, height) = if pending.horizontal {
        let edge_x = (5.0 * scale).round() as i32;
        let sum_w: i32 = item_widths.iter().sum();
        let spacing = (count.saturating_sub(1) as i32) * (2.0 * scale).round() as i32;
        let aux_extra = if aux_width > 0 {
            aux_width + (8.0 * scale).round() as i32
        } else {
            0
        };
        (
            sum_w + spacing + aux_extra + edge_x * 2,
            (26.0 * scale).round() as i32,
        )
    } else {
        let default_w = (130.0 * scale).round() as i32;
        let min_col_w = (136.0 * scale).round() as i32;
        let max_w = item_widths
            .iter()
            .cloned()
            .max()
            .unwrap_or(default_w)
            .max(min_col_w)
            .max(aux_width + (18.0 * scale).round() as i32);
        let pad = (10.0 * scale).round() as i32;
        let row_h = (22.0 * scale).round() as i32;
        let header_h = if aux_width > 0 {
            (20.0 * scale).round() as i32
        } else {
            0
        };
        let margin = (6.0 * scale).round() as i32;
        (max_w + pad, (count as i32 * row_h) + header_h + margin)
    };

    let (x, y) = if let Some([left, top, right, bottom]) = pending.anchor_override {
        let anchor = RECT {
            left,
            top,
            right: right.max(left + 2),
            bottom,
        };
        let mut fg_rect: RECT = std::mem::zeroed();
        let fg_valid = fg_hwnd != 0 as _ && GetWindowRect(fg_hwnd, &mut fg_rect) != 0;
        let max_anchor_h = (96.0 * scale).round() as i32;
        if anchor.bottom > anchor.top
            && (anchor.bottom - anchor.top) <= max_anchor_h
            && is_rect_plausible(anchor, fg_valid, fg_rect)
        {
            let mut monitor_info: MONITORINFO = std::mem::zeroed();
            monitor_info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let h_monitor =
                MonitorFromPoint(POINT { x: left, y: bottom }, MONITOR_DEFAULTTONEAREST);
            let work_rect =
                if h_monitor != 0 as _ && GetMonitorInfoW(h_monitor, &mut monitor_info) != 0 {
                    monitor_info.rcWork
                } else {
                    RECT {
                        left: 0,
                        top: 0,
                        right: GetSystemMetrics(SM_CXSCREEN),
                        bottom: GetSystemMetrics(SM_CYSCREEN),
                    }
                };
            place_popup_non_overlapping(anchor, total_width, height, work_rect, scale)
        } else {
            compute_popup_position(fg_hwnd, hwnd, total_width, height, scale, true)
        }
    } else {
        compute_popup_position(fg_hwnd, hwnd, total_width, height, scale, true)
    };

    {
        let mut data = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
        *data = Some(CandidateData {
            aux_text: badge_text,
            aux_width,
            candidates: display_cands,
            item_widths,
            selected_index: pending.selected_index,
            horizontal: pending.horizontal,
            total_width,
            height,
            screen_pos: (x, y),
            scale,
            is_prediction,
        });
    }

    let dark = CANDIDATE_DARK_MODE.load(Ordering::SeqCst);
    let has_dwm_corners = apply_dwm_modern_styling(hwnd, dark);
    CANDIDATE_HAS_DWM_CORNERS.store(has_dwm_corners, Ordering::SeqCst);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        total_width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    if !has_dwm_corners {
        let corner_r = (8.0 * scale).round() as i32;
        let rgn = CreateRoundRectRgn(0, 0, total_width + 1, height + 1, corner_r, corner_r);
        if rgn != 0 as _ {
            SetWindowRgn(hwnd, rgn, 1);
        }
    } else {
        SetWindowRgn(hwnd, 0 as _, 1);
    }
    InvalidateRect(hwnd, std::ptr::null(), 1);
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
            data.aux_width + (8.0 * scale).round() as i32
        } else {
            0
        };
        let edge_x = (5.0 * scale).round() as i32;
        let mut cur_x = edge_x + aux_offset;
        let pad_x = (2.0 * scale).round() as i32;
        for (i, &w) in data.item_widths.iter().take(count).enumerate() {
            if rel_x >= cur_x && rel_x <= cur_x + w + pad_x {
                return Some(i);
            }
            cur_x += w + pad_x;
        }
        None
    } else {
        let header_h = if data.aux_width > 0 {
            (20.0 * scale).round() as i32
        } else {
            0
        };
        let item_h = (22.0 * scale).round() as i32;
        let pad_top = (3.0 * scale).round() as i32 + header_h;
        for i in 0..count {
            let top = pad_top + (i as i32 * item_h);
            if rel_y >= top && rel_y <= top + item_h {
                return Some(i);
            }
        }
        None
    }
}

#[allow(dead_code)]
pub fn hide_candidate_window() {
    if let Ok(mut data) = CANDIDATE_DATA.lock() {
        *data = None;
    }
    if let Ok(guard) = CANDIDATE_HWND.lock() {
        if let Some(hwnd) = *guard {
            unsafe {
                PostMessageW(hwnd as HWND, WM_CANDIDATE_HIDE, 0, 0);
            }
        }
    }
}

unsafe extern "system" fn candidate_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CANDIDATE_SHOW => {
            perform_candidate_show(hwnd);
            0
        }
        WM_CANDIDATE_REPOSITION => {
            let probe_fg = wparam;
            let fg_now = GetForegroundWindow() as usize;
            if probe_fg != 0 && fg_now == probe_fg {
                let dims = {
                    let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                    guard
                        .as_ref()
                        .filter(|d| !d.candidates.is_empty())
                        .map(|d| (d.screen_pos, d.total_width, d.height, d.scale))
                };
                if let Some((old_pos, total_width, height, scale)) = dims {
                    let (nx, ny) = compute_popup_position(
                        probe_fg as HWND,
                        hwnd,
                        total_width,
                        height,
                        scale,
                        false,
                    );
                    if (nx - old_pos.0).abs() > 2 || (ny - old_pos.1).abs() > 2 {
                        {
                            let mut guard =
                                CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(ref mut d) = *guard {
                                d.screen_pos = (nx, ny);
                            }
                        }
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            nx,
                            ny,
                            0,
                            0,
                            windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                                | SWP_NOACTIVATE
                                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
                        );
                    }
                }
            }
            0
        }
        WM_CANDIDATE_HIDE => {
            CANDIDATE_TRACKING.store(false, Ordering::Relaxed);
            *CANDIDATE_HOVER.lock().unwrap_or_else(|e| e.into_inner()) = None;
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_SETCURSOR => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let over_item = {
                let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .as_ref()
                    .and_then(|d| hit_test_data(d, pt.x, pt.y))
                    .is_some()
            };
            SetCursor(LoadCursorW(
                0 as _,
                if over_item { IDC_HAND } else { IDC_ARROW },
            ));
            1
        }
        WM_MOUSEMOVE => {
            if !CANDIDATE_TRACKING.swap(true, Ordering::Relaxed) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            ClientToScreen(hwnd, &mut pt);
            let hit = {
                let guard = CANDIDATE_DATA.lock().unwrap_or_else(|e| e.into_inner());
                guard.as_ref().and_then(|d| hit_test_data(d, pt.x, pt.y))
            };
            let changed = {
                let mut h = CANDIDATE_HOVER.lock().unwrap_or_else(|e| e.into_inner());
                if *h != hit {
                    *h = hit;
                    true
                } else {
                    false
                }
            };
            if changed {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE_EVT => {
            CANDIDATE_TRACKING.store(false, Ordering::Relaxed);
            let changed = {
                let mut h = CANDIDATE_HOVER.lock().unwrap_or_else(|e| e.into_inner());
                if h.is_some() {
                    *h = None;
                    true
                } else {
                    false
                }
            };
            if changed {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_COPYDATA => {
            if lparam != 0 {
                let cds = &*(lparam as *const COPYDATASTRUCT);
                if cds.dwData == lekhani_settings::WINDOWS_TSF_IPC_MAGIC
                    && !cds.lpData.is_null()
                    && cds.cbData > 0
                {
                    let bytes =
                        std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                    if let Some(msg) =
                        lekhani_settings::TsfIpcMessage::decode_ipc(bytes)
                    {
                        match msg {
                            lekhani_settings::TsfIpcMessage::ShowCandidates {
                                aux,
                                candidates,
                                selected,
                                horizontal,
                                anchor_rect,
                            } => {
                                let cw = CandidateWindow { hwnd };
                                cw.update_from_tsf(
                                    aux,
                                    candidates,
                                    selected,
                                    horizontal,
                                    anchor_rect,
                                );
                            }
                            lekhani_settings::TsfIpcMessage::HideCandidates => {
                                let cw = CandidateWindow { hwnd };
                                cw.hide();
                            }
                            lekhani_settings::TsfIpcMessage::ModeChanged {
                                is_bengali,
                                layout_name,
                                show_osd,
                            } => {
                                crate::notify_mode_from_tsf(is_bengali, &layout_name, show_osd);
                            }
                            lekhani_settings::TsfIpcMessage::CandidateSelected { .. } => {}
                            lekhani_settings::TsfIpcMessage::TipFocus { fg_hwnd, active } => {
                                if active && fg_hwnd != 0 {
                                    crate::win_hook::set_tsf_active_hwnd(fg_hwnd);
                                } else {
                                    crate::win_hook::clear_tsf_active_hwnd_if_not_foreground();
                                }
                            }
                            lekhani_settings::TsfIpcMessage::Toast { title, subtitle } => {
                                crate::win_osd::show_global_osd(&title, &subtitle, true);
                            }
                        }
                        return 1;
                    }
                }
            }
            0
        }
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
                if crate::win_hook::is_hook_running() {
                    crate::win_hook::commit_candidate_by_index(idx);
                } else {
                    crate::win_hook::send_tsf_candidate_pick(idx);
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn apply_dwm_modern_styling(hwnd: HWND, dark: bool) -> bool {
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

            // DWMWA_BORDER_COLOR (34): Matches Topbar slate border
            let border_color: u32 = if dark { 0x0046_372C } else { 0x00E1_D5CB };
            set_attr(
                hwnd,
                34,
                &border_color as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        FreeLibrary(lib);
    }
    CANDIDATE_HAS_DWM_CORNERS.store(has_dwm_corners, Ordering::SeqCst);
    has_dwm_corners
}

/// Caches `(Nirmala UI 13pt, Segoe UI 11pt)` HFONT handles keyed by rounded DPI percent
/// so fast typing doesn't call `CreateFontW` / `DeleteObject` on every paint and measure pass.
unsafe fn get_cached_candidate_fonts(scale: f32) -> (isize, isize) {
    static FONT_CACHE: std::sync::OnceLock<Mutex<std::collections::HashMap<u32, (isize, isize)>>> =
        std::sync::OnceLock::new();
    let key = (scale * 100.0).round() as u32;
    let cache = FONT_CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&pair) = map.get(&key) {
        return pair;
    }
    let font_name: Vec<u16> = "Nirmala UI\0".encode_utf16().collect();
    let font_size = (-13.0 * scale).round() as i32;
    let nirmala = CreateFontW(
        font_size,
        0,
        0,
        0,
        500,
        0,
        0,
        0,
        1,
        0,
        0,
        4, // ANTIALIASED_QUALITY
        0,
        font_name.as_ptr(),
    ) as isize;
    let segoe_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let segoe_size = (-11.0 * scale).round() as i32;
    let segoe = CreateFontW(
        segoe_size,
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
        4, // ANTIALIASED_QUALITY
        0,
        segoe_name.as_ptr(),
    ) as isize;
    map.insert(key, (nirmala, segoe));
    (nirmala, segoe)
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

    let dark = CANDIDATE_DARK_MODE.load(Ordering::SeqCst);

    // Create top-down 32-bit BGRA DIB section so tiny_skia can draw anti-aliased pills & sparkle.
    let mem_dc = CreateCompatibleDC(hdc);
    if mem_dc == 0 as _ {
        return;
    }
    let bmi = windows_sys::Win32::Graphics::Gdi::BITMAPINFO {
        bmiHeader: windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER {
            biSize: std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>()
                as u32,
            biWidth: win_w,
            biHeight: -win_h, // top-down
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
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);
    let px_slice: &mut [u32] =
        std::slice::from_raw_parts_mut(dib_bits as *mut u32, (win_w * win_h) as usize);

    // Theme colors (0x00BBGGRR for GDI), matching Option B native Win11 monochrome OSD:
    let bg_color = if dark { 0x0024_2020 } else { 0x00FC_FCFD };
    let border_color = if dark { 0x003D_3A3A } else { 0x00E4_E4E7 };
    let active_pill_color = if dark { 0x0039_3435 } else { 0x00EE_ECEB };
    let active_text_color = if dark { 0x00FF_FFFF } else { 0x0011_1827 };
    let inactive_text_color = if dark { 0x00D1_CAC7 } else { 0x003B_4148 };
    let index_active_color = if dark { 0x00A6_A19F } else { 0x006B_7280 };
    let index_inactive_color = if dark { 0x0078_7270 } else { 0x009C_A3AF };

    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &client_rect, bg_brush);
    DeleteObject(bg_brush as _);

    if !CANDIDATE_HAS_DWM_CORNERS.load(Ordering::SeqCst) {
        let border_brush = CreateSolidBrush(border_color);
        windows_sys::Win32::Graphics::Gdi::FrameRect(mem_dc, &client_rect, border_brush);
        DeleteObject(border_brush as _);
    }

    SetBkMode(mem_dc, TRANSPARENT as _);

    // Reuse DPI-cached HFONT handles (no per-paint CreateFontW / DeleteObject churn).
    let (font, segoe_font) = get_cached_candidate_fonts(scale);

    let count = data.candidates.len().min(5);
    let mut cur_x = (5.0 * scale).round() as i32;
    let item_height = (20.0 * scale).round() as i32;
    let pad_y = (3.0 * scale).round() as i32;
    let pad_x = (2.0 * scale).round() as i32;
    let radius = (5.0 * scale).round() as i32;
    let row_h = (22.0 * scale).round() as i32;

    // Subtle, borderless aux badge styling
    let is_prediction = data.is_prediction;
    let aux_bg_color = if is_prediction {
        if dark {
            0x0024_2E1F
        } else {
            0x00EC_F5EE
        }
    } else if dark {
        0x002B_201A
    } else {
        0x00F0_EBE6
    };
    let aux_text_color = if is_prediction {
        if dark {
            0x0099_D334 // #34D399 emerald
        } else {
            0x0069_9605 // #059669 emerald
        }
    } else if dark {
        0x00B8_A394
    } else {
        0x0069_5547
    };
    let sep_color = if dark { 0x0036_2923 } else { 0x00E0_D6CE };

    // 1. Paint Badge (if non-empty)
    if data.horizontal && data.aux_width > 0 && !data.aux_text.is_empty() {
        let aux_rect = RECT {
            left: cur_x,
            top: pad_y,
            right: cur_x + data.aux_width,
            bottom: pad_y + item_height,
        };

        crate::win_gfx::draw_aa_round_rect_bgra(
            px_slice,
            win_w,
            win_h,
            aux_rect,
            radius as f32,
            Some(aux_bg_color),
            None,
            0.0,
        );

        if is_prediction {
            let cx = (aux_rect.left + aux_rect.right) as f32 * 0.5;
            let cy = (aux_rect.top + aux_rect.bottom) as f32 * 0.5;
            crate::win_gfx::draw_aa_sparkle_bgra(
                px_slice,
                win_w,
                win_h,
                cx,
                cy,
                5.2 * scale,
                aux_text_color,
            );
        } else {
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
        }

        cur_x += data.aux_width + (3.0 * scale).round() as i32;

        let sep_pen = CreatePen(PS_SOLID, 1, sep_color);
        let old_pen = SelectObject(mem_dc, sep_pen as _);
        MoveToEx(
            mem_dc,
            cur_x,
            pad_y + (3.0 * scale).round() as i32,
            std::ptr::null_mut(),
        );
        LineTo(
            mem_dc,
            cur_x,
            pad_y + item_height - (3.0 * scale).round() as i32,
        );
        SelectObject(mem_dc, old_pen);
        DeleteObject(sep_pen as _);

        cur_x += (5.0 * scale).round() as i32;
    }

    let mut header_offset = 0;
    if !data.horizontal && data.aux_width > 0 && !data.aux_text.is_empty() {
        let header_h = (18.0 * scale).round() as i32;
        let header_rect = RECT {
            left: (7.0 * scale).round() as i32,
            top: (3.0 * scale).round() as i32,
            right: client_rect.right - (7.0 * scale).round() as i32,
            bottom: (3.0 * scale).round() as i32 + header_h,
        };

        let old_f = SelectObject(mem_dc, segoe_font as _);
        SetTextColor(mem_dc, aux_text_color);
        let header_str = data.aux_text.clone();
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

        let sep_y = (3.0 * scale).round() as i32 + header_h + (1.0 * scale).round() as i32;
        let sep_pen = CreatePen(PS_SOLID, 1, sep_color);
        let old_pen = SelectObject(mem_dc, sep_pen as _);
        MoveToEx(
            mem_dc,
            (5.0 * scale).round() as i32,
            sep_y,
            std::ptr::null_mut(),
        );
        LineTo(
            mem_dc,
            client_rect.right - (5.0 * scale).round() as i32,
            sep_y,
        );
        SelectObject(mem_dc, old_pen);
        DeleteObject(sep_pen as _);

        header_offset = header_h + (2.0 * scale).round() as i32;
    }

    // 2. Paint Candidates with compact numbering
    let old_font = SelectObject(mem_dc, font as _);
    let hover_idx = *CANDIDATE_HOVER.lock().unwrap_or_else(|e| e.into_inner());
    let hover_pill_color = if dark { 0x002B_201A } else { 0x00EA_E4DF };

    for i in 0..count {
        let item_w = data
            .item_widths
            .get(i)
            .copied()
            .unwrap_or((44.0 * scale).round() as i32);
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
                left: (5.0 * scale).round() as i32,
                top: pad_y + header_offset + (i as i32 * row_h),
                right: client_rect.right - (5.0 * scale).round() as i32,
                bottom: pad_y + header_offset + (i as i32 * row_h) + item_height,
            }
        };

        if i == data.selected_index {
            crate::win_gfx::draw_aa_round_rect_bgra(
                px_slice,
                win_w,
                win_h,
                item_rect,
                radius as f32,
                Some(active_pill_color),
                None,
                0.0,
            );

            SetTextColor(mem_dc, active_text_color);
        } else if hover_idx == Some(i) {
            crate::win_gfx::draw_aa_round_rect_bgra(
                px_slice,
                win_w,
                win_h,
                item_rect,
                radius as f32,
                Some(hover_pill_color),
                None,
                0.0,
            );

            SetTextColor(mem_dc, inactive_text_color);
        } else {
            SetTextColor(mem_dc, inactive_text_color);
        }

        let is_sel = i == data.selected_index;
        let word_color = if is_sel {
            active_text_color
        } else {
            inactive_text_color
        };
        let idx_color = if is_sel {
            index_active_color
        } else {
            index_inactive_color
        };

        if data.horizontal {
            let idx_str = format!("{}", i + 1);
            let mut idx_utf16: Vec<u16> = idx_str.encode_utf16().collect();
            let mut word_utf16: Vec<u16> = data.candidates[i].encode_utf16().collect();

            SelectObject(mem_dc, segoe_font as _);
            let mut idx_sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(
                mem_dc,
                idx_utf16.as_ptr(),
                idx_utf16.len() as i32,
                &mut idx_sz,
            );
            SelectObject(mem_dc, font as _);
            let mut word_sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(
                mem_dc,
                word_utf16.as_ptr(),
                word_utf16.len() as i32,
                &mut word_sz,
            );
            let gap = (4.0 * scale).round() as i32;
            let total_w = idx_sz.cx + gap + word_sz.cx;
            let start_x = item_rect.left + ((item_rect.right - item_rect.left) - total_w) / 2;

            SelectObject(mem_dc, segoe_font as _);
            SetTextColor(mem_dc, idx_color);
            let mut idx_rect = RECT {
                left: start_x,
                top: item_rect.top,
                right: start_x + idx_sz.cx,
                bottom: item_rect.bottom,
            };
            DrawTextW(
                mem_dc,
                idx_utf16.as_mut_ptr(),
                idx_utf16.len() as i32,
                &mut idx_rect,
                DT_VCENTER | DT_SINGLELINE,
            );

            SelectObject(mem_dc, font as _);
            SetTextColor(mem_dc, word_color);
            let mut word_rect = RECT {
                left: start_x + idx_sz.cx + gap,
                top: item_rect.top,
                right: item_rect.right,
                bottom: item_rect.bottom,
            };
            DrawTextW(
                mem_dc,
                word_utf16.as_mut_ptr(),
                word_utf16.len() as i32,
                &mut word_rect,
                DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            // Option 1 — Vertical Editorial List: Bengali word on left, quiet keycap digit on right.
            let mut word_utf16: Vec<u16> = data.candidates[i].encode_utf16().collect();
            let mut word_rect = item_rect;
            word_rect.left += (9.0 * scale).round() as i32;
            word_rect.right -= (22.0 * scale).round() as i32;
            SelectObject(mem_dc, font as _);
            SetTextColor(mem_dc, word_color);
            DrawTextW(
                mem_dc,
                word_utf16.as_mut_ptr(),
                word_utf16.len() as i32,
                &mut word_rect,
                DT_VCENTER | DT_SINGLELINE,
            );

            let idx_str = format!("{}", i + 1);
            let mut idx_utf16: Vec<u16> = idx_str.encode_utf16().collect();
            let mut idx_rect = item_rect;
            idx_rect.right -= (9.0 * scale).round() as i32;
            SelectObject(mem_dc, segoe_font as _);
            SetTextColor(mem_dc, idx_color);
            DrawTextW(
                mem_dc,
                idx_utf16.as_mut_ptr(),
                idx_utf16.len() as i32,
                &mut idx_rect,
                windows_sys::Win32::Graphics::Gdi::DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    SelectObject(mem_dc, old_font);

    // Blit from double-buffered memory DC to screen HDC in one atomic hardware operation
    BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);

    // Clean up memory DC and bitmap
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}
