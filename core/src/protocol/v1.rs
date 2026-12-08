//! Sony MDR first-generation ("v1") protocol, spoken by the WH-1000XM4.
//!
//! Ported from open-headphones-connect (MIT), Plutoberth/SonyHeadphonesClient
//! (MIT), and mos9527/SonyHeadphonesClient (`libmdr`, MIT).

use super::framing::TYPE_DATA_MDR_NO2;
use super::{
    battery, codec_name, ConnectionMode, EqState, Event, NoiseCapability, NoiseMode, NoiseState,
    OptimizerPhase, PairedDevice, PeripheralAction, Playback, SpeakSensitivity, SpeakTimeout,
    SpeakToChatConfig, Switch, Transport,
};

pub const SERVICE_UUID: u128 = 0x96CC203E_5068_46AD_B32D_E316F5E069BA;

/// Ambient levels start at 1; the headset reports 0 only outside ambient mode.
pub const MIN_AMBIENT_LEVEL: u8 = 1;
/// Used until the headset has said how many levels it really has.
pub const DEFAULT_MAX_AMBIENT_LEVEL: u8 = 20;
pub const MAX_VOLUME: u8 = 30;

/// Entries of the list a headset returns when asked what it can do.
pub mod function {
    pub const BATTERY_LEVEL: u8 = 0x11;
    pub const POWER_OFF: u8 = 0x21;
    pub const PAIRING_DEVICE_MANAGEMENT: u8 = 0x38;
    pub const VOICE_GUIDANCE: u8 = 0x39;
    pub const PRESET_EQ: u8 = 0x51;
    pub const PRESET_EQ_NONCUSTOMIZABLE: u8 = 0x53;
    pub const NOISE_CANCELLING: u8 = 0x61;
    pub const NOISE_CANCELLING_AND_AMBIENT_SOUND_MODE: u8 = 0x62;
    pub const AMBIENT_SOUND_MODE: u8 = 0x63;
    pub const NC_OPTIMIZER: u8 = 0x81;
    pub const PLAYBACK_CONTROLLER: u8 = 0xA1;
    pub const GENERAL_SETTINGS: [u8; 3] = [0xD1, 0xD2, 0xD3];
    pub const CONNECTION_MODE: u8 = 0xE1;
    pub const UPSCALING: u8 = 0xE2;
    pub const CONTROL_BY_WEARING: u8 = 0xF3;
    pub const AUTO_POWER_OFF: u8 = 0xF4;
    pub const SMART_TALKING_MODE: u8 = 0xF5;
}

/// Which of the three noise-control messages a headset uses (`NcAsmInquiredType`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NoiseKind {
    CancellingOnly = 0x01,
    #[default]
    Both = 0x02,
    AmbientOnly = 0x03,
}

impl NoiseKind {
    pub fn for_functions(functions: &[u8]) -> Option<NoiseKind> {
        if functions.contains(&function::NOISE_CANCELLING_AND_AMBIENT_SOUND_MODE) {
            Some(NoiseKind::Both)
        } else if functions.contains(&function::NOISE_CANCELLING) {
            Some(NoiseKind::CancellingOnly)
        } else if functions.contains(&function::AMBIENT_SOUND_MODE) {
            Some(NoiseKind::AmbientOnly)
        } else {
            None
        }
    }
}

const NC_ONLY: u8 = NoiseKind::CancellingOnly as u8;
const NC_AND_ASM: u8 = NoiseKind::Both as u8;
const ASM_ONLY: u8 = NoiseKind::AmbientOnly as u8;
const EFFECT_OFF: u8 = 0x00;
const EFFECT_ADJUSTMENT_COMPLETION: u8 = 0x11;
const NC_SETTING_ON_OFF: u8 = 0x00;
const NC_SETTING_DUAL_SINGLE_OFF: u8 = 0x02;
const NC_OFF: u8 = 0x00;
const NC_SINGLE: u8 = 0x01;
const NC_DUAL: u8 = 0x02;
const ASM_ON_OFF: u8 = 0x00;
const ASM_LEVEL_ADJUSTMENT: u8 = 0x01;
const ASM_ID_VOICE: u8 = 0x01;

const EQ_INQUIRY: u8 = 0x01;
const PLAYBACK_CONTROLLER: u8 = 0x01;
const PLAYBACK_VOLUME: u8 = 0x20;
const AUDIO_UPSCALING: u8 = 0x02;
const SYSTEM_CONTROL_BY_WEARING: u8 = 0x03;
const SYSTEM_AUTO_POWER_OFF: u8 = 0x04;
const SYSTEM_SMART_TALKING: u8 = 0x05;
const GS_BOOLEAN: u8 = 0x01;
const GS_LIST: u8 = 0x02;
const OPTIMIZER_NC: u8 = 0x01;
const ALERT_FIXED_MESSAGE: u8 = 0x01;
const ALERT_POSITIVE_NEGATIVE: u8 = 0x01;
const COMMON_STATUS_ENABLE: u8 = 0x00;
const COMMON_STATUS_DISABLE: u8 = 0x01;
const PERIPHERAL_CLASSIC_BT: u8 = 0x01;
const PERIPHERAL_CONNECTION_CONTROL: u8 = 0x00;
const PERIPHERAL_MODE_NORMAL: u8 = 0x00;
const PERIPHERAL_MODE_INQUIRY: u8 = 0x01;
const VOICE_GUIDANCE_SETTING: u8 = 0x01;
const VOICE_GUIDANCE_ON_OFF: u8 = 0x01;

// ----- startup ----------------------------------------------------------------

pub fn get_protocol_info() -> Vec<u8> {
    vec![0x00, 0x00]
}

pub fn get_support_functions() -> Vec<u8> {
    vec![0x06, 0x00]
}

pub fn get_model_name() -> Vec<u8> {
    vec![0x04, 0x01]
}

pub fn get_firmware_version() -> Vec<u8> {
    vec![0x04, 0x02]
}

