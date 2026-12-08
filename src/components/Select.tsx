export interface SelectOption<T extends string | number> {
  value: T;
  label: string;
}

export function Select<T extends string | number>(props: {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  label: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <select
      className={`select ${props.className ?? ""}`.trim()}
      aria-label={props.label}
      value={String(props.value)}
      disabled={props.disabled}
      onChange={(event) => {
        const match = props.options.find((opt) => String(opt.value) === event.target.value);
        if (match) props.onChange(match.value);
      }}
    >
      {props.options.map((opt) => (
        <option key={String(opt.value)} value={String(opt.value)}>
          {opt.label}
        </option>
      ))}
    </select>
  );
}
