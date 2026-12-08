//! Reads the Windows 11 system accent palette and light/dark app theme setting.

use std::ffi::c_void;

use serde::Serialize;
use windows::core::w;
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accent {
    pub base: String,
    pub on_dark: String,
    pub on_light: String,
}

/// Reads the user's Windows accent palette from WinRT `UISettings`.
pub fn get_accent() -> Option<Accent> {
    let ui = UISettings::new().ok()?;
    let hex = |kind: UIColorType| {
        ui.GetColorValue(kind)
            .ok()
            .map(|c| format!("#{:02x}{:02x}{:02x}", c.R, c.G, c.B))
    };
    Some(Accent {
        base: hex(UIColorType::Accent)?,
        on_dark: hex(UIColorType::AccentLight2)?,
        on_light: hex(UIColorType::AccentDark1)?,
    })
}

/// True when Windows apps are configured to use light mode (`AppsUseLightTheme == 1`).
pub fn apps_use_light_theme() -> bool {
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    !status.is_ok() || value != 0
}
