//! Native Windows System Tray Support (Shell_NotifyIconW)
//!
//! Provides a responsive system tray icon with dynamic language badges ([বা] / [En]),
//! quick layout switching submenu (Avro, Flow, National, Probhat), TopBar visibility
//! toggle, and settings navigation.

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GdiFlush, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, HBITMAP,
    TRANSPARENT,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenEventW, SetEvent, EVENT_MODIFY_STATE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, BringWindowToTop, CreateIconIndirect, CreatePopupMenu,
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
    FindWindowW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics,
    GetWindowThreadProcessId, IsIconic, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, TrackPopupMenu, HICON,
    HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, IDI_APPLICATION, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, MF_UNCHECKED, MSG, SM_CXSMICON, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE,
    SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSEXW,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_TRAY_VISIBILITY: u32 = WM_APP + 2;
const ID_TRAY_SWITCH_TOPBAR: usize = 1000;
const ID_TRAY_TOGGLE: usize = 1001;
const ID_TRAY_SETTINGS: usize = 1002;
const ID_TRAY_EXIT: usize = 1003;
const ID_TRAY_VIEWER: usize = 1004;
const ID_TRAY_TOOLS: usize = 1005;

const ID_LAYOUT_BASE: usize = 1100;
const ID_LAYOUT_MAX: usize = 1199;

static DISCOVERED_LAYOUTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

static IS_BENGALI: AtomicBool = AtomicBool::new(false);
static TRAY_VISIBLE: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: Mutex<Option<usize>> = Mutex::new(None);
static ACTIVE_LAYOUT: Mutex<String> = Mutex::new(String::new());
static WM_TASKBARCREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static ICON_DEFAULT: Mutex<Option<usize>> = Mutex::new(None);
static ICON_EN: Mutex<Option<usize>> = Mutex::new(None);
static ICON_BN: Mutex<Option<usize>> = Mutex::new(None);

pub struct WindowsTray {
    hwnd: HWND,
}

unsafe impl Send for WindowsTray {}
unsafe impl Sync for WindowsTray {}

impl WindowsTray {
    pub fn update_status(&self, active: bool, layout_name: &str) {
        unsafe {
            update_tray_tooltip(self.hwnd, active, layout_name);
        }
    }
    pub fn new(initial_layout: String, initial_visible: bool) -> Option<Self> {
        let class_name: Vec<u16> = "LekhaniTrayClass\0".encode_utf16().collect();

        unsafe {
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            let hmod = GetModuleHandleW(std::ptr::null());
            let app_icon = LoadIconW(hmod, 1 as _);
            let hicon_default = if app_icon != 0 as _ {
                app_icon
            } else {
                LoadIconW(0 as _, IDI_APPLICATION)
            };

            // Pre-create dynamic badge icons for English and Bengali
            let icon_sz = GetSystemMetrics(SM_CXSMICON).max(16);
            let mut hicon_bn = create_badge_icon("বা", 0x0081B910, 0x00FFFFFF, icon_sz, true);
            let mut hicon_en = create_badge_icon("En", 0x00F6823B, 0x00FFFFFF, icon_sz, false);
            if hicon_bn == 0 as _ {
                hicon_bn = hicon_default;
            }
            if hicon_en == 0 as _ {
                hicon_en = hicon_default;
            }

            *ICON_DEFAULT.lock().unwrap_or_else(|e| e.into_inner()) = Some(hicon_default as usize);
            *ICON_EN.lock().unwrap_or_else(|e| e.into_inner()) = Some(hicon_en as usize);
            *ICON_BN.lock().unwrap_or_else(|e| e.into_inner()) = Some(hicon_bn as usize);
            *ACTIVE_LAYOUT.lock().unwrap_or_else(|e| e.into_inner()) = initial_layout.clone();

            let taskbar_str: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
            let tb_msg = RegisterWindowMessageW(taskbar_str.as_ptr());
            WM_TASKBARCREATED.store(tb_msg, Ordering::SeqCst);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hmod,
                hIcon: hicon_en,
                hCursor: 0 as _,
                hbrBackground: 0 as _,
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: hicon_en,
            };

            RegisterClassExW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0 as _, // Top-level unmapped window (required for Shell_NotifyIconW notifications)
                0 as _,
                hmod,
                std::ptr::null(),
            );

