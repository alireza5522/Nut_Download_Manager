@echo off
setlocal
cd /d "%~dp0"
echo Nut Download Manager - browser connection for this Windows account
echo 1 Chrome   2 Firefox   3 Edge   4 Brave   5 Chromium   6 Vivaldi   7 Opera
choice /c 1234567 /n /m "Select browser: "
set "index=%errorlevel%"
set "name="
for %%B in (Chrome Firefox Edge Brave Chromium Vivaldi Opera) do call :next %%B
if not defined name exit /b 1
choice /c CD /m "Connect (C) or Disconnect (D)"
if errorlevel 2 (set "mode=-Disconnect") else (set "mode=")
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0connect.ps1" -Browser "%name%" %mode%
if errorlevel 1 (echo Connection setup failed.) else (echo Done.)
pause
exit /b
:next
set /a index-=1 >nul
if "%index%"=="0" set "name=%1"
exit /b
