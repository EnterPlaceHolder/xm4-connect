import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  EMPTY_SNAPSHOT,
  isPresetEditable,
  type Accent,
  type BluetoothRadioState,
  type ConnectionMode,
  type DashboardPage,
  type Mode,
  type NoiseMode,
  type PairingOffer,
  type PeripheralAction,
  type Settings,
  type SettingsView,
  type ShowRequest,
  type Snapshot,
  type SpeakToChatConfig,
  type SwitchId,
  type Transport,
  type WindowsAudioState,
  type WindowsSettingsPage,
} from "./types";

export interface Backend {
  getState: () => Promise<Snapshot>;
  onState: (handler: (snapshot: Snapshot) => void) => Promise<UnlistenFn>;
  onShow: (handler: (request: ShowRequest) => void) => Promise<UnlistenFn>;
  onHidden: (handler: () => void) => Promise<UnlistenFn>;
  onSettings: (handler: (settings: Settings) => void) => Promise<UnlistenFn>;
  onAccent: (handler: (accent: Accent) => void) => Promise<UnlistenFn>;
  onNavigate: (handler: (page: DashboardPage) => void) => Promise<UnlistenFn>;
  onAudioChanged: (handler: (audio: WindowsAudioState) => void) => Promise<UnlistenFn>;
  ready: () => Promise<void>;
  present: (mode: Mode, nonce: number, height: number) => Promise<boolean>;
  resize: (height: number) => Promise<void>;
  dismiss: () => Promise<void>;
  openPanel: () => Promise<void>;
  previewCard: () => Promise<void>;
  openDashboard: (initialPage?: DashboardPage) => Promise<void>;
  syncDashboardTheme: (isDark: boolean) => Promise<void>;
  getSettings: () => Promise<SettingsView>;
  updateSettings: (settings: Settings) => Promise<void>;
  setStartWithWindows: (enabled: boolean) => Promise<void>;
  setNoiseShortcut: (enabled: boolean) => Promise<void>;
  getPairing: () => Promise<PairingOffer | null>;
  onPairing: (handler: (offer: PairingOffer | null) => void) => Promise<UnlistenFn>;
  pairNow: () => Promise<void>;
  declinePairing: () => Promise<void>;
  getAccent: () => Promise<Accent | null>;
  note: (message: string) => Promise<void>;
  setNoise: (mode: NoiseMode, ambientLevel: number, focusOnVoice: boolean) => Promise<void>;
  setEqPreset: (preset: number) => Promise<void>;
  setEqBands: (clearBass: number | null, bands: number[]) => Promise<void>;
  setVolume: (volume: number) => Promise<void>;
  transport: (control: Transport) => Promise<void>;
  setSwitch: (id: SwitchId, on: boolean) => Promise<void>;
  setConnectionMode: (mode: ConnectionMode) => Promise<void>;
  setSpeakToChatConfig: (config: SpeakToChatConfig) => Promise<void>;
  setAutoPowerOff: (choice: number) => Promise<void>;
  startOptimizer: () => Promise<void>;
  cancelOptimizer: () => Promise<void>;
  setAssignment: (key: string, job: string) => Promise<void>;
  setPairingMode: (on: boolean) => Promise<void>;
  setDeviceAction: (action: PeripheralAction, mac: string) => Promise<void>;
  retryControlLink: () => Promise<void>;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
  powerOff: () => Promise<void>;
  getWindowsAudio: () => Promise<WindowsAudioState>;
  setWindowsVolume: (endpointId: string | null, volume: number) => Promise<void>;
  setWindowsMute: (endpointId: string | null, muted: boolean) => Promise<void>;
  getBluetoothRadio: () => Promise<BluetoothRadioState>;
  setBluetoothRadio: (on: boolean) => Promise<BluetoothRadioState>;
  openWindowsSettings: (page: WindowsSettingsPage) => Promise<void>;
  quit: () => Promise<void>;
  sim?: Simulator;
}

