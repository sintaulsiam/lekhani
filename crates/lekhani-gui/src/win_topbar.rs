//! Native Windows Floating Topbar Pill (Pure Win32 + DWM, Double-Buffered)
//! Draggable, non-activating `WS_EX_NOACTIVATE` floating control bar:
//!   [ ⋮⋮ | বাংলা / EN | Active Layout ▾ | AI / Classic | ⌨ | ••• ]

#![cfg(windows)]

use lekhani_settings::{layouts_match, short_layout_label};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint,
    FillRect, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, LineTo,
    MonitorFromPoint, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    SetWindowRgn, DT_CENTER, DT_SINGLELINE, DT_VCENTER, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect,
    LoadCursorW, PostMessageW, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos,
    ShowWindow, TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, IDC_SIZEALL, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG,
    SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN,
    WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE_EVT: u32 = 0x02A3;
const WM_TOPBAR_UPDATE: u32 = WM_USER + 201;
const WM_TOPBAR_VISIBILITY: u32 = WM_USER + 202;
const WM_TOPBAR_CLOSE: u32 = WM_USER + 203;

const ID_TOPBAR_TOGGLE_MODE: usize = 2001;
const ID_TOPBAR_CYCLE_LAYOUT: usize = 2002;
const ID_TOPBAR_TOGGLE_CLASSIC: usize = 2003;
const ID_TOPBAR_TOGGLE_HORIZONTAL: usize = 2004;
const ID_TOPBAR_TOGGLE_OSD: usize = 2005;
const ID_TOPBAR_TOGGLE_DARK: usize = 2006;
const ID_TOPBAR_VIEWER: usize = 2007;
const ID_TOPBAR_TOOLS: usize = 2008;
const ID_TOPBAR_DICTIONARY: usize = 2009;
const ID_TOPBAR_SETTINGS: usize = 2010;
const ID_TOPBAR_RESET_POS: usize = 2011;
const ID_TOPBAR_SWITCH_TRAY: usize = 2012;
const ID_TOPBAR_HIDE: usize = 2013;
const ID_TOPBAR_EXIT: usize = 2014;

const ID_TOPBAR_LAYOUT_BASE: usize = 2100;
const ID_TOPBAR_LAYOUT_MAX: usize = 2199;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum TopbarZone {
    #[default]
    None,
    Grip,
    Mode,
    Layout,
    Engine,
    Viewer,
    Menu,
}

#[derive(Clone, Copy)]
struct ZoneRects {
    width: i32,
    height: i32,
    grip: RECT,
    mode: RECT,
    layout: RECT,
    engine: RECT,
    viewer: RECT,
    menu: RECT,
}

#[derive(Clone)]
struct TopbarState {
    is_bengali: bool,
    layout_name: String,
    classic_mode: bool,
    dark_mode: bool,
    horizontal_candidates: bool,
    show_osd: bool,
    hover: TopbarZone,
    tracking_mouse: bool,
    dragging: bool,
    drag_start_cursor: (i32, i32),
    drag_start_win: (i32, i32),
    drag_moved: bool,
}

impl Default for TopbarState {
    fn default() -> Self {
        Self {
            is_bengali: false,
            layout_name: "Avro Phonetic".to_string(),
            classic_mode: false,
            dark_mode: true,
            horizontal_candidates: true,
            show_osd: true,
            hover: TopbarZone::None,
            tracking_mouse: false,
            dragging: false,
            drag_start_cursor: (0, 0),
            drag_start_win: (0, 0),
            drag_moved: false,
        }
    }
}

static TOPBAR_STATE: Mutex<TopbarState> = Mutex::new(TopbarState {
    is_bengali: false,
    layout_name: String::new(),
    classic_mode: false,
    dark_mode: true,
    horizontal_candidates: true,
    show_osd: true,
    hover: TopbarZone::None,
    tracking_mouse: false,
    dragging: false,
    drag_start_cursor: (0, 0),
    drag_start_win: (0, 0),
    drag_moved: false,
});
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

