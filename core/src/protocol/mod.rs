//! Sony MDR v1 protocol domain types and framing.

pub mod framing;
pub mod v1;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum NoiseMode {
    Off,
    NoiseCancelling,
    Wind,
    Ambient,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NoiseState {
    pub mode: NoiseMode,
    pub ambient_level: u8,
    pub focus_on_voice: bool,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Battery {
    pub level: u8,
    pub charging: bool,
}

/// Band values are on the user scale (0 = flat).
#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EqState {
    pub preset: u8,
    pub clear_bass: Option<i8>,
    pub bands: Vec<i8>,
    /// Every value runs from minus this to plus this.
    pub range: i8,
}

/// An on/off setting stored in the WH-1000XM4.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Switch {
    /// DSEE Extreme upscaling.
    Upscaling,
    SpeakToChat,
    PauseWhenRemoved,
    TouchPanel,
    /// Staying connected to two devices at once.
    Multipoint,
    /// Hearing your own voice during calls.
    Sidetone,
    VoiceGuidance,
}

impl Switch {
    /// Maps numbered "general settings" advertised by the headset to switches.
    pub fn from_general_setting(name: &str) -> Option<Switch> {
        match name {
            "TOUCH_PANEL_SETTING" => Some(Switch::TouchPanel),
            "MULTIPOINT_SETTING" => Some(Switch::Multipoint),
            "SIDETONE_SETTING" => Some(Switch::Sidetone),
            _ => None,
        }
    }
}

/// Where the NC Optimizer is in a run.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum OptimizerPhase {
    #[default]
    Idle,
    /// Measuring how the headset sits on this wearer.
    MeasuringFit,
    MeasuringPressure,
    Optimizing,
    Finished,
}

/// The NC Optimizer: plays test tones, measures fit and atmospheric pressure,
/// and tunes noise cancelling to both.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Optimizer {
    pub phase: OptimizerPhase,
    /// False while the headset will not start a run.
    pub available: bool,
    /// About how long a run takes, in seconds. 0 where the headset did not say.
    pub seconds: u8,
    /// Whether the wearer's fit has been measured at some time.
    pub fit_measured: bool,
    /// The air pressure last measured, in tenths of an atmosphere.
    pub pressure: Option<u8>,
}

/// A button on the headset whose job can be chosen.
#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub key: String,
    pub button: bool,
    pub function: String,
    pub options: Vec<String>,
}

pub mod assign {
    const KEYS: [(u8, &str); 6] = [
        (0x00, "left"),
        (0x01, "right"),
        (0x02, "custom"),
        (0x03, "c"),
        (0x04, "nc_amb"),
        (0x05, "nc_amb"),
    ];

    pub fn key_name(key: u8) -> String {
        KEYS.iter()
            .find(|(id, _)| *id == key)
            .map_or_else(|| format!("key_{key:02x}"), |(_, name)| (*name).into())
    }

    /// Maps `ASSIGNABLE_KEY_ELEM_*` names reported by V1 headsets to UI keys.
    pub fn element_name(element: &str) -> String {
        match element.strip_prefix("ASSIGNABLE_KEY_ELEM_").unwrap_or(element) {
            "NCASM" => "noise_control".into(),
            other => other.to_ascii_lowercase(),
        }
    }
}

/// How a headset's noise control is laid out, as the headset describes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NoiseCapability {
    pub modes: Vec<NoiseMode>,
    pub wind_mode: bool,
    pub max_ambient_level: u8,
    pub focus_on_voice: bool,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Playback {
    Unknown,
    Playing,
    Paused,
    Stopped,
}

/// A playback command, relayed by the headset to whatever is playing.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    SoundQuality,
    StableConnection,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SpeakSensitivity {
    Auto,
    High,
    Low,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SpeakTimeout {
    Short,
    Standard,
    Long,
    Off,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SpeakToChatConfig {
    pub sensitivity: SpeakSensitivity,
    pub focus_on_voice: bool,
    pub timeout: SpeakTimeout,
}

#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub playback: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PeripheralAction {
    Disconnect = 0,
    Connect = 1,
    Unpair = 2,
}

#[derive(Serialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceManagementState {
    pub max_paired: u8,
    pub max_connected: u8,
    pub pairing_mode: bool,
    pub busy: bool,
    pub devices: Vec<PairedDevice>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    ProtocolInfo { table2: bool },
    SupportFunctions(Vec<u8>),
    ModelName(String),
    ModelColour(u8),
    Battery(Battery),
    Noise(NoiseState),
    NoiseCapability(NoiseCapability),
    Eq(EqState),
    Firmware(String),
    Codec(&'static str),
    Volume(u8),
    Playback(Playback),
    Switch(Switch, bool),
    ConnectionMode(ConnectionMode),
    SpeakToChatConfig(SpeakToChatConfig),
    AutoPowerOff(u8),
    AutoPowerOffOptions(Vec<u8>),
    GeneralSettingInfo { slot: u8, name: String, boolean: bool },
    GeneralSettingAvailable { slot: u8, available: bool },
    GeneralSetting { slot: u8, on: bool },
    GeneralSettingList { slot: u8, name: String, options: Vec<String> },
    GeneralSettingChoice { slot: u8, index: u8 },
    PeripheralCapability { max_paired: u8, max_connected: u8 },
    PeripheralPairingMode(bool),
    PairedDevices(Vec<PairedDevice>),
    PeripheralActionResult { action: PeripheralAction, result: u8, mac: String },
    OptimizerTime(u8),
    OptimizerStatus { available: bool, phase: OptimizerPhase },
    OptimizerResult { fit_measured: bool, pressure: Option<u8> },
    Alert { message: u8, wants_choice: bool },
    Ignored,
}

pub const EQ_MANUAL: u8 = 0xA0;

/// Manual and the numbered custom slots; named presets are fixed.
pub fn eq_preset_is_editable(preset: u8) -> bool {
    matches!(preset, 0xA0..=0xA5)
}

pub fn codec_name(code: u8) -> Option<&'static str> {
    Some(match code {
        0x01 => "SBC",
        0x02 => "AAC",
        0x10 => "LDAC",
        0x20 => "aptX",
        0x21 => "aptX HD",
        0x30 => "LC3",
        _ => return None,
    })
}

pub fn battery(level: u8, charging: u8) -> Battery {
    Battery { level: level.min(100), charging: charging == 1 }
}
