//! `xm4-connect.exe --probe`: prints what Windows knows about each paired
//! Bluetooth device and queries the WH-1000XM4 control service. Read-only.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{Result, GUID, HSTRING};
use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceServicesResult, RfcommServiceId};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;

use xm4_core::protocol::framing::{pack, TYPE_ACK, TYPE_DATA_MDR, TYPE_DATA_MDR_NO2};
use xm4_core::protocol::{v1, Event};

use super::link::{Incoming, Link};
use super::{audio, find_xm4_device, init_thread, is_xm4_name, radio_is_on, service_uuid};

fn describe(result: Result<RfcommDeviceServicesResult>) -> String {
    let result = match result {
        Ok(result) => result,
        Err(e) => return format!("failed: {}", e.message()),
    };
    let status = result.Error().map(|e| format!("{e:?}")).unwrap_or_else(|e| e.message());
    let mut lines = vec![format!("status {status}")];
    if let Ok(services) = result.Services() {
        for service in &services {
            let uuid = service.ServiceId().and_then(|id| id.Uuid()).unwrap_or(GUID::zeroed());
            let name = service.ConnectionServiceName().unwrap_or_default();
            lines.push(format!("      {uuid:?}  {name}"));
        }
        if services.Size().unwrap_or(0) == 0 {
            lines.push("      (no services)".into());
        }
    }
    lines.join("\n")
}

fn query(device: &BluetoothDevice, uuid: GUID, mode: BluetoothCacheMode) -> String {
    describe(
        RfcommServiceId::FromUuid(uuid)
            .and_then(|id| device.GetRfcommServicesForIdWithCacheModeAsync(&id, mode))
            .and_then(|op| op.get()),
    )
}

pub fn run(write_test: bool) {
    init_thread();
    println!("Bluetooth radio on: {}", radio_is_on());

    let list = || -> Result<()> {
        let selector: HSTRING = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
        let paired = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.get()?;
        println!("Paired devices: {}", paired.Size()?);
        for info in &paired {
            let Ok(device) = BluetoothDevice::FromIdAsync(&info.Id()?).and_then(|op| op.get()) else {
                println!("- {} (could not be opened)", info.Name().unwrap_or_default());
                continue;
            };
            let name = device.Name().map(|n| n.to_string()).unwrap_or_default();
            let connected = device.ConnectionStatus().ok() == Some(BluetoothConnectionStatus::Connected);
            let xm4 = is_xm4_name(&name);
            println!(
                "- {name}  [{:012X}]  connected={connected}  xm4={xm4}",
                device.BluetoothAddress().unwrap_or(0),
            );
            if !xm4 {
                continue;
            }
            let uuid = service_uuid();
            println!("    V1 control service, cached:   {}", query(&device, uuid, BluetoothCacheMode::Cached));
            println!("    V1 control service, uncached: {}", query(&device, uuid, BluetoothCacheMode::Uncached));
            println!(
                "    all serial services, uncached: {}",
                describe(
                    device
                        .GetRfcommServicesWithCacheModeAsync(BluetoothCacheMode::Uncached)
                        .and_then(|op| op.get())
                )
            );
        }
        Ok(())
    };
    if let Err(e) = list() {
        println!("Probe failed: {}", e.message());
    }

    println!();
    match find_xm4_device(None) {
        Some(device) if device.is_connected() => {
            let target = device.audio_target();
            println!("Container id: {:?}", device.container_id);
            match audio::list_filters(&target) {
                Ok(filters) => {
                    println!("Audio filters for connect / disconnect: {}", filters.len());
                    for filter in filters {
                        println!("    {filter}");
                    }
                }
                Err(e) => println!("Audio filters could not be listed: {e}"),
            }
            println!();
            if let Err(e) = talk(&device.name, Link::open(device.address), write_test) {
                println!("Control link: {e}");
            }
        }
        Some(device) => println!("{} is paired but not connected; skipping the control link.", device.name),
        None => println!("No Sony WH-1000XM4 found among the paired devices."),
    }
}

