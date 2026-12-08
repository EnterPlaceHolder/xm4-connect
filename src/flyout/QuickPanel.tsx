import { useEffect, useState } from "react";
import { backend } from "../backend";
import { EqPresetSelect, EqualizerBandGrid, NoiseTilesControl } from "../components/AudioControls";
import { Button, IconButton } from "../components/Button";
import { ConfirmInline } from "../components/ConfirmInline";
import { BatteryGlyph, Glyph } from "../components/Icons";
import { NoticeBanner } from "../components/NoticeBanner";
import { Slider } from "../components/Slider";
import { headphonePortrait } from "../three/Headphones3D";
import { HeadphonesFallback } from "../three/HeadphonesFallback";
import { type Settings, type SettingsView, type Snapshot } from "../types";

function statusLine(snapshot: Snapshot): string {
  if (snapshot.pending === "connecting_audio") return "Connecting…";
  if (snapshot.pending === "disconnecting") return "Disconnecting…";
  switch (snapshot.phase) {
    case "starting":
      return "Looking for your headphones…";
    case "bluetooth_off":
      return "Bluetooth is off";
    case "no_device":
      return "Not paired yet";
    case "disconnected":
      return "Not connected";
    case "connecting":
      return "Connecting…";
    case "connected":
      return snapshot.codec ? `Connected · ${snapshot.codec}` : "Connected";
  }
}

