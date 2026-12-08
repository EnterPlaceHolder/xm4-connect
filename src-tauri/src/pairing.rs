//! Offers to pair a nearby Sony WH-1000XM4 in pairing mode using Windows BLE
//! Swift Pair / Fast Pair advertisements, automatically pausing BLE scans when
//! a WH-1000XM4 is already paired.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::core::{IInspectable, Ref, Result};
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEScanningMode,
};
use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothMajorClass};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationUpdate, DevicePairingKinds,
    DevicePairingRequestedEventArgs, DevicePairingResultStatus,
    DeviceInformationCustomPairing,
};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, IBuffer};
use xm4_core::session::{self, Command, Phase, Snapshot};

const SERVICE_DATA: u8 = 0x16;
const COMPLETE_NAME: u8 = 0x09;
const MICROSOFT: u16 = 0x0006;
const HEARD_FOR: Duration = Duration::from_secs(30);

/// Populated only after confirming a 3-byte Fast Pair model ID via `--probe-pairing`.
/// Swift Pair + BLE Complete Name (`"WH-1000XM4"` / `"LE_WH-1000XM4"`) work without it.
const FAST_PAIR_MODELS: &[(u32, &str)] = &[];

pub fn classic_name(name: &str) -> &str {
    let trimmed = name.trim();
    trimmed.strip_prefix("LE_").unwrap_or(trimmed)
}

fn key(name: &str) -> String {
    classic_name(name).to_ascii_lowercase()
}

fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

pub fn supported(name: &str) -> bool {
    crate::bluetooth::is_xm4_name(classic_name(name))
}

pub fn fast_pair_model(section: &[u8]) -> Option<u32> {
    match section {
        [0x2C, 0xFE, a, b, c] => Some(u32::from_be_bytes([0, *a, *b, *c])),
        _ => None,
    }
}

pub fn fast_pair_name(model: u32) -> Option<&'static str> {
    FAST_PAIR_MODELS
        .iter()
        .find(|(id, _)| *id == model)
        .map(|(_, name)| *name)
}

pub fn swift_pair(data: &[u8]) -> Option<(Option<u64>, Option<String>)> {
    if data.len() < 3 || data[0] != 0x03 {
        return None;
    }
    let (address, name_at) = match data[1] {
        0x01 => (
            data.get(3..9)
                .map(|a| u64::from_le_bytes([a[0], a[1], a[2], a[3], a[4], a[5], 0, 0])),
            12,
        ),
        0x02 => (None, 6),
        _ => (None, 3),
    };
    let name = data
        .get(name_at..)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .map(|name| name.trim_matches(char::from(0)).trim().to_owned())
        .filter(|name| !name.is_empty());
    Some((address, name))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub name: Option<String>,
    pub address: Option<u64>,
    pub how: String,
}

fn bytes(buffer: &IBuffer) -> Option<Vec<u8>> {
    let mut read = vec![0u8; buffer.Length().ok()? as usize];
    if !read.is_empty() {
        DataReader::FromBuffer(buffer).ok()?.ReadBytes(&mut read).ok()?;
    }
    Some(read)
}

type Names = Mutex<HashMap<u64, String>>;