export interface Simulator {
  setPhase: (preset: "connected" | "low_battery" | "charging" | "disconnected" | "bluetooth_off" | "no_device") => void;
  showCard: () => void;
  showPanel: () => void;
  offerPairing: (stage?: "offered" | "working" | "failed") => void;
  clearPairing: () => void;
  simRadio: BluetoothRadioState;
}

const registrations: Promise<unknown>[] = [];

function subscribe<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  const promise = listen<T>(event, (ev) => handler(ev.payload));
  registrations.push(promise);
  return promise;
}

function fire(command: string, args?: Record<string, unknown>): Promise<void> {
  return invoke(command, args).then(
    () => undefined,
    (err) => {
      void invoke("report_error", { message: `${command}: ${String(err)}` }).catch(() => {});
    },
  );
}

function ask(command: unknown): Promise<void> {
  return fire("headset_command", { command });
}

const real: Backend = {
  getState: () => invoke("get_state"),
  onState: (handler) => subscribe("state", handler),
  onShow: (handler) => subscribe("show", handler),
  onHidden: (handler) => subscribe("hidden", handler),
  onSettings: (handler) => subscribe("settings", handler),
  onAccent: (handler) => subscribe("accent", handler),
  onNavigate: (handler) => subscribe("navigate", handler),
  onAudioChanged: (handler) => subscribe("audio-changed", handler),
  ready: async () => {
    await Promise.all(registrations);
    await fire("frontend_ready");
  },
  present: (mode, nonce, height) => invoke("present", { mode, nonce, height }),
  resize: (height) => fire("resize", { height }),
  dismiss: () => fire("dismiss"),
  openPanel: () => fire("open_panel"),
  previewCard: () => fire("preview_card"),
  openDashboard: (initialPage) => fire("open_dashboard", { initialPage: initialPage ?? null }),
  syncDashboardTheme: (isDark) => fire("sync_dashboard_theme", { isDark }),
  getSettings: () => invoke("get_settings"),
  updateSettings: (settings) => fire("update_settings", { settings }),
  setStartWithWindows: (enabled) => invoke("set_start_with_windows", { enabled }),
  setNoiseShortcut: (enabled) => invoke("set_noise_shortcut", { enabled }),
  getPairing: () => invoke("pairing_offer"),
  onPairing: (handler) => subscribe("pairing", handler),
  pairNow: () => fire("pair_now"),
  declinePairing: () => fire("decline_pairing"),
  getAccent: () => invoke("get_accent"),
  note: (message) => fire("log_note", { message }),
  setNoise: (mode, ambientLevel, focusOnVoice) =>
    fire("set_noise", { mode, ambientLevel, focusOnVoice }),
  setEqPreset: (preset) => fire("set_eq_preset", { preset }),
  setEqBands: (clearBass, bands) => fire("set_eq_bands", { clearBass, bands }),
  setVolume: (volume) => fire("set_volume", { volume }),
  transport: (control) => fire("transport", { control }),
  setSwitch: (id, on) => fire("set_switch", { id, on }),
  setConnectionMode: (mode) => ask({ set_connection_mode: mode }),
  setSpeakToChatConfig: (config) => ask({ set_speak_to_chat_config: config }),
  setAutoPowerOff: (choice) => fire("set_auto_power_off", { choice }),
  startOptimizer: () => ask("start_optimizer"),
  cancelOptimizer: () => ask("cancel_optimizer"),
  setAssignment: (key, job) => ask({ set_assignment: { key, function: job } }),
  setPairingMode: (on) => ask({ set_pairing_mode: on }),
  setDeviceAction: (action, mac) => ask({ set_device_action: { action, mac } }),
  retryControlLink: () => ask("retry_control_link"),
  connect: () => fire("connect"),
  disconnect: () => fire("disconnect"),
  powerOff: () => fire("power_off"),
  getWindowsAudio: () => invoke("get_windows_audio"),
  setWindowsVolume: (endpointId, volume) => invoke("set_windows_volume", { endpointId, volume }),
  setWindowsMute: (endpointId, muted) => invoke("set_windows_mute", { endpointId, muted }),
  getBluetoothRadio: () => invoke("get_bluetooth_radio"),
  setBluetoothRadio: (on) => invoke("set_bluetooth_radio", { on }),
  openWindowsSettings: (page) => fire("open_windows_settings", { page }),
  quit: () => fire("quit"),
};

