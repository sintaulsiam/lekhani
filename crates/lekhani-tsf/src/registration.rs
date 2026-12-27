//! COM & Windows Text Services Framework (TSF) Registration Helper

#![cfg(windows)]

use std::ffi::c_void;
use std::ptr;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteKeyW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT,
    HKEY_CURRENT_USER, REG_SZ,
};

use crate::com::*;
use crate::guid::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, CLSID_LEKHANI_TIP, GUID_LEKHANI_PROFILE,
    GUID_TFCAT_TIP_KEYBOARD, LANGID_BENGALI_BD, LANGID_BENGALI_IN, LEKHANI_PROFILE_DESC,
    LEKHANI_TIP_DESC,
};

#[cfg(not(debug_assertions))]
const CLSID_PATH_HKCR: &str = "CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
#[cfg(debug_assertions)]
const CLSID_PATH_HKCR: &str = "CLSID\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}";

#[cfg(not(debug_assertions))]
const INPROC_PATH_HKCR: &str = "CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";
#[cfg(debug_assertions)]
const INPROC_PATH_HKCR: &str = "CLSID\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";

#[cfg(not(debug_assertions))]
const CLSID_PATH_HKCU: &str = "Software\\Classes\\CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
#[cfg(debug_assertions)]
const CLSID_PATH_HKCU: &str = "Software\\Classes\\CLSID\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}";

#[cfg(not(debug_assertions))]
const INPROC_PATH_HKCU: &str =
    "Software\\Classes\\CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";
#[cfg(debug_assertions)]
const INPROC_PATH_HKCU: &str =
    "Software\\Classes\\CLSID\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";

#[cfg(not(debug_assertions))]
const CTF_TIP_SUBKEY: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
#[cfg(debug_assertions)]
const CTF_TIP_SUBKEY: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}";

#[cfg(not(debug_assertions))]
const CTF_LANG_PROFILE_ROOT: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile";
#[cfg(debug_assertions)]
const CTF_LANG_PROFILE_ROOT: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile";

#[cfg(not(debug_assertions))]
const CTF_LANG_SUBKEY_BD: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000845";
#[cfg(debug_assertions)]
const CTF_LANG_SUBKEY_BD: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000845";

#[cfg(not(debug_assertions))]
const CTF_LANG_SUBKEY_IN: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000445";
#[cfg(debug_assertions)]
const CTF_LANG_SUBKEY_IN: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000445";

#[cfg(not(debug_assertions))]
const CTF_PROFILE_SUBKEY: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000845\\{9B24D980-A4D2-475C-9A81-A6B4628DF801}";
#[cfg(debug_assertions)]
const CTF_PROFILE_SUBKEY: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000845\\{9B24D981-A4D2-475C-9A81-A6B4628DF801}";

#[cfg(not(debug_assertions))]
const CTF_PROFILE_SUBKEY_IN: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000445\\{9B24D980-A4D2-475C-9A81-A6B4628DF801}";
#[cfg(debug_assertions)]
const CTF_PROFILE_SUBKEY_IN: &str =
    "SOFTWARE\\Microsoft\\CTF\\TIP\\{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}\\LanguageProfile\\0x00000445\\{9B24D981-A4D2-475C-9A81-A6B4628DF801}";

#[cfg(not(debug_assertions))]
const TIP_LAYOUT_ID: &str =
    "0845:{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}{9B24D980-A4D2-475C-9A81-A6B4628DF801}\0";
#[cfg(debug_assertions)]
const TIP_LAYOUT_ID: &str =
    "0845:{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}{9B24D981-A4D2-475C-9A81-A6B4628DF801}\0";

#[cfg(not(debug_assertions))]
const TIP_LAYOUT_ID_IN: &str =
    "0445:{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}{9B24D980-A4D2-475C-9A81-A6B4628DF801}\0";