fn read(args: &BluetoothLEAdvertisementReceivedEventArgs, names: &Names) -> Option<Said> {
    let sender = args.BluetoothAddress().ok()?;
    let advertisement = args.Advertisement().ok()?;
    let sections = advertisement.DataSections().ok()?;
    let mut names = names.lock().ok()?;

    let mut model = None;
    for section in &sections {
        let Some(data) = section.Data().ok().and_then(|d| bytes(&d)) else {
            continue;
        };
        match section.DataType().ok() {
            Some(COMPLETE_NAME) => {
                if let Ok(name) = String::from_utf8(data) {
                    if names.len() > 512 {
                        names.clear();
                    }
                    names.insert(sender, name);
                }
            }
            Some(SERVICE_DATA) => model = model.or(fast_pair_model(&data)),
            _ => {}
        }
    }

    let mut said = Said {
        name: None,
        address: None,
        how: String::new(),
    };
    let mut pairable = false;
    if let Some(model) = model {
        pairable = true;
        said.how = format!("Fast Pair {model:06x}");
        said.name = fast_pair_name(model).map(str::to_owned);
    }
    said.name = said.name.or_else(|| names.get(&sender).cloned());
    if let Ok(makers) = advertisement.ManufacturerData() {
        for maker in &makers {
            if maker.CompanyId().ok() != Some(MICROSOFT) {
                continue;
            }
            let Some((address, name)) = maker
                .Data()
                .ok()
                .and_then(|d| bytes(&d))
                .and_then(|d| swift_pair(&d))
            else {
                continue;
            };
            pairable = true;
            said.how = if said.how.is_empty() {
                "Swift Pair".into()
            } else {
                format!("{}, Swift Pair", said.how)
            };
            said.address = address;
            if name.is_some() {
                said.name = name;
            }
        }
    }
    pairable.then_some(said)
}

fn listen(on_heard: impl Fn(Said) + Send + 'static) -> Result<BluetoothLEAdvertisementWatcher> {
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
    let names = Names::default();
    watcher.Received(&TypedEventHandler::new(
        move |_, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            if let Some(said) = args.as_ref().and_then(|args| read(args, &names)) {
                on_heard(said);
            }
            Ok(())
        },
    ))?;
    watcher.Start()?;
    Ok(watcher)
}

fn paired_names() -> Vec<String> {
    let list = || -> Result<Vec<String>> {
        let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
        let paired = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.get()?;
        Ok((&paired)
            .into_iter()
            .filter_map(|info| info.Name().ok())
            .map(|name| name.to_string())
            .collect())
    };
    list().unwrap_or_default()
}

fn is_paired(name: &str, address: Option<u64>) -> bool {
    if let Some(address) = address {
        let known = BluetoothDevice::FromBluetoothAddressAsync(address)
            .and_then(|found| found.get())
            .and_then(|device| device.DeviceInformation())
            .and_then(|info| info.Pairing())
            .and_then(|pairing| pairing.IsPaired());
        if let Ok(paired) = known {
            return paired;
        }
    }
    paired_names().iter().any(|paired| same(paired, name))
}

struct Found {
    info: DeviceInformation,
    name: String,
    address: u64,
    audio: bool,
}

fn describe(info: DeviceInformation) -> Option<Found> {
    let device = BluetoothDevice::FromIdAsync(&info.Id().ok()?)
        .and_then(|device| device.get())
        .ok()?;
    Some(Found {
        name: info.Name().map(|name| name.to_string()).unwrap_or_default(),
        address: device.BluetoothAddress().unwrap_or(0),
        audio: device
            .ClassOfDevice()
            .and_then(|class| class.MajorClass())
            .is_ok_and(|major| major == BluetoothMajorClass::AudioVideo),
        info,
    })
}

enum Seen {
    Device(DeviceInformation),
    More(DeviceInformationUpdate),
    LookedAround,
}

