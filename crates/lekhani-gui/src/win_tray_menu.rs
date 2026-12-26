//! Native-grade rounded monochrome popup menu for the Windows System Tray.
//! Reuses `win_gfx` AA primitives, matches the Option B Win11 OSD & Candidate Strip palette,
//! supports in-place layout selection (no fragile cascading menus), full keyboard navigation,
//! multi-monitor work-area clamping, and clean click-outside dismissal.
#![cfg(windows)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW,
    LineTo, MonitorFromPoint, MoveToEx, SelectObject, SetBkMode, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, IsWindowVisible, KillTimer,
    LoadCursorW, PostMessageW, RegisterClassW, SetForegroundWindow, SetTimer, SetWindowPos,
    ShowWindow, HWND_TOPMOST, IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_ACTIVATE,
    WM_COMMAND, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
    WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const ID_TRAY_SWITCH_TOPBAR: usize = 1000;
const ID_TRAY_TOGGLE: usize = 1001;
const ID_TRAY_SETTINGS: usize = 1002;
const ID_TRAY_EXIT: usize = 1003;
const ID_TRAY_VIEWER: usize = 1004;
const ID_TRAY_TOOLS: usize = 1005;
const ID_LAYOUT_BASE: usize = 2000;

const CMD_OPEN_LAYOUTS: usize = 9001;
const CMD_BACK: usize = 9002;

const WA_INACTIVE: usize = 0;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_FADE: usize = 41;

#[derive(Clone)]
enum MenuItem {
    Action {
        id: usize,
        label: String,
        shortcut: &'static str,
        checked: bool,
        submenu: bool,
    },
    Separator,
}

struct MenuState {
    owner: isize,
    dark: bool,
    is_bengali: bool,
    active_layout: String,
    layouts: Vec<String>,
    in_layouts: bool,
    items: Vec<MenuItem>,
    selected: Option<usize>,
    anchor_x: i32,
    anchor_y: i32,
    has_dwm_corners: bool,
}

static MENU_STATE: OnceLock<Mutex<MenuState>> = OnceLock::new();
static MENU_HWND: AtomicUsize = AtomicUsize::new(0);
static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);
static LAST_HIDE_TIME: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();

fn record_hide_time() {
    let m = LAST_HIDE_TIME.get_or_init(|| Mutex::new(None));
    *m.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}

fn hidden_just_now() -> bool {
    let m = LAST_HIDE_TIME.get_or_init(|| Mutex::new(None));
    m.lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t.elapsed().as_millis() < 180)
}

fn state_mutex() -> &'static Mutex<MenuState> {
    MENU_STATE.get_or_init(|| {
        Mutex::new(MenuState {
            owner: 0,
            dark: true,
            is_bengali: false,
            active_layout: String::new(),
            layouts: Vec::new(),
            in_layouts: false,
            items: Vec::new(),
            selected: None,
            anchor_x: 0,
            anchor_y: 0,
            has_dwm_corners: false,
        })
    })
}

fn build_main_items(is_bengali: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::Action {
            id: ID_TRAY_SWITCH_TOPBAR,
            label: "Switch to Floating Topbar".to_string(),
            shortcut: "",
            checked: false,
            submenu: false,
        },
        MenuItem::Separator,
        MenuItem::Action {
            id: ID_TRAY_TOGGLE,
            label: if is_bengali {
                "Switch to English".to_string()
            } else {
                "Switch to Bengali".to_string()
            },
            shortcut: "F12",
            checked: false,
            submenu: false,
        },
        MenuItem::Action {
            id: CMD_OPEN_LAYOUTS,
            label: "Keyboard Layout".to_string(),
            shortcut: "Ctrl+F12",
            checked: false,
            submenu: true,
        },
        MenuItem::Separator,
        MenuItem::Action {
            id: ID_TRAY_VIEWER,
            label: "Layout Viewer...".to_string(),
            shortcut: "",
            checked: false,
            submenu: false,
        },
        MenuItem::Action {
            id: ID_TRAY_TOOLS,
            label: "Tools & Conjuncts...".to_string(),
            shortcut: "",
            checked: false,
            submenu: false,
        },
        MenuItem::Action {
            id: ID_TRAY_SETTINGS,
            label: "Settings...".to_string(),
            shortcut: "",
            checked: false,
            submenu: false,
        },
        MenuItem::Separator,
        MenuItem::Action {
            id: ID_TRAY_EXIT,
            label: "Exit Lekhani".to_string(),
            shortcut: "",
            checked: false,
            submenu: false,
        },
    ]
}

