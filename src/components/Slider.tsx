import { useEffect, useRef, useState, type CSSProperties } from "react";

const THROTTLE_MS = 80;

export function Slider(props: {
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  onChange: (value: number) => void;
  onInput?: (value: number) => void;
  disabled?: boolean;
  vertical?: boolean;
  className?: string;
}) {
  const [draft, setDraft] = useState<number>(props.value);
  const dragging = useRef(false);
  const lastSentAt = useRef(0);
  const trailingTimer = useRef<number | null>(null);
  const latest = useRef(props.value);

  useEffect(() => {
    if (!dragging.current) {
      setDraft(props.value);
      latest.current = props.value;
    }
  }, [props.value]);

  useEffect(() => {
    return () => {
      if (trailingTimer.current !== null) {
        window.clearTimeout(trailingTimer.current);
      }
    };
  }, []);

  const emitThrottled = (next: number) => {
    latest.current = next;
    const now = performance.now();
    const wait = THROTTLE_MS - (now - lastSentAt.current);
    if (wait <= 0) {
      lastSentAt.current = now;
      props.onChange(next);
      return;
    }
    if (trailingTimer.current === null) {
      trailingTimer.current = window.setTimeout(() => {
        trailingTimer.current = null;
        lastSentAt.current = performance.now();
        props.onChange(latest.current);
      }, wait);
    }
  };

  const flush = (next: number) => {
    dragging.current = false;
    if (trailingTimer.current !== null) {
      window.clearTimeout(trailingTimer.current);
      trailingTimer.current = null;
    }
    if (latest.current !== next || performance.now() - lastSentAt.current >= 0) {
      lastSentAt.current = performance.now();
      props.onChange(next);
    }
  };

  const span = Math.max(1, props.max - props.min);
  const pct = `${((draft - props.min) / span) * 100}%`;
  const style = { "--fill": pct } as CSSProperties;

  return (
    <input
      type="range"
      className={`slider ${props.vertical ? "slider-vertical" : ""} ${props.className ?? ""}`.trim()}
      min={props.min}
      max={props.max}
      step={props.step ?? 1}
      value={draft}
      disabled={props.disabled}
      aria-label={props.label}
      style={style}
      onPointerDown={() => {
        dragging.current = true;
      }}
      onChange={(event) => {
        const next = Number(event.target.value);
        setDraft(next);
        props.onInput?.(next);
        emitThrottled(next);
      }}
      onPointerUp={(event) => {
        flush(Number((event.target as HTMLInputElement).value));
      }}
      onBlur={(event) => {
        if (dragging.current) {
          flush(Number((event.target as HTMLInputElement).value));
        }
      }}
    />
  );
}