fn search(seconds: u64, mut each: impl FnMut(Option<Found>) -> bool) {
    let mut look = || -> Result<()> {
        let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(false)?;
        let watcher = DeviceInformation::CreateWatcherAqsFilter(&selector)?;
        let (tx, rx) = mpsc::channel();
        let (added, updated, done) = (tx.clone(), tx.clone(), tx);
        watcher.Added(&TypedEventHandler::new(move |_, info: Ref<DeviceInformation>| {
            if let Some(info) = info.as_ref() {
                let _ = added.send(Seen::Device(info.clone()));
            }
            Ok(())
        }))?;
        watcher.Updated(&TypedEventHandler::new(
            move |_, update: Ref<DeviceInformationUpdate>| {
                if let Some(update) = update.as_ref() {
                    let _ = updated.send(Seen::More(update.clone()));
                }
                Ok(())
            },
        ))?;
        watcher.Removed(&TypedEventHandler::new(
            |_, _: Ref<DeviceInformationUpdate>| Ok(()),
        ))?;
        watcher.EnumerationCompleted(&TypedEventHandler::new(move |_, _: Ref<IInspectable>| {
            let _ = done.send(Seen::LookedAround);
            Ok(())
        }))?;
        watcher.Start()?;

        let deadline = Instant::now() + Duration::from_secs(seconds);
        let mut known: HashMap<String, DeviceInformation> = HashMap::new();
        while Instant::now() < deadline {
            let found = match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Seen::Device(info)) => {
                    known.insert(info.Id()?.to_string(), info.clone());
                    describe(info)
                }
                Ok(Seen::More(update)) => match known.get(&update.Id()?.to_string()) {
                    Some(info) => {
                        info.Update(&update)?;
                        describe(info.clone())
                    }
                    None => None,
                },
                Ok(Seen::LookedAround) | Err(_) => None,
            };
            if each(found) {
                break;
            }
        }
        watcher.Stop()
    };
    if let Err(e) = look() {
        crate::log!("Pairing search failed: {}", e.message());
    }
}

fn pair_with(info: &DeviceInformation) -> std::result::Result<(), String> {
    let asked_for_a_code = Arc::new(AtomicBool::new(false));
    let pair = || -> Result<DevicePairingResultStatus> {
        let pairing = info.Pairing()?;
        if pairing.IsPaired()? {
            return Ok(DevicePairingResultStatus::AlreadyPaired);
        }
        let custom = pairing.Custom()?;
        let asked = asked_for_a_code.clone();
        let token = custom.PairingRequested(&TypedEventHandler::new(
            move |_: Ref<DeviceInformationCustomPairing>,
                  args: Ref<DevicePairingRequestedEventArgs>| {
                if let Some(args) = args.as_ref() {
                    if args.PairingKind()? == DevicePairingKinds::ConfirmOnly {
                        args.Accept()?;
                    } else {
                        asked.store(true, Ordering::Relaxed);
                    }
                }
                Ok(())
            },
        ))?;
        let result = custom.PairAsync(DevicePairingKinds::ConfirmOnly)?.get();
        let _ = custom.RemovePairingRequested(token);
        result?.Status()
    };
    match pair() {
        Ok(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired) => Ok(()),
        _ if asked_for_a_code.load(Ordering::Relaxed) => Err(
            "Headphones asked for a pairing code. Pair them in Windows Bluetooth settings instead."
                .into(),
        ),
        Ok(status) => Err(format!(
            "Pairing didn't work (status {}). Put WH-1000XM4 in pairing mode and retry.",
            status.0
        )),
        Err(e) => Err(format!(
            "Pairing didn't work ({}). Put WH-1000XM4 in pairing mode and retry.",
            e.message()
        )),
    }
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Offered,
    Working,
    Failed,
}

#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub name: String,
    pub stage: Stage,
    pub message: Option<String>,
}

struct Offer {
    name: String,
    address: Option<u64>,
    stage: Stage,
    message: Option<String>,
    last_heard: Instant,
    preview: bool,
}

impl Offer {
    fn view(&self) -> View {
        View {
            name: self.name.clone(),
            stage: self.stage,
            message: self.message.clone(),
        }
    }
}

#[derive(Default)]
struct State {
    offer: Option<Offer>,
    declined: HashSet<String>,
}

enum Msg {
    Heard(Said),
    Pair,
    Wanted(bool),
    HasPairedHeadset(bool),
}

pub struct Hooks {
    pub changed: Box<dyn Fn(Option<View>, bool) + Send>,
    pub session: session::Handle,
    pub snapshot: Box<dyn Fn() -> Snapshot + Send>,
}

pub struct Pairing {
    tx: Sender<Msg>,
    state: Arc<Mutex<State>>,
}