unsafe fn apply_dwm_pill_style(hwnd: HWND, dark: bool) {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    let lib = LoadLibraryA(c"dwmapi.dll".as_ptr() as *const u8);
    if lib != 0 as _ {
        if let Some(dwm_set_attr) =
            GetProcAddress(lib, c"DwmSetWindowAttribute".as_ptr() as *const u8)
        {
            type DwmSetAttrFn =
                unsafe extern "system" fn(HWND, u32, *const std::ffi::c_void, u32) -> i32;
            let set_attr: DwmSetAttrFn = std::mem::transmute(dwm_set_attr);
            let dark_val: u32 = if dark { 1 } else { 0 };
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
        FreeLibrary(lib);
    }
}

unsafe fn compute_zone_rects(state: &TopbarState, scale: f32) -> ZoneRects {
    let s = |v: f32| (v * scale).round() as i32;
    let height = s(38.0);
    let pad_x = s(6.0);
    let pad_y = s(5.0);
    let gap = s(4.0);

    let grip_w = s(18.0);
    let mode_w = s(64.0);
    let engine_w = if state.classic_mode { s(54.0) } else { s(34.0) };
    let viewer_w = s(30.0);
    let menu_w = s(30.0);

    // Dynamically measure active layout label width so it never clips
    let label = format!("{} ▾", short_layout_label(&state.layout_name));
    let label_w16: Vec<u16> = label.encode_utf16().collect();
    let hdc_screen = GetDC(0 as _);
    let mut text_w = s(64.0);
    if hdc_screen != 0 as _ {
        let font_face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -s(12.5),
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
            font_face.as_ptr(),
        );
        let old_f = SelectObject(hdc_screen, font as _);
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(
            hdc_screen,
            label_w16.as_ptr(),
            label_w16.len() as i32,
            &mut sz,
        );
        text_w = sz.cx;
        SelectObject(hdc_screen, old_f);
        DeleteObject(font as _);
        ReleaseDC(0 as _, hdc_screen);
    }
    let layout_w = (text_w + s(18.0)).clamp(s(66.0), s(150.0));

    let mut cur_x = pad_x;
    let grip = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + grip_w,
        bottom: height - pad_y,
    };
    cur_x += grip_w + s(2.0);

    let mode = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + mode_w,
        bottom: height - pad_y,
    };
    cur_x += mode_w + gap;

    let layout = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + layout_w,
        bottom: height - pad_y,
    };
    cur_x += layout_w + gap;

    let engine = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + engine_w,
        bottom: height - pad_y,
    };
    cur_x += engine_w + gap;

    let viewer = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + viewer_w,
        bottom: height - pad_y,
    };
    cur_x += viewer_w + gap;

    let menu = RECT {
        left: cur_x,
        top: pad_y,
        right: cur_x + menu_w,
        bottom: height - pad_y,
    };
    cur_x += menu_w + pad_x;

    ZoneRects {
        width: cur_x,
        height,
        grip,
        mode,
        layout,
        engine,
        viewer,
        menu,
    }
}

fn rect_contains(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn hit_test_zone(rects: &ZoneRects, x: i32, y: i32) -> TopbarZone {
    if rect_contains(rects.mode, x, y) {
        TopbarZone::Mode
    } else if rect_contains(rects.layout, x, y) {
        TopbarZone::Layout
    } else if rect_contains(rects.engine, x, y) {
        TopbarZone::Engine
    } else if rect_contains(rects.viewer, x, y) {
        TopbarZone::Viewer
    } else if rect_contains(rects.menu, x, y) {
        TopbarZone::Menu
    } else {
        TopbarZone::Grip
    }
}

unsafe fn update_window_size_and_region(hwnd: HWND, rects: &ZoneRects, scale: f32) {
    let mut cur_rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(hwnd, &mut cur_rc);
    let cur_w = cur_rc.right - cur_rc.left;
    let cur_h = cur_rc.bottom - cur_rc.top;

    if cur_w != rects.width || cur_h != rects.height {
        SetWindowPos(
            hwnd,
            0 as _,
            0,
            0,
            rects.width,
            rects.height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }

    let r = (18.0 * scale).round() as i32;
    let rgn = CreateRoundRectRgn(0, 0, rects.width + 1, rects.height + 1, r, r);
    if rgn != 0 as _ {
        SetWindowRgn(hwnd, rgn, 1);
    }
}

fn load_topbar_state_from_config(state: &mut TopbarState) {
    let cfg_mgr = lekhani_settings::ConfigManager::new();
    let active = cfg_mgr.config.general.active_layout.clone();
    state.layout_name = if active.is_empty() {
        "Avro Phonetic".to_string()
    } else {
        active.clone()
    };
    state.classic_mode = cfg_mgr.config.effective_classic_mode(&state.layout_name);
    state.dark_mode = cfg_mgr.config.ui.dark_mode;
    state.horizontal_candidates = cfg_mgr.config.ui.horizontal_candidates;
    state.show_osd = cfg_mgr.config.general.show_osd;
}

unsafe fn get_default_top_center_pos(pill_w: i32) -> (i32, i32) {
    let pt = POINT { x: 0, y: 0 };
    let h_mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if h_mon != 0 as _ && GetMonitorInfoW(h_mon, &mut mi) != 0 {
        let work_w = mi.rcWork.right - mi.rcWork.left;
        let x = mi.rcWork.left + (work_w - pill_w) / 2;
        let y = mi.rcWork.top + 10;
        (x, y)
    } else {
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        ((screen_w - pill_w) / 2, 10)
    }
}

unsafe fn clamp_to_virtual_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(GetSystemMetrics(SM_CXSCREEN));
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(GetSystemMetrics(SM_CYSCREEN));
    let max_x = (vx + vw - w).max(vx);
    let max_y = (vy + vh - h).max(vy);
    (x.clamp(vx, max_x), y.clamp(vy, max_y))
}

unsafe fn resolve_initial_position(pill_w: i32, pill_h: i32) -> (i32, i32) {
    let cfg_mgr = lekhani_settings::ConfigManager::new();
    let cfg_x = cfg_mgr.config.ui.topbar_x;
    let cfg_y = cfg_mgr.config.ui.topbar_y;

    // Default placeholder (200, 50) from AppConfig::default() -> center nicely at top
    if cfg_x == 200 && cfg_y == 50 {
        return get_default_top_center_pos(pill_w);
    }

    let pt = POINT {
        x: cfg_x + pill_w / 2,
        y: cfg_y + pill_h / 2,
    };
    let h_mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if h_mon != 0 as _ && GetMonitorInfoW(h_mon, &mut mi) != 0 {
        let x = cfg_x.clamp(
            mi.rcWork.left,
            (mi.rcWork.right - pill_w).max(mi.rcWork.left),
        );
        let y = cfg_y.clamp(
            mi.rcWork.top,
            (mi.rcWork.bottom - pill_h).max(mi.rcWork.top),
        );
        (x, y)
    } else {
        get_default_top_center_pos(pill_w)
    }
}

fn save_topbar_position(x: i32, y: i32) {
    let mut cfg_mgr = lekhani_settings::ConfigManager::new();
    cfg_mgr.config.ui.topbar_x = x;
    cfg_mgr.config.ui.topbar_y = y;
    cfg_mgr.save();
}

fn switch_layout_from_topbar(new_layout: &str) {
    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        st.layout_name = new_layout.to_string();
    }

    let mut cfg_mgr = lekhani_settings::ConfigManager::new();
    cfg_mgr.config.general.active_layout = new_layout.to_string();
    let classic = cfg_mgr.config.effective_classic_mode(new_layout);
    cfg_mgr.save();

    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        st.classic_mode = classic;
    }

    crate::win_hook::update_active_layout(new_layout);
    crate::win_hook::set_bengali_mode(true);
}

