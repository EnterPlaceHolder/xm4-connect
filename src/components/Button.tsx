import type { ReactNode } from "react";
import { Glyph, type GlyphName } from "./Icons";

export type ButtonVariant = "standard" | "accent" | "subtle" | "danger";

export function Button(props: {
  children: ReactNode;
  onClick: () => void;
  variant?: ButtonVariant;
  disabled?: boolean;
  busy?: boolean;
  label?: string;
  className?: string;
}) {
  const variantClass =
    props.variant && props.variant !== "standard" ? `button-${props.variant}` : "";
  return (
    <button
      type="button"
      className={`button ${variantClass} ${props.className ?? ""}`.trim()}
      aria-label={props.label}
      disabled={props.disabled || props.busy}
      onClick={props.onClick}
    >
      {props.busy && <span className="ring" aria-hidden="true" />}
      {props.children}
    </button>
  );
}

export function IconButton(props: {
  glyph: GlyphName;
  label: string;
  onClick: () => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      className={`icon-button ${props.className ?? ""}`.trim()}
      aria-label={props.label}
      title={props.label}
      disabled={props.disabled}
      onClick={(event) => {
        event.stopPropagation();
        props.onClick();
      }}
    >
      <Glyph name={props.glyph} />
    </button>
  );
}