fn build_layout_items(layouts: &[String], active_layout: &str) -> Vec<MenuItem> {
    let mut out = Vec::with_capacity(layouts.len() + 2);
    out.push(MenuItem::Action {
        id: CMD_BACK,
        label: "Back".to_string(),
        shortcut: "Esc",
        checked: false,
        submenu: false,
    });
    out.push(MenuItem::Separator);
    for (idx, name) in layouts.iter().enumerate() {
        out.push(MenuItem::Action {
            id: ID_LAYOUT_BASE + idx,
            label: name.clone(),
            shortcut: "",
            checked: lekhani_settings::layouts_match(name, active_layout),
            submenu: false,
        });
    }
    out
}

unsafe fn get_scale(hwnd: HWND) -> f32 {
    let dpi = GetDpiForWindow(hwnd);
    if dpi == 0 {
        1.0
    } else {
        (dpi as f32 / 96.0).max(1.0)
    }
}

unsafe fn apply_dwm_style(hwnd: HWND, dark: bool) -> bool {
    let mut ok = false;
    let lib = LoadLibraryA(c"dwmapi.dll".as_ptr() as *const u8);
    if lib != 0 as _ {
        if let Some(fp) = GetProcAddress(lib, c"DwmSetWindowAttribute".as_ptr() as *const u8) {
            type DwmSetAttr = unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;
            let set_attr: DwmSetAttr = std::mem::transmute(fp);
            let dark_val: u32 = u32::from(dark);
            let _ = set_attr(
                hwnd,
                20,
                &dark_val as *const _ as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let corner: u32 = 2; // DWMWCP_ROUND
            if set_attr(
                hwnd,
                33,
                &corner as *const _ as *const c_void,
                std::mem::size_of::<u32>() as u32,
            ) == 0
            {
                ok = true;
            }
            let border: u32 = if dark { 0x003D_3A3A } else { 0x00E4_E4E7 };
            let _ = set_attr(
                hwnd,
                34,
                &border as *const _ as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
        windows_sys::Win32::Foundation::FreeLibrary(lib);
    }
    ok
}

fn measure_menu(items: &[MenuItem], scale: f32) -> (i32, i32) {
    let max_chars = items
        .iter()
        .map(|it| match it {
            MenuItem::Action {
                label,
                shortcut,
                checked,
                submenu,
                ..
            } => {
                let extra = usize::from(*checked) * 3 + usize::from(*submenu) * 3;
                label.chars().count() + shortcut.chars().count() + extra
            }
            MenuItem::Separator => 0,
        })
        .max()
        .unwrap_or(18);
    let est_w = (72.0 + max_chars as f32 * 6.4).clamp(228.0, 320.0);
    let width = (est_w * scale).round() as i32;
    let pad_y = (5.0 * scale).round() as i32;
    let row_h = (30.0 * scale).round() as i32;
    let sep_h = (9.0 * scale).round() as i32;
    let mut h = pad_y * 2;
    for item in items {
        h += match item {
            MenuItem::Action { .. } => row_h,
            MenuItem::Separator => sep_h,
        };
    }
    (width, h)
}

unsafe fn position_and_show(hwnd: HWND) {
    let (w, h, ax, ay, dark) = {
        let st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        let scale = get_scale(hwnd);
        let (w, h) = measure_menu(&st.items, scale);
        (w, h, st.anchor_x, st.anchor_y, st.dark)
    };
    let pt = POINT { x: ax, y: ay };
    let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let (left, top, right, bottom) = if hmon != 0 as _ && GetMonitorInfoW(hmon, &mut mi) != 0 {
        (
            mi.rcWork.left,
            mi.rcWork.top,
            mi.rcWork.right,
            mi.rcWork.bottom,
        )
    } else {
        (0, 0, 1920, 1080)
    };
    let margin = 6;
    let mut x = ax;
    let mut y = ay - h; // Prefer opening upward from taskbar tray icon.
    if y < top + margin {
        y = ay + margin;
    }
    if x + w > right - margin {
        x = right - w - margin;
    }
    if x < left + margin {
        x = left + margin;
    }
    if y + h > bottom - margin {
        y = (bottom - h - margin).max(top + margin);
    }

    let dwm = apply_dwm_style(hwnd, dark);
    {
        let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        st.has_dwm_corners = dwm;
    }
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        w,
        h,
        SWP_SHOWWINDOW | SWP_NOACTIVATE,
    );
    SetForegroundWindow(hwnd);
    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
    SetTimer(hwnd, TIMER_FADE, 16, None);
}

unsafe fn ensure_menu_window() -> HWND {
    let existing = MENU_HWND.load(Ordering::Acquire) as HWND;
    if existing != 0 as _ {
        return existing;
    }
    let hmod = GetModuleHandleW(std::ptr::null());
    let class_name: Vec<u16> = "LekhaniTrayMenuWnd\0".encode_utf16().collect();
    if !CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(menu_wnd_proc),
            hInstance: hmod,
            hCursor: LoadCursorW(0 as _, IDC_ARROW),
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        let _ = RegisterClassW(&wc);
    }
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        class_name.as_ptr(),
        WS_POPUP,
        0,
        0,
        10,
        10,
        0 as _,
        0 as _,
        hmod,
        std::ptr::null(),
    );
    if hwnd != 0 as _ {
        MENU_HWND.store(hwnd as usize, Ordering::Release);
    }
    hwnd
}

