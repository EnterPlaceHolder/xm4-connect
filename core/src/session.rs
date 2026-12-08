//! The WH-1000XM4 headset session: one thread owning the Bluetooth RFCOMM link,
//! maintaining a live [`Snapshot`], and executing UI & system commands sequentially.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::platform::{Bluetooth, Headset, Incoming, Link};
use crate::protocol::framing::{pack, Frame, Reassembler, TYPE_ACK, TYPE_DATA_MDR, TYPE_DATA_MDR_NO2};
use crate::protocol::{
    assign, eq_preset_is_editable, v1, Assignment, Battery, ConnectionMode, DeviceManagementState,
    EqState, Event, NoiseMode, NoiseState, Optimizer, OptimizerPhase, PairedDevice,
    PeripheralAction, Playback, SpeakSensitivity, SpeakTimeout, SpeakToChatConfig, Switch,
    Transport, EQ_MANUAL,
};

const ACK_TIMEOUT: Duration = Duration::from_millis(1000);
const REPLY_TIMEOUT: Duration = Duration::from_millis(700);
const SEND_ATTEMPTS: usize = 3;
const REFRESH_EVERY: Duration = Duration::from_secs(60);
const RESCAN_EVERY: Duration = Duration::from_secs(5);
const CONSENT_WINDOW: Duration = Duration::from_secs(15);
const WAKE_SETTLE: Duration = Duration::from_millis(1500);
const IDLE_RELEASE_GRACE: Duration = Duration::from_secs(2);
const INITIAL_SYNC_HOLD: Duration = Duration::from_secs(3);
const PASSIVE_POLL_EVERY: Duration = Duration::from_secs(5);

const BUTTON_SETTING: &str = "ASSIGNABLE_KEY_SETTING";
const CUSTOM_KEY: u8 = 0x02;

fn tracing() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("OHC_TRACE").is_some_and(|value| value != "0"))
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Starting,
    BluetoothOff,
    NoDevice,
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Pending {
    ConnectingAudio,
    Disconnecting,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct SwitchState {
    pub id: Switch,
    pub on: bool,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub device_name: Option<String>,
    pub device_address: Option<u64>,
    pub model: Option<String>,
    pub colour: Option<u8>,
    pub battery: Option<Battery>,
    pub noise: Option<NoiseState>,
    pub noise_modes: Vec<NoiseMode>,
    pub min_ambient_level: u8,
    pub max_ambient_level: u8,
    pub focus_on_voice_available: bool,
    pub eq: Option<EqState>,
    pub firmware: Option<String>,
    pub codec: Option<String>,
    pub can_power_off: bool,
    pub volume: Option<u8>,
    pub max_volume: u8,
    pub playback: Option<Playback>,
    pub switches: Vec<SwitchState>,
    pub multipoint_available: bool,
    pub control_active: bool,
    pub devices: Option<DeviceManagementState>,
    pub connection_mode: Option<ConnectionMode>,
    pub speak_to_chat_config: Option<SpeakToChatConfig>,
    pub auto_power_off: Option<u8>,
    pub auto_power_off_options: Vec<u8>,
    pub optimizer: Option<Optimizer>,
    pub assignments: Vec<Assignment>,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub connections: u64,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            phase: Phase::default(),
            device_name: None,
            device_address: None,
            model: None,
            colour: None,
            battery: None,
            noise: None,
            noise_modes: Vec::new(),
            min_ambient_level: 0,
            max_ambient_level: 0,
            focus_on_voice_available: false,
            eq: None,
            firmware: None,
            codec: None,
            can_power_off: false,
            volume: None,
            max_volume: 0,
            playback: None,
            switches: Vec::new(),
            multipoint_available: true,
            control_active: false,
            devices: None,
            connection_mode: None,
            speak_to_chat_config: None,
            auto_power_off: None,
            auto_power_off_options: Vec::new(),
            optimizer: None,
            assignments: Vec::new(),
            pending: None,
            notice: None,
            connections: 0,
        }
    }
}

impl Snapshot {
    pub fn switch(&self, id: Switch) -> Option<bool> {
        self.switches.iter().find(|s| s.id == id).map(|s| s.on)
    }

    fn set_switch(&mut self, id: Switch, on: bool) {
        match self.switches.iter_mut().find(|s| s.id == id) {
            Some(existing) => existing.on = on,
            None => {
                self.switches.push(SwitchState { id, on });
                self.switches.sort_by_key(|s| s.id);
            }
        }
    }
}

/// Distinguishes a fresh power-on/reconnect from a brief RFCOMM hiccup.
#[derive(Debug)]
pub struct Arrival {
    away: bool,
    lost_at: Option<Instant>,
}

impl Arrival {
    pub const HICCUP: Duration = Duration::from_secs(3);

    pub fn new() -> Self {
        Arrival { away: true, lost_at: None }
    }

    pub fn gone(&mut self) {
        self.away = true;
    }

    pub fn lost(&mut self, now: Instant) {
        self.lost_at.get_or_insert(now);
    }

    pub fn back(&mut self, now: Instant) -> bool {
        let long_gap = self.lost_at.take().is_some_and(|at| now.duration_since(at) >= Self::HICCUP);
        let fresh = self.away || long_gap;
        self.away = false;
        fresh
    }
}

impl Default for Arrival {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    SetNoise(NoiseState),
    SetEqPreset(u8),
    #[serde(rename_all = "camelCase")]
    SetEqBands { clear_bass: Option<i8>, bands: Vec<i8> },
    SetVolume(u8),
    Transport(Transport),
    SetSwitch(Switch, bool),
    SetConnectionMode(ConnectionMode),
    SetSpeakToChatConfig(SpeakToChatConfig),
    SetAutoPowerOff(u8),
    StartOptimizer,
    CancelOptimizer,
    SetAssignment { key: String, function: String },
    SetPairingMode(bool),
    #[serde(rename_all = "camelCase")]
    SetDeviceAction { action: PeripheralAction, mac: String },
    RetryControlLink,
    #[serde(skip)]
    SetReleaseWhenIdle(bool),
    #[serde(skip)]
    SetUiOpen(bool),
    #[serde(skip)]
    HoldControlFor(Duration),
    #[serde(skip)]
    AnswerAlert { message: u8, yes: bool },
    #[serde(skip)]
    ReadOptimizerResult,
    PowerOff,
    Connect,
    Disconnect,
    Rescan,
    #[serde(skip)]
    SystemSuspend,
    #[serde(skip)]
    SystemResume,
}

enum Msg {
    Command(Command),
    Frame(u64, Frame),
    Closed(u64, Option<String>),
}

#[derive(Clone)]
pub struct Handle {
    tx: Sender<Msg>,
}

impl Handle {
    pub fn send(&self, command: Command) {
        let _ = self.tx.send(Msg::Command(command));
    }
}

pub fn spawn(
    bluetooth: impl Bluetooth + 'static,
    on_change: impl Fn(&Snapshot) + Send + 'static,
) -> Handle {
    let (tx, rx) = mpsc::channel();
    let handle = Handle { tx: tx.clone() };
    thread::Builder::new()
        .name("headset-session".into())
        .spawn(move || {
            Session {
                bluetooth: Box::new(bluetooth),
                rx,
                tx,
                on_change: Box::new(on_change),
                snap: Snapshot::default(),
                published: None,
                device: None,
                queue: VecDeque::new(),
                hold_off: false,
                suspended: false,
                next_link_id: 0,
                arrival: Arrival::new(),
                connections: 0,
                consent_until: None,
                release_when_idle: true,
                ui_open: false,
                hold_until: Some(Instant::now() + INITIAL_SYNC_HOLD),
                idle_since: None,
                standby: false,
                standby_blocked: false,
                wake_commands: VecDeque::new(),
            }
            .run()
        })
        .expect("failed to start the headset session thread");
    handle
}

pub fn spawn_demo(on_change: impl Fn(&Snapshot) + Send + 'static) -> Handle {
    let (tx, rx) = mpsc::channel();
    let handle = Handle { tx };
    thread::Builder::new()
        .name("demo-session".into())
        .spawn(move || {
            let mut snap = demo_snapshot(1);
            on_change(&Snapshot {
                phase: Phase::Connecting,
                device_name: Some("WH-1000XM4".into()),
                ..Snapshot::default()
            });
            thread::sleep(Duration::from_millis(900));
            on_change(&snap);
            for message in rx {
                if let Msg::Command(command) = message {
                    apply_demo(&mut snap, command);
                    on_change(&snap);
                }
            }
        })
        .expect("failed to start the demo session thread");
    handle
}

