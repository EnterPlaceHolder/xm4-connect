//! OS-independent Bluetooth traits implemented by the Windows host app.

use crate::protocol::framing::Frame;

pub trait Bluetooth: Send {
    /// Runs once on the session thread before any other method is called.
    fn init_thread(&self) {}

    fn radio_is_on(&self) -> bool;

    /// Looks through paired devices for a Sony WH-1000XM4. A currently connected
    /// unit takes priority over one that is merely paired.
    fn find_headset(&self) -> Option<Box<dyn Headset>>;
}

pub trait Headset {
    fn name(&self) -> &str;

    fn address(&self) -> u64;

    /// Cheap check called about once per second while active.
    fn is_connected(&self) -> bool;

    /// Optional OS-level passive battery reading (e.g. Windows HFP battery property)
    /// used when the RFCOMM control channel is yielded to another device.
    fn passive_battery(&self) -> Option<u8> {
        None
    }

    /// Opens the Sony MDR v1 RFCOMM control channel.
    fn open(&self) -> Result<Box<dyn Link>, String>;

    fn connect_audio(&self) -> Result<(), String>;

    fn disconnect_audio(&self) -> Result<(), String>;
}

pub enum Incoming {
    Frame(Frame),
    Bytes(Vec<u8>),
    Closed(Option<String>),
}

pub trait Link {
    /// Starts delivering incoming frames/bytes in order, ending with one [`Incoming::Closed`].
    fn listen(&self, on_incoming: Box<dyn FnMut(Incoming) + Send>);

    fn send(&self, bytes: &[u8]) -> Result<(), String>;
}
