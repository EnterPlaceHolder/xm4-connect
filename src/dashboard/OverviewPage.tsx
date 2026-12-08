import { useState } from "react";
import { backend } from "../backend";
import { NoiseTilesControl } from "../components/AudioControls";
import { Button } from "../components/Button";
import { ConfirmInline } from "../components/ConfirmInline";
import { EqCurve } from "../components/EqCurve";
import { Glyph } from "../components/Icons";
import { BatteryRing } from "../components/BatteryRing";
import { NoticeBanner } from "../components/NoticeBanner";
import { SettingCard } from "../components/SettingCard";
import { Headphones3D } from "../three/Headphones3D";
import { HeadphonesFallback } from "../three/HeadphonesFallback";
import {
  EQ_PRESET_LABEL,
  NOISE_LABEL,
  type DashboardPage,
  type Snapshot,
} from "../types";

function phaseBadge(snapshot: Snapshot): { text: string; tone: "connected" | "warning" | "idle" } {
  if (snapshot.pending === "connecting_audio") return { text: "Connecting…", tone: "warning" };
  if (snapshot.pending === "disconnecting") return { text: "Disconnecting…", tone: "warning" };
  switch (snapshot.phase) {
    case "connected":
      return { text: "Connected", tone: "connected" };
    case "connecting":
      return { text: "Connecting…", tone: "warning" };
    case "bluetooth_off":
      return { text: "Bluetooth is off", tone: "warning" };
    case "no_device":
      return { text: "Not paired", tone: "idle" };
    case "disconnected":
      return { text: "Not connected", tone: "idle" };
    case "starting":
      return { text: "Looking for WH-1000XM4…", tone: "idle" };
  }
}