pub fn get_series_and_colour() -> Vec<u8> {
    vec![0x04, 0x03]
}

pub fn get_battery() -> Vec<u8> {
    vec![0x10, 0x00]
}

pub fn get_codec() -> Vec<u8> {
    vec![0x18, 0x00]
}

pub fn power_off() -> Vec<u8> {
    vec![0x22, 0x00, 0x01]
}

// ----- noise control ----------------------------------------------------------

pub fn get_noise_capability(kind: NoiseKind) -> Vec<u8> {
    vec![0x60, kind as u8]
}

pub fn get_noise(kind: NoiseKind) -> Vec<u8> {
    vec![0x66, kind as u8]
}

pub fn set_noise(kind: NoiseKind, state: NoiseState, wind_mode: bool) -> Vec<u8> {
    let on = state.mode != NoiseMode::Off;
    match kind {
        NoiseKind::Both => {}
        NoiseKind::CancellingOnly => return vec![0x68, NC_ONLY, 0x00, on as u8],
        NoiseKind::AmbientOnly => {
            return vec![
                0x68,
                ASM_ONLY,
                if on { EFFECT_ADJUSTMENT_COMPLETION } else { EFFECT_OFF },
                ASM_LEVEL_ADJUSTMENT,
                state.focus_on_voice as u8,
                state.ambient_level.max(MIN_AMBIENT_LEVEL),
            ];
        }
    }
    let cancelling = match (state.mode, wind_mode) {
        (NoiseMode::NoiseCancelling, true) => NC_DUAL,
        (NoiseMode::Wind, true) => NC_SINGLE,
        (NoiseMode::NoiseCancelling | NoiseMode::Wind, false) => 0x01,
        (NoiseMode::Ambient | NoiseMode::Off, _) => NC_OFF,
    };
    let level = match state.mode {
        NoiseMode::Ambient | NoiseMode::Off => state.ambient_level.max(MIN_AMBIENT_LEVEL),
        NoiseMode::NoiseCancelling | NoiseMode::Wind => 0,
    };
    vec![
        0x68,
        NC_AND_ASM,
        if state.mode == NoiseMode::Off { EFFECT_OFF } else { EFFECT_ADJUSTMENT_COMPLETION },
        if wind_mode { NC_SETTING_DUAL_SINGLE_OFF } else { NC_SETTING_ON_OFF },
        cancelling,
        ASM_LEVEL_ADJUSTMENT,
        state.focus_on_voice as u8,
        level,
    ]
}

// ----- equalizer --------------------------------------------------------------

pub fn get_eq() -> Vec<u8> {
    vec![0x56, EQ_INQUIRY]
}

pub fn set_eq_preset(preset: u8) -> Vec<u8> {
    vec![0x58, EQ_INQUIRY, preset, 0x00]
}

/// Clear Bass plus five bands (400 Hz, 1 kHz, 2.5 kHz, 6.3 kHz, 16 kHz), each -10..=+10.
pub fn set_eq_bands(clear_bass: i8, bands: &[i8; 5]) -> Vec<u8> {
    let wire = |v: i8| (v.clamp(-10, 10) + 10) as u8;
    let mut out = vec![0x58, EQ_INQUIRY, 0xFF, 0x06, wire(clear_bass)];
    out.extend(bands.iter().map(|b| wire(*b)));
    out
}

// ----- playback ---------------------------------------------------------------

pub fn get_volume() -> Vec<u8> {
    vec![0xA6, PLAYBACK_CONTROLLER, PLAYBACK_VOLUME]
}

pub fn set_volume(volume: u8) -> Vec<u8> {
    vec![0xA8, PLAYBACK_CONTROLLER, PLAYBACK_VOLUME, volume.min(MAX_VOLUME)]
}

pub fn get_playback() -> Vec<u8> {
    vec![0xA2, PLAYBACK_CONTROLLER]
}

pub fn transport(control: Transport) -> Vec<u8> {
    let code = match control {
        Transport::Pause => 0x01,
        Transport::Next => 0x02,
        Transport::Previous => 0x03,
        Transport::Play => 0x07,
    };
    vec![0xA4, PLAYBACK_CONTROLLER, 0x00, code]
}

// ----- sound and system settings ----------------------------------------------

pub fn get_upscaling() -> Vec<u8> {
    vec![0xE6, AUDIO_UPSCALING]
}

pub fn set_upscaling(on: bool) -> Vec<u8> {
    vec![0xE8, AUDIO_UPSCALING, 0x00, on as u8]
}

pub fn get_auto_power_off_options() -> Vec<u8> {
    vec![0xF0, SYSTEM_AUTO_POWER_OFF]
}

pub fn get_auto_power_off() -> Vec<u8> {
    vec![0xF6, SYSTEM_AUTO_POWER_OFF]
}

pub fn set_auto_power_off(choice: u8) -> Vec<u8> {
    vec![0xF8, SYSTEM_AUTO_POWER_OFF, 0x01, choice, 0x00]
}

pub fn get_general_setting_info(slot: u8) -> Vec<u8> {
    vec![0xD0, slot, 0x00]
}

pub fn get_general_setting_status(slot: u8) -> Vec<u8> {
    vec![0xD2, slot]
}

pub fn get_general_setting(slot: u8) -> Vec<u8> {
    vec![0xD6, slot]
}

pub fn set_general_setting(slot: u8, on: bool) -> Vec<u8> {
    vec![0xD8, slot, GS_BOOLEAN, on as u8]
}

pub fn set_general_setting_choice(slot: u8, index: u8) -> Vec<u8> {
    vec![0xD8, slot, GS_LIST, index]
}

pub fn get_optimizer_time() -> Vec<u8> {
    vec![0x80, OPTIMIZER_NC]
}

pub fn get_optimizer_status() -> Vec<u8> {
    vec![0x82, OPTIMIZER_NC]
}

pub fn get_optimizer_result() -> Vec<u8> {
    vec![0x86, OPTIMIZER_NC]
}