impl Pairing {
    pub fn start(wanted: bool, hooks: Hooks) -> Pairing {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let worker = Worker {
            rx,
            tx: tx.clone(),
            state: state.clone(),
            hooks,
            watcher: None,
            busy: Arc::new(AtomicBool::new(false)),
            logged: HashSet::new(),
            passed_over: HashMap::new(),
            wanted,
            has_paired: false,
        };
        thread::Builder::new()
            .name("pairing-offers".into())
            .spawn(move || worker.run())
            .expect("failed to start pairing-offers thread");
        Pairing { tx, state }
    }

    pub fn view(&self) -> Option<View> {
        self.state.lock().unwrap().offer.as_ref().map(Offer::view)
    }

    pub fn pair_now(&self) {
        let _ = self.tx.send(Msg::Pair);
    }

    pub fn not_now(&self) {
        let mut state = self.state.lock().unwrap();
        if let Some(offer) = state.offer.take() {
            state.declined.insert(key(&offer.name));
        }
    }

    pub fn set_wanted(&self, wanted: bool) {
        let _ = self.tx.send(Msg::Wanted(wanted));
    }

    pub fn set_has_paired(&self, has_paired: bool) {
        let _ = self.tx.send(Msg::HasPairedHeadset(has_paired));
    }
}

struct Worker {
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    state: Arc<Mutex<State>>,
    hooks: Hooks,
    watcher: Option<BluetoothLEAdvertisementWatcher>,
    busy: Arc<AtomicBool>,
    logged: HashSet<String>,
    passed_over: HashMap<String, Instant>,
    wanted: bool,
    has_paired: bool,
}

impl Worker {
    fn log(&mut self, what: String) {
        if self.logged.len() > 200 {
            self.logged.clear();
        }
        if self.logged.insert(what.clone()) {
            crate::log!("Pairing: {what}");
        }
    }

    fn sync_listening(&mut self) {
        let active = self.wanted && !self.has_paired;
        self.set_listening(active);
        if !active {
            self.withdraw();
        }
    }

