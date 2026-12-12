# One-line install (Windows):
#   powershell -NoProfile -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/zelvior/zorrow/main/scripts/install.ps1 | iex"
[CmdletBinding()] param([string]$Version = "latest")
$ErrorActionPreference = "Stop"
$api = "https://api.github.com/repos/zelvior/zorrow"
$repo = "https://github.com/zelvior/zorrow"
$arch = if ([Environment]::Is64BitOperatingSystem) { "x86_64" } else { "i686" }
$target = "$arch-pc-windows-msvc"

if ($Version -eq "latest") {
  $latest = Invoke-RestMethod "$api/releases/latest"
  $Version = $latest.tag_name.TrimStart('v')
}

$url = "$repo/releases/download/v$Version/zorrow-$Version-$target.zip"
Write-Host "Installing zorrow v$Version ($target) ..."
$tmp = Join-Path $env:TEMP "zorrow.zip"
Invoke-WebRequest $url -OutFile $tmp

$dest = if ($env:ZORROW_INSTALL_DIR) { $env:ZORROW_INSTALL_DIR } else { Join-Path $env:USERPROFILE ".local\bin" }
New-Item -ItemType Directory -Force $dest | Out-Null
Expand-Archive -Path $tmp -DestinationPath $dest -Force
Remove-Item $tmp
Write-Host "Installed $dest\zorrow.exe"
if ($env:Path -like "*$dest*") { "Try: zorrow info" } else { "Add $dest to PATH, then: zorrow info" }
