import { useEffect, useState } from "react";

/** Smoothly counts from 0 to `target` when `enabled` becomes true (respecting reduced motion). */
export function useCountUp(target: number, enabled: boolean, delayMs = 950, durationMs = 550): number {
  const [value, setValue] = useState(target);

  useEffect(() => {
    if (!enabled || target <= 0 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setValue(target);
      return;
    }

    setValue(0);
    let raf = 0;
    const timeout = window.setTimeout(() => {
      const start = performance.now();
      const tick = (now: number) => {
        const progress = Math.min(1, (now - start) / durationMs);
        const eased = 1 - Math.pow(1 - progress, 3);
        setValue(Math.round(eased * target));
        if (progress < 1) {
          raf = requestAnimationFrame(tick);
        }
      };
      raf = requestAnimationFrame(tick);
    }, delayMs);

    return () => {
      window.clearTimeout(timeout);
      cancelAnimationFrame(raf);
    };
  }, [target, enabled, delayMs, durationMs]);

  return value;
}
