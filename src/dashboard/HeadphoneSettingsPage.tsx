import { useEffect, useState } from "react";
import { backend } from "../backend";
import { Button } from "../components/Button";
import { ConfirmInline } from "../components/ConfirmInline";
import { NoticeBanner } from "../components/NoticeBanner";
import { SegmentedControl } from "../components/SegmentedControl";
import { Select } from "../components/Select";
import { SettingCard, SettingGroup } from "../components/SettingCard";
import { Toggle } from "../components/Toggle";
import {
  AUTO_POWER_OFF_LABEL,
  SWITCH_INFO,
  assignmentLabel,
  jobLabel,
  type ConnectionMode,
  type PairedDevice,
  type Snapshot,
  type SpeakSensitivity,
  type SpeakTimeout,
  type SwitchId,
} from "../types";

function deviceStatusLine(device: PairedDevice): string {
  const parts: string[] = [];
  if (device.connected) {
    parts.push("Connected");
    if (device.playback) parts.push("Active playback");
  } else {
    parts.push("Paired");
  }
  parts.push(device.mac);
  return parts.join(" · ");
}

export function HeadphoneSettingsPage({ snapshot }: { snapshot: Snapshot }) {
  const [confirmUnpair, setConfirmUnpair] = useState<string | null>(null);
  const connected = snapshot.phase === "connected";
  const findSwitch = (id: SwitchId) => snapshot.switches.find((s) => s.id === id);

  useEffect(() => {
    if (!connected) setConfirmUnpair(null);
  }, [connected]);

  const touchPanel = findSwitch("touch_panel");
  const speakToChat = findSwitch("speak_to_chat");
  const stcConfig = snapshot.speakToChatConfig;
  const stcEnabled = speakToChat?.on ?? false;

  const generalAudioSwitches = (
    ["upscaling", "pause_when_removed", "sidetone"] as SwitchId[]
  )
    .map((id) => findSwitch(id))
    .filter((item): item is NonNullable<typeof item> => item !== undefined);

  const connectionSwitches = (["multipoint", "voice_guidance"] as SwitchId[])
    .map((id) => findSwitch(id))
    .filter((item): item is NonNullable<typeof item> => item !== undefined);

  const deviceMgmt = snapshot.devices;
  const connectedCount = deviceMgmt
    ? deviceMgmt.devices.filter((d) => d.connected).length
    : 0;
  const sortedDevices = deviceMgmt
    ? [...deviceMgmt.devices].sort(
        (a, b) => Number(b.connected) - Number(a.connected) || Number(b.playback) - Number(a.playback),
      )
    : [];
  const unpairTarget = sortedDevices.find((d) => d.mac === confirmUnpair) ?? null;

  const hasControlsSection =
    snapshot.assignments.length > 0 || touchPanel !== undefined;
  const hasPowerSection =
    snapshot.connectionMode !== null ||
    connectionSwitches.length > 0 ||
    (snapshot.autoPowerOff !== null && snapshot.autoPowerOffOptions.length > 0);

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">Headphone Settings</h1>
      </header>

      {snapshot.notice && (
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

      {!connected && (
        <NoticeBanner
          variant="info"
          message="Connect your WH-1000XM4 to change headphone settings."
          actionLabel={snapshot.phase === "disconnected" ? "Connect" : undefined}
          onAction={
            snapshot.phase === "disconnected" ? () => void backend.connect() : undefined
          }
        />
      )}

      {connected && hasControlsSection && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Controls &amp; buttons</h2>
          </div>
          <SettingGroup>
            {snapshot.assignments.map((assignment) => (
              <SettingCard
                key={assignment.key}
                title={assignmentLabel(assignment)}
                hint="Choose what pressing this physical button activates"
              >
                <Select
                  label={assignmentLabel(assignment)}
                  value={assignment.function}
                  options={assignment.options.map((opt) => ({
                    value: opt,
                    label: jobLabel(opt),
                  }))}
                  onChange={(job) => void backend.setAssignment(assignment.key, job)}
                />
              </SettingCard>
            ))}

            {touchPanel && (
              <SettingCard
                title={SWITCH_INFO.touch_panel.label}
                hint={SWITCH_INFO.touch_panel.hint}
              >
                <Toggle
                  compact
                  label={SWITCH_INFO.touch_panel.label}
                  checked={touchPanel.on}
                  onChange={(on) => void backend.setSwitch("touch_panel", on)}
                />
              </SettingCard>
            )}
          </SettingGroup>
        </section>
      )}

      {connected && (generalAudioSwitches.length > 0 || speakToChat || stcConfig) && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Audio &amp; smart features</h2>
          </div>

          {generalAudioSwitches.length > 0 && (
            <SettingGroup>
              {generalAudioSwitches.map((sw) => {
                const info = SWITCH_INFO[sw.id];
                return (
                  <SettingCard key={sw.id} title={info.label} hint={info.hint}>
                    <Toggle
                      compact
                      label={info.label}
                      checked={sw.on}
                      onChange={(on) => void backend.setSwitch(sw.id, on)}
                    />
                  </SettingCard>
                );
              })}
            </SettingGroup>
          )}

          {(speakToChat || stcConfig) && (
            <SettingGroup>
              {speakToChat && (
                <SettingCard
                  title={SWITCH_INFO.speak_to_chat.label}
                  hint={SWITCH_INFO.speak_to_chat.hint}
                >
                  <Toggle
                    compact
                    label={SWITCH_INFO.speak_to_chat.label}
                    checked={speakToChat.on}
                    onChange={(on) => void backend.setSwitch("speak_to_chat", on)}
                  />
                </SettingCard>
              )}

              {stcConfig && (
                <>
                  <SettingCard
                    disabled={!stcEnabled}
                    title="Speak-to-Chat sensitivity"
                    hint="How easily your voice triggers Speak-to-Chat"
                  >
                    <SegmentedControl<SpeakSensitivity>
                      label="Speak-to-Chat sensitivity"
                      disabled={!stcEnabled}
                      value={stcConfig.sensitivity}
                      options={[
                        { value: "auto", label: "Auto" },
                        { value: "high", label: "High" },
                        { value: "low", label: "Low" },
                      ]}
                      onChange={(sensitivity) =>
                        void backend.setSpeakToChatConfig({ ...stcConfig, sensitivity })
                      }
                    />
                  </SettingCard>

                  <SettingCard
                    disabled={!stcEnabled}
                    title="Speak-to-Chat duration"
                    hint="How long playback stays paused after you stop speaking"
                  >
                    <Select<SpeakTimeout>
                      label="Speak-to-Chat duration"
                      disabled={!stcEnabled}
                      value={stcConfig.timeout}
                      options={[
                        { value: "short", label: "Short (15s)" },
                        { value: "standard", label: "Standard (30s)" },
                        { value: "long", label: "Long (60s)" },
                        { value: "off", label: "Don't close automatically" },
                      ]}
                      onChange={(timeout) =>
                        void backend.setSpeakToChatConfig({ ...stcConfig, timeout })
                      }
                    />
                  </SettingCard>
                </>
              )}
            </SettingGroup>
          )}
        </section>
      )}

      {connected && hasPowerSection && (
        <section className="section-group">
          <div className="section-header">
            <h2 className="section-title">Connections &amp; power</h2>
          </div>

          <SettingGroup>
            {snapshot.connectionMode !== null && (
              <SettingCard
                title="Bluetooth connection quality"
                hint="Sound quality enables AAC/LDAC; Stable connection forces SBC"
              >
                <SegmentedControl<ConnectionMode>
                  label="Bluetooth connection quality"
                  value={snapshot.connectionMode}
                  options={[
                    { value: "sound_quality", label: "Sound quality" },
                    { value: "stable_connection", label: "Stable connection" },
                  ]}
                  onChange={(mode) => void backend.setConnectionMode(mode)}
                />
              </SettingCard>
            )}

            {connectionSwitches.map((sw) => {
              const info = SWITCH_INFO[sw.id];
              const disabled = sw.id === "multipoint" && !snapshot.multipointAvailable;
              const hint =
                sw.id === "multipoint" && disabled
                  ? "Unavailable in the current Bluetooth mode"
                  : info.hint;
              return (
                <SettingCard key={sw.id} title={info.label} hint={hint} disabled={disabled}>
                  <Toggle
                    compact
                    label={info.label}
                    disabled={disabled}
                    checked={sw.on}
                    onChange={(on) => void backend.setSwitch(sw.id, on)}
                  />
                </SettingCard>
              );
            })}

            {snapshot.autoPowerOff !== null &&
              snapshot.autoPowerOffOptions.length > 0 && (
                <SettingCard
                  title="Automatic power-off"
                  hint="Powers headphones down automatically when idle or removed"
                >
                  <Select
                    label="Automatic power-off"
                    value={snapshot.autoPowerOff}
                    options={snapshot.autoPowerOffOptions.map((opt) => ({
                      value: opt,
                      label: AUTO_POWER_OFF_LABEL[opt] ?? `Option ${opt}`,
                    }))}
                    onChange={(choice) => void backend.setAutoPowerOff(choice)}
                  />
                </SettingCard>
              )}
          </SettingGroup>
        </section>
      )}

      {connected && deviceMgmt && (
        <section className="section-group" aria-label="Registered devices">
          <div className="section-header">
            <h2 className="section-title">Registered devices</h2>
            <span className="hint tabular">
              {connectedCount} of {deviceMgmt.maxConnected || 2} connected ·{" "}
              {deviceMgmt.devices.length} of {deviceMgmt.maxPaired || 8} paired
            </span>
          </div>

          <SettingGroup>
            <SettingCard
              title="Pair another device"
              hint={
                deviceMgmt.pairingMode
                  ? "Pairing mode is active — select WH-1000XM4 on your other device"
                  : "Makes WH-1000XM4 discoverable so you can pair a second phone, tablet, or PC"
              }
            >
              {deviceMgmt.pairingMode && <span className="ring" aria-hidden="true" />}
              <Button
                variant={deviceMgmt.pairingMode ? "subtle" : undefined}
                onClick={() => void backend.setPairingMode(!deviceMgmt.pairingMode)}
              >
                {deviceMgmt.pairingMode ? "Stop pairing" : "Pair device"}
              </Button>
            </SettingCard>

            {sortedDevices.map((device) => (
              <SettingCard
                key={device.mac}
                title={device.name || device.mac}
                hint={deviceStatusLine(device)}
              >
                <div className="device-actions">
                  {device.connected && (
                    <span className={`chip ${device.playback ? "is-accent" : ""}`}>
                      {device.playback ? "Active" : "Linked"}
                    </span>
                  )}
                  <Button
                    disabled={deviceMgmt.busy}
                    onClick={() =>
                      void backend.setDeviceAction(
                        device.connected ? "disconnect" : "connect",
                        device.mac,
                      )
                    }
                  >
                    {device.connected ? "Disconnect" : "Connect"}
                  </Button>
                  <Button
                    variant="danger"
                    disabled={deviceMgmt.busy}
                    onClick={() => setConfirmUnpair(device.mac)}
                  >
                    Remove
                  </Button>
                </div>
              </SettingCard>
            ))}
          </SettingGroup>

          {unpairTarget && (
            <ConfirmInline
              title={`Remove ${unpairTarget.name || unpairTarget.mac}?`}
              hint="Deletes this pairing from your WH-1000XM4. You will need to pair that device again to reconnect."
              confirmLabel="Remove"
              confirmVariant="danger"
              onCancel={() => setConfirmUnpair(null)}
              onConfirm={() => {
                const mac = unpairTarget.mac;
                setConfirmUnpair(null);
                void backend.setDeviceAction("unpair", mac);
              }}
            />
          )}
        </section>
      )}
    </>
  );
}
