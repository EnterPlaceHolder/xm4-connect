//! Windows Bluetooth access: finding the paired Sony WH-1000XM4 headset,
//! checking radio state, and bridging to WinSock2 RFCOMM + Core Audio.

pub mod audio;
pub mod link;
pub mod probe;

use std::sync::{Arc, Mutex};

use windows::core::{Interface, Result, GUID, HSTRING};
use windows::Devices::Bluetooth::{BluetoothAdapter, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Devices::Radios::RadioState;
use windows::Foundation::IReference;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows_collections::IIterable;

use xm4_core::platform;

const CONTAINER_ID_PROPERTY: &str = "System.Devices.Aep.ContainerId";
const HFP_BATTERY_PROPERTY: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
const PNP_CONTAINER_ID_PROPERTY: &str = "System.Devices.ContainerId";

/// Every thread that touches WinRT or COM calls this first.
pub fn init_thread() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

pub fn radio_is_on() -> bool {
    let check = || -> Result<bool> {
        let adapter = BluetoothAdapter::GetDefaultAsync()?.get()?;
        let radio = adapter.GetRadioAsync()?.get()?;
        Ok(radio.State()? == RadioState::On)
    };
    check().unwrap_or(false)
}

pub fn service_uuid() -> GUID {
    GUID::from_u128(xm4_core::protocol::v1::SERVICE_UUID)
}

/// Returns true only for Sony WH-1000XM4 Bluetooth names (classic or `LE_`).
pub fn is_xm4_name(name: &str) -> bool {
    let trimmed = name.trim();
    let stripped = trimmed.strip_prefix("LE_").unwrap_or(trimmed);
    stripped.to_ascii_uppercase().contains("WH-1000XM4")
}

pub struct Xm4Device {
    pub device: BluetoothDevice,
    pub name: String,
    pub address: u64,
    pub container_id: Option<GUID>,
}

impl Xm4Device {
    pub fn is_connected(&self) -> bool {
        self.device
            .ConnectionStatus()
            .map(|s| s == BluetoothConnectionStatus::Connected)
            .unwrap_or(false)
    }

    pub fn address_hex(&self) -> String {
        format!("{:012x}", self.address)
    }

    pub fn passive_battery(&self) -> Option<u8> {
        let cid = self.container_id?;
        read_hfp_battery(cid)
    }

    fn audio_target(&self) -> audio::Target<'_> {
        audio::Target {
            container_id: self.container_id,
            name: &self.name,
            address_hex: self.address_hex(),
        }
    }
}

pub struct WindowsBluetooth {
    pub known_address: Arc<Mutex<Option<u64>>>,
}

impl platform::Bluetooth for WindowsBluetooth {
    fn init_thread(&self) {
        init_thread();
    }

    fn radio_is_on(&self) -> bool {
        radio_is_on()
    }

    fn find_headset(&self) -> Option<Box<dyn platform::Headset>> {
        let known = *self.known_address.lock().unwrap();
        find_xm4_device(known).map(|device| Box::new(device) as Box<dyn platform::Headset>)
    }
}

impl platform::Headset for Xm4Device {
    fn name(&self) -> &str {
        &self.name
    }

    fn address(&self) -> u64 {
        self.address
    }

    fn is_connected(&self) -> bool {
        Xm4Device::is_connected(self)
    }

    fn passive_battery(&self) -> Option<u8> {
        Xm4Device::passive_battery(self)
    }

    fn open(&self) -> std::result::Result<Box<dyn platform::Link>, String> {
        link::Link::open(self.address).map(|link| Box::new(link) as Box<dyn platform::Link>)
    }

    fn connect_audio(&self) -> std::result::Result<(), String> {
        audio::connect(&self.audio_target())
    }

    fn disconnect_audio(&self) -> std::result::Result<(), String> {
        audio::disconnect(&self.audio_target())
    }
}

fn container_id(info: &DeviceInformation) -> Option<GUID> {
    let value = info.Properties().ok()?.Lookup(&HSTRING::from(CONTAINER_ID_PROPERTY)).ok()?;
    value.cast::<IReference<GUID>>().ok()?.Value().ok()
}

fn read_hfp_battery(container: GUID) -> Option<u8> {
    let filter = HSTRING::from(format!(
        "System.Devices.ContainerId:=\"{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}\" AND System.Devices.DeviceInstanceId:~\"0000111E\"",
        container.data1,
        container.data2,
        container.data3,
        container.data4[0],
        container.data4[1],
        container.data4[2],
        container.data4[3],
        container.data4[4],
        container.data4[5],
        container.data4[6],
        container.data4[7],
    ));
    let extra: IIterable<HSTRING> = vec![
        HSTRING::from(HFP_BATTERY_PROPERTY),
        HSTRING::from(PNP_CONTAINER_ID_PROPERTY),
    ]
    .into();
    let infos = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &filter,
        &extra,
        DeviceInformationKind::Device,
    )
    .ok()?
    .get()
    .ok()?;
    for info in &infos {
        let Ok(props) = info.Properties() else { continue };
        let Ok(val) = props.Lookup(&HSTRING::from(HFP_BATTERY_PROPERTY)) else { continue };
        if let Ok(pct) = val.cast::<IReference<u8>>().and_then(|r| r.Value()) {
            return Some(pct.min(100));
        }
    }
    None
}

/// Enumerates paired Bluetooth devices and returns a Sony WH-1000XM4 if found
/// (matching by name or previously verified `known_address`). Connected wins over paired-idle.
pub fn find_xm4_device(known_address: Option<u64>) -> Option<Xm4Device> {
    let search = || -> Result<Vec<Xm4Device>> {
        let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
        let extra: IIterable<HSTRING> = vec![HSTRING::from(CONTAINER_ID_PROPERTY)].into();
        let paired =
            DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector, &extra)?
                .get()?;
        let mut found = Vec::new();
        for info in &paired {
            let Ok(device) = BluetoothDevice::FromIdAsync(&info.Id()?).and_then(|op| op.get())
            else {
                continue;
            };
            let name = device.Name().map(|n| n.to_string()).unwrap_or_default();
            let address = device.BluetoothAddress().unwrap_or(0);
            let matches_name = is_xm4_name(&name);
            let matches_mac = known_address.is_some_and(|known| known == address);
            if !matches_name && !matches_mac {
                continue;
            }
            found.push(Xm4Device {
                address,
                container_id: container_id(&info),
                name: if name.trim().is_empty() { "WH-1000XM4".into() } else { name },
                device,
            });
        }
        Ok(found)
    };

    let mut found = match search() {
        Ok(found) => found,
        Err(e) => {
            crate::log!("Bluetooth device search failed: {}", e.message());
            return None;
        }
    };
    let pick = found.iter().position(|d| d.is_connected()).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(pick))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_wh_1000xm4_names() {
        assert!(is_xm4_name("WH-1000XM4"));
        assert!(is_xm4_name("LE_WH-1000XM4"));
        assert!(is_xm4_name("  wh-1000xm4 "));
        assert!(!is_xm4_name("WH-1000XM3"));
        assert!(!is_xm4_name("WH-1000XM5"));
        assert!(!is_xm4_name("WF-1000XM4"));
        assert!(!is_xm4_name("AirPods Pro"));
    }
}
