@echo off
cd /d "%~dp0mod"
echo Building the Crystal mod. Needs Java 25 (JDK), see README.md.
call gradlew.bat build --no-daemon > build-log.txt 2>&1
if errorlevel 1 (
  type build-log.txt
  echo.
  echo Build failed. Send mod\build-log.txt to Claude.
  pause
  exit /b 1
)
copy /y "build\libs\cookie-client-mod-2.3.0.jar" "..\cookie-client-mod.jar" >nul
echo.
echo Done! Start the launcher with START.bat and press Launch.
pause
