/* Oscilloscope-style response curve drawn behind the EQ sliders. Re-renders from props,
   so it tracks a dragged slider 1:1 with no easing. */

function curvePath(pts: [number, number][]): string {
  if (pts.length === 0) return "";
  let d = `M${pts[0][0]},${pts[0][1]}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i - 1] ?? pts[i];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[i + 2] ?? p2;
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = p1[1] + (p2[1] - p0[1]) / 6;
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = p2[1] - (p3[1] - p1[1]) / 6;
    d += ` C${c1x},${c1y} ${c2x},${c2y} ${p2[0]},${p2[1]}`;
  }
  return d;
}

export function EqCurve({ values, range }: { values: number[]; range: number }) {
  const n = values.length;
  if (n < 2) return null;
  const safeRange = Math.max(1, range);
  // Vertical thumb travel is 104 of 112px, so centers sit at 46.4% either side of zero.
  const pts: [number, number][] = values.map((v, i) => [
    ((i + 0.5) / n) * 100,
    50 - (Math.max(-safeRange, Math.min(safeRange, v)) / safeRange) * 46.4,
  ]);
  const d = curvePath(pts);
  const first = pts[0];
  const last = pts[pts.length - 1];
  return (
    <svg className="eq-curve" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <linearGradient id="eq-curve-gradient" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="var(--accent)" stopOpacity="0.16" />
          <stop offset="1" stopColor="var(--accent)" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path className="eq-curve-fill" d={`${d} L${last[0]},50 L${first[0]},50 Z`} />
      <path className="eq-curve-line" d={d} vectorEffect="non-scaling-stroke" />
    </svg>
  );
}
