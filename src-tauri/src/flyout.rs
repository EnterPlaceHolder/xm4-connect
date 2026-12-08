//! Places the bottom-right Acrylic flyout window just above the taskbar,
//! sliding smoothly when Windows animations are enabled.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, IsWindowVisible, ShowWindow, SystemParametersInfoW,
    GA_ROOTOWNER, SPI_GETCLIENTAREAANIMATION, SPI_GETWORKAREA, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

pub const WIDTH: f64 = 360.0;
const MARGIN: f64 = 12.0;
const SLIDE_DISTANCE: f64 = 40.0;
const SLIDE_TIME: Duration = Duration::from_millis(260);

/// Cancels any running slide animation when a newer placement starts.
#[derive(Clone, Default)]
pub struct Motion(Arc<AtomicU64>);

fn hwnd(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| HWND(h.0 as *mut c_void))
}

/// Applies Windows 11 rounded corners (`DWMWCP_ROUND`) via DWM.
pub fn apply_round_corners(window: &WebviewWindow) {
    let Some(handle) = hwnd(window) else { return };
    let preference = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            handle,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const c_void,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

/// Respects the Windows "Animation effects" accessibility setting.
pub fn animations_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut BOOL as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    !ok || enabled.as_bool()
}

fn work_area() -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    Some(rect)
}

pub struct Placement {
    pub height: f64,
    pub slide: bool,
    pub activate: bool,
}

pub fn place(window: &WebviewWindow, motion: &Motion, placement: Placement) {
    let Some(area) = work_area() else { return };
    apply_round_corners(window);

    let scale = window.scale_factor().unwrap_or(1.0);
    let width = (WIDTH * scale).round() as i32;
    let margin = (MARGIN * scale).round() as i32;
    let room = (area.bottom - area.top - 2 * margin).max(1);
    let height = ((placement.height * scale).round() as i32).min(room);
    let ticket = motion.0.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));

    let (inset_x, inset_y) = match (window.inner_position(), window.outer_position()) {
        (Ok(inner), Ok(outer)) => (inner.x - outer.x, inner.y - outer.y),
        _ => (0, 0),
    };
    let x = area.right - width - margin - inset_x;
    let y = area.bottom - height - margin - inset_y;

    let should_slide = placement.slide && animations_enabled();
    let start_y = if should_slide {
        y + (SLIDE_DISTANCE * scale).round() as i32
    } else {
        y
    };
    let _ = window.set_position(PhysicalPosition::new(x, start_y));

    if placement.activate {
        let _ = window.show();
        if let Some(handle) = hwnd(window) {
            unsafe {
                let _ = ShowWindow(handle, SW_SHOW);
            }
        }
        let _ = window.set_focus();
    } else if let Some(handle) = hwnd(window) {
        unsafe {
            let _ = ShowWindow(handle, SW_SHOWNOACTIVATE);
        }
    }

    if !should_slide {
        return;
    }

    let window = window.clone();
    let motion = motion.clone();
    thread::spawn(move || {
        let started = Instant::now();
        loop {
            if motion.0.load(Ordering::SeqCst) != ticket {
                return;
            }
            let t = (started.elapsed().as_secs_f64() / SLIDE_TIME.as_secs_f64()).min(1.0);
            // Ease-out quintic matching Fluent fast-invoke.
            let eased = 1.0 - (1.0 - t).powi(5);
            let now_y = start_y as f64 + (y - start_y) as f64 * eased;
            let _ = window.set_position(PhysicalPosition::new(x, now_y.round() as i32));
            if t >= 1.0 {
                return;
            }
            thread::sleep(Duration::from_millis(7));
        }
    });
}

pub fn hide(window: &WebviewWindow, motion: &Motion) {
    motion.0.fetch_add(1, Ordering::SeqCst);
    let _ = window.hide();
    if let Some(handle) = hwnd(window) {
        unsafe {
            let _ = ShowWindow(handle, SW_HIDE);
        }
    }
}

/// Asks Windows directly whether the flyout HWND is visible.
pub fn is_on_screen(window: &WebviewWindow) -> bool {
    hwnd(window).is_some_and(|handle| unsafe { IsWindowVisible(handle).as_bool() })
}

/// True while the flyout window or an owned popup (dropdown) holds focus.
pub fn has_foreground(window: &WebviewWindow) -> bool {
    let Some(own) = hwnd(window) else { return false };
    unsafe {
        let foreground = GetForegroundWindow();
        !foreground.is_invalid() && (foreground == own || GetAncestor(foreground, GA_ROOTOWNER) == own)
    }
}