            if hwnd == 0 as _ {
                return None;
            }

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: hicon_en,
                szTip: [0; 128],
                dwState: 0,
                dwStateMask: 0,
                szInfo: [0; 256],
                Anonymous: std::mem::zeroed(),
                szInfoTitle: [0; 64],
                dwInfoFlags: 1, // NIIF_INFO
                guidItem: std::mem::zeroed(),
                hBalloonIcon: 0 as _,
            };

            let tip = format!("Lekhani [English - {}]\0", initial_layout);
            for (i, c) in tip.encode_utf16().enumerate() {
                if i < 127 {
                    nid.szTip[i] = c;
                }
            }

            let info_title = "Lekhani is Ready (লেখনী প্রস্তুত)\0";
            for (i, c) in info_title.encode_utf16().enumerate() {
                if i < 63 {
                    nid.szInfoTitle[i] = c;
                }
            }

            let info_msg = "Press F12 to toggle English / Bengali. Press Ctrl+F12 to cycle layouts. Right-click for options.\0";
            for (i, c) in info_msg.encode_utf16().enumerate() {
                if i < 255 {
                    nid.szInfo[i] = c;
                }
            }

            *TRAY_HWND.lock().unwrap_or_else(|e| e.into_inner()) = Some(hwnd as usize);
            TRAY_VISIBLE.store(initial_visible, Ordering::SeqCst);

            if initial_visible {
                // Shell_NotifyIconW(NIM_ADD) must NOT include NIF_INFO on Windows 7/10/11!
                let mut ok = Shell_NotifyIconW(NIM_ADD, &nid);
                if ok == 0 {
                    tracing::warn!(
                        "First NIM_ADD failed, retrying with default application icon..."
                    );
                    nid.hIcon = hicon_default;
                    ok = Shell_NotifyIconW(NIM_ADD, &nid);
                }

                if ok == 0 {
                    tracing::error!(
                        "Shell_NotifyIconW(NIM_ADD) failed: {}",
                        windows_sys::Win32::Foundation::GetLastError()
                    );
                } else {
                    tracing::info!("Windows System Tray Icon registered successfully");
                    let mut nid_info = nid;
                    nid_info.uFlags |= 0x00000010; // NIF_INFO
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid_info);
                }
            }

            Some(Self { hwnd })
        }
    }

    pub fn set_bengali_active(&self, active: bool, layout_name: &str) {
        IS_BENGALI.store(active, Ordering::SeqCst);
        *ACTIVE_LAYOUT.lock().unwrap_or_else(|e| e.into_inner()) = layout_name.to_string();

        let icon = if active {
            ICON_BN
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unwrap_or(0) as HICON
        } else {
            ICON_EN
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unwrap_or(0) as HICON
        };

        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: icon,
                szTip: [0; 128],
                dwState: 0,
                dwStateMask: 0,
                szInfo: [0; 256],
                Anonymous: std::mem::zeroed(),
                szInfoTitle: [0; 64],
                dwInfoFlags: 0,
                guidItem: std::mem::zeroed(),
                hBalloonIcon: 0 as _,
            };

            let mode_str = if active {
                "বাংলা (Active)"
            } else {
                "English"
            };
            let tip = format!("Lekhani [{} - {}]\0", mode_str, layout_name);
            for (i, c) in tip.encode_utf16().enumerate() {
                if i < 127 {
                    nid.szTip[i] = c;
                }
            }

            if TRAY_VISIBLE.load(Ordering::SeqCst) {
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
    }
}

impl Drop for WindowsTray {
    fn drop(&mut self) {
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: 0,
                uCallbackMessage: 0,
                hIcon: 0 as _,
                szTip: [0; 128],
                dwState: 0,
                dwStateMask: 0,
                szInfo: [0; 256],
                Anonymous: std::mem::zeroed(),
                szInfoTitle: [0; 64],
                dwInfoFlags: 0,
                guidItem: std::mem::zeroed(),
                hBalloonIcon: 0 as _,
            };
            Shell_NotifyIconW(NIM_DELETE, &nid);
            DestroyWindow(self.hwnd);

