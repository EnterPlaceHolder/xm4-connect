import { useEffect } from "react";
import { Button, type ButtonVariant } from "./Button";

export function ConfirmInline(props: {
  title: string;
  hint?: string;
  confirmLabel: string;
  confirmVariant?: ButtonVariant;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        props.onCancel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props]);

  return (
    <div className="confirm-inline" role="alertdialog" aria-label={props.title}>
      <div className="setting-card-text">
        <span className="setting-card-title">{props.title}</span>
        {props.hint && <span className="hint">{props.hint}</span>}
      </div>
      <div className="confirm-inline-actions">
        <Button onClick={props.onCancel}>Cancel</Button>
        <Button variant={props.confirmVariant ?? "danger"} onClick={props.onConfirm}>
          {props.confirmLabel}
        </Button>
      </div>
    </div>
  );
}
