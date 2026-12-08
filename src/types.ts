export type Phase =
  | "starting"
  | "bluetooth_off"
  | "no_device"
  | "disconnected"
  | "connecting"
  | "connected";

export type Pending = "connecting_audio" | "disconnecting";

export type NoiseMode = "off" | "noise_cancelling" | "wind" | "ambient";

export interface Battery {
  level: number;
  charging: boolean;
}

export interface NoiseState {
  mode: NoiseMode;
  ambientLevel: number;
  focusOnVoice: boolean;
}

export type Playback = "unknown" | "playing" | "paused" | "stopped";
export type Transport = "play" | "pause" | "next" | "previous";

export interface EqState {
  preset: number;
  clearBass: number | null;
  bands: number[];
  range: number;
}

export type SwitchId =
  | "upscaling"
  | "speak_to_chat"
  | "pause_when_removed"
  | "touch_panel"
  | "multipoint"
  | "sidetone"
  | "voice_guidance";

export interface SwitchState {
  id: SwitchId;
  on: boolean;
}

export type ConnectionMode = "sound_quality" | "stable_connection";
export type SpeakSensitivity = "auto" | "high" | "low";
export type SpeakTimeout = "short" | "standard" | "long" | "off";

export interface SpeakToChatConfig {
  sensitivity: SpeakSensitivity;
  focusOnVoice: boolean;
  timeout: SpeakTimeout;
}

export type OptimizerPhase =
  | "idle"
  | "measuring_fit"
  | "measuring_pressure"
  | "optimizing"
  | "finished";

export interface Optimizer {
  phase: OptimizerPhase;
  available: boolean;
  seconds: number;
  fitMeasured: boolean;
  pressure: number | null;
}

export type PeripheralAction = "disconnect" | "connect" | "unpair";

export interface PairedDevice {
  mac: string;
  name: string;
  connected: boolean;
  playback: boolean;
}

export interface DeviceManagementState {
  maxPaired: number;
  maxConnected: number;
  pairingMode: boolean;
  busy: boolean;
  devices: PairedDevice[];
}

export interface Assignment {
  key: string;
  button: boolean;
  function: string;
  options: string[];
}

export interface Snapshot {
  phase: Phase;
  deviceName: string | null;
  deviceAddress: number | null;
  model: string | null;
  colour: number | null;
  battery: Battery | null;
  noise: NoiseState | null;
  noiseModes: NoiseMode[];
  minAmbientLevel: number;
  maxAmbientLevel: number;
  focusOnVoiceAvailable: boolean;
  eq: EqState | null;
  firmware: string | null;
  codec: string | null;
  canPowerOff: boolean;
  volume: number | null;
  maxVolume: number;
  playback: Playback | null;
  switches: SwitchState[];
  multipointAvailable: boolean;
  controlActive: boolean;
  devices: DeviceManagementState | null;
  connectionMode: ConnectionMode | null;
  speakToChatConfig: SpeakToChatConfig | null;
  autoPowerOff: number | null;
  autoPowerOffOptions: number[];
  optimizer: Optimizer | null;
  assignments: Assignment[];
  pending: Pending | null;
  notice: string | null;
  connections: number;
}

export const EMPTY_SNAPSHOT: Snapshot = {
  phase: "starting",
  deviceName: null,
  deviceAddress: null,
  model: null,
  colour: null,
  battery: null,
  noise: null,
  noiseModes: [],
  minAmbientLevel: 1,
  maxAmbientLevel: 20,
  focusOnVoiceAvailable: false,
  eq: null,
  firmware: null,
  codec: null,
  canPowerOff: true,
  volume: null,
  maxVolume: 30,
  playback: null,
  switches: [],
  multipointAvailable: true,
  controlActive: false,
  devices: null,
  connectionMode: null,
  speakToChatConfig: null,
  autoPowerOff: null,
  autoPowerOffOptions: [],
  optimizer: null,
  assignments: [],
  pending: null,
  notice: null,
  connections: 0,
};

export type Finish = "black";

export interface QuickPanelExpanded {
  eq: boolean;
}

export interface Settings {
  schemaVersion: number;
  showConnectCard: boolean;
  offerPairing: boolean;
  lowBatteryAlert: boolean;
  lowBatteryThreshold: number;
  noiseShortcut: boolean;
  releaseWhenIdle: boolean;
  knownDeviceAddress: number | null;
  quickPanelExpanded: QuickPanelExpanded;
}

export interface SettingsView extends Settings {
  startWithWindows: boolean;
  demo: boolean;
}

export interface PairingOffer {
  name: string;
  stage: "offered" | "working" | "failed";
  message: string | null;
}

