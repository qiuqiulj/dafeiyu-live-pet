$ErrorActionPreference = "Stop"
$WorkspaceRoot = Split-Path -Parent $PSScriptRoot
$FeiyuRoot = Join-Path $WorkspaceRoot "feiyu-voice"
$PythonExe = Join-Path $FeiyuRoot "runtime_tts\venv\Scripts\python.exe"
$ServerDir = Join-Path $FeiyuRoot "server"
$ServerPy = Join-Path $ServerDir "feiyu_live_tts_server.py"

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host "  FeiyuVoice-CosyVoice3 Local TTS Server (127.0.0.1:9880)" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan
if (-not (Test-Path $PythonExe)) {
    throw "Python venv not found: $PythonExe"
}
Set-Location $ServerDir
& $PythonExe $ServerPy --host 127.0.0.1 --port 9880 --style cute
