import { Button } from "./Button";
import { Glyph } from "./Icons";

export function NoticeBanner(props: {
  variant?: "info" | "caution" | "error";
  message: string;
  actionLabel?: string;
  onAction?: () => void;
}) {
  const variant = props.variant ?? "info";
  const icon = variant === "info" ? "info" : "warning";
  return (
    <div
      className={`notice-banner notice-${variant}`}
      role={variant === "error" ? "alert" : "status"}
    >
      <div className="notice-lead">
        <Glyph name={icon} className="notice-icon" />
        <span>{props.message}</span>
      </div>
      {props.actionLabel && props.onAction && (
        <Button onClick={props.onAction}>{props.actionLabel}</Button>
      )}
    </div>
  );
}
