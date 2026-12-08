//! XM4 Connect: an unofficial Windows 11 companion for Sony WH-1000XM4 headphones.

pub mod bluetooth;
pub mod dashboard;
pub mod flyout;
pub mod logger;
pub mod pairing;
pub mod power;
pub mod settings;
pub mod startup;
pub mod tray;
pub mod windows_api;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use xm4_core::protocol::{NoiseMode, NoiseState, Switch, Transport};
use xm4_core::session::{self, Command, Phase, Snapshot};

use crate::bluetooth::WindowsBluetooth;
use crate::power::PowerMonitor;
use crate::settings::Settings;
use crate::windows_api::audio::WindowsAudioState;
use crate::windows_api::theme::Accent;
use crate::windows_api::WindowsSettingsPage;

const APP_NAME: &str = "XM4 Connect";
const TRAY_ID: &str = "xm4-tray";
const PANEL_GRACE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Card,
    Panel,
    Pair,
}

#[derive(Clone, Serialize)]
pub struct ShowRequest {
    pub mode: Mode,
    pub nonce: u64,
    pub preview: bool,
}

struct Ui {
    mode: Mode,
    visible: bool,
    wanted: Option<Mode>,
    wanted_at: Instant,
    focused: bool,
    nonce: u64,
    frontend_ready: bool,
    queued: Option<ShowRequest>,
    hidden_at: Option<Instant>,
    motion: flyout::Motion,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            mode: Mode::Panel,
            visible: false,
            wanted: None,
            wanted_at: Instant::now(),
            focused: false,
            nonce: 0,
            frontend_ready: false,
            queued: None,
            hidden_at: None,
            motion: flyout::Motion::default(),
        }
    }
}

#[derive(Default)]
struct Alerts {
    low_battery_sent: bool,
}

pub struct AppState {
    pub snapshot: Mutex<Snapshot>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub known_address: Arc<Mutex<Option<u64>>>,
    ui: Mutex<Ui>,
    alerts: Mutex<Alerts>,
    tray_shown: Mutex<Option<(tray::Icon, bool, u32, u8)>>,
    pub demo: bool,
}

fn flyout_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("flyout")
}

fn sync_ui_open(app: &AppHandle, dashboard_override: Option<bool>) {
    let flyout_open = app.state::<AppState>().ui.lock().unwrap().visible;
    let dash_open = dashboard_override.unwrap_or_else(|| {
        app.get_webview_window(dashboard::WINDOW_LABEL).is_some_and(|win| {
            win.is_visible().unwrap_or(false) && !win.is_minimized().unwrap_or(false)
        })
    });
    if let Some(session) = app.try_state::<session::Handle>() {
        session.send(Command::SetUiOpen(flyout_open || dash_open));
    }
}

/// True when a newly arrived connection should raise the Connect Card over whatever is open.
pub fn card_wanted(new_connection: bool, enabled: bool, panel_opened: Option<Duration>) -> bool {
    new_connection && enabled && !panel_opened.is_some_and(|ago| ago < PANEL_GRACE)
}

fn request_show(app: &AppHandle, mode: Mode, preview: bool) {
    let state = app.state::<AppState>();
    let mut ui = state.ui.lock().unwrap();
    ui.nonce += 1;
    ui.wanted = Some(mode);
    ui.wanted_at = Instant::now();
    let request = ShowRequest { mode, nonce: ui.nonce, preview };
    if ui.frontend_ready {
        let _ = app.emit("show", &request);
    } else {
        ui.queued = Some(request);
    }
    drop(ui);
    if matches!(mode, Mode::Panel) {
        if let Some(session) = app.try_state::<session::Handle>() {
            session.send(Command::SetUiOpen(true));
        }
    }
}

