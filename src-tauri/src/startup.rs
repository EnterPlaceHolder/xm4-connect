//! Local per-user Windows startup toggle and AppData directory helpers.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

/// Local config folder (`%AppData%\dev.xm4connect.desktop`).
pub fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

/// Local log folder (`%LocalAppData%\dev.xm4connect.desktop\logs`).
pub fn log_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_log_dir().ok()
}

/// Whether Windows startup launch (`HKCU\...\Run`) is currently enabled.
pub fn is_enabled(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Enables or disables starting XM4 Connect at Windows sign-in.
pub fn set(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let result = if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    };
    result.map_err(|err| err.to_string())
}

/// True when the process was started via the `--autostart` login flag.
pub fn launched_at_login(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--autostart")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_autostart_flag() {
        assert!(launched_at_login(&["xm4-connect.exe".into(), "--autostart".into()]));
        assert!(!launched_at_login(&["xm4-connect.exe".into(), "--demo".into()]));
    }
}