            if let Some(hicon) = *ICON_BN.lock().unwrap_or_else(|e| e.into_inner()) {
                DestroyIcon(hicon as _);
            }
            if let Some(hicon) = *ICON_EN.lock().unwrap_or_else(|e| e.into_inner()) {
                DestroyIcon(hicon as _);
            }
        }
    }
}

/// Opt into Windows 10/11 dark native popup menus via uxtheme.dll ordinals 135/136
/// (`SetPreferredAppMode(AllowDark)` + `FlushMenuThemes`). Falls back silently if unavailable.
unsafe fn enable_dark_menu_theme() {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let dll: Vec<u16> = "uxtheme.dll\0".encode_utf16().collect();
    let hmod = LoadLibraryW(dll.as_ptr());
    if hmod == 0 as _ {
        return;
    }
    type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemesFn = unsafe extern "system" fn();
    if let Some(p_mode) = GetProcAddress(hmod, 135usize as *const u8) {
        let f: SetPreferredAppModeFn = std::mem::transmute(p_mode);
        let _ = f(1); // AllowDark: follows Windows system light/dark mode
    }
    if let Some(p_flush) = GetProcAddress(hmod, 136usize as *const u8) {
        let f: FlushMenuThemesFn = std::mem::transmute(p_flush);
        f();
    }
}

unsafe fn create_topdown_argb_dib(
    hdc_ref: isize,
    size: i32,
) -> Option<(HBITMAP, *mut u32)> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(hdc_ref as _, &bmi, DIB_RGB_COLORS, &mut bits, 0 as _, 0);
    if hbmp == 0 as _ || bits.is_null() {
        return None;
    }
    Some((hbmp, bits as *mut u32))
}

