import type { CSSProperties, ReactNode } from "react";

const TICKS = 40;

/** 270° instrument gauge made of tick marks. Lit ticks show the battery level. */
export function BatteryRing({
  level,
  charging = false,
  low = false,
  size = 188,
  sweep = false,
  children,
}: {
  level: number | null;
  charging?: boolean;
  low?: boolean;
  size?: number;
  sweep?: boolean;
  children?: ReactNode;
}) {
  const lit = level === null ? 0 : Math.round((Math.max(0, Math.min(100, level)) / 100) * TICKS);
  const ticks = Array.from({ length: TICKS }, (_, i) => {
    const angle = ((135 + (i * 270) / (TICKS - 1)) * Math.PI) / 180;
    const inner = i % 5 === 0 ? 42 : 44.5;
    return {
      i,
      x1: 50 + inner * Math.cos(angle),
      y1: 50 + inner * Math.sin(angle),
      x2: 50 + 49 * Math.cos(angle),
      y2: 50 + 49 * Math.sin(angle),
      on: i < lit,
    };
  });
  const cls = ["gauge", low && !charging ? "is-low" : "", charging ? "is-charging" : "", sweep ? "gauge-sweep" : ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div className={cls} style={{ width: size, height: size } as CSSProperties}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        {ticks.map((t) => (
          <line
            key={t.i}
            className={`gauge-tick ${t.on ? "is-lit" : ""}`}
            style={{ "--i": t.i } as CSSProperties}
            x1={t.x1}
            y1={t.y1}
            x2={t.x2}
            y2={t.y2}
          />
        ))}
      </svg>
      {children}
    </div>
  );
}
