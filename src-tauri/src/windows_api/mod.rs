//! Windows 11 OS integrations: accent/theme, Settings deep-links, audio, and radio.

pub mod audio;
pub mod radio;
pub mod theme;

use std::process::Command;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowsSettingsPage {
    Bluetooth,
    Sound,
    VolumeMixer,
    Notifications,
    Focus,
    Startup,
}

impl WindowsSettingsPage {
    /// Strict compile-time allowlist mapping to Windows 11 `ms-settings:` URIs.
    pub fn uri(self) -> &'static str {
        match self {
            WindowsSettingsPage::Bluetooth => "ms-settings:bluetooth",
            WindowsSettingsPage::Sound => "ms-settings:sound",
            WindowsSettingsPage::VolumeMixer => "ms-settings:apps-volume",
            WindowsSettingsPage::Notifications => "ms-settings:notifications",
            WindowsSettingsPage::Focus => "ms-settings:quiethours",
            WindowsSettingsPage::Startup => "ms-settings:startupapps",
        }
    }
}

pub fn open_windows_settings(page: WindowsSettingsPage) {
    let uri = page.uri();
    if let Err(err) = Command::new("explorer.exe").arg(uri).spawn() {
        crate::log!("Failed opening {uri}: {err}");
    }
}
