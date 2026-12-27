//! Text Services Framework (TSF) COM Interface Vtables and Definitions

#![cfg(windows)]
#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::HKL;

pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_FAIL: HRESULT = 0x80004005_u32 as i32;
pub const E_NOINTERFACE: HRESULT = 0x80004002_u32 as i32;
pub const E_POINTER: HRESULT = 0x80004003_u32 as i32;
pub const E_INVALIDARG: HRESULT = 0x80070057_u32 as i32;
pub const CLASS_E_NOAGGREGATION: HRESULT = 0x80040110_u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x80040111_u32 as i32;
pub const TF_E_SYNCHRONOUS: HRESULT = 0x80040208_u32 as i32;

// Standard COM IIDs
pub const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
pub const IID_ICLASSFACTORY: GUID = GUID::from_u128(0x00000001_0000_0000_c000_000000000046);

// TSF Interface IIDs (verified against windows-0.52.0 Win32::UI::TextServices)
pub const IID_ITFTEXTINPUTPROCESSOR: GUID = GUID::from_u128(0xaa80e7f7_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFTEXTINPUTPROCESSOREX: GUID =
    GUID::from_u128(0x6e4e2102_f9cd_433d_b496_303ce03a6507);
pub const IID_ITFKEYEVENTSINK: GUID = GUID::from_u128(0xaa80e7f5_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFCOMPOSITIONSINK: GUID = GUID::from_u128(0xa781718c_579a_4b15_a280_32b8577acc5e);
pub const IID_ITFTHREADMGREVENTSINK: GUID = GUID::from_u128(0xaa80e80e_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFTHREADMGR: GUID = GUID::from_u128(0xaa80e801_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFKEYSTROKEMGR: GUID = GUID::from_u128(0xaa80e7f0_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFCONTEXT: GUID = GUID::from_u128(0xaa80e7fd_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFCONTEXTVIEW: GUID = GUID::from_u128(0x2433bf8e_0f9b_435c_ba2c_180611978c30);
pub const IID_ITFSOURCE: GUID = GUID::from_u128(0x4ea48a35_60ae_446f_8fd6_e6a8d82459f7);
pub const IID_ITFTEXTLAYOUTSINK: GUID = GUID::from_u128(0x2af2d06a_dd5b_4927_a0b4_54f19c91fade);
pub const IID_ITFEDITSESSION: GUID = GUID::from_u128(0xaa80e803_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFRANGE: GUID = GUID::from_u128(0xaa80e7ff_2021_11d2_93e0_0060b067b86e);
pub const IID_ITFCOMPOSITION: GUID = GUID::from_u128(0x20168d64_5a8f_4a5a_b7bd_cfa29f4d0fd9);
pub const IID_ITFCONTEXTCOMPOSITION: GUID = GUID::from_u128(0xd40c8aae_ac92_4fc7_9a11_0ee0e23aa39b);
pub const IID_ITFINSERTATSELECTION: GUID = GUID::from_u128(0x55ce16ba_3014_41c1_9ceb_fade1446ac6c);
pub const IID_ITFINPUTPROCESSORPROFILES: GUID =
    GUID::from_u128(0x1f02b6c5_7842_4ee6_8a0b_9a24183a95ca);
pub const IID_ITFCATEGORYMGR: GUID = GUID::from_u128(0xc3acefb5_f69d_4905_938f_fcadcf4be830);
pub const IID_ITFINPUTPROCESSORPROFILEMGR: GUID =
    GUID::from_u128(0x71c6e74c_0f28_11d8_a82a_00065b84435c);
pub const IID_ITFCOMPARTMENTMGR: GUID = GUID::from_u128(0x7dcf57ac_18ad_438b_824d_979bffb74b7c);
pub const IID_ITFINPUTSCOPE: GUID = GUID::from_u128(0xfde1eaee_6924_4cdf_91e7_da38cff5559d);

// TSF Compartment & Property GUIDs (verified against windows-sys 0.59 / windows 0.52)
pub const GUID_COMPARTMENT_KEYBOARD_DISABLED: GUID =
    GUID::from_u128(0x71a5b253_1951_466b_9fbc_9c8808fa84f2);
pub const GUID_COMPARTMENT_EMPTYCONTEXT: GUID =
    GUID::from_u128(0xd7487dbf_804e_41c5_894d_ad96fd4eea13);
pub const GUID_PROP_INPUTSCOPE: GUID = GUID::from_u128(0x1713dd5a_68e7_4a5b_9af6_592a595c778d);

// TSF Status & InputScope constants (verified against windows-sys 0.59)
pub const TS_SD_READONLY: u32 = 1;
pub const IS_URL: i32 = 1;
pub const IS_EMAIL_SMTPEMAILADDRESS: i32 = 5;
pub const IS_PASSWORD: i32 = 31;
pub const IS_PRIVATE: i32 = 61;
pub const IS_NUMERIC_PIN: i32 = 64;
pub const IS_ALPHANUMERIC_PIN: i32 = 65;

// TSF Capability Category GUIDs
pub const GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT: GUID =
    GUID::from_u128(0x13a016df_560b_46cd_947a_4c3af1e0e35d);
pub const GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT: GUID =
    GUID::from_u128(0x25504fb4_7bab_4bc1_9c69_cf81890f0ef5);
pub const GUID_TFCAT_TIPCAP_UIELEMENTENABLED: GUID =
    GUID::from_u128(0x49d2f9cf_1f5e_11d7_a6d3_00065b84435c);

pub type TfClientId = u32;
pub type TfEditCookie = u32;

#[repr(C)]
pub struct IUnknownVtbl {
    pub QueryInterface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    pub Release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
pub struct IClassFactoryVtbl {
    pub parent: IUnknownVtbl,
    pub CreateInstance: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT,
    pub LockServer: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
}

#[repr(C)]
pub struct ITfTextInputProcessorVtbl {
    pub parent: IUnknownVtbl,
    pub Activate: unsafe extern "system" fn(*mut c_void, *mut c_void, TfClientId) -> HRESULT,
    pub Deactivate: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfTextInputProcessorExVtbl {
    pub parent: ITfTextInputProcessorVtbl,
    pub ActivateEx: unsafe extern "system" fn(*mut c_void, *mut c_void, TfClientId, u32) -> HRESULT,
}

#[repr(C)]
pub struct ITfKeyEventSinkVtbl {
    pub parent: IUnknownVtbl,
    pub OnSetFocus: unsafe extern "system" fn(*mut c_void, BOOL) -> HRESULT,
    pub OnTestKeyDown:
        unsafe extern "system" fn(*mut c_void, *mut c_void, WPARAM, LPARAM, *mut BOOL) -> HRESULT,
    pub OnTestKeyUp:
        unsafe extern "system" fn(*mut c_void, *mut c_void, WPARAM, LPARAM, *mut BOOL) -> HRESULT,
    pub OnKeyDown:
        unsafe extern "system" fn(*mut c_void, *mut c_void, WPARAM, LPARAM, *mut BOOL) -> HRESULT,
    pub OnKeyUp:
        unsafe extern "system" fn(*mut c_void, *mut c_void, WPARAM, LPARAM, *mut BOOL) -> HRESULT,
    pub OnPreservedKey:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut BOOL) -> HRESULT,
}

#[repr(C)]
pub struct ITfCompositionSinkVtbl {
    pub parent: IUnknownVtbl,
    pub OnCompositionTerminated:
        unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfTextLayoutSinkVtbl {
    pub parent: IUnknownVtbl,
    pub OnLayoutChange:
        unsafe extern "system" fn(*mut c_void, *mut c_void, i32, *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfSourceVtbl {
    pub parent: IUnknownVtbl,
    pub AdviseSink:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut c_void, *mut u32) -> HRESULT,
    pub UnadviseSink: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
}

#[repr(C)]
pub struct ITfKeystrokeMgrVtbl {
    pub parent: IUnknownVtbl,
    pub AdviseKeyEventSink:
        unsafe extern "system" fn(*mut c_void, TfClientId, *mut c_void, BOOL) -> HRESULT,
    pub UnadviseKeyEventSink: unsafe extern "system" fn(*mut c_void, TfClientId) -> HRESULT,
    pub GetForeground: usize,
    pub TestKeyDown: usize,
    pub TestKeyUp: usize,
    pub KeyDown: usize,
    pub KeyUp: usize,
    pub GetPreservedKey: usize,
    pub IsPreservedKey: usize,
    pub PreserveKey: usize,
    pub UnpreserveKey: usize,
    pub SetPreservedKeyDescription: usize,
    pub GetPreservedKeyDescription: usize,
    pub SimulatePreservedKey: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TF_SELECTIONSTYLE {
    pub ase: i32,
    pub fInterimChar: BOOL,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TF_SELECTION {
    pub range: *mut c_void,
    pub style: TF_SELECTIONSTYLE,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TS_STATUS {
    pub dwDynamicFlags: u32,
    pub dwStaticFlags: u32,
}

#[repr(C)]
pub struct ITfContextVtbl {
    pub parent: IUnknownVtbl,
    pub RequestEditSession: unsafe extern "system" fn(
        *mut c_void,
        TfClientId,
        *mut c_void,
        u32,
        *mut HRESULT,
    ) -> HRESULT,
    pub InWriteSession: unsafe extern "system" fn(*mut c_void, TfClientId, *mut BOOL) -> HRESULT,
    pub GetSelection: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        u32,
        u32,
        *mut TF_SELECTION,
        *mut u32,
    ) -> HRESULT,
    pub SetSelection:
        unsafe extern "system" fn(*mut c_void, TfEditCookie, u32, *const TF_SELECTION) -> HRESULT,
    pub GetStart: unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut *mut c_void) -> HRESULT,
    pub GetEnd: unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut *mut c_void) -> HRESULT,
    pub GetActiveView: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    pub EnumViews: usize,
    pub GetStatus: unsafe extern "system" fn(*mut c_void, *mut TS_STATUS) -> HRESULT,
    pub GetProperty:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfReadOnlyPropertyVtbl {
    pub parent: IUnknownVtbl,
    pub GetType: usize,
    pub EnumRanges: usize,
    pub GetValue: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        *mut c_void,
        *mut TsfVariant,
    ) -> HRESULT,
    pub GetContext: usize,
}

#[repr(C)]
pub struct ITfInputScopeVtbl {
    pub parent: IUnknownVtbl,
    pub GetInputScopes: unsafe extern "system" fn(*mut c_void, *mut *mut i32, *mut u32) -> HRESULT,
}

#[repr(C)]
pub struct ITfContextViewVtbl {
    pub parent: IUnknownVtbl,
    pub GetRangeFromPoint:
        unsafe extern "system" fn(*mut c_void, u32, *const POINT, u32, *mut *mut c_void) -> HRESULT,
    pub GetTextExt:
        unsafe extern "system" fn(*mut c_void, u32, *mut c_void, *mut RECT, *mut BOOL) -> HRESULT,
    pub GetScreenExt: unsafe extern "system" fn(*mut c_void, *mut RECT) -> HRESULT,
    pub GetWnd: unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT,
}

#[repr(C)]
pub struct ITfContextCompositionVtbl {
    pub parent: IUnknownVtbl,
    pub StartComposition: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
    ) -> HRESULT,
    pub EnumCompositions: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    pub FindComposition: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        *mut c_void,
        *mut *mut c_void,
    ) -> HRESULT,
    pub TakeOwnership: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
pub struct ITfCompositionVtbl {
    pub parent: IUnknownVtbl,
    pub GetRange: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    pub ShiftStart: unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut c_void) -> HRESULT,
    pub ShiftEnd: unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut c_void) -> HRESULT,
    pub EndComposition: unsafe extern "system" fn(*mut c_void, TfEditCookie) -> HRESULT,
}

#[repr(C)]
pub struct ITfRangeVtbl {
    pub parent: IUnknownVtbl,
    pub GetText: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        u32,
        *mut u16,
        u32,
        *mut u32,
    ) -> HRESULT,
    pub SetText:
        unsafe extern "system" fn(*mut c_void, TfEditCookie, u32, *const u16, i32) -> HRESULT,
    pub GetFormattedText: usize,
    pub GetEmbedded: usize,
    pub InsertEmbedded: usize,
    pub ShiftStart: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        i32,
        *mut i32,
        *const c_void,
    ) -> HRESULT,
    pub ShiftEnd: usize,
    pub ShiftStartToRange: usize,
    pub ShiftEndToRange: usize,
    pub ShiftStartRegion: usize,
    pub ShiftEndRegion: usize,
    pub IsEmpty: unsafe extern "system" fn(*mut c_void, TfEditCookie, *mut BOOL) -> HRESULT,
    pub Collapse: unsafe extern "system" fn(*mut c_void, TfEditCookie, i32) -> HRESULT,
}

#[repr(C)]
pub struct ITfEditSessionVtbl {
    pub parent: IUnknownVtbl,
    pub DoEditSession: unsafe extern "system" fn(*mut c_void, TfEditCookie) -> HRESULT,
}

#[repr(C)]
pub struct ITfInsertAtSelectionVtbl {
    pub parent: IUnknownVtbl,
    pub InsertTextAtSelection: unsafe extern "system" fn(
        *mut c_void,
        TfEditCookie,
        u32,
        *const u16,
        i32,
        *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
pub struct ITfInputProcessorProfilesVtbl {
    pub parent: IUnknownVtbl,
    pub Register: unsafe extern "system" fn(*mut c_void, *const GUID) -> HRESULT,
    pub Unregister: unsafe extern "system" fn(*mut c_void, *const GUID) -> HRESULT,
    pub AddLanguageProfile: unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        u16,
        *const GUID,
        *const u16,
        u32,
        *const u16,
        u32,
        u32,
    ) -> HRESULT,
    pub RemoveLanguageProfile:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID) -> HRESULT,
    pub EnumInputProcessorInfo: usize,
    pub GetDefaultLanguageProfile: usize,
    pub SetDefaultLanguageProfile: usize,
    pub ActivateLanguageProfile:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID) -> HRESULT,
    pub GetActiveLanguageProfile: usize,
    pub GetLanguageProfileDescription: usize,
    pub GetCurrentLanguage: usize,
    pub ChangeCurrentLanguage: usize,
    pub GetLanguageList: usize,
    pub EnumLanguageProfiles: usize,
    pub EnableLanguageProfile:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID, BOOL) -> HRESULT,
    pub IsEnabledLanguageProfile:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID, *mut BOOL) -> HRESULT,
    pub EnableLanguageProfileByDefault:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID, BOOL) -> HRESULT,
    pub SubstituteKeyboardLayout:
        unsafe extern "system" fn(*mut c_void, *const GUID, u16, *const GUID, HKL) -> HRESULT,
}

#[repr(C)]
pub struct ITfInputProcessorProfileMgrVtbl {
    pub parent: IUnknownVtbl,
    pub ActivateProfile: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u16,
        *const GUID,
        *const GUID,
        HKL,
        u32,
    ) -> HRESULT,
    pub DeactivateProfile: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u16,
        *const GUID,
        *const GUID,
        HKL,
        u32,
    ) -> HRESULT,
    pub GetProfile: usize,
    pub EnumProfiles: usize,
    pub ReleaseInputProcessor: usize,
    pub RegisterProfile: usize,
    pub UnregisterProfile: usize,
    pub GetActiveProfile: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TsfVariant {
    pub vt: u16,
    pub reserved1: u16,
    pub reserved2: u16,
    pub reserved3: u16,
    pub data: [u8; 16],
}