pub fn set_optimizer(start: bool) -> Vec<u8> {
    vec![0x84, OPTIMIZER_NC, 0x00, start as u8]
}

pub fn get_speak_to_chat() -> Vec<u8> {
    vec![0xF6, SYSTEM_SMART_TALKING]
}

pub fn set_speak_to_chat(on: bool) -> Vec<u8> {
    vec![0xF8, SYSTEM_SMART_TALKING, 0x01, on as u8]
}

pub fn get_speak_to_chat_config() -> Vec<u8> {
    vec![0xFA, SYSTEM_SMART_TALKING]
}

pub fn set_speak_to_chat_config(cfg: SpeakToChatConfig) -> Vec<u8> {
    let sensitivity = match cfg.sensitivity {
        SpeakSensitivity::Auto => 0x00,
        SpeakSensitivity::High => 0x01,
        SpeakSensitivity::Low => 0x02,
    };
    let timeout = match cfg.timeout {
        SpeakTimeout::Short => 0x00,
        SpeakTimeout::Standard => 0x01,
        SpeakTimeout::Long => 0x02,
        SpeakTimeout::Off => 0x03,
    };
    vec![
        0xFC,
        SYSTEM_SMART_TALKING,
        0x00,
        sensitivity,
        cfg.focus_on_voice as u8,
        timeout,
    ]
}

pub fn get_connection_mode() -> Vec<u8> {
    vec![0xE6, 0x01]
}

pub fn set_connection_mode(mode: ConnectionMode) -> Vec<u8> {
    let val = match mode {
        ConnectionMode::SoundQuality => 0x00,
        ConnectionMode::StableConnection => 0x01,
    };
    vec![0xE8, 0x01, 0x00, val]
}

pub fn get_pause_when_removed() -> Vec<u8> {
    vec![0xF6, SYSTEM_CONTROL_BY_WEARING]
}

/// Uses extended set command `0xFC` (not `0xF8`).
pub fn set_pause_when_removed(on: bool) -> Vec<u8> {
    vec![0xFC, SYSTEM_CONTROL_BY_WEARING, 0x00, on as u8]
}

pub fn set_alert_status(enabled: bool) -> Vec<u8> {
    vec![0x94, ALERT_FIXED_MESSAGE, if enabled { COMMON_STATUS_ENABLE } else { COMMON_STATUS_DISABLE }]
}

pub fn answer_alert(message: u8, yes: bool) -> Vec<u8> {
    vec![0x98, ALERT_FIXED_MESSAGE, message, yes as u8]
}

// Paired device management & voice guidance travel in Table 2 (`TYPE_DATA_MDR_NO2`).

pub fn get_peripheral_capability() -> Vec<u8> {
    vec![0x30, PERIPHERAL_CLASSIC_BT]
}

pub fn get_peripheral_status() -> Vec<u8> {
    vec![0x32, PERIPHERAL_CLASSIC_BT]
}

pub fn set_pairing_mode(on: bool) -> Vec<u8> {
    vec![
        0x34,
        PERIPHERAL_CLASSIC_BT,
        if on { PERIPHERAL_MODE_INQUIRY } else { PERIPHERAL_MODE_NORMAL },
        COMMON_STATUS_ENABLE,
    ]
}

pub fn get_peripheral_param() -> Vec<u8> {
    vec![0x36, PERIPHERAL_CLASSIC_BT]
}

/// Sends a V1 Table 2 connection control action (`disconnect`, `connect`, `unpair`)
/// targeting a 17-character colon-delimited MAC address (e.g. `AA:BB:CC:DD:EE:FF`).
pub fn set_peripheral_action(action: PeripheralAction, mac: &str) -> Option<Vec<u8>> {
    let bytes = mac.as_bytes();
    if bytes.len() != 17 {
        return None;
    }
    let mut out = vec![0x3C, PERIPHERAL_CLASSIC_BT, PERIPHERAL_CONNECTION_CONTROL, action as u8];
    out.extend_from_slice(bytes);
    Some(out)
}

pub fn get_voice_guidance() -> Vec<u8> {
    vec![0x46, VOICE_GUIDANCE_SETTING, VOICE_GUIDANCE_ON_OFF]
}

pub fn set_voice_guidance(on: bool) -> Vec<u8> {
    vec![0x48, VOICE_GUIDANCE_SETTING, VOICE_GUIDANCE_ON_OFF, on as u8]
}

// ----- parsing ----------------------------------------------------------------

pub fn parse(kind: u8, p: &[u8]) -> Vec<Event> {
    if p.len() < 2 {
        return Vec::new();
    }
    if kind == TYPE_DATA_MDR_NO2 {
        return parse_table2(p);
    }
    let one = |event: Option<Event>| vec![event.unwrap_or(Event::Ignored)];
    match p[0] {
        0x01 => vec![Event::ProtocolInfo { table2: true }],
        0x05 => one(parse_device_info(p)),
        0x07 => one(parse_support_functions(p)),
        0x11 | 0x13 => vec![parse_battery(p).unwrap_or(Event::Ignored)],
        0x19 | 0x1B => one(parse_codec(p)),
        0x57 | 0x59 => one(parse_eq(p)),
        0x61 => one(parse_noise_capability(p)),
        0x67 | 0x69 => one(parse_noise(p)),
        0x99 => one(parse_alert(p)),
        0xA3 | 0xA5 => one(parse_playback(p)),
        0xA7 | 0xA9 => one(parse_volume(p)),
        0x81 => one(parse_optimizer_time(p)),
        0x83 | 0x85 => one(parse_optimizer_status(p)),
        0x87 | 0x89 => one(parse_optimizer_result(p)),
        0xD1 => parse_general_setting_info(p),
        0xD3 | 0xD5 => one(parse_general_setting_status(p)),
        0xD7 | 0xD9 => one(parse_general_setting(p)),
        0xE7 | 0xE9 => one(parse_audio(p)),
        0xF1 => one(parse_auto_power_off_options(p)),
        0xF7 | 0xF9 => one(parse_system(p)),
        0xFB | 0xFD => one(parse_system_ext(p)),
        0x03 | 0x15 | 0x17 | 0x1D | 0x25 | 0x27 | 0x29 | 0x2F | 0x35 | 0x37 => vec![Event::Ignored],
        0x41 | 0x43 | 0x45 | 0x47 | 0x49 => vec![Event::Ignored],
        0x51 | 0x53 | 0x55 | 0x5B | 0x63 | 0x65 | 0x71 => vec![Event::Ignored],
        0x91 | 0x95 | 0xA1 | 0xC9 => vec![Event::Ignored],
        0xE1 | 0xE3 | 0xE5 | 0xF3 | 0xF5 => vec![Event::Ignored],
        _ => Vec::new(),
    }
}

