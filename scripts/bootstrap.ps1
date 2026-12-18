# ============================================================
#  WeWall · ZT-4070 一键部署脚本
#  用法（管理员 PowerShell）：
#    Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
#    .\bootstrap.ps1
#  可选参数：
#    -Root "D:\WeWall"      指定落地目录（默认 C:\Users\<你>\WorkBuddy\WeWall）
#    -SkipBuild                  只拉代码，不编译
#    -Installer                  额外打 NSIS 安装包（需能访问 GitHub Releases）
# ============================================================
param(
    [string]$Root = (Join-Path $env:USERPROFILE 'WorkBuddy\WeWall'),
    [switch]$SkipBuild,
    [switch]$Installer
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$log = Join-Path $env:TEMP ("wewall-bootstrap-{0:yyyyMMdd-HHmmss}.log" -f (Get-Date))
Start-Transcript -Path $log -Force | Out-Null

function Section($text) { Write-Host "`n=== $text ===" -ForegroundColor Cyan }
function Ok($text)      { Write-Host "[OK]   $text" -ForegroundColor Green }
function Warn($text)    { Write-Host "[注意] $text" -ForegroundColor Yellow }
function Fail($text)    { Write-Host "[缺少] $text" -ForegroundColor Red }

# ---------- 0. 环境盘点 ----------
Section "0. 环境盘点"
$missing = @()

$node = Get-Command node -ErrorAction SilentlyContinue
if ($node) { Ok "Node $(node -v)" } else { Fail "Node.js 未安装"; $missing += 'nodejs' }

$npm = Get-Command npm -ErrorAction SilentlyContinue
if ($npm) { Ok "npm $(npm -v)" } else { $missing += 'npm' }

$rustc = Get-Command rustc -ErrorAction SilentlyContinue
if ($rustc) { Ok "rustc $(rustc --version)" } else { Fail "Rust 未安装"; $missing += 'rust' }

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if ($cargo) { Ok "cargo $(cargo --version)" } else { $missing += 'cargo' }

# 链接器：cargo 走 msvc 目标时必须有 link.exe
$link = Get-Command link.exe -ErrorAction SilentlyContinue
if (-not $link) {
    $vsLink = Get-ChildItem "C:\Program Files*\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($vsLink) { Ok "link.exe（VS 自带，未在 PATH）: $($vsLink.FullName)" }
    else { Fail "MSVC 链接器未找到（需要 Visual Studio Build Tools 的 C++ 工作负载）"; $missing += 'msvc' }
} else { Ok "link.exe: $($link.Source)" }

$git = Get-Command git -ErrorAction SilentlyContinue
if ($git) { Ok "git $(git --version)" } else { Fail "git 未安装"; $missing += 'git' }

$wv2 = Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue
if ($wv2) { Ok "WebView2 运行时 $($wv2.pv)" } else { Warn "未检测到 WebView2 运行时（Win10/11 通常自带，缺失时程序无法显示界面）" }

if ($missing.Count -gt 0) {
    Section "缺少依赖，先装好再重跑本脚本"
    if ($missing -contains 'nodejs' -or $missing -contains 'npm') { Write-Host '  winget install OpenJS.NodeJS.LTS' }
    if ($missing -contains 'rust' -or $missing -contains 'cargo')    { Write-Host '  winget install Rustlang.Rustup   然后重开终端执行 rustup default stable-msvc' }
    if ($missing -contains 'msvc')                                    { Write-Host '  winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"' }
    if ($missing -contains 'git')                                     { Write-Host '  winget install Git.Git' }
    if (-not $wv2)                                                    { Write-Host '  winget install Microsoft.EdgeWebView2Runtime' }
    Write-Host "`n装完后重开一个管理员 PowerShell 再跑本脚本。日志：$log"
    Stop-Transcript | Out-Null
    exit 1
}

# ---------- 1. 拉代码 ----------
Section "1. 拉取代码到 $Root"
New-Item -ItemType Directory -Force -Path $Root | Out-Null
$tauri = Join-Path $Root 'WeWall-Tauri'
$legacy = Join-Path $Root 'WE-BING桌面壁纸\bing-wallpaper'

function Sync-Repo($path, $url, $name) {
    if (Test-Path (Join-Path $path '.git')) {
        Write-Host "更新 $name ..."
        git -C $path fetch --all --tags --quiet
        git -C $path pull --ff-only --quiet
    } else {
        Write-Host "克隆 $name ..."
        New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
        git clone $url $path
    }
    Ok "$name @ $(git -C $path rev-parse --short HEAD)"
}

Sync-Repo $tauri 'https://github.com/imSoHot/wewall.git' 'WeWall-Tauri'
Sync-Repo $legacy 'https://github.com/imSoHot/bing-wallpaper.git' 'bing-wallpaper（含旧 C# 客户端）'

if ($SkipBuild) {
    Section "已按 -SkipBuild 停在代码拉取阶段"
    Stop-Transcript | Out-Null
    exit 0
}

# ---------- 2. 前端 ----------
Section "2. 安装前端依赖并构建"
Push-Location $tauri
try {
    npm install --no-audit --no-fund
    if ($LASTEXITCODE -ne 0) { throw "npm install 失败（退出码 $LASTEXITCODE）" }
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "npm run build 失败（退出码 $LASTEXITCODE）" }
    Ok "前端产物 dist/ 已生成"
} finally { Pop-Location }

