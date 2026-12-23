@echo off
setlocal
cd /d "%~dp0" || exit /b 1
for %%F in (public\motion.bin public\generated\app.js public\generated\ghola.wasm public\generated\basis.bin public\generated\fast.bin target\runtime\studio.exe) do if not exist %%F (
 echo Run Setup.cmd first.
 exit /b 1
)
target\runtime\studio.exe
exit /b %errorlevel%