pub unsafe fn show_tray_menu_card(
    owner: HWND,
    is_bengali: bool,
    active_layout: &str,
    layouts: &[String],
) {
    let hwnd = ensure_menu_window();
    if hwnd == 0 as _ {
        return;
    }
    if IsWindowVisible(hwnd) != 0 {
        record_hide_time();
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    if hidden_just_now() {
        return;
    }
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let dark = lekhani_settings::ConfigManager::new().config.ui.dark_mode;
    {
        let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        st.owner = owner as isize;
        st.dark = dark;
        st.is_bengali = is_bengali;
        st.active_layout = active_layout.to_string();
        st.layouts = layouts.to_vec();
        st.in_layouts = false;
        st.items = build_main_items(is_bengali);
        st.selected = None;
        st.anchor_x = pt.x;
        st.anchor_y = pt.y;
    }
    position_and_show(hwnd);
}

fn hit_test_item(items: &[MenuItem], scale: f32, y: i32) -> Option<usize> {
    let pad_y = (5.0 * scale).round() as i32;
    let row_h = (30.0 * scale).round() as i32;
    let sep_h = (9.0 * scale).round() as i32;
    let mut cur_y = pad_y;
    for (idx, item) in items.iter().enumerate() {
        let h = match item {
            MenuItem::Action { .. } => row_h,
            MenuItem::Separator => sep_h,
        };
        if y >= cur_y && y < cur_y + h {
            return matches!(item, MenuItem::Action { .. }).then_some(idx);
        }
        cur_y += h;
    }
    None
}

unsafe fn activate_item(hwnd: HWND, idx: usize) {
    let action_id = {
        let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        let Some(MenuItem::Action { id, .. }) = st.items.get(idx).cloned() else {
            return;
        };
        if id == CMD_OPEN_LAYOUTS {
            st.in_layouts = true;
            st.items = build_layout_items(&st.layouts, &st.active_layout);
            st.selected = st
                .items
                .iter()
                .position(|it| matches!(it, MenuItem::Action { checked: true, .. }));
            drop(st);
            position_and_show(hwnd);
            return;
        }
        if id == CMD_BACK {
            st.in_layouts = false;
            st.items = build_main_items(st.is_bengali);
            st.selected = None;
            drop(st);
            position_and_show(hwnd);
            return;
        }
        (st.owner as HWND, id)
    };
    ShowWindow(hwnd, SW_HIDE);
    if action_id.0 != 0 as _ {
        PostMessageW(action_id.0, WM_COMMAND, action_id.1, 0);
    }
}

fn move_selection(delta: i32) {
    let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let valid: Vec<usize> = st
        .items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| matches!(it, MenuItem::Action { .. }).then_some(i))
        .collect();
    if valid.is_empty() {
        return;
    }
    st.selected = match st
        .selected
        .and_then(|cur| valid.iter().position(|&v| v == cur))
    {
        Some(pos) => {
            let next = (pos as i32 + delta).rem_euclid(valid.len() as i32) as usize;
            Some(valid[next])
        }
        None => {
            if delta > 0 {
                Some(valid[0])
            } else {
                Some(valid[valid.len() - 1])
            }
        }
    };
}