export function OverviewPage({
  snapshot,
  lowBatteryThreshold,
  onNavigate,
}: {
  snapshot: Snapshot;
  lowBatteryThreshold: number;
  onNavigate: (page: DashboardPage) => void;
}) {
  const [webglUnavailable, setWebglUnavailable] = useState(false);
  const [confirmPowerOff, setConfirmPowerOff] = useState(false);
  const [radioBusy, setRadioBusy] = useState(false);

  const connected = snapshot.phase === "connected";
  const badge = phaseBadge(snapshot);
  const eqName = snapshot.eq
    ? EQ_PRESET_LABEL[snapshot.eq.preset] ?? `Preset ${snapshot.eq.preset}`
    : null;
  const isRenamed =
    snapshot.deviceName !== null && snapshot.deviceName !== "WH-1000XM4";
  const activeDevices = snapshot.devices
    ? snapshot.devices.devices.filter((d) => d.connected).length
    : 0;
  const level = snapshot.battery?.level ?? null;
  const lowBattery = level !== null && level <= lowBatteryThreshold;
  const eqCurveValues = snapshot.eq
    ? snapshot.eq.clearBass !== null
      ? [snapshot.eq.clearBass, ...snapshot.eq.bands]
      : snapshot.eq.bands
    : null;

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">Overview</h1>
      </header>

      <section className="hero-card hud rise" aria-label="Headphone status">
        <div className="hero-main">
        <div className={`hero-stage ${connected ? "" : "is-dimmed"}`}>
          <BatteryRing
            level={connected && level !== null ? level : null}
            charging={snapshot.battery?.charging}
            low={lowBattery}
            size={192}
          >
            <div className="hero-stage-inner">
              <div className="stage-glow" />
              {webglUnavailable ? (
                <HeadphonesFallback
                  finish="black"
                  level={snapshot.battery?.level ?? null}
                  charging={snapshot.battery?.charging}
                  lowThreshold={lowBatteryThreshold}
                  dimmed={!connected}
                />
              ) : (
                <Headphones3D
                  finish="black"
                  play={false}
                  fixedYaw={0.62}
                  className="hero-stage-canvas"
                  onUnavailable={() => setWebglUnavailable(true)}
                />
              )}
            </div>
            {connected && level !== null && (
              <div className="gauge-center">
                <span className="gauge-value">
                  {level}
                  <small>%</small>
                </span>
              </div>
            )}
          </BatteryRing>
        </div>

        <div className="hero-details">
          <div className="hero-title-row">
            <h2 className="hero-title">WH-1000XM4</h2>
            {isRenamed && <span className="hint">{snapshot.deviceName}</span>}
          </div>

          <div className="hero-meta">
            <span
              className={`live-dot ${
                badge.tone === "connected"
                  ? "is-live"
                  : badge.tone === "warning"
                    ? "is-warn"
                    : ""
              }`}
            />
            <span className="hero-status">{badge.text}</span>
          </div>

          {connected && snapshot.battery && snapshot.battery.charging && (
            <span className="hero-charging">Charging</span>
          )}

          {confirmPowerOff ? (
            <ConfirmInline
              title="Power off WH-1000XM4?"
              hint="Turn them on again using the power button."
              confirmLabel="Power off"
              confirmVariant="danger"
              onCancel={() => setConfirmPowerOff(false)}
              onConfirm={() => {
                setConfirmPowerOff(false);
                void backend.powerOff();
              }}
            />
          ) : (
            <div className="hero-actions">
              {snapshot.phase === "disconnected" && (
                <Button
                  variant="accent"
                  busy={snapshot.pending === "connecting_audio"}
                  onClick={() => void backend.connect()}
                >
                  Connect
                </Button>
              )}
              {snapshot.phase === "bluetooth_off" && (
                <>
                  <Button
                    variant="accent"
                    busy={radioBusy}
                    onClick={() => {
                      setRadioBusy(true);
                      void backend
                        .setBluetoothRadio(true)
                        .finally(() => setRadioBusy(false));
                    }}
                  >
                    Turn Bluetooth on
                  </Button>
                  <Button onClick={() => void backend.openWindowsSettings("bluetooth")}>
                    Open Bluetooth settings
                  </Button>
                </>
              )}
              {snapshot.phase === "no_device" && (
                <Button
                  variant="accent"
                  onClick={() => void backend.openWindowsSettings("bluetooth")}
                >
                  Pair in Windows Settings
                </Button>
              )}
              {connected && (
                <>
                  <Button
                    busy={snapshot.pending === "disconnecting"}
                    onClick={() => void backend.disconnect()}
                  >
                    Disconnect
                  </Button>
                  {snapshot.canPowerOff && (
                    <Button
                      variant="danger"
                      onClick={() => setConfirmPowerOff(true)}
                    >
                      <Glyph name="power" />
                      Power off
                    </Button>
                  )}
                </>
              )}
            </div>
          )}
        </div>
        </div>

        <div className="telemetry">
          <div className="telemetry-cell">
            <span className="eyebrow">Battery</span>
            <span className="telemetry-value">{connected && level !== null ? `${level}%` : "--"}</span>
          </div>
          <div className="telemetry-cell">
            <span className="eyebrow">Codec</span>
            <span className={`telemetry-value ${snapshot.codec ? "is-copper" : ""}`}>{snapshot.codec ?? "--"}</span>
          </div>
          <div className="telemetry-cell">
            <span className="eyebrow">Firmware</span>
            <span className="telemetry-value">{snapshot.firmware ?? "--"}</span>
          </div>
          <div className="telemetry-cell">
            <span className="eyebrow">Links</span>
            <span className="telemetry-value">
              {connected && snapshot.devices ? `${activeDevices} / ${Math.max(activeDevices, 2)}` : "--"}
            </span>
          </div>
          <div className="telemetry-cell">
            <span className="eyebrow">Control</span>
            <span className="telemetry-value">{connected ? (snapshot.controlActive ? "Active" : "Shared") : "--"}</span>
          </div>
        </div>
      </section>

      {snapshot.notice && snapshot.pending !== "connecting_audio" && (
        <NoticeBanner
          variant="caution"
          message={snapshot.notice}
          actionLabel={!snapshot.controlActive && connected ? "Retry" : undefined}
          onAction={
            !snapshot.controlActive && connected
              ? () => void backend.retryControlLink()
              : undefined
          }
        />
      )}

      {connected && snapshot.noise && snapshot.noiseModes.length > 0 && (
        <section className="section-group" aria-label="Noise control">
          <div className="section-header">
            <h2 className="section-title">Noise control</h2>
          </div>
          <div className="surface-card">
            <NoiseTilesControl snapshot={snapshot} tileLabels={NOISE_LABEL} />
          </div>
        </section>
      )}

      {connected && eqName && snapshot.eq && (
        <section className="section-group" aria-label="Equalizer">
          <SettingCard
            title="Equalizer"
            hint={`Active preset: ${eqName}`}
            trailingIcon="chevronRight"
            onClick={() => onNavigate("sound")}
          >
            {eqCurveValues && (
              <div className="eq-mini" aria-hidden="true">
                <EqCurve values={eqCurveValues} range={snapshot.eq.range} />
              </div>
            )}
          </SettingCard>
        </section>
      )}
    </>
  );
}