export interface Accent {
  base: string;
  onDark: string;
  onLight: string;
}

export type Mode = "card" | "panel" | "pair";

export interface ShowRequest {
  mode: Mode;
  nonce: number;
  preview: boolean;
}

export type DashboardPage = "overview" | "sound" | "headphone" | "app";

export interface AudioEndpoint {
  id: string;
  name: string;
  direction: "output" | "input";
  isDefault: boolean;
  isDefaultCommunications: boolean;
  isXm4: boolean;
}

export interface WindowsAudioState {
  targetId: string | null;
  targetName: string | null;
  volume: number;
  muted: boolean;
  endpoints: AudioEndpoint[];
}

export type BluetoothRadioState = "on" | "off" | "unavailable";

export type WindowsSettingsPage =
  | "bluetooth"
  | "sound"
  | "volume_mixer"
  | "notifications"
  | "focus"
  | "startup";

export const NOISE_LABEL: Record<NoiseMode, string> = {
  noise_cancelling: "Noise cancelling",
  wind: "Wind reduction",
  ambient: "Ambient sound",
  off: "Off",
};

export const TILE_LABEL: Record<NoiseMode, string> = {
  noise_cancelling: "Cancelling",
  wind: "Wind",
  ambient: "Ambient",
  off: "Off",
};

export const AUTO_POWER_OFF_LABEL: Record<number, string> = {
  0x00: "After 5 minutes",
  0x01: "After 30 minutes",
  0x02: "After 1 hour",
  0x03: "After 3 hours",
  0x04: "After 15 minutes",
  0x10: "When taken off",
  0x11: "Never",
};

export const SWITCH_INFO: Record<SwitchId, { label: string; hint: string }> = {
  upscaling: {
    label: "DSEE Extreme",
    hint: "AI-upscales compressed digital audio in real time",
  },
  speak_to_chat: {
    label: "Speak-to-Chat",
    hint: "Pauses music and lets outside sound in when you start speaking",
  },
  pause_when_removed: {
    label: "Pause when taken off",
    hint: "Wearing sensor pauses playback automatically when headphones are removed",
  },
  touch_panel: {
    label: "Touch sensor panel",
    hint: "Enables taps and swipes on the right ear cup",
  },
  multipoint: {
    label: "Connect to two devices",
    hint: "Bluetooth Multipoint (2 devices); headphones reconnect briefly when toggled",
  },
  sidetone: {
    label: "Hear your voice on calls",
    hint: "Plays your own voice back gently during voice calls",
  },
  voice_guidance: {
    label: "Voice guidance",
    hint: "Spoken prompts for power, battery level, and Bluetooth state",
  },
};

export const EQ_PRESET_LABEL: Record<number, string> = {
  0x00: "Off",
  0x01: "Rock",
  0x02: "Pop",
  0x03: "Jazz",
  0x04: "Dance",
  0x05: "EDM",
  0x06: "R&B / Hip-hop",
  0x07: "Acoustic",
  0x10: "Bright",
  0x11: "Excited",
  0x12: "Mellow",
  0x13: "Relaxed",
  0x14: "Vocal",
  0x15: "Treble boost",
  0x16: "Bass boost",
  0x17: "Speech",
  0xa0: "Manual",
  0xa1: "Custom 1",
  0xa2: "Custom 2",
};

export const XM4_EQ_PRESETS = [
  0x00, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0xa0, 0xa1, 0xa2,
] as const;

export const XM4_BAND_LABELS = ["400", "1k", "2.5k", "6.3k", "16k"] as const;

export function assignmentLabel(assignment: Assignment): string {
  switch (assignment.key) {
    case "custom":
      return "CUSTOM button";
    case "nc_amb":
      return "NC / AMBIENT button";
    case "c":
      return "C button";
    case "left":
      return assignment.button ? "Left button" : "Left ear cup";
    case "right":
      return assignment.button ? "Right button" : "Right ear cup";
    default:
      return assignment.key;
  }
}

const JOB_LABEL: Record<string, string> = {
  noise_control: "Ambient Sound Control",
  volume: "Volume",
  playback: "Playback",
  tracks: "Skipping tracks",
  voice_assistant: "Voice assistant",
  google_assistant: "Google Assistant",
  amazon_alexa: "Amazon Alexa",
  tencent_xiaowei: "Tencent Xiaowei",
  quick_access: "Quick Access",
  teams: "Microsoft Teams",
  none: "Nothing (Not assigned)",
};

export function jobLabel(job: string): string {
  if (JOB_LABEL[job]) return JOB_LABEL[job];
  const words = job.split("_").join(" ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function isPresetEditable(preset: number): boolean {
  return preset >= 0xa0 && preset <= 0xa5;
}
