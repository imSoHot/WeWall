import { useCallback, useEffect, useRef, useState } from "react";

import { getWallpapers } from "../api";
import { CURRENT_DESKTOP, todayString } from "../constants";
import type { WallpaperItem } from "../types";

export function useWallpapers(source: string | null | undefined, lockPreview: boolean) {
  const [items, setItems] = useState<WallpaperItem[]>([]);
  const [index, setIndex] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const initialized = useRef(false);
  const request = useRef(0);


  const refresh = useCallback(async (force = false, goToToday = false) => {
    const id = ++request.current;
    setLoading(true);
    if (!force || lockPreview) setItems([]);
    try {
      const list = await getWallpapers(force, undefined, lockPreview);
      if (id !== request.current) return;
      setItems(list);
      if (!initialized.current || goToToday) {
        // 预加载默认定位当天壁纸；当天尚未被清单收录时退回最新一张
        const todayIndex = list.findIndex((item) => item.date === todayString());
        setIndex(todayIndex >= 0 ? todayIndex : 0);
        initialized.current = true;
      } else {
        setIndex((prev) => Math.min(prev, Math.max(list.length - 1, 0)));
      }
      setError(null);
    } catch (err) {
      if (id === request.current) setError(String(err));
    } finally {
      if (id === request.current) setLoading(false);
    }
  }, [lockPreview]);

  useEffect(() => {
    initialized.current = false;
    if (source !== undefined) void refresh(false);
    return () => { ++request.current; };
  }, [refresh, source]);

  useEffect(() => {
    if (source === undefined) return;
    if (lockPreview || source === CURRENT_DESKTOP) {
      const check = () => {
        if (document.visibilityState !== "visible" || loading) return;
        if (!lockPreview || items[0]?.date !== todayString()) void refresh(true, true);
      };
      window.addEventListener("focus", check);
      const timer = lockPreview ? window.setInterval(check, 30 * 60 * 1000) : undefined;
      return () => {
        window.removeEventListener("focus", check);
        window.clearInterval(timer);
      };
    }
    const latest = items[0];
    if (loading || index !== 0 || !latest || latest.local_path) return;
    const checkToday = () => {
      if (document.visibilityState === "visible" && latest.date !== todayString()) {
        void refresh(true, true);
      }
    };
    window.addEventListener("focus", checkToday);
    const timer = window.setInterval(checkToday, 15 * 60 * 1000);
    return () => {
      window.removeEventListener("focus", checkToday);
      window.clearInterval(timer);
    };
  }, [index, items, loading, refresh, source, lockPreview]);

  const selectIndex = useCallback(
    (next: number) => {
      setIndex(clampIndex(next, items.length));
    },
    [items.length],
  );

  const selectDate = useCallback(
    (date: string) => {
      const found = items.findIndex((item) => item.date === date);
      if (found < 0) return false;
      setIndex(found);
      return true;
    },
    [items],
  );

  return {
    items,
    index,
    loading,
    error,
    current: items[index] ?? null,
    selectIndex,
    selectDate,
    refresh,
  };
}

function clampIndex(value: number, size: number): number {
  if (size <= 0) return 0;
  return Math.min(Math.max(value, 0), size - 1);
}
