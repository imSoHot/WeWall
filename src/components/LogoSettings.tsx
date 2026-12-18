import { MAX_LOGO_WIDTH, MIN_LOGO_WIDTH } from "../constants";
import type { LogoConfig } from "../types";
import { Section, Toggle } from "./Ui";

interface LogoSettingsProps {
  logo: LogoConfig;
  logoDataUrl: string | null;
  busy: boolean;
  onPatch: (patch: Partial<LogoConfig>) => void;
  onPick: () => void;
  onReset: () => void;
}

export default function LogoSettings({
  logo,
  logoDataUrl,
  busy,
  onPatch,
  onPick,
  onReset,
}: LogoSettingsProps) {
  return (
    <Section>
      <Toggle
        checked={logo.enabled}
        label="启用 LOGO 水印"
        onChange={(value) => onPatch({ enabled: value })}
      />

      <div className="flex items-center gap-3">
        <div className="flex h-11 w-[72px] items-center justify-center overflow-hidden rounded border border-neutral-200 bg-neutral-50 dark:border-neutral-700 dark:bg-neutral-900">
          {logoDataUrl ? (
            <img src={logoDataUrl} alt="LOGO 预览" className="max-h-full max-w-full object-contain" />
          ) : (
            <span className="text-[10px] text-neutral-500 dark:text-neutral-600">未选择</span>
          )}
        </div>
        <div className="flex flex-1 flex-wrap gap-2">
          <button type="button" className="btn" onClick={onPick} disabled={busy}>
            选择 LOGO
          </button>
          <button type="button" className="btn-ghost" onClick={onReset} disabled={busy}>
            重置位置
          </button>
        </div>
      </div>

      <label className="block">
        <span className="mb-1 flex items-center justify-between text-[12px] text-neutral-700 dark:text-neutral-300">
          <span>LOGO 宽度</span>
          <span className="text-neutral-400 dark:text-neutral-500">{(logo.width_ratio * 100).toFixed(0)}%</span>
        </span>
        <input
          type="range"
          className="w-full accent-sky-500"
          min={MIN_LOGO_WIDTH * 100}
          max={MAX_LOGO_WIDTH * 100}
          step={1}
          value={Math.round(logo.width_ratio * 100)}
          disabled={busy || !logo.enabled}
          onChange={(event) => onPatch({ width_ratio: Number(event.currentTarget.value) / 100 })}
        />
      </label>

      <div className="grid grid-cols-2 gap-2 text-[11px] text-neutral-500">
        <div className="rounded border border-neutral-200 bg-neutral-50 px-2 py-1 dark:border-neutral-800 dark:bg-neutral-950">
          水平位置 <span className="text-neutral-800 dark:text-neutral-300">{(logo.x_ratio * 100).toFixed(1)}%</span>
        </div>
        <div className="rounded border border-neutral-200 bg-neutral-50 px-2 py-1 dark:border-neutral-800 dark:bg-neutral-950">
          垂直位置 <span className="text-neutral-800 dark:text-neutral-300">{(logo.y_ratio * 100).toFixed(1)}%</span>
        </div>
      </div>

      <p className="text-[11px] leading-[18px] text-neutral-500 dark:text-neutral-600">
        预览中可直接拖动 LOGO；右下角方块拖动可缩放，滚轮微调；双击回到右下角。
      </p>
    </Section>
  );
}
