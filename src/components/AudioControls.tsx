import { useEffect, useRef, useState, type CSSProperties } from "react";
import { backend } from "../backend";
import { EqCurve } from "./EqCurve";
import { Select } from "./Select";
import { Slider } from "./Slider";
import { Toggle } from "./Toggle";
import { NoiseIcon } from "./Icons";
import {
  EQ_PRESET_LABEL,
  TILE_LABEL,
  XM4_BAND_LABELS,
  XM4_EQ_PRESETS,
  type EqState,
  type NoiseMode,
  type Snapshot,
} from "../types";

export function NoiseTilesControl({
  snapshot,
  tileLabels = TILE_LABEL,
}: {
  snapshot: Snapshot;
  tileLabels?: Record<NoiseMode, string>;
}) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const noise = snapshot.noise;
  if (!noise || snapshot.noiseModes.length === 0) return null;

  const minLevel = snapshot.minAmbientLevel;
  const maxStep = Math.max(1, snapshot.maxAmbientLevel - minLevel + 1);
  const displayLevel = Math.max(
    1,
    Math.min(maxStep, noise.ambientLevel - minLevel + 1),
  );

  const sendNoise = (nextMode: NoiseMode, level: number, focus: boolean) => {
    void backend.setNoise(nextMode, level, focus);
  };

  const handleKeyDown = (index: number, key: string) => {
    const count = snapshot.noiseModes.length;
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
      const targetMode = snapshot.noiseModes[nextIndex];
      sendNoise(targetMode, Math.max(minLevel, noise.ambientLevel), noise.focusOnVoice);
      buttons.current[nextIndex]?.focus();
    }
  };

  return (
    <>
      <div
        className="noise-grid"
        role="radiogroup"
        aria-label="Noise control mode"
        style={
          {
            gridTemplateColumns: `repeat(${snapshot.noiseModes.length}, 1fr)`,
            "--n": snapshot.noiseModes.length,
            "--idx": Math.max(0, snapshot.noiseModes.indexOf(noise.mode)),
          } as CSSProperties
        }
      >
        <span className="noise-indicator" aria-hidden="true" />
        {snapshot.noiseModes.map((mode, idx) => {
          const active = noise.mode === mode;
          return (
            <button
              key={mode}
              ref={(el) => {
                buttons.current[idx] = el;
              }}
              type="button"
              role="radio"
              aria-checked={active}
              aria-pressed={active}
              tabIndex={active ? 0 : -1}
              className="noise-tile"
              onClick={() =>
                sendNoise(
                  mode,
                  Math.max(minLevel, noise.ambientLevel),
                  noise.focusOnVoice,
                )
              }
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
              <NoiseIcon mode={mode} />
              <span>{tileLabels[mode]}</span>
            </button>
          );
        })}
      </div>

      {noise.mode === "ambient" && snapshot.maxAmbientLevel > 0 && (
        <div className="ambient-row">
          <span className="ambient-row-label">Ambient sound level</span>
          <Slider
            label="Ambient sound level"
            min={1}
            max={maxStep}
            value={displayLevel}
            onChange={(step) =>
              sendNoise("ambient", minLevel + step - 1, noise.focusOnVoice)
            }
          />
          <output className="ambient-row-value tabular">{displayLevel}</output>
        </div>
      )}

      {noise.mode === "ambient" && snapshot.focusOnVoiceAvailable && (
        <Toggle
          label="Focus on voice"
          checked={noise.focusOnVoice}
          onChange={(focus) => sendNoise("ambient", noise.ambientLevel, focus)}
        />
      )}
    </>
  );
}

export function EqPresetSelect({ eq }: { eq: EqState }) {
  const options = XM4_EQ_PRESETS.map((id) => ({
    value: id,
    label: EQ_PRESET_LABEL[id] ?? `Preset ${id}`,
  }));
  if (!options.some((opt) => opt.value === eq.preset)) {
    options.unshift({
      value: eq.preset as (typeof XM4_EQ_PRESETS)[number],
      label: EQ_PRESET_LABEL[eq.preset] ?? `Preset ${eq.preset}`,
    });
  }
  return (
    <Select
      label="Equalizer preset"
      value={eq.preset}
      options={options}
      onChange={(preset) => void backend.setEqPreset(preset)}
    />
  );
}

export function EqualizerBandGrid({
  eq,
  className = "eq-well",
  bandLabels = XM4_BAND_LABELS,
}: {
  eq: EqState;
  className?: string;
  bandLabels?: readonly string[];
}) {
  const [draft, setDraft] = useState<{ clearBass: number | null; bands: number[] }>(() => ({
    clearBass: eq.clearBass,
    bands: eq.bands,
  }));
  const draftRef = useRef(draft);
  const localEditAtRef = useRef(0);
  const bandKey = eq.bands.join(",");

  useEffect(() => {
    // Let in-flight drags finish before accepting echoes from earlier throttled writes,
    // while still applying preset changes and Reset flat immediately.
    if (performance.now() - localEditAtRef.current < 350) return;
    const synced = { clearBass: eq.clearBass, bands: eq.bands };
    draftRef.current = synced;
    setDraft(synced);
  }, [eq.preset, eq.clearBass, bandKey]);

  const formatSigned = (val: number) => (val > 0 ? `+${val}` : String(val));

  const setDraftClearBass = (val: number) => {
    localEditAtRef.current = performance.now();
    const next = { clearBass: val, bands: draftRef.current.bands };
    draftRef.current = next;
    setDraft(next);
    return next;
  };

  const setDraftBand = (idx: number, val: number) => {
    localEditAtRef.current = performance.now();
    const bands = [...draftRef.current.bands];
    bands[idx] = val;
    const next = { clearBass: draftRef.current.clearBass, bands };
    draftRef.current = next;
    setDraft(next);
    return next;
  };

  const commitClearBass = (val: number) => {
    const next = setDraftClearBass(val);
    void backend.setEqBands(next.clearBass, next.bands);
  };

  const commitBand = (idx: number, val: number) => {
    const next = setDraftBand(idx, val);
    void backend.setEqBands(next.clearBass, next.bands);
  };

  const curveValues = draft.clearBass !== null ? [draft.clearBass, ...draft.bands] : draft.bands;

  return (
    <div className={className}>
      <EqCurve values={curveValues} range={eq.range} />
      {draft.clearBass !== null && (
        <div className="eq-band">
          <output className="eq-band-db tabular">{formatSigned(draft.clearBass)}</output>
          <Slider
            vertical
            label="Clear Bass"
            min={-eq.range}
            max={eq.range}
            value={draft.clearBass}
            onInput={setDraftClearBass}
            onChange={commitClearBass}
          />
          <span className="eq-band-label">Clear Bass</span>
        </div>
      )}
      {draft.bands.map((val, idx) => {
        const label = bandLabels[idx] ?? `B${idx + 1}`;
        return (
          <div key={label} className="eq-band">
            <output className="eq-band-db tabular">{formatSigned(val)}</output>
            <Slider
              vertical
              label={`${label} Hz`}
              min={-eq.range}
              max={eq.range}
              value={val}
              onInput={(v) => setDraftBand(idx, v)}
              onChange={(v) => commitBand(idx, v)}
            />
            <span className="eq-band-label">{label}</span>
          </div>
        );
      })}
    </div>
  );
}
