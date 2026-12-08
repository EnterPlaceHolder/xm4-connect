import type { Battery, NoiseMode } from "../types";

export const GLYPH = {
  home: "\uE80F",
  sound: "\uE7F6",
  sliders: "\uE9E9",
  windows: "\uE770",
  settings: "\uE713",
  openWindow: "\uE8A7",
  back: "\uE72B",
  close: "\uE8BB",
  chevronDown: "\uE70D",
  chevronUp: "\uE70E",
  chevronRight: "\uE76C",
  bluetooth: "\uE702",
  power: "\uE7E8",
  info: "\uE946",
  warning: "\uE7BA",
  play: "\uE768",
  pause: "\uE769",
  previous: "\uE892",
  next: "\uE893",
  volume: "\uE767",
  mute: "\uE74F",
  mic: "\uE720",
  speaker: "\uE7F5",
  bell: "\uEA8F",
  keyboard: "\uE765",
  sparkle: "\uE734",
  check: "\uE73E",
  copy: "\uE8C8",
  folder: "\uE8B7",
  refresh: "\uE72C",
} as const;

export type GlyphName = keyof typeof GLYPH;

export function Glyph({ name, className }: { name: GlyphName; className?: string }) {
  return (
    <span className={`glyph ${className ?? ""}`} aria-hidden="true">
      {GLYPH[name]}
    </span>
  );
}

export function BatteryGlyph({
  battery,
  lowThreshold = 20,
}: {
  battery: Battery;
  lowThreshold?: number;
}) {
  const low = battery.level <= lowThreshold && !battery.charging;
  const width = Math.max(1.5, (Math.min(100, Math.max(0, battery.level)) / 100) * 15);
  return (
    <svg
      className={`battery ${low ? "battery-low" : ""} ${battery.charging ? "battery-charging" : ""}`}
      viewBox="0 0 24 14"
      aria-hidden="true"
    >
      <rect
        x="0.75"
        y="1.75"
        width="19.5"
        height="10.5"
        rx="3"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
      />
      <rect x="21.5" y="4.75" width="2" height="4.5" rx="1" fill="currentColor" />
      <rect className="battery-level" x="3" y="4" width={width} height="6" rx="1.2" />
      {battery.charging && (
        <path className="battery-bolt" d="M11.6 2.6 7.4 7.6h2.9l-1 3.8 4.3-5h-3z" />
      )}
    </svg>
  );
}

export function NoiseIcon({ mode }: { mode: NoiseMode }) {
  const common = {
    viewBox: "0 0 20 20",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.5,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
    className: "noise-icon",
  };
  switch (mode) {
    case "noise_cancelling":
      return (
        <svg {...common}>
          <path d="M2 10c1-5 2.4-5 3.4 0s2.4 5 3.4 0" />
          <path d="M11.5 10H18" />
        </svg>
      );
    case "wind":
      return (
        <svg {...common}>
          <path d="M2.5 7.5h8.2a2.3 2.3 0 1 0-2.2-3" />
          <path d="M2.5 11h12.2a2.5 2.5 0 1 1-2.4 3.2" />
          <path d="M2.5 14.5h5" />
        </svg>
      );
    case "ambient":
      return (
        <svg {...common}>
          <circle cx="10" cy="10" r="1.6" fill="currentColor" stroke="none" />
          <path d="M6.6 6.9a4.6 4.6 0 0 0 0 6.2M13.4 6.9a4.6 4.6 0 0 1 0 6.2" />
          <path d="M3.9 4.6a8 8 0 0 0 0 10.8M16.1 4.6a8 8 0 0 1 0 10.8" />
        </svg>
      );
    case "off":
      return (
        <svg {...common}>
          <circle cx="10" cy="10" r="6.5" />
          <path d="M5.5 14.5l9-9" />
        </svg>
      );
  }
}