fn toggle_classic_mode_from_topbar() {
    let mut cfg_mgr = lekhani_settings::ConfigManager::new();
    let active = cfg_mgr.config.general.active_layout.clone();
    let current = cfg_mgr.config.effective_classic_mode(&active);
    let next = !current;
    let global = cfg_mgr.config.global_classic_mode();
    cfg_mgr.config.set_layout_override(&active, |o| {
        o.classic_mode = if next == global { None } else { Some(next) };
    });
    cfg_mgr.save();

    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        st.classic_mode = next;
    }

    crate::win_hook::reload_config();
    if let Ok(guard) = TOPBAR_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_TOPBAR_UPDATE, 0, 0);
            }
        }
    }
}

unsafe fn show_layout_picker_menu(hwnd: HWND, anchor_rect: RECT) {
    let cur_layout = {
        TOPBAR_STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .layout_name
            .clone()
    };
    let layouts = crate::win_tray::discover_available_layouts();

    let hmenu = CreatePopupMenu();
    for (idx, name) in layouts.iter().enumerate() {
        if ID_TOPBAR_LAYOUT_BASE + idx > ID_TOPBAR_LAYOUT_MAX {
            break;
        }
        let is_active = layouts_match(name, &cur_layout);
        let label: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        AppendMenuW(
            hmenu,
            MF_STRING | if is_active { MF_CHECKED } else { MF_UNCHECKED },
            ID_TOPBAR_LAYOUT_BASE + idx,
            label.as_ptr(),
        );
    }

    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
    let cycle_label: Vec<u16> = "Cycle Next Layout (Ctrl+F12)\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TOPBAR_CYCLE_LAYOUT,
        cycle_label.as_ptr(),
    );

    let mut win_rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(hwnd, &mut win_rc);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let open_above = win_rc.bottom + 200 > screen_h;

    let menu_x = win_rc.left + anchor_rect.left;
    let menu_y = if open_above {
        win_rc.top - 4
    } else {
        win_rc.bottom + 4
    };
    let flags = TPM_LEFTALIGN
        | TPM_RETURNCMD
        | if open_above {
            TPM_BOTTOMALIGN
        } else {
            TPM_TOPALIGN
        };

    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(hmenu, flags, menu_x, menu_y, 0, hwnd, std::ptr::null()) as usize;
    PostMessageW(hwnd, 0, 0, 0);
    DestroyMenu(hmenu);

    if (ID_TOPBAR_LAYOUT_BASE..=ID_TOPBAR_LAYOUT_MAX).contains(&cmd) {
        let idx = cmd - ID_TOPBAR_LAYOUT_BASE;
        if let Some(name) = layouts.get(idx) {
            switch_layout_from_topbar(name);
        }
    } else if cmd == ID_TOPBAR_CYCLE_LAYOUT {
        crate::win_hook::cycle_layout();
    }
}

