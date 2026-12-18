# WeWall v1.0.7 发布脚本
# 用法（项目根目录执行）：
#   powershell -ExecutionPolicy Bypass -File scripts\publish-release.ps1
# 前置：gh auth login（首次需浏览器授权）。

$ErrorActionPreference = 'Stop'

$Tag = 'v1.0.7'
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

function Section($t) { Write-Host "`n=== $t ===" -ForegroundColor Cyan }

# ---------- 0. 前置检查 ----------
Section "0. 检查 GitHub CLI 与登录状态"
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    Write-Host "未找到 GitHub CLI，请先安装：" -ForegroundColor Red
    Write-Host "  winget install --id GitHub.cli"
    exit 1
}
$login = gh api user --jq .login 2>$null
if (-not $login) {
    Write-Host "尚未登录，请先执行（浏览器授权）：" -ForegroundColor Red
    Write-Host "  gh auth login"
    exit 1
}
Write-Host "已登录：$login" -ForegroundColor Green

# ---------- 1. 推送源码与标签 ----------
Section "1. 推送 main 与标签 $Tag"
git push origin main
if ($LASTEXITCODE -ne 0) { throw "推送 main 失败" }
git push origin $Tag
if ($LASTEXITCODE -ne 0) { throw "推送标签 $Tag 失败（远端已存在时：git push --delete origin $Tag）" }

# ---------- 2. 收集产物（只发安装包，不再发布单文件 exe） ----------
Section "2. 收集构建产物"
$assets = @(
    (Join-Path $Root 'src-tauri\target\release\bundle\nsis\wewall_1.0.7_x64-setup.exe'),
    (Join-Path $Root 'src-tauri\target\release\bundle\msi\wewall_1.0.7_x64_zh-CN.msi')
) | Where-Object { Test-Path $_ }

if ($assets.Count -eq 0) {
    Write-Host "未找到产物，请先执行 npm run build:release" -ForegroundColor Red
    exit 1
}
$assets | ForEach-Object { Write-Host ("  " + (Split-Path $_ -Leaf)) }

# ---------- 3. 创建/更新 Release ----------
Section "3. 发布 Release $Tag"
$notes = @"
## WeWall v1.0.7

- 新增本地壁纸模式：勾选后只读取本地图片，不再请求在线壁纸源
- 自动更新默认只替换锁屏，个人桌面壁纸不自动变化
- 首次运行默认开启 LOGO 水印、锁屏同步、自动更新、开机自启；当天手动更新过则让位
"@
$existing = gh release view $Tag 2>$null
if ($LASTEXITCODE -eq 0) {
    gh release upload $Tag --clobber @assets
    if ($LASTEXITCODE -ne 0) { throw "上传产物失败" }
    gh release edit $Tag --notes $notes
    if ($LASTEXITCODE -ne 0) { throw "更新更新日志失败" }
} else {
    gh release create $Tag --title "v1.0.7" --notes $notes @assets
    if ($LASTEXITCODE -ne 0) { throw "创建 Release 失败" }
}

Section "完成"
Write-Host "发布地址：" -ForegroundColor Green
Write-Host "  https://github.com/imSoHot/WeWall/releases/tag/$Tag"
