# 校验 MSI：中文语言、用户级静默包、装完自启、无向导对话框
$msi = 'C:\Users\Admin\WorkBuddy\2026-12-15-09-19-46\WeWallpaper\src-tauri\target\release\bundle\msi\wewall_1.0.7_x64_zh-CN.msi'
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = $installer.GetType().InvokeMember('OpenDatabase', 'InvokeMethod', $null, $installer, [System.Object[]]@($msi, 0))

function Query($sql) {
  try {
    $view = $db.GetType().InvokeMember('OpenView', 'InvokeMethod', $null, $db, [System.Object[]]@($sql))
  } catch { return @() }
  if ($null -eq $view) { return @() }
  $view.GetType().InvokeMember('Execute', 'InvokeMethod', $null, $view, $null)
  $rows = New-Object System.Collections.ArrayList
  while ($null -ne ($rec = $view.GetType().InvokeMember('Fetch', 'InvokeMethod', $null, $view, $null))) {
    $value = $rec.GetType().InvokeMember('StringData', 'GetProperty', $null, $rec, [System.Object[]]@(1))
    if ($value) { $null = $rows.Add($value) }
  }
  return $rows.ToArray()
}

function Prop($name) { (Query "SELECT Value FROM Property WHERE Property = '$name'") -join ',' }

Write-Host "ProductLanguage = $(Prop 'ProductLanguage')"
Write-Host "ALLUSERS = $(Prop 'ALLUSERS')"
Write-Host "MSIINSTALLPERUSER = $(Prop 'MSIINSTALLPERUSER')"
Write-Host "REBOOT = $(Prop 'REBOOT')"
Write-Host "AUTOLAUNCHAPP = $(Prop 'AUTOLAUNCHAPP')"
Write-Host "INSTALLDIR = $(Prop 'INSTALLDIR')"
Write-Host "UpgradeCode = $((Query 'SELECT UpgradeCode FROM Upgrade') -join ',')"
Write-Host "Dialog rows = $((Query 'SELECT Dialog FROM Dialog').Count)"
Write-Host "LaunchApplication exists = $((Query "SELECT Action FROM CustomAction WHERE Action = 'LaunchApplication'").Count -gt 0)"
Write-Host "LaunchApplication condition = $((Query "SELECT Condition FROM InstallExecuteSequence WHERE Action = 'LaunchApplication'") -join ',')"
