import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode, SyntheticEvent } from "react";

import { DEFAULT_LOGO, clamp } from "../constants";
import type { LogoConfig, WallpaperItem } from "../types";

type Interaction = "idle" | "drag";

/** 预览图与其下方信息栏（footer）之间的间距，与 footer 容器上的 mt-2.5 保持一致 */
const FOOTER_GAP = 10;

interface ContentBounds {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

interface MeasuredLogo {
  url: string;
  bounds: ContentBounds;
}

const FULL_BOUNDS: ContentBounds = { x0: 0, y0: 0, x1: 1, y1: 1 };

/**
 * 读取 LOGO 非透明像素的归一化包围盒，与 Rust 合成器的 `visible_bounds` 口径一致。
 * 没有透明通道（如 JPG）或读取失败时退回整张图范围。
 */
function measureVisibleBounds(image: HTMLImageElement): ContentBounds {
  const width = image.naturalWidth;
  const height = image.naturalHeight;
  if (!width || !height) return FULL_BOUNDS;
  const scale = Math.min(1, 512 / Math.max(width, height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) return FULL_BOUNDS;
  try {
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
    let minX = canvas.width;
    let minY = canvas.height;
    let maxX = -1;
    let maxY = -1;
    for (let y = 0; y < canvas.height; y += 1) {
      for (let x = 0; x < canvas.width; x += 1) {
        if (pixels[(y * canvas.width + x) * 4 + 3] > 8) {
          if (x < minX) minX = x;
          if (x > maxX) maxX = x;
          if (y < minY) minY = y;
          if (y > maxY) maxY = y;
        }
      }
    }
    if (maxX < minX || maxY < minY) return FULL_BOUNDS;
    return {
      x0: minX / canvas.width,
      y0: minY / canvas.height,
      x1: (maxX + 1) / canvas.width,
      y1: (maxY + 1) / canvas.height,
    };
  } catch {
    return FULL_BOUNDS;
  }
}

interface PreviewCanvasProps {
  item: WallpaperItem | null;
  logo: LogoConfig;
  logoDataUrl: string | null;
  disabled?: boolean;
  onLogoChange: (patch: Partial<LogoConfig>) => void;
  onAspectChange?: (aspect: number) => void;
  /** 紧贴预览图下方渲染的内容（壁纸信息等），参与尺寸计算，避免预览与信息之间出现空白 */
  footer?: ReactNode;
}

export default function PreviewCanvas({
  item,
  logo,
  logoDataUrl,
  disabled = false,
  onLogoChange,
  onAspectChange,
  footer,
}: PreviewCanvasProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const footerRef = useRef<HTMLDivElement>(null);
  const [natural, setNatural] = useState({ width: 16, height: 9 });
  const [markNatural, setMarkNatural] = useState({ width: 0, height: 0 });
  const [contentBounds, setContentBounds] = useState<MeasuredLogo | null>(null);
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

  const showLogo = Boolean(item && logo.enabled && logoDataUrl);

  // 可见像素必须留在画面内，避免水印主体被裁切；测定前（图片尚未加载完）不做夹紧。
  // x 方向：可见范围 [x - w*(0.5 - x0), x + w*(x1 - 0.5)]（w = width_ratio，归一化到画布宽度）
  // y 方向：整图高度占画布高度比例 = width_ratio × 画布宽高比 ÷ LOGO 图宽高比，
  //         可见范围按 LOGO 内非透明像素包围盒换算。
  const markAspect =
    markNatural.width > 0 && markNatural.height > 0 ? markNatural.width / markNatural.height : 3;
  const canvasAspect =
    box.width > 0 && box.height > 0 ? box.width / box.height : natural.width / natural.height;
  const measured = contentBounds && logoDataUrl && contentBounds.url === logoDataUrl ? contentBounds.bounds : null;
  const fullWidth = logo.width_ratio;
  const fullHeight = (logo.width_ratio * canvasAspect) / markAspect;
  const content = measured ?? FULL_BOUNDS;
  const minLogoX = fullWidth * (0.5 - content.x0);
  const maxLogoX = 1 - fullWidth * (content.x1 - 0.5);
  const minLogoY = fullHeight * (0.5 - content.y0);
  const maxLogoY = 1 - fullHeight * (content.y1 - 0.5);
  const clampLogo = (x: number, y: number) =>
    measured
      ? { x: clamp(x, minLogoX, maxLogoX), y: clamp(y, minLogoY, maxLogoY) }
      : { x, y };
  const shown = clampLogo(logo.x_ratio, logo.y_ratio);

  // 存储的位置越界时（例如旧版本拖到了画面外），自动回写修正，让读数与合成结果一致
  useEffect(() => {
    if (!measured || disabled) return;
    if (Math.abs(shown.x - logo.x_ratio) > 0.0005 || Math.abs(shown.y - logo.y_ratio) > 0.0005) {
      onLogoChange({ x_ratio: shown.x, y_ratio: shown.y });
    }
  }, [disabled, measured, shown.x, shown.y, logo.x_ratio, logo.y_ratio, onLogoChange]);

  useEffect(() => {
    if (interaction === "idle") return undefined;
    const handleMove = (event: PointerEvent) => {
      const rect = boxRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) return;
      const next = clampLogo(
        (event.clientX - rect.left) / rect.width,
        (event.clientY - rect.top) / rect.height,
      );
      onLogoChange({ x_ratio: next.x, y_ratio: next.y });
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
  }, [interaction, clampLogo, onLogoChange]);

  const handleImageLoad = (event: SyntheticEvent<HTMLImageElement>) => {
    const image = event.currentTarget;
    if (image.naturalWidth && image.naturalHeight) {
      onAspectChange?.(image.naturalWidth / image.naturalHeight);
    }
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

          {showLogo ? (
            <div
              className={`absolute -translate-x-1/2 -translate-y-1/2 ${
                disabled ? "pointer-events-none" : interaction === "drag" ? "cursor-grabbing" : "cursor-grab"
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
              onDoubleClick={() => onLogoChange({ x_ratio: DEFAULT_LOGO.x_ratio, y_ratio: DEFAULT_LOGO.y_ratio })}
            >
              <img
                src={logoDataUrl ?? undefined}
                alt="LOGO"
                className="pointer-events-none w-full select-none drop-shadow"
                draggable={false}
                onLoad={(event) => {
                  const image = event.currentTarget;
                  setMarkNatural({
                    width: image.naturalWidth || 0,
                    height: image.naturalHeight || 0,
                  });
                  if (logoDataUrl) {
                    setContentBounds({ url: logoDataUrl, bounds: measureVisibleBounds(image) });
                  }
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
