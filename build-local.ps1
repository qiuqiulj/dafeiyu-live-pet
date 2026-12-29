param(
  [switch]$Release
)
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\nodejs;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:TEMP\fatfish-target"

Set-Location $PSScriptRoot
Write-Host "1/3 编译前端 (Vue 3 + TypeScript)..." -ForegroundColor Cyan
npm run build

$profileDir = if ($Release) { "release" } else { "debug" }
Write-Host "2/3 编译 Tauri v2 桌面端 ($profileDir，嵌入前端资源)..." -ForegroundColor Cyan
Push-Location "$PSScriptRoot\src-tauri"
if ($Release) {
  cargo build --offline --release --features custom-protocol
} else {
  cargo build --offline --features custom-protocol
}
Pop-Location

Write-Host "3/3 同步可执行文件与 WebView2Loader.dll 到 app/..." -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path "$PSScriptRoot\app" | Out-Null
if (Test-Path "$PSScriptRoot\app\fatfish-pet.old.exe") {
  Remove-Item -Force "$PSScriptRoot\app\fatfish-pet.old.exe" -ErrorAction SilentlyContinue
}
if (Test-Path "$PSScriptRoot\app\fatfish-pet.exe") {
  Move-Item -Force "$PSScriptRoot\app\fatfish-pet.exe" "$PSScriptRoot\app\fatfish-pet.old.exe" -ErrorAction SilentlyContinue
}
Copy-Item -Force "$env:CARGO_TARGET_DIR\$profileDir\fatfish-pet.exe" "$PSScriptRoot\app\fatfish-pet.exe"
$wv2 = Get-ChildItem "$env:CARGO_TARGET_DIR\$profileDir\build" -Recurse -Filter "WebView2Loader.dll" | Where-Object { $_.DirectoryName -like "*x64*" } | Select-Object -First 1
if ($wv2 -and -not (Test-Path "$PSScriptRoot\app\WebView2Loader.dll")) {
  Copy-Item -Force $wv2.FullName "$PSScriptRoot\app\WebView2Loader.dll"
}
Write-Host "构建完成！双击「启动大肥鱼桌宠.bat」即可运行。" -ForegroundColor Green
