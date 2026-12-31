@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Rust was not found. See README.md, step 1. & pause & exit /b 1)
rem The mod is built into the .exe, so it has to exist before the launcher is built.
if not exist cookie-client-mod.jar (
  where java >nul 2>nul && call BUILD-MOD.bat
  cd /d "%~dp0"
)
echo Building Crystal Client, the first time takes a few minutes...
cargo build --release || (echo. & echo Build failed. Copy the text above and send it to Claude. & pause & exit /b 1)
start "" "target\release\cookie-client.exe"
