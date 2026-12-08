import { useCallback, useEffect, useState } from "react";
import { backend } from "../backend";
import { EMPTY_SNAPSHOT, type Accent, type Settings, type SettingsView, type Snapshot } from "../types";

const DEFAULT_SETTINGS: SettingsView = {
  schemaVersion: 1,
  showConnectCard: true,
  offerPairing: true,
  lowBatteryAlert: true,
  lowBatteryThreshold: 20,
  noiseShortcut: false,
  releaseWhenIdle: true,
  knownDeviceAddress: null,
  quickPanelExpanded: { eq: false },
  startWithWindows: false,
  demo: false,
};

function applyAccent(accent: Accent | null) {
  if (!accent) return;
  const root = document.documentElement;
  root.style.setProperty("--accent-on-light", accent.onLight);
  root.style.setProperty("--accent-on-dark", accent.onDark);
}

function applySystemTheme() {
  const root = document.documentElement;
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  root.dataset.theme = dark ? "dark" : "light";
  if (new URLSearchParams(location.search).get("window") === "dashboard") {
    void backend.syncDashboardTheme(dark);
  }
}

export function useAppState() {
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [settings, setSettings] = useState<SettingsView>(DEFAULT_SETTINGS);

  useEffect(() => {
    let active = true;
    const unsubs: Promise<() => void>[] = [];

    unsubs.push(
      backend.onState((next) => {
        if (active) setSnapshot(next);
      }),
    );
    unsubs.push(
      backend.onSettings((next) => {
        if (!active) return;
        setSettings((prev) => ({ ...prev, ...next }));
      }),
    );
    unsubs.push(
      backend.onAccent((accent) => {
        if (active) applyAccent(accent);
      }),
    );

    void Promise.all([backend.getState(), backend.getSettings(), backend.getAccent()]).then(
      ([initialState, initialSettings, accent]) => {
        if (!active) return;
        setSnapshot(initialState);
        setSettings(initialSettings);
        applyAccent(accent);
      },
    );

    return () => {
      active = false;
      for (const promise of unsubs) {
        void promise.then((unlisten) => unlisten());
      }
    };
  }, []);

  useEffect(() => {
    applySystemTheme();
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    media.addEventListener("change", applySystemTheme);
    return () => media.removeEventListener("change", applySystemTheme);
  }, []);

  const saveSettings = useCallback((patch: Partial<Settings>) => {
    setSettings((prev) => {
      const nextView: SettingsView = { ...prev, ...patch };
      const { startWithWindows: _s, demo: _d, ...persisted } = nextView;
      void backend.updateSettings(persisted);
      return nextView;
    });
  }, []);

  return {
    snapshot,
    settings,
    setSettings,
    saveSettings,
  };
}
