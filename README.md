# Welleast Wallpaper · v1.0.17

[下载 Windows x64 安装包](https://github.com/imSoHot/WeWall/releases/download/v1.0.17/WeWall_1.0.17_x64-setup.exe) · [发布说明](https://github.com/imSoHot/WeWall/releases/tag/v1.0.17) · [免安装版](https://github.com/imSoHot/WeWall/releases/download/v1.0.17/WeWall_1.0.17_x64.exe)

桌面与锁屏使用独立底图，共用 LOGO。切换预览标签不改变「应用位置」。首次安装默认同时应用，升级保留已保存的偏好。

点击主窗口右上角版本号旁的齿轮，或从托盘选择「设置」，即可打开同一个设置窗口。默认显示「Windows 策略」。勾选表示本次要写入的项目，取消勾选不会撤销已有配置。只有勾选项与已读到的当前值不同时，WeWall 才通过 UAC 启动独立进程，仅修改选中的注册表值或当前电源计划的交流电关屏时间。主窗口进程逐项回读，回读一致只代表配置值匹配。空闲锁屏策略变更后需重启电脑，组织策略仍可能覆盖本地设置。

上游数据源参考 [niumoo/bing-wallpaper](https://github.com/niumoo/bing-wallpaper)：按日期归档必应每日 4K 壁纸的标题、版权说明与原图地址。
客户端由旧的 C# WinForms（`../WE-BING桌面壁纸`）迁移为 **Tauri 2 + React + TypeScript + Tailwind CSS + Rust**。

提供 Windows x64 安装包与免安装版。运行前请从托盘退出旧版。

> 宿主机端到端已验收（2026-12-10）：静默安装 → 启动（WebView2 子进程 6 个）→ 自动更新落地 → 合成 3840×2160 壁纸 → 注册表 `HKCU\Control Panel\Desktop\WallPaper` 指向合成图。唯一注意点：**别从受限会话/作业对象里拉起 exe**（会得到空白窗口），用资源管理器双击即可。

## 功能

- **壁纸来源**：新安装和旧版内置图源默认使用 Windows 当前桌面。原先明确选择的 Bing 或自选图片保留。锁屏使用当天的 Bing 图片。
- **画布预览**：桌面 LOGO 可拖拽定位，双击可重置位置。宽度选小（20%）、中（30%）或大（40%）。锁屏 LOGO 按系统版本自动定位。
- **水印合成**：按归一化比例叠加到原图，输出 JPEG；桌面与锁屏分别合成，位置互不影响
- **水印初始位置**：桌面统一右下角（0.80 / 0.84）；锁屏按 Windows 版本自动判断——Windows 11 正下方居中（0.5 / 0.84）、Windows 10 右下角（0.80 / 0.84）；按 LOGO 非透明像素范围夹紧，透明留白允许贴边
- **应用位置**：可选桌面和锁屏、仅桌面或仅锁屏。「保存当前壁纸」只导出当前预览。「保存并生效」按所选范围分别应用。
- **内置默认水印**：未自选 LOGO 时自动使用编译期嵌入的 `DefaultLogo.png`，首次运行释放到数据目录
- **本地壁纸**：点击主界面的「自选壁纸」按钮选择 JPG、PNG 或 WebP。使用「壁纸来源」下拉框可切回当前桌面壁纸或 Bing 每日壁纸。
- **每日自动更新锁屏**：默认开启，启动 20 秒后首次检查。当天图不可用时保留原锁屏，运行期间每 30 分钟重试，成功或手动应用锁屏后当天停止更新。桌面只在用户主动应用时修改。
- **安装残留清理**：启动时一次性清理历史安装器残留——存在 MSI 版安装时移除同名的旧 NSIS 卸载项与 uninstall.exe；当前为用户级安装时移除 HKLM 中版本更低的机器级 MSI 卸载项（避免两个安装包在「安装的应用」中各显示一条）；旧 WeWallpaper 1.0.2 客户端会被静默卸载并移除其开机自启项
- **明暗主题**：顶栏三态切换「跟随系统 / 明亮 / 黑暗」；跟随系统时监听系统颜色主题变化并实时切换，偏好持久化到 `settings.json`，首屏无闪烁，Tauri 原生标题栏同步
- **静默安装 NSIS**：自定义 NSIS 模板同样全静默（安装/卸载均无向导和确认弹窗），双击 `setup.exe` 直接安装并自动启动；应用已运行时静默结束旧实例后再覆盖
- **分发默认设置**：全新安装首次启动默认开启四项——LOGO 水印、同时设置锁屏、登录后自动更新、开机自启（写入 HKCU Run）；用户在界面改动后以保存的设置为准
- **系统托盘**：右键选择「设置」打开独立窗口。顶部可预览主题，在「基础设置」调整锁屏同步和每日更新，在「数据源」修改或恢复默认清单地址。点击「保存设置」同步到主窗口。开机自启切换后立即生效，「Windows 策略」需单独以管理员权限应用。托盘还可打开主界面、立即更新锁屏或退出，关闭主窗口会最小化到托盘。
- **单实例**：`tauri-plugin-single-instance` 保证只运行一个进程、托盘区只有一个图标；再次双击快捷方式（或开机自启重复拉起）只会把已运行的主界面唤到前台
- **开机自启**：写入 HKCU Run
- **Bing 清单回退**：默认归档不可用或缺少当天壁纸时查询 Bing 中国区，同时保留本地已缓存的历史记录。

---

> 换机器/从零搭环境：见 [docs/迁移到新主机.md](docs/迁移到新主机.md)（环境前置、构建、验收清单与四个已知坑）。
> 另一台机器上一键部署：`powershell -ExecutionPolicy Bypass -File scripts\bootstrap.ps1`（自动盘点环境、拉代码、装依赖、编译、验收产物；加 `-Installer` 顺带打 NSIS 安装包）。

## 目录结构

```
WeWall-Tauri/
├─ package.json                 前端依赖与脚本（dev / build / tauri）
├─ vite.config.ts               Vite + React，固定 1420 端口供 Tauri 连接
├─ tailwind.config.js           Tailwind 内容扫描范围 + darkMode: "class"
├─ index.html                   页面骨架 + 首屏防闪烁内联脚本（读本地缓存的主题偏好）
├─ README.md
├─ src/                         前端（React + TS + Tailwind）
│  ├─ main.tsx                  挂载入口（按窗口类型路由：主界面 / 独立设置窗口）
│  ├─ App.tsx                   主界面编排：状态、invoke 调用、设置持久化
│  ├─ api.ts                    所有 invoke 的类型化封装（唯一出口）
│  ├─ types.ts                  WallpaperItem / LogoConfig / ApplyOptions / ApplyResult / AppSettings
│  ├─ constants.ts              TODO 常量、默认 LOGO（右下角）、日期上下限
│  ├─ runtime.ts                是否运行在 Tauri 容器内
│  ├─ devMock.ts                浏览器预览模式的 Mock 桥（无 Rust 也能看 UI）
│  ├─ index.css                 Tailwind 入口 + .btn/.input 等组件类
│  ├─ hooks/
│  │  ├─ useWallpapers.ts       清单加载、索引切换、按日期选中
│  │  └─ useTheme.ts            明暗主题：跟随系统 prefers-color-scheme、手动切换、原生标题栏同步
│  └─ components/
│     ├─ PreviewCanvas.tsx      壁纸画布：等比适配（顶部对齐、footer 槽位紧贴信息栏）、LOGO 拖拽定位
│     ├─ DateBar.tsx            更早一张 / 较新一张 / 回到今日 / 日期选择（预加载即当日）/ 刷新清单
│     ├─ WallpaperInfo.tsx      标题、版权、发布日期
│     ├─ LogoSettings.tsx       启用开关、选择 LOGO、宽度滑杆、x/y 读数、重置位置
│     ├─ SettingsPanel.tsx      同步锁屏、自动更新、开机自启
│     ├─ SettingsWindow.tsx     独立设置窗口（托盘「设置」打开）：外观主题、系统行为、数据源清单地址
│     ├─ ActionBar.tsx          保存当前壁纸 / 保存并生效（停靠右侧栏底部；仅失败时显示错误提示）
│     ├─ ThemeSwitch.tsx        顶栏三态主题切换（跟随系统 / 明亮 / 黑暗）
│     └─ Ui.tsx                 Section / Toggle 复用组件
└─ src-tauri/                   后端（Rust）
   ├─ Cargo.toml                 Tauri 2 / reqwest / serde / image / tokio / windows-sys / winreg
   ├─ build.rs
   ├─ tauri.conf.json            productName、窗口、bundle、图标、静默 MSI/NSIS 模板绑定
   ├─ capabilities/default.json  权限：core:default + window:allow-set-theme + dialog + opener
   ├─ icons/                     icon.ico / icon.png（复用旧客户端图标）
   ├─ wix/main.wxs               自定义静默中文 WiX 模板（用户级；无向导/UAC；REBOOT 抑制；装完自启）
   ├─ wix/zh-CN.wxl              MSI 简体中文语言包（ProductLanguage=2052）
   ├─ nsis/installer.nsi         自定义全静默 NSIS 模板（无向导；装完自启）
   └─ src/
      ├─ main.rs                 入口，调用 lib::run()
      ├─ lib.rs                  Builder 初始化、单实例插件、注册命令、系统托盘、关闭即最小化到托盘
      ├─ models.rs               数据契约（serde）
      ├─ error.rs                AppError（thiserror，序列化为字符串跨 IPC）
      ├─ settings.rs             AppState：HTTP 客户端 / 缓存目录 / 持久化设置
      ├─ commands.rs             命令层 + 合成应用流水线 + 托盘快速切换
      ├─ fetcher.rs              清单获取（远端 → 缓存 → Mock）、图片缓存、归档索引扩展点
      ├─ compositor.rs           图像合成（image crate）
      ├─ win_wallpaper.rs        Windows 桌面/锁屏 API，非 Windows 提供 stub
      └─ autostart.rs            HKCU Run 自启开关，非 Windows 提供 stub
```

## 数据契约（前后端一一对应，均为 snake_case）

| 结构 | 字段 | 说明 |
|---|---|---|
| `WallpaperItem` | `date` `title` `copyright` `url` `hd_url?` `region?` | `date` 为 `YYYY-MM-DD`；`url` 为 4K/UHD 原图；`hd_url` 为高清备用 |
| `LogoConfig` | `enabled` `logo_path` `x_ratio` `y_ratio` `width_ratio` | **`x_ratio`/`y_ratio` 是 LOGO 中心点**的归一化坐标；`width_ratio` 是 LOGO 宽度占画布宽度的比例 |
| `ApplyOptions` | `wallpaper` `logo` `set_desktop` `set_lock_screen` `output_path?` | `output_path` 为空时写入缓存 `composed/<date>.jpg` |
| `ApplyResult` | `output_path` `width` `height` `applied_desktop` `applied_lock_screen` | 供界面回显 |
| `AppSettings` | `logo` `sync_lock_screen` `auto_start` `auto_update` `catalog_url` `theme?` | 持久化到 `<app_data>/config/settings.json`（旧版根目录的 `settings.json` 首次启动自动迁移）；`theme` 为 `system`（默认，跟随系统）/ `light` / `dark` |

比例语义的统一约定（画布与合成必须一致）：

```
画布尺寸 = 原图尺寸（等比缩放适配窗口，绝不 letterbox 内部）
LOGO 左上角 = (x_ratio * W - logoW/2, y_ratio * H - logoH/2)
logoW = width_ratio * W，logoH 按 LOGO 原图宽高比推导
夹紧按 LOGO 非透明像素包围盒计算：可见像素必须留在画布内，透明留白允许超出画布
```

在预览中直接拖拽 LOGO 定位（x_ratio/y_ratio），在右侧选择 LOGO 宽度。桌面合成用拖拽后的位置；锁屏合成单独使用按 Windows 版本自动判断的初始位置（Win11 正下方居中、Win10 右下角），两张图互不影响。两者都用同一公式计算整数像素。

## 命令清单

| 命令 | 参数 | 返回 |
|---|---|---|
| `get_wallpapers` | `refresh?: bool`, `limit?: usize`, `lockPreview?: bool` | `WallpaperItem[]` |
| `lock_logo_position` | — | 锁屏 LOGO 中心坐标比例 |
| `save_and_apply_wallpaper` | `options: ApplyOptions`（每次提交一个目标，双目标分别提交） | `ApplyResult` |
| `quick_switch_now` | — | `ApplyResult`（托盘「立即更新锁屏」同款逻辑） |
| `set_auto_start` | `enabled: bool` | `bool` |
| `get_auto_start` | — | `bool` |
| `read_logo_data_url` | `path: String` | `data:image/...;base64,...` |
| `load_settings` / `save_settings` | — / `settings: AppSettings` | `AppSettings` / `()` |

## 运行

从托盘打开「设置」，在「Windows 登录与电源设置」中勾选需要应用的项目，再点击「应用所选设置（管理员）」。可关闭登录背景模糊、分别设置空闲锁屏和当前电源计划的接电关屏时间。两项均支持 1–1440 分钟，默认分别为 60 和 240 分钟。空闲锁屏策略可能需要重新登录后生效。

前置：Node 18+、Rust 1.77+（`rustup`）、Windows 上还需要 MSVC Build Tools 与 WebView2（Win10/11 自带）。

双击 `WeWall_1.0.9_x64-setup.exe`，程序会静默安装到 `%LOCALAPPDATA%\WeWall` 并自动启动。关闭主窗口后，程序继续在系统托盘运行。

从源码构建：

```bash
npm install

# 只跑前端（浏览器 Mock 模式，不需要 Rust）
npm run dev          # http://localhost:1420

# 完整桌面应用
npm run tauri dev
npm run tauri build  # 产出安装包

# 或只编单文件 exe（不打包安装器）
cd src-tauri && cargo build --release
# 产物：src-tauri/target/release/wewall.exe
```

运行时数据目录：`%APPDATA%\com.wewall.wallpaper`，按职责分离——`config/settings.json`（可自定义选项，旧版根目录的 `settings.json` 首次启动自动迁移）、`cache/originals` 桌面原图备份（识别到 WeWall 合成图时使用，缺失时请自选无水印原图）、`cache/images` Bing 原图、`cache/composed` 合成图、`logo-default.png` 内置水印。

## 占位实现清单（下一步要补的）

| 位置 | 现状 | 说明 |
|---|---|---|
| `fetcher.rs::parse_archive_index` | 直接返回错误 | 预留解析 niumoo/bing-wallpaper 的 Markdown 归档索引，需补表格切分与相对路径转绝对 URL |
| `lib.rs` 定时调度 | 已接入 | 启动 20s 后首检 + 每 4 小时一轮；`auto_update` 关闭时整轮跳过。状态与托盘改为 `build()` 后显式初始化（Tauri 2.13 的 `.setup()` 钩子在本项目从未被调用） |
| `AppSettings::auto_update` | 已生效 | 开关持久化，并由 `spawn_auto_update` 循环实时读取 |
| `win_wallpaper.rs` 锁屏 | PowerShell + WinRT | 起隐藏的 `powershell.exe` 调 `LockScreen.SetImageFileAsync`；传给 WinRT 的路径会去掉 `canonicalize` 附加的 `\\?\` 前缀（WinRT 不接受该前缀，否则报 `UNABLE_TO_MASK_PATH`）。失败时把 PowerShell 的异常原因写入临时文件并回传为中文错误提示 |
| 非 Windows 分支 | stub + `log::warn!` | 保证 `cargo check` 跨平台通过，不做真实设置 |
| `autostart.rs` | 写 `HKCU\...\Run` | `tauri dev` 下写入的是 `target\debug\*.exe`，正式发布前应改为安装后路径或换 `tauri-plugin-autostart` |
| 日志 | `log` 无后端 | 未接 `tauri-plugin-log`，`log::warn!` 与 `eprintln!` 目前不落地文件 |
| 多显示器/DPI | 未处理 | 合成按原图分辨率，跨屏与缩放场景需要再补 |

## 联调步骤建议

1. **先跑 UI**：`npm run dev`，确认日期预加载为当日、LOGO 拖拽和三档宽度（Mock 数据为真实必应原图，首条固定为当天）。
2. **装 Rust 后先 `cargo check`**：在 `src-tauri` 下执行，重点验证 `windows-sys` 常量签名与 `image` 编码 API。
3. **只验证合成**：`npm run tauri dev` 里点「保存当前壁纸」，对比输出 JPEG 与画布中 LOGO 位置是否一致（这是比例契约的关键验收点）。
4. **再接系统 API**：确认桌面壁纸生效后，再打开「同时设置锁屏背景」，单独排查 PowerShell 退出码。
5. **最后接调度与自启**：补 `lib.rs` 的定时任务与 `autostart` 的发布路径。