fn hide_flyout(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut ui = state.ui.lock().unwrap();
    ui.wanted = None;
    ui.queued = None;
    ui.focused = false;
    let window = flyout_window(app);
    let on_screen = window.as_ref().is_some_and(flyout::is_on_screen);
    if !ui.visible && !on_screen {
        drop(ui);
        sync_ui_open(app, None);
        return;
    }
    crate::log!("Hiding {:?}", ui.mode);
    ui.visible = false;
    ui.nonce += 1;
    ui.hidden_at = Some(Instant::now());
    if let Some(window) = window {
        flyout::hide(&window, &ui.motion);
    }
    drop(ui);
    let _ = app.emit("hidden", ());
    sync_ui_open(app, None);
}

fn toggle_panel(app: &AppHandle) {
    let state = app.state::<AppState>();
    let just_hid = {
        let ui = state.ui.lock().unwrap();
        let on_screen = flyout_window(app).is_some_and(|w| flyout::is_on_screen(&w));
        if ui.visible || on_screen {
            drop(ui);
            hide_flyout(app);
            return;
        }
        // Windows hides focus-lost flyouts slightly before tray click fires; avoid immediate reopen.
        ui.hidden_at.is_some_and(|t| t.elapsed() < Duration::from_millis(250))
    };
    if !just_hid {
        request_show(app, Mode::Panel, false);
    }
}

fn noise_label(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Wind => "Wind noise reduction",
        NoiseMode::Ambient => "Ambient sound",
        NoiseMode::Off => "Noise control off",
    }
}

pub fn tooltip(snapshot: &Snapshot) -> String {
    let name = snapshot.device_name.as_deref().unwrap_or("WH-1000XM4");
    match snapshot.phase {
        Phase::Starting => APP_NAME.into(),
        Phase::BluetoothOff => format!("{APP_NAME}\nBluetooth is off"),
        Phase::NoDevice => format!("{APP_NAME}\nNo WH-1000XM4 paired"),
        Phase::Disconnected => format!("{name}\nNot connected"),
        Phase::Connecting => format!("{name}\nConnecting..."),
        Phase::Connected => {
            let mut lines = vec![name.to_string()];
            if let Some(battery) = snapshot.battery {
                let charging = if battery.charging { ", charging" } else { "" };
                lines.push(format!("Battery {}%{charging}", battery.level));
            }
            if let Some(noise) = snapshot.noise {
                lines.push(noise_label(noise.mode).into());
            }
            lines.join("\n")
        }
    }
}

fn update_tray(app: &AppHandle, snapshot: &Snapshot, low_threshold: u8) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let icon = match (snapshot.phase, snapshot.battery) {
        (Phase::Connected, Some(b)) => tray::Icon::Battery { level: b.level, charging: b.charging },
        (Phase::Connected, None) => tray::Icon::Connected,
        _ => tray::Icon::Idle,
    };
    let key = (icon, tray::taskbar_is_light(), tray::icon_size(), low_threshold);
    let state = app.state::<AppState>();
    let mut shown = state.tray_shown.lock().unwrap();
    if *shown != Some(key) {
        let rendered = tray::render(key.0, key.2, key.1, key.3);
        let _ = tray.set_icon(Some(Image::new_owned(rendered.rgba, rendered.size, rendered.size)));
        *shown = Some(key);
    }
    let _ = tray.set_tooltip(Some(tooltip(snapshot)));
}