pub fn demo_snapshot(connections: u64) -> Snapshot {
    let mut snap = Snapshot {
        phase: Phase::Connected,
        device_name: Some("WH-1000XM4".into()),
        device_address: None,
        model: Some("WH-1000XM4".into()),
        colour: Some(0x01),
        battery: Some(Battery { level: 80, charging: false }),
        noise: Some(NoiseState { mode: NoiseMode::NoiseCancelling, ambient_level: 12, focus_on_voice: false }),
        noise_modes: vec![NoiseMode::NoiseCancelling, NoiseMode::Ambient, NoiseMode::Off],
        min_ambient_level: 1,
        max_ambient_level: 20,
        focus_on_voice_available: true,
        eq: Some(EqState { preset: 0x00, clear_bass: Some(0), bands: vec![0; 5], range: 10 }),
        firmware: Some("2.5.0".into()),
        codec: Some("LDAC".into()),
        can_power_off: true,
        volume: Some(21),
        max_volume: v1::MAX_VOLUME,
        playback: Some(Playback::Paused),
        connection_mode: Some(ConnectionMode::SoundQuality),
        speak_to_chat_config: Some(SpeakToChatConfig {
            sensitivity: SpeakSensitivity::Auto,
            focus_on_voice: false,
            timeout: SpeakTimeout::Standard,
        }),
        auto_power_off: Some(0x00),
        auto_power_off_options: vec![0x00, 0x01, 0x02, 0x03, 0x10, 0x11],
        optimizer: Some(Optimizer {
            available: true,
            seconds: 13,
            fit_measured: true,
            pressure: Some(10),
            ..Optimizer::default()
        }),
        assignments: vec![Assignment {
            key: "custom".into(),
            button: true,
            function: "noise_control".into(),
            options: ["noise_control", "google_assistant", "amazon_alexa"].map(String::from).to_vec(),
        }],
        multipoint_available: true,
        control_active: true,
        devices: Some(DeviceManagementState {
            max_paired: 8,
            max_connected: 2,
            pairing_mode: false,
            busy: false,
            devices: vec![
                PairedDevice {
                    mac: "2C:7B:A0:6B:ED:FF".into(),
                    name: "This PC".into(),
                    connected: true,
                    playback: true,
                },
                PairedDevice {
                    mac: "44:1B:88:69:40:80".into(),
                    name: "iPad".into(),
                    connected: true,
                    playback: false,
                },
                PairedDevice {
                    mac: "A4:F8:41:20:7B:AA".into(),
                    name: "iPhone".into(),
                    connected: false,
                    playback: false,
                },
            ],
        }),
        connections,
        ..Snapshot::default()
    };
    for (id, on) in [
        (Switch::Upscaling, true),
        (Switch::SpeakToChat, false),
        (Switch::PauseWhenRemoved, true),
        (Switch::TouchPanel, true),
        (Switch::Multipoint, false),
        (Switch::VoiceGuidance, true),
    ] {
        snap.set_switch(id, on);
    }
    snap
}

fn apply_demo(snap: &mut Snapshot, command: Command) {
    let connected = snap.phase == Phase::Connected;
    let command_starts = command == Command::StartOptimizer;
    match command {
        Command::Connect if !connected => *snap = demo_snapshot(snap.connections + 1),
        Command::Disconnect | Command::PowerOff if connected => {
            *snap = Snapshot {
                phase: Phase::Disconnected,
                device_name: Some("WH-1000XM4".into()),
                connections: snap.connections,
                ..Snapshot::default()
            };
        }
        _ if !connected => {}
        Command::SetNoise(state) => snap.noise = Some(state),
        Command::SetEqPreset(preset) => {
            if let Some(eq) = snap.eq.as_mut() {
                eq.preset = preset;
            }
        }
        Command::SetEqBands { clear_bass, bands } => {
            if let Some(eq) = snap.eq.as_mut() {
                eq.preset = if eq_preset_is_editable(eq.preset) { eq.preset } else { EQ_MANUAL };
                eq.clear_bass = clear_bass;
                eq.bands = bands;
            }
        }
        Command::SetVolume(volume) => snap.volume = Some(volume.min(snap.max_volume)),
        Command::Transport(Transport::Play) => snap.playback = Some(Playback::Playing),
        Command::Transport(Transport::Pause) => snap.playback = Some(Playback::Paused),
        Command::SetSwitch(id, on) => snap.set_switch(id, on),
        Command::SetConnectionMode(mode) => snap.connection_mode = Some(mode),
        Command::SetSpeakToChatConfig(cfg) => snap.speak_to_chat_config = Some(cfg),
        Command::SetAutoPowerOff(choice) => snap.auto_power_off = Some(choice),
        Command::StartOptimizer | Command::CancelOptimizer => {
            if let Some(optimizer) = snap.optimizer.as_mut() {
                optimizer.phase =
                    if command_starts { OptimizerPhase::Finished } else { OptimizerPhase::Idle };
            }
        }
        Command::SetAssignment { key, function } => {
            if let Some(shown) = snap
                .assignments
                .iter_mut()
                .find(|shown| shown.key == key && shown.options.contains(&function))
            {
                shown.function = function;
            }
        }
        Command::SetPairingMode(on) => {
            if let Some(dm) = snap.devices.as_mut() {
                dm.pairing_mode = on;
            }
        }
        Command::SetDeviceAction { action, mac } => {
            if let Some(dm) = snap.devices.as_mut() {
                match action {
                    PeripheralAction::Connect => {
                        if let Some(d) = dm.devices.iter_mut().find(|d| d.mac == mac) {
                            d.connected = true;
                        }
                    }
                    PeripheralAction::Disconnect => {
                        if let Some(d) = dm.devices.iter_mut().find(|d| d.mac == mac) {
                            d.connected = false;
                            d.playback = false;
                        }
                    }
                    PeripheralAction::Unpair => {
                        dm.devices.retain(|d| d.mac != mac);
                    }
                }
            }
        }
        Command::RetryControlLink
        | Command::SetReleaseWhenIdle(_)
        | Command::SetUiOpen(_)
        | Command::HoldControlFor(_)
        | Command::Transport(_)
        | Command::AnswerAlert { .. }
        | Command::ReadOptimizerResult
        | Command::Connect
        | Command::Rescan
        | Command::SystemSuspend
        | Command::SystemResume
        | Command::Disconnect
        | Command::PowerOff => {}
    }
}

enum LinkError {
    Closed(String),
    NoAck,
    Suspended,
}

impl LinkError {
    fn describe(&self) -> String {
        match self {
            LinkError::Closed(why) => why.clone(),
            LinkError::NoAck => "the headset stopped acknowledging commands".into(),
            LinkError::Suspended => "Windows is entering sleep".into(),
        }
    }
}

type LinkResult<T> = Result<T, LinkError>;

#[derive(Default)]
struct V1Link {
    functions: Vec<u8>,
    noise: Option<v1::NoiseKind>,
    wind_mode: bool,
}

impl V1Link {
    fn may_have(&self, function: u8) -> bool {
        self.functions.is_empty() || self.functions.contains(&function)
    }

    fn has(&self, function: u8) -> bool {
        self.functions.contains(&function)
    }
}

struct Conn {
    link: Box<dyn Link>,
    id: u64,
    seq: u8,
    acked: bool,
    awaiting: Option<(u8, u8)>,
    answered: bool,
    suppress_eq_events: bool,
    got_protocol_info: bool,
    support_functions: Option<Vec<u8>>,
    general: Vec<(u8, Switch)>,
    described: Vec<u8>,
    button: Option<(u8, Vec<String>)>,
    v1: V1Link,
}

fn switch_command(conn: &Conn, id: Switch, on: bool) -> Option<(u8, Vec<u8>)> {
    let slot = conn.general.iter().find(|(_, switch)| *switch == id).map(|(slot, _)| *slot);
    Some(match id {
        Switch::TouchPanel | Switch::Multipoint | Switch::Sidetone => {
            (TYPE_DATA_MDR, v1::set_general_setting(slot?, on))
        }
        Switch::Upscaling => (TYPE_DATA_MDR, v1::set_upscaling(on)),
        Switch::SpeakToChat => (TYPE_DATA_MDR, v1::set_speak_to_chat(on)),
        Switch::PauseWhenRemoved => (TYPE_DATA_MDR, v1::set_pause_when_removed(on)),
        Switch::VoiceGuidance => (TYPE_DATA_MDR_NO2, v1::set_voice_guidance(on)),
    })
}

enum ServeOutcome {
    Ended(String),
    Yielded,
    Suspended,
}

enum StandbyWake {
    Continue,
    Acquire,
    Disconnect,
    Suspend,
}

struct Session {
    bluetooth: Box<dyn Bluetooth>,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    on_change: Box<dyn Fn(&Snapshot) + Send>,
    snap: Snapshot,
    published: Option<Snapshot>,
    device: Option<Box<dyn Headset>>,
    queue: VecDeque<Command>,
    hold_off: bool,
    suspended: bool,
    next_link_id: u64,
    arrival: Arrival,
    connections: u64,
    consent_until: Option<Instant>,
    release_when_idle: bool,
    ui_open: bool,
    hold_until: Option<Instant>,
    idle_since: Option<Instant>,
    standby: bool,
    standby_blocked: bool,
    wake_commands: VecDeque<Command>,
}

impl Session {
    fn publish(&mut self) {
        self.snap.connections = self.connections;
        if self.published.as_ref() != Some(&self.snap) {
            self.published = Some(self.snap.clone());
            (self.on_change)(&self.snap);
        }
    }

    fn set_phase(&mut self, phase: Phase) {
        self.snap.phase = phase;
        self.publish();
    }

    fn clear_live(&mut self) {
        let keep_name = self.snap.device_name.take();
        let keep_address = self.snap.device_address.take();
        let keep_notice = self.snap.notice.take();
        self.snap = Snapshot {
            phase: self.snap.phase,
            device_name: keep_name,
            device_address: keep_address,
            notice: keep_notice,
            ..Snapshot::default()
        };
    }

    fn should_hold_control(&self) -> bool {
        !self.release_when_idle || self.ui_open || self.hold_until.is_some_and(|until| Instant::now() < until)
    }

    fn apply_meta_command(&mut self, command: Command) -> Option<Command> {
        match command {
            Command::SetReleaseWhenIdle(enabled) => {
                self.release_when_idle = enabled;
                if !enabled {
                    self.standby = false;
                    self.standby_blocked = false;
                }
                None
            }
            Command::SetUiOpen(open) => {
                self.ui_open = open;
                if open {
                    self.standby = false;
                    self.standby_blocked = false;
                }
                None
            }
            Command::HoldControlFor(duration) => {
                let target = Instant::now() + duration;
                self.hold_until = Some(self.hold_until.map_or(target, |cur| cur.max(target)));
                self.standby = false;
                self.standby_blocked = false;
                None
            }
            Command::RetryControlLink => {
                self.snap.notice = None;
                self.hold_until = Some(Instant::now() + INITIAL_SYNC_HOLD);
                self.standby = false;
                self.standby_blocked = false;
                None
            }
            other => Some(other),
        }
    }