export function QuickPanel({
  snapshot,
  settings,
  onSaveSettings,
}: {
  snapshot: Snapshot;
  settings: SettingsView;
  onSaveSettings: (patch: Partial<Settings>) => void;
}) {
  const [confirmPowerOff, setConfirmPowerOff] = useState(false);
  const [radioBusy, setRadioBusy] = useState(false);
  const [portraitUrl, setPortraitUrl] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void headphonePortrait("black", 144).then((url) => {
      if (!cancelled) setPortraitUrl(url);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (snapshot.phase !== "connected") {
      setConfirmPowerOff(false);
    }
  }, [snapshot.phase]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (confirmPowerOff) {
        setConfirmPowerOff(false);
      } else {
        void backend.dismiss();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [confirmPowerOff]);

  const busy =
    snapshot.phase === "starting" ||
    snapshot.phase === "connecting" ||
    snapshot.pending !== null ||
    radioBusy;
  const connected = snapshot.phase === "connected";
  const eqExpanded = settings.quickPanelExpanded.eq;

  return (
    <div className="panel">
      <header className="panel-header">
        <div className={`panel-thumb ${connected ? "" : "is-dimmed"}`}>
          {portraitUrl ? (
            <img src={portraitUrl} alt="" />
          ) : (
            <HeadphonesFallback finish="black" level={null} dimmed={!connected} />
          )}
        </div>
        <div className="panel-identity">
          <h1 className="panel-title">{snapshot.deviceName ?? "WH-1000XM4"}</h1>
          <p className="panel-subtitle">{statusLine(snapshot)}</p>
          {connected && snapshot.battery && (
            <div className="panel-battery tabular">
              <BatteryGlyph
                battery={snapshot.battery}
                lowThreshold={settings.lowBatteryThreshold}
              />
              <span>
                {snapshot.battery.level}%
                {snapshot.battery.charging ? ", charging" : ""}
              </span>
            </div>
          )}
        </div>
        <div className="panel-header-actions">
          <IconButton
            glyph="openWindow"
            label="Open full window"
            onClick={() => void backend.openDashboard("overview")}
          />
          <IconButton
            glyph="settings"
            label="App settings"
            onClick={() => void backend.openDashboard("app")}
          />
        </div>
      </header>

      {busy && <div className="progress" role="progressbar" aria-label="Working" />}

      {snapshot.notice && snapshot.pending !== "connecting_audio" && (
        <NoticeBanner variant="caution" message={snapshot.notice} />
      )}

      {snapshot.phase === "bluetooth_off" && (
        <section className="panel-card">
          <p className="panel-empty-copy">
            Turn Bluetooth on to connect your WH-1000XM4.
          </p>
          <div className="panel-empty-actions">
            <Button
              variant="accent"
              busy={radioBusy}
              onClick={() => {
                setRadioBusy(true);
                void backend.setBluetoothRadio(true).finally(() => setRadioBusy(false));
              }}
            >
              Turn Bluetooth on
            </Button>
            <Button onClick={() => void backend.openWindowsSettings("bluetooth")}>
              Open Bluetooth settings
            </Button>
          </div>
        </section>
      )}

      {snapshot.phase === "no_device" && (
        <section className="panel-card">
          <p className="panel-empty-copy">
            Hold the power button on your WH-1000XM4 for 7 seconds until the blue
            light flashes, then pair in Windows Bluetooth settings.
          </p>
          <div className="panel-empty-actions">
            <Button
              variant="accent"
              onClick={() => void backend.openWindowsSettings("bluetooth")}
            >
              Open Bluetooth settings
            </Button>
          </div>
        </section>
      )}

      {snapshot.phase === "disconnected" && (
        <section className="panel-card">
          <p className="panel-empty-copy">
            Switch on your WH-1000XM4, then connect.
          </p>
          <div className="panel-empty-actions">
            <Button
              variant="accent"
              busy={snapshot.pending === "connecting_audio"}
              onClick={() => void backend.connect()}
            >
              Connect
            </Button>
            <Button
              variant="subtle"
              onClick={() => void backend.openDashboard("overview")}
            >
              Open full window
            </Button>
          </div>
        </section>
      )}

      {connected && snapshot.noise && snapshot.noiseModes.length > 0 && (
        <section className="panel-card" aria-label="Noise control">
          <div className="panel-card-header">
            <h2 className="panel-card-title">Noise control</h2>
          </div>
          <NoiseTilesControl snapshot={snapshot} />
        </section>
      )}

      {connected && (snapshot.playback !== null || snapshot.volume !== null) && (
        <PlaybackSection snapshot={snapshot} />
      )}

      {connected && snapshot.eq && (
        <section className="panel-card" aria-label="Equalizer">
          <div className="panel-card-header">
            <h2 className="panel-card-title">Equalizer</h2>
            <div className="eq-row-controls">
              <EqPresetSelect eq={snapshot.eq} />
              <IconButton
                glyph={eqExpanded ? "chevronUp" : "chevronDown"}
                label={eqExpanded ? "Collapse equalizer bands" : "Expand equalizer bands"}
                onClick={() =>
                  onSaveSettings({ quickPanelExpanded: { eq: !eqExpanded } })
                }
              />
            </div>
          </div>
          {eqExpanded && (
            <EqualizerBandGrid
              eq={snapshot.eq}
              bandLabels={["Bass", "400", "1k", "2.5k", "6.3k", "16k"].slice(1)}
            />
          )}
        </section>
      )}

      {connected && (
        <footer>
          {confirmPowerOff ? (
            <ConfirmInline
              title="Power off WH-1000XM4?"
              hint="Turn them on again with their power button."
              confirmLabel="Power off"
              confirmVariant="danger"
              onCancel={() => setConfirmPowerOff(false)}
              onConfirm={() => {
                setConfirmPowerOff(false);
                void backend.powerOff();
              }}
            />
          ) : (
            <div className="panel-footer">
              <Button
                busy={snapshot.pending === "disconnecting"}
                onClick={() => void backend.disconnect()}
              >
                Disconnect
              </Button>
              {snapshot.canPowerOff && (
                <Button variant="danger" onClick={() => setConfirmPowerOff(true)}>
                  <Glyph name="power" />
                  Power off
                </Button>
              )}
            </div>
          )}
        </footer>
      )}
    </div>
  );
}

function PlaybackSection({ snapshot }: { snapshot: Snapshot }) {
  const maxVolume = Math.max(1, snapshot.maxVolume || 30);
  const volume = snapshot.volume ?? 0;
  const percent = Math.round((volume / maxVolume) * 100);
  const playing = snapshot.playback === "playing";

  return (
    <section className="panel-card" aria-label="Playback and volume">
      <div className="panel-card-header">
        <h2 className="panel-card-title">Playback</h2>
        {snapshot.playback !== null && (
          <div className="transport-group">
            <IconButton
              glyph="previous"
              label="Previous track"
              onClick={() => void backend.transport("previous")}
            />
            <IconButton
              glyph={playing ? "pause" : "play"}
              label={playing ? "Pause" : "Play"}
              onClick={() => void backend.transport(playing ? "pause" : "play")}
            />
            <IconButton
              glyph="next"
              label="Next track"
              onClick={() => void backend.transport("next")}
            />
          </div>
        )}
      </div>
      {snapshot.volume !== null && (
        <div className="volume-row">
          <Glyph name="volume" className="volume-row-icon" />
          <Slider
            label="Headphone volume"
            min={0}
            max={maxVolume}
            value={volume}
            onChange={(v) => void backend.setVolume(v)}
          />
          <output className="volume-row-value tabular">{percent}%</output>
        </div>
      )}
    </section>
  );
}