fn parse_table2(p: &[u8]) -> Vec<Event> {
    let one = |event: Option<Event>| vec![event.unwrap_or(Event::Ignored)];
    match p[0] {
        0x31 if p.len() >= 4 && p[1] == PERIPHERAL_CLASSIC_BT => {
            vec![Event::PeripheralCapability { max_paired: p[2], max_connected: p[3] }]
        }
        0x33 | 0x35 if p.len() >= 4 && p[1] == PERIPHERAL_CLASSIC_BT => {
            vec![Event::PeripheralPairingMode(
                p[2] == PERIPHERAL_MODE_INQUIRY && p[3] == COMMON_STATUS_ENABLE,
            )]
        }
        0x37 | 0x39 => one(parse_peripheral_devices(p)),
        0x3D => one(parse_peripheral_ex_param(p)),
        0x47 | 0x49 if p.len() >= 4 && p[1] == VOICE_GUIDANCE_SETTING && p[2] == VOICE_GUIDANCE_ON_OFF => {
            vec![Event::Switch(Switch::VoiceGuidance, p[3] == 1)]
        }
        0x31..=0x3D | 0x41..=0x49 => vec![Event::Ignored],
        _ => Vec::new(),
    }
}

fn parse_peripheral_devices(p: &[u8]) -> Option<Event> {
    if p.len() < 3 || p[1] != PERIPHERAL_CLASSIC_BT {
        return None;
    }
    let count = p[2] as usize;
    let mut at = 3;
    let mut raw = Vec::with_capacity(count);
    for _ in 0..count {
        let mac_bytes = p.get(at..at + 17)?;
        let status = *p.get(at + 17)?;
        let name_len = *p.get(at + 18)? as usize;
        let name_bytes = p.get(at + 19..at + 19 + name_len)?;
        raw.push((
            String::from_utf8_lossy(mac_bytes).into_owned(),
            status,
            String::from_utf8_lossy(name_bytes).into_owned(),
        ));
        at += 19 + name_len;
    }
    let playback_id = p.get(at).copied().unwrap_or(0);
    let devices = raw
        .into_iter()
        .map(|(mac, status, name)| PairedDevice {
            mac,
            name,
            connected: status != 0,
            playback: playback_id != 0 && status == playback_id,
        })
        .collect();
    Some(Event::PairedDevices(devices))
}

fn parse_peripheral_ex_param(p: &[u8]) -> Option<Event> {
    if p.len() < 21 {
        return None;
    }
    // Classic BT connection control reports detailType (0x00) or inquiredType (0x01) at p[1].
    if p[1] != PERIPHERAL_CONNECTION_CONTROL && p[1] != PERIPHERAL_CLASSIC_BT {
        return None;
    }
    let action = match p[2] {
        0x00 => PeripheralAction::Disconnect,
        0x01 => PeripheralAction::Connect,
        0x02 => PeripheralAction::Unpair,
        _ => return None,
    };
    let result = p[3];
    let mac = String::from_utf8_lossy(&p[4..21]).into_owned();
    Some(Event::PeripheralActionResult { action, result, mac })
}

fn parse_device_info(p: &[u8]) -> Option<Event> {
    if p.len() < 4 {
        return None;
    }
    if p[1] == 0x03 {
        return Some(Event::ModelColour(p[3]));
    }
    let len = (p[2] as usize).min(p.len() - 3);
    let text: String =
        p[3..3 + len].iter().filter(|b| b.is_ascii_graphic() || **b == b' ').map(|b| *b as char).collect();
    let text = text.trim().to_string();
    match p[1] {
        _ if text.is_empty() => None,
        0x01 => Some(Event::ModelName(text)),
        0x02 => Some(Event::Firmware(text)),
        _ => None,
    }
}

fn parse_support_functions(p: &[u8]) -> Option<Event> {
    let count = *p.get(2)? as usize;
    Some(Event::SupportFunctions(p.get(3..3 + count)?.to_vec()))
}

fn parse_battery(p: &[u8]) -> Option<Event> {
    match (p[1], p.len()) {
        (0x00, 4..) => Some(Event::Battery(battery(p[2], p[3]))),
        _ => None,
    }
}

fn parse_codec(p: &[u8]) -> Option<Event> {
    if p.len() < 3 || p[1] != 0x00 {
        return None;
    }
    codec_name(p[2]).map(Event::Codec)
}

fn parse_eq(p: &[u8]) -> Option<Event> {
    if p.len() < 4 || p[1] != EQ_INQUIRY {
        return None;
    }
    let preset = p[2];
    let count = p[3] as usize;
    if count == 6 && p.len() >= 10 {
        let user = |b: u8| b as i8 - 10;
        Some(Event::Eq(EqState {
            preset,
            clear_bass: Some(user(p[4])),
            bands: p[5..10].iter().map(|b| user(*b)).collect(),
            range: 10,
        }))
    } else {
        Some(Event::Eq(EqState { preset, clear_bass: None, bands: Vec::new(), range: 10 }))
    }
}

