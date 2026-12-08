//! Windows Core Audio enumeration and master volume / mute control.

use serde::Serialize;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eRender, EDataFlow, ERole, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    STGM_READ,
};
use windows::Win32::System::Variant::VT_LPWSTR;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioEndpoint {
    pub id: String,
    pub name: String,
    pub direction: &'static str,
    pub is_default: bool,
    pub is_default_communications: bool,
    pub is_xm4: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WindowsAudioState {
    pub target_id: Option<String>,
    pub target_name: Option<String>,
    pub volume: u8,
    pub muted: bool,
    pub endpoints: Vec<AudioEndpoint>,
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn enter() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self { should_uninit: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { should_uninit: false })
        } else {
            Err(format!("COM initialization failed: {}", hr.message()))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn default_endpoint_id(
    enumerator: &IMMDeviceEnumerator,
    flow: EDataFlow,
    role: ERole,
) -> Option<String> {
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(flow, role).ok()? };
    unsafe { device.GetId().ok()?.to_string().ok() }
}

fn friendly_name(device: &IMMDevice) -> String {
    let Ok(store) = (unsafe { device.OpenPropertyStore(STGM_READ) }) else {
        return "Audio device".into();
    };
    let Ok(mut prop) = (unsafe { store.GetValue(&PKEY_Device_FriendlyName) }) else {
        return "Audio device".into();
    };
    let text = unsafe {
        if prop.Anonymous.Anonymous.vt == VT_LPWSTR {
            prop.Anonymous.Anonymous.Anonymous.pwszVal.to_string().ok()
        } else {
            None
        }
    };
    unsafe {
        let _ = PropVariantClear(&mut prop);
    }
    text.filter(|s| !s.is_empty()).unwrap_or_else(|| "Audio device".into())
}

fn matches_xm4(name: &str, xm4_name: Option<&str>) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.contains("wh-1000xm4") {
        return true;
    }
    xm4_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|custom| lower.contains(&custom.to_ascii_lowercase()))
}

fn collect_endpoints(
    enumerator: &IMMDeviceEnumerator,
    flow: EDataFlow,
    direction: &'static str,
    xm4_name: Option<&str>,
    out: &mut Vec<(AudioEndpoint, IMMDevice)>,
) {
    let def_console = default_endpoint_id(enumerator, flow, eConsole);
    let def_comms = default_endpoint_id(enumerator, flow, eCommunications);

    let Ok(collection) = (unsafe { enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) }) else {
        return;
    };
    let count = unsafe { collection.GetCount().unwrap_or(0) };
    for index in 0..count {
        let Ok(device) = (unsafe { collection.Item(index) }) else {
            continue;
        };
        let Ok(id) = (unsafe { device.GetId().and_then(|s| Ok(s.to_string().unwrap_or_default())) })
        else {
            continue;
        };
        if id.is_empty() {
            continue;
        }
        let name = friendly_name(&device);
        let is_default = def_console.as_deref() == Some(id.as_str());
        let is_default_communications = def_comms.as_deref() == Some(id.as_str());
        let is_xm4 = matches_xm4(&name, xm4_name);
        out.push((
            AudioEndpoint {
                id,
                name,
                direction,
                is_default,
                is_default_communications,
                is_xm4,
            },
            device,
        ));
    }
}

fn resolve_target_device(
    enumerator: &IMMDeviceEnumerator,
    endpoint_id: Option<&str>,
) -> Result<IMMDevice, String> {
    if let Some(id) = endpoint_id {
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|e| format!("Could not open audio endpoint: {}", e.message()))
        }
    } else {
        unsafe {
            enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| format!("No default playback audio device: {}", e.message()))
        }
    }
}

/// Enumerates active Windows playback/recording endpoints and reads master volume & mute
/// for the active WH-1000XM4 output (preferring Stereo) or the system default output.
pub fn get_windows_audio(xm4_name: Option<&str>) -> Result<WindowsAudioState, String> {
    let _com = ComGuard::enter()?;
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("Failed creating MMDeviceEnumerator: {}", e.message()))?
    };

    let mut pairs: Vec<(AudioEndpoint, IMMDevice)> = Vec::new();
    collect_endpoints(&enumerator, eRender, "output", xm4_name, &mut pairs);
    collect_endpoints(&enumerator, eCapture, "input", xm4_name, &mut pairs);

    // Choose target render device: XM4 Stereo > any XM4 output > default console render.
    let target_index = pairs
        .iter()
        .position(|(ep, _)| {
            ep.direction == "output"
                && ep.is_xm4
                && ep.name.to_ascii_lowercase().contains("stereo")
        })
        .or_else(|| {
            pairs
                .iter()
                .position(|(ep, _)| ep.direction == "output" && ep.is_xm4)
        })
        .or_else(|| {
            pairs
                .iter()
                .position(|(ep, _)| ep.direction == "output" && ep.is_default)
        });

    let (target_id, target_name, volume, muted) = if let Some(idx) = target_index {
        let (ref ep, ref dev) = pairs[idx];
        let endpoint_vol: Option<IAudioEndpointVolume> =
            unsafe { dev.Activate(CLSCTX_ALL, None).ok() };
        let (vol, is_muted) = if let Some(ctrl) = endpoint_vol {
            let scalar = unsafe { ctrl.GetMasterVolumeLevelScalar().unwrap_or(0.0) };
            let m = unsafe { ctrl.GetMute().map(|b| b.as_bool()).unwrap_or(false) };
            ((scalar.clamp(0.0, 1.0) * 100.0).round() as u8, m)
        } else {
            (0, false)
        };
        (Some(ep.id.clone()), Some(ep.name.clone()), vol, is_muted)
    } else {
        (None, None, 0, false)
    };

    let endpoints = pairs.into_iter().map(|(ep, _)| ep).collect();
    Ok(WindowsAudioState {
        target_id,
        target_name,
        volume,
        muted,
        endpoints,
    })
}

pub fn set_windows_volume(endpoint_id: Option<&str>, volume_percent: u8) -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("Failed creating MMDeviceEnumerator: {}", e.message()))?
    };
    let device = resolve_target_device(&enumerator, endpoint_id)?;
    let ctrl: IAudioEndpointVolume = unsafe {
        device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Failed opening volume control: {}", e.message()))?
    };
    let scalar = (volume_percent.min(100) as f32) / 100.0;
    unsafe {
        ctrl.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .map_err(|e| format!("Failed setting volume: {}", e.message()))
    }
}

pub fn set_windows_mute(endpoint_id: Option<&str>, muted: bool) -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("Failed creating MMDeviceEnumerator: {}", e.message()))?
    };
    let device = resolve_target_device(&enumerator, endpoint_id)?;
    let ctrl: IAudioEndpointVolume = unsafe {
        device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Failed opening mute control: {}", e.message()))?
    };
    unsafe {
        ctrl.SetMute(muted, std::ptr::null())
            .map_err(|e| format!("Failed setting mute: {}", e.message()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_xm4_names_and_runs_core_audio_enumeration() {
        assert!(matches_xm4("Headphones (WH-1000XM4 Stereo)", None));
        assert!(matches_xm4("Headset (My XM4 Hands-Free)", Some("My XM4")));
        assert!(!matches_xm4("Speakers (Realtek Audio)", Some("My XM4")));

        // Verify Core Audio COM query does not panic on this Windows 11 host.
        let _ = get_windows_audio(Some("WH-1000XM4"));
    }
}
