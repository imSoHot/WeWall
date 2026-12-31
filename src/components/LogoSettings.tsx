import type { LogoConfig } from "../types";
import { Section, Toggle } from "./Ui";

const widths = [
  { name: "小", percent: 20 },
  { name: "中", percent: 30 },
  { name: "大", percent: 40 },
];

interface LogoSettingsProps {
  logo: LogoConfig;
  busy: boolean;
  onPatch: (patch: Partial<LogoConfig>) => void;
  onPick: () => void;
  onReset?: () => void;
}

export default function LogoSettings({ logo, busy, onPatch, onPick, onReset }: LogoSettingsProps) {
  return (
    <Section>
      <Toggle checked={logo.enabled} label="启用 LOGO 水印" onChange={(enabled) => onPatch({ enabled })} />
      <div className="grid grid-cols-2 gap-2">
        <button type="button" className="btn" onClick={onPick} disabled={busy}>选择 LOGO</button>
        <button type="button" className="btn" onClick={onReset} disabled={busy || !onReset}>{onReset ? "重置位置" : "自动定位"}</button>
      </div>
      <fieldset>
        <legend className="mb-1.5 text-xs">LOGO 宽度</legend>
        <div className="grid grid-cols-3 gap-1.5">
          {widths.map(({ name, percent }) => {
            const width = percent / 100;
            return (
              <button
                key={percent}
                type="button"
                className="btn whitespace-nowrap px-1 aria-pressed:border-sky-400 aria-pressed:bg-sky-50 aria-pressed:text-sky-800 dark:aria-pressed:bg-sky-950 dark:aria-pressed:text-sky-200"
                aria-pressed={logo.width_ratio === width}
                disabled={busy || !logo.enabled}
                onClick={() => onPatch({ width_ratio: width })}
              >
                {name}
              </button>
            );
          })}
        </div>
      </fieldset>
    </Section>
  );
}
