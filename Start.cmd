@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not defined GHOLA_PORT set "GHOLA_PORT=18658"
for %%F in (public\motion.bin public\generated\app.js public\generated\ghola.wasm public\generated\basis.bin target\inference.exe target\ghola.dll) do if not exist %%F (
 echo Run Setup.cmd first.
 exit /b 1
)
.venv\Scripts\python.exe -B server.py
exit /b %errorlevel%
