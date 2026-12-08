import { useLayoutEffect, useRef, useState } from "react";

export interface SegmentOption<T extends string> {
  value: T;
  label: string;
}

export function SegmentedControl<T extends string>(props: {
  value: T;
  options: SegmentOption<T>[];
  onChange: (value: T) => void;
  label: string;
  disabled?: boolean;
}) {
  const groupRef = useRef<HTMLDivElement | null>(null);
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const [indicator, setIndicator] = useState<{ x: number; w: number } | null>(null);
  const [ready, setReady] = useState(false);

  useLayoutEffect(() => {
    const active = groupRef.current?.querySelector<HTMLElement>('[aria-checked="true"]');
    if (!active) return;
    setIndicator({ x: active.offsetLeft, w: active.offsetWidth });
    const id = requestAnimationFrame(() => setReady(true));
    return () => cancelAnimationFrame(id);
  }, [props.value, props.options]);

  const handleKeyDown = (index: number, key: string) => {
    const count = props.options.length;
    if (count === 0) return;
    let nextIndex = -1;
    if (key === "ArrowRight" || key === "ArrowDown") {
      nextIndex = (index + 1) % count;
    } else if (key === "ArrowLeft" || key === "ArrowUp") {
      nextIndex = (index - 1 + count) % count;
    } else if (key === "Home") {
      nextIndex = 0;
    } else if (key === "End") {
      nextIndex = count - 1;
    }
    if (nextIndex >= 0) {
      props.onChange(props.options[nextIndex].value);
      buttons.current[nextIndex]?.focus();
    }
  };

  return (
    <div
      ref={groupRef}
      className={`segments ${props.disabled ? "is-disabled" : ""}`.trim()}
      role="radiogroup"
      aria-label={props.label}
      aria-disabled={props.disabled || undefined}
    >
      {indicator && (
        <span
          className={`segment-indicator ${ready ? "is-ready" : ""}`}
          aria-hidden="true"
          style={{ width: indicator.w, transform: `translateX(${indicator.x}px)` }}
        />
      )}
      {props.options.map((opt, idx) => {
        const checked = opt.value === props.value;
        return (
          <button
            key={opt.value}
            ref={(el) => {
              buttons.current[idx] = el;
            }}
            type="button"
            role="radio"
            aria-checked={checked}
            tabIndex={checked ? 0 : -1}
            disabled={props.disabled}
            className="segment"
            onClick={() => props.onChange(opt.value)}
            onKeyDown={(event) => {
              if (
                event.key === "ArrowRight" ||
                event.key === "ArrowLeft" ||
                event.key === "ArrowUp" ||
                event.key === "ArrowDown" ||
                event.key === "Home" ||
                event.key === "End"
              ) {
                event.preventDefault();
                handleKeyDown(idx, event.key);
              }
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
