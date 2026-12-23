import { useEffect, useRef } from "react";
import { currentMonitor, getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { isTauriRuntime } from "../runtime";

export function useFitWindow(aspect: number, ready: boolean) {
  const header = useRef<HTMLElement>(null);
  const preview = useRef<HTMLElement>(null);
  const info = useRef<HTMLDivElement>(null);
  const controls = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const elements = [header.current, preview.current, info.current, controls.current] as const;
    const [toolbar, stage, caption, sidebar] = elements;
    if (!ready || !isTauriRuntime() || !toolbar || !stage || !caption || !sidebar) return;

    const windowHandle = getCurrentWindow();
    let disposed = false;
    let frame = 0;
    const resize = async () => {
      const style = getComputedStyle(stage);
      const imageWidth = stage.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      const previewHeight = imageWidth / aspect + caption.offsetHeight + 10
        + parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
      const preferred = toolbar.offsetHeight + Math.max(previewHeight, sidebar.offsetHeight);
      try {
        const [monitor, inner, outer, position, scale, maximized, fullscreen] = await Promise.all([
          currentMonitor(), windowHandle.innerSize(), windowHandle.outerSize(), windowHandle.outerPosition(), windowHandle.scaleFactor(),
          windowHandle.isMaximized(), windowHandle.isFullscreen(),
        ]);
        if (disposed || maximized || fullscreen || !monitor || imageWidth <= 0) return;
        const workArea = monitor.workArea;
        const top = Math.max(position.y, workArea.position.y);
        const available = (workArea.position.y + workArea.size.height - top - (outer.height - inner.height)) / scale;
        const height = Math.round(Math.max(500, Math.min(preferred, available)));
        if (Math.abs(inner.height / scale - height) >= 3) {
          await windowHandle.setSize(new LogicalSize(inner.width / scale, height));
        }
      } catch {
        // 手动调整窗口仍可使用，预览继续按当前可用空间等比显示。
      }
    };
    const schedule = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => void resize());
    };
    let lastWidth = stage.clientWidth;
    const observer = new ResizeObserver((entries) => {
      const width = stage.clientWidth;
      if (width !== lastWidth || entries.some((entry) => entry.target !== stage)) schedule();
      lastWidth = width;
    });
    observer.observe(toolbar);
    observer.observe(stage);
    observer.observe(caption);
    observer.observe(sidebar);
    schedule();
    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [aspect, ready]);

  return { header, preview, info, controls };
}
