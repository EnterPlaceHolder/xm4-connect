export function Toggle(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  hint?: string;
  disabled?: boolean;
  /** Inside a SettingCard row where the title is already shown on the left, displays subtle On/Off state text instead of repeating the title. */
  compact?: boolean;
}) {
  return (
    <label
      className={`toggle-row ${props.compact ? "is-compact" : ""} ${props.disabled ? "is-disabled" : ""}`.trim()}
    >
      {props.compact ? (
        <span className="toggle-state" aria-hidden="true">
          {props.checked ? "On" : "Off"}
        </span>
      ) : (
        <span className="toggle-text">
          <span>{props.label}</span>
          {props.hint && <span className="hint">{props.hint}</span>}
        </span>
      )}
      <button
        type="button"
        role="switch"
        aria-checked={props.checked}
        aria-label={props.label}
        className="toggle"
        disabled={props.disabled}
        onClick={() => props.onChange(!props.checked)}
      >
        <span className="toggle-knob" />
      </button>
    </label>
  );
}