fn talk(
    name: &str,
    opened: std::result::Result<Link, String>,
    write_test: bool,
) -> std::result::Result<(), String> {
    let link = opened?;
    println!("Control link to {name} open (Sony MDR v1)");
    let (tx, rx) = mpsc::channel();
    link.spawn_reader(move |incoming| {
        let _ = tx.send(incoming);
    });

    let mut noise = None;
    let mut wind_mode = false;
    const T1: u8 = TYPE_DATA_MDR;
    const T2: u8 = TYPE_DATA_MDR_NO2;

    let mut queries: Vec<(&str, u8, Vec<u8>)> = vec![
        ("protocol info", T1, v1::get_protocol_info()),
        ("support functions", T1, v1::get_support_functions()),
        ("model name", T1, v1::get_model_name()),
        ("firmware version", T1, v1::get_firmware_version()),
        ("series and colour", T1, v1::get_series_and_colour()),
        ("battery", T1, v1::get_battery()),
        ("noise control layout", T1, v1::get_noise_capability(v1::NoiseKind::Both)),
        ("noise control", T1, v1::get_noise(v1::NoiseKind::Both)),
        ("equalizer", T1, v1::get_eq()),
        ("codec", T1, v1::get_codec()),
        ("volume", T1, v1::get_volume()),
        ("playback", T1, v1::get_playback()),
        ("DSEE upscaling", T1, v1::get_upscaling()),
        ("connection mode capability (0xE0 0x01)", T1, vec![0xE0, 0x01]),
        ("connection mode value (0xE6 0x01)", T1, vec![0xE6, 0x01]),
        ("Speak-to-Chat", T1, v1::get_speak_to_chat()),
        ("Speak-to-Chat cap 0x05 (0xF0 0x05)", T1, vec![0xF0, 0x05]),
        ("Speak-to-Chat ext 0x05 (0xFA 0x05)", T1, vec![0xFA, 0x05]),
        ("Speak-to-Chat cap 0x06 (0xF0 0x06)", T1, vec![0xF0, 0x06]),
        ("Speak-to-Chat param 0x06 (0xF6 0x06)", T1, vec![0xF6, 0x06]),
        ("Speak-to-Chat ext 0x06 (0xFA 0x06)", T1, vec![0xFA, 0x06]),
        ("pause when removed", T1, v1::get_pause_when_removed()),
        ("auto power-off choices", T1, v1::get_auto_power_off_options()),
        ("auto power-off", T1, v1::get_auto_power_off()),
        ("optimizer time", T1, v1::get_optimizer_time()),
        ("optimizer status", T1, v1::get_optimizer_status()),
        ("optimizer result", T1, v1::get_optimizer_result()),
        ("general setting 0xD1 info", T1, v1::get_general_setting_info(0xD1)),
        ("general setting 0xD1 value", T1, v1::get_general_setting(0xD1)),
        ("general setting 0xD2 info", T1, v1::get_general_setting_info(0xD2)),
        ("general setting 0xD2 value", T1, v1::get_general_setting(0xD2)),
        ("general setting 0xD3 info", T1, v1::get_general_setting_info(0xD3)),
        ("general setting 0xD3 value", T1, v1::get_general_setting(0xD3)),
        ("voice guidance (table 2)", T2, v1::get_voice_guidance()),
        // Read-only Table 2 Multipoint probes (for Task 3.6 verification):
        ("table 2 support functions", T2, vec![0x06, 0x00]),
        ("table 2 paired devices (0x00)", T2, vec![0x36, 0x00]),
        ("table 2 paired devices with class (0x02)", T2, vec![0x36, 0x02]),
    ];

    if write_test {
        queries.push(("set noise control to its current value", T1, Vec::new()));
    }

    let mut seq = 0u8;
    for (label, kind, mut payload) in queries {
        if payload.is_empty() {
            let Some(current) = noise else {
                println!("> {label}: skipped, the current mode is unknown");
                continue;
            };
            payload = v1::set_noise(v1::NoiseKind::Both, current, wind_mode);
        }
        println!("> {label} (table {}): {payload:02x?}", if kind == T2 { 2 } else { 1 });
        link.send(&pack(kind, seq, &payload))?;
        let mut deadline = Instant::now() + Duration::from_millis(1500);
        let (mut acked, mut answered) = (false, false);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(Incoming::Frame(frame)) if frame.is_ack() => {
                    seq = frame.seq;
                    acked = true;
                }
                Ok(Incoming::Frame(frame)) => {
                    link.send(&pack(TYPE_ACK, 1u8.wrapping_sub(frame.seq), &[]))?;
                    let events = v1::parse(frame.kind, &frame.payload);
                    println!("  < type {:#04x}  {:02x?}", frame.kind, frame.payload);
                    println!("    understood as {events:?}");
                    for event in &events {
                        match event {
                            Event::Noise(state) => noise = Some(*state),
                            Event::NoiseCapability(cap) => wind_mode = cap.wind_mode,
                            _ => {}
                        }
                    }
                    answered = true;
                    deadline = Instant::now() + Duration::from_millis(250);
                }
                Ok(Incoming::Closed(why)) => {
                    return Err(format!("closed by the headset: {}", why.unwrap_or_else(|| "no reason given".into())));
                }
                Ok(Incoming::Bytes(_)) => {}
                Err(_) => break,
            }
        }
        if !acked {
            println!("  (not acknowledged)");
        } else if !answered {
            println!("  (acknowledged, no reply)");
        }
    }
    Ok(())
}
