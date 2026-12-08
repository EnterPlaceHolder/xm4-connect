import { useEffect, useState } from "react";
import { backend } from "../backend";
import {
  EqPresetSelect,
  EqualizerBandGrid,
  NoiseTilesControl,
} from "../components/AudioControls";
import { Button, IconButton } from "../components/Button";
import { ConfirmInline } from "../components/ConfirmInline";
import { Glyph } from "../components/Icons";
import { NoticeBanner } from "../components/NoticeBanner";
import { SettingCard } from "../components/SettingCard";
import { Slider } from "../components/Slider";
import { NOISE_LABEL, type Optimizer, type Snapshot } from "../types";

function optimizerDescription(opt: Optimizer): string {
  switch (opt.phase) {
    case "measuring_fit":
      return "Measuring how the ear cups sit…";
    case "measuring_pressure":
      return "Measuring atmospheric pressure…";
    case "optimizing":
      return "Tuning noise cancelling…";
    case "finished":
      return opt.pressure !== null
        ? `Optimization complete (${(opt.pressure / 10).toFixed(1)} atm)`
        : "Optimization complete";
    case "idle":
      if (opt.fitMeasured && opt.pressure !== null) {
        return `Last optimized at ${(opt.pressure / 10).toFixed(1)} atm`;
      }
      return "Tunes noise cancelling to your fit and air pressure";
  }
}

export function SoundNoisePage({ snapshot }: { snapshot: Snapshot }) {
  const [confirmOptimizer, setConfirmOptimizer] = useState(false);
  const connected = snapshot.phase === "connected";

  useEffect(() => {
    if (!connected) setConfirmOptimizer(false);
  }, [connected]);

  const playbackLabel = (() => {
    switch (snapshot.playback) {
      case "playing":
        return "Playing";
      case "paused":
        return "Paused";
      case "stopped":
        return "Stopped";
      default:
        return "Media transport";
    }
  })();

  const maxVol = Math.max(1, snapshot.maxVolume || 30);
  const volPercent =
    snapshot.volume !== null ? Math.round((snapshot.volume / maxVol) * 100) : 0;

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">Sound &amp; Noise</h1>
      </header>

      {!connected && (
        <NoticeBanner
          variant="info"
          message="Connect your WH-1000XM4 to adjust sound settings."
          actionLabel={snapshot.phase === "disconnected" ? "Connect" : undefined}
          onAction={
            snapshot.phase === "disconnected" ? () => void backend.connect() : undefined
          }
        />
      )}

      {connected && snapshot.noise && snapshot.noiseModes.length > 0 && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Noise control</h2>
          </div>
          <div className="surface-card">
            <NoiseTilesControl snapshot={snapshot} tileLabels={NOISE_LABEL} />
          </div>
        </section>
      )}

      {connected && snapshot.optimizer && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">NC Optimizer</h2>
          </div>
          <SettingCard
            title="Acoustic & Atmospheric Optimizer"
            hint={optimizerDescription(snapshot.optimizer)}
          >
            {snapshot.optimizer.phase === "idle" ||
            snapshot.optimizer.phase === "finished" ? (
              <Button
                disabled={!snapshot.optimizer.available}
                onClick={() => setConfirmOptimizer(true)}
              >
                {snapshot.optimizer.fitMeasured ? "Run again" : "Optimize"}
              </Button>
            ) : (
              <Button busy onClick={() => void backend.cancelOptimizer()}>
                Cancel
              </Button>
            )}
          </SettingCard>

          {confirmOptimizer && (
            <ConfirmInline
              title="Run NC Optimizer?"
              hint={`Wear your WH-1000XM4 as you normally do. They will play test tones for about ${snapshot.optimizer.seconds || 20} seconds.`}
              confirmLabel="Start"
              confirmVariant="accent"
              onCancel={() => setConfirmOptimizer(false)}
              onConfirm={() => {
                setConfirmOptimizer(false);
                void backend.startOptimizer();
              }}
            />
          )}
        </section>
      )}

      {connected && snapshot.eq && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Equalizer</h2>
          </div>
          <div className="surface-card">
            <div className="surface-card-row">
              <EqPresetSelect eq={snapshot.eq} />
              <Button
                onClick={() =>
                  void backend.setEqBands(
                    snapshot.eq!.clearBass !== null ? 0 : null,
                    snapshot.eq!.bands.map(() => 0),
                  )
                }
              >
                Reset flat
              </Button>
            </div>
            <EqualizerBandGrid eq={snapshot.eq} className="eq-well-large" />
          </div>
        </section>
      )}

      {connected && (snapshot.playback !== null || snapshot.volume !== null) && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Playback &amp; headset volume</h2>
          </div>

          {snapshot.playback !== null && (
            <SettingCard title="Playback control" hint={playbackLabel}>
              <div className="transport-group">
                <IconButton
                  glyph="previous"
                  label="Previous track"
                  onClick={() => void backend.transport("previous")}
                />
                <IconButton
                  glyph={snapshot.playback === "playing" ? "pause" : "play"}
                  label={snapshot.playback === "playing" ? "Pause" : "Play"}
                  onClick={() =>
                    void backend.transport(
                      snapshot.playback === "playing" ? "pause" : "play",
                    )
                  }
                />
                <IconButton
                  glyph="next"
                  label="Next track"
                  onClick={() => void backend.transport("next")}
                />
              </div>
            </SettingCard>
          )}

          {snapshot.volume !== null && (
            <div className="surface-card">
              <div className="volume-row">
                <Glyph name="volume" className="volume-row-icon" />
                <Slider
                  label="Headset internal volume"
                  min={0}
                  max={maxVol}
                  value={snapshot.volume}
                  onChange={(v) => void backend.setVolume(v)}
                />
                <output className="volume-row-value tabular">{volPercent}%</output>
              </div>
              <span className="hint">
                Adjusts volume stored on the WH-1000XM4
              </span>
            </div>
          )}
        </section>
      )}
    </>
  );
}
