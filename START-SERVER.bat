@echo off
cd /d "%~dp0server"
where python >nul 2>nul || (echo Python was not found. Install it from https://python.org & pause & exit /b 1)
echo Crystal server on this PC. Keep this window open.
echo To make a code, open a second window here and run:  python server.py code WELCOME --cookies 50 --uses 100
python server.py serve
pause
