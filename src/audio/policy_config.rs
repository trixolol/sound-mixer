use std::ffi::c_void;

use windows::core::{GUID, HRESULT, PCWSTR};
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, ERole};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xF8679F50_850A_41CF_9C72_430F290290C8);

#[repr(C)]
struct PolicyConfigVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    _get_mix_format: *const c_void,
    _get_device_format: *const c_void,
    _reset_device_format: *const c_void,
    _set_device_format: *const c_void,
    _get_processing_period: *const c_void,
    _set_processing_period: *const c_void,
    _get_share_mode: *const c_void,
    _set_share_mode: *const c_void,
    _get_property_value: *const c_void,
    _set_property_value: *const c_void,
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
    _set_endpoint_visibility: *const c_void,
}

#[repr(C)]
struct PolicyConfigRaw {
    vtbl: *const PolicyConfigVtbl,
}

pub fn set_default_endpoint(device_id: &str) -> bool {
    let mut wide_id: Vec<u16> = device_id.encode_utf16().collect();
    wide_id.push(0);

    unsafe {
        let Ok(unknown) = CoCreateInstance::<_, windows::core::IUnknown>(
            &CLSID_POLICY_CONFIG_CLIENT,
            None,
            CLSCTX_ALL,
        ) else {
            return false;
        };

        let mut raw_ptr: *mut c_void = std::ptr::null_mut();
        let qi_hr = (windows::core::Interface::vtable(&unknown).QueryInterface)(
            windows::core::Interface::as_raw(&unknown),
            &IID_IPOLICY_CONFIG,
            &mut raw_ptr,
        );
        if qi_hr.is_err() || raw_ptr.is_null() {
            return false;
        }

        let policy = raw_ptr as *mut PolicyConfigRaw;
        let vtbl = &*(*policy).vtbl;

        let pcw = PCWSTR(wide_id.as_ptr());
        let ok = (vtbl.set_default_endpoint)(raw_ptr, pcw, eConsole).is_ok();
        let _ = (vtbl.set_default_endpoint)(raw_ptr, pcw, eMultimedia);
        let _ = (vtbl.set_default_endpoint)(raw_ptr, pcw, eCommunications);

        (vtbl.release)(raw_ptr);
        ok
    }
}
