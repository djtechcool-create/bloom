//! Lists the sound outputs and makes one the default, for the notch's Sound
//! panel.
//!
//! Windows has no public API to change the default output. Every switcher
//! (including the Settings app) goes through the undocumented `IPolicyConfig`
//! COM interface, called here through its vtable.

use serde::Serialize;
use std::ffi::c_void;
use windows::core::{Interface, GUID, HRESULT, HSTRING, IUnknown, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// `IPolicyConfig::SetDefaultEndpoint`: after IUnknown's 3 slots come
/// GetMixFormat, GetDeviceFormat, ResetDeviceFormat, SetDeviceFormat,
/// GetProcessingPeriod, SetProcessingPeriod, GetShareMode, SetShareMode,
/// GetPropertyValue and SetPropertyValue.
const SET_DEFAULT_ENDPOINT_SLOT: usize = 13;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    id: String,
    name: String,
    is_default: bool,
}

/// Runs `work` on a fresh MTA thread, so the caller's COM state never matters.
fn on_com_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(move || unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result = work();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    })
    .join()
    .map_err(|_| "audio thread panicked".to_string())?
}

fn device_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let id = device.GetId().ok()?;
        let text = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as *const _));
        text
    }
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let value = device
            .OpenPropertyStore(STGM_READ)
            .ok()?
            .GetValue(&PKEY_Device_FriendlyName)
            .ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let result = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        result
    }
}

#[tauri::command]
pub async fn list_audio_outputs() -> Result<Vec<AudioOutput>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        on_com_thread(|| unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let default = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()
                .and_then(|d| device_id(&d));
            let devices = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .map_err(|e| e.to_string())?;
            let mut outputs = Vec::new();
            for i in 0..devices.GetCount().unwrap_or(0) {
                let Ok(device) = devices.Item(i) else {
                    continue;
                };
                let Some(id) = device_id(&device) else {
                    continue;
                };
                let name = friendly_name(&device).unwrap_or_else(|| id.clone());
                outputs.push(AudioOutput {
                    is_default: default.as_deref() == Some(id.as_str()),
                    id,
                    name,
                });
            }
            outputs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(outputs)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_audio_output(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        on_com_thread(move || unsafe {
            let unknown: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
                .map_err(|e| e.to_string())?;
            let mut policy: *mut c_void = std::ptr::null_mut();
            unknown
                .query(&IID_POLICY_CONFIG, &mut policy)
                .ok()
                .map_err(|e| e.to_string())?;
            if policy.is_null() {
                return Err("IPolicyConfig unavailable".into());
            }
            type SetDefault = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            let vtable = *(policy as *const *const usize);
            let set_default: SetDefault =
                std::mem::transmute(*vtable.add(SET_DEFAULT_ENDPOINT_SLOT));
            let release: Release = std::mem::transmute(*vtable.add(2));
            let wide = HSTRING::from(id.as_str());
            let mut result = Ok(());
            for role in [eConsole, eMultimedia, eCommunications] {
                let hr = set_default(policy, PCWSTR(wide.as_ptr()), role);
                if hr.is_err() {
                    result = Err(windows::core::Error::from(hr).to_string());
                }
            }
            release(policy);
            crate::diagnostics::record("audio_output", &format!("set ok={}", result.is_ok()));
            result
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
