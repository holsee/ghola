@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not defined GHOLA_PORT set "GHOLA_PORT=18658"
if not exist public\motion.bin (
 echo Run Setup.cmd first.
 exit /b 1
)
.venv\Scripts\python.exe -B server.py
exit /b %errorlevel%