// ----- Rich WH-1000XM4 browser simulator (`npm run dev`) --------------------

const SIM_CONNECTED: Snapshot = {
  ...EMPTY_SNAPSHOT,
  phase: "connected",
  deviceName: "WH-1000XM4",
  deviceAddress: 0x8099e7f7369c,
  model: "WH-1000XM4",
  colour: 0x01,
  battery: { level: 80, charging: false },
  noise: { mode: "noise_cancelling", ambientLevel: 12, focusOnVoice: true },
  noiseModes: ["noise_cancelling", "wind", "ambient", "off"],
  minAmbientLevel: 1,
  maxAmbientLevel: 20,
  focusOnVoiceAvailable: true,
  eq: { preset: 0xa0, clearBass: 7, bands: [4, 3, 3, -3, -2], range: 10 },
  firmware: "3.0.1",
  codec: "LDAC",
  canPowerOff: true,
  volume: 15,
  maxVolume: 30,
  playback: "paused",
  switches: [
    { id: "upscaling", on: true },
    { id: "speak_to_chat", on: false },
    { id: "pause_when_removed", on: true },
    { id: "touch_panel", on: true },
    { id: "multipoint", on: true },
    { id: "voice_guidance", on: false },
  ],
  multipointAvailable: true,
  controlActive: true,
  devices: {
    maxPaired: 8,
    maxConnected: 2,
    pairingMode: false,
    busy: false,
    devices: [
      { mac: "2C:7B:A0:6B:ED:FF", name: "AJ_ROG", connected: true, playback: true },
      { mac: "44:1B:88:69:40:80", name: "iPad (120)", connected: true, playback: false },
      { mac: "A4:F8:41:20:7B:AA", name: "iPhone", connected: false, playback: false },
    ],
  },
  connectionMode: "sound_quality",
  speakToChatConfig: {
    sensitivity: "auto",
    focusOnVoice: false,
    timeout: "standard",
  },
  autoPowerOff: 0x10,
  autoPowerOffOptions: [0x00, 0x01, 0x02, 0x03, 0x10, 0x11],
  optimizer: { phase: "idle", available: true, seconds: 13, fitMeasured: true, pressure: 10 },
  assignments: [
    {
      key: "custom",
      button: true,
      function: "noise_control",
      options: ["noise_control", "google_assistant", "amazon_alexa", "none"],
    },
  ],
  connections: 1,
};

