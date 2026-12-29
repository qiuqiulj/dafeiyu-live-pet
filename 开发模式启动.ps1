$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\nodejs;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:TEMP\fatfish-target"
Set-Location $PSScriptRoot
npx tauri dev
