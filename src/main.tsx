import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import SettingsWindow from "./components/SettingsWindow";
import { isTauriRuntime } from "./runtime";
import "./index.css";

/** 按窗口类型路由：托盘「设置」打开的独立设置窗口渲染 SettingsWindow，其余渲染主界面 */
async function resolveRootComponent() {
  if (new URLSearchParams(window.location.search).get("window") === "settings") {
    return SettingsWindow;
  }
  if (isTauriRuntime()) {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      if (getCurrentWindow().label === "settings") return SettingsWindow;
    } catch {
      // 取不到窗口信息时回退到主界面
    }
  }
  return App;
}

void resolveRootComponent().then((Root) => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Root />
    </React.StrictMode>,
  );
});
