//! Lazy-created full Windows 11 Mica desktop window (`dashboard`).
//!
//! Closing the window destroys its WebView2 completely so tray idle memory
//! stays minimal.

use std::ffi::c_void;

use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::core::BOOL;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

use crate::windows_api::theme::apps_use_light_theme;

pub const WINDOW_LABEL: &str = "dashboard";

fn hwnd(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| HWND(h.0 as *mut c_void))
}

pub fn system_is_dark() -> bool {
    !apps_use_light_theme()
}

/// Applies `DWMWA_USE_IMMERSIVE_DARK_MODE` to the native Windows 11 titlebar.
pub fn sync_titlebar_theme(window: &WebviewWindow, is_dark: bool) {
    let Some(handle) = hwnd(window) else { return };
    let dark = BOOL::from(is_dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            handle,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const BOOL as *const c_void,
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

/// Opens or focuses the full Mica desktop window, optionally navigating to a page.
///
/// Must be called from off the main UI thread (e.g., an `async` Tauri command
/// or spawned task) so `WebviewWindowBuilder::build()` does not deadlock WebView2.
pub fn open_dashboard(app: &AppHandle, initial_page: Option<String>) {
    crate::log!("Opening dashboard window (page={initial_page:?})");
    if let Some(existing) = app.get_webview_window(WINDOW_LABEL) {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        sync_titlebar_theme(&existing, system_is_dark());
        if let Some(page) = initial_page {
            let _ = existing.emit("navigate", page);
        }
        return;
    }

    let url = match initial_page.as_deref() {
        Some(page) if !page.is_empty() => format!("index.html?window=dashboard&page={page}"),
        _ => "index.html?window=dashboard".to_string(),
    };

    let effects = EffectsBuilder::new().effect(Effect::Mica).build();
    match WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::App(url.into()))
        .title("XM4 Connect")
        .inner_size(880.0, 640.0)
        .min_inner_size(720.0, 520.0)
        .decorations(true)
        .transparent(true)
        .effects(effects)
        .center()
        .visible(true)
        .build()
    {
        Ok(window) => {
            sync_titlebar_theme(&window, system_is_dark());
            crate::log!("Dashboard window ready");
        }
        Err(err) => {
            crate::log!("Failed creating dashboard window: {err}");
        }
    }
}
