import { useState } from "react";
import { backend } from "../backend";
import { Button } from "../components/Button";
import { NoticeBanner } from "../components/NoticeBanner";
import { SegmentedControl } from "../components/SegmentedControl";
import { SettingCard, SettingGroup } from "../components/SettingCard";
import { Toggle } from "../components/Toggle";
import type { Settings, SettingsView } from "../types";

export function AppSettingsPage({
  settings,
  onSaveSettings,
}: {
  settings: SettingsView;
  onSaveSettings: (patch: Partial<Settings>) => void;
}) {
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const [startupError, setStartupError] = useState<string | null>(null);

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">App Settings</h1>
      </header>

      <section className="section-group" aria-label="Startup and battery alerts">
        <div className="section-header">
          <h2 className="section-title">Startup &amp; alerts</h2>
        </div>

        <SettingGroup>
          <SettingCard
            title="Start with Windows"
            hint="Launches quietly in the system tray at sign-in"
          >
            <Toggle
              compact
              label="Start with Windows"
              checked={settings.startWithWindows}
              onChange={(enabled) => {
                setStartupError(null);
                void backend.setStartWithWindows(enabled).catch((err) => {
                  setStartupError(String(err));
                });
              }}
            />
          </SettingCard>

          <SettingCard
            title="Low battery alert"
            hint="Show a notification when WH-1000XM4 battery drops to threshold"
          >
            <Toggle
              compact
              label="Low battery alert"
              checked={settings.lowBatteryAlert}
              onChange={(lowBatteryAlert) => onSaveSettings({ lowBatteryAlert })}
            />
          </SettingCard>

          <SettingCard
            disabled={!settings.lowBatteryAlert}
            title="Alert threshold"
            hint="Battery percentage at which the low battery alert triggers"
          >
            <SegmentedControl
              label="Alert threshold"
              disabled={!settings.lowBatteryAlert}
              value={String(settings.lowBatteryThreshold)}
              options={[
                { value: "10", label: "10%" },
                { value: "15", label: "15%" },
                { value: "20", label: "20%" },
                { value: "30", label: "30%" },
              ]}
              onChange={(val) => onSaveSettings({ lowBatteryThreshold: Number(val) })}
            />
          </SettingCard>
        </SettingGroup>

        {startupError && (
          <NoticeBanner
            variant="caution"
            message={startupError}
            actionLabel="Startup apps"
            onAction={() => void backend.openWindowsSettings("startup")}
          />
        )}
      </section>

      <section className="section-group" aria-label="Connect card and shortcuts">
        <div className="section-header">
          <h2 className="section-title">Connect card &amp; shortcuts</h2>
        </div>

        <SettingGroup>
          <SettingCard
            title="Show connect card"
            hint="Slides up with battery and noise mode whenever your WH-1000XM4 connects"
          >
            <Button onClick={() => void backend.previewCard()}>Preview</Button>
            <Toggle
              compact
              label="Show connect card"
              checked={settings.showConnectCard}
              onChange={(showConnectCard) => onSaveSettings({ showConnectCard })}
            />
          </SettingCard>

          <SettingCard
            title="Share control with other devices"
            hint="Releases the background control link when XM4 Connect windows are closed so Sound Connect on your phone or iPad can connect"
          >
            <Toggle
              compact
              label="Share control with other devices"
              checked={settings.releaseWhenIdle}
              onChange={(releaseWhenIdle) => onSaveSettings({ releaseWhenIdle })}
            />
          </SettingCard>

          <SettingCard
            title="Offer to pair nearby WH-1000XM4"
            hint="Shows a pairing card when an unpaired WH-1000XM4 is in pairing mode; pauses once paired"
          >
            <Toggle
              compact
              label="Offer to pair nearby WH-1000XM4"
              checked={settings.offerPairing}
              onChange={(offerPairing) => onSaveSettings({ offerPairing })}
            />
          </SettingCard>

          <SettingCard
            title="Toggle noise mode with Ctrl+Alt+A"
            hint="Switches between Noise Cancelling and Ambient Sound from any app"
          >
            <Toggle
              compact
              label="Toggle noise mode with Ctrl+Alt+A"
              checked={settings.noiseShortcut}
              onChange={(enabled) => {
                setShortcutError(null);
                void backend.setNoiseShortcut(enabled).catch((err) => {
                  setShortcutError(String(err));
                });
              }}
            />
          </SettingCard>
        </SettingGroup>

        {shortcutError && <NoticeBanner variant="caution" message={shortcutError} />}
      </section>

      <section className="section-group" aria-label="Application">
        <SettingGroup>
          <SettingCard
            title="Quit XM4 Connect"
            hint="Closes the tray app completely"
          >
            <Button variant="danger" onClick={() => void backend.quit()}>
              Quit
            </Button>
          </SettingCard>
        </SettingGroup>
      </section>
    </>
  );
}