unsafe fn show_topbar_context_menu(hwnd: HWND, screen_pt: POINT, open_above: bool) {
    let (is_bn, cur_layout, classic_mode, horiz, show_osd, dark_mode) = {
        let st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        (
            st.is_bengali,
            st.layout_name.clone(),
            st.classic_mode,
            st.horizontal_candidates,
            st.show_osd,
            st.dark_mode,
        )
    };

    let hmenu = CreatePopupMenu();
    let toggle_label: Vec<u16> = if is_bn {
        "Switch to English (F12)\0".encode_utf16().collect()
    } else {
        "Switch to Bengali (F12)\0".encode_utf16().collect()
    };
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TOPBAR_TOGGLE_MODE,
        toggle_label.as_ptr(),
    );

    // Layout submenu
    let hsub_layout = CreatePopupMenu();
    let layouts = crate::win_tray::discover_available_layouts();
    for (idx, name) in layouts.iter().enumerate() {
        if ID_TOPBAR_LAYOUT_BASE + idx > ID_TOPBAR_LAYOUT_MAX {
            break;
        }
        let is_active = layouts_match(name, &cur_layout);
        let label: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        AppendMenuW(
            hsub_layout,
            MF_STRING | if is_active { MF_CHECKED } else { MF_UNCHECKED },
            ID_TOPBAR_LAYOUT_BASE + idx,
            label.as_ptr(),
        );
    }
    AppendMenuW(hsub_layout, MF_SEPARATOR, 0, std::ptr::null());
    let cycle_label: Vec<u16> = "Cycle Next (Ctrl+F12)\0".encode_utf16().collect();
    AppendMenuW(
        hsub_layout,
        MF_STRING,
        ID_TOPBAR_CYCLE_LAYOUT,
        cycle_label.as_ptr(),
    );
    let layout_sub_label: Vec<u16> = "Keyboard Layout\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_POPUP,
        hsub_layout as usize,
        layout_sub_label.as_ptr(),
    );

    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());

    let smart_label: Vec<u16> = "Smart AI Suggestions\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING
            | if !classic_mode {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            },
        ID_TOPBAR_TOGGLE_CLASSIC,
        smart_label.as_ptr(),
    );
    let horiz_label: Vec<u16> = "Horizontal Candidate Strip\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING | if horiz { MF_CHECKED } else { MF_UNCHECKED },
        ID_TOPBAR_TOGGLE_HORIZONTAL,
        horiz_label.as_ptr(),
    );
    let osd_label: Vec<u16> = "Show Mode Toast (OSD)\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING | if show_osd { MF_CHECKED } else { MF_UNCHECKED },
        ID_TOPBAR_TOGGLE_OSD,
        osd_label.as_ptr(),
    );
    let dark_label: Vec<u16> = "Dark Topbar Theme\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING | if dark_mode { MF_CHECKED } else { MF_UNCHECKED },
        ID_TOPBAR_TOGGLE_DARK,
        dark_label.as_ptr(),
    );

    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());

    let viewer_label: Vec<u16> = "Layout Viewer...\0".encode_utf16().collect();
    let tools_label: Vec<u16> = "Tools & Conjuncts...\0".encode_utf16().collect();
    let dict_label: Vec<u16> = "Personal Dictionary...\0".encode_utf16().collect();
    let settings_label: Vec<u16> = "Settings...\0".encode_utf16().collect();
    AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_VIEWER, viewer_label.as_ptr());
    AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_TOOLS, tools_label.as_ptr());
    AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_DICTIONARY, dict_label.as_ptr());
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TOPBAR_SETTINGS,
        settings_label.as_ptr(),
    );

    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());

    let reset_pos_label: Vec<u16> = "Reset Position (Top Center)\0".encode_utf16().collect();
    let switch_tray_label: Vec<u16> = "Switch to System Tray\0".encode_utf16().collect();
    let hide_label: Vec<u16> = "Hide Indicator\0".encode_utf16().collect();
    let exit_label: Vec<u16> = "Exit Lekhani\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TOPBAR_RESET_POS,
        reset_pos_label.as_ptr(),
    );
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TOPBAR_SWITCH_TRAY,
        switch_tray_label.as_ptr(),
    );
    AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_HIDE, hide_label.as_ptr());
    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hmenu, MF_STRING, ID_TOPBAR_EXIT, exit_label.as_ptr());

    let flags = TPM_LEFTALIGN
        | TPM_RETURNCMD
        | if open_above {
            TPM_BOTTOMALIGN
        } else {
            TPM_TOPALIGN
        };
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        hmenu,
        flags,
        screen_pt.x,
        screen_pt.y,
        0,
        hwnd,
        std::ptr::null(),
    ) as usize;
    PostMessageW(hwnd, 0, 0, 0);
    DestroyMenu(hmenu);

    match cmd {
        ID_TOPBAR_TOGGLE_MODE => crate::win_hook::toggle_bengali_mode(),
        ID_TOPBAR_CYCLE_LAYOUT => {
            crate::win_hook::cycle_layout();
        }
        id if (ID_TOPBAR_LAYOUT_BASE..=ID_TOPBAR_LAYOUT_MAX).contains(&id) => {
            let idx = id - ID_TOPBAR_LAYOUT_BASE;
            if let Some(name) = layouts.get(idx) {
                switch_layout_from_topbar(name);
            }
        }
        ID_TOPBAR_TOGGLE_CLASSIC => toggle_classic_mode_from_topbar(),
        ID_TOPBAR_TOGGLE_HORIZONTAL => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.ui.horizontal_candidates;
            cfg_mgr.config.ui.horizontal_candidates = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .horizontal_candidates = next;
            crate::win_hook::reload_config();
        }
        ID_TOPBAR_TOGGLE_OSD => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.general.show_osd;
            cfg_mgr.config.general.show_osd = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .show_osd = next;
            crate::win_hook::reload_config();
        }
        ID_TOPBAR_TOGGLE_DARK => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.ui.dark_mode;
            cfg_mgr.config.ui.dark_mode = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .dark_mode = next;
            apply_dwm_pill_style(hwnd, next);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        ID_TOPBAR_VIEWER => crate::win_tray::open_settings_tab(Some("viewer")),
        ID_TOPBAR_TOOLS => crate::win_tray::open_settings_tab(Some("tools")),
        ID_TOPBAR_DICTIONARY => crate::win_tray::open_settings_tab(Some("dictionary")),
        ID_TOPBAR_SETTINGS => crate::win_tray::open_settings(),
        ID_TOPBAR_RESET_POS => {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let (nx, ny) = get_default_top_center_pos(w);
            SetWindowPos(
                hwnd,
                0 as _,
                nx,
                ny,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            save_topbar_position(200, 50);
        }
        ID_TOPBAR_SWITCH_TRAY => {
            crate::switch_windows_indicator_mode(lekhani_settings::WindowsIndicatorMode::Tray)
        }
        ID_TOPBAR_HIDE => {
            crate::switch_windows_indicator_mode(lekhani_settings::WindowsIndicatorMode::Hidden)
        }
        ID_TOPBAR_EXIT => crate::request_windows_exit(),
        _ => {}
    }
}

