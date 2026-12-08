//! Windows sleep and Modern Standby / S3 wake notifications.

use std::ffi::c_void;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification,
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
};

use xm4_core::session::{self, Command};

pub struct PowerMonitor {
    handle: HPOWERNOTIFY,
    context: *mut session::Handle,
}

unsafe impl Send for PowerMonitor {}
unsafe impl Sync for PowerMonitor {}

unsafe extern "system" fn power_callback(
    context: *const c_void,
    event_type: u32,
    _setting: *const c_void,
) -> u32 {
    if context.is_null() {
        return 0;
    }
    let handle = &*(context as *const session::Handle);
    match event_type {
        PBT_APMSUSPEND => {
            crate::log!("Power event: PBT_APMSUSPEND");
            handle.send(Command::SystemSuspend);
        }
        PBT_APMRESUMEAUTOMATIC => {
            crate::log!("Power event: PBT_APMRESUMEAUTOMATIC");
            handle.send(Command::SystemResume);
        }
        _ => {}
    }
    0
}

impl PowerMonitor {
    pub fn register(session_handle: session::Handle) -> Option<Self> {
        let context = Box::into_raw(Box::new(session_handle));
        let params = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(power_callback),
            Context: context as *mut c_void,
        };
        let recipient = HANDLE(&params as *const DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS as *mut c_void);
        match unsafe { RegisterSuspendResumeNotification(recipient, DEVICE_NOTIFY_CALLBACK) } {
            Ok(handle) => Some(Self { handle, context }),
            Err(e) => {
                crate::log!("Could not register sleep/wake notifications: {}", e.message());
                unsafe {
                    drop(Box::from_raw(context));
                }
                None
            }
        }
    }
}

impl Drop for PowerMonitor {
    fn drop(&mut self) {
        unsafe {
            let _ = UnregisterSuspendResumeNotification(self.handle);
            drop(Box::from_raw(self.context));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xm4_core::platform::{Bluetooth, Headset};

    struct NoopBt;
    impl Bluetooth for NoopBt {
        fn radio_is_on(&self) -> bool {
            false
        }
        fn find_headset(&self) -> Option<Box<dyn Headset>> {
            None
        }
    }

    #[test]
    fn registers_and_unregisters_power_notifications_cleanly() {
        let handle = session::spawn(NoopBt, |_| {});
        let monitor = PowerMonitor::register(handle);
        assert!(monitor.is_some());
        drop(monitor);
    }
}