impl TsfVariant {
    #[inline]
    pub fn i32_val(&self) -> i32 {
        i32::from_ne_bytes([self.data[0], self.data[1], self.data[2], self.data[3]])
    }

    #[inline]
    pub fn punk_val(&self) -> *mut c_void {
        const PTR_BYTES: usize = std::mem::size_of::<usize>();
        let mut raw = [0u8; PTR_BYTES];
        raw.copy_from_slice(&self.data[..PTR_BYTES]);
        usize::from_ne_bytes(raw) as *mut c_void
    }
}

pub const VT_I4: u16 = 3;
pub const VT_UNKNOWN: u16 = 13;

#[repr(C)]
pub struct ITfCompartmentMgrVtbl {
    pub parent: IUnknownVtbl,
    pub GetCompartment:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub ClearCompartment:
        unsafe extern "system" fn(*mut c_void, TfClientId, *const GUID) -> HRESULT,
    pub EnumCompartments: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfCompartmentVtbl {
    pub parent: IUnknownVtbl,
    pub SetValue: unsafe extern "system" fn(*mut c_void, TfClientId, *const TsfVariant) -> HRESULT,
    pub GetValue: unsafe extern "system" fn(*mut c_void, *mut TsfVariant) -> HRESULT,
}

#[repr(C)]
pub struct ITfCategoryMgrVtbl {
    pub parent: IUnknownVtbl,
    pub RegisterCategory:
        unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *const GUID) -> HRESULT,
    pub UnregisterCategory:
        unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *const GUID) -> HRESULT,
}

pub const TF_ES_ASYNCDONTCARE: u32 = 0x0;
pub const TF_ES_SYNC: u32 = 0x1;
pub const TF_ES_READ: u32 = 0x2;
pub const TF_ES_READWRITE: u32 = 0x6;
pub const TF_IAS_NOQUERY: u32 = 0x1;
pub const TF_DEFAULT_SELECTION: u32 = u32::MAX;
pub const TF_ANCHOR_END: i32 = 1;
pub const TF_AE_NONE: i32 = 0;
pub const TF_AE_END: i32 = 2;
pub const TF_ST_CORRECTION: u32 = 1;
pub const TF_LC_CHANGE: i32 = 1;
pub const TF_INVALID_COOKIE: u32 = u32::MAX;
pub const TF_PROFILETYPE_KEYBOARDLAYOUT: u32 = 2;
pub const TF_IPPMF_FORPROCESS: u32 = 0x1000_0000;
pub const TF_IPPMF_FORSESSION: u32 = 0x2000_0000;