#[cfg(debug_assertions)]
const TIP_LAYOUT_ID_IN: &str =
    "0445:{7C149B91-D82A-4D7F-8BC2-D9A3E4E81A25}{9B24D981-A4D2-475C-9A81-A6B4628DF801}\0";

pub unsafe fn register_server(hmodule: *mut c_void) -> HRESULT {
    let mut module_path = [0u16; 1024];
    let len = GetModuleFileNameW(hmodule as _, module_path.as_mut_ptr(), 1024);
    if len == 0 {
        return E_FAIL;
    }
    let dll_path = String::from_utf16_lossy(&module_path[..len as usize]);
    let desc = LEKHANI_TIP_DESC;
    let threading = "Apartment";

    // Register COM InprocServer32 under HKCR if elevated, else fall back to per-user HKCU\Software\Classes.
    let clsid_ok = (create_reg_key_value(HKEY_CLASSES_ROOT, CLSID_PATH_HKCR, "", desc)
        && create_reg_key_value(HKEY_CLASSES_ROOT, INPROC_PATH_HKCR, "", &dll_path)
        && create_reg_key_value(
            HKEY_CLASSES_ROOT,
            INPROC_PATH_HKCR,
            "ThreadingModel",
            threading,
        ))
        || (create_reg_key_value(HKEY_CURRENT_USER, CLSID_PATH_HKCU, "", desc)
            && create_reg_key_value(HKEY_CURRENT_USER, INPROC_PATH_HKCU, "", &dll_path)
            && create_reg_key_value(
                HKEY_CURRENT_USER,
                INPROC_PATH_HKCU,
                "ThreadingModel",
                threading,
            ));

    if !clsid_ok {
        return E_FAIL;
    }

    let did_init = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;

    // Register TSF Language Profile (visible in Win+Space & Language Bar)
    let profile_desc: Vec<u16> = format!("{LEKHANI_PROFILE_DESC}\0").encode_utf16().collect();
    let mut icon_path: Vec<u16> = module_path[..len as usize].to_vec();
    icon_path.push(0);
    let mut profiles: *mut c_void = ptr::null_mut();
    let hr_prof = CoCreateInstance(
        &CLSID_TF_InputProcessorProfiles,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITFINPUTPROCESSORPROFILES,
        &mut profiles,
    );
    let mut tsf_hr = hr_prof;
    if hr_prof == S_OK && !profiles.is_null() {
        let vtbl = *(profiles as *const *const ITfInputProcessorProfilesVtbl);
        let hr_reg = ((*vtbl).Register)(profiles, &CLSID_LEKHANI_TIP);
        let mut hr_add = S_OK;
        for lang_id in [LANGID_BENGALI_BD, LANGID_BENGALI_IN] {
            let hr_lang = ((*vtbl).AddLanguageProfile)(
                profiles,
                &CLSID_LEKHANI_TIP,
                lang_id,
                &GUID_LEKHANI_PROFILE,
                profile_desc.as_ptr(),
                (profile_desc.len() - 1) as u32,
                icon_path.as_ptr(),
                (icon_path.len() - 1) as u32,
                0,
            );
            if lang_id == LANGID_BENGALI_BD && hr_lang < 0 {
                hr_add = hr_lang;
            }
            let _ = ((*vtbl).EnableLanguageProfile)(
                profiles,
                &CLSID_LEKHANI_TIP,
                lang_id,
                &GUID_LEKHANI_PROFILE,
                1,
            );
            let _ = ((*vtbl).EnableLanguageProfileByDefault)(
                profiles,
                &CLSID_LEKHANI_TIP,
                lang_id,
                &GUID_LEKHANI_PROFILE,
                1,
            );
        }
        ((*vtbl).parent.Release)(profiles);
        if hr_reg < 0 {
            tsf_hr = hr_reg;
        } else if hr_add < 0 {
            tsf_hr = hr_add;
        }
    }

    // Register TSF Keyboard & Immersive / UWP Capabilities
    let mut cat_mgr: *mut c_void = ptr::null_mut();
    let hr_cat = CoCreateInstance(
        &CLSID_TF_CategoryMgr,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITFCATEGORYMGR,
        &mut cat_mgr,
    );
    if hr_cat == S_OK && !cat_mgr.is_null() {
        let vtbl = *(cat_mgr as *const *const ITfCategoryMgrVtbl);
        let cats: [&GUID; 4] = [
            &GUID_TFCAT_TIP_KEYBOARD,
            &GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
            &GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
            &GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
        ];
        for cat in cats {
            let hr_c =
                ((*vtbl).RegisterCategory)(cat_mgr, &CLSID_LEKHANI_TIP, cat, &CLSID_LEKHANI_TIP);
            if hr_c < 0 && tsf_hr >= 0 {
                tsf_hr = hr_c;
            }
        }
        ((*vtbl).parent.Release)(cat_mgr);
    } else if hr_cat < 0 && tsf_hr >= 0 {
        tsf_hr = hr_cat;
    }

    if tsf_hr < 0 {
        if did_init {
            CoUninitialize();
        }
        tracing::error!("Failed to register Lekhani TSF profile/categories (HRESULT=0x{tsf_hr:08X}) — run installer as Administrator");
        return tsf_hr;
    }

    // Clear any stale per-user Enable=0 override and persist into Windows' User Language List
    // so the taskbar language picker stays visible across reboots.
    let _ = create_reg_key_dword(HKEY_CURRENT_USER, CTF_PROFILE_SUBKEY, "Enable", 1);
    let _ = create_reg_key_dword(HKEY_CURRENT_USER, CTF_PROFILE_SUBKEY_IN, "Enable", 1);
    call_install_layout_or_tip(TIP_LAYOUT_ID, false);
    call_install_layout_or_tip(TIP_LAYOUT_ID_IN, false);

    if did_init {
        CoUninitialize();
    }

    tracing::info!("Registered Lekhani TSF InprocServer32 & Language Profile in Windows Registry");
    S_OK
}

