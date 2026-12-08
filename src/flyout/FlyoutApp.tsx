import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { backend, isTauri } from "../backend";
import { Button } from "../components/Button";
import { useAppState } from "../hooks/useAppState";
import { prepareHeadphones3D } from "../three/Headphones3D";
import type { PairingOffer, ShowRequest } from "../types";
import { ConnectCard } from "./ConnectCard";
import { QuickPanel } from "./QuickPanel";

const PREPARE_TIMEOUT_MS = 4000;

export function FlyoutApp() {
  const { snapshot, settings, saveSettings } = useAppState();
  const [request, setRequest] = useState<ShowRequest | null>(null);
  const [pairing, setPairing] = useState<PairingOffer | null>(null);
  const [shownNonce, setShownNonce] = useState<number | null>(null);
  const [visible, setVisible] = useState(false);
  const surfaceRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void prepareHeadphones3D("black");
  }, []);

  useEffect(() => {
    let active = true;
    const unShow = backend.onShow((next) => {
      if (active) setRequest(next);
    });
    const unHidden = backend.onHidden(() => {
      if (active) setVisible(false);
    });
    const unPairing = backend.onPairing((offer) => {
      if (active) setPairing(offer);
    });
    void backend.getPairing().then((offer) => {
      if (active) setPairing(offer);
    });
    void backend.ready();
    return () => {
      active = false;
      void unShow.then((fn) => fn());
      void unHidden.then((fn) => fn());
      void unPairing.then((fn) => fn());
    };
  }, []);

  useLayoutEffect(() => {
    if (!request) return;
    let cancelled = false;

    const showNow = async () => {
      if (request.mode === "card" || request.mode === "pair") {
        const warmup = prepareHeadphones3D("black");
        const timeout = new Promise((resolve) => window.setTimeout(resolve, PREPARE_TIMEOUT_MS));
        await Promise.race([warmup, timeout]);
      }
      if (cancelled) return;
      const surface = surfaceRef.current;
      if (!surface) return;
      const height = Math.ceil(surface.getBoundingClientRect().height);
      const accepted = await backend.present(request.mode, request.nonce, height);
      if (!cancelled && accepted) {
        setShownNonce(request.nonce);
        setVisible(true);
      }
    };

    void showNow();
    return () => {
      cancelled = true;
    };
  }, [request]);

  useEffect(() => {
    if (!visible || !surfaceRef.current) return;
    const el = surfaceRef.current;
    const observer = new ResizeObserver(() => {
      const height = Math.ceil(el.getBoundingClientRect().height);
      if (height > 0) {
        void backend.resize(height);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [visible, request?.mode]);

  const mode = request?.mode ?? "panel";

  return (
    <div className={`flyout-shell ${isTauri ? "" : "is-browser"}`.trim()}>
      <div ref={surfaceRef} className="flyout-frame" data-nonce={shownNonce ?? undefined}>
        {mode === "panel" ? (
          <QuickPanel
            snapshot={snapshot}
            settings={settings}
            onSaveSettings={saveSettings}
          />
        ) : (
          <ConnectCard
            mode={mode}
            snapshot={snapshot}
            lowBatteryThreshold={settings.lowBatteryThreshold}
            preview={request?.preview ?? false}
            pairing={pairing}
            visible={visible}
          />
        )}
      </div>

      {backend.sim && (
        <div className="sim-bar" role="toolbar" aria-label="Simulator controls">
          <Button onClick={() => backend.sim!.showPanel()}>Quick Panel</Button>
          <Button onClick={() => backend.sim!.showCard()}>Connect Card</Button>
          <Button onClick={() => backend.sim!.offerPairing("offered")}>Pairing Offered</Button>
          <Button onClick={() => backend.sim!.offerPairing("failed")}>Pairing Failed</Button>
          <Button onClick={() => backend.sim!.setPhase("connected")}>Connected</Button>
          <Button onClick={() => backend.sim!.setPhase("low_battery")}>Low Battery</Button>
          <Button onClick={() => backend.sim!.setPhase("charging")}>Charging</Button>
          <Button onClick={() => backend.sim!.setPhase("disconnected")}>Disconnected</Button>
          <Button onClick={() => backend.sim!.setPhase("bluetooth_off")}>BT Off</Button>
          <Button onClick={() => backend.sim!.setPhase("no_device")}>Not Paired</Button>
          <Button onClick={() => window.open("?window=dashboard", "_blank")}>Dashboard</Button>
        </div>
      )}
    </div>
  );
}
