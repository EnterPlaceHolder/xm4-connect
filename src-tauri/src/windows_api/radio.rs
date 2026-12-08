//! Reads and toggles the Windows 11 Bluetooth radio via WinRT `Radio`.

use windows::Devices::Bluetooth::BluetoothAdapter;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use xm4_core::session::{self, Command};

fn find_bluetooth_radio() -> Option<Radio> {
    crate::bluetooth::init_thread();
    if let Ok(Some(adapter)) = BluetoothAdapter::GetDefaultAsync().and_then(|op| op.get()).map(Some) {
        if let Ok(radio) = adapter.GetRadioAsync().and_then(|op| op.get()) {
            return Some(radio);
        }
    }
    let radios = Radio::GetRadiosAsync().ok()?.get().ok()?;
    for radio in &radios {
        if radio.Kind().ok() == Some(RadioKind::Bluetooth) {
            return Some(radio);
        }
    }
    None
}

/// Returns `"on"`, `"off"`, or `"unavailable"`.
pub fn get_bluetooth_radio_state() -> &'static str {
    let Some(radio) = find_bluetooth_radio() else {
        return "unavailable";
    };
    match radio.State() {
        Ok(RadioState::On) => "on",
        Ok(_) => "off",
        Err(_) => "unavailable",
    }
}

/// Requests Windows to turn the Bluetooth radio On or Off, immediately waking
/// the headset session on success.
pub fn set_bluetooth_radio(on: bool, session: &session::Handle) -> Result<(), String> {
    let radio = find_bluetooth_radio()
        .ok_or_else(|| "No Bluetooth radio adapter was found on this PC.".to_string())?;
    let target = if on { RadioState::On } else { RadioState::Off };
    let status = radio
        .SetStateAsync(target)
        .map_err(|e| format!("Could not request Bluetooth state change ({})", e.message()))?
        .get()
        .map_err(|e| format!("Could not change Bluetooth radio ({})", e.message()))?;

    match status {
        RadioAccessStatus::Allowed => {
            session.send(Command::Rescan);
            Ok(())
        }
        RadioAccessStatus::DeniedByUser | RadioAccessStatus::DeniedBySystem => Err(
            "Windows prevented changing the Bluetooth radio. Toggle it in Bluetooth settings instead."
                .into(),
        ),
        other => Err(format!(
            "Could not change the Bluetooth radio (status {}).",
            other.0
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_radio_state_without_panicking() {
        let state = get_bluetooth_radio_state();
        assert!(matches!(state, "on" | "off" | "unavailable"));
    }
}
