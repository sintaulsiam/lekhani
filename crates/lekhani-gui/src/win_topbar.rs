//! Native Windows Floating Dynamic Island Topbar (Pure Win32 + DWM + resvg)
//! Clean, slightly-rounded, non-activating (`WS_EX_NOACTIVATE`) 34px bar with
//! crisp vector SVG icons, custom dark/light dropdowns, and hover tooltips:
//!   [ ⋮⋮ | Logo | বা/EN | Layout ▾ | ✨ | ⌨ | ⚙ | ─ | ✕ ]

#![cfg(windows)]

use lekhani_settings::{layouts_match, short_layout_label};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
    GdiFlush, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, MonitorFromPoint,
    ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, HBITMAP, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowRect, KillTimer, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetCursor, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, IDC_HAND,
    IDC_SIZEALL, LWA_ALPHA, MA_NOACTIVATE, MSG, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_CAPTURECHANGED,
    WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WM_USER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE_EVT: u32 = 0x02A3;
const WM_TOPBAR_UPDATE: u32 = WM_USER + 201;
const WM_TOPBAR_VISIBILITY: u32 = WM_USER + 202;
const WM_TOPBAR_CLOSE: u32 = WM_USER + 203;
const WM_DROPDOWN_HIDE: u32 = WM_USER + 204;

const TOOLTIP_TIMER_ID: usize = 0x2001;
const TOOLTIP_DELAY_MS: u32 = 300;
const IDLE_DIM_TIMER_ID: usize = 0x2002;
const IDLE_DIM_DELAY_MS: u32 = 4500;
const HKL_SYNC_TIMER_ID: usize = 0x2003;
const HKL_SYNC_INTERVAL_MS: u32 = 50;
const TOPBAR_FADE_TIMER_ID: usize = 0x2004;
const DD_FADE_TIMER_ID: usize = 0x2005;
const DD_OUTSIDE_TIMER_ID: usize = 0x2006;
const DD_OUTSIDE_POLL_MS: u32 = 40;
static DD_PREV_BTN_DOWN: AtomicBool = AtomicBool::new(false);
const FADE_TICK_MS: u32 = 16;
const TOPBAR_ALPHA_ACTIVE: u8 = 255;
const TOPBAR_ALPHA_DIMMED: u8 = 185;
static LAST_TOPBAR_ALPHA: AtomicU8 = AtomicU8::new(TOPBAR_ALPHA_ACTIVE);
static TOPBAR_FADE_START_ALPHA: AtomicU8 = AtomicU8::new(TOPBAR_ALPHA_ACTIVE);
static TOPBAR_FADE_TARGET_ALPHA: AtomicU8 = AtomicU8::new(TOPBAR_ALPHA_ACTIVE);
static TOPBAR_FADE_START_MS: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static TOPBAR_FADE_DURATION_MS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(220);
static DD_FADE_START: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

unsafe fn apply_topbar_alpha(hwnd: HWND, alpha: u8) {
    if LAST_TOPBAR_ALPHA.swap(alpha, Ordering::Relaxed) != alpha {
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
}

unsafe fn start_topbar_fade(hwnd: HWND, target: u8, duration_ms: u32) {
    let current = LAST_TOPBAR_ALPHA.load(Ordering::Relaxed);
    if current == target && TOPBAR_FADE_TARGET_ALPHA.load(Ordering::Relaxed) == target {
        return;
    }
    TOPBAR_FADE_START_ALPHA.store(current, Ordering::Relaxed);
    TOPBAR_FADE_TARGET_ALPHA.store(target, Ordering::Relaxed);
    TOPBAR_FADE_DURATION_MS.store(duration_ms.max(1), Ordering::Relaxed);
    *TOPBAR_FADE_START_MS
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
    SetTimer(hwnd, TOPBAR_FADE_TIMER_ID, FADE_TICK_MS, None);
}

unsafe fn wake_topbar_opacity(hwnd: HWND) {
    start_topbar_fade(hwnd, TOPBAR_ALPHA_ACTIVE, 110);
    SetTimer(hwnd, IDLE_DIM_TIMER_ID, IDLE_DIM_DELAY_MS, None);
}

// Embedded vector SVGs (pure paths/shapes, rasterized cleanly at exact DPI)
const SVG_LOGO: &[u8] = include_bytes!("../../../data/icons/lekhani-micro.svg");
const SVG_CHEVRON: &[u8] = include_bytes!("../../../data/icons/ui/chevron_down.svg");
const SVG_SPARKLES: &[u8] = include_bytes!("../../../data/icons/ui/sparkles.svg");
const SVG_SPARKLES_OFF: &[u8] = include_bytes!("../../../data/icons/ui/sparkles_off.svg");
const SVG_KEYBOARD: &[u8] = include_bytes!("../../../data/icons/ui/keyboard.svg");
const SVG_SETTINGS: &[u8] = include_bytes!("../../../data/icons/ui/settings.svg");
const SVG_MINIMIZE: &[u8] = include_bytes!("../../../data/icons/ui/minimize.svg");
const SVG_CLOSE: &[u8] = include_bytes!("../../../data/icons/ui/close.svg");

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
enum SvgIcon {
    Logo = 1,
    Chevron = 2,
    Sparkles = 3,
    Keyboard = 4,
    Settings = 5,
    Minimize = 6,
    Close = 7,
    SparklesOff = 8,
}

impl SvgIcon {
    fn bytes(self) -> &'static [u8] {
        match self {
            SvgIcon::Logo => SVG_LOGO,
            SvgIcon::Chevron => SVG_CHEVRON,
            SvgIcon::Sparkles => SVG_SPARKLES,
            SvgIcon::SparklesOff => SVG_SPARKLES_OFF,
            SvgIcon::Keyboard => SVG_KEYBOARD,
            SvgIcon::Settings => SVG_SETTINGS,
            SvgIcon::Minimize => SVG_MINIMIZE,
            SvgIcon::Close => SVG_CLOSE,
        }
    }
}

type SvgCacheMap = HashMap<(u8, u32, u32), Vec<u8>>;
static SVG_CACHE: Mutex<Option<SvgCacheMap>> = Mutex::new(None);
static HAS_DWM_CORNERS: AtomicBool = AtomicBool::new(false);

fn get_cached_svg_rgba(icon: SvgIcon, w: u32, h: u32) -> Option<Vec<u8>> {
    if w == 0 || h == 0 {
        return None;
    }
    let key = (icon as u8, w, h);
    {
        let mut guard = SVG_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        if let Some(existing) = map.get(&key) {
            return Some(existing.clone());
        }
    }

    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(icon.bytes(), &opt).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    let sx = w as f32 / tree.size().width().max(1.0);
    let sy = h as f32 / tree.size().height().max(1.0);
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    let data = pixmap.take();

    let mut guard = SVG_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.insert(key, data.clone());
    Some(data)
}

#[allow(clippy::too_many_arguments)]
fn composite_svg_onto_bgra(
    dst_bgra: &mut [u32],
    dst_w: i32,
    dst_h: i32,
    icon: SvgIcon,
    x: i32,
    y: i32,
    icon_w: i32,
    icon_h: i32,
    tint_bbggrr: Option<u32>,
) {
    if icon_w <= 0 || icon_h <= 0 || dst_w <= 0 || dst_h <= 0 {
        return;
    }
    let Some(src) = get_cached_svg_rgba(icon, icon_w as u32, icon_h as u32) else {
        return;
    };

    let (tr, tg, tb) = if let Some(c) = tint_bbggrr {
        (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF)
    } else {
        (0, 0, 0)
    };

    for row in 0..icon_h {
        let dy = y + row;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        for col in 0..icon_w {
            let dx = x + col;
            if dx < 0 || dx >= dst_w {
                continue;
            }
            let si = ((row * icon_w + col) * 4) as usize;
            let sa = src[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let di = (dy * dst_w + dx) as usize;
            let dst_px = dst_bgra[di];
            let db = dst_px & 0xFF;
            let dg = (dst_px >> 8) & 0xFF;
            let dr = (dst_px >> 16) & 0xFF;

            let (sr_pm, sg_pm, sb_pm) = if tint_bbggrr.is_some() {
                ((tr * sa) / 255, (tg * sa) / 255, (tb * sa) / 255)
            } else {
                (src[si] as u32, src[si + 1] as u32, src[si + 2] as u32)
            };

            let inv_a = 255 - sa;
            let out_r = (sr_pm + (dr * inv_a) / 255).min(255);
            let out_g = (sg_pm + (dg * inv_a) / 255).min(255);
            let out_b = (sb_pm + (db * inv_a) / 255).min(255);
            dst_bgra[di] = (0xFF << 24) | (out_r << 16) | (out_g << 8) | out_b;
        }
    }
}

use crate::win_gfx::{draw_aa_circle_bgra, draw_aa_round_rect_bgra};

unsafe fn create_topdown_dib(hdc_ref: HDC, w: i32, h: i32) -> Option<(HDC, HBITMAP, *mut u32)> {
    let mem_dc = CreateCompatibleDC(hdc_ref);
    if mem_dc == 0 as _ {
        return None;
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };
    let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0 as _, 0);
    if bmp == 0 as _ || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return None;
    }
    Some((mem_dc, bmp, bits_ptr as *mut u32))
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum TopbarZone {
    #[default]
    None,
    Grip,
    Logo,
    Mode,
    Layout,
    Ai,
    Viewer,
    Settings,
    Minimize,
    Close,
}

