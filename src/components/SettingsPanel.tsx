import { Section, Toggle } from "./Ui";

interface SettingsPanelProps {
  syncLockScreen: boolean;
  localMode: boolean;
  autoUpdate: boolean;
  autoStart: boolean;
  onSyncLockScreen: (value: boolean) => void;
  onAutoUpdate: (value: boolean) => void;
  onAutoStart: (value: boolean) => void;
}

export default function SettingsPanel({
  syncLockScreen,
  localMode,
  autoUpdate,
  autoStart,
  onSyncLockScreen,
  onAutoUpdate,
  onAutoStart,
}: SettingsPanelProps) {
  return (
    <Section>
      {!localMode && <Toggle checked={syncLockScreen} label="同时设置锁屏背景" onChange={onSyncLockScreen} />}
      <Toggle checked={autoUpdate} label="每日自动更新锁屏" onChange={onAutoUpdate} />
      <Toggle checked={autoStart} label="开机自启" onChange={onAutoStart} />
    </Section>
  );
}