unsafe fn create_badge_icon(
    text: &str,
    bg_color: u32,
    fg_color: u32,
    size: i32,
    is_bengali: bool,
) -> HICON {
    let hdc_screen = GetDC(0 as _);
    if hdc_screen == 0 as _ {
        return 0 as _;
    }
    let hdc_mem = CreateCompatibleDC(hdc_screen);
    if hdc_mem == 0 as _ {
        ReleaseDC(0 as _, hdc_screen);
        return 0 as _;
    }
    // 1. Render anti-aliased rounded squircle with real transparent corners via tiny_skia.
    let Some((hbm_color, color_ptr)) = create_topdown_argb_dib(hdc_screen as isize, size) else {
        DeleteDC(hdc_mem);
        ReleaseDC(0 as _, hdc_screen);
        return 0 as _;
    };
    let count = (size * size) as usize;
    let color_slice = std::slice::from_raw_parts_mut(color_ptr, count);
    color_slice.fill(0);

    let bytes =
        std::slice::from_raw_parts_mut(color_ptr as *mut u8, count * std::mem::size_of::<u32>());
    if let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(bytes, size as u32, size as u32) {
        let s = size as f32;
        let pad = (s * 0.04).max(0.5);
        let x0 = pad;
        let y0 = pad;
        let x1 = s - pad;
        let y1 = s - pad;
        let r = (s * 0.24).min((x1 - x0) * 0.5);
        let k = 0.552_284_8 * r;
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(x0 + r, y0);
        pb.line_to(x1 - r, y0);
        pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
        pb.line_to(x1, y1 - r);
        pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
        pb.line_to(x0 + r, y1);
        pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
        pb.line_to(x0, y0 + r);
        pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = tiny_skia::Paint::default();
            // tiny_skia RGBA slots mapped into GDI BGRA byte order.
            paint.set_color_rgba8(
                ((bg_color >> 16) & 0xFF) as u8,
                ((bg_color >> 8) & 0xFF) as u8,
                (bg_color & 0xFF) as u8,
                255,
            );
            paint.anti_alias = true;
            pm.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    // 2. Render glyph at 2x supersampled resolution on a black DIB with ANTIALIASED_QUALITY
    //    and 2x2 box-downsample for silky-smooth curves at 100%-125% DPI (zero RGB fringing).
    let ss = (size * 2).max(32);
    let ss_count = (ss * ss) as usize;
    if let Some((hbm_text, text_ptr)) = create_topdown_argb_dib(hdc_screen as isize, ss) {
        let text_slice = std::slice::from_raw_parts_mut(text_ptr, ss_count);
        text_slice.fill(0);
        let old_bmp = SelectObject(hdc_mem, hbm_text as _);
        SetBkMode(hdc_mem, TRANSPARENT as _);
        SetTextColor(hdc_mem, 0x00FFFFFF);

        let font_name: Vec<u16> = if is_bengali {
            "Nirmala UI\0".encode_utf16().collect()
        } else {
            "Segoe UI\0".encode_utf16().collect()
        };
        let font_size = if is_bengali {
            -((ss * 72) / 100).max(16)
        } else {
            -((ss * 58) / 100).max(14)
        };
        let font = CreateFontW(
            font_size,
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
            4, // ANTIALIASED_QUALITY (grayscale AA, zero RGB fringing on icons)
            0,
            font_name.as_ptr(),
        );
        let old_font = SelectObject(hdc_mem, font as _);
        let mut text_utf16: Vec<u16> = text.encode_utf16().collect();
        let mut draw_rect = RECT {
            left: 0,
            top: if is_bengali { -2 } else { 0 },
            right: ss,
            bottom: ss,
        };
        DrawTextW(
            hdc_mem,
            text_utf16.as_mut_ptr(),
            text_utf16.len() as i32,
            &mut draw_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        GdiFlush();
        SelectObject(hdc_mem, old_font);
        DeleteObject(font as _);
        SelectObject(hdc_mem, old_bmp);

        let fr = fg_color & 0xFF;
        let fg = (fg_color >> 8) & 0xFF;
        let fb = (fg_color >> 16) & 0xFF;
        for y in 0..size {
            let sy = (y * 2) as usize;
            let row0 = sy * ss as usize;
            let row1 = (sy + 1) * ss as usize;
            for x in 0..size {
                let sx = (x * 2) as usize;
                let g0 = text_slice[row0 + sx] & 0xFF;
                let g1 = text_slice[row0 + sx + 1] & 0xFF;
                let g2 = text_slice[row1 + sx] & 0xFF;
                let g3 = text_slice[row1 + sx + 1] & 0xFF;
                let ga = (g0 + g1 + g2 + g3) / 4;
                if ga == 0 {
                    continue;
                }
                let i = (y * size + x) as usize;
                let dst = color_slice[i];
                let da = (dst >> 24) & 0xFF;
                let dr = (dst >> 16) & 0xFF;
                let dg = (dst >> 8) & 0xFF;
                let db = dst & 0xFF;
                let inv = 255 - ga;
                let out_a = (ga + (da * inv) / 255).min(255);
                let out_r = ((fr * ga) / 255 + (dr * inv) / 255).min(255);
                let out_g = ((fg * ga) / 255 + (dg * inv) / 255).min(255);
                let out_b = ((fb * ga) / 255 + (db * inv) / 255).min(255);
                color_slice[i] = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
            }
        }
        DeleteObject(hbm_text as _);
    }

    DeleteDC(hdc_mem);
    ReleaseDC(0 as _, hdc_screen);

    // Windows uses the 32-bit DIB alpha channel when hbmMask is all zeros.
    let mask_pitch = ((size + 15) / 16) * 2;
    let mask_bytes = vec![0u8; (mask_pitch * size) as usize];
    let hbm_mask = CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as _);

    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&icon_info);

    DeleteObject(hbm_mask as _);
    DeleteObject(hbm_color as _);

    hicon
}

pub fn set_tray_visible(visible: bool) {
    let prev = TRAY_VISIBLE.swap(visible, Ordering::SeqCst);
    if prev == visible {
        return;
    }
    if let Ok(guard) = TRAY_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                PostMessageW(
                    hwnd_val as HWND,
                    WM_TRAY_VISIBILITY,
                    if visible { 1 } else { 0 },
                    0,
                );
            }
        }
    }
}