    fn wait_while_suspended(&mut self) -> bool {
        crate::log!("Session paused for Windows sleep");
        while self.suspended {
            match self.rx.recv() {
                Ok(Msg::Command(Command::SystemResume)) => {
                    self.suspended = false;
                }
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        crate::log!("Session resuming after Windows wake");
        // Let Windows Bluetooth stack stabilize before probing.
        let deadline = Instant::now() + WAKE_SETTLE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            match self.rx.recv_timeout(left) {
                Ok(Msg::Command(Command::SystemSuspend)) => {
                    self.suspended = true;
                    return self.wait_while_suspended();
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return true,
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn run(mut self) {
        self.bluetooth.init_thread();
        let mut last_scan: Option<Instant> = None;
        let mut failures: u32 = 0;
        loop {
            if self.suspended {
                if !self.wait_while_suspended() {
                    break;
                }
                failures = 0;
                last_scan = None;
            }

            if !self.bluetooth.radio_is_on() {
                self.device = None;
                self.arrival.gone();
                self.snap = Snapshot { phase: Phase::BluetoothOff, ..Snapshot::default() };
                self.publish();
                match self.idle(Duration::from_secs(3)) {
                    Some(Command::SystemSuspend) => self.suspended = true,
                    Some(Command::Rescan) => last_scan = None,
                    _ => {}
                }
                continue;
            }

            let stale = last_scan.is_none_or(|at| at.elapsed() > RESCAN_EVERY);
            let offline = self.device.as_ref().is_none_or(|d| !d.is_connected());
            if stale && offline {
                self.device = self.bluetooth.find_headset();
                last_scan = Some(Instant::now());
            }
            let Some(device) = self.device.as_ref() else {
                self.arrival.gone();
                self.snap = Snapshot { phase: Phase::NoDevice, ..Snapshot::default() };
                self.publish();
                match self.idle(Duration::from_secs(4)) {
                    Some(Command::Rescan) => last_scan = None,
                    Some(Command::SystemSuspend) => self.suspended = true,
                    _ => {}
                }
                continue;
            };
            self.snap.device_name = Some(device.name().to_owned());
            self.snap.device_address = Some(device.address());

            let connected = device.is_connected();
            if !connected {
                self.hold_off = false;
                self.standby = false;
                self.standby_blocked = false;
                self.idle_since = None;
                self.wake_commands.clear();
                failures = 0;
            }
            if !connected || self.hold_off {
                self.arrival.gone();
                self.set_phase(Phase::Disconnected);
                match self.idle(Duration::from_millis(1500)) {
                    Some(Command::Connect) => {
                        self.hold_off = false;
                        self.connect_audio();
                    }
                    Some(Command::Rescan) => last_scan = None,
                    Some(Command::SystemSuspend) => self.suspended = true,
                    _ => {}
                }
                continue;
            }

            if self.standby || self.standby_blocked {
                let mut last_battery_poll = Instant::now() - PASSIVE_POLL_EVERY;
                loop {
                    if !self.device.as_ref().is_some_and(|d| d.is_connected()) || self.hold_off {
                        self.standby = false;
                        self.standby_blocked = false;
                        self.clear_live();
                        break;
                    }
                    if last_battery_poll.elapsed() >= PASSIVE_POLL_EVERY {
                        last_battery_poll = Instant::now();
                        if let Some(level) = self.device.as_ref().and_then(|d| d.passive_battery()) {
                            match &mut self.snap.battery {
                                Some(bat) if bat.level != level => {
                                    bat.level = level;
                                    self.publish();
                                }
                                None => {
                                    self.snap.battery = Some(Battery { level, charging: false });
                                    self.publish();
                                }
                                _ => {}
                            }
                        }
                    }
                    if (!self.standby && !self.standby_blocked) || self.suspended {
                        break;
                    }
                    match self.standby_idle(Duration::from_millis(1200)) {
                        StandbyWake::Continue => {}
                        StandbyWake::Suspend => {
                            self.suspended = true;
                            break;
                        }
                        StandbyWake::Disconnect => {
                            self.disconnect_audio();
                            self.standby = false;
                            self.standby_blocked = false;
                            self.clear_live();
                            break;
                        }
                        StandbyWake::Acquire => break,
                    }
                }
                continue;
            }

            let was_standby = self.snap.phase == Phase::Connected;
            self.snap.notice = None;
            if !was_standby {
                self.set_phase(Phase::Connecting);
            }
            let device = self.device.as_ref().expect("checked above");
            match device.open() {
                Ok(link) => {
                    crate::log!("Control link open to {}", device.name());
                    match self.serve(link, was_standby) {
                        ServeOutcome::Suspended => {
                            self.suspended = true;
                            self.standby = false;
                            self.clear_live();
                            continue;
                        }
                        ServeOutcome::Yielded => {
                            crate::log!("Control link yielded while idle (Sound Connect sharing active)");
                            self.standby = true;
                            self.standby_blocked = false;
                            self.idle_since = None;
                            self.snap.control_active = false;
                            self.publish();
                            continue;
                        }
                        ServeOutcome::Ended(ended) => {
                            crate::log!("Control link ended: {ended}");
                            let was_working = self.snap.phase == Phase::Connected;
                            if was_working {
                                self.arrival.lost(Instant::now());
                            }
                            failures = if was_working { 0 } else { failures + 1 };
                        }
                    }
                }
                Err(e) => {
                    failures += 1;
                    crate::log!("Could not open the control link: {e}");
                    if !self.should_hold_control() {
                        self.standby = true;
                        self.snap.control_active = false;
                        self.publish();
                        continue;
                    }
                    let busy_other = e.contains("already in use") || e.contains("10048") || failures >= 2;
                    if busy_other {
                        self.snap.notice = Some(
                            "Control link is in use by Sony Sound Connect on another device. \
                             Close Sound Connect there and tap Retry."
                                .into(),
                        );
                        self.standby_blocked = true;
                        self.snap.control_active = false;
                        self.publish();
                        continue;
                    }
                }
            }
            self.clear_live();
            if self.hold_off || self.suspended {
                continue;
            }
            if failures >= 3 {
                self.snap.notice = Some(
                    "Connected for audio, but the WH-1000XM4 isn't answering control requests. \
                     Close Sony Sound Connect on other devices, or turn the headphones off and on."
                        .into(),
                );
            }
            self.set_phase(Phase::Connecting);
            let backoff = Duration::from_millis(800 * 2u64.pow(failures.min(4)));
            match self.idle(backoff) {
                Some(Command::Disconnect) => self.disconnect_audio(),
                Some(Command::SystemSuspend) => self.suspended = true,
                _ => {}
            }
        }
    }

    fn idle(&mut self, duration: Duration) -> Option<Command> {
        let deadline = Instant::now() + duration;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(Msg::Command(c @ (Command::Connect | Command::Disconnect | Command::Rescan | Command::SystemSuspend))) => {
                    return Some(c);
                }
                Ok(Msg::Command(other)) => {
                    let _ = self.apply_meta_command(other);
                }
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    fn standby_idle(&mut self, duration: Duration) -> StandbyWake {
        let deadline = Instant::now() + duration;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return StandbyWake::Continue;
            }
            match self.rx.recv_timeout(left) {
                Ok(Msg::Command(Command::SystemSuspend)) => return StandbyWake::Suspend,
                Ok(Msg::Command(Command::Disconnect)) => return StandbyWake::Disconnect,
                Ok(Msg::Command(c)) => {
                    if let Some(cmd) = self.apply_meta_command(c) {
                        if !matches!(cmd, Command::Connect | Command::Rescan | Command::SystemResume) {
                            self.wake_commands.push_back(cmd);
                            let target = Instant::now() + Duration::from_secs(5);
                            self.hold_until = Some(self.hold_until.map_or(target, |cur| cur.max(target)));
                            self.standby = false;
                            self.standby_blocked = false;
                            return StandbyWake::Acquire;
                        }
                    } else if !self.standby && !self.standby_blocked {
                        return StandbyWake::Acquire;
                    }
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => return StandbyWake::Continue,
            }
        }
    }

    fn connect_audio(&mut self) {
        self.snap.pending = Some(Pending::ConnectingAudio);
        self.snap.notice = None;
        self.publish();
        let result = self.device.as_ref().map(|d| d.connect_audio());
        let name = self.snap.device_name.clone().unwrap_or_else(|| "WH-1000XM4".into());
        match result {
            Some(Ok(())) => {
                let deadline = Instant::now() + Duration::from_secs(10);
                while Instant::now() < deadline
                    && !self.device.as_ref().is_some_and(|d| d.is_connected())
                {
                    thread::sleep(Duration::from_millis(250));
                }
                if !self.device.as_ref().is_some_and(|d| d.is_connected()) {
                    self.snap.notice =
                        Some(format!("Couldn't reach {name}. Check that it's switched on and nearby."));
                }
            }
            Some(Err(message)) => self.snap.notice = Some(message),
            None => {}
        }
        self.snap.pending = None;
        self.publish();
    }

    fn disconnect_audio(&mut self) {
        self.snap.pending = Some(Pending::Disconnecting);
        self.publish();
        if let Some(Err(message)) = self.device.as_ref().map(|d| d.disconnect_audio()) {
            crate::log!("Disconnect request failed: {message}");
        }
        self.hold_off = true;
        self.snap.pending = None;
    }

    // ----- a live link -------------------------------------------------------

    fn serve(&mut self, link: Box<dyn Link>, was_standby: bool) -> ServeOutcome {
        self.next_link_id += 1;
        let id = self.next_link_id;
        let tx = self.tx.clone();
        let mut reassembler = Reassembler::default();
        link.listen(Box::new(move |incoming| match incoming {
            Incoming::Frame(frame) => {
                let _ = tx.send(Msg::Frame(id, frame));
            }
            Incoming::Bytes(bytes) => {
                for frame in reassembler.feed(&bytes) {
                    let _ = tx.send(Msg::Frame(id, frame));
                }
            }
            Incoming::Closed(why) => {
                let _ = tx.send(Msg::Closed(id, why));
            }
        }));

        let mut conn = Conn {
            link,
            id,
            seq: 0,
            acked: false,
            awaiting: None,
            answered: false,
            suppress_eq_events: false,
            got_protocol_info: false,
            support_functions: None,
            general: Vec::new(),
            described: Vec::new(),
            button: None,
            v1: V1Link::default(),
        };
        self.queue.clear();
        self.consent_until = None;
        self.idle_since = None;

        match self.handshake(&mut conn) {
            Ok(()) => {}
            Err(LinkError::Suspended) => return ServeOutcome::Suspended,
            Err(e) => return ServeOutcome::Ended(e.describe()),
        }
        self.snap.notice = None;
        self.snap.control_active = true;
        if !was_standby && self.arrival.back(Instant::now()) {
            self.connections += 1;
            crate::log!("WH-1000XM4 connected (connection {} since launch)", self.connections);
        }
        self.set_phase(Phase::Connected);

        match self.learn_extras(&mut conn) {
            Ok(()) => {}
            Err(LinkError::Suspended) => return ServeOutcome::Suspended,
            Err(e) => return ServeOutcome::Ended(e.describe()),
        }
        while let Some(woke) = self.wake_commands.pop_front() {
            self.queue.push_back(woke);
        }
        self.publish();

        let mut last_refresh = Instant::now();
        loop {
            while let Some(command) = self.next_command() {
                if matches!(command, Command::SystemSuspend) {
                    return ServeOutcome::Suspended;
                }
                match self.execute(&mut conn, command) {
                    Ok(true) => {}
                    Ok(false) => return ServeOutcome::Ended("ended on request".into()),
                    Err(LinkError::Suspended) => return ServeOutcome::Suspended,
                    Err(e) => return ServeOutcome::Ended(e.describe()),
                }
                self.publish();
            }
            let optimizer_active = self
                .snap
                .optimizer
                .as_ref()
                .is_some_and(|o| !matches!(o.phase, OptimizerPhase::Idle | OptimizerPhase::Finished));
            let pairing_active = self
                .snap
                .devices
                .as_ref()
                .is_some_and(|d| d.pairing_mode || d.busy);
            if !self.should_hold_control() && self.queue.is_empty() && !optimizer_active && !pairing_active {
                let since = *self.idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= IDLE_RELEASE_GRACE {
                    return ServeOutcome::Yielded;
                }
            } else {
                self.idle_since = None;
            }
            if last_refresh.elapsed() > REFRESH_EVERY {
                last_refresh = Instant::now();
                match self.refresh(&mut conn) {
                    Ok(()) => {}
                    Err(LinkError::Suspended) => return ServeOutcome::Suspended,
                    Err(e) => return ServeOutcome::Ended(e.describe()),
                }
            }
            match self.pump(&mut conn, Duration::from_secs(1), true, |_, _| false) {
                Ok(_) => {}
                Err(LinkError::Suspended) => return ServeOutcome::Suspended,
                Err(e) => return ServeOutcome::Ended(e.describe()),
            }
            if !self.device.as_ref().is_some_and(|d| d.is_connected()) {
                return ServeOutcome::Ended("the headset disconnected".into());
            }
        }
    }

    fn handshake(&mut self, conn: &mut Conn) -> LinkResult<()> {
        self.send(conn, &v1::get_protocol_info())?;
        self.pump(conn, Duration::from_millis(1500), false, |c, _| c.got_protocol_info)?;

        self.send_optional(conn, &v1::get_support_functions())?;
        self.pump(conn, Duration::from_millis(1500), false, |c, _| c.support_functions.is_some())?;
        let functions = conn.support_functions.clone().unwrap_or_default();
        if functions.is_empty() {
            crate::log!("The headset did not list its functions; assuming WH-1000XM4 defaults");
        } else {
            crate::log!("Headset functions: {functions:02x?}");
        }

        conn.v1.noise = if functions.is_empty() {
            Some(v1::NoiseKind::Both)
        } else {
            v1::NoiseKind::for_functions(&functions)
        };
        conn.v1.functions = functions;
        let kind = conn.v1.noise;
        self.snap.noise_modes = match (kind, conn.v1.wind_mode) {
            (None, _) => Vec::new(),
            (Some(v1::NoiseKind::CancellingOnly), _) => vec![NoiseMode::NoiseCancelling, NoiseMode::Off],
            (Some(v1::NoiseKind::AmbientOnly), _) => vec![NoiseMode::Ambient, NoiseMode::Off],
            (Some(v1::NoiseKind::Both), true) => {
                vec![NoiseMode::NoiseCancelling, NoiseMode::Wind, NoiseMode::Ambient, NoiseMode::Off]
            }
            (Some(v1::NoiseKind::Both), false) => {
                vec![NoiseMode::NoiseCancelling, NoiseMode::Ambient, NoiseMode::Off]
            }
        };
        let ambient = matches!(kind, Some(v1::NoiseKind::Both | v1::NoiseKind::AmbientOnly));
        self.snap.min_ambient_level = if ambient { v1::MIN_AMBIENT_LEVEL } else { 0 };
        self.snap.max_ambient_level = if ambient { v1::DEFAULT_MAX_AMBIENT_LEVEL } else { 0 };
        self.snap.focus_on_voice_available = ambient;
        self.snap.can_power_off = conn.v1.has(v1::function::POWER_OFF);
        if let Some(kind) = kind {
            self.send_optional(conn, &v1::get_noise_capability(kind))?;
        }

        for query in self.state_queries(conn, true) {
            self.send_optional(conn, &query)?;
        }
        self.pump(conn, Duration::from_millis(1200), false, |_, snap| {
            snap.battery.is_some() && (snap.noise.is_some() || snap.noise_modes.is_empty())
        })?;
        Ok(())
    }

    fn learn_extras(&mut self, conn: &mut Conn) -> LinkResult<()> {
        let functions = conn.v1.functions.clone();
        let has = |function: u8| functions.contains(&function);

        self.send_optional(conn, &v1::get_series_and_colour())?;
        if has(v1::function::PLAYBACK_CONTROLLER) {
            self.snap.max_volume = v1::MAX_VOLUME;
            self.snap.playback = Some(Playback::Unknown);
            self.send_optional(conn, &v1::get_volume())?;
            self.send_optional(conn, &v1::get_playback())?;
        }
        if has(v1::function::CONNECTION_MODE) {
            self.send_optional(conn, &v1::get_connection_mode())?;
        }
        if has(v1::function::UPSCALING) {
            self.send_optional(conn, &v1::get_upscaling())?;
        }
        if has(v1::function::SMART_TALKING_MODE) {
            self.send_optional(conn, &v1::get_speak_to_chat())?;
            self.send_optional(conn, &v1::get_speak_to_chat_config())?;
        }
        if has(v1::function::CONTROL_BY_WEARING) {
            self.send_optional(conn, &v1::get_pause_when_removed())?;
        }
        if has(v1::function::AUTO_POWER_OFF) {
            self.send_optional(conn, &v1::get_auto_power_off_options())?;
            self.send_optional(conn, &v1::get_auto_power_off())?;
        }
        if has(v1::function::NC_OPTIMIZER) {
            self.snap.optimizer = Some(Optimizer::default());
            self.send_optional(conn, &v1::get_optimizer_time())?;
            self.send_optional(conn, &v1::get_optimizer_status())?;
            self.send_optional(conn, &v1::get_optimizer_result())?;
        }
        for slot in v1::function::GENERAL_SETTINGS {
            if has(slot) {
                self.learn_general_setting(
                    conn,
                    slot,
                    &v1::get_general_setting_info(slot),
                    &v1::get_general_setting(slot),
                )?;
            }
        }
        if has(v1::function::PAIRING_DEVICE_MANAGEMENT) {
            self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_capability())?;
            self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_status())?;
            self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_param())?;
        }
        if has(v1::function::VOICE_GUIDANCE) {
            self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_voice_guidance())?;
        }
        // Enable fixed-message alerts (ACK-only; required so Multipoint changes confirm cleanly).
        self.tell_optional(conn, &v1::set_alert_status(true))?;
        Ok(())
    }

    fn learn_general_setting(
        &mut self,
        conn: &mut Conn,
        slot: u8,
        describe: &[u8],
        read: &[u8],
    ) -> LinkResult<()> {
        self.send_optional(conn, describe)?;
        self.pump(conn, Duration::from_millis(600), false, |c, _| c.described.contains(&slot))?;
        let is_button = conn.button.as_ref().is_some_and(|(known, _)| *known == slot);
        if is_button || conn.general.iter().any(|(known, _)| *known == slot) {
            self.send_optional(conn, &v1::get_general_setting_status(slot))?;
            self.send_optional(conn, read)?;
        }
        Ok(())
    }

    fn state_queries(&self, conn: &Conn, everything: bool) -> Vec<Vec<u8>> {
        let mut queries = Vec::new();
        let link = &conn.v1;
        if link.may_have(v1::function::BATTERY_LEVEL) {
            queries.push(v1::get_battery());
        }
        if let Some(kind) = link.noise {
            queries.push(v1::get_noise(kind));
        }
        if everything {
            queries.insert(0, v1::get_model_name());
            if link.may_have(v1::function::PRESET_EQ)
                || link.has(v1::function::PRESET_EQ_NONCUSTOMIZABLE)
            {
                queries.push(v1::get_eq());
            }
            queries.push(v1::get_firmware_version());
        }
        queries.push(v1::get_codec());
        queries
    }

    fn refresh(&mut self, conn: &mut Conn) -> LinkResult<()> {
        let mut queries = self.state_queries(conn, false).into_iter();
        if let Some(first) = queries.next() {
            self.ask_as(conn, TYPE_DATA_MDR, &first)?;
        }
        for query in queries {
            self.send_optional(conn, &query)?;
        }
        Ok(())
    }

    fn next_command(&mut self) -> Option<Command> {
        loop {
            let command = self.queue.pop_front()?;
            let superseded = match &command {
                Command::SetNoise(_) => self.queue.iter().any(|c| matches!(c, Command::SetNoise(_))),
                Command::SetVolume(_) => self.queue.iter().any(|c| matches!(c, Command::SetVolume(_))),
                Command::SetEqBands { .. } => self
                    .queue
                    .iter()
                    .any(|c| matches!(c, Command::SetEqBands { .. } | Command::SetEqPreset(_))),
                _ => false,
            };
            if !superseded {
                return Some(command);
            }
        }
    }

    fn execute(&mut self, conn: &mut Conn, command: Command) -> LinkResult<bool> {
        let starts = command == Command::StartOptimizer;
        match command {
            Command::SetNoise(state) if self.snap.noise_modes.contains(&state.mode) => {
                let (min, max) = (self.snap.min_ambient_level, self.snap.max_ambient_level);
                let state = NoiseState {
                    ambient_level: if max == 0 { 0 } else { state.ambient_level.clamp(min, max) },
                    focus_on_voice: state.focus_on_voice && self.snap.focus_on_voice_available,
                    ..state
                };
                let payload = v1::set_noise(conn.v1.noise.unwrap_or_default(), state, conn.v1.wind_mode);
                self.snap.noise = Some(state);
                self.publish();
                self.send(conn, &payload)?;
            }
            Command::SetEqPreset(preset) if self.snap.eq.is_some() => {
                let (set, get) = (v1::set_eq_preset(preset), v1::get_eq());
                if let Some(eq) = self.snap.eq.as_mut() {
                    eq.preset = preset;
                }
                self.publish();
                self.send(conn, &set)?;
                self.send_optional(conn, &get)?;
            }
            Command::SetEqBands { clear_bass, bands } => {
                let Some(shown) = self.snap.eq.clone() else { return Ok(true) };
                let preset = if eq_preset_is_editable(shown.preset) { shown.preset } else { EQ_MANUAL };
                let switching_preset = preset != shown.preset;
                let range = shown.range.max(1);
                let clear_bass = clear_bass.map(|bass| bass.clamp(-range, range));
                let bands: Vec<i8> = bands.iter().map(|band| (*band).clamp(-range, range)).collect();
                let Ok(five) = <[i8; 5]>::try_from(bands.as_slice()) else { return Ok(true) };
                let payload = v1::set_eq_bands(clear_bass.unwrap_or(0), &five);
                self.snap.eq = Some(EqState { preset, clear_bass, bands, range: shown.range });
                self.publish();
                if switching_preset {
                    // Selecting Manual/Custom reloads the headset's old saved slot and emits 0x59;
                    // suppress transient Eq events and drain with get_eq before writing new bands.
                    conn.suppress_eq_events = true;
                    let switch_res = self
                        .send(conn, &v1::set_eq_preset(preset))
                        .and_then(|()| self.send_optional(conn, &v1::get_eq()));
                    conn.suppress_eq_events = false;
                    switch_res?;
                }
                self.send(conn, &payload)?;
                if switching_preset
                    && !self.queue.iter().any(|c| matches!(c, Command::SetEqBands { .. } | Command::SetEqPreset(_)))
                {
                    self.send_optional(conn, &v1::get_eq())?;
                }
            }
            Command::SetVolume(volume) if self.snap.playback.is_some() => {
                let volume = volume.min(self.snap.max_volume);
                self.snap.volume = Some(volume);
                self.publish();
                self.send(conn, &v1::set_volume(volume))?;
            }
            Command::Transport(control) if self.snap.playback.is_some() => {
                self.send(conn, &v1::transport(control))?;
                match control {
                    Transport::Play => self.snap.playback = Some(Playback::Playing),
                    Transport::Pause => self.snap.playback = Some(Playback::Paused),
                    Transport::Next | Transport::Previous => {}
                }
            }
            Command::SetSwitch(id, on) if self.snap.switch(id).is_some() => {
                let Some((kind, payload)) = switch_command(conn, id, on) else { return Ok(true) };
                if id == Switch::Multipoint {
                    self.consent_until = Some(Instant::now() + CONSENT_WINDOW);
                    self.hold_until = Some(Instant::now() + Duration::from_secs(6));
                }
                self.snap.set_switch(id, on);
                self.publish();
                self.send_as(conn, kind, &payload)?;
                if id == Switch::Multipoint {
                    // Wait briefly so any confirmation alert (0x99) triggers immediate AnswerAlert wakeup.
                    let _ = self.pump(conn, Duration::from_millis(450), true, |_, _| false);
                    if let Some(slot) = conn.general.iter().find(|(_, s)| *s == Switch::Multipoint).map(|(slot, _)| *slot) {
                        self.send_optional(conn, &v1::get_general_setting(slot))?;
                    }
                    if conn.v1.has(v1::function::PAIRING_DEVICE_MANAGEMENT) {
                        self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_param())?;
                    }
                }
            }
            Command::SetConnectionMode(mode) if self.snap.connection_mode.is_some() => {
                self.consent_until = Some(Instant::now() + CONSENT_WINDOW);
                self.snap.connection_mode = Some(mode);
                self.publish();
                self.send(conn, &v1::set_connection_mode(mode))?;
            }
            Command::SetSpeakToChatConfig(cfg) if self.snap.speak_to_chat_config.is_some() => {
                self.snap.speak_to_chat_config = Some(cfg);
                self.publish();
                self.send(conn, &v1::set_speak_to_chat_config(cfg))?;
            }
            Command::SetAutoPowerOff(choice) if self.snap.auto_power_off_options.contains(&choice) => {
                self.snap.auto_power_off = Some(choice);
                self.publish();
                self.send(conn, &v1::set_auto_power_off(choice))?;
            }
            Command::AnswerAlert { message, yes } => {
                self.tell_optional(conn, &v1::answer_alert(message, yes))?;
                if matches!(message, 0x06 | 0x07) {
                    if let Some(slot) = conn.general.iter().find(|(_, s)| *s == Switch::Multipoint).map(|(slot, _)| *slot) {
                        let _ = self.send_optional(conn, &v1::get_general_setting(slot));
                    }
                }
            }
            Command::SetPairingMode(on) if self.snap.devices.is_some() => {
                self.send_as(conn, TYPE_DATA_MDR_NO2, &v1::set_pairing_mode(on))?;
                self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_status())?;
            }
            Command::SetDeviceAction { action, mac } if self.snap.devices.is_some() => {
                if let Some(payload) = v1::set_peripheral_action(action, &mac) {
                    if let Some(dm) = self.snap.devices.as_mut() {
                        dm.busy = true;
                    }
                    self.publish();
                    self.send_as(conn, TYPE_DATA_MDR_NO2, &payload)?;
                    self.send_optional_as(conn, TYPE_DATA_MDR_NO2, &v1::get_peripheral_param())?;
                    if let Some(dm) = self.snap.devices.as_mut() {
                        dm.busy = false;
                    }
                }
            }
            Command::SetReleaseWhenIdle(_)
            | Command::SetUiOpen(_)
            | Command::HoldControlFor(_)
            | Command::RetryControlLink => {
                let _ = self.apply_meta_command(command);
            }
            Command::PowerOff if self.snap.can_power_off => {
                self.send(conn, &v1::power_off())?;
                self.hold_off = true;
                return Ok(false);
            }
            Command::StartOptimizer | Command::CancelOptimizer if self.snap.optimizer.is_some() => {
                self.send(conn, &v1::set_optimizer(starts))?;
                self.send_optional(conn, &v1::get_optimizer_status())?;
            }
            Command::ReadOptimizerResult => {
                self.send_optional(conn, &v1::get_optimizer_result())?;
            }
            Command::SetAssignment { key, function } => {
                let Some((slot, jobs)) = conn.button.as_ref() else { return Ok(true) };
                if key != assign::key_name(CUSTOM_KEY) {
                    return Ok(true);
                }
                let Some(index) = jobs.iter().position(|job| job == &function) else { return Ok(true) };
                let payload = v1::set_general_setting_choice(*slot, index as u8);
                self.consent_until = Some(Instant::now() + CONSENT_WINDOW);
                if let Some(shown) = self.snap.assignments.first_mut() {
                    shown.function = function;
                }
                self.publish();
                self.send_as(conn, TYPE_DATA_MDR, &payload)?;
            }
            Command::Disconnect => {
                self.disconnect_audio();
                return Ok(false);
            }
            Command::SystemSuspend => return Err(LinkError::Suspended),
            Command::Connect
            | Command::Rescan
            | Command::SystemResume
            | Command::SetNoise(_)
            | Command::SetEqPreset(_)
            | Command::SetVolume(_)
            | Command::Transport(_)
            | Command::SetSwitch(..)
            | Command::SetConnectionMode(_)
            | Command::SetSpeakToChatConfig(_)
            | Command::SetAutoPowerOff(_)
            | Command::StartOptimizer
            | Command::CancelOptimizer
            | Command::SetPairingMode(_)
            | Command::SetDeviceAction { .. }
            | Command::PowerOff => {}
        }
        Ok(true)
    }

    fn apply(&mut self, conn: &mut Conn, event: Event) {
        match event {
            Event::ProtocolInfo { .. } => conn.got_protocol_info = true,
            Event::SupportFunctions(functions) => conn.support_functions = Some(functions),
            Event::ModelName(name) => self.snap.model = Some(name),
            Event::ModelColour(colour) => self.snap.colour = Some(colour),
            Event::Battery(battery) => self.snap.battery = Some(battery),
            Event::NoiseCapability(capability) => {
                self.snap.noise_modes = capability.modes;
                self.snap.min_ambient_level = capability.max_ambient_level.min(v1::MIN_AMBIENT_LEVEL);
                self.snap.max_ambient_level = capability.max_ambient_level;
                self.snap.focus_on_voice_available = capability.focus_on_voice;
                conn.v1.wind_mode = capability.wind_mode;
            }
            Event::Noise(mut state) => {
                let (min, max) = (self.snap.min_ambient_level, self.snap.max_ambient_level);
                if max == 0 {
                    state.ambient_level = 0;
                } else {
                    if state.ambient_level < min {
                        state.ambient_level = self
                            .snap
                            .noise
                            .map(|n| n.ambient_level)
                            .filter(|level| *level >= min)
                            .unwrap_or(max.div_ceil(2).max(min));
                    }
                    state.ambient_level = state.ambient_level.min(max);
                }
                self.snap.noise = Some(state);
            }
            Event::Eq(mut eq) => {
                if conn.suppress_eq_events {
                    return;
                }
                if eq.bands.is_empty() {
                    if eq.preset == 0x00 {
                        if let Some(previous) = &self.snap.eq {
                            eq.bands = vec![0; previous.bands.len()];
                            eq.clear_bass = previous.clear_bass.map(|_| 0);
                        }
                    } else if let Some(previous) = &self.snap.eq {
                        eq.bands = previous.bands.clone();
                        eq.clear_bass = previous.clear_bass;
                    }
                }
                self.snap.eq = Some(eq);
            }
            Event::Firmware(version) => self.snap.firmware = Some(version),
            Event::Codec(codec) => self.snap.codec = Some(codec.into()),
            Event::Volume(volume) => self.snap.volume = Some(volume),
            Event::Playback(playback) => self.snap.playback = Some(playback),
            Event::Switch(id, on) => self.snap.set_switch(id, on),
            Event::ConnectionMode(mode) => self.snap.connection_mode = Some(mode),
            Event::SpeakToChatConfig(cfg) => self.snap.speak_to_chat_config = Some(cfg),
            Event::AutoPowerOff(choice) => {
                self.snap.auto_power_off = Some(choice);
                if !self.snap.auto_power_off_options.contains(&choice) {
                    self.snap.auto_power_off_options.push(choice);
                    self.snap.auto_power_off_options.sort_unstable();
                }
            }
            Event::AutoPowerOffOptions(options) => {
                let current = self.snap.auto_power_off;
                self.snap.auto_power_off_options = options;
                if let Some(choice) = current.filter(|c| !self.snap.auto_power_off_options.contains(c)) {
                    self.snap.auto_power_off_options.push(choice);
                    self.snap.auto_power_off_options.sort_unstable();
                }
            }
            Event::GeneralSettingInfo { slot, name, boolean } => {
                conn.described.push(slot);
                match Switch::from_general_setting(&name) {
                    Some(switch) if boolean => conn.general.push((slot, switch)),
                    _ if name == BUTTON_SETTING => {}
                    _ => crate::log!("General setting {slot:#04x} is {name}, which the app has no control for"),
                }
            }
            Event::GeneralSettingList { slot, name, options } => {
                if name == BUTTON_SETTING {
                    conn.button = Some((slot, options.iter().map(|o| assign::element_name(o)).collect()));
                }
            }
            Event::GeneralSettingChoice { slot, index } => {
                let jobs = conn.button.as_ref().filter(|(known, _)| *known == slot).map(|(_, jobs)| jobs);
                if let Some((jobs, job)) = jobs.and_then(|jobs| Some((jobs, jobs.get(index as usize)?))) {
                    self.snap.assignments = vec![Assignment {
                        key: assign::key_name(CUSTOM_KEY),
                        button: true,
                        function: job.clone(),
                        options: jobs.clone(),
                    }];
                }
            }
            Event::OptimizerTime(seconds) => {
                self.snap.optimizer.get_or_insert_with(Optimizer::default).seconds = seconds;
            }
            Event::OptimizerStatus { available, phase } => {
                let optimizer = self.snap.optimizer.get_or_insert_with(Optimizer::default);
                let just_finished = phase == OptimizerPhase::Finished && optimizer.phase != phase;
                optimizer.available = available;
                optimizer.phase = phase;
                if just_finished {
                    self.queue.push_back(Command::ReadOptimizerResult);
                }
            }
            Event::OptimizerResult { fit_measured, pressure } => {
                let optimizer = self.snap.optimizer.get_or_insert_with(Optimizer::default);
                optimizer.fit_measured = fit_measured;
                optimizer.pressure = pressure;
            }
            Event::GeneralSetting { slot, on } => {
                if let Some((_, switch)) = conn.general.iter().find(|(known, _)| *known == slot) {
                    self.snap.set_switch(*switch, on);
                }
            }
            Event::GeneralSettingAvailable { slot, available } => {
                if conn.general.iter().any(|(known, sw)| *known == slot && *sw == Switch::Multipoint) {
                    self.snap.multipoint_available = available;
                }
            }
            Event::PeripheralCapability { max_paired, max_connected } => {
                let dm = self.snap.devices.get_or_insert_with(DeviceManagementState::default);
                dm.max_paired = max_paired;
                dm.max_connected = max_connected;
            }
            Event::PeripheralPairingMode(on) => {
                let dm = self.snap.devices.get_or_insert_with(DeviceManagementState::default);
                dm.pairing_mode = on;
            }
            Event::PairedDevices(devices) => {
                let dm = self.snap.devices.get_or_insert_with(DeviceManagementState::default);
                dm.devices = devices;
                dm.busy = false;
            }
            Event::PeripheralActionResult { action, result, mac } => {
                if let Some(dm) = self.snap.devices.as_mut() {
                    dm.busy = false;
                }
                let ok = matches!(result, 0x00 | 0x10 | 0x20 | 0x30);
                if !ok {
                    crate::log!("Peripheral {action:?} for {mac} returned status {result:#04x}");
                }
            }
            Event::Alert { message, wants_choice } => {
                let agreed = self.consent_until.take().is_some_and(|until| Instant::now() < until);
                let yes = !wants_choice || agreed;
                crate::log!(
                    "The headset raised alert {message:#04x} (asks for a choice: {wants_choice}); answering {}",
                    if yes { "yes" } else { "no" }
                );
                self.queue.push_back(Command::AnswerAlert { message, yes });
            }
            Event::Ignored => {}
        }
    }

    fn on_frame(&mut self, conn: &mut Conn, frame: Frame) -> LinkResult<()> {
        if frame.is_ack() {
            conn.seq = frame.seq;
            conn.acked = true;
            return Ok(());
        }
        if !frame.is_data() {
            return Ok(());
        }
        conn.link.send(&pack(TYPE_ACK, 1u8.wrapping_sub(frame.seq), &[])).map_err(LinkError::Closed)?;
        if tracing() {
            crate::log!("< table {} {:02x?}", if frame.kind == TYPE_DATA_MDR_NO2 { 2 } else { 1 }, frame.payload);
        }
        if conn.awaiting.is_some_and(|(kind, command)| frame.kind == kind && frame.payload.first() == Some(&command)) {
            conn.answered = true;
        }
        let events = v1::parse(frame.kind, &frame.payload);
        if events.is_empty() {
            crate::log!("Unhandled message {:02x?}", frame.payload);
        }
        for event in events {
            self.apply(conn, event);
        }
        if self.snap.phase == Phase::Connected {
            self.publish();
        }
        Ok(())
    }

    fn pump(
        &mut self,
        conn: &mut Conn,
        timeout: Duration,
        yield_on_command: bool,
        done: impl Fn(&Conn, &Snapshot) -> bool,
    ) -> LinkResult<bool> {
        let deadline = Instant::now() + timeout;
        loop {
            if done(conn, &self.snap) || (yield_on_command && !self.queue.is_empty()) {
                return Ok(true);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            match self.rx.recv_timeout(left) {
                Ok(Msg::Frame(id, frame)) if id == conn.id => self.on_frame(conn, frame)?,
                Ok(Msg::Closed(id, why)) if id == conn.id => {
                    return Err(LinkError::Closed(why.unwrap_or_else(|| "the headset closed the link".into())));
                }
                Ok(Msg::Command(Command::SystemSuspend)) => return Err(LinkError::Suspended),
                Ok(Msg::Command(command)) => {
                    self.queue.push_back(command);
                    if yield_on_command {
                        return Ok(false);
                    }
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Ok(false),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(LinkError::Closed("the app is shutting down".into()));
                }
            }
        }
    }

    fn send(&mut self, conn: &mut Conn, payload: &[u8]) -> LinkResult<()> {
        self.send_as(conn, TYPE_DATA_MDR, payload)
    }

    fn send_as(&mut self, conn: &mut Conn, kind: u8, payload: &[u8]) -> LinkResult<()> {
        if tracing() {
            crate::log!("> table {} {payload:02x?}", if kind == TYPE_DATA_MDR_NO2 { 2 } else { 1 });
        }
        for _ in 0..SEND_ATTEMPTS {
            conn.acked = false;
            conn.link.send(&pack(kind, conn.seq, payload)).map_err(LinkError::Closed)?;
            if self.pump(conn, ACK_TIMEOUT, false, |c, _| c.acked)? {
                return Ok(());
            }
        }
        Err(LinkError::NoAck)
    }

    fn ask_as(&mut self, conn: &mut Conn, kind: u8, payload: &[u8]) -> LinkResult<()> {
        conn.awaiting = Some((kind, payload[0].wrapping_add(1)));
        conn.answered = false;
        let outcome = match self.send_as(conn, kind, payload) {
            Ok(()) => self.pump(conn, REPLY_TIMEOUT, false, |c, _| c.answered).map(|answered| {
                if !answered {
                    crate::log!("No reply to query {payload:02x?}");
                }
            }),
            Err(e) => Err(e),
        };
        conn.awaiting = None;
        outcome
    }

    fn send_optional(&mut self, conn: &mut Conn, payload: &[u8]) -> LinkResult<()> {
        self.send_optional_as(conn, TYPE_DATA_MDR, payload)
    }

    fn send_optional_as(&mut self, conn: &mut Conn, kind: u8, payload: &[u8]) -> LinkResult<()> {
        match self.ask_as(conn, kind, payload) {
            Err(LinkError::NoAck) => {
                crate::log!("No acknowledgement for query {payload:02x?}");
                Ok(())
            }
            other => other,
        }
    }

    fn tell_optional(&mut self, conn: &mut Conn, payload: &[u8]) -> LinkResult<()> {
        match self.send(conn, payload) {
            Err(LinkError::NoAck) => {
                crate::log!("No acknowledgement for {payload:02x?}");
                Ok(())
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn commands_read_from_the_json_an_interface_sends() {
        let read = |json| serde_json::from_str::<Command>(json).ok();
        assert_eq!(read(r#""connect""#), Some(Command::Connect));
        assert_eq!(read(r#"{"set_volume": 12}"#), Some(Command::SetVolume(12)));
        assert_eq!(read(r#"{"transport": "next"}"#), Some(Command::Transport(Transport::Next)));
        assert_eq!(read(r#"{"set_switch": ["upscaling", true]}"#), Some(Command::SetSwitch(Switch::Upscaling, true)));
        assert_eq!(
            read(r#"{"set_eq_bands": {"clearBass": null, "bands": [1, -2]}}"#),
            Some(Command::SetEqBands { clear_bass: None, bands: vec![1, -2] })
        );
        let noise = NoiseState { mode: NoiseMode::Ambient, ambient_level: 7, focus_on_voice: true };
        let sent = format!(r#"{{"set_noise": {}}}"#, serde_json::to_string(&noise).unwrap());
        assert_eq!(read(&sent), Some(Command::SetNoise(noise)));
        assert_eq!(read(r#""start_optimizer""#), Some(Command::StartOptimizer));
        assert!(
            read(r#"{"set_assignment": {"key": "custom", "function": "google_assistant"}}"#)
                == Some(Command::SetAssignment { key: "custom".into(), function: "google_assistant".into() })
        );
        assert_eq!(read(r#"{"set_pairing_mode": true}"#), Some(Command::SetPairingMode(true)));
        assert_eq!(
            read(r#"{"set_device_action": {"action": "connect", "mac": "A4:F8:41:20:7B:AA"}}"#),
            Some(Command::SetDeviceAction { action: PeripheralAction::Connect, mac: "A4:F8:41:20:7B:AA".into() })
        );
        assert_eq!(read(r#""retry_control_link""#), Some(Command::RetryControlLink));
        assert_eq!(read(r#"{"answer_alert": {"message": 1, "yes": true}}"#), None);
        assert_eq!(read(r#""system_suspend""#), None);
    }

    #[test]
    fn snapshot_serializes_with_camel_case_fields() {
        let snap = Snapshot {
            phase: Phase::Connected,
            device_name: Some("WH-1000XM4".into()),
            battery: Some(Battery { level: 80, charging: false }),
            noise: Some(NoiseState { mode: NoiseMode::NoiseCancelling, ambient_level: 9, focus_on_voice: false }),
            ..Snapshot::default()
        };
        let json = serde_json::to_value(&snap).unwrap();
        assert_eq!(json["phase"], "connected");
        assert_eq!(json["deviceName"], "WH-1000XM4");
        assert_eq!(json["battery"]["level"], 80);
        assert_eq!(json["noise"]["mode"], "noise_cancelling");
        assert_eq!(json["noise"]["ambientLevel"], 9);
        assert_eq!(json["connections"], 0);
    }

    #[test]
    fn switches_keep_a_fixed_order_and_serialize_by_name() {
        let mut snap = Snapshot::default();
        assert_eq!(snap.switch(Switch::Upscaling), None);
        snap.set_switch(Switch::VoiceGuidance, true);
        snap.set_switch(Switch::Multipoint, false);
        snap.set_switch(Switch::Upscaling, true);
        snap.set_switch(Switch::Multipoint, true);
        let order: Vec<Switch> = snap.switches.iter().map(|s| s.id).collect();
        assert_eq!(order, [Switch::Upscaling, Switch::Multipoint, Switch::VoiceGuidance]);
        assert_eq!(snap.switch(Switch::Multipoint), Some(true));
        let json = serde_json::to_value(&snap).unwrap();
        assert_eq!(json["switches"][1], serde_json::json!({ "id": "multipoint", "on": true }));
    }

    #[test]
    fn the_demo_headset_obeys_the_controls_and_reconnects() {
        let mut snap = demo_snapshot(1);
        assert_eq!((snap.phase, snap.model.as_deref(), snap.connections), (Phase::Connected, Some("WH-1000XM4"), 1));
        assert!(snap.can_power_off);
        apply_demo(&mut snap, Command::SetVolume(99));
        apply_demo(&mut snap, Command::SetSwitch(Switch::SpeakToChat, true));
        assert_eq!(snap.volume, Some(30));
        assert_eq!(snap.switch(Switch::SpeakToChat), Some(true));

        apply_demo(&mut snap, Command::Disconnect);
        assert_eq!((snap.phase, snap.noise, snap.connections), (Phase::Disconnected, None, 1));
        apply_demo(&mut snap, Command::SetVolume(5));
        assert_eq!(snap.volume, None);
        apply_demo(&mut snap, Command::Connect);
        assert_eq!((snap.phase, snap.connections), (Phase::Connected, 2));
    }

    #[test]
    fn arrival_distinguishes_hiccups_from_reboots() {
        let start = Instant::now();
        let mut arrival = Arrival::new();
        assert!(arrival.back(start));
        arrival.lost(start + Duration::from_secs(60));
        assert!(!arrival.back(start + Duration::from_millis(61_600)));

        arrival.lost(start + Duration::from_secs(100));
        assert!(arrival.back(start + Duration::from_secs(118)));

        arrival.lost(start + Duration::from_secs(200));
        arrival.gone();
        assert!(arrival.back(start + Duration::from_secs(201)));
    }

    #[test]
    fn suspend_and_resume_pauses_session_without_error_notice() {
        struct MockBt {
            scans: Arc<Mutex<u32>>,
        }
        impl Bluetooth for MockBt {
            fn radio_is_on(&self) -> bool {
                *self.scans.lock().unwrap() += 1;
                false
            }
            fn find_headset(&self) -> Option<Box<dyn Headset>> {
                None
            }
        }

        let scans = Arc::new(Mutex::new(0));
        let (tx, rx) = mpsc::channel();
        let handle = spawn(MockBt { scans: scans.clone() }, move |snap| {
            let _ = tx.send(snap.clone());
        });

        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first.phase, Phase::BluetoothOff);
        handle.send(Command::SystemSuspend);
        thread::sleep(Duration::from_millis(100));
        let count_during_sleep = *scans.lock().unwrap();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(*scans.lock().unwrap(), count_during_sleep);

        handle.send(Command::SystemResume);
        thread::sleep(Duration::from_millis(1700));
        assert!(*scans.lock().unwrap() > count_during_sleep);
    }

    #[test]
    fn standby_yields_rfcomm_and_wakes_without_new_connection_count() {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use crate::protocol::framing::TYPE_DATA_MDR;

        struct MockLink {
            closed: Arc<AtomicBool>,
            tx_to_session: Arc<Mutex<Option<Box<dyn FnMut(Incoming) + Send>>>>,
        }
        impl Link for MockLink {
            fn listen(&self, mut on_incoming: Box<dyn FnMut(Incoming) + Send>) {
                on_incoming(Incoming::Frame(Frame { kind: TYPE_ACK, seq: 1, payload: vec![] }));
                *self.tx_to_session.lock().unwrap() = Some(on_incoming);
            }
            fn send(&self, bytes: &[u8]) -> Result<(), String> {
                if self.closed.load(Ordering::Relaxed) {
                    return Err("closed".into());
                }
                if let Some(frame) = crate::protocol::framing::unpack(bytes) {
                    if frame.is_data() {
                        let mut guard = self.tx_to_session.lock().unwrap();
                        if let Some(cb) = guard.as_mut() {
                            cb(Incoming::Frame(Frame {
                                kind: TYPE_ACK,
                                seq: 1u8.wrapping_sub(frame.seq),
                                payload: vec![],
                            }));
                            if frame.payload == [0x00, 0x00] {
                                cb(Incoming::Frame(Frame {
                                    kind: TYPE_DATA_MDR,
                                    seq: 0,
                                    payload: vec![0x01, 0x00, 0x70, 0x00],
                                }));
                            } else if frame.payload == [0x06, 0x00] {
                                cb(Incoming::Frame(Frame {
                                    kind: TYPE_DATA_MDR,
                                    seq: 1,
                                    payload: vec![0x07, 0x00, 0x01, 0x11],
                                }));
                            } else if frame.payload == [0x10, 0x00] {
                                cb(Incoming::Frame(Frame {
                                    kind: TYPE_DATA_MDR,
                                    seq: 2,
                                    payload: vec![0x11, 0x00, 80, 0],
                                }));
                            }
                        }
                    }
                }
                Ok(())
            }
        }
        impl Drop for MockLink {
            fn drop(&mut self) {
                self.closed.store(true, Ordering::Relaxed);
            }
        }

        struct MockHeadset {
            opens: Arc<AtomicU32>,
            closed: Arc<AtomicBool>,
        }
        impl Headset for MockHeadset {
            fn name(&self) -> &str { "WH-1000XM4" }
            fn address(&self) -> u64 { 0x8099_E7F7_369C }
            fn is_connected(&self) -> bool { true }
            fn passive_battery(&self) -> Option<u8> { Some(79) }
            fn open(&self) -> Result<Box<dyn Link>, String> {
                self.opens.fetch_add(1, Ordering::Relaxed);
                self.closed.store(false, Ordering::Relaxed);
                Ok(Box::new(MockLink {
                    closed: Arc::clone(&self.closed),
                    tx_to_session: Arc::new(Mutex::new(None)),
                }))
            }
            fn connect_audio(&self) -> Result<(), String> { Ok(()) }
            fn disconnect_audio(&self) -> Result<(), String> { Ok(()) }
        }

        struct MockBt {
            opens: Arc<AtomicU32>,
            closed: Arc<AtomicBool>,
        }
        impl Bluetooth for MockBt {
            fn radio_is_on(&self) -> bool { true }
            fn find_headset(&self) -> Option<Box<dyn Headset>> {
                Some(Box::new(MockHeadset {
                    opens: Arc::clone(&self.opens),
                    closed: Arc::clone(&self.closed),
                }))
            }
        }

        let opens = Arc::new(AtomicU32::new(0));
        let closed = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let handle = spawn(
            MockBt { opens: Arc::clone(&opens), closed: Arc::clone(&closed) },
            move |snap| { let _ = tx.send(snap.clone()); },
        );

        let wait_for = |pred: &dyn Fn(&Snapshot) -> bool, timeout: Duration| -> Snapshot {
            let deadline = Instant::now() + timeout;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                let snap = rx.recv_timeout(left).expect("timed out waiting for snapshot");
                if pred(&snap) {
                    return snap;
                }
            }
        };

        let active = wait_for(&|s| s.phase == Phase::Connected && s.control_active, Duration::from_secs(4));
        assert_eq!(active.connections, 1);

        let yielded = wait_for(&|s| s.phase == Phase::Connected && !s.control_active, Duration::from_secs(7));
        assert_eq!(yielded.connections, 1);
        assert!(closed.load(Ordering::Relaxed));

        let passive = wait_for(&|s| s.battery.is_some_and(|b| b.level == 79), Duration::from_secs(7));
        assert!(!passive.control_active);
        assert_eq!(opens.load(Ordering::Relaxed), 1);

        handle.send(Command::SetUiOpen(true));
        let resumed = wait_for(&|s| s.phase == Phase::Connected && s.control_active, Duration::from_secs(4));
        assert_eq!(resumed.connections, 1);
        assert_eq!(opens.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn preset_eq_adjustment_copies_to_manual_without_reverting() {
        use std::collections::BTreeMap;
        use crate::protocol::framing::TYPE_DATA_MDR;

        struct EqStateSim {
            active_preset: u8,
            slots: BTreeMap<u8, [u8; 6]>,
            sent_payloads: Vec<Vec<u8>>,
        }

        struct MockLink {
            sim: Arc<Mutex<EqStateSim>>,
            tx_to_session: Arc<Mutex<Option<Box<dyn FnMut(Incoming) + Send>>>>,
        }

        impl Link for MockLink {
            fn listen(&self, mut on_incoming: Box<dyn FnMut(Incoming) + Send>) {
                on_incoming(Incoming::Frame(Frame { kind: TYPE_ACK, seq: 1, payload: vec![] }));
                *self.tx_to_session.lock().unwrap() = Some(on_incoming);
            }
            fn send(&self, bytes: &[u8]) -> Result<(), String> {
                let Some(frame) = crate::protocol::framing::unpack(bytes) else { return Ok(()); };
                if !frame.is_data() {
                    return Ok(());
                }
                let mut reply_frames = vec![Frame {
                    kind: TYPE_ACK,
                    seq: 1u8.wrapping_sub(frame.seq),
                    payload: vec![],
                }];

                {
                    let mut sim = self.sim.lock().unwrap();
                    let p = frame.payload.as_slice();
                    if p == [0x00, 0x00] {
                        reply_frames.push(Frame { kind: TYPE_DATA_MDR, seq: 0, payload: vec![0x01, 0x00, 0x70, 0x00] });
                    } else if p == [0x06, 0x00] {
                        // Advertise PRESET_EQ (0x51) only so handshake queries get_eq().
                        reply_frames.push(Frame { kind: TYPE_DATA_MDR, seq: 1, payload: vec![0x07, 0x00, 0x01, 0x51] });
                    } else if p == [0x56, 0x01] {
                        let bands = *sim.slots.get(&sim.active_preset).unwrap_or(&[10; 6]);
                        let mut resp = vec![0x57, 0x01, sim.active_preset, 0x06];
                        resp.extend_from_slice(&bands);
                        reply_frames.push(Frame { kind: TYPE_DATA_MDR, seq: 2, payload: resp });
                    } else if p.len() >= 4 && p[0] == 0x58 && p[1] == 0x01 {
                        sim.sent_payloads.push(p.to_vec());
                        if p[2] != 0xFF {
                            sim.active_preset = p[2];
                            let bands = *sim.slots.get(&sim.active_preset).unwrap_or(&[10; 6]);
                            // Real WH-1000XM4 emits 0x59 carrying the loaded slot's old bands.
                            let mut notif = vec![0x59, 0x01, sim.active_preset, 0x06];
                            notif.extend_from_slice(&bands);
                            reply_frames.push(Frame { kind: TYPE_DATA_MDR, seq: 3, payload: notif });
                        } else if p[3] == 0x06 && p.len() >= 10 {
                            let mut bands = [10u8; 6];
                            bands.copy_from_slice(&p[4..10]);
                            let active = sim.active_preset;
                            sim.slots.insert(active, bands);
                        }
                    }
                }

                let mut guard = self.tx_to_session.lock().unwrap();
                if let Some(cb) = guard.as_mut() {
                    for f in reply_frames {
                        cb(Incoming::Frame(f));
                    }
                }
                Ok(())
            }
        }

        struct MockHeadset(Arc<Mutex<EqStateSim>>);
        impl Headset for MockHeadset {
            fn name(&self) -> &str { "WH-1000XM4" }
            fn address(&self) -> u64 { 0x8099_E7F7_369C }
            fn is_connected(&self) -> bool { true }
            fn open(&self) -> Result<Box<dyn Link>, String> {
                Ok(Box::new(MockLink {
                    sim: Arc::clone(&self.0),
                    tx_to_session: Arc::new(Mutex::new(None)),
                }))
            }
            fn connect_audio(&self) -> Result<(), String> { Ok(()) }
            fn disconnect_audio(&self) -> Result<(), String> { Ok(()) }
        }

        struct MockBt(Arc<Mutex<EqStateSim>>);
        impl Bluetooth for MockBt {
            fn radio_is_on(&self) -> bool { true }
            fn find_headset(&self) -> Option<Box<dyn Headset>> {
                Some(Box::new(MockHeadset(Arc::clone(&self.0))))
            }
        }

        let mut slots = BTreeMap::new();
        // Fixed preset 0x16 (Bass boost): Clear Bass +7 (17), [0, 0, 0, 0, 0] (10)
        slots.insert(0x16, [17, 10, 10, 10, 10, 10]);
        // Saved Manual 0xA0 previously held old bands: +2 (12) across all 6 sliders
        slots.insert(EQ_MANUAL, [12, 12, 12, 12, 12, 12]);
        let sim = Arc::new(Mutex::new(EqStateSim {
            active_preset: 0x16,
            slots,
            sent_payloads: Vec::new(),
        }));

        let (tx, rx) = mpsc::channel();
        let handle = spawn(MockBt(Arc::clone(&sim)), move |snap| {
            let _ = tx.send(snap.clone());
        });

        let deadline = Instant::now() + Duration::from_secs(4);
        let mut seen = Vec::new();
        while Instant::now() < deadline {
            if let Ok(s) = rx.recv_timeout(Duration::from_millis(50)) {
                let connected_with_eq = s.phase == Phase::Connected && s.eq.is_some();
                seen.push(s);
                if connected_with_eq {
                    break;
                }
            }
        }
        let initial = seen.last().expect("initial eq snapshot");
        assert_eq!(initial.eq.as_ref().unwrap().preset, 0x16);
        assert_eq!(initial.eq.as_ref().unwrap().clear_bass, Some(7));

        seen.clear();
        handle.send(Command::SetEqBands { clear_bass: Some(7), bands: vec![1, 0, 0, 0, 0] });

        let deadline = Instant::now() + Duration::from_secs(4);
        let mut settled = None;
        while Instant::now() < deadline {
            if let Ok(s) = rx.recv_timeout(Duration::from_millis(100)) {
                let done = s.eq.as_ref().is_some_and(|e| e.preset == EQ_MANUAL && e.bands == [1, 0, 0, 0, 0])
                    && !sim.lock().unwrap().sent_payloads.is_empty()
                    && sim.lock().unwrap().slots.get(&EQ_MANUAL) == Some(&[17, 11, 10, 10, 10, 10]);
                seen.push(s.clone());
                if done {
                    settled = Some(s);
                    break;
                }
            }
        }
        let final_snap = settled.expect("manual EQ settled with copied preset bands");
        let final_eq = final_snap.eq.unwrap();
        assert_eq!(final_eq.preset, EQ_MANUAL);
        assert_eq!(final_eq.clear_bass, Some(7));
        assert_eq!(final_eq.bands, vec![1, 0, 0, 0, 0]);
        assert!(
            !seen.iter().any(|s| s.eq.as_ref().is_some_and(|e| e.bands == vec![2, 2, 2, 2, 2])),
            "old Manual bands [2, 2, 2, 2, 2] leaked to UI snapshots: {seen:?}",
        );
        let payloads = sim.lock().unwrap().sent_payloads.clone();
        assert_eq!(
            payloads,
            vec![
                vec![0x58, 0x01, EQ_MANUAL, 0x00],
                vec![0x58, 0x01, 0xFF, 0x06, 17, 11, 10, 10, 10, 10],
            ]
        );
    }
}
