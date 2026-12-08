import type { ReactNode } from "react";
import { Glyph, type GlyphName } from "./Icons";

export function SettingGroup({ children }: { children: ReactNode }) {
  return <div className="setting-group">{children}</div>;
}

export function SettingCard(props: {
  icon?: GlyphName;
  title: string;
  hint?: string;
  children?: ReactNode;
  onClick?: () => void;
  trailingIcon?: GlyphName;
  disabled?: boolean;
  className?: string;
}) {
  const body = (
    <>
      <span className="setting-card-main">
        {props.icon && <Glyph name={props.icon} className="setting-card-icon" />}
        <span className="setting-card-text">
          <span className="setting-card-title">{props.title}</span>
          {props.hint && <span className="hint">{props.hint}</span>}
        </span>
      </span>
      {(props.children || props.trailingIcon) && (
        <span className="setting-card-control">
          {props.children}
          {props.trailingIcon && <Glyph name={props.trailingIcon} className="hint" />}
        </span>
      )}
    </>
  );

  const disabledClass = props.disabled ? "is-disabled" : "";

  if (props.onClick) {
    return (
      <button
        type="button"
        disabled={props.disabled}
        className={`setting-card setting-card-clickable ${disabledClass} ${props.className ?? ""}`.trim()}
        onClick={props.onClick}
      >
        {body}
      </button>
    );
  }

  return (
    <div className={`setting-card ${disabledClass} ${props.className ?? ""}`.trim()}>
      {body}
    </div>
  );
}