pub unsafe fn unregister_server() -> HRESULT {
    call_install_layout_or_tip(TIP_LAYOUT_ID, true);
    call_install_layout_or_tip(TIP_LAYOUT_ID_IN, true);
    let did_init = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;

    let mut cat_mgr: *mut c_void = ptr::null_mut();
    if CoCreateInstance(
        &CLSID_TF_CategoryMgr,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITFCATEGORYMGR,
        &mut cat_mgr,
    ) == S_OK
        && !cat_mgr.is_null()
    {
        let vtbl = *(cat_mgr as *const *const ITfCategoryMgrVtbl);
        let cats: [&GUID; 4] = [
            &GUID_TFCAT_TIP_KEYBOARD,
            &GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
            &GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
            &GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
        ];
        for cat in cats {
            let _ =
                ((*vtbl).UnregisterCategory)(cat_mgr, &CLSID_LEKHANI_TIP, cat, &CLSID_LEKHANI_TIP);
        }
        ((*vtbl).parent.Release)(cat_mgr);
    }

    let mut profiles: *mut c_void = ptr::null_mut();
    if CoCreateInstance(
        &CLSID_TF_InputProcessorProfiles,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITFINPUTPROCESSORPROFILES,
        &mut profiles,
    ) == S_OK
        && !profiles.is_null()
    {
        let vtbl = *(profiles as *const *const ITfInputProcessorProfilesVtbl);
        for lang_id in [LANGID_BENGALI_BD, LANGID_BENGALI_IN] {
            let _ = ((*vtbl).RemoveLanguageProfile)(
                profiles,
                &CLSID_LEKHANI_TIP,
                lang_id,
                &GUID_LEKHANI_PROFILE,
            );
        }
        let _ = ((*vtbl).Unregister)(profiles, &CLSID_LEKHANI_TIP);
        ((*vtbl).parent.Release)(profiles);
    }

    if did_init {
        CoUninitialize();
    }

    for (root, subkey) in [
        (HKEY_CLASSES_ROOT, INPROC_PATH_HKCR),
        (HKEY_CLASSES_ROOT, CLSID_PATH_HKCR),
        (HKEY_CURRENT_USER, INPROC_PATH_HKCU),
        (HKEY_CURRENT_USER, CLSID_PATH_HKCU),
        (HKEY_CURRENT_USER, CTF_PROFILE_SUBKEY),
        (HKEY_CURRENT_USER, CTF_LANG_SUBKEY_BD),
        (HKEY_CURRENT_USER, CTF_PROFILE_SUBKEY_IN),
        (HKEY_CURRENT_USER, CTF_LANG_SUBKEY_IN),
        (HKEY_CURRENT_USER, CTF_LANG_PROFILE_ROOT),
        (HKEY_CURRENT_USER, CTF_TIP_SUBKEY),
    ] {
        let subkey_utf16: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
        let _ = RegDeleteKeyW(root, subkey_utf16.as_ptr());
    }

    tracing::info!("Unregistered Lekhani TSF from Windows Registry");
    S_OK
}