function createSimulator(): Backend {
  let snapshot: Snapshot = structuredClone(SIM_CONNECTED);
  let settings: Settings = {
    schemaVersion: 1,
    showConnectCard: true,
    offerPairing: true,
    lowBatteryAlert: true,
    lowBatteryThreshold: 20,
    noiseShortcut: false,
    releaseWhenIdle: true,
    knownDeviceAddress: 0x8099e7f7369c,
    quickPanelExpanded: { eq: false },
  };
  let startWithWindows = false;
  let pairing: PairingOffer | null = null;
  const simEqSlots: Record<number, { clearBass: number; bands: number[] }> = {
    0x00: { clearBass: 0, bands: [0, 0, 0, 0, 0] },
    0x10: { clearBass: 0, bands: [3, 6, 8, 6, 7] },
    0x11: { clearBass: 7, bands: [4, 0, 3, 5, 4] },
    0x12: { clearBass: 3, bands: [-4, -3, -2, -3, -4] },
    0x13: { clearBass: 0, bands: [-4, -2, 0, 1, 0] },
    0x14: { clearBass: 0, bands: [-2, 3, 5, 4, -2] },
    0x15: { clearBass: 0, bands: [-2, 0, 2, 5, 7] },
    0x16: { clearBass: 7, bands: [0, 0, 0, 0, 0] },
    0x17: { clearBass: -2, bands: [2, 5, 6, 4, -2] },
    0xa0: { clearBass: 7, bands: [4, 3, 3, -3, -2] },
    0xa1: { clearBass: 2, bands: [1, 2, 3, 2, 1] },
    0xa2: { clearBass: 4, bands: [-1, 0, 2, 4, 3] },
  };
  let nonce = 0;
  let optTimer: number | null = null;
  let radio: BluetoothRadioState = "on";
  let audio: WindowsAudioState = {
    targetId: "sim-xm4-stereo",
    targetName: "Headphones (WH-1000XM4 Stereo)",
    volume: 68,
    muted: false,
    endpoints: [
      {
        id: "sim-xm4-stereo",
        name: "Headphones (WH-1000XM4 Stereo)",
        direction: "output",
        isDefault: true,
        isDefaultCommunications: true,
        isXm4: true,
      },
      {
        id: "sim-speakers",
        name: "Speakers (Realtek High Definition Audio)",
        direction: "output",
        isDefault: false,
        isDefaultCommunications: false,
        isXm4: false,
      },
      {
        id: "sim-xm4-mic",
        name: "Headset (WH-1000XM4 Hands-Free)",
        direction: "input",
        isDefault: true,
        isDefaultCommunications: true,
        isXm4: true,
      },
    ],
  };

  const stateListeners = new Set<(s: Snapshot) => void>();
  const showListeners = new Set<(r: ShowRequest) => void>();
  const hiddenListeners = new Set<() => void>();
  const settingsListeners = new Set<(s: Settings) => void>();
  const pairingListeners = new Set<(o: PairingOffer | null) => void>();
  const navigateListeners = new Set<(p: DashboardPage) => void>();
  const audioListeners = new Set<(a: WindowsAudioState) => void>();

  const publish = () => stateListeners.forEach((fn) => fn(structuredClone(snapshot)));
  const publishSettings = () => settingsListeners.forEach((fn) => fn(structuredClone(settings)));
  const publishPairing = () => pairingListeners.forEach((fn) => fn(pairing ? { ...pairing } : null));
  const publishAudio = () => audioListeners.forEach((fn) => fn(structuredClone(audio)));

  const noop = async () => undefined;

  const sim: Simulator = {
    simRadio: radio,
    setPhase: (preset) => {
      switch (preset) {
        case "connected":
          snapshot = structuredClone(SIM_CONNECTED);
          radio = "on";
          break;
        case "low_battery":
          snapshot = {
            ...structuredClone(SIM_CONNECTED),
            battery: { level: 12, charging: false },
          };
          radio = "on";
          break;
        case "charging":
          snapshot = {
            ...structuredClone(SIM_CONNECTED),
            battery: { level: 64, charging: true },
          };
          radio = "on";
          break;
        case "disconnected":
          snapshot = {
            ...EMPTY_SNAPSHOT,
            phase: "disconnected",
            deviceName: "WH-1000XM4",
          };
          radio = "on";
          break;
        case "bluetooth_off":
          snapshot = { ...EMPTY_SNAPSHOT, phase: "bluetooth_off" };
          radio = "off";
          break;
        case "no_device":
          snapshot = { ...EMPTY_SNAPSHOT, phase: "no_device" };
          radio = "on";
          break;
      }
      sim.simRadio = radio;
      publish();
    },
    showCard: () => {
      nonce += 1;
      showListeners.forEach((fn) => fn({ mode: "card", nonce, preview: true }));
    },
    showPanel: () => {
      nonce += 1;
      showListeners.forEach((fn) => fn({ mode: "panel", nonce, preview: false }));
    },
    offerPairing: (stage = "offered") => {
      pairing = {
        name: "WH-1000XM4",
        stage,
        message:
          stage === "working"
            ? "Connecting Bluetooth..."
            : stage === "failed"
              ? "Make sure your WH-1000XM4 is still in pairing mode."
              : null,
      };
      publishPairing();
      nonce += 1;
      showListeners.forEach((fn) => fn({ mode: "pair", nonce, preview: false }));
    },
    clearPairing: () => {
      pairing = null;
      publishPairing();
    },
  };

  return {
    sim,
    getState: async () => structuredClone(snapshot),
    onState: async (fn) => {
      stateListeners.add(fn);
      return () => stateListeners.delete(fn);
    },
    onShow: async (fn) => {
      showListeners.add(fn);
      return () => showListeners.delete(fn);
    },
    onHidden: async (fn) => {
      hiddenListeners.add(fn);
      return () => hiddenListeners.delete(fn);
    },
    onSettings: async (fn) => {
      settingsListeners.add(fn);
      return () => settingsListeners.delete(fn);
    },
    onAccent: async () => () => {},
    onNavigate: async (fn) => {
      navigateListeners.add(fn);
      return () => navigateListeners.delete(fn);
    },
    onAudioChanged: async (fn) => {
      audioListeners.add(fn);
      return () => audioListeners.delete(fn);
    },
    ready: async () => {
      sim.showPanel();
    },
    present: async () => true,
    resize: noop,
    dismiss: async () => {
      hiddenListeners.forEach((fn) => fn());
    },
    openPanel: async () => sim.showPanel(),
    previewCard: async () => sim.showCard(),
    openDashboard: async (initialPage) => {
      if (initialPage) navigateListeners.forEach((fn) => fn(initialPage));
    },
    syncDashboardTheme: noop,
    getSettings: async () => ({ ...structuredClone(settings), startWithWindows, demo: true }),
    updateSettings: async (next) => {
      settings = structuredClone(next);
      publishSettings();
    },
    setStartWithWindows: async (enabled) => {
      startWithWindows = enabled;
    },
    setNoiseShortcut: async (enabled) => {
      settings.noiseShortcut = enabled;
      publishSettings();
    },
    getPairing: async () => pairing,
    onPairing: async (fn) => {
      pairingListeners.add(fn);
      return () => pairingListeners.delete(fn);
    },
    pairNow: async () => {
      sim.offerPairing("working");
      window.setTimeout(() => sim.clearPairing(), 900);
    },
    declinePairing: async () => sim.clearPairing(),
    getAccent: async () => ({ base: "#0078d4", onDark: "#60cdff", onLight: "#005fb8" }),
    note: noop,
    setNoise: async (mode, ambientLevel, focusOnVoice) => {
      snapshot.noise = { mode, ambientLevel, focusOnVoice };
      publish();
    },
    setEqPreset: async (preset) => {
      if (snapshot.eq) {
        const slot = simEqSlots[preset] ?? { clearBass: 0, bands: [0, 0, 0, 0, 0] };
        snapshot.eq = {
          ...snapshot.eq,
          preset,
          clearBass: snapshot.eq.clearBass !== null ? slot.clearBass : null,
          bands: [...slot.bands],
        };
      }
      publish();
    },
    setEqBands: async (clearBass, bands) => {
      if (snapshot.eq) {
        const preset = isPresetEditable(snapshot.eq.preset) ? snapshot.eq.preset : 0xa0;
        simEqSlots[preset] = { clearBass: clearBass ?? 0, bands: [...bands] };
        snapshot.eq = { ...snapshot.eq, preset, clearBass, bands: [...bands] };
      }
      publish();
    },
    setVolume: async (volume) => {
      snapshot.volume = volume;
      publish();
    },
    transport: async (control) => {
      if (control === "play") snapshot.playback = "playing";
      if (control === "pause") snapshot.playback = "paused";
      publish();
    },
    setSwitch: async (id, on) => {
      snapshot.switches = snapshot.switches.map((s) => (s.id === id ? { ...s, on } : s));
      publish();
    },
    setConnectionMode: async (mode) => {
      snapshot.connectionMode = mode;
      publish();
    },
    setSpeakToChatConfig: async (config) => {
      snapshot.speakToChatConfig = config;
      publish();
    },
    setAutoPowerOff: async (choice) => {
      snapshot.autoPowerOff = choice;
      publish();
    },
    startOptimizer: async () => {
      if (!snapshot.optimizer) return;
      if (optTimer !== null) window.clearTimeout(optTimer);
      snapshot.optimizer = { ...snapshot.optimizer, phase: "measuring_fit" };
      publish();
      optTimer = window.setTimeout(() => {
        if (!snapshot.optimizer) return;
        snapshot.optimizer = { ...snapshot.optimizer, phase: "measuring_pressure" };
        publish();
        optTimer = window.setTimeout(() => {
          if (!snapshot.optimizer) return;
          snapshot.optimizer = { ...snapshot.optimizer, phase: "optimizing" };
          publish();
          optTimer = window.setTimeout(() => {
            if (!snapshot.optimizer) return;
            snapshot.optimizer = {
              ...snapshot.optimizer,
              phase: "finished",
              fitMeasured: true,
              pressure: 10,
            };
            publish();
          }, 900);
        }, 900);
      }, 900);
    },
    cancelOptimizer: async () => {
      if (optTimer !== null) {
        window.clearTimeout(optTimer);
        optTimer = null;
      }
      if (snapshot.optimizer) {
        snapshot.optimizer = { ...snapshot.optimizer, phase: "idle" };
        publish();
      }
    },
    setAssignment: async (key, job) => {
      snapshot.assignments = snapshot.assignments.map((a) =>
        a.key === key ? { ...a, function: job } : a,
      );
      publish();
    },
    setPairingMode: async (on) => {
      if (snapshot.devices) {
        snapshot.devices = { ...snapshot.devices, pairingMode: on };
        publish();
      }
    },
    setDeviceAction: async (action, mac) => {
      if (!snapshot.devices) return;
      const nextList =
        action === "unpair"
          ? snapshot.devices.devices.filter((d) => d.mac !== mac)
          : snapshot.devices.devices.map((d) =>
              d.mac === mac
                ? {
                    ...d,
                    connected: action === "connect",
                    playback: action === "connect" ? d.playback : false,
                  }
                : d,
            );
      snapshot.devices = { ...snapshot.devices, devices: nextList };
      publish();
    },
    retryControlLink: noop,
    connect: async () => {
      snapshot.pending = "connecting_audio";
      publish();
      window.setTimeout(() => sim.setPhase("connected"), 500);
    },
    disconnect: async () => {
      sim.setPhase("disconnected");
    },
    powerOff: async () => {
      sim.setPhase("disconnected");
    },
    getWindowsAudio: async () => structuredClone(audio),
    setWindowsVolume: async (_endpointId, volume) => {
      audio = { ...audio, volume };
      publishAudio();
    },
    setWindowsMute: async (_endpointId, muted) => {
      audio = { ...audio, muted };
      publishAudio();
    },
    getBluetoothRadio: async () => radio,
    setBluetoothRadio: async (on) => {
      radio = on ? "on" : "off";
      sim.simRadio = radio;
      sim.setPhase(on ? "connected" : "bluetooth_off");
      return radio;
    },
    openWindowsSettings: noop,
    quit: noop,
  };
}

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const backend: Backend = isTauri ? real : createSimulator();

if (isTauri) {
  window.addEventListener("error", (ev) => {
    void invoke("report_error", { message: ev.message || String(ev.error) }).catch(() => {});
  });
  window.addEventListener("unhandledrejection", (ev) => {
    void invoke("report_error", { message: String(ev.reason) }).catch(() => {});
  });
}