fn parse_noise_capability(p: &[u8]) -> Option<Event> {
    let (wind_mode, cancelling, ambient) = match p[1] {
        NC_AND_ASM => (*p.get(2)? == NC_SETTING_DUAL_SINGLE_OFF, true, p.get(4..)?),
        ASM_ONLY => (false, false, p.get(2..)?),
        NC_ONLY => (false, true, &[][..]),
        _ => return None,
    };
    let kinds = match ambient {
        [_, count, rest @ ..] => rest.get(..*count as usize * 2)?,
        _ => &[][..],
    };
    let normal_levels = kinds.chunks(2).find(|k| k[0] != ASM_ID_VOICE).map(|k| k[1]);
    let voice_levels = kinds.chunks(2).find(|k| k[0] == ASM_ID_VOICE).map(|k| k[1]);
    let mut modes = Vec::new();
    if cancelling {
        modes.push(NoiseMode::NoiseCancelling);
    }
    if wind_mode {
        modes.push(NoiseMode::Wind);
    }
    if !kinds.is_empty() {
        modes.push(NoiseMode::Ambient);
    }
    modes.push(NoiseMode::Off);
    let max_ambient_level = if kinds.is_empty() || ambient.first() == Some(&ASM_ON_OFF) {
        0
    } else {
        normal_levels.or(voice_levels).filter(|l| *l > 0).unwrap_or(DEFAULT_MAX_AMBIENT_LEVEL)
    };
    Some(Event::NoiseCapability(NoiseCapability {
        modes,
        wind_mode,
        max_ambient_level,
        focus_on_voice: voice_levels.is_some(),
    }))
}

fn parse_noise(p: &[u8]) -> Option<Event> {
    match (p[1], p.len()) {
        (NC_AND_ASM, 8..) => {}
        (NC_ONLY, 4..) => {
            let mode = if p[3] == 0 { NoiseMode::Off } else { NoiseMode::NoiseCancelling };
            return Some(Event::Noise(NoiseState { mode, ambient_level: 0, focus_on_voice: false }));
        }
        (ASM_ONLY, 6..) => {
            let mode = if p[2] == EFFECT_OFF { NoiseMode::Off } else { NoiseMode::Ambient };
            return Some(Event::Noise(NoiseState {
                mode,
                ambient_level: p[5],
                focus_on_voice: p[4] == ASM_ID_VOICE,
            }));
        }
        _ => return None,
    }
    let mode = if p[2] == EFFECT_OFF {
        NoiseMode::Off
    } else {
        match (p[3], p[4]) {
            (_, NC_DUAL) => NoiseMode::NoiseCancelling,
            (NC_SETTING_DUAL_SINGLE_OFF, NC_SINGLE) => NoiseMode::Wind,
            (_, NC_SINGLE) => NoiseMode::NoiseCancelling,
            _ => NoiseMode::Ambient,
        }
    };
    Some(Event::Noise(NoiseState { mode, ambient_level: p[7], focus_on_voice: p[6] == ASM_ID_VOICE }))
}

fn parse_alert(p: &[u8]) -> Option<Event> {
    if p.len() < 4 || p[1] != ALERT_FIXED_MESSAGE {
        return None;
    }
    Some(Event::Alert { message: p[2], wants_choice: p[3] == ALERT_POSITIVE_NEGATIVE })
}

fn parse_playback(p: &[u8]) -> Option<Event> {
    if p.len() < 4 || p[1] != PLAYBACK_CONTROLLER {
        return None;
    }
    Some(Event::Playback(match p[3] {
        0x01 => Playback::Playing,
        0x02 => Playback::Paused,
        0x03 => Playback::Stopped,
        _ => Playback::Unknown,
    }))
}

fn parse_volume(p: &[u8]) -> Option<Event> {
    if p.len() < 4 || p[1] != PLAYBACK_CONTROLLER || p[2] != PLAYBACK_VOLUME {
        return None;
    }
    Some(Event::Volume(p[3].min(MAX_VOLUME)))
}

fn named(p: &[u8], at: usize) -> Option<(String, usize)> {
    let name_len = *p.get(at + 1)? as usize;
    let name = p.get(at + 2..at + 2 + name_len)?;
    let summary_len = *p.get(at + 2 + name_len)? as usize;
    Some((String::from_utf8_lossy(name).into_owned(), at + 3 + name_len + summary_len))
}

fn parse_general_setting_info(p: &[u8]) -> Vec<Event> {
    let Some((name, after)) = named(p, 2) else { return vec![Event::Ignored] };
    let Some(setting_type) = p.get(after).copied() else { return vec![Event::Ignored] };
    let mut events =
        vec![Event::GeneralSettingInfo { slot: p[1], name: name.clone(), boolean: setting_type == GS_BOOLEAN }];
    if setting_type == GS_LIST {
        let mut options = Vec::new();
        let mut at = after + 2;
        for _ in 0..p.get(after + 1).copied().unwrap_or(0) {
            let Some((option, next)) = named(p, at) else { break };
            options.push(option);
            at = next;
        }
        events.push(Event::GeneralSettingList { slot: p[1], name, options });
    }
    events
}

fn parse_general_setting_status(p: &[u8]) -> Option<Event> {
    if p.len() < 3 {
        return None;
    }
    Some(Event::GeneralSettingAvailable { slot: p[1], available: p[2] == COMMON_STATUS_ENABLE })
}

fn parse_general_setting(p: &[u8]) -> Option<Event> {
    match *p.get(2)? {
        GS_BOOLEAN => Some(Event::GeneralSetting { slot: p[1], on: *p.get(3)? == 1 }),
        GS_LIST => Some(Event::GeneralSettingChoice { slot: p[1], index: *p.get(3)? }),
        _ => None,
    }
}

fn parse_optimizer_time(p: &[u8]) -> Option<Event> {
    if p.len() < 7 || p[1] != OPTIMIZER_NC {
        return None;
    }
    let part = |supported: u8, seconds: u8| if supported == 1 { seconds } else { 0 };
    Some(Event::OptimizerTime(p[2].saturating_add(part(p[3], p[4])).saturating_add(part(p[5], p[6]))))
}

