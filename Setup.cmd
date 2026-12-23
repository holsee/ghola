@echo off
setlocal
cd /d "%~dp0" || exit /b 1
call npm ci || exit /b 1
node --experimental-strip-types bootstrap.ts || exit /b 1
rustup target add wasm32-unknown-unknown || exit /b 1
cargo build --locked --release --features native || exit /b 1
set "native=target\release"
if defined CARGO_BUILD_TARGET set "native=target\%CARGO_BUILD_TARGET%\release"
for %%F in (studio inference) do copy /Y "%native%\%%F.exe" target\runtime\ >nul || exit /b 1
call npm run build || exit /b 1
target\runtime\studio.exe prepare
exit /b %errorlevel%