pub fn discover_available_layouts() -> Vec<String> {
    let cfg_mgr = lekhani_settings::ConfigManager::new();
    let mut layout_mgr = lekhani_settings::LayoutManager::new();
    layout_mgr.discover_layouts(
        lekhani_settings::ConfigManager::get_system_layout_dir(),
        cfg_mgr.get_user_layout_dir(),
    );
    let mut list = layout_mgr.get_layout_list();
    if list.is_empty() {
        list = lekhani_settings::LayoutManager::canonical_fallback_layouts();
    }
    list
}

pub fn remove_tray_icon() {
    if let Ok(guard) = TRAY_HWND.lock() {
        if let Some(hwnd_val) = *guard {
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd_val as HWND,
                    uID: 1,
                    uFlags: 0,
                    uCallbackMessage: 0,
                    hIcon: 0 as _,
                    szTip: [0; 128],
                    dwState: 0,
                    dwStateMask: 0,
                    szInfo: [0; 256],
                    Anonymous: std::mem::zeroed(),
                    szInfoTitle: [0; 64],
                    dwInfoFlags: 0,
                    guidItem: std::mem::zeroed(),
                    hBalloonIcon: 0 as _,
                };
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}

pub fn open_settings() {
    open_settings_tab(None);
}

unsafe fn bring_window_to_front(hwnd: HWND) {
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    } else {
        ShowWindow(hwnd, SW_SHOW);
    }
    let mut target_pid = 0u32;
    let target_tid = GetWindowThreadProcessId(hwnd, &mut target_pid);
    if target_pid != 0 {
        AllowSetForegroundWindow(target_pid);
    }
    let fg = GetForegroundWindow();
    let fg_tid = if fg != 0 as _ {
        GetWindowThreadProcessId(fg, std::ptr::null_mut())
    } else {
        0
    };
    let cur_tid = GetCurrentThreadId();
    let attached_fg =
        fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
    let attached_tgt = target_tid != 0
        && target_tid != cur_tid
        && target_tid != fg_tid
        && AttachThreadInput(cur_tid, target_tid, 1) != 0;

    BringWindowToTop(hwnd);
    if SetForegroundWindow(hwnd) == 0 {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        SetForegroundWindow(hwnd);
    }

    if attached_tgt {
        AttachThreadInput(cur_tid, target_tid, 0);
    }
    if attached_fg {
        AttachThreadInput(cur_tid, fg_tid, 0);
    }
}

pub fn open_settings_tab(tab: Option<&str>) {
    let title: Vec<u16> = "Lekhani Settings\0".encode_utf16().collect();
    unsafe {
        let existing = FindWindowW(std::ptr::null(), title.as_ptr());
        if existing != 0 as _ {
            lekhani_settings::write_settings_tab_request(tab);
            let mut pid = 0u32;
            GetWindowThreadProcessId(existing, &mut pid);
            if pid != 0 {
                AllowSetForegroundWindow(pid);
            }
            let ev_name: Vec<u16> = lekhani_settings::WINDOWS_SETTINGS_WAKE_EVENT
                .encode_utf16()
                .collect();
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
                CloseHandle(ev);
            }
            bring_window_to_front(existing);
            return;
        }
    }
    let mut cmd = if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let settings_exe = dir.join("lekhani-settings.exe");
            if settings_exe.exists() {
                std::process::Command::new(settings_exe)
            } else {
                std::process::Command::new("lekhani-settings")
            }
        } else {
            std::process::Command::new("lekhani-settings")
        }
    } else {
        std::process::Command::new("lekhani-settings")
    };
    if let Some(t) = tab {
        cmd.env("LEKHANI_TAB", t);
    } else {
        cmd.env_remove("LEKHANI_TAB");
    }
    if let Err(e) = cmd.spawn() {
        tracing::warn!("Failed to launch lekhani-settings: {e}");
    }
}