unsafe fn create_reg_key_value(root: HKEY, subkey: &str, value_name: &str, data: &str) -> bool {
    let subkey_utf16: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let val_name_utf16: Vec<u16> = if value_name.is_empty() {
        vec![0]
    } else {
        format!("{value_name}\0").encode_utf16().collect()
    };
    let data_utf16: Vec<u16> = format!("{data}\0").encode_utf16().collect();

    let mut hkey: HKEY = ptr::null_mut();
    if RegCreateKeyW(root, subkey_utf16.as_ptr(), &mut hkey) != ERROR_SUCCESS {
        return false;
    }

    let res = RegSetValueExW(
        hkey,
        if value_name.is_empty() {
            ptr::null()
        } else {
            val_name_utf16.as_ptr()
        },
        0,
        REG_SZ,
        data_utf16.as_ptr() as *const u8,
        (data_utf16.len() * 2) as u32,
    );
    RegCloseKey(hkey);
    res == ERROR_SUCCESS
}

unsafe fn create_reg_key_dword(root: HKEY, subkey: &str, value_name: &str, data: u32) -> bool {
    use windows_sys::Win32::System::Registry::REG_DWORD;
    let subkey_utf16: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let val_name_utf16: Vec<u16> = format!("{value_name}\0").encode_utf16().collect();
    let mut hkey: HKEY = ptr::null_mut();
    if RegCreateKeyW(root, subkey_utf16.as_ptr(), &mut hkey) != ERROR_SUCCESS {
        return false;
    }
    let res = RegSetValueExW(
        hkey,
        val_name_utf16.as_ptr(),
        0,
        REG_DWORD,
        (&data as *const u32) as *const u8,
        std::mem::size_of::<u32>() as u32,
    );
    RegCloseKey(hkey);
    res == ERROR_SUCCESS
}

unsafe fn call_install_layout_or_tip(tip_layout_id: &str, uninstall: bool) {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    const ILOT_UNINSTALL: u32 = 0x0000_0001;
    let lib_name: Vec<u16> = "input.dll\0".encode_utf16().collect();
    let lib = LoadLibraryW(lib_name.as_ptr());
    if lib.is_null() {
        return;
    }
    if let Some(proc_ptr) = GetProcAddress(lib, c"InstallLayoutOrTip".as_ptr() as *const u8) {
        type InstallLayoutOrTipFn = unsafe extern "system" fn(*const u16, u32) -> i32;
        let func: InstallLayoutOrTipFn = std::mem::transmute(proc_ptr);
        let tip_id: Vec<u16> = tip_layout_id.encode_utf16().collect();
        let flags = if uninstall { ILOT_UNINSTALL } else { 0 };
        let _ = func(tip_id.as_ptr(), flags);
    }
    FreeLibrary(lib);
}