# ---------- 3. Rust ----------
Section "3. 编译 Rust 后端（首次约 10-15 分钟）"
Push-Location (Join-Path $tauri 'src-tauri')
try {
    # 注意：不要给 cargo 挂管道（| tail 之类），否则后台状态会卡住
    cargo build --release > build.log 2>&1
    if ($LASTEXITCODE -ne 0) {
        Write-Host (Get-Content build.log -Tail 40) -ForegroundColor DarkYellow
        throw "cargo build 失败（退出码 $LASTEXITCODE），完整日志：src-tauri\build.log"
    }
    Ok "编译完成"
} finally { Pop-Location }

# ---------- 4. 验收 ----------
Section "4. 产物验收"
$exe = Join-Path $tauri 'src-tauri\target\release\wewall.exe'
if (Test-Path $exe) {
    $f = Get-Item $exe
    $v = $f.VersionInfo
    Ok "wewall.exe  $([math]::Round($f.Length/1MB,2)) MB"
    Write-Host "     FileVersion    = $($v.FileVersion)"
    Write-Host "     ProductVersion = $($v.ProductVersion)"
    Write-Host "     ProductName    = $($v.ProductName)"
} else {
    throw "未找到产物：$exe"
}

# ---------- 5. 可选：安装包 ----------
if ($Installer) {
    Section "5. 打 NSIS 安装包"
    Push-Location $tauri
    try {
        npm run tauri build -- --bundles nsis 2>&1 | Tee-Object -FilePath installer.log
        $setup = Get-ChildItem (Join-Path $tauri 'src-tauri\target\release\bundle\nsis\*.exe') -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($setup) { Ok "安装包：$($setup.FullName)（$([math]::Round($setup.Length/1MB,2)) MB）" }
        else { Warn "未找到安装包，检查 installer.log（常见原因：无法访问 GitHub Releases 下载 NSIS）" }
    } finally { Pop-Location }
}

Section "完成"
Write-Host @"
可直接运行：
  $exe

首次运行后会产生数据目录：
  $env:APPDATA\com.wewall.wallpaper
    settings.json / logo-default.png / cache\catalog.json / cache\images / cache\composed

自检要点：
  1) 窗口标题「每日壁纸 WeWall」，托盘有图标（右键：打开主界面 / 立即切换壁纸 / 退出）
  2) 约 20 秒后自动更新首轮落地：cache\catalog.json 约 1400 条，last_applied_date 变成当天
  3) 点「保存并生效」后桌面壁纸变化，composed\<日期>.jpg 为原图分辨率
  4) 若出现「进程活着但界面空白」，用资源管理器（双击）启动，别从服务/受限会话拉起来

完整日志：$log
"@
Stop-Transcript | Out-Null
