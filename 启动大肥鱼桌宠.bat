@echo off
cd /d "%~dp0"
if not exist "%~dp0app\fatfish-pet.exe" (
  echo app\fatfish-pet.exe not found. Please run build-local.ps1 first.
  pause
  exit /b 1
)
start "" /D "%~dp0" "%~dp0app\fatfish-pet.exe"