unsafe fn paint_topbar(hwnd: HWND, hdc: HDC) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let win_w = rc.right - rc.left;
    let win_h = rc.bottom - rc.top;
    if win_w <= 0 || win_h <= 0 {
        return;
    }

    let state = TOPBAR_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let dpi = get_dpi(hwnd);
    let scale = (dpi as f32 / 96.0).max(1.0);
    let rects = compute_zone_rects(&state, scale);

    // Double-buffered memory DC for zero flicker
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

    let dark = state.dark_mode;
    // Colors in Win32 0x00BBGGRR
    let bg_color = if dark { 0x001B_1410 } else { 0x00FB_F9F8 };
    let border_color = if dark { 0x003D_322A } else { 0x00D8_CEC6 };
    let hover_bg = if dark { 0x002E_241E } else { 0x00EE_E9E4 };
    let text_primary = if dark { 0x00F8_F5F2 } else { 0x0027_1811 };
    let text_muted = if dark { 0x00A8_9B92 } else { 0x0073_645A };
    let dot_color = if dark { 0x006A_5B52 } else { 0x00B2_A49A };

    let outer_r = (18.0 * scale).round() as i32;
    let pill_r = (12.0 * scale).round() as i32;

    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &rc, bg_brush);

    let border_pen = CreatePen(PS_SOLID, 1, border_color);
    let old_brush = SelectObject(mem_dc, bg_brush as _);
    let old_pen = SelectObject(mem_dc, border_pen as _);
    RoundRect(mem_dc, 0, 0, win_w, win_h, outer_r, outer_r);
    SelectObject(mem_dc, old_brush);
    SelectObject(mem_dc, old_pen);
    DeleteObject(border_pen as _);
    DeleteObject(bg_brush as _);

    SetBkMode(mem_dc, TRANSPARENT as i32);

    let s = |v: f32| (v * scale).round() as i32;

    // 1. Drag Grip (6 subtle dots in 2x3 matrix)
    let grip_col = if state.hover == TopbarZone::Grip || state.dragging {
        text_primary
    } else {
        dot_color
    };
    let dot_brush = CreateSolidBrush(grip_col);
    let dot_pen = CreatePen(PS_SOLID, 1, grip_col);
    let ob = SelectObject(mem_dc, dot_brush as _);
    let op = SelectObject(mem_dc, dot_pen as _);
    let dot_r = s(1.2).max(1);
    let gx_center = (rects.grip.left + rects.grip.right) / 2;
    let gy_center = (rects.grip.top + rects.grip.bottom) / 2;
    for dx in [-s(3.0), s(3.0)] {
        for dy in [-s(5.0), 0, s(5.0)] {
            let cx = gx_center + dx;
            let cy = gy_center + dy;
            Ellipse(
                mem_dc,
                cx - dot_r,
                cy - dot_r,
                cx + dot_r + 1,
                cy + dot_r + 1,
            );
        }
    }
    SelectObject(mem_dc, ob);
    SelectObject(mem_dc, op);
    DeleteObject(dot_brush as _);
    DeleteObject(dot_pen as _);

    // Helper to draw a rounded pill background
    let draw_pill = |hdc_target: HDC, r_box: RECT, fill: u32, stroke: u32| {
        let br = CreateSolidBrush(fill);
        let pn = CreatePen(PS_SOLID, 1, stroke);
        let prev_b = SelectObject(hdc_target, br as _);
        let prev_p = SelectObject(hdc_target, pn as _);
        RoundRect(
            hdc_target,
            r_box.left,
            r_box.top,
            r_box.right,
            r_box.bottom,
            pill_r,
            pill_r,
        );
        SelectObject(hdc_target, prev_b);
        SelectObject(hdc_target, prev_p);
        DeleteObject(br as _);
        DeleteObject(pn as _);
    };

    // 2. Language Mode Pill (বাংলা / EN)
    let mode_fill = if state.is_bengali {
        if state.hover == TopbarZone::Mode {
            0x0092_C720
        } else {
            0x0081_B910 // #10B981 Emerald
        }
    } else if state.hover == TopbarZone::Mode {
        if dark {
            0x003D_2F26
        } else {
            0x00E2_DCE0
        }
    } else if dark {
        0x002E_241E
    } else {
        0x00EC_E8E4
    };
    let mode_stroke = if state.is_bengali {
        0x0081_B910
    } else {
        border_color
    };
    draw_pill(mem_dc, rects.mode, mode_fill, mode_stroke);

    let bn_face: Vec<u16> = "Nirmala UI\0".encode_utf16().collect();
    let en_face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let bn_font = CreateFontW(
        -s(13.0),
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
        bn_face.as_ptr(),
    );
    let en_bold_font = CreateFontW(
        -s(12.0),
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
        4, // ANTIALIASED_QUALITY (zero ClearType RGB fringing on dark/colored pills)
        0,
        en_face.as_ptr(),
    );
    let en_semi_font = CreateFontW(
        -s(12.0),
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
        en_face.as_ptr(),
    );
    let small_font = CreateFontW(
        -s(12.0),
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
        en_face.as_ptr(),
    );

    let old_font = SelectObject(
        mem_dc,
        if state.is_bengali {
            bn_font as _
        } else {
            en_bold_font as _
        },
    );
    SetTextColor(
        mem_dc,
        if state.is_bengali {
            0x00FF_FFFF
        } else {
            text_primary
        },
    );
    let mut mode_rc = rects.mode;
    let mut mode_wstr: Vec<u16> = if state.is_bengali {
        "বাংলা\0"
    } else {
        "EN\0"
    }
    .encode_utf16()
    .collect();
    DrawTextW(
        mem_dc,
        mode_wstr.as_mut_ptr(),
        -1,
        &mut mode_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 3. Layout Selector Pill
    if state.hover == TopbarZone::Layout {
        draw_pill(mem_dc, rects.layout, hover_bg, border_color);
    }
    SelectObject(mem_dc, en_semi_font as _);
    SetTextColor(mem_dc, text_primary);
    let mut layout_rc = rects.layout;
    let layout_text = format!("{} ▾\0", short_layout_label(&state.layout_name));
    let mut layout_wstr: Vec<u16> = layout_text.encode_utf16().collect();
    DrawTextW(
        mem_dc,
        layout_wstr.as_mut_ptr(),
        -1,
        &mut layout_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 4. Smart AI / Classic Mode Pill
    let (eng_fill, eng_stroke, eng_fg, eng_label) = if state.classic_mode {
        (
            if state.hover == TopbarZone::Engine {
                hover_bg
            } else if dark {
                0x0026_1F1A
            } else {
                0x00EF_ECEA
            },
            border_color,
            text_muted,
            "Classic\0",
        )
    } else {
        (
            if state.hover == TopbarZone::Engine {
                if dark {
                    0x0045_3018
                } else {
                    0x00DE_ECFE
                }
            } else if dark {
                0x0033_2414
            } else {
                0x00E8_F1FD
            },
            if dark { 0x0075_4E22 } else { 0x00B8_D4F6 },
            if dark { 0x00FF_DDA8 } else { 0x008A_460C },
            "AI\0",
        )
    };
    draw_pill(mem_dc, rects.engine, eng_fill, eng_stroke);
    SelectObject(mem_dc, small_font as _);
    SetTextColor(mem_dc, eng_fg);
    let mut eng_rc = rects.engine;
    let mut eng_wstr: Vec<u16> = eng_label.encode_utf16().collect();
    DrawTextW(
        mem_dc,
        eng_wstr.as_mut_ptr(),
        -1,
        &mut eng_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 5. Layout Viewer Icon Button (crisp geometric keyboard glyph)
    if state.hover == TopbarZone::Viewer {
        draw_pill(mem_dc, rects.viewer, hover_bg, border_color);
    }
    let icon_fg = if state.hover == TopbarZone::Viewer {
        text_primary
    } else {
        text_muted
    };
    let vx_c = (rects.viewer.left + rects.viewer.right) / 2;
    let vy_c = (rects.viewer.top + rects.viewer.bottom) / 2;
    let kb_w = s(15.0);
    let kb_h = s(10.0);
    let kb_pen = CreatePen(PS_SOLID, 1, icon_fg);
    let kb_br = CreateSolidBrush(if state.hover == TopbarZone::Viewer {
        hover_bg
    } else {
        bg_color
    });
    let ob_k = SelectObject(mem_dc, kb_br as _);
    let op_k = SelectObject(mem_dc, kb_pen as _);
    RoundRect(
        mem_dc,
        vx_c - kb_w / 2,
        vy_c - kb_h / 2,
        vx_c + kb_w / 2,
        vy_c + kb_h / 2,
        s(3.0),
        s(3.0),
    );
    // Tiny key rows inside keyboard outline
    MoveToEx(mem_dc, vx_c - s(4.0), vy_c - s(1.5), std::ptr::null_mut());
    LineTo(mem_dc, vx_c + s(4.0) + 1, vy_c - s(1.5));
    MoveToEx(mem_dc, vx_c - s(3.0), vy_c + s(1.5), std::ptr::null_mut());
    LineTo(mem_dc, vx_c + s(3.0) + 1, vy_c + s(1.5));
    SelectObject(mem_dc, ob_k);
    SelectObject(mem_dc, op_k);
    DeleteObject(kb_br as _);
    DeleteObject(kb_pen as _);

    // 6. Menu / Settings Button (crisp 3-dot pill)
    if state.hover == TopbarZone::Menu {
        draw_pill(mem_dc, rects.menu, hover_bg, border_color);
    }
    let menu_fg = if state.hover == TopbarZone::Menu {
        text_primary
    } else {
        text_muted
    };
    let m_br = CreateSolidBrush(menu_fg);
    let m_pn = CreatePen(PS_SOLID, 1, menu_fg);
    let ob_m = SelectObject(mem_dc, m_br as _);
    let op_m = SelectObject(mem_dc, m_pn as _);
    let mx_c = (rects.menu.left + rects.menu.right) / 2;
    let my_c = (rects.menu.top + rects.menu.bottom) / 2;
    let mdot_r = s(1.2).max(1);
    for dx in [-s(5.0), 0, s(5.0)] {
        Ellipse(
            mem_dc,
            mx_c + dx - mdot_r,
            my_c - mdot_r,
            mx_c + dx + mdot_r + 1,
            my_c + mdot_r + 1,
        );
    }
    SelectObject(mem_dc, ob_m);
    SelectObject(mem_dc, op_m);
    DeleteObject(m_br as _);
    DeleteObject(m_pn as _);

    SelectObject(mem_dc, old_font);
    DeleteObject(bn_font as _);
    DeleteObject(en_bold_font as _);
    DeleteObject(en_semi_font as _);
    DeleteObject(small_font as _);

    BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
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
            let state = TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
            let rects = compute_zone_rects(&state, scale);
            apply_dwm_pill_style(hwnd, state.dark_mode);
            update_window_size_and_region(hwnd, &rects, scale);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_TOPBAR_VISIBILITY => {
            let show = wparam != 0;
            if show {
                let state = TOPBAR_STATE
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
                let rects = compute_zone_rects(&state, scale);
                apply_dwm_pill_style(hwnd, state.dark_mode);
                update_window_size_and_region(hwnd, &rects, scale);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(hwnd, std::ptr::null(), 0);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_TOPBAR_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DPICHANGED => {
            let state = TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let new_dpi = (wparam & 0xFFFF) as u32;
            let scale = (new_dpi as f32 / 96.0).max(1.0);
            let rects = compute_zone_rects(&state, scale);
            update_window_size_and_region(hwnd, &rects, scale);
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_SETCURSOR => {
            let hit = (lparam & 0xFFFF) as u16;
            if hit == 1 {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                let mut win_rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut win_rc);
                let rel_x = pt.x - win_rc.left;
                let rel_y = pt.y - win_rc.top;
                let state = TOPBAR_STATE
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
                let rects = compute_zone_rects(&state, scale);
                let zone = hit_test_zone(&rects, rel_x, rel_y);
                let cursor_id = match zone {
                    TopbarZone::Grip => IDC_SIZEALL,
                    TopbarZone::None => IDC_ARROW,
                    _ => IDC_HAND,
                };
                SetCursor(LoadCursorW(0 as _, cursor_id));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            let drag_info = {
                let st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                if st.dragging {
                    Some((st.drag_start_cursor, st.drag_start_win))
                } else {
                    None
                }
            };

            if let Some(((sx, sy), (wx, wy))) = drag_info {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                let dx = pt.x - sx;
                let dy = pt.y - sy;
                if dx.abs() > 2 || dy.abs() > 2 {
                    TOPBAR_STATE
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .drag_moved = true;
                }
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut rc);
                let (nx, ny) = clamp_to_virtual_screen(
                    wx + dx,
                    wy + dy,
                    rc.right - rc.left,
                    rc.bottom - rc.top,
                );
                SetWindowPos(
                    hwnd,
                    0 as _,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return 0;
            }

            let state_snap = TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
            let rects = compute_zone_rects(&state_snap, scale);
            let zone = hit_test_zone(&rects, x, y);

            let mut need_track = false;
            let mut need_paint = false;
            {
                let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                if !st.tracking_mouse {
                    st.tracking_mouse = true;
                    need_track = true;
                }
                if st.hover != zone {
                    st.hover = zone;
                    need_paint = true;
                }
            }
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            if need_paint {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE_EVT => {
            let mut need_paint = false;
            {
                let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                st.tracking_mouse = false;
                if st.hover != TopbarZone::None {
                    st.hover = TopbarZone::None;
                    need_paint = true;
                }
            }
            if need_paint {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let state_snap = TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
            let rects = compute_zone_rects(&state_snap, scale);
            let zone = hit_test_zone(&rects, x, y);

            match zone {
                TopbarZone::Mode => {
                    crate::win_hook::toggle_bengali_mode();
                }
                TopbarZone::Layout => {
                    show_layout_picker_menu(hwnd, rects.layout);
                }
                TopbarZone::Engine => {
                    toggle_classic_mode_from_topbar();
                }
                TopbarZone::Viewer => {
                    crate::win_tray::open_settings_tab(Some("viewer"));
                }
                TopbarZone::Menu => {
                    let mut win_rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    GetWindowRect(hwnd, &mut win_rc);
                    let screen_h = GetSystemMetrics(SM_CYSCREEN);
                    let open_above = win_rc.bottom + 260 > screen_h;
                    let anchor = POINT {
                        x: win_rc.left + rects.menu.left,
                        y: if open_above {
                            win_rc.top - 4
                        } else {
                            win_rc.bottom + 4
                        },
                    };
                    show_topbar_context_menu(hwnd, anchor, open_above);
                }
                TopbarZone::Grip | TopbarZone::None => {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    GetWindowRect(hwnd, &mut rc);
                    {
                        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                        st.dragging = true;
                        st.drag_moved = false;
                        st.drag_start_cursor = (pt.x, pt.y);
                        st.drag_start_win = (rc.left, rc.top);
                    }
                    SetCapture(hwnd);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let was_dragging = {
                let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                let d = st.dragging;
                let moved = st.drag_moved;
                st.dragging = false;
                st.drag_moved = false;
                (d, moved)
            };
            if was_dragging.0 {
                ReleaseCapture();
                if was_dragging.1 {
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    GetWindowRect(hwnd, &mut rc);
                    save_topbar_position(rc.left, rc.top);
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_RBUTTONUP => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let open_above = pt.y + 260 > screen_h;
            show_topbar_context_menu(hwnd, pt, open_above);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_topbar(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn spawn_windows_topbar(initial_layout: String, initial_visible: bool) {
    TOPBAR_VISIBLE.store(initial_visible, Ordering::SeqCst);
    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        load_topbar_state_from_config(&mut st);
        if !initial_layout.is_empty() {
            st.layout_name = initial_layout;
        }
    }

    std::thread::spawn(move || unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        let hmod = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "LekhaniTopbarPill\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(topbar_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hmod,
            hIcon: 0 as _,
            hCursor: LoadCursorW(0 as _, IDC_ARROW),
            hbrBackground: 0 as _,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let initial_state = TOPBAR_STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let rects = compute_zone_rects(&initial_state, 1.0);
        let (x, y) = resolve_initial_position(rects.width, rects.height);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            x,
            y,
            rects.width,
            rects.height,
            0 as _,
            0 as _,
            hmod,
            std::ptr::null(),
        );
        if hwnd == 0 as _ {
            return;
        }

        let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
        let scaled_rects = compute_zone_rects(&initial_state, scale);
        let (sx, sy) = resolve_initial_position(scaled_rects.width, scaled_rects.height);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            sx,
            sy,
            scaled_rects.width,
            scaled_rects.height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        apply_dwm_pill_style(hwnd, initial_state.dark_mode);
        let r = (18.0 * scale).round() as i32;
        let rgn = CreateRoundRectRgn(0, 0, scaled_rects.width + 1, scaled_rects.height + 1, r, r);
        if rgn != 0 as _ {
            SetWindowRgn(hwnd, rgn, 1);
        }

        *TOPBAR_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);

        if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn update_topbar_status(is_bengali: bool, layout_name: &str) {
    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        st.is_bengali = is_bengali;
        if !layout_name.is_empty() {
            st.layout_name = layout_name.to_string();
        }
        let cfg_mgr = lekhani_settings::ConfigManager::new();
        st.classic_mode = cfg_mgr.config.effective_classic_mode(&st.layout_name);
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
    {
        let mut st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
        load_topbar_state_from_config(&mut st);
        if !layout_name.is_empty() {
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

pub fn close_topbar() {
    if let Ok(guard) = TOPBAR_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_TOPBAR_CLOSE, 0, 0);
            }
        }
    }
}
