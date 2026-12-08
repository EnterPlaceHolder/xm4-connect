import { useEffect, useRef, useState } from "react";
import { backend } from "../backend";
import { Button, IconButton } from "../components/Button";
import { Glyph } from "../components/Icons";
import { BatteryRing } from "../components/BatteryRing";
import { useCountUp } from "../hooks/useCountUp";
import { Headphones3D } from "../three/Headphones3D";
import { HeadphonesFallback } from "../three/HeadphonesFallback";
import type { Battery, PairingOffer, Snapshot } from "../types";

const AUTO_DISMISS_MS = 7000;
const HOVER_DISMISS_MS = 1200;
const LEAVE_FADE_MS = 160;

function noisePhrase(snapshot: Snapshot): string {
  switch (snapshot.noise?.mode) {
    case "noise_cancelling":
      return "Noise cancelling is on";
    case "wind":
      return "Wind noise reduction is on";
    case "ambient":
      return "Ambient sound is on";
    case "off":
      return "Noise control is off";
    default:
      return snapshot.codec ? `Connected · ${snapshot.codec}` : "Connected";
  }
}

export function ConnectCard({
  mode,
  snapshot,
  lowBatteryThreshold,
  preview,
  pairing,
  visible,
}: {
  mode: "card" | "pair";
  snapshot: Snapshot;
  lowBatteryThreshold: number;
  preview: boolean;
  pairing: PairingOffer | null;
  visible: boolean;
}) {
  const [webglUnavailable, setWebglUnavailable] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const timerRef = useRef<number | null>(null);
  const hoveredRef = useRef(false);

  const isPair = mode === "pair";
  const sampleBattery: Battery = snapshot.battery ?? { level: 80, charging: false };
  const activeBattery = preview && !snapshot.battery ? sampleBattery : snapshot.battery;
  const displayedLevel = useCountUp(activeBattery?.level ?? 0, visible && !isPair, 160, 460);

  const dismissNow = () => {
    if (leaving) return;
    setLeaving(true);
    window.setTimeout(() => {
      if (isPair) {
        void backend.declinePairing();
      }
      void backend.dismiss();
    }, LEAVE_FADE_MS);
  };

  useEffect(() => {
    setLeaving(false);
  }, [mode, visible]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        dismissNow();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isPair, leaving]);

  useEffect(() => {
    if (isPair || !visible) return;
    const arm = (delay: number) => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
      timerRef.current = window.setTimeout(() => {
        if (!hoveredRef.current) dismissNow();
      }, delay);
    };
    arm(AUTO_DISMISS_MS);
    return () => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
  }, [isPair, visible]);

  const headsetName = isPair
    ? pairing?.name ?? "WH-1000XM4"
    : snapshot.deviceName ?? "WH-1000XM4";

  const pairStatus = (() => {
    if (!pairing) return "Not paired with this PC";
    if (pairing.stage === "working") return pairing.message ?? "Connecting Bluetooth…";
    if (pairing.stage === "failed") {
      return pairing.message ?? "Make sure your WH-1000XM4 is still in pairing mode.";
    }
    return "Not paired with this PC";
  })();

  return (
    <div
      className={`connect-card ${isPair ? "is-pair" : ""} ${leaving ? "is-leaving" : ""}`.trim()}
      onClick={() => {
        if (!isPair) void backend.openPanel();
      }}
      onPointerEnter={() => {
        hoveredRef.current = true;
        if (timerRef.current !== null) {
          window.clearTimeout(timerRef.current);
          timerRef.current = null;
        }
      }}
      onPointerLeave={() => {
        hoveredRef.current = false;
        if (!isPair && visible) {
          timerRef.current = window.setTimeout(() => {
            if (!hoveredRef.current) dismissNow();
          }, HOVER_DISMISS_MS);
        }
      }}
    >
      <IconButton
        glyph="close"
        label={isPair ? "Decline pairing" : "Dismiss"}
        className="connect-card-close"
        onClick={dismissNow}
      />

      <span className="eyebrow connect-card-eyebrow">{isPair ? "New device" : "Connected"}</span>
      <h1 className="connect-card-title">{headsetName}</h1>

      {isPair ? <p className="connect-card-subtitle">{pairStatus}</p> : null}

      <div className="stage-wrap">
        <BatteryRing
          level={isPair || !activeBattery ? null : displayedLevel}
          charging={activeBattery?.charging}
          low={!!activeBattery && activeBattery.level <= lowBatteryThreshold}
          size={208}
        >
          <div className="stage-glow" />
          <div className="stage-ringed">
            {webglUnavailable ? (
              <HeadphonesFallback
                finish="black"
                level={null}
                charging={activeBattery?.charging}
                lowThreshold={lowBatteryThreshold}
                entrance={!isPair && visible}
              />
            ) : (
              <Headphones3D
                finish="black"
                play={visible}
                className="stage-canvas is-ringed"
                onUnavailable={() => setWebglUnavailable(true)}
              />
            )}
          </div>
          {!isPair && activeBattery && (
            <div className="gauge-center">
              <span className="gauge-value">
                {displayedLevel}
                <small>%</small>
              </span>
            </div>
          )}
        </BatteryRing>
      </div>

      {isPair ? (
        <div className="connect-card-actions" onClick={(e) => e.stopPropagation()}>
          <Button
            variant="accent"
            busy={pairing?.stage === "working"}
            label={pairing?.stage === "working" ? "Pairing" : undefined}
            onClick={() => void backend.pairNow()}
          >
            {pairing?.stage === "failed" ? "Try again" : pairing?.stage === "working" ? "" : "Pair"}
          </Button>
          <Button variant="subtle" onClick={dismissNow}>
            Not now
          </Button>
        </div>
      ) : (
        <>
          {activeBattery && activeBattery.charging && (
            <span className="eyebrow hero-charging">Charging</span>
          )}
          <div className="connect-card-status">
            <Glyph name="bluetooth" />
            <span>{preview && !snapshot.noise ? "Noise cancelling is on" : noisePhrase(snapshot)}</span>
          </div>
        </>
      )}
    </div>
  );
}