unsafe fn paint_menu(hwnd: HWND, hdc: windows_sys::Win32::Graphics::Gdi::HDC) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 {
        return;
    }
    let scale = get_scale(hwnd);
    let (dark, has_dwm, items, selected) = {
        let st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        (st.dark, st.has_dwm_corners, st.items.clone(), st.selected)
    };

    let mem_dc = CreateCompatibleDC(hdc);
    if mem_dc == 0 as _ {
        return;
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, 0 as _, 0);
    if bmp == 0 as _ || bits.is_null() {
        if bmp != 0 as _ {
            DeleteObject(bmp as _);
        }
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, bmp as _);
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);

    // Option B Win11 monochrome palette (matches Topbar, OSD, and Candidate Strip).
    let bg: COLORREF = if dark { 0x0024_2020 } else { 0x00FD_FCFC };
    let border: COLORREF = if dark { 0x003D_3A3A } else { 0x00E4_E4E7 };
    let hover_bg: COLORREF = if dark { 0x0034_3031 } else { 0x00F0_F0F2 };
    let sep_col: COLORREF = if dark { 0x0034_3030 } else { 0x00E9_E9ED };
    let fg: COLORREF = if dark { 0x00F5_F4F4 } else { 0x001B_1818 };
    let muted: COLORREF = if dark { 0x009E_9490 } else { 0x007A_716E };

    let bg_br = CreateSolidBrush(bg);
    FillRect(mem_dc, &rc, bg_br);
    DeleteObject(bg_br as _);

    if !has_dwm {
        crate::win_gfx::draw_aa_round_rect_bgra(px, w, h, rc, 8.0 * scale, None, Some(border), 1.0);
    }

    SetBkMode(mem_dc, TRANSPARENT as i32);
    let font_name: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let main_font = CreateFontW(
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
        font_name.as_ptr(),
    );
    let hint_font = CreateFontW(
        (-11.0 * scale).round() as i32,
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
        font_name.as_ptr(),
    );
    let old_font = SelectObject(mem_dc, main_font as _);

    let pad_y = (5.0 * scale).round() as i32;
    let pad_x = (5.0 * scale).round() as i32;
    let row_h = (30.0 * scale).round() as i32;
    let sep_h = (9.0 * scale).round() as i32;
    let mut cur_y = pad_y;

    for (idx, item) in items.iter().enumerate() {
        match item {
            MenuItem::Separator => {
                let sy = cur_y + sep_h / 2;
                let pen = CreatePen(PS_SOLID, 1, sep_col);
                let old_pen = SelectObject(mem_dc, pen as _);
                MoveToEx(
                    mem_dc,
                    (12.0 * scale).round() as i32,
                    sy,
                    std::ptr::null_mut(),
                );
                LineTo(mem_dc, w - (12.0 * scale).round() as i32, sy);
                SelectObject(mem_dc, old_pen);
                DeleteObject(pen as _);
                cur_y += sep_h;
            }
            MenuItem::Action {
                id,
                label,
                shortcut,
                checked,
                submenu,
            } => {
                let row_rc = RECT {
                    left: pad_x,
                    top: cur_y,
                    right: w - pad_x,
                    bottom: cur_y + row_h,
                };
                if selected == Some(idx) {
                    crate::win_gfx::draw_aa_round_rect_bgra(
                        px,
                        w,
                        h,
                        row_rc,
                        6.0 * scale,
                        Some(hover_bg),
                        None,
                        0.0,
                    );
                }

                let text_left = row_rc.left + (10.0 * scale).round() as i32;
                let prefix = if *checked {
                    "✓  "
                } else if *id == CMD_BACK {
                    "‹  "
                } else {
                    ""
                };
                let full_label = format!("{prefix}{label}");
                let mut label_u16: Vec<u16> = full_label.encode_utf16().collect();
                SelectObject(mem_dc, main_font as _);
                SetTextColor(mem_dc, fg);
                let mut lr = RECT {
                    left: text_left,
                    top: row_rc.top,
                    right: row_rc.right - (42.0 * scale).round() as i32,
                    bottom: row_rc.bottom,
                };
                DrawTextW(
                    mem_dc,
                    label_u16.as_mut_ptr(),
                    label_u16.len() as i32,
                    &mut lr,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                let right_text = if *submenu {
                    if shortcut.is_empty() {
                        "›".to_string()
                    } else {
                        format!("{shortcut}  ›")
                    }
                } else {
                    (*shortcut).to_string()
                };
                if !right_text.is_empty() {
                    let mut sc_u16: Vec<u16> = right_text.encode_utf16().collect();
                    SelectObject(mem_dc, hint_font as _);
                    SetTextColor(mem_dc, muted);
                    let mut sr = RECT {
                        left: row_rc.left,
                        top: row_rc.top,
                        right: row_rc.right - (10.0 * scale).round() as i32,
                        bottom: row_rc.bottom,
                    };
                    DrawTextW(
                        mem_dc,
                        sc_u16.as_mut_ptr(),
                        sc_u16.len() as i32,
                        &mut sr,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
                cur_y += row_h;
            }
        }
    }

    SelectObject(mem_dc, old_font);
    DeleteObject(main_font as _);
    DeleteObject(hint_font as _);
    let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp as _);
    DeleteDC(mem_dc);
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            if wparam == TIMER_FADE {
                KillTimer(hwnd, TIMER_FADE);
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_menu(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let scale = get_scale(hwnd);
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
            let changed = {
                let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
                let hit = hit_test_item(&st.items, scale, y);
                if st.selected != hit {
                    st.selected = hit;
                    true
                } else {
                    false
                }
            };
            if changed {
                windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            let mut st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
            if st.selected.take().is_some() {
                drop(st);
                windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let scale = get_scale(hwnd);
            let hit = {
                let st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
                hit_test_item(&st.items, scale, y)
            };
            if let Some(idx) = hit {
                activate_item(hwnd, idx);
            }
            0
        }
        WM_KEYDOWN => {
            let vk = (wparam & 0xFFFF) as u16;
            match vk {
                VK_ESCAPE => {
                    let in_sub = state_mutex()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .in_layouts;
                    if in_sub {
                        activate_item(hwnd, 0);
                    } else {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
                VK_LEFT => {
                    let in_sub = state_mutex()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .in_layouts;
                    if in_sub {
                        activate_item(hwnd, 0);
                    }
                }
                VK_RIGHT => {
                    let open_sub = {
                        let st = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
                        st.selected.filter(|&i| {
                            matches!(st.items.get(i), Some(MenuItem::Action { id, .. }) if *id == CMD_OPEN_LAYOUTS)
                        })
                    };
                    if let Some(idx) = open_sub {
                        activate_item(hwnd, idx);
                    }
                }
                VK_DOWN => {
                    move_selection(1);
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                VK_UP => {
                    move_selection(-1);
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                VK_RETURN | VK_SPACE => {
                    let sel = state_mutex()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .selected;
                    if let Some(idx) = sel {
                        activate_item(hwnd, idx);
                    }
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE {
                record_hide_time();
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_KILLFOCUS => {
            record_hide_time();
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