fn parse_optimizer_status(p: &[u8]) -> Option<Event> {
    if p.len() < 4 || p[1] != OPTIMIZER_NC {
        return None;
    }
    let phase = match p[3] {
        0x00 => OptimizerPhase::Idle,
        0x01 => OptimizerPhase::MeasuringFit,
        0x02 => OptimizerPhase::MeasuringPressure,
        0x10 => OptimizerPhase::Optimizing,
        0x11 => OptimizerPhase::Finished,
        _ => return None,
    };
    Some(Event::OptimizerStatus { available: p[2] == 0, phase })
}

fn parse_optimizer_result(p: &[u8]) -> Option<Event> {
    if p.len() < 6 || p[1] != OPTIMIZER_NC {
        return None;
    }
    Some(Event::OptimizerResult {
        fit_measured: p[2] == 1 && p[3] == 1,
        pressure: (p[4] == 1 && p[5] != 0).then_some(p[5]),
    })
}

fn parse_audio(p: &[u8]) -> Option<Event> {
    if p.len() < 4 {
        return None;
    }
    match p[1] {
        0x01 => {
            let mode = match p[3] {
                0x00 => ConnectionMode::SoundQuality,
                0x01 => ConnectionMode::StableConnection,
                _ => return None,
            };
            Some(Event::ConnectionMode(mode))
        }
        AUDIO_UPSCALING => Some(Event::Switch(Switch::Upscaling, p[3] != 0)),
        _ => None,
    }
}

fn parse_system_ext(p: &[u8]) -> Option<Event> {
    if p.len() < 6 || p[1] != SYSTEM_SMART_TALKING {
        return None;
    }
    let sensitivity = match p[3] {
        0x00 => SpeakSensitivity::Auto,
        0x01 => SpeakSensitivity::High,
        0x02 => SpeakSensitivity::Low,
        _ => return None,
    };
    let timeout = match p[5] {
        0x00 => SpeakTimeout::Short,
        0x01 => SpeakTimeout::Standard,
        0x02 => SpeakTimeout::Long,
        0x03 => SpeakTimeout::Off,
        _ => return None,
    };
    Some(Event::SpeakToChatConfig(SpeakToChatConfig {
        sensitivity,
        focus_on_voice: p[4] == 0x01,
        timeout,
    }))
}

fn parse_auto_power_off_options(p: &[u8]) -> Option<Event> {
    if p[1] != SYSTEM_AUTO_POWER_OFF {
        return None;
    }
    let count = *p.get(2)? as usize;
    Some(Event::AutoPowerOffOptions(p.get(3..3 + count)?.to_vec()))
}