    fn run(mut self) {
        crate::bluetooth::init_thread();
        self.sync_listening();
        loop {
            match self.rx.recv_timeout(Duration::from_secs(5)) {
                Ok(Msg::Heard(said)) => self.heard(said),
                Ok(Msg::Pair) => self.pair(),
                Ok(Msg::Wanted(wanted)) => {
                    self.wanted = wanted;
                    self.sync_listening();
                }
                Ok(Msg::HasPairedHeadset(paired)) => {
                    if self.has_paired != paired {
                        self.has_paired = paired;
                        self.sync_listening();
                    }
                }
                Err(RecvTimeoutError::Timeout) => self.tick(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn set_listening(&mut self, active: bool) {
        match (active, self.watcher.take()) {
            (true, Some(watcher)) => self.watcher = Some(watcher),
            (true, None) => {
                let (tx, busy) = (self.tx.clone(), self.busy.clone());
                let started = listen(move |said| {
                    if !busy.load(Ordering::Relaxed) {
                        let _ = tx.send(Msg::Heard(said));
                    }
                });
                match started {
                    Ok(watcher) => self.watcher = Some(watcher),
                    Err(e) => {
                        self.log(format!("could not start BLE pairing watcher: {}", e.message()))
                    }
                }
            }
            (false, Some(watcher)) => {
                let _ = watcher.Stop();
            }
            (false, None) => {}
        }
    }

    fn tick(&mut self) {
        let gone = self.state.lock().unwrap().offer.as_ref().is_some_and(|offer| {
            offer.stage == Stage::Offered
                && !offer.preview
                && offer.last_heard.elapsed() > HEARD_FOR
        });
        if gone {
            self.withdraw();
        }
    }

    fn withdraw(&mut self) {
        if self.state.lock().unwrap().offer.take().is_some() {
            (self.hooks.changed)(None, false);
        }
    }

    fn offer(&mut self, name: String, address: Option<u64>, preview: bool) {
        let offer = Offer {
            name,
            address,
            stage: Stage::Offered,
            message: None,
            last_heard: Instant::now(),
            preview,
        };
        let view = offer.view();
        self.state.lock().unwrap().offer = Some(offer);
        (self.hooks.changed)(Some(view), true);
    }

    fn heard(&mut self, said: Said) {
        if !self.wanted || self.has_paired {
            return;
        }
        let Some(name) = said.name.as_deref().map(classic_name).map(str::to_owned) else {
            return;
        };
        let id = key(&name);
        {
            let mut state = self.state.lock().unwrap();
            if let Some(offer) = state.offer.as_mut() {
                if same(&offer.name, &name) && !offer.preview {
                    offer.last_heard = Instant::now();
                    offer.address = offer.address.or(said.address);
                }
                return;
            }
            if state.declined.contains(&id) {
                return;
            }
        }
        if self
            .passed_over
            .get(&id)
            .is_some_and(|at| at.elapsed() < HEARD_FOR)
        {
            return;
        }
        if !supported(&name) {
            self.passed_over.insert(id, Instant::now());
            return self.log(format!(
                "heard non-XM4 device in pairing mode ({})",
                said.how
            ));
        }
        self.log(format!("heard {name} in pairing mode ({})", said.how));
        if is_paired(&name, said.address) {
            self.passed_over.insert(id, Instant::now());
            return self.log(format!("{name} is already paired"));
        }
        self.log(format!("offering to pair {name}"));
        self.offer(name, said.address, false);
    }

    fn set_stage(&mut self, stage: Stage, message: Option<&str>) -> bool {
        let view = {
            let mut state = self.state.lock().unwrap();
            let Some(offer) = state.offer.as_mut() else {
                return false;
            };
            offer.stage = stage;
            offer.message = message.map(str::to_owned);
            offer.last_heard = Instant::now();
            offer.view()
        };
        (self.hooks.changed)(Some(view), false);
        true
    }

    fn fail(&mut self, why: &str) {
        self.log(format!("failed: {why}"));
        self.set_stage(Stage::Failed, Some(why));
    }

    fn pair(&mut self) {
        let Some((name, address, preview)) = self
            .state
            .lock()
            .unwrap()
            .offer
            .as_ref()
            .map(|o| (o.name.clone(), o.address, o.preview))
        else {
            return;
        };
        self.busy.store(true, Ordering::Relaxed);
        self.find_and_pair(&name, address, preview);
        self.busy.store(false, Ordering::Relaxed);
    }

    fn find_and_pair(&mut self, name: &str, address: Option<u64>, preview: bool) {
        if !self.set_stage(Stage::Working, Some("Looking for WH-1000XM4…")) {
            return;
        }
        if preview {
            thread::sleep(Duration::from_secs(4));
            return self.withdraw();
        }

        let mut theirs = None;
        let mut turned_down = false;
        let mut seen = Vec::new();
        let state = self.state.clone();
        search(45, |found| {
            let Some(device) = found else {
                turned_down = state.lock().unwrap().offer.is_none();
                return turned_down;
            };
            seen.push(format!(
                "search found {}, audio: {}",
                if supported(&device.name) {
                    &device.name
                } else if device.name.is_empty() {
                    "an unnamed device"
                } else {
                    "another device"
                },
                device.audio
            ));
            let wanted = device.audio
                && supported(&device.name)
                && same(&device.name, name)
                && address.is_none_or(|said| said == device.address);
            if wanted {
                theirs = Some(device.info);
            }
            wanted
        });
        for line in seen {
            self.log(line);
        }
        if turned_down {
            return;
        }
        let Some(info) = theirs else {
            return self.fail("Couldn't find WH-1000XM4. Check that it is still in pairing mode.");
        };

        if !self.set_stage(Stage::Working, Some("Pairing…")) {
            return;
        }
        self.log(format!("pairing with {name}"));
        if let Err(why) = pair_with(&info) {
            return self.fail(&why);
        }

        self.set_stage(Stage::Working, Some("Connecting…"));
        for second in 0..40 {
            thread::sleep(Duration::from_secs(1));
            let snapshot = (self.hooks.snapshot)();
            let theirs = snapshot
                .device_name
                .as_deref()
                .is_some_and(|n| same(n, name));
            if theirs && snapshot.phase == Phase::Connected {
                self.log(format!("{name} is paired and connected"));
                return self.withdraw();
            }
            self.hooks.session.send(Command::Rescan);
            if theirs && snapshot.phase == Phase::Disconnected && second % 10 == 5 {
                self.hooks.session.send(Command::Connect);
            }
        }
        self.fail("Paired, but WH-1000XM4 hasn't connected. Use Connect in the Quick Panel.");
    }
}

pub fn probe(seconds: u64) {
    crate::bluetooth::init_thread();
    println!("Listening for {seconds} s for WH-1000XM4 in pairing mode…");
    let heard = Arc::new(Mutex::new(HashSet::new()));
    let seen = heard.clone();
    let watcher = listen(move |said| {
        let line = format!(
            "  {} in pairing mode ({}){}",
            said.name.as_deref().unwrap_or("unnamed device"),
            said.how,
            said.address
                .map(|a| format!(", classic address {a:012x}"))
                .unwrap_or_default()
        );
        if seen.lock().unwrap().insert(line.clone()) {
            println!("{line}");
        }
    });
    match watcher {
        Ok(watcher) => {
            thread::sleep(Duration::from_secs(seconds));
            let _ = watcher.Stop();
            if heard.lock().unwrap().is_empty() {
                println!("  nothing announced pairing mode");
            }
        }
        Err(e) => println!("  could not listen: {}", e.message()),
    }

    println!("Paired with this PC already: {}", paired_names().join(", "));
    println!("Searching for {seconds} s for classic unpaired devices…");
    let started = Instant::now();
    let mut count = 0;
    search(seconds, |found| {
        if let Some(device) = found {
            count += 1;
            println!(
                "  after {:.1} s: {} [{:012x}], audio: {}, supported: {}",
                started.elapsed().as_secs_f32(),
                if device.name.is_empty() {
                    "unnamed"
                } else {
                    &device.name
                },
                device.address,
                device.audio,
                supported(&device.name)
            );
        }
        false
    });
    println!("  {count} reports in all");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_name_strips_le_prefix_and_supported_accepts_only_xm4() {
        assert_eq!(classic_name("LE_WH-1000XM4"), "WH-1000XM4");
        assert_eq!(classic_name("  WH-1000XM4 "), "WH-1000XM4");
        assert!(supported("WH-1000XM4"));
        assert!(supported("LE_WH-1000XM4"));
        assert!(!supported("WH-1000XM3"));
        assert!(!supported("WH-1000XM5"));
        assert!(!supported("WF-1000XM4"));
        assert!(!supported("LinkBuds S"));
    }

    #[test]
    fn swift_pair_parses_scenario_1_and_2() {
        let mut classic = vec![0x03, 0x01, 0x80, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x04, 0x04, 0x24];
        classic.extend_from_slice(b"WH-1000XM4");
        assert_eq!(
            swift_pair(&classic),
            Some((Some(0x112233445566), Some("WH-1000XM4".into())))
        );

        let mut both = vec![0x03, 0x02, 0x80, 0x04, 0x04, 0x24];
        both.extend_from_slice(b"LE_WH-1000XM4");
        assert_eq!(swift_pair(&both), Some((None, Some("LE_WH-1000XM4".into()))));

        assert_eq!(swift_pair(&[0x03, 0x00, 0x80]), Some((None, None)));
        assert_eq!(swift_pair(&[0x01, 0x09, 0x20, 0x02]), None);
    }

    #[test]
    fn fast_pair_parses_three_byte_model_id_and_ignores_account_filter() {
        assert_eq!(fast_pair_model(&[0x2C, 0xFE, 0x0B, 0xC9, 0x5C]), Some(0x0BC95C));
        assert_eq!(
            fast_pair_model(&[0x2C, 0xFE, 0x00, 0x40, 0x11, 0x22, 0x33, 0x44]),
            None
        );
        assert_eq!(fast_pair_model(&[0x0F, 0x18, 0x64, 0x00, 0x00]), None);
        assert_eq!(fast_pair_model(&[]), None);
    }
}