fn on_snapshot(app: &AppHandle, snapshot: &Snapshot) {
    let state = app.state::<AppState>();

    let previous_connections = {
        let mut guard = state.snapshot.lock().unwrap();
        let prev = guard.connections;
        *guard = snapshot.clone();
        prev
    };

    // Persist verified WH-1000XM4 Bluetooth address once learned.
    let mut learned = false;
    let settings_snapshot = {
        let mut settings = state.settings.lock().unwrap();
        if snapshot.model.as_deref() == Some("WH-1000XM4") {
            if let Some(addr) = snapshot.device_address {
                if settings.known_device_address != Some(addr) {
                    settings.known_device_address = Some(addr);
                    *state.known_address.lock().unwrap() = Some(addr);
                    settings.save(&state.settings_path);
                    learned = true;
                }
            }
        }
        settings.clone()
    };
    if learned {
        emit_settings(app, &state);
    }

    update_tray(app, snapshot, settings_snapshot.low_battery_threshold);
    let _ = app.emit("state", snapshot);

    // Low-battery toast notification with hysteresis.
    let send_low_battery_level = {
        let mut alerts = state.alerts.lock().unwrap();
        if snapshot.phase != Phase::Connected {
            alerts.low_battery_sent = false;
            None
        } else if let Some(b) = snapshot.battery {
            let threshold = settings_snapshot.low_battery_threshold;
            if b.level > threshold.saturating_add(5) || b.charging {
                alerts.low_battery_sent = false;
                None
            } else if settings_snapshot.low_battery_alert
                && b.level <= threshold
                && !b.charging
                && !alerts.low_battery_sent
            {
                alerts.low_battery_sent = true;
                Some(b.level)
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some(level) = send_low_battery_level {
        let _ = app
            .notification()
            .builder()
            .title("WH-1000XM4 battery low")
            .body(format!("{level}% battery remaining"))
            .show();
    }

    // Notify pairing watcher whether an XM4 is already paired (disables BLE scan when paired).
    if let Some(pairing) = app.try_state::<pairing::Pairing>() {
        pairing.set_has_paired(snapshot.phase != Phase::NoDevice && snapshot.phase != Phase::Starting);
    }

    // Show Connect Card on genuine new connections when wanted.
    let new_connection = snapshot.phase == Phase::Connected && snapshot.connections > previous_connections;
    let panel_opened = {
        let ui = state.ui.lock().unwrap();
        if ui.wanted == Some(Mode::Panel) {
            Some(ui.wanted_at.elapsed())
        } else {
            None
        }
    };
    if card_wanted(new_connection, settings_snapshot.show_connect_card, panel_opened) {
        request_show(app, Mode::Card, false);
    }
}

pub fn noise_shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyA)
}

fn apply_noise_shortcut(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let shortcut = noise_shortcut();
    let manager = app.global_shortcut();
    if enabled {
        if manager.is_registered(shortcut) {
            return Ok(());
        }
        manager
            .register(shortcut)
            .map_err(|err| format!("Could not register Ctrl+Alt+A ({err})"))
    } else if manager.is_registered(shortcut) {
        manager.unregister(shortcut).map_err(|err| err.to_string())
    } else {
        Ok(())
    }
}

/// Switches between Noise Cancelling and Ambient Sound (leaving other modes toggling to Noise Cancelling).
pub fn toggled_noise(snapshot: &Snapshot) -> Option<NoiseState> {
    let noise = snapshot.noise?;
    let has = |mode| snapshot.noise_modes.contains(&mode);
    if snapshot.phase != Phase::Connected
        || !has(NoiseMode::NoiseCancelling)
        || !has(NoiseMode::Ambient)
    {
        return None;
    }
    let mode = if noise.mode == NoiseMode::NoiseCancelling {
        NoiseMode::Ambient
    } else {
        NoiseMode::NoiseCancelling
    };
    Some(NoiseState { mode, ..noise })
}

fn toggle_noise(app: &AppHandle) {
    let snapshot = app.state::<AppState>().snapshot.lock().unwrap().clone();
    if let Some(next) = toggled_noise(&snapshot) {
        app.state::<session::Handle>().send(Command::SetNoise(next));
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    start_with_windows: bool,
    demo: bool,
}

fn current_settings_view(app: &AppHandle, state: &AppState) -> SettingsView {
    let settings = state.settings.lock().unwrap().clone();
    SettingsView {
        settings,
        start_with_windows: startup::is_enabled(app),
        demo: state.demo,
    }
}

fn emit_settings(app: &AppHandle, state: &AppState) {
    let view = current_settings_view(app, state);
    let _ = app.emit("settings", &view);
}

#[tauri::command]
fn get_state(state: State<AppState>) -> Snapshot {
    state.snapshot.lock().unwrap().clone()
}

#[tauri::command]
fn get_settings(app: AppHandle, state: State<AppState>) -> SettingsView {
    current_settings_view(&app, &state)
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    pairing: State<pairing::Pairing>,
    session: State<session::Handle>,
    mut settings: Settings,
) {
    settings.low_battery_threshold = settings::sanitize_threshold(settings.low_battery_threshold);
    pairing.set_wanted(settings.offer_pairing && !state.demo);
    session.send(Command::SetReleaseWhenIdle(settings.release_when_idle));
    let snapshot = {
        let mut guard = state.settings.lock().unwrap();
        if settings.known_device_address.is_none() {
            settings.known_device_address = guard.known_device_address;
        }
        *guard = settings.clone();
        guard.save(&state.settings_path);
        *state.known_address.lock().unwrap() = settings.known_device_address;
        state.snapshot.lock().unwrap().clone()
    };
    update_tray(&app, &snapshot, settings.low_battery_threshold);
    emit_settings(&app, &state);
}

#[tauri::command]
fn pairing_offer(pairing: State<pairing::Pairing>) -> Option<pairing::View> {
    pairing.view()
}

#[tauri::command]
fn pair_now(pairing: State<pairing::Pairing>) {
    pairing.pair_now();
}

#[tauri::command]
fn decline_pairing(app: AppHandle, pairing: State<pairing::Pairing>) {
    pairing.not_now();
    hide_flyout(&app);
}

#[tauri::command]
fn set_start_with_windows(
    app: AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    startup::set(&app, enabled)?;
    emit_settings(&app, &state);
    Ok(())
}

#[tauri::command]
fn set_noise_shortcut(
    app: AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    apply_noise_shortcut(&app, enabled)?;
    {
        let mut guard = state.settings.lock().unwrap();
        guard.noise_shortcut = enabled;
        guard.save(&state.settings_path);
    }
    emit_settings(&app, &state);
    Ok(())
}

#[tauri::command]
fn set_noise(
    session: State<session::Handle>,
    mode: NoiseMode,
    ambient_level: u8,
    focus_on_voice: bool,
) {
    session.send(Command::SetNoise(NoiseState {
        mode,
        ambient_level,
        focus_on_voice,
    }));
}

#[tauri::command]
fn set_eq_preset(session: State<session::Handle>, preset: u8) {
    session.send(Command::SetEqPreset(preset));
}

#[tauri::command]
fn set_eq_bands(session: State<session::Handle>, clear_bass: Option<i8>, bands: Vec<i8>) {
    session.send(Command::SetEqBands { clear_bass, bands });
}

#[tauri::command]
fn set_volume(session: State<session::Handle>, volume: u8) {
    session.send(Command::SetVolume(volume));
}

#[tauri::command]
fn transport(session: State<session::Handle>, control: Transport) {
    session.send(Command::Transport(control));
}

#[tauri::command]
fn set_switch(session: State<session::Handle>, id: Switch, on: bool) {
    session.send(Command::SetSwitch(id, on));
}

#[tauri::command]
fn set_auto_power_off(session: State<session::Handle>, choice: u8) {
    session.send(Command::SetAutoPowerOff(choice));
}

#[tauri::command]
fn headset_command(session: State<session::Handle>, command: Command) {
    session.send(command);
}

#[tauri::command]
fn connect(session: State<session::Handle>) {
    session.send(Command::Connect);
}

#[tauri::command]
fn disconnect(session: State<session::Handle>) {
    session.send(Command::Disconnect);
}

#[tauri::command]
fn power_off(session: State<session::Handle>) {
    session.send(Command::PowerOff);
}

#[tauri::command]
fn frontend_ready(app: AppHandle, state: State<AppState>) {
    let queued = {
        let mut ui = state.ui.lock().unwrap();
        ui.frontend_ready = true;
        ui.queued.take()
    };
    if let Some(request) = queued {
        let _ = app.emit("show", &request);
    }
}

#[tauri::command]
fn present(
    app: AppHandle,
    state: State<AppState>,
    mode: Mode,
    nonce: u64,
    height: f64,
) -> bool {
    let Some(window) = flyout_window(&app) else {
        return false;
    };
    let mut ui = state.ui.lock().unwrap();
    if nonce != ui.nonce {
        return false;
    }
    let was_visible = ui.visible;
    ui.mode = mode;
    ui.visible = true;
    crate::log!("Showing {mode:?}, {height} px tall");
    flyout::place(
        &window,
        &ui.motion,
        flyout::Placement {
            height,
            slide: !was_visible,
            activate: mode == Mode::Panel,
        },
    );
    drop(ui);
    sync_ui_open(&app, None);
    true
}

#[tauri::command]
fn resize(app: AppHandle, state: State<AppState>, height: f64) {
    let Some(window) = flyout_window(&app) else { return };
    let ui = state.ui.lock().unwrap();
    if ui.visible {
        flyout::place(
            &window,
            &ui.motion,
            flyout::Placement {
                height,
                slide: false,
                activate: false,
            },
        );
    }
}

#[tauri::command]
fn dismiss(app: AppHandle) {
    hide_flyout(&app);
}

#[tauri::command]
fn open_panel(app: AppHandle) {
    request_show(&app, Mode::Panel, false);
}

#[tauri::command]
fn preview_card(app: AppHandle) {
    request_show(&app, Mode::Card, true);
}

#[tauri::command]
async fn open_dashboard(
    app: AppHandle,
    initial_page: Option<String>,
) -> Result<(), String> {
    hide_flyout(&app);
    sync_ui_open(&app, Some(true));
    dashboard::open_dashboard(&app, initial_page);
    Ok(())
}

#[tauri::command]
fn sync_dashboard_theme(app: AppHandle, is_dark: bool) {
    if let Some(win) = app.get_webview_window(dashboard::WINDOW_LABEL) {
        dashboard::sync_titlebar_theme(&win, is_dark);
    }
}

#[tauri::command]
fn get_accent() -> Option<Accent> {
    windows_api::theme::get_accent()
}

#[tauri::command]
fn get_windows_audio(state: State<AppState>) -> Result<WindowsAudioState, String> {
    let xm4_name = state.snapshot.lock().unwrap().device_name.clone();
    windows_api::audio::get_windows_audio(xm4_name.as_deref())
}

#[tauri::command]
fn set_windows_volume(
    app: AppHandle,
    state: State<AppState>,
    endpoint_id: Option<String>,
    volume: u8,
) -> Result<(), String> {
    windows_api::audio::set_windows_volume(endpoint_id.as_deref(), volume)?;
    let xm4_name = state.snapshot.lock().unwrap().device_name.clone();
    if let Ok(updated) = windows_api::audio::get_windows_audio(xm4_name.as_deref()) {
        let _ = app.emit("audio-changed", updated);
    }
    Ok(())
}

#[tauri::command]
fn set_windows_mute(
    app: AppHandle,
    state: State<AppState>,
    endpoint_id: Option<String>,
    muted: bool,
) -> Result<(), String> {
    windows_api::audio::set_windows_mute(endpoint_id.as_deref(), muted)?;
    let xm4_name = state.snapshot.lock().unwrap().device_name.clone();
    if let Ok(updated) = windows_api::audio::get_windows_audio(xm4_name.as_deref()) {
        let _ = app.emit("audio-changed", updated);
    }
    Ok(())
}

#[tauri::command]
fn get_bluetooth_radio() -> &'static str {
    windows_api::radio::get_bluetooth_radio_state()
}

#[tauri::command]
fn set_bluetooth_radio(
    app: AppHandle,
    session: State<session::Handle>,
    state: State<AppState>,
    on: bool,
) -> Result<&'static str, String> {
    if state.demo {
        return Ok(if on { "on" } else { "off" });
    }
    windows_api::radio::set_bluetooth_radio(on, &session)?;
    let xm4_name = state.snapshot.lock().unwrap().device_name.clone();
    if let Ok(updated) = windows_api::audio::get_windows_audio(xm4_name.as_deref()) {
        let _ = app.emit("audio-changed", updated);
    }
    Ok(windows_api::radio::get_bluetooth_radio_state())
}

