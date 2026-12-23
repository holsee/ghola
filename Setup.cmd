@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not exist ".venv\Scripts\python.exe" (
  py -3.12 -m venv .venv || exit /b 1
)
.venv\Scripts\python.exe -m pip install -r requirements.txt || exit /b 1
cargo build --release --features native --bin inference || exit /b 1
copy /Y target\release\inference.exe target\inference.exe >nul || exit /b 1
.venv\Scripts\python.exe -B prepare.py || exit /b 1
call npm ci || exit /b 1
call npm run build
exit /b %errorlevel%
