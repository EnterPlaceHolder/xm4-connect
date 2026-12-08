import { useEffect, useState, type ReactNode } from "react";
import type { Finish } from "../types";

const GAUGE_DELAY_MS = 950;
const BAND_LEFT = "M120 26 A74 74 0 0 0 46 100 V114";
const BAND_RIGHT = "M120 26 A74 74 0 0 1 194 100 V114";
const GAUGE = "M46 114 V100 A74 74 0 0 1 194 100 V114";

export function HeadphonesFallback({
  finish,
  level,
  charging,
  lowThreshold = 20,
  entrance = false,
  dimmed = false,
  children,
  className,
}: {
  finish: Finish;
  level: number | null;
  charging?: boolean;
  lowThreshold?: number;
  entrance?: boolean;
  dimmed?: boolean;
  children?: ReactNode;
  className?: string;
}) {
  const [filled, setFilled] = useState(!entrance);

  useEffect(() => {
    if (!entrance || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setFilled(true);
      return;
    }
    const timer = window.setTimeout(() => setFilled(true), GAUGE_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [entrance]);

  const shown = level === null || !filled ? 0 : Math.max(0, Math.min(100, level));
  const tone =
    level !== null && level <= lowThreshold && !charging
      ? "low"
      : charging
        ? "charging"
        : "normal";

  const classes = [
    "hp",
    `hp-${finish}`,
    entrance && "hp-entrance",
    dimmed && "hp-dimmed",
    className,
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className={classes}>
      <svg viewBox="0 0 240 190" aria-hidden="true" focusable="false">
        <defs>
          <linearGradient id={`hp-cup-${finish}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="var(--hp-cup-top)" />
            <stop offset="1" stopColor="var(--hp-cup-bottom)" />
          </linearGradient>
        </defs>

        <g className="hp-band" fill="none" strokeLinecap="round">
          <path className="hp-rim" d={BAND_LEFT} strokeWidth="16" />
          <path className="hp-rim" d={BAND_RIGHT} strokeWidth="16" />
          <path d={BAND_LEFT} stroke="var(--hp-band)" strokeWidth="14" />
          <path d={BAND_RIGHT} stroke="var(--hp-band)" strokeWidth="14" />
          <path
            className="hp-cushion"
            d="M88 39 A66 66 0 0 1 152 39"
            stroke="var(--hp-cushion)"
            strokeWidth="9"
          />
        </g>

        {level !== null && (
          <g className={`hp-gauge hp-gauge-${tone}`} fill="none" strokeLinecap="round">
            <path className="hp-gauge-track" d={GAUGE} strokeWidth="3.5" />
            <path
              className="hp-gauge-fill"
              d={GAUGE}
              pathLength={100}
              strokeWidth="3.5"
              strokeDasharray="100 100"
              style={{ strokeDashoffset: 100 - shown, opacity: shown > 0 ? 1 : 0 }}
            />
          </g>
        )}

        <g className="hp-cup">
          <rect x="58" y="106" width="17" height="62" rx="8.5" fill="var(--hp-pad)" />
          <rect
            x="24"
            y="98"
            width="42"
            height="78"
            rx="21"
            fill={`url(#hp-cup-${finish})`}
          />
          <rect
            className="hp-rim"
            x="24.5"
            y="98.5"
            width="41"
            height="77"
            rx="20.5"
            fill="none"
          />
          <rect x="38" y="90" width="16" height="14" rx="4" fill="var(--hp-band)" />
          <rect x="38" y="99" width="16" height="1.6" fill="var(--hp-trim)" />
        </g>

        <g className="hp-cup">
          <rect x="165" y="106" width="17" height="62" rx="8.5" fill="var(--hp-pad)" />
          <rect
            x="174"
            y="98"
            width="42"
            height="78"
            rx="21"
            fill={`url(#hp-cup-${finish})`}
          />
          <rect
            className="hp-rim"
            x="174.5"
            y="98.5"
            width="41"
            height="77"
            rx="20.5"
            fill="none"
          />
          <rect x="186" y="90" width="16" height="14" rx="4" fill="var(--hp-band)" />
          <rect x="186" y="99" width="16" height="1.6" fill="var(--hp-trim)" />
        </g>
      </svg>
      {children}
    </div>
  );
}
