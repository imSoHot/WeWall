# Push WeWall v1.0.5 installers to LAN PCs over SMB.
# Usage (from project root):
#   powershell -ExecutionPolicy Bypass -File scripts\push-installer.ps1 -Targets 10.100.10.51,10.100.10.52 -Share WeWallDrop
# With credentials (if the share needs a specific account):
#   powershell -ExecutionPolicy Bypass -File scripts\push-installer.ps1 -Targets 10.100.10.51 -Share WeWallDrop -Username user -Password pass

param(
    [Parameter(Mandatory=$true)]
    [string[]]$Targets,

    [Parameter(Mandatory=$true)]
    [string]$Share,

    [string]$SubDir = "WeWall\v1.0.5",

    [string]$Username,
    [string]$Password,

    [switch]$SkipHash
)

$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$Root = Split-Path -Parent $PSScriptRoot
$files = @(
    (Join-Path $Root 'src-tauri\target\release\bundle\nsis\wewall_1.0.5_x64-setup.exe'),
    (Join-Path $Root 'src-tauri\target\release\bundle\msi\wewall_1.0.5_x64_en-US.msi'),
    (Join-Path $Root 'src-tauri\target\release\wewall.exe')
)

$missing = $files | Where-Object { -not (Test-Path $_) }
if ($missing) {
    Write-Host "Missing local artifacts:" -ForegroundColor Red
    $missing | ForEach-Object { Write-Host "  $_" }
    exit 1
}

$cred = $null
if ($Username -and $Password) {
    $sec = ConvertTo-SecureString $Password -AsPlainText -Force
    $cred = New-Object System.Management.Automation.PSCredential($Username, $sec)
}

function Get-Sha256($path) {
    if ($SkipHash) { return "skipped" }
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash
}

$localHashes = @{}
$files | ForEach-Object { $localHashes[(Split-Path $_ -Leaf)] = Get-Sha256 $_ }

foreach ($t in $Targets) {
    Write-Host "`n=== Target: $t ===" -ForegroundColor Cyan
    $unc = "\\$t\$Share\$($SubDir -replace '/','\')"

    try {
        if ($cred) {
            New-PSDrive -Name "WW$t" -PSProvider FileSystem -Root "\\$t\$Share" -Credential $cred -ErrorAction Stop | Out-Null
            $destRoot = "WW${t}:\$($SubDir -replace '/','\')"
        } else {
            if (-not (Test-Path "\\$t\$Share" -ErrorAction SilentlyContinue)) {
                throw "Share not reachable: \\$t\$Share"
            }
            $destRoot = $unc
        }

        New-Item -ItemType Directory -Force -Path $destRoot -ErrorAction Stop | Out-Null

        foreach ($f in $files) {
            $name = Split-Path $f -Leaf
            $dest = Join-Path $destRoot $name
            Copy-Item -LiteralPath $f -Destination $dest -Force -ErrorAction Stop
            $size = (Get-Item -LiteralPath $dest).Length
            $hash = Get-Sha256 $dest
            $ok = ($hash -eq $localHashes[$name]) -or $SkipHash
            Write-Host ("  {0}  {1:N0} bytes  {2}" -f $name, $size, $(if ($ok) { "OK" } else { "HASH MISMATCH" })) -ForegroundColor $(if ($ok) { "Green" } else { "Red" })
        }

        if ($cred) { Remove-PSDrive -Name "WW$t" -Force -ErrorAction SilentlyContinue }
    }
    catch {
        Write-Host "  FAILED: $($_.Exception.Message)" -ForegroundColor Red
    }
}

Write-Host "`nDone."
