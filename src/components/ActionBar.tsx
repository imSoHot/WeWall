interface ActionBarProps {
  busy: boolean;
  canSave: boolean;
  canApply: boolean;
  status: string;
  onSaveOnly: () => void;
  onApply: () => void;
}

/**
 * 主操作区：停靠在右侧栏底部（mt-auto）。
 * 常驻状态文字已移除（成功结果不再占位压缩界面），只在出现失败信息时显示一条红色错误提示。
 */
export default function ActionBar({ busy, canSave, canApply, status, onSaveOnly, onApply }: ActionBarProps) {
  const showError = /失败|错误|无法/.test(status);
  return (
    <div className="mt-auto shrink-0 border-t border-neutral-200 pt-2.5 dark:border-neutral-800">
      {showError ? (
        <p className="mb-1.5 line-clamp-2 break-all text-[12px] leading-4 text-red-600 dark:text-red-400" title={status}>
          {status}
        </p>
      ) : null}
      <div className="flex items-center gap-2">
        <button type="button" className="btn flex-1" onClick={onSaveOnly} disabled={busy || !canSave}>
          保存当前壁纸
        </button>
        <button type="button" className="btn-primary h-8 flex-1" onClick={onApply} disabled={busy || !canApply}>
          {busy ? "处理中…" : "保存并生效"}
        </button>
      </div>
    </div>
  );
}
