import { useCallback, useEffect, useRef, useState } from "react";

import { getWallpapers } from "../api";
import { todayString } from "../constants";
import type { WallpaperItem } from "../types";

export function useWallpapers() {
  const [items, setItems] = useState<WallpaperItem[]>([]);
  const [index, setIndex] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const initialized = useRef(false);
  const request = useRef(0);

  const refresh = useCallback(async (force = false) => {
    const id = ++request.current;
    setLoading(true);
    setItems([]);
    try {
      const list = await getWallpapers(force);
      if (id !== request.current) return;
      setItems(list);
      if (!initialized.current) {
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
  }, []);

  useEffect(() => {
    void refresh(false);
  }, [refresh]);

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