fn parse_system(p: &[u8]) -> Option<Event> {
    if p.len() < 4 {
        return None;
    }
    match p[1] {
        SYSTEM_AUTO_POWER_OFF => Some(Event::AutoPowerOff(p[3])),
        SYSTEM_CONTROL_BY_WEARING => Some(Event::Switch(Switch::PauseWhenRemoved, p[3] == 1)),
        SYSTEM_SMART_TALKING if !(p[0] == 0xF9 && p[2] == 0x02) => {
            Some(Event::Switch(Switch::SpeakToChat, p[3] == 1))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::framing::{unpack, TYPE_ACK, TYPE_DATA_MDR};
    use super::super::Battery;
    use super::*;

    const T1: u8 = TYPE_DATA_MDR;

    fn noise(mode: NoiseMode, level: u8, voice: bool) -> NoiseState {
        NoiseState { mode, ambient_level: level, focus_on_voice: voice }
    }

    #[test]
    fn noise_commands_match_the_v1_layout() {
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::NoiseCancelling, 12, false), true),
            [0x68, 0x02, 0x11, 0x02, 0x02, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::Wind, 12, false), true),
            [0x68, 0x02, 0x11, 0x02, 0x01, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::Ambient, 12, true), true),
            [0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x01, 0x0C]
        );
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::Off, 12, false), true),
            [0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0x0C]
        );
    }

    #[test]
    fn headsets_without_a_wind_mode_get_plain_on_and_off() {
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::NoiseCancelling, 5, false), false),
            [0x68, 0x02, 0x11, 0x00, 0x01, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            set_noise(NoiseKind::Both, noise(NoiseMode::Ambient, 5, false), false),
            [0x68, 0x02, 0x11, 0x00, 0x00, 0x01, 0x00, 0x05]
        );
    }

    #[test]
    fn ambient_level_zero_is_never_sent_in_ambient_mode() {
        assert_eq!(set_noise(NoiseKind::Both, noise(NoiseMode::Ambient, 0, false), true)[7], 1);
        assert_eq!(set_noise(NoiseKind::Both, noise(NoiseMode::Ambient, 20, false), true)[7], 20);
    }

    #[test]
    fn noise_replies_round_trip() {
        for state in [
            noise(NoiseMode::NoiseCancelling, 0, false),
            noise(NoiseMode::Wind, 0, false),
            noise(NoiseMode::Ambient, 7, true),
            noise(NoiseMode::Ambient, 20, false),
            noise(NoiseMode::Off, 7, false),
        ] {
            let mut reply = set_noise(NoiseKind::Both, state, true);
            reply[0] = 0x69;
            assert_eq!(parse(T1, &reply), [Event::Noise(state)]);
        }
    }

    #[test]
    fn parses_single_battery() {
        assert_eq!(
            parse(T1, &[0x11, 0x00, 80, 0]),
            [Event::Battery(Battery { level: 80, charging: false })]
        );
        assert_eq!(
            parse(T1, &[0x13, 0x00, 100, 1]),
            [Event::Battery(Battery { level: 100, charging: true })]
        );
        assert_eq!(get_battery(), [0x10, 0x00]);
    }

    #[test]
    fn equalizer_bands_use_a_plus_ten_offset() {
        assert_eq!(set_eq_bands(3, &[-10, 0, 2, 10, -4]), [0x58, 0x01, 0xFF, 0x06, 13, 0, 10, 12, 20, 6]);
        assert_eq!(
            parse(T1, &[0x57, 0x01, 0x16, 0x06, 17, 10, 10, 10, 10, 10]),
            [Event::Eq(EqState { preset: 0x16, clear_bass: Some(7), bands: vec![0; 5], range: 10 })]
        );
        assert_eq!(set_eq_preset(0x16), [0x58, 0x01, 0x16, 0x00]);
    }

    #[test]
    fn builds_the_playback_and_settings_commands() {
        assert_eq!(set_volume(21), [0xA8, 0x01, 0x20, 21]);
        assert_eq!(set_volume(200), [0xA8, 0x01, 0x20, 30]);
        assert_eq!(transport(Transport::Play), [0xA4, 0x01, 0x00, 0x07]);
        assert_eq!(transport(Transport::Pause), [0xA4, 0x01, 0x00, 0x01]);
        assert_eq!(transport(Transport::Next), [0xA4, 0x01, 0x00, 0x02]);
        assert_eq!(transport(Transport::Previous), [0xA4, 0x01, 0x00, 0x03]);
        assert_eq!(set_upscaling(true), [0xE8, 0x02, 0x00, 0x01]);
        assert_eq!(set_auto_power_off(0x11), [0xF8, 0x04, 0x01, 0x11, 0x00]);
        assert_eq!(set_general_setting(0xD2, false), [0xD8, 0xD2, 0x01, 0x00]);
        assert_eq!(set_voice_guidance(true), [0x48, 0x01, 0x01, 0x01]);
        assert_eq!(answer_alert(0x01, false), [0x98, 0x01, 0x01, 0x00]);
        assert_eq!(power_off(), [0x22, 0x00, 0x01]);
    }

    #[test]
    fn the_same_command_number_means_different_things_in_each_table() {
        assert_eq!(parse(T1, &[0x47, 0x01, 0x01, 0x01]), [Event::Ignored]);
        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &[0x47, 0x01, 0x01, 0x01]),
            [Event::Switch(Switch::VoiceGuidance, true)]
        );
    }

    #[test]
    fn speak_to_chat_and_pausing_when_taken_off() {
        assert_eq!(set_speak_to_chat(true), [0xF8, 0x05, 0x01, 0x01]);
        assert_eq!(set_pause_when_removed(false), [0xFC, 0x03, 0x00, 0x00]);
        assert_eq!(parse(T1, &[0xF7, 0x05, 0x00, 0x01]), [Event::Switch(Switch::SpeakToChat, true)]);
        assert_eq!(parse(T1, &[0xF9, 0x05, 0x01, 0x00]), [Event::Switch(Switch::SpeakToChat, false)]);
        assert_eq!(parse(T1, &[0xF9, 0x05, 0x02, 0x01]), [Event::Ignored]);
        assert_eq!(parse(T1, &[0xF7, 0x03, 0x00, 0x01]), [Event::Switch(Switch::PauseWhenRemoved, true)]);
        assert_eq!(parse(T1, &[0xF7, 0x04, 0x01, 0x11, 0x00]), [Event::AutoPowerOff(0x11)]);
    }

    #[test]
    fn reads_the_model_name_and_colour() {
        let mut name = vec![0x05, 0x01, 10];
        name.extend(b"WH-1000XM4");
        assert_eq!(parse(T1, &name), [Event::ModelName("WH-1000XM4".into())]);
        assert_eq!(parse(T1, &[0x05, 0x03, 0x30, 0x01]), [Event::ModelColour(0x01)]);
        assert_eq!(get_model_name(), [0x04, 0x01]);
        assert_eq!(get_series_and_colour(), [0x04, 0x03]);
    }

    #[test]
    fn builds_optimizer_and_button_messages() {
        assert_eq!(set_optimizer(true), [0x84, 0x01, 0x00, 0x01]);
        assert_eq!(set_optimizer(false), [0x84, 0x01, 0x00, 0x00]);
        assert_eq!(get_optimizer_status(), [0x82, 0x01]);
        assert_eq!(set_general_setting_choice(0xD1, 2), [0xD8, 0xD1, 0x02, 0x02]);
        let phase = |byte| parse(TYPE_DATA_MDR, &[0x85, 0x01, 0x00, byte]);
        assert_eq!(phase(0x01), [Event::OptimizerStatus { available: true, phase: OptimizerPhase::MeasuringFit }]);
        assert_eq!(phase(0x02), [Event::OptimizerStatus { available: true, phase: OptimizerPhase::MeasuringPressure }]);
        assert_eq!(phase(0x10), [Event::OptimizerStatus { available: true, phase: OptimizerPhase::Optimizing }]);
        assert_eq!(phase(0x11), [Event::OptimizerStatus { available: true, phase: OptimizerPhase::Finished }]);
        assert_eq!(
            parse(TYPE_DATA_MDR, &[0x89, 0x01, 0x01, 0x00, 0x01, 0x00]),
            [Event::OptimizerResult { fit_measured: false, pressure: None }]
        );
    }

    #[test]
    fn ignores_truncated_payloads_and_reports_unknown_ones() {
        assert!(parse(T1, &[]).is_empty());
        assert_eq!(parse(T1, &[0x69, 0x02, 0x11]), [Event::Ignored]);
        assert!(parse(T1, &[0xB7, 0x00, 0x01]).is_empty());
    }

    fn replay() -> Vec<Event> {
        let recording = include_str!("fixtures/xm4-reference.txt");
        let mut events = Vec::new();
        let mut frames = 0;
        for line in recording.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let raw: Vec<u8> =
                (0..line.len()).step_by(2).map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap()).collect();
            let frame = unpack(&raw).unwrap_or_else(|| panic!("a recorded frame did not unpack: {line}"));
            frames += 1;
            if frame.kind == TYPE_ACK {
                continue;
            }
            let parsed = parse(frame.kind, &frame.payload);
            assert!(!parsed.is_empty(), "a recorded message is not known: {:02x?}", frame.payload);
            events.extend(parsed);
        }
        assert_eq!(frames, 187);
        events
    }

    #[test]
    fn understands_every_frame_in_reference_recording() {
        let events = replay();
        let used = events.iter().filter(|e| **e != Event::Ignored).count();
        assert!(used > 40, "only {used} recorded messages were put to use");
        assert!(events.contains(&Event::NoiseCapability(NoiseCapability {
            modes: vec![NoiseMode::NoiseCancelling, NoiseMode::Wind, NoiseMode::Ambient, NoiseMode::Off],
            wind_mode: true,
            max_ambient_level: 20,
            focus_on_voice: true,
        })));
        assert!(events.contains(&Event::GeneralSettingInfo {
            slot: 0xD2,
            name: "TOUCH_PANEL_SETTING".into(),
            boolean: true,
        }));
    }

    #[test]
    fn connection_mode_and_speak_to_chat_config_round_trip() {
        assert_eq!(get_connection_mode(), [0xE6, 0x01]);
        assert_eq!(set_connection_mode(ConnectionMode::SoundQuality), [0xE8, 0x01, 0x00, 0x00]);
        assert_eq!(set_connection_mode(ConnectionMode::StableConnection), [0xE8, 0x01, 0x00, 0x01]);
        assert_eq!(
            parse(TYPE_DATA_MDR, &[0xE7, 0x01, 0x00, 0x00]),
            vec![Event::ConnectionMode(ConnectionMode::SoundQuality)]
        );
        assert_eq!(
            parse(TYPE_DATA_MDR, &[0xE9, 0x01, 0x00, 0x01]),
            vec![Event::ConnectionMode(ConnectionMode::StableConnection)]
        );

        let cfg = SpeakToChatConfig {
            sensitivity: SpeakSensitivity::High,
            focus_on_voice: true,
            timeout: SpeakTimeout::Long,
        };
        assert_eq!(get_speak_to_chat_config(), [0xFA, 0x05]);
        assert_eq!(set_speak_to_chat_config(cfg), [0xFC, 0x05, 0x00, 0x01, 0x01, 0x02]);
        assert_eq!(
            parse(TYPE_DATA_MDR, &[0xFB, 0x05, 0x00, 0x00, 0x00, 0x01]),
            vec![Event::SpeakToChatConfig(SpeakToChatConfig {
                sensitivity: SpeakSensitivity::Auto,
                focus_on_voice: false,
                timeout: SpeakTimeout::Standard,
            })]
        );
        assert_eq!(
            parse(TYPE_DATA_MDR, &[0xFD, 0x05, 0x00, 0x02, 0x01, 0x03]),
            vec![Event::SpeakToChatConfig(SpeakToChatConfig {
                sensitivity: SpeakSensitivity::Low,
                focus_on_voice: true,
                timeout: SpeakTimeout::Off,
            })]
        );
    }

    #[test]
    fn peripheral_device_management_and_alert_builders_round_trip() {
        assert_eq!(set_alert_status(true), [0x94, 0x01, 0x00]);
        assert_eq!(get_general_setting_status(0xD2), [0xD2, 0xD2]);
        assert_eq!(parse(T1, &[0xD3, 0xD2, 0x00]), [Event::GeneralSettingAvailable { slot: 0xD2, available: true }]);
        assert_eq!(parse(T1, &[0xD5, 0xD2, 0x01]), [Event::GeneralSettingAvailable { slot: 0xD2, available: false }]);

        assert_eq!(get_peripheral_capability(), [0x30, 0x01]);
        assert_eq!(get_peripheral_status(), [0x32, 0x01]);
        assert_eq!(get_peripheral_param(), [0x36, 0x01]);
        assert_eq!(set_pairing_mode(true), [0x34, 0x01, 0x01, 0x00]);
        assert_eq!(set_pairing_mode(false), [0x34, 0x01, 0x00, 0x00]);
        let mut expected_action = vec![0x3C, 0x01, 0x00, 0x01];
        expected_action.extend_from_slice(b"A4:F8:41:20:7B:AA");
        assert_eq!(
            set_peripheral_action(PeripheralAction::Connect, "A4:F8:41:20:7B:AA").as_deref(),
            Some(expected_action.as_slice())
        );

        let mut action_reply = vec![0x3D, 0x01, 0x00, 0x00];
        action_reply.extend_from_slice(b"A4:F8:41:20:7B:AA");
        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &action_reply),
            [Event::PeripheralActionResult {
                action: PeripheralAction::Disconnect,
                result: 0x00,
                mac: "A4:F8:41:20:7B:AA".into(),
            }]
        );

        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &[0x31, 0x01, 0x08, 0x02, 0x01]),
            [Event::PeripheralCapability { max_paired: 8, max_connected: 2 }]
        );
        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &[0x33, 0x01, 0x00, 0x00]),
            [Event::PeripheralPairingMode(false)]
        );
        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &[0x35, 0x01, 0x01, 0x00]),
            [Event::PeripheralPairingMode(true)]
        );

        let mut list = vec![0x37, 0x01, 0x02];
        list.extend_from_slice(b"2C:7B:A0:6B:ED:FF");
        list.extend_from_slice(&[0x02, 0x06]);
        list.extend_from_slice(b"AJ_ROG");
        list.extend_from_slice(b"A4:F8:41:20:7B:AA");
        list.extend_from_slice(&[0x00, 0x06]);
        list.extend_from_slice(b"iPhone");
        list.push(0x02);
        assert_eq!(
            parse(TYPE_DATA_MDR_NO2, &list),
            [Event::PairedDevices(vec![
                PairedDevice { mac: "2C:7B:A0:6B:ED:FF".into(), name: "AJ_ROG".into(), connected: true, playback: true },
                PairedDevice { mac: "A4:F8:41:20:7B:AA".into(), name: "iPhone".into(), connected: false, playback: false },
            ])]
        );
    }
}
