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
    GUID_TFCAT_TIP_KEYBOARD, LANGID_BENGALI_BD,
};

const CLSID_PATH_HKCR: &str = "CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
const INPROC_PATH_HKCR: &str = "CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";
const CLSID_PATH_HKCU: &str = "Software\\Classes\\CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}";
const INPROC_PATH_HKCU: &str =
    "Software\\Classes\\CLSID\\{7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25}\\InprocServer32";

pub unsafe fn register_server(hmodule: *mut c_void) -> HRESULT {
    let mut module_path = [0u16; 1024];
    let len = GetModuleFileNameW(hmodule as _, module_path.as_mut_ptr(), 1024);
    if len == 0 {
        return E_FAIL;
    }
    let dll_path = String::from_utf16_lossy(&module_path[..len as usize]);
    let desc = "Lekhani Bengali Text Input Processor";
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
    let profile_desc: Vec<u16> = "Lekhani Bengali\0".encode_utf16().collect();
    let icon_path: Vec<u16> = module_path[..len as usize].to_vec();
    let mut profiles: *mut c_void = ptr::null_mut();
    let hr_prof = CoCreateInstance(
        &CLSID_TF_InputProcessorProfiles,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITFINPUTPROCESSORPROFILES,
        &mut profiles,
    );
    if hr_prof == S_OK && !profiles.is_null() {
        let vtbl = *(profiles as *const *const ITfInputProcessorProfilesVtbl);
        let _ = ((*vtbl).Register)(profiles, &CLSID_LEKHANI_TIP);
        let _ = ((*vtbl).AddLanguageProfile)(
            profiles,
            &CLSID_LEKHANI_TIP,
            LANGID_BENGALI_BD,
            &GUID_LEKHANI_PROFILE,
            profile_desc.as_ptr(),
            (profile_desc.len() - 1) as u32,
            icon_path.as_ptr(),
            icon_path.len() as u32,
            0,
        );
        let _ = ((*vtbl).EnableLanguageProfile)(
            profiles,
            &CLSID_LEKHANI_TIP,
            LANGID_BENGALI_BD,
            &GUID_LEKHANI_PROFILE,
            1,
        );
        let _ = ((*vtbl).EnableLanguageProfileByDefault)(
            profiles,
            &CLSID_LEKHANI_TIP,
            LANGID_BENGALI_BD,
            &GUID_LEKHANI_PROFILE,
            1,
        );
        ((*vtbl).parent.Release)(profiles);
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
            let _ =
                ((*vtbl).RegisterCategory)(cat_mgr, &CLSID_LEKHANI_TIP, cat, &CLSID_LEKHANI_TIP);
        }
        ((*vtbl).parent.Release)(cat_mgr);
    }

    if did_init {
        CoUninitialize();
    }

    tracing::info!("Registered Lekhani TSF InprocServer32 & Language Profile in Windows Registry");
    S_OK
}

pub unsafe fn unregister_server() -> HRESULT {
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
        let _ = ((*vtbl).RemoveLanguageProfile)(
            profiles,
            &CLSID_LEKHANI_TIP,
            LANGID_BENGALI_BD,
            &GUID_LEKHANI_PROFILE,
        );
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
