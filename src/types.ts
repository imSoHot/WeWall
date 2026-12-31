export interface WallpaperItem {
  date: string;
  title: string;
  copyright: string;
  url: string;
  hd_url?: string | null;
  region?: string | null;
  local_path?: string | null;
}

export interface LogoConfig {
  enabled: boolean;
  logo_path: string | null;
  x_ratio: number;
  y_ratio: number;
  width_ratio: number;
}

export interface ApplyOptions {
  wallpaper: WallpaperItem;
  logo: LogoConfig;
  set_desktop: boolean;
  set_lock_screen: boolean;
  output_path?: string | null;
}

export interface ApplyResult {
  output_path: string;
  width: number;
  height: number;
  applied_desktop: boolean;
  applied_lock_screen: boolean;
}

export type ThemeMode = "system" | "light" | "dark";

export interface AppSettings {
  logo: LogoConfig;
  sync_lock_screen: boolean;
  lock_only?: boolean;
  auto_start: boolean;
  auto_update: boolean;
  catalog_url: string;
  local_wallpaper?: string | null;
  /** 界面主题偏好：system 跟随系统颜色主题 / light 明亮 / dark 黑暗 */
  theme?: ThemeMode;
  /** 后端维护：最近一次成功应用到桌面的壁纸日期，前端只读不写 */
  last_applied_date?: string | null;
  /** 后端维护：最近一次手动挑选应用的本地日期，当天已手动更新则自动更新让位；前端只读不写 */
  last_manual_date?: string | null;
}

export type WallpaperState = {
  items: WallpaperItem[];
  current: WallpaperItem | null;
  index: number;
  loading: boolean;
  error: string | null;
};