unsafe fn update_tray_tooltip(hwnd: HWND, active: bool, layout_name: &str) {
    let mode_str = if active {
        "বাংলা (Active)"
    } else {
        "English"
    };
    let tip = format!("Lekhani [{} - {}]\0", mode_str, layout_name);

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: 0 as _,
        szTip: [0; 128],
        dwState: 0,
        dwStateMask: 0,
        szInfo: [0; 256],
        Anonymous: std::mem::zeroed(),
        szInfoTitle: [0; 64],
        dwInfoFlags: 0,
        guidItem: std::mem::zeroed(),
        hBalloonIcon: 0 as _,
    };
    for (i, c) in tip.encode_utf16().enumerate() {
        if i < 127 {
            nid.szTip[i] = c;
        }
    }
    if TRAY_VISIBLE.load(Ordering::SeqCst) {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

unsafe fn switch_layout_from_tray(hwnd: HWND, new_layout: &str) {
    *ACTIVE_LAYOUT.lock().unwrap_or_else(|e| e.into_inner()) = new_layout.to_string();
    crate::win_hook::update_active_layout(new_layout);
    crate::win_hook::set_bengali_mode(true);

    // Save to user configuration
    let mut cfg_mgr = lekhani_settings::ConfigManager::new();
    cfg_mgr.config.general.active_layout = new_layout.to_string();
    cfg_mgr.save();

    update_tray_tooltip(hwnd, true, new_layout);
}

unsafe fn show_tray_menu(hwnd: HWND) {
    enable_dark_menu_theme();
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);

    let hmenu = CreatePopupMenu();
    let switch_topbar_label: Vec<u16> = "Switch to Floating Topbar\0".encode_utf16().collect();
    let toggle_label: Vec<u16> = if IS_BENGALI.load(Ordering::SeqCst) {
        "Switch to English (F12)\0".encode_utf16().collect()
    } else {
        "Switch to Bengali (F12)\0".encode_utf16().collect()
    };
    let viewer_label: Vec<u16> = "Layout Viewer...\0".encode_utf16().collect();
    let tools_label: Vec<u16> = "Tools && Conjuncts...\0".encode_utf16().collect();
    let settings_label: Vec<u16> = "Settings...\0".encode_utf16().collect();
    let exit_label: Vec<u16> = "Exit Lekhani\0".encode_utf16().collect();

    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_TRAY_SWITCH_TOPBAR,
        switch_topbar_label.as_ptr(),
    );
    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOGGLE, toggle_label.as_ptr());

    // Layout submenu (dynamically discovered)
    let hsub_layout = CreatePopupMenu();
    let cur_layout = ACTIVE_LAYOUT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let layouts = discover_available_layouts();
    *DISCOVERED_LAYOUTS.lock().unwrap_or_else(|e| e.into_inner()) = layouts.clone();

    for (idx, name) in layouts.iter().enumerate() {
        if ID_LAYOUT_BASE + idx > ID_LAYOUT_MAX {
            break;
        }
        let is_active = lekhani_settings::layouts_match(name, &cur_layout);
        let label: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        AppendMenuW(
            hsub_layout,
            MF_STRING | if is_active { MF_CHECKED } else { MF_UNCHECKED },
            ID_LAYOUT_BASE + idx,
            label.as_ptr(),
        );
    }

    let layout_sub_title: Vec<u16> = "Keyboard Layout (Ctrl+F12)\0".encode_utf16().collect();
    AppendMenuW(
        hmenu,
        MF_POPUP,
        hsub_layout as usize,
        layout_sub_title.as_ptr(),
    );

    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hmenu, MF_STRING, ID_TRAY_VIEWER, viewer_label.as_ptr());
    AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOOLS, tools_label.as_ptr());
    AppendMenuW(hmenu, MF_STRING, ID_TRAY_SETTINGS, settings_label.as_ptr());
    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(hmenu, MF_STRING, ID_TRAY_EXIT, exit_label.as_ptr());

    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        hmenu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, 0, 0, 0); // WM_NULL (mandatory per Win32 tray documentation)
    DestroyMenu(hmenu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_msg = WM_TASKBARCREATED.load(Ordering::Relaxed);
    if taskbar_msg != 0 && msg == taskbar_msg {
        if !TRAY_VISIBLE.load(Ordering::SeqCst) {
            return 0;
        }
        // Re-register tray icon if explorer restarted
        let is_bn = IS_BENGALI.load(Ordering::SeqCst);
        let cur_layout = ACTIVE_LAYOUT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let icon = if is_bn {
            ICON_BN
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unwrap_or(0) as HICON
        } else {
            ICON_EN
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unwrap_or(0) as HICON
        };
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: icon,
            szTip: [0; 128],
            dwState: 0,
            dwStateMask: 0,
            szInfo: [0; 256],
            Anonymous: std::mem::zeroed(),
            szInfoTitle: [0; 64],
            dwInfoFlags: 0,
            guidItem: std::mem::zeroed(),
            hBalloonIcon: 0 as _,
        };
        let tip = format!("Lekhani [{}]\0", cur_layout);
        for (i, c) in tip.encode_utf16().enumerate() {
            if i < 127 {
                nid.szTip[i] = c;
            }
        }
        Shell_NotifyIconW(NIM_ADD, &nid);
        return 0;
    }

    match msg {
        WM_TRAY_VISIBILITY => {
            let show = wparam != 0;
            let is_bn = IS_BENGALI.load(Ordering::SeqCst);
            let cur_layout = ACTIVE_LAYOUT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let icon = if is_bn {
                ICON_BN
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .unwrap_or(0) as HICON
            } else {
                ICON_EN
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .unwrap_or(0) as HICON
            };
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: icon,
                szTip: [0; 128],
                dwState: 0,
                dwStateMask: 0,
                szInfo: [0; 256],
                Anonymous: std::mem::zeroed(),
                szInfoTitle: [0; 64],
                dwInfoFlags: 0,
                guidItem: std::mem::zeroed(),
                hBalloonIcon: 0 as _,
            };
            let mode_str = if is_bn {
                "বাংলা (Active)"
            } else {
                "English"
            };
            let tip = format!("Lekhani [{} - {}]\0", mode_str, cur_layout);
            for (i, c) in tip.encode_utf16().enumerate() {
                if i < 127 {
                    nid.szTip[i] = c;
                }
            }
            if show {
                Shell_NotifyIconW(NIM_ADD, &nid);
            } else {
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            0
        }
        WM_TRAYICON => {
            let event = (lparam as u32) & 0xFFFF;
            if event == WM_RBUTTONUP || event == 0x007B || event == WM_LBUTTONUP {
                show_tray_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                open_settings();
            }
            0
        }
        WM_COMMAND => {
            let id = wparam;
            match id {
                ID_TRAY_SWITCH_TOPBAR => {
                    crate::switch_windows_indicator_mode(
                        lekhani_settings::WindowsIndicatorMode::Topbar,
                    );
                }
                ID_TRAY_TOGGLE => {
                    crate::win_hook::toggle_bengali_mode();
                }
                id if (ID_LAYOUT_BASE..=ID_LAYOUT_MAX).contains(&id) => {
                    let idx = id - ID_LAYOUT_BASE;
                    let selected = DISCOVERED_LAYOUTS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(idx)
                        .cloned();
                    if let Some(name) = selected {
                        switch_layout_from_tray(hwnd, &name);
                    }
                }
                ID_TRAY_VIEWER => {
                    open_settings_tab(Some("viewer"));
                }
                ID_TRAY_TOOLS => {
                    open_settings_tab(Some("tools"));
                }
                ID_TRAY_SETTINGS => {
                    open_settings();
                }
                ID_TRAY_EXIT => {
                    crate::request_windows_exit();
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn spawn_windows_tray(
    active_layout: String,
    initial_visible: bool,
) -> Option<Arc<WindowsTray>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let initial_layout = active_layout.clone();

    std::thread::spawn(move || {
        let tray_opt = WindowsTray::new(initial_layout, initial_visible);
        if let Some(tray) = tray_opt {
            let tray_arc = Arc::new(tray);
            let _ = tx.send(Some(Arc::clone(&tray_arc)));

            let mut msg: MSG = unsafe { std::mem::zeroed() };
            unsafe {
                while GetMessageW(&mut msg, 0 as _, 0, 0) > 0 {
                    DispatchMessageW(&msg);
                }
            }
            drop(tray_arc);
        } else {
            let _ = tx.send(None);
        }
    });

    rx.recv().ok().flatten()
}
