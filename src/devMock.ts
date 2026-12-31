import { DEFAULT_LOGO } from "./constants";
import type { AppSettings, ApplyResult, WallpaperItem } from "./types";

/** 浏览器预览模式下让第一条 Mock 壁纸始终是「今天」，用于验证日期组件预加载即当日 */
function daysAgo(days: number): string {
  const date = new Date();
  date.setDate(date.getDate() - days);
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

/**
 * 浏览器预览模式下的 Mock 桥。
 *
 * 仅用于 `npm run dev` / `vite preview` 且没有 Tauri 后端时，让界面可以独立预览与调样式。
 * 真实运行（`npm run tauri dev`）时不会走到这里 —— 见 `runtime.ts`。
 */
const MOCK_ITEMS: WallpaperItem[] = [
  {
    date: daysAgo(0),
    title: "黎明时分的黇鹿，柴郡，英格兰",
    copyright: "© Ben Hall/Nature Picture Library",
    url: "https://cn.bing.com/th?id=OHR.CheshireDeer_ZH-CN4262413621_UHD.jpg",
    hd_url: null,
    region: "zh-cn",
  },
  {
    date: daysAgo(1),
    title: "阿波罗神庙，锡德古城，安塔利亚，土耳其",
    copyright: "© ozgurdonmaz/Getty Images",
    url: "https://cn.bing.com/th?id=OHR.TempleApollo_ZH-CN4760088491_UHD.jpg",
    hd_url: null,
    region: "zh-cn",
  },
  {
    date: daysAgo(2),
    title: "北极光下白雪覆盖的森林，莱维，拉普兰，芬兰",
    copyright: "© Roberto Moiola/Getty Images",
    url: "https://cn.bing.com/th?id=OHR.LaplandTree_ZH-CN4766952241_UHD.jpg",
    hd_url: null,
    region: "zh-cn",
  },
  {
    date: daysAgo(3),
    title: "喀纳斯冬日雪景，新疆，中国",
    copyright: "© HuanPhoto/Shutterstock",
    url: "https://cn.bing.com/th?id=OHR.DaxueY26_ZH-CN4028726564_UHD.jpg",
    hd_url: null,
    region: "zh-cn",
  },
  {
    date: "2023-02-15",
    title: "河马妈妈和宝宝，乔贝国家公园，博茨瓦纳",
    copyright: "© jacobeukman/Getty Images",
    url: "https://cn.bing.com/th?id=OHR.HippoDayChobe_ZH-CN2883647954_UHD.jpg",
    hd_url: null,
    region: "zh-cn",
  },
];

const DEMO_LOGO_SVG = [
  '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="120" viewBox="0 0 600 120">',
  '<text x="8" y="88" font-family="Segoe UI, Arial, sans-serif" font-size="86"',
  ' font-weight="600" letter-spacing="8" fill="#ffffff">WEWALL</text>',
  "</svg>",
].join("");

const DEMO_LOGO_URL = `data:image/svg+xml;base64,${window.btoa(DEMO_LOGO_SVG)}`;

const MOCK_SETTINGS: AppSettings = {
  logo: { ...DEFAULT_LOGO, logo_path: "demo" },
  local_wallpaper: "desktop:current",
  sync_lock_screen: true,
  auto_start: true,
  auto_update: true,
  catalog_url: "https://bing.wdbyte.com/images.json（浏览器 Mock）",
  theme: "system",
};

/** 浏览器预览模式把设置落到 localStorage，刷新后仍能保留主题等偏好（真实运行由 Rust 持久化） */
const MOCK_SETTINGS_KEY = "wewall.mock-settings";

function loadMockSettings(): AppSettings {
  try {
    const raw = window.localStorage.getItem(MOCK_SETTINGS_KEY);
    if (raw) {
      const saved = JSON.parse(raw) as Partial<AppSettings>;
      return { ...MOCK_SETTINGS, ...saved, logo: { ...MOCK_SETTINGS.logo, ...saved.logo } };
    }
  } catch {
    // 本地存储不可用或内容损坏时回落到默认设置
  }
  return MOCK_SETTINGS;
}

function saveMockSettings(value: unknown): void {
  try {
    window.localStorage.setItem(MOCK_SETTINGS_KEY, JSON.stringify(value));
  } catch {
    // 忽略存储失败
  }
}

const MOCK_APPLY_RESULT: ApplyResult = {
  output_path: "浏览器预览模式：未写入文件",
  width: 3840,
  height: 2160,
  applied_desktop: false,
  applied_lock_screen: false,
};

export function mockInvoke(command: string, args: Record<string, unknown>): unknown {
  switch (command) {
    case "lock_logo_position": return [0.5, 0.84];
    case "get_wallpapers": {
      if (args.lockPreview) return [MOCK_ITEMS[0]];
      if (loadMockSettings().local_wallpaper) return [{ ...MOCK_ITEMS[1], title: "当前桌面", local_path: "demo.jpg" }];
      const limit = args.limit;
      return typeof limit === "number" ? MOCK_ITEMS.slice(0, limit) : MOCK_ITEMS;
    }
    case "load_settings":
      return loadMockSettings();
    case "save_settings":
      saveMockSettings({ ...loadMockSettings(), ...args.settings as AppSettings });
      return undefined;
    case "get_auto_start":
      return false;
    case "set_auto_start":
      return Boolean(args.enabled);
    case "read_logo_data_url":
      return DEMO_LOGO_URL;
    case "ensure_default_logo":
      return "demo";
    case "save_and_apply_wallpaper":
      return MOCK_APPLY_RESULT;
    case "quick_switch_now":
      return MOCK_APPLY_RESULT;
    default:
      throw new Error(`浏览器预览模式未实现命令：${command}`);
  }
}
