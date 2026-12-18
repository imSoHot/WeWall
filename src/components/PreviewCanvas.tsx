import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode, SyntheticEvent } from "react";

import { MAX_LOGO_WIDTH, MIN_LOGO_WIDTH, clamp } from "../constants";
import type { LogoConfig, WallpaperItem } from "../types";

type Interaction = "idle" | "drag" | "resize";

/** 预览图与其下方信息栏（footer）之间的间距，与 footer 容器上的 mt-2.5 保持一致 */
const FOOTER_GAP = 10;

interface PreviewCanvasProps {
  item: WallpaperItem | null;
  logo: LogoConfig;
  logoDataUrl: string | null;
  disabled?: boolean;
  onLogoChange: (patch: Partial<LogoConfig>) => void;
  /** 紧贴预览图下方渲染的内容（壁纸信息等），参与尺寸计算，避免预览与信息之间出现空白 */
  footer?: ReactNode;
}

export default function PreviewCanvas({
  item,
  logo,
  logoDataUrl,
  disabled = false,
  onLogoChange,
  footer,
}: PreviewCanvasProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const footerRef = useRef<HTMLDivElement>(null);
  const [natural, setNatural] = useState({ width: 16, height: 9 });
  const [markNatural, setMarkNatural] = useState({ width: 0, height: 0 });
  const [box, setBox] = useState({ width: 0, height: 0 });
  const [interaction, setInteraction] = useState<Interaction>("idle");
  const hasFooter = footer != null;

  useLayoutEffect(() => {
    const host = hostRef.current;
    if (!host) return undefined;
    const measure = () => {
      const rect = host.getBoundingClientRect();
      // 舞台顶部对齐：先给下方信息栏留出空间，剩余高度全部给预览图，图片与信息栏紧挨着
      const footerHeight = footerRef.current?.offsetHeight ?? 0;
      const reserved = footerHeight > 0 ? footerHeight + FOOTER_GAP : 0;
      const availableHeight = rect.height - reserved;
      if (rect.width <= 0 || availableHeight <= 0) return;
      const scale = Math.min(rect.width / natural.width, availableHeight / natural.height);
      setBox({
        width: Math.round(natural.width * scale),
        height: Math.round(natural.height * scale),
      });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(host);
    if (footerRef.current) observer.observe(footerRef.current);
    return () => observer.disconnect();
  }, [natural, hasFooter]);

  const editable = Boolean(item && logo.enabled && logoDataUrl) && !disabled;

  // LOGO 中心点必须留在画面内，避免“画面溢出”（LOGO 越过图片边缘被裁切）。
  // x 方向半宽 = width_ratio / 2；
  // y 方向：LOGO 高度占画布高度的比例 = width_ratio × 画布宽高比 ÷ LOGO 图宽高比
  const markAspect =
    markNatural.width > 0 && markNatural.height > 0 ? markNatural.width / markNatural.height : 3;
  const canvasAspect =
    box.width > 0 && box.height > 0 ? box.width / box.height : natural.width / natural.height;
  const halfX = logo.width_ratio / 2;
  const halfY = (logo.width_ratio * canvasAspect) / markAspect / 2;
  const clampLogo = (x: number, y: number) => ({
    x: clamp(x, halfX, 1 - halfX),
    y: clamp(y, halfY, 1 - halfY),
  });
  const shown = clampLogo(logo.x_ratio, logo.y_ratio);

  // 存储的位置越界时（例如旧版本拖到了画面外），自动回写修正，让读数与合成结果一致
  useEffect(() => {
    if (Math.abs(shown.x - logo.x_ratio) > 0.0005 || Math.abs(shown.y - logo.y_ratio) > 0.0005) {
      onLogoChange({ x_ratio: shown.x, y_ratio: shown.y });
    }
  }, [shown.x, shown.y, logo.x_ratio, logo.y_ratio, onLogoChange]);

  useEffect(() => {
    if (interaction === "idle") return undefined;
    const handleMove = (event: PointerEvent) => {
      const rect = boxRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) return;
      if (interaction === "drag") {
        const next = clampLogo(
          (event.clientX - rect.left) / rect.width,
          (event.clientY - rect.top) / rect.height,
        );
        onLogoChange({ x_ratio: next.x, y_ratio: next.y });
        return;
      }
      const centerX = rect.left + logo.x_ratio * rect.width;
      const halfWidth = Math.abs(event.clientX - centerX);
      const widthRatio = clamp((halfWidth * 2) / rect.width, MIN_LOGO_WIDTH, MAX_LOGO_WIDTH);
      // 缩放后重新把中心夹回画面内（宽度变化会改变边界）
      const hx = widthRatio / 2;
      const hy = (widthRatio * canvasAspect) / markAspect / 2;
      onLogoChange({
        width_ratio: widthRatio,
        x_ratio: clamp(logo.x_ratio, hx, 1 - hx),
        y_ratio: clamp(logo.y_ratio, hy, 1 - hy),
      });
    };
    const handleUp = () => setInteraction("idle");
    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    window.addEventListener("pointercancel", handleUp);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
      window.removeEventListener("pointercancel", handleUp);
    };
  }, [interaction, logo.x_ratio, logo.y_ratio, canvasAspect, markAspect, clampLogo, onLogoChange]);

  const handleImageLoad = (event: SyntheticEvent<HTMLImageElement>) => {
    const image = event.currentTarget;
    setNatural({
      width: image.naturalWidth || 16,
      height: image.naturalHeight || 9,
    });
  };

  return (
    <div ref={hostRef} className="flex min-h-0 w-full flex-1 flex-col items-center">
      {item ? (
        <div
          ref={boxRef}
          className="relative shrink-0 overflow-hidden rounded-lg bg-neutral-200 shadow-lg shadow-neutral-900/10 dark:bg-neutral-800 dark:shadow-black/40"
          style={{ width: box.width, height: box.height }}
        >
          <img
            src={item.url}
            alt={item.title || item.date}
            className="h-full w-full select-none object-cover"
            draggable={false}
            onLoad={handleImageLoad}
          />

          {interaction !== "idle" ? (
            <>
              <div className="pointer-events-none absolute inset-y-0 left-1/2 w-px bg-white/50" />
              <div className="pointer-events-none absolute inset-x-0 top-1/2 h-px bg-white/50" />
            </>
          ) : null}

          {editable ? (
            <div
              className={`absolute -translate-x-1/2 -translate-y-1/2 ${
                interaction === "drag" ? "cursor-grabbing" : "cursor-grab"
              }`}
              style={{
                left: `${shown.x * 100}%`,
                top: `${shown.y * 100}%`,
                width: `${logo.width_ratio * 100}%`,
              }}
              onPointerDown={(event) => {
                event.preventDefault();
                setInteraction("drag");
              }}
              onDoubleClick={() => onLogoChange({ x_ratio: 0.85, y_ratio: 0.86 })}
              onWheel={(event) => {
                const widthRatio = clamp(
                  logo.width_ratio - event.deltaY * 0.0004,
                  MIN_LOGO_WIDTH,
                  MAX_LOGO_WIDTH,
                );
                const hx = widthRatio / 2;
                const hy = (widthRatio * canvasAspect) / markAspect / 2;
                onLogoChange({
                  width_ratio: widthRatio,
                  x_ratio: clamp(shown.x, hx, 1 - hx),
                  y_ratio: clamp(shown.y, hy, 1 - hy),
                });
              }}
            >
              <img
                src={logoDataUrl ?? undefined}
                alt="LOGO"
                className="pointer-events-none w-full select-none drop-shadow"
                draggable={false}
                onLoad={(event) =>
                  setMarkNatural({
                    width: event.currentTarget.naturalWidth || 0,
                    height: event.currentTarget.naturalHeight || 0,
                  })
                }
              />
              <span
                className="absolute -bottom-1.5 -right-1.5 h-3 w-3 cursor-nwse-resize rounded-sm border border-white bg-sky-500"
                onPointerDown={(event) => {
                  event.stopPropagation();
                  setInteraction("resize");
                }}
              />
            </div>
          ) : null}

          <div className="pointer-events-none absolute left-3 top-3 rounded bg-black/55 px-2 py-1 text-[11px] text-neutral-100">
            {box.width > 0 ? `${natural.width} × ${natural.height}` : "加载中"}
          </div>
        </div>
      ) : (
        <div className="flex min-h-0 w-full flex-1 items-center justify-center rounded-lg border border-dashed border-neutral-300 text-[13px] text-neutral-400 dark:border-neutral-800 dark:text-neutral-600">
          暂无可预览的壁纸
        </div>
      )}

      {hasFooter ? (
        <div ref={footerRef} className="mt-2.5 w-full shrink-0">
          {footer}
        </div>
      ) : null}
    </div>
  );
}
