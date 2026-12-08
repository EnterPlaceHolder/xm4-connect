//! Sony WH-1000XM4 control protocol and session state machine.
//!
//! Nothing here touches an operating system. The hosting app supplies
//! Bluetooth through [`platform`] and receives [`session::Snapshot`] updates.

pub mod logger;
pub mod platform;
pub mod protocol;
pub mod session;