impl TopbarZone {
    fn tooltip(self, state: &TopbarState) -> Option<String> {
        match self {
            TopbarZone::Grip => Some("Drag to move".to_string()),
            TopbarZone::Logo => Some("Open Lekhani Settings".to_string()),
            TopbarZone::Mode => Some(if state.is_bengali {
                "Bengali Active (F12 -> English)".to_string()
            } else {
                "English Mode (F12 -> Bengali)".to_string()
            }),
            TopbarZone::Layout => Some(format!("Layout: {} (Click to switch)", state.layout_name)),
            TopbarZone::Ai => Some(if state.classic_mode {
                "Classic Mode (Zero AI) — Click for Smart AI".to_string()
            } else {
                "Smart AI Mode ON — Click for Classic".to_string()
            }),
            TopbarZone::Viewer => Some("Layout Viewer".to_string()),
            TopbarZone::Settings => Some("Options & Tools".to_string()),
            TopbarZone::Minimize => Some("Minimize to System Tray".to_string()),
            TopbarZone::Close => Some("Exit Lekhani".to_string()),
            TopbarZone::None => None,
        }
    }
}

#[derive(Clone, Copy)]
struct ZoneRects {
    width: i32,
    height: i32,
    grip: RECT,
    logo: RECT,
    mode: RECT,
    layout: RECT,
    ai: RECT,
    viewer: RECT,
    settings: RECT,
    minimize: RECT,
    close: RECT,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum DropdownKind {
    Layouts,
    Options,
}

#[derive(Clone)]
enum DropdownAction {
    SelectEnglish,
    SelectLayout(String),
    CycleLayout,
    ToggleBengali,
    ToggleClassic,
    ToggleHorizontal,
    ToggleOsd,
    ToggleDark,
    OpenTab(Option<&'static str>),
    ResetPos,
    SwitchToTray,
    HideIndicator,
    ExitApp,
}

#[derive(Clone)]
struct DropdownItem {
    rect: RECT,
    label: String,
    shortcut: String,
    checked: bool,
    is_separator: bool,
    is_danger: bool,
    action: Option<DropdownAction>,
}

#[derive(Clone)]
struct DropdownState {
    visible: bool,
    kind: DropdownKind,
    title: String,
    subtitle: String,
    dark_mode: bool,
    scale: f32,
    width: i32,
    height: i32,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    tracking_mouse: bool,
    items: Vec<DropdownItem>,
}

static DROPDOWN_STATE: Mutex<DropdownState> = Mutex::new(DropdownState {
    visible: false,
    kind: DropdownKind::Layouts,
    title: String::new(),
    subtitle: String::new(),
    dark_mode: true,
    scale: 1.0,
    width: 220,
    height: 200,
    hover_idx: None,
    pressed_idx: None,
    tracking_mouse: false,
    items: Vec::new(),
});

static TOOLTIP_TEXT: Mutex<Option<String>> = Mutex::new(None);
static TOPBAR_HWND: Mutex<Option<usize>> = Mutex::new(None);
static DROPDOWN_HWND: Mutex<Option<usize>> = Mutex::new(None);
static TOOLTIP_HWND: Mutex<Option<usize>> = Mutex::new(None);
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

unsafe fn apply_dwm_style(hwnd: HWND, dark: bool, border_color: Option<u32>) -> bool {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    let mut has_dwm_corners = false;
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
            let corner_pref: u32 = 2; // DWMWCP_ROUND (~8px subtle native Win11 rounding)
            if set_attr(
                hwnd,
                33,
                &corner_pref as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            ) == 0
            {
                has_dwm_corners = true;
            }
            if let Some(bc) = border_color {
                set_attr(
                    hwnd,
                    34,
                    &bc as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
        FreeLibrary(lib);
    }
    has_dwm_corners
}

unsafe fn apply_window_rounding(
    hwnd: HWND,
    dark: bool,
    border_color: u32,
    w: i32,
    h: i32,
    fallback_radius: i32,
) {
    let has_dwm = apply_dwm_style(hwnd, dark, Some(border_color));
    HAS_DWM_CORNERS.store(has_dwm, Ordering::SeqCst);
    if has_dwm {
        // Clear any Win32 region so DWM renders hardware-antialiased corners + border
        SetWindowRgn(hwnd, 0 as _, 1);
    } else {
        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, fallback_radius * 2, fallback_radius * 2);
        if rgn != 0 as _ {
            SetWindowRgn(hwnd, rgn, 1);
        }
    }
}

unsafe fn measure_text_width(text: &str, font_size: i32, weight: i32) -> i32 {
    let hdc = GetDC(0 as _);
    if hdc == 0 as _ {
        return 60;
    }
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let font = CreateFontW(
        font_size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        face.as_ptr(),
    );
    let old_f = SelectObject(hdc, font as _);
    let w16: Vec<u16> = text.encode_utf16().collect();
    let mut sz: SIZE = std::mem::zeroed();
    GetTextExtentPoint32W(hdc, w16.as_ptr(), w16.len() as i32, &mut sz);
    SelectObject(hdc, old_f);
    DeleteObject(font as _);
    ReleaseDC(0 as _, hdc);
    sz.cx
}

unsafe fn compute_zone_rects(state: &TopbarState, scale: f32) -> ZoneRects {
    let s = |v: f32| (v * scale).round() as i32;
    let height = s(34.0);
    let pad_x = s(6.0);
    let pad_y = s(4.0); // 26px inner height at 100% DPI
    let btn_h = height - pad_y * 2;
    let gap = s(3.0);

    let grip_w = s(14.0);
    let logo_w = s(26.0);
    let mode_w = s(32.0);
    let icon_w = s(26.0);

    let label = short_layout_label(&state.layout_name);
    let text_w = measure_text_width(&label, -s(12.5), 600);
    let layout_w = (text_w + s(24.0)).clamp(s(58.0), s(134.0));

    let mut cur_x = pad_x;
    let make_rc = |x: i32, w: i32| RECT {
        left: x,
        top: pad_y,
        right: x + w,
        bottom: pad_y + btn_h,
    };

    let grip = make_rc(cur_x, grip_w);
    cur_x += grip_w + s(2.0);

    let logo = make_rc(cur_x, logo_w);
    cur_x += logo_w + gap;

    let mode = make_rc(cur_x, mode_w);
    cur_x += mode_w + gap;

    let layout = make_rc(cur_x, layout_w);
    cur_x += layout_w + s(4.0);

    let ai = make_rc(cur_x, icon_w);
    cur_x += icon_w + gap;

    let viewer = make_rc(cur_x, icon_w);
    cur_x += icon_w + gap;

    let settings = make_rc(cur_x, icon_w);
    cur_x += icon_w + gap;

    let minimize = make_rc(cur_x, icon_w);
    cur_x += icon_w + gap;

    let close = make_rc(cur_x, icon_w);
    cur_x += icon_w + pad_x;

    ZoneRects {
        width: cur_x,
        height,
        grip,
        logo,
        mode,
        layout,
        ai,
        viewer,
        settings,
        minimize,
        close,
    }
}

fn rect_contains(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn hit_test_zone(rects: &ZoneRects, x: i32, y: i32) -> TopbarZone {
    if rect_contains(rects.grip, x, y) {
        TopbarZone::Grip
    } else if rect_contains(rects.logo, x, y) {
        TopbarZone::Logo
    } else if rect_contains(rects.mode, x, y) {
        TopbarZone::Mode
    } else if rect_contains(rects.layout, x, y) {
        TopbarZone::Layout
    } else if rect_contains(rects.ai, x, y) {
        TopbarZone::Ai
    } else if rect_contains(rects.viewer, x, y) {
        TopbarZone::Viewer
    } else if rect_contains(rects.settings, x, y) {
        TopbarZone::Settings
    } else if rect_contains(rects.minimize, x, y) {
        TopbarZone::Minimize
    } else if rect_contains(rects.close, x, y) {
        TopbarZone::Close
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

    let state = TOPBAR_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let border_color = if state.dark_mode {
        0x0038_2924
    } else {
        0x00E1_D5CB
    };
    apply_window_rounding(
        hwnd,
        state.dark_mode,
        border_color,
        rects.width,
        rects.height,
        (8.0 * scale).round() as i32,
    );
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
    let default_y_offset = if cfg!(debug_assertions) { 86 } else { 44 };
    if h_mon != 0 as _ && GetMonitorInfoW(h_mon, &mut mi) != 0 {
        let work_w = mi.rcWork.right - mi.rcWork.left;
        let x = mi.rcWork.left + (work_w - pill_w) / 2;
        let y = mi.rcWork.top + default_y_offset;
        (x, y)
    } else {
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        ((screen_w - pill_w) / 2, default_y_offset)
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

unsafe fn hide_tooltip() {
    if let Ok(guard) = TOOLTIP_HWND.lock() {
        if let Some(tip_hwnd) = *guard {
            ShowWindow(tip_hwnd as HWND, SW_HIDE);
        }
    }
}

unsafe fn show_tooltip_for_zone(topbar_hwnd: HWND, zone: TopbarZone) {
    let state = TOPBAR_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(tip_text) = zone.tooltip(&state) else {
        hide_tooltip();
        return;
    };

    let dd_visible = DROPDOWN_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .visible;
    if dd_visible {
        hide_tooltip();
        return;
    }

    let tip_hwnd = match TOOLTIP_HWND.lock() {
        Ok(g) => match *g {
            Some(v) => v as HWND,
            None => return,
        },
        Err(_) => return,
    };

    *TOOLTIP_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(tip_text.clone());

    let scale = (get_dpi(topbar_hwnd) as f32 / 96.0).max(1.0);
    let s = |v: f32| (v * scale).round() as i32;
    let rects = compute_zone_rects(&state, scale);
    let zrc = match zone {
        TopbarZone::Grip => rects.grip,
        TopbarZone::Logo => rects.logo,
        TopbarZone::Mode => rects.mode,
        TopbarZone::Layout => rects.layout,
        TopbarZone::Ai => rects.ai,
        TopbarZone::Viewer => rects.viewer,
        TopbarZone::Settings => rects.settings,
        TopbarZone::Minimize => rects.minimize,
        TopbarZone::Close => rects.close,
        TopbarZone::None => return,
    };

    let text_w = measure_text_width(&tip_text, -s(11.0), 500);
    let tip_w = text_w + s(16.0);
    let tip_h = s(22.0);

    let mut win_rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(topbar_hwnd, &mut win_rc);

    let center_x = win_rc.left + (zrc.left + zrc.right) / 2;
    let mut tx = center_x - tip_w / 2;
    let mut ty = win_rc.bottom + s(6.0);

    let h_mon = MonitorFromPoint(
        POINT {
            x: center_x,
            y: win_rc.top,
        },
        MONITOR_DEFAULTTONEAREST,
    );
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if h_mon != 0 as _ && GetMonitorInfoW(h_mon, &mut mi) != 0 {
        if ty + tip_h > mi.rcWork.bottom - 4 {
            ty = win_rc.top - tip_h - s(6.0);
        }
        tx = tx.clamp(
            mi.rcWork.left + 4,
            (mi.rcWork.right - tip_w - 4).max(mi.rcWork.left + 4),
        );
    }

    let dark = state.dark_mode;
    apply_window_rounding(
        tip_hwnd,
        dark,
        if dark { 0x004D_372E } else { 0x00D8_CEC6 },
        tip_w,
        tip_h,
        s(6.0),
    );
    SetWindowPos(
        tip_hwnd,
        HWND_TOPMOST,
        tx,
        ty,
        tip_w,
        tip_h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(tip_hwnd, std::ptr::null(), 0);
}

unsafe fn hide_dropdown_now() {
    let was_visible = {
        let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let prev = dd.visible;
        dd.visible = false;
        dd.hover_idx = None;
        dd.pressed_idx = None;
        prev
    };
    if let Ok(guard) = DROPDOWN_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            let dd_hwnd = hwnd_val as HWND;
            if GetCapture() == dd_hwnd {
                ReleaseCapture();
            }
            KillTimer(dd_hwnd, DD_OUTSIDE_TIMER_ID);
            ShowWindow(dd_hwnd, SW_HIDE);
        }
    }
    if was_visible && TOPBAR_VISIBLE.load(Ordering::SeqCst) {
        if let Ok(guard) = TOPBAR_HWND.lock() {
            if let Some(tb) = *guard {
                SetTimer(tb as HWND, IDLE_DIM_TIMER_ID, IDLE_DIM_DELAY_MS, None);
            }
        }
    }
}

pub fn is_dropdown_visible() -> bool {
    DROPDOWN_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .visible
}

pub fn dismiss_dropdown() {
    {
        let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        if !dd.visible {
            return;
        }
        dd.visible = false;
        dd.hover_idx = None;
    }
    if let Ok(guard) = DROPDOWN_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_DROPDOWN_HIDE, 0, 0);
            }
        }
    }
}

pub fn dismiss_dropdown_if_outside(screen_x: i32, screen_y: i32) {
    if !is_dropdown_visible() {
        return;
    }
    unsafe {
        let mut in_dd = false;
        if let Ok(guard) = DROPDOWN_HWND.lock() {
            if let Some(hwnd_val) = *guard {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(hwnd_val as HWND, &mut rc) != 0
                    && screen_x >= rc.left
                    && screen_x <= rc.right
                    && screen_y >= rc.top
                    && screen_y <= rc.bottom
                {
                    in_dd = true;
                }
            }
        }
        let mut in_topbar = false;
        if let Ok(guard) = TOPBAR_HWND.lock() {
            if let Some(hwnd_val) = *guard {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(hwnd_val as HWND, &mut rc) != 0
                    && screen_x >= rc.left
                    && screen_x <= rc.right
                    && screen_y >= rc.top
                    && screen_y <= rc.bottom
                {
                    in_topbar = true;
                }
            }
        }
        if !in_dd && !in_topbar {
            dismiss_dropdown();
        }
    }
}

unsafe fn open_styled_dropdown(topbar_hwnd: HWND, kind: DropdownKind, anchor_x_rel: i32) {
    hide_tooltip();

    let already_same = {
        let dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        dd.visible && dd.kind == kind
    };
    if already_same {
        hide_dropdown_now();
        return;
    }

    let dd_hwnd = match DROPDOWN_HWND.lock() {
        Ok(g) => match *g {
            Some(v) => v as HWND,
            None => return,
        },
        Err(_) => return,
    };

    let state = TOPBAR_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let scale = (get_dpi(topbar_hwnd) as f32 / 96.0).max(1.0);
    let s = |v: f32| (v * scale).round() as i32;

    let pad = s(8.0);
    let header_h = s(24.0);
    let row_h = s(28.0);
    let sep_h = s(9.0);
    let row_gap = s(2.0);

    struct RawEntry {
        label: String,
        shortcut: String,
        checked: bool,
        is_separator: bool,
        is_danger: bool,
        action: Option<DropdownAction>,
    }

    let (title, subtitle, raw_entries) = match kind {
        DropdownKind::Layouts => {
            let layouts = crate::win_tray::discover_available_layouts();
            let mut entries = Vec::new();
            entries.push(RawEntry {
                label: "English (Standard)".to_string(),
                shortcut: String::new(),
                checked: !state.is_bengali,
                is_separator: false,
                is_danger: false,
                action: Some(DropdownAction::SelectEnglish),
            });
            entries.push(RawEntry {
                label: String::new(),
                shortcut: String::new(),
                checked: false,
                is_separator: true,
                is_danger: false,
                action: None,
            });
            for name in layouts {
                let checked = state.is_bengali && layouts_match(&name, &state.layout_name);
                entries.push(RawEntry {
                    label: name.clone(),
                    shortcut: String::new(),
                    checked,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::SelectLayout(name)),
                });
            }
            entries.push(RawEntry {
                label: String::new(),
                shortcut: String::new(),
                checked: false,
                is_separator: true,
                is_danger: false,
                action: None,
            });
            entries.push(RawEntry {
                label: "Cycle Next Layout".to_string(),
                shortcut: "Ctrl+F12".to_string(),
                checked: false,
                is_separator: false,
                is_danger: false,
                action: Some(DropdownAction::CycleLayout),
            });
            ("KEYBOARD LAYOUT".to_string(), "F12".to_string(), entries)
        }
        DropdownKind::Options => {
            let entries = vec![
                RawEntry {
                    label: "Open Full Settings...".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::OpenTab(None)),
                },
                RawEntry {
                    label: String::new(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: true,
                    is_danger: false,
                    action: None,
                },
                RawEntry {
                    label: "Bengali Input Mode".to_string(),
                    shortcut: "F12".to_string(),
                    checked: state.is_bengali,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ToggleBengali),
                },
                RawEntry {
                    label: "Smart AI Suggestions".to_string(),
                    shortcut: String::new(),
                    checked: !state.classic_mode,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ToggleClassic),
                },
                RawEntry {
                    label: "Horizontal Candidate Strip".to_string(),
                    shortcut: String::new(),
                    checked: state.horizontal_candidates,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ToggleHorizontal),
                },
                RawEntry {
                    label: "Show Mode Toast (OSD)".to_string(),
                    shortcut: String::new(),
                    checked: state.show_osd,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ToggleOsd),
                },
                RawEntry {
                    label: "Dark Mode Theme".to_string(),
                    shortcut: String::new(),
                    checked: state.dark_mode,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ToggleDark),
                },
                RawEntry {
                    label: String::new(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: true,
                    is_danger: false,
                    action: None,
                },
                RawEntry {
                    label: "Layout Viewer...".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::OpenTab(Some("viewer"))),
                },
                RawEntry {
                    label: "Personal Dictionary...".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::OpenTab(Some("dictionary"))),
                },
                RawEntry {
                    label: "Bijoy Converter & Conjuncts...".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::OpenTab(Some("tools"))),
                },
                RawEntry {
                    label: String::new(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: true,
                    is_danger: false,
                    action: None,
                },
                RawEntry {
                    label: "Reset Position (Top Center)".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::ResetPos),
                },
                RawEntry {
                    label: "Switch to System Tray".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::SwitchToTray),
                },
                RawEntry {
                    label: "Hide Indicator".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: false,
                    action: Some(DropdownAction::HideIndicator),
                },
                RawEntry {
                    label: "Exit Lekhani".to_string(),
                    shortcut: String::new(),
                    checked: false,
                    is_separator: false,
                    is_danger: true,
                    action: Some(DropdownAction::ExitApp),
                },
            ];
            ("LEKHANI OPTIONS".to_string(), String::new(), entries)
        }
    };

    let mut max_label_w = s(170.0);
    for e in &raw_entries {
        if e.is_separator {
            continue;
        }
        let lw = measure_text_width(&e.label, -s(12.0), if e.checked { 700 } else { 500 });
        let sw = if e.shortcut.is_empty() {
            0
        } else {
            measure_text_width(&e.shortcut, -s(10.5), 500) + s(14.0)
        };
        max_label_w = max_label_w.max(lw + sw + s(38.0));
    }
    let width = (max_label_w + pad * 2).clamp(s(220.0), s(290.0));

    let mut y = pad + header_h + s(2.0);
    let mut items = Vec::with_capacity(raw_entries.len());
    for e in raw_entries {
        let h = if e.is_separator { sep_h } else { row_h };
        items.push(DropdownItem {
            rect: RECT {
                left: pad,
                top: y,
                right: width - pad,
                bottom: y + h,
            },
            label: e.label,
            shortcut: e.shortcut,
            checked: e.checked,
            is_separator: e.is_separator,
            is_danger: e.is_danger,
            action: e.action,
        });
        y += h + if e.is_separator { 0 } else { row_gap };
    }
    let height = y + pad;

    let mut win_rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(topbar_hwnd, &mut win_rc);

    let mut dx = win_rc.left + anchor_x_rel;
    let mut dy = win_rc.bottom + s(6.0);

    let h_mon = MonitorFromPoint(
        POINT {
            x: dx,
            y: win_rc.top,
        },
        MONITOR_DEFAULTTONEAREST,
    );
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if h_mon != 0 as _ && GetMonitorInfoW(h_mon, &mut mi) != 0 {
        if dy + height > mi.rcWork.bottom - 6 {
            dy = (win_rc.top - height - s(6.0)).max(mi.rcWork.top + 6);
        }
        dx = dx.clamp(
            mi.rcWork.left + 6,
            (mi.rcWork.right - width - 6).max(mi.rcWork.left + 6),
        );
    }

    {
        let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        dd.visible = true;
        dd.kind = kind;
        dd.title = title;
        dd.subtitle = subtitle;
        dd.dark_mode = state.dark_mode;
        dd.scale = scale;
        dd.width = width;
        dd.height = height;
        dd.hover_idx = None;
        dd.pressed_idx = None;
        dd.tracking_mouse = false;
        dd.items = items;
    }

    let dark = state.dark_mode;
    apply_window_rounding(
        dd_hwnd,
        dark,
        if dark { 0x003E_3636 } else { 0x00E8_E3E0 },
        width,
        height,
        s(8.0),
    );
    SetLayeredWindowAttributes(dd_hwnd, 0, 0, LWA_ALPHA);
    *DD_FADE_START.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
    SetWindowPos(
        dd_hwnd,
        HWND_TOPMOST,
        dx,
        dy,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(dd_hwnd, std::ptr::null(), 0);
    let btn_down = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0
        || (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
    DD_PREV_BTN_DOWN.store(btn_down, Ordering::Relaxed);
    SetTimer(dd_hwnd, DD_FADE_TIMER_ID, FADE_TICK_MS, None);
    SetTimer(dd_hwnd, DD_OUTSIDE_TIMER_ID, DD_OUTSIDE_POLL_MS, None);
}

unsafe fn execute_dropdown_action(action: DropdownAction) {
    let is_toggle = matches!(
        action,
        DropdownAction::ToggleBengali
            | DropdownAction::ToggleClassic
            | DropdownAction::ToggleHorizontal
            | DropdownAction::ToggleOsd
            | DropdownAction::ToggleDark
    );
    if !is_toggle {
        hide_dropdown_now();
    }
    match action {
        DropdownAction::SelectEnglish => {
            if crate::win_hook::is_bengali_active() {
                crate::win_hook::set_bengali_mode(false);
            }
        }
        DropdownAction::SelectLayout(name) => switch_layout_from_topbar(&name),
        DropdownAction::CycleLayout => {
            crate::win_hook::cycle_layout();
        }
        DropdownAction::ToggleBengali => {
            crate::win_hook::toggle_bengali_mode();
            let next_bn = crate::win_hook::is_bengali_active();
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                for it in &mut dd.items {
                    if matches!(it.action, Some(DropdownAction::ToggleBengali)) {
                        it.checked = next_bn;
                    }
                }
            }
        }
        DropdownAction::ToggleClassic => {
            toggle_classic_mode_from_topbar();
            let next_smart = !TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .classic_mode;
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                for it in &mut dd.items {
                    if matches!(it.action, Some(DropdownAction::ToggleClassic)) {
                        it.checked = next_smart;
                    }
                }
            }
        }
        DropdownAction::ToggleHorizontal => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.ui.horizontal_candidates;
            cfg_mgr.config.ui.horizontal_candidates = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .horizontal_candidates = next;
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                for it in &mut dd.items {
                    if matches!(it.action, Some(DropdownAction::ToggleHorizontal)) {
                        it.checked = next;
                    }
                }
            }
            crate::win_hook::reload_config();
        }
        DropdownAction::ToggleOsd => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.general.show_osd;
            cfg_mgr.config.general.show_osd = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .show_osd = next;
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                for it in &mut dd.items {
                    if matches!(it.action, Some(DropdownAction::ToggleOsd)) {
                        it.checked = next;
                    }
                }
            }
            crate::win_hook::reload_config();
        }
        DropdownAction::ToggleDark => {
            let mut cfg_mgr = lekhani_settings::ConfigManager::new();
            let next = !cfg_mgr.config.ui.dark_mode;
            cfg_mgr.config.ui.dark_mode = next;
            cfg_mgr.save();
            TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .dark_mode = next;
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                dd.dark_mode = next;
                for it in &mut dd.items {
                    if matches!(it.action, Some(DropdownAction::ToggleDark)) {
                        it.checked = next;
                    }
                }
            }
            crate::win_hook::reload_config();
            if let Ok(guard) = TOPBAR_HWND.lock() {
                if let Some(hwnd_val) = *guard {
                    PostMessageW(hwnd_val as HWND, WM_TOPBAR_UPDATE, 0, 0);
                }
            }
            if let Ok(guard) = DROPDOWN_HWND.lock() {
                if let Some(hwnd_val) = *guard {
                    let dd_hwnd = hwnd_val as HWND;
                    let (w, h, scale) = {
                        let dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                        (dd.width, dd.height, dd.scale.max(1.0))
                    };
                    apply_window_rounding(
                        dd_hwnd,
                        next,
                        if next { 0x003E_3636 } else { 0x00E8_E3E0 },
                        w,
                        h,
                        (8.0 * scale).round() as i32,
                    );
                }
            }
        }
        DropdownAction::OpenTab(tab) => crate::win_tray::open_settings_tab(tab),
        DropdownAction::ResetPos => {
            if let Ok(guard) = TOPBAR_HWND.lock() {
                if let Some(hwnd_val) = *guard {
                    let hwnd = hwnd_val as HWND;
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
            }
        }
        DropdownAction::SwitchToTray => {
            crate::switch_windows_indicator_mode(lekhani_settings::WindowsIndicatorMode::Tray)
        }
        DropdownAction::HideIndicator => {
            crate::switch_windows_indicator_mode(lekhani_settings::WindowsIndicatorMode::Hidden)
        }
        DropdownAction::ExitApp => crate::request_windows_exit(),
    }
    if is_toggle {
        if let Ok(guard) = DROPDOWN_HWND.lock() {
            if let Some(hwnd_val) = *guard {
                InvalidateRect(hwnd_val as HWND, std::ptr::null(), 0);
            }
        }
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

    let Some((mem_dc, mem_bmp, bits_ptr)) = create_topdown_dib(hdc, win_w, win_h) else {
        return;
    };
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    let dark = state.dark_mode;
    // Neutral Win11-style surface palette for crisp contrast over dark/light editors.
    let bg_color = if dark { 0x0024_1F1F } else { 0x00FA_F9F8 };
    let border_color = if dark { 0x003E_3636 } else { 0x00E8_E3E0 };
    let hover_bg = if dark { 0x0036_2E2E } else { 0x00EF_ECEA };
    let mode_idle_bg = if dark { 0x002E_2727 } else { 0x00EB_E8E6 };
    let text_primary = if dark { 0x00F6_F4F4 } else { 0x0021_1D1A };
    let icon_muted = if dark { 0x00B2_A6A6 } else { 0x0061_5955 };
    let grip_col = if state.hover == TopbarZone::Grip || state.dragging {
        if dark {
            0x00D4_D2D0
        } else {
            0x004A_4846
        }
    } else if dark {
        0x006E_6464
    } else {
        0x00A6_9E99
    };
    let accent_blue = if dark { 0x00E4_E2E0 } else { 0x0027_2524 };
    let ai_bg = if dark { 0x0033_3030 } else { 0x00EC_EAEA };

    let s = |v: f32| (v * scale).round() as i32;
    let inner_r = 6.0 * scale;
    let stroke_w = scale.max(1.0);

    // Clean full-rect background (DWM handles the slightly rounded corners & 1px border on Win11)
    let bg_brush = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &rc, bg_brush);
    DeleteObject(bg_brush as _);
    GdiFlush();

    let pre_slice = std::slice::from_raw_parts_mut(bits_ptr, (win_w * win_h) as usize);

    if !HAS_DWM_CORNERS.load(Ordering::Relaxed) {
        draw_aa_round_rect_bgra(
            pre_slice,
            win_w,
            win_h,
            rc,
            8.0 * scale,
            None,
            Some(border_color),
            stroke_w,
        );
    }

    SetBkMode(mem_dc, TRANSPARENT as i32);

    let mut draw_round_box = |r_box: RECT, fill: u32, stroke: Option<u32>| {
        draw_aa_round_rect_bgra(
            pre_slice,
            win_w,
            win_h,
            r_box,
            inner_r,
            Some(fill),
            stroke,
            stroke_w,
        );
    };

    if state.hover == TopbarZone::Logo {
        draw_round_box(rects.logo, hover_bg, None);
    }

    // Mode pill (বা / EN) — calm refined emerald when active (no neon glare).
    let mode_fill = if state.is_bengali {
        if state.hover == TopbarZone::Mode {
            0x006E_941C
        } else {
            0x005D_8015 // Calm deep emerald #15805D
        }
    } else if state.hover == TopbarZone::Mode {
        hover_bg
    } else {
        mode_idle_bg
    };
    let mode_stroke = if state.is_bengali {
        None
    } else {
        Some(border_color)
    };
    draw_round_box(rects.mode, mode_fill, mode_stroke);

    // Layout selector: clean borderless pill that highlights on hover or when open
    let dd_open_layouts = {
        let dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        dd.visible && dd.kind == DropdownKind::Layouts
    };
    if state.hover == TopbarZone::Layout || dd_open_layouts {
        draw_round_box(rects.layout, hover_bg, None);
    }

    // Smart AI pill — quiet default (unboxed) when ON; highlight only when disabled (Classic Mode)
    if state.classic_mode {
        let fill = if state.hover == TopbarZone::Ai {
            if dark {
                0x0040_3D3C
            } else {
                0x00E2_DFDC
            }
        } else {
            ai_bg
        };
        let stroke = if dark { 0x0050_4C4A } else { 0x00D4_D0CC };
        draw_round_box(rects.ai, fill, Some(stroke));
    } else if state.hover == TopbarZone::Ai {
        draw_round_box(rects.ai, hover_bg, None);
    }

    let dd_open_opts = {
        let dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
        dd.visible && dd.kind == DropdownKind::Options
    };
    if state.hover == TopbarZone::Viewer {
        draw_round_box(rects.viewer, hover_bg, None);
    }
    if state.hover == TopbarZone::Settings || dd_open_opts {
        draw_round_box(rects.settings, hover_bg, None);
    }
    if state.hover == TopbarZone::Minimize {
        draw_round_box(rects.minimize, hover_bg, None);
    }
    if state.hover == TopbarZone::Close {
        let close_hover_bg = if dark { 0x0026_1F4B } else { 0x00E2_E2FE };
        draw_round_box(rects.close, close_hover_bg, None);
    }

    // Text rendering (Mode badge + Layout label)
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
        4,
        0,
        bn_face.as_ptr(),
    );
    let en_bold = CreateFontW(
        -s(11.5),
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
        4,
        0,
        en_face.as_ptr(),
    );
    let en_semi = CreateFontW(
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
        4,
        0,
        en_face.as_ptr(),
    );

    let old_font = SelectObject(
        mem_dc,
        if state.is_bengali {
            bn_font as _
        } else {
            en_bold as _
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
    let mut mode_wstr: Vec<u16> = if state.is_bengali { "বা\0" } else { "EN\0" }
        .encode_utf16()
        .collect();
    DrawTextW(
        mem_dc,
        mode_wstr.as_mut_ptr(),
        -1,
        &mut mode_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    SelectObject(mem_dc, en_semi as _);
    SetTextColor(
        mem_dc,
        if dd_open_layouts {
            accent_blue
        } else {
            text_primary
        },
    );
    let mut layout_rc = RECT {
        left: rects.layout.left + s(7.0),
        top: rects.layout.top,
        right: rects.layout.right - s(16.0),
        bottom: rects.layout.bottom,
    };
    let layout_text = format!("{}\0", short_layout_label(&state.layout_name));
    let mut layout_wstr: Vec<u16> = layout_text.encode_utf16().collect();
    DrawTextW(
        mem_dc,
        layout_wstr.as_mut_ptr(),
        -1,
        &mut layout_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    SelectObject(mem_dc, old_font);
    DeleteObject(bn_font as _);
    DeleteObject(en_bold as _);
    DeleteObject(en_semi as _);

    // Flush GDI before pixel-crisp SVG & grip dot compositing
    GdiFlush();
    let dst_slice = std::slice::from_raw_parts_mut(bits_ptr, (win_w * win_h) as usize);

    // 1. Crisp 6-dot drag grip (anti-aliased circles)
    let dot_r = 1.15 * scale;
    let gx_center = (rects.grip.left + rects.grip.right) as f32 * 0.5;
    let gy_center = (rects.grip.top + rects.grip.bottom) as f32 * 0.5;
    for dx in [-2.2 * scale, 2.2 * scale] {
        for dy in [-4.5 * scale, 0.0, 4.5 * scale] {
            draw_aa_circle_bgra(
                dst_slice,
                win_w,
                win_h,
                gx_center + dx,
                gy_center + dy,
                dot_r,
                grip_col,
            );
        }
    }

    let center_composite =
        |dst: &mut [u32], zrc: RECT, icon: SvgIcon, iw: i32, ih: i32, tint: Option<u32>| {
            let cx = zrc.left + (zrc.right - zrc.left - iw) / 2;
            let cy = zrc.top + (zrc.bottom - zrc.top - ih) / 2;
            composite_svg_onto_bgra(dst, win_w, win_h, icon, cx, cy, iw, ih, tint);
        };

    // 2. Borderless Lekhani UI SVG mark (20x20px)
    let logo_sz = s(20.0);
    center_composite(dst_slice, rects.logo, SvgIcon::Logo, logo_sz, logo_sz, None);

    // 3. Layout Dropdown Chevron SVG
    let chev_w = s(10.0);
    let chev_h = s(10.0);
    let chev_x = rects.layout.right - chev_w - s(5.0);
    let chev_y = rects.layout.top + (rects.layout.bottom - rects.layout.top - chev_h) / 2;
    composite_svg_onto_bgra(
        dst_slice,
        win_w,
        win_h,
        SvgIcon::Chevron,
        chev_x,
        chev_y,
        chev_w,
        chev_h,
        Some(if dd_open_layouts {
            accent_blue
        } else if state.hover == TopbarZone::Layout {
            text_primary
        } else {
            icon_muted
        }),
    );

    // 4. Smart AI (Sparkles SVG unboxed when ON; SparklesOff with diagonal slash when Classic/OFF)
    let ico_sz = s(16.0);
    let ai_ico_sz = s(14.0);
    let (ai_icon, ai_tint) = if state.classic_mode {
        (SvgIcon::SparklesOff, accent_blue)
    } else if state.hover == TopbarZone::Ai {
        (SvgIcon::Sparkles, text_primary)
    } else {
        (SvgIcon::Sparkles, icon_muted)
    };
    center_composite(
        dst_slice,
        rects.ai,
        ai_icon,
        ai_ico_sz,
        ai_ico_sz,
        Some(ai_tint),
    );

    // 5. Layout Viewer (15x15px)
    center_composite(
        dst_slice,
        rects.viewer,
        SvgIcon::Keyboard,
        ico_sz,
        ico_sz,
        Some(if state.hover == TopbarZone::Viewer {
            text_primary
        } else {
            icon_muted
        }),
    );

    // 6. Options & Tools (Settings Gear, 15x15px)
    center_composite(
        dst_slice,
        rects.settings,
        SvgIcon::Settings,
        ico_sz,
        ico_sz,
        Some(if dd_open_opts {
            accent_blue
        } else if state.hover == TopbarZone::Settings {
            text_primary
        } else {
            icon_muted
        }),
    );

    // 7. Minimize to Tray (15x15px)
    center_composite(
        dst_slice,
        rects.minimize,
        SvgIcon::Minimize,
        ico_sz,
        ico_sz,
        Some(if state.hover == TopbarZone::Minimize {
            text_primary
        } else {
            icon_muted
        }),
    );

    // 8. Close / Exit Lekhani (15x15px)
    center_composite(
        dst_slice,
        rects.close,
        SvgIcon::Close,
        ico_sz,
        ico_sz,
        Some(if state.hover == TopbarZone::Close {
            0x0044_44EF // #EF4444
        } else {
            icon_muted
        }),
    );

    BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

unsafe fn paint_dropdown(hwnd: HWND, hdc: HDC) {
    let dd = DROPDOWN_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if !dd.visible {
        return;
    }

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

    let Some((mem_dc, mem_bmp, bits_ptr)) = create_topdown_dib(hdc, win_w, win_h) else {
        return;
    };
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    let dark = dd.dark_mode;
    let scale = dd.scale.max(1.0);
    let s = |v: f32| (v * scale).round() as i32;

    let bg_color = if dark { 0x0024_1F1F } else { 0x00FA_F9F8 };
    let border_color = if dark { 0x003E_3636 } else { 0x00E8_E3E0 };
    let sep_color = if dark { 0x0034_2E2E } else { 0x00EC_E8E6 };
    let header_color = if dark { 0x009E_9494 } else { 0x007A_706A };
    let item_text = if dark { 0x00F4_F2F2 } else { 0x0021_1D1A };
    let check_fg = if dark { 0x00E4_E2E0 } else { 0x0027_2524 };
    let hover_bg = if dark { 0x0036_2E2E } else { 0x00EF_ECEA };
    let danger_bg = if dark { 0x002B_203E } else { 0x00E2_E2FC };
    let danger_fg = 0x0044_44EF;

    let bg_br = CreateSolidBrush(bg_color);
    FillRect(mem_dc, &rc, bg_br);
    DeleteObject(bg_br as _);
    GdiFlush();
    let dd_slice = std::slice::from_raw_parts_mut(bits_ptr, (win_w * win_h) as usize);

    if !HAS_DWM_CORNERS.load(Ordering::Relaxed) {
        draw_aa_round_rect_bgra(
            dd_slice,
            win_w,
            win_h,
            rc,
            8.0 * scale,
            None,
            Some(border_color),
            scale.max(1.0),
        );
    }

    SetBkMode(mem_dc, TRANSPARENT as i32);

    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let hdr_font = CreateFontW(
        -s(10.0),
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
        4,
        0,
        face.as_ptr(),
    );
    let reg_font = CreateFontW(
        -s(12.0),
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
        4,
        0,
        face.as_ptr(),
    );
    let bold_font = CreateFontW(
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
        4,
        0,
        face.as_ptr(),
    );
    let short_font = CreateFontW(
        -s(10.5),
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
        4,
        0,
        face.as_ptr(),
    );

    let pad = s(8.0);
    let mut hdr_rc = RECT {
        left: pad + s(8.0),
        top: pad,
        right: win_w - pad - s(8.0),
        bottom: pad + s(22.0),
    };
    let old_font = SelectObject(mem_dc, hdr_font as _);
    SetTextColor(mem_dc, header_color);
    let mut title_w: Vec<u16> = format!("{}\0", dd.title).encode_utf16().collect();
    DrawTextW(
        mem_dc,
        title_w.as_mut_ptr(),
        -1,
        &mut hdr_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    if !dd.subtitle.is_empty() {
        let mut sub_w: Vec<u16> = format!("{}\0", dd.subtitle).encode_utf16().collect();
        DrawTextW(
            mem_dc,
            sub_w.as_mut_ptr(),
            -1,
            &mut hdr_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    for (idx, item) in dd.items.iter().enumerate() {
        if item.is_separator {
            let sep_y = (item.rect.top + item.rect.bottom) / 2;
            let sep_rc = RECT {
                left: item.rect.left + s(4.0),
                top: sep_y,
                right: item.rect.right - s(4.0),
                bottom: sep_y + 1,
            };
            let sbr = CreateSolidBrush(sep_color);
            FillRect(mem_dc, &sep_rc, sbr);
            DeleteObject(sbr as _);
            continue;
        }

        let hovered = dd.hover_idx == Some(idx);
        let row_bg = if hovered && item.is_danger {
            Some(danger_bg)
        } else if hovered {
            Some(hover_bg)
        } else {
            None
        };

        if let Some(fill) = row_bg {
            GdiFlush();
            draw_aa_round_rect_bgra(
                dd_slice,
                win_w,
                win_h,
                item.rect,
                5.0 * scale,
                Some(fill),
                None,
                0.0,
            );
        }

        let fg = if hovered && item.is_danger {
            danger_fg
        } else if hovered {
            if dark {
                0x00FC_FAF8
            } else {
                0x001E_120B
            }
        } else {
            item_text
        };

        let is_toggle = matches!(
            item.action,
            Some(
                DropdownAction::ToggleBengali
                    | DropdownAction::ToggleClassic
                    | DropdownAction::ToggleHorizontal
                    | DropdownAction::ToggleOsd
                    | DropdownAction::ToggleDark
            )
        );
        let right_pad = if is_toggle && !item.shortcut.is_empty() {
            s(68.0)
        } else if is_toggle {
            s(46.0)
        } else {
            s(24.0)
        };

        SelectObject(mem_dc, reg_font as _);
        SetTextColor(mem_dc, fg);
        let mut txt_rc = RECT {
            left: item.rect.left + s(10.0),
            top: item.rect.top,
            right: item.rect.right - right_pad,
            bottom: item.rect.bottom,
        };
        let mut label_w: Vec<u16> = format!("{}\0", item.label).encode_utf16().collect();
        DrawTextW(
            mem_dc,
            label_w.as_mut_ptr(),
            -1,
            &mut txt_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        if is_toggle {
            let sw_w = s(28.0);
            let sw_h = s(15.0);
            let sw_right = item.rect.right - s(10.0);
            let sw_left = sw_right - sw_w;
            let sw_top = item.rect.top + ((item.rect.bottom - item.rect.top) - sw_h) / 2;
            let sw_rc = RECT {
                left: sw_left,
                top: sw_top,
                right: sw_right,
                bottom: sw_top + sw_h,
            };

            if !item.shortcut.is_empty() {
                SelectObject(mem_dc, short_font as _);
                SetTextColor(mem_dc, header_color);
                let mut sh_rc = RECT {
                    left: item.rect.left + s(10.0),
                    top: item.rect.top,
                    right: sw_left - s(8.0),
                    bottom: item.rect.bottom,
                };
                let mut sh_w: Vec<u16> = format!("{}\0", item.shortcut).encode_utf16().collect();
                DrawTextW(
                    mem_dc,
                    sh_w.as_mut_ptr(),
                    -1,
                    &mut sh_rc,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            GdiFlush();
            let sw_r = sw_h as f32 * 0.5;
            let cy = sw_top as f32 + sw_h as f32 * 0.5;
            let knob_r = (sw_h as f32 * 0.5) - 2.6 * scale;
            if item.checked {
                // Calm deep emerald #15805D matching the Topbar `বা` badge.
                draw_aa_round_rect_bgra(
                    dd_slice,
                    win_w,
                    win_h,
                    sw_rc,
                    sw_r,
                    Some(0x005D_8015),
                    None,
                    0.0,
                );
                let cx = sw_right as f32 - sw_h as f32 * 0.5;
                draw_aa_circle_bgra(dd_slice, win_w, win_h, cx, cy, knob_r, 0x00FF_FFFF);
            } else {
                let track_stroke = if dark { 0x006A_6360 } else { 0x009E_9590 };
                let knob_col = if dark { 0x00B8_B2AE } else { 0x006E_6662 };
                draw_aa_round_rect_bgra(
                    dd_slice,
                    win_w,
                    win_h,
                    sw_rc,
                    sw_r,
                    None,
                    Some(track_stroke),
                    scale.max(1.0),
                );
                let cx = sw_left as f32 + sw_h as f32 * 0.5;
                draw_aa_circle_bgra(dd_slice, win_w, win_h, cx, cy, knob_r, knob_col);
            }
        } else if item.checked {
            SelectObject(mem_dc, bold_font as _);
            SetTextColor(mem_dc, check_fg);
            let mut chk_rc = RECT {
                left: item.rect.right - s(22.0),
                top: item.rect.top,
                right: item.rect.right - s(8.0),
                bottom: item.rect.bottom,
            };
            let mut chk_w: Vec<u16> = "✓\0".encode_utf16().collect();
            DrawTextW(
                mem_dc,
                chk_w.as_mut_ptr(),
                -1,
                &mut chk_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        } else if !item.shortcut.is_empty() {
            SelectObject(mem_dc, short_font as _);
            SetTextColor(mem_dc, header_color);
            let mut sh_rc = RECT {
                left: item.rect.left + s(10.0),
                top: item.rect.top,
                right: item.rect.right - s(10.0),
                bottom: item.rect.bottom,
            };
            let mut sh_w: Vec<u16> = format!("{}\0", item.shortcut).encode_utf16().collect();
            DrawTextW(
                mem_dc,
                sh_w.as_mut_ptr(),
                -1,
                &mut sh_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    SelectObject(mem_dc, old_font);
    DeleteObject(hdr_font as _);
    DeleteObject(reg_font as _);
    DeleteObject(bold_font as _);
    DeleteObject(short_font as _);

    BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

unsafe fn paint_tooltip(hwnd: HWND, hdc: HDC) {
    let tip = TOOLTIP_TEXT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(tip) = tip else {
        return;
    };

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

    let dark = TOPBAR_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .dark_mode;
    let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
    let s = |v: f32| (v * scale).round() as i32;

    let bg = if dark { 0x0029_1B16 } else { 0x00FC_FAFB };
    let border = if dark { 0x004D_372E } else { 0x00D8_CEC6 };
    let fg = if dark { 0x00F0_E8E2 } else { 0x0027_1811 };

    let bg_br = CreateSolidBrush(bg);
    FillRect(hdc, &rc, bg_br);
    DeleteObject(bg_br as _);

    if !HAS_DWM_CORNERS.load(Ordering::Relaxed) {
        let pn = CreatePen(PS_SOLID, 1, border);
        let null_br = CreateSolidBrush(bg);
        let ob = SelectObject(hdc, null_br as _);
        let op = SelectObject(hdc, pn as _);
        RoundRect(hdc, 0, 0, w, h, s(8.0), s(8.0));
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(pn as _);
        DeleteObject(null_br as _);
    }

    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, fg);
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let font = CreateFontW(
        -s(11.0),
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
        4,
        0,
        face.as_ptr(),
    );
    let old_f = SelectObject(hdc, font as _);
    let mut trc = rc;
    let mut wtext: Vec<u16> = format!("{tip}\0").encode_utf16().collect();
    DrawTextW(
        hdc,
        wtext.as_mut_ptr(),
        -1,
        &mut trc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(hdc, old_f);
    DeleteObject(font as _);
}

unsafe extern "system" fn dropdown_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_DROPDOWN_HIDE => {
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            KillTimer(hwnd, DD_OUTSIDE_TIMER_ID);
            ShowWindow(hwnd, SW_HIDE);
            if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
                if let Ok(guard) = TOPBAR_HWND.lock() {
                    if let Some(tb) = *guard {
                        wake_topbar_opacity(tb as HWND);
                    }
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
            dd.pressed_idx = None;
            0
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(0 as _, IDC_HAND));
            1
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            let mut need_track = false;
            let mut need_paint = false;
            {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                if !dd.tracking_mouse {
                    dd.tracking_mouse = true;
                    need_track = true;
                }
                let hit = dd.items.iter().position(|it| {
                    !it.is_separator
                        && x >= it.rect.left
                        && x < it.rect.right
                        && y >= it.rect.top
                        && y < it.rect.bottom
                });
                if dd.hover_idx != hit {
                    dd.hover_idx = hit;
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
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                dd.tracking_mouse = false;
                if dd.hover_idx.is_some() {
                    dd.hover_idx = None;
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
            let hit = {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                let idx = dd.items.iter().position(|it| {
                    !it.is_separator
                        && x >= it.rect.left
                        && x < it.rect.right
                        && y >= it.rect.top
                        && y < it.rect.bottom
                });
                dd.pressed_idx = idx;
                dd.hover_idx = idx;
                idx
            };
            if hit.is_some() {
                SetCapture(hwnd);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let action = {
                let mut dd = DROPDOWN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                let pressed = dd.pressed_idx.take();
                let hit_idx = dd.items.iter().position(|it| {
                    !it.is_separator
                        && x >= it.rect.left
                        && x < it.rect.right
                        && y >= it.rect.top
                        && y < it.rect.bottom
                });
                let target_idx = hit_idx.or_else(|| {
                    pressed.filter(|&idx| {
                        dd.items.get(idx).is_some_and(|it| {
                            !it.is_separator && y >= it.rect.top && y < it.rect.bottom
                        })
                    })
                });
                target_idx.and_then(|idx| dd.items.get(idx).and_then(|it| it.action.clone()))
            };
            if let Some(act) = action {
                execute_dropdown_action(act);
            }
            0
        }
        WM_TIMER => {
            if wparam == DD_FADE_TIMER_ID {
                let dur_ms = 130.0_f32;
                let elapsed = DD_FADE_START
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .map(|st| st.elapsed().as_secs_f32() * 1000.0)
                    .unwrap_or(dur_ms);
                let t = (elapsed / dur_ms).clamp(0.0, 1.0);
                let alpha = (ease_out_cubic(t) * 255.0).round() as u8;
                SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
                if t >= 1.0 {
                    KillTimer(hwnd, DD_FADE_TIMER_ID);
                }
            } else if wparam == DD_OUTSIDE_TIMER_ID {
                let esc_down = (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;
                if esc_down {
                    hide_dropdown_now();
                    return 0;
                }
                let btn_down = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0
                    || (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
                let was_down = DD_PREV_BTN_DOWN.swap(btn_down, Ordering::Relaxed);
                if btn_down && !was_down {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    let mut dd_rc: RECT = std::mem::zeroed();
                    let in_dd = GetWindowRect(hwnd, &mut dd_rc) != 0
                        && pt.x >= dd_rc.left
                        && pt.x < dd_rc.right
                        && pt.y >= dd_rc.top
                        && pt.y < dd_rc.bottom;
                    let in_tb = if let Ok(guard) = TOPBAR_HWND.lock() {
                        if let Some(tb) = *guard {
                            let mut tb_rc: RECT = std::mem::zeroed();
                            GetWindowRect(tb as HWND, &mut tb_rc) != 0
                                && pt.x >= tb_rc.left
                                && pt.x < tb_rc.right
                                && pt.y >= tb_rc.top
                                && pt.y < tb_rc.bottom
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if !in_dd && !in_tb {
                        hide_dropdown_now();
                    }
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_dropdown(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn tooltip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_tooltip(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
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
            let state = TOPBAR_STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let scale = (get_dpi(hwnd) as f32 / 96.0).max(1.0);
            let rects = compute_zone_rects(&state, scale);
            update_window_size_and_region(hwnd, &rects, scale);
            if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
                wake_topbar_opacity(hwnd);
            }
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
                wake_topbar_opacity(hwnd);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            } else {
                KillTimer(hwnd, TOOLTIP_TIMER_ID);
                KillTimer(hwnd, IDLE_DIM_TIMER_ID);
                hide_tooltip();
                hide_dropdown_now();
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_TOPBAR_CLOSE => {
            hide_tooltip();
            hide_dropdown_now();
            if let Ok(guard) = TOOLTIP_HWND.lock() {
                if let Some(th) = *guard {
                    DestroyWindow(th as HWND);
                }
            }
            if let Ok(guard) = DROPDOWN_HWND.lock() {
                if let Some(dh) = *guard {
                    DestroyWindow(dh as HWND);
                }
            }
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
        WM_TIMER => {
            if wparam == TOOLTIP_TIMER_ID {
                KillTimer(hwnd, TOOLTIP_TIMER_ID);
                let hover = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner()).hover;
                if hover != TopbarZone::None {
                    show_tooltip_for_zone(hwnd, hover);
                }
            } else if wparam == HKL_SYNC_TIMER_ID {
                crate::win_hook::sync_mode_from_os_hkl();
            } else if wparam == IDLE_DIM_TIMER_ID {
                KillTimer(hwnd, IDLE_DIM_TIMER_ID);
                let (dragging, hovering) = {
                    let st = TOPBAR_STATE.lock().unwrap_or_else(|e| e.into_inner());
                    (st.dragging, st.hover != TopbarZone::None)
                };
                if !dragging && !hovering && !is_dropdown_visible() {
                    start_topbar_fade(hwnd, TOPBAR_ALPHA_DIMMED, 260);
                }
            } else if wparam == TOPBAR_FADE_TIMER_ID {
                let start_a = TOPBAR_FADE_START_ALPHA.load(Ordering::Relaxed) as f32;
                let target_a = TOPBAR_FADE_TARGET_ALPHA.load(Ordering::Relaxed) as f32;
                let dur_ms = TOPBAR_FADE_DURATION_MS.load(Ordering::Relaxed).max(1) as f32;
                let elapsed = TOPBAR_FADE_START_MS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .map(|st| st.elapsed().as_secs_f32() * 1000.0)
                    .unwrap_or(dur_ms);
                let t = (elapsed / dur_ms).clamp(0.0, 1.0);
                let cur = (start_a + (target_a - start_a) * ease_out_cubic(t)).round() as u8;
                apply_topbar_alpha(hwnd, cur);
                if t >= 1.0 {
                    KillTimer(hwnd, TOPBAR_FADE_TIMER_ID);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            wake_topbar_opacity(hwnd);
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
                hide_tooltip();
                hide_dropdown_now();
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
                hide_tooltip();
                KillTimer(hwnd, TOOLTIP_TIMER_ID);
                if zone != TopbarZone::None {
                    SetTimer(hwnd, TOOLTIP_TIMER_ID, TOOLTIP_DELAY_MS, None);
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE_EVT => {
            KillTimer(hwnd, TOOLTIP_TIMER_ID);
            hide_tooltip();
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
            if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
                SetTimer(hwnd, IDLE_DIM_TIMER_ID, IDLE_DIM_DELAY_MS, None);
            }
            0
        }
        WM_LBUTTONDOWN => {
            wake_topbar_opacity(hwnd);
            KillTimer(hwnd, TOOLTIP_TIMER_ID);
            hide_tooltip();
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
                TopbarZone::Logo => {
                    hide_dropdown_now();
                    crate::win_tray::open_settings_tab(None);
                }
                TopbarZone::Mode => {
                    hide_dropdown_now();
                    crate::win_hook::toggle_bengali_mode();
                }
                TopbarZone::Layout => {
                    open_styled_dropdown(hwnd, DropdownKind::Layouts, rects.layout.left);
                }
                TopbarZone::Ai => {
                    hide_dropdown_now();
                    toggle_classic_mode_from_topbar();
                }
                TopbarZone::Viewer => {
                    hide_dropdown_now();
                    crate::win_tray::open_settings_tab(Some("viewer"));
                }
                TopbarZone::Settings => {
                    open_styled_dropdown(hwnd, DropdownKind::Options, rects.settings.left);
                }
                TopbarZone::Minimize => {
                    hide_dropdown_now();
                    crate::switch_windows_indicator_mode(
                        lekhani_settings::WindowsIndicatorMode::Tray,
                    );
                }
                TopbarZone::Close => {
                    hide_dropdown_now();
                    crate::request_windows_exit();
                }
                TopbarZone::Grip | TopbarZone::None => {
                    hide_dropdown_now();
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
                wake_topbar_opacity(hwnd);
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
            wake_topbar_opacity(hwnd);
            let x = (lparam & 0xFFFF) as i16 as i32;
            open_styled_dropdown(hwnd, DropdownKind::Options, x);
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
            KillTimer(hwnd, TOOLTIP_TIMER_ID);
            KillTimer(hwnd, IDLE_DIM_TIMER_ID);
            KillTimer(hwnd, TOPBAR_FADE_TIMER_ID);
            PostQuitMessage(0);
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

        let dd_class: Vec<u16> = "LekhaniTopbarDropdown\0".encode_utf16().collect();
        let dd_wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dropdown_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hmod,
            hIcon: 0 as _,
            hCursor: LoadCursorW(0 as _, IDC_HAND),
            hbrBackground: 0 as _,
            lpszMenuName: std::ptr::null(),
            lpszClassName: dd_class.as_ptr(),
        };
        RegisterClassW(&dd_wc);

        let tip_class: Vec<u16> = "LekhaniTopbarTooltip\0".encode_utf16().collect();
        let tip_wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(tooltip_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hmod,
            hIcon: 0 as _,
            hCursor: LoadCursorW(0 as _, IDC_ARROW),
            hbrBackground: 0 as _,
            lpszMenuName: std::ptr::null(),
            lpszClassName: tip_class.as_ptr(),
        };
        RegisterClassW(&tip_wc);

        let initial_state = TOPBAR_STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let rects = compute_zone_rects(&initial_state, 1.0);
        let (x, y) = resolve_initial_position(rects.width, rects.height);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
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
        SetLayeredWindowAttributes(hwnd, 0, TOPBAR_ALPHA_ACTIVE, LWA_ALPHA);
        LAST_TOPBAR_ALPHA.store(TOPBAR_ALPHA_ACTIVE, Ordering::Relaxed);

        let dd_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            dd_class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            220,
            200,
            0 as _,
            0 as _,
            hmod,
            std::ptr::null(),
        );
        if dd_hwnd != 0 as _ {
            *DROPDOWN_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(dd_hwnd as usize);
        }

        let tip_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            tip_class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            120,
            22,
            0 as _,
            0 as _,
            hmod,
            std::ptr::null(),
        );
        if tip_hwnd != 0 as _ {
            *TOOLTIP_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(tip_hwnd as usize);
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
        apply_window_rounding(
            hwnd,
            initial_state.dark_mode,
            if initial_state.dark_mode {
                0x0038_2924
            } else {
                0x00E1_D5CB
            },
            scaled_rects.width,
            scaled_rects.height,
            (8.0 * scale).round() as i32,
        );

        *TOPBAR_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);
        SetTimer(hwnd, HKL_SYNC_TIMER_ID, HKL_SYNC_INTERVAL_MS, None);

        if TOPBAR_VISIBLE.load(Ordering::SeqCst) {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetTimer(hwnd, IDLE_DIM_TIMER_ID, IDLE_DIM_DELAY_MS, None);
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
