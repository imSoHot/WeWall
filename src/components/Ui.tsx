import type { ReactNode } from "react";

interface SectionProps {
  title?: string;
  hint?: string;
  children: ReactNode;
}

export function Section({ title, hint, children }: SectionProps) {
  return (
    <section className="shrink-0 rounded-lg border border-neutral-200 bg-white p-3 shadow-sm dark:border-neutral-800 dark:bg-neutral-900/60 dark:shadow-none">
      {title && <div className="mb-2 flex items-baseline justify-between gap-2">
        <h2 className="text-[13px] font-medium text-neutral-800 dark:text-neutral-200">{title}</h2>
        {hint ? <span className="text-[11px] text-neutral-400 dark:text-neutral-500">{hint}</span> : null}
      </div>}
      <div className="space-y-2">{children}</div>
    </section>
  );
}

interface ToggleProps {
  checked: boolean;
  label: string;
  description?: string;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}

export function Toggle({ checked, label, description, disabled, onChange }: ToggleProps) {
  return (
    <label
      className={`flex cursor-pointer items-start gap-3 ${disabled ? "cursor-not-allowed opacity-50" : ""}`}
    >
      <input
        type="checkbox"
        className="mt-0.5 h-4 w-4 shrink-0 accent-sky-500"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <span className="min-w-0">
        <span className="block text-[13px] leading-[18px] text-neutral-700 dark:text-neutral-200">{label}</span>
        {description ? (
          <span className="block text-[11px] leading-4 text-neutral-500">{description}</span>
        ) : null}
      </span>
    </label>
  );
}
