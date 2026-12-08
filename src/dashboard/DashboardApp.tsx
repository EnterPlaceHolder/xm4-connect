import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { backend } from "../backend";
import { Glyph, type GlyphName } from "../components/Icons";
import { useAppState } from "../hooks/useAppState";
import type { DashboardPage } from "../types";
import { AppSettingsPage } from "./AppSettingsPage";
import { HeadphoneSettingsPage } from "./HeadphoneSettingsPage";
import { OverviewPage } from "./OverviewPage";
import { SoundNoisePage } from "./SoundNoisePage";

const PRIMARY_NAV: { id: DashboardPage; label: string; icon: GlyphName }[] = [
  { id: "overview", label: "Overview", icon: "home" },
  { id: "sound", label: "Sound & Noise", icon: "sound" },
  { id: "headphone", label: "Headphone Settings", icon: "sliders" },
];

function parseInitialPage(): DashboardPage {
  const raw = new URLSearchParams(location.search).get("page");
  if (raw === "overview" || raw === "sound" || raw === "headphone" || raw === "app") {
    return raw;
  }
  return "overview";
}

export function DashboardApp() {
  const { snapshot, settings, saveSettings } = useAppState();
  const [page, setPage] = useState<DashboardPage>(parseInitialPage);
  const navRef = useRef<HTMLElement | null>(null);
  const [indicator, setIndicator] = useState<{ y: number; h: number } | null>(null);
  const [indicatorReady, setIndicatorReady] = useState(false);

  useLayoutEffect(() => {
    const active = navRef.current?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!active) return;
    setIndicator({ y: active.offsetTop, h: active.offsetHeight });
    const id = requestAnimationFrame(() => setIndicatorReady(true));
    return () => cancelAnimationFrame(id);
  }, [page]);

  useEffect(() => {
    let active = true;
    const unNav = backend.onNavigate((target) => {
      if (active) setPage(target);
    });
    return () => {
      active = false;
      void unNav.then((fn) => fn());
    };
  }, []);

  const connected = snapshot.phase === "connected";
  const pillSubtitle = connected
    ? [
        snapshot.battery ? `${snapshot.battery.level}%` : null,
        snapshot.codec,
      ]
        .filter(Boolean)
        .join(" · ") || "Connected"
    : snapshot.phase === "bluetooth_off"
      ? "Bluetooth off"
      : snapshot.phase === "no_device"
        ? "Not paired"
        : "Not connected";

  return (
    <div className="dashboard-shell">
      <aside className="dashboard-sidebar" aria-label="Primary navigation">
        <div className="sidebar-pill">
          <div className="sidebar-pill-head">
            <span className={`live-dot ${connected ? "is-live" : snapshot.phase === "bluetooth_off" ? "is-warn" : ""}`} />
            <span className="sidebar-pill-name">
              {snapshot.deviceName ?? "WH-1000XM4"}
            </span>
          </div>
          <span className="sidebar-pill-sub tabular">{pillSubtitle}</span>
        </div>

        <nav className="nav-list" ref={navRef}>
          {indicator && (
            <span
              className={`nav-indicator ${indicatorReady ? "is-ready" : ""}`}
              aria-hidden="true"
              style={{ height: indicator.h, transform: `translateY(${indicator.y}px)` }}
            />
          )}
          {PRIMARY_NAV.map((item) => (
            <button
              key={item.id}
              type="button"
              className="nav-item"
              aria-current={page === item.id ? "page" : undefined}
              onClick={() => setPage(item.id)}
            >
              <Glyph name={item.icon} className="nav-item-icon" />
              <span>{item.label}</span>
            </button>
          ))}

          <div className="nav-divider" role="separator" />

          <button
            type="button"
            className="nav-item"
            aria-current={page === "app" ? "page" : undefined}
            onClick={() => setPage("app")}
          >
            <Glyph name="settings" className="nav-item-icon" />
            <span>App Settings</span>
          </button>
        </nav>
      </aside>

      <main className="dashboard-main">
        <div className="dashboard-content page-enter" key={page}>
          {page === "overview" && (
            <OverviewPage
              snapshot={snapshot}
              lowBatteryThreshold={settings.lowBatteryThreshold}
              onNavigate={setPage}
            />
          )}
          {page === "sound" && <SoundNoisePage snapshot={snapshot} />}
          {page === "headphone" && <HeadphoneSettingsPage snapshot={snapshot} />}
          {page === "app" && (
            <AppSettingsPage
              settings={settings}
              onSaveSettings={saveSettings}
            />
          )}
        </div>
      </main>
    </div>
  );
}