#[tauri::command]
fn open_windows_settings(page: WindowsSettingsPage) {
    windows_api::open_windows_settings(page);
}

#[tauri::command]
fn log_note(message: String) {
    crate::log!("[ui] {message}");
}

#[tauri::command]
fn report_error(message: String) {
    crate::log!("[ui error] {message}");
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn build_tray(app: &AppHandle, initial: &Snapshot, low_threshold: u8) -> tauri::Result<()> {
    let icon = match (initial.phase, initial.battery) {
        (Phase::Connected, Some(b)) => tray::Icon::Battery { level: b.level, charging: b.charging },
        (Phase::Connected, None) => tray::Icon::Connected,
        _ => tray::Icon::Idle,
    };
    let size = tray::icon_size();
    let light = tray::taskbar_is_light();
    let rendered = tray::render(icon, size, light, low_threshold);
    let menu = tray::build_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::new_owned(rendered.rgba, rendered.size, rendered.size))
        .tooltip(tooltip(initial))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            tray::MENU_QUICK_PANEL => request_show(app, Mode::Panel, false),
            tray::MENU_OPEN_WINDOW => {
                hide_flyout(app);
                sync_ui_open(app, Some(true));
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    dashboard::open_dashboard(&handle, None);
                });
            }
            tray::MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_panel(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|arg| arg == "--demo");
    let at_login = startup::launched_at_login(&args);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(dashboard) = app.get_webview_window(dashboard::WINDOW_LABEL) {
                let _ = dashboard.unminimize();
                let _ = dashboard.show();
                let _ = dashboard.set_focus();
            } else {
                request_show(app, Mode::Panel, false);
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed && *shortcut == noise_shortcut() {
                        toggle_noise(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            if let Some(dir) = startup::log_dir(app.handle()) {
                logger::init(&dir);
            }
            crate::log!("{} {} starting (demo={}, autostart={})", APP_NAME, env!("CARGO_PKG_VERSION"), demo, at_login);

            let settings_path = startup::config_dir(app.handle())
                .unwrap_or_else(|| PathBuf::from("."))
                .join("settings.json");
            let settings = Settings::load(&settings_path);
            let known_address = Arc::new(Mutex::new(settings.known_device_address));
            let initial_threshold = settings.low_battery_threshold;
            let shortcut_enabled = settings.noise_shortcut;
            let offer_pairing = settings.offer_pairing;
            let release_when_idle = settings.release_when_idle;

            app.manage(AppState {
                snapshot: Mutex::new(Snapshot::default()),
                settings: Mutex::new(settings),
                settings_path,
                known_address: Arc::clone(&known_address),
                ui: Mutex::new(Ui::default()),
                alerts: Mutex::new(Alerts::default()),
                tray_shown: Mutex::new(None),
                demo,
            });

            if shortcut_enabled {
                if let Err(err) = apply_noise_shortcut(app.handle(), true) {
                    crate::log!("Shortcut registration skipped at startup: {err}");
                }
            }

            build_tray(app.handle(), &Snapshot::default(), initial_threshold)?;

            if let Some(flyout) = flyout_window(app.handle()) {
                flyout::apply_round_corners(&flyout);
            }

            let session_app = app.handle().clone();
            let session_handle = if demo {
                session::spawn_demo(move |snapshot| on_snapshot(&session_app, snapshot))
            } else {
                let bluetooth = WindowsBluetooth { known_address };
                session::spawn(bluetooth, move |snapshot| on_snapshot(&session_app, snapshot))
            };

            if let Some(monitor) = PowerMonitor::register(session_handle.clone()) {
                app.manage(monitor);
            }

            let pairing_app = app.handle().clone();
            let pairing_hooks = pairing::Hooks {
                changed: Box::new(move |offer, fresh| {
                    let _ = pairing_app.emit("pairing", &offer);
                    if fresh {
                        request_show(&pairing_app, Mode::Pair, false);
                    }
                }),
                session: session_handle.clone(),
                snapshot: Box::new({
                    let state_app = app.handle().clone();
                    move || state_app.state::<AppState>().snapshot.lock().unwrap().clone()
                }),
            };
            let pairing = pairing::Pairing::start(offer_pairing && !demo, pairing_hooks);
            app.manage(pairing);

            session_handle.send(Command::SetReleaseWhenIdle(release_when_idle));
            app.manage(session_handle);

            if !at_login {
                request_show(app.handle(), Mode::Panel, false);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            if window.label() == dashboard::WINDOW_LABEL {
                match event {
                    WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                        sync_ui_open(app, Some(false));
                    }
                    WindowEvent::Resized(_) | WindowEvent::Focused(_) => {
                        sync_ui_open(app, None);
                    }
                    _ => {}
                }
                return;
            }
            if window.label() != "flyout" {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    hide_flyout(app);
                }
                WindowEvent::Focused(focused) => {
                    let should_hide = {
                        let state = app.state::<AppState>();
                        let mut ui = state.ui.lock().unwrap();
                        if *focused {
                            ui.focused = true;
                            false
                        } else {
                            let was_focused = ui.focused;
                            ui.focused = false;
                            was_focused
                                && ui.visible
                                && ui.mode == Mode::Panel
                                && !flyout_window(app).is_some_and(|w| flyout::has_foreground(&w))
                        }
                    };
                    if should_hide {
                        hide_flyout(app);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_settings,
            update_settings,
            pairing_offer,
            pair_now,
            decline_pairing,
            set_start_with_windows,
            set_noise_shortcut,
            get_accent,
            get_windows_audio,
            set_windows_volume,
            set_windows_mute,
            get_bluetooth_radio,
            set_bluetooth_radio,
            open_windows_settings,
            log_note,
            report_error,
            set_noise,
            set_eq_preset,
            set_eq_bands,
            set_volume,
            transport,
            set_switch,
            set_auto_power_off,
            headset_command,
            connect,
            disconnect,
            power_off,
            frontend_ready,
            present,
            resize,
            dismiss,
            open_panel,
            preview_card,
            open_dashboard,
            sync_dashboard_theme,
            quit,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start XM4 Connect");
}

#[cfg(test)]
mod tests {
    use super::*;
    use xm4_core::protocol::Battery;

    #[test]
    fn crate_links() {
        assert_eq!(env!("CARGO_PKG_NAME"), "xm4-connect");
    }

    #[test]
    fn tooltip_summarizes_connected_xm4() {
        let snapshot = Snapshot {
            phase: Phase::Connected,
            device_name: Some("WH-1000XM4".into()),
            battery: Some(Battery { level: 80, charging: false }),
            noise: Some(NoiseState {
                mode: NoiseMode::NoiseCancelling,
                ambient_level: 10,
                focus_on_voice: false,
            }),
            ..Snapshot::default()
        };
        assert_eq!(tooltip(&snapshot), "WH-1000XM4\nBattery 80%\nNoise cancelling");
    }

    #[test]
    fn toggled_noise_switches_between_cancelling_and_ambient() {
        let base = Snapshot {
            phase: Phase::Connected,
            noise_modes: vec![
                NoiseMode::NoiseCancelling,
                NoiseMode::Wind,
                NoiseMode::Ambient,
                NoiseMode::Off,
            ],
            noise: Some(NoiseState {
                mode: NoiseMode::NoiseCancelling,
                ambient_level: 14,
                focus_on_voice: true,
            }),
            ..Snapshot::default()
        };

        let next = toggled_noise(&base).expect("toggles to ambient");
        assert_eq!(next.mode, NoiseMode::Ambient);
        assert_eq!(next.ambient_level, 14);
        assert!(next.focus_on_voice);

        let back = toggled_noise(&Snapshot { noise: Some(next), ..base }).expect("toggles back");
        assert_eq!(back.mode, NoiseMode::NoiseCancelling);
    }

    #[test]
    fn card_wanted_respects_grace_period() {
        assert!(card_wanted(true, true, None));
        assert!(!card_wanted(true, false, None));
        assert!(!card_wanted(false, true, None));
        assert!(!card_wanted(true, true, Some(Duration::from_secs(1))));
        assert!(card_wanted(true, true, Some(Duration::from_secs(5))));
    }
}
