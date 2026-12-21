@echo off
setlocal
cd /d "%~dp0"
set "APP=%~dp0dist\Osbridge.exe"
if not exist "%APP%" set "APP=%~dp0src-tauri\target\release\osbridge-windows.exe"
if exist "%APP%" (
  start "Osbridge" "%APP%"
  exit /b 0
)
cd /d "%~dp0src-tauri"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust stable is required. Install it with rustup from https://rustup.rs/.
  pause
  exit /b 1
)
cargo run --locked
endlocal
