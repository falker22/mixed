@echo off
setlocal
title Clancy - Series X (Keyboard + Mouse)
set "MIXED_ROOT=%~dp0"
if "%MIXED_ROOT:~-1%"=="\" set "MIXED_ROOT=%MIXED_ROOT:~0,-1%"

if not exist "%MIXED_ROOT%\game-dir.txt" (
    echo ERROR: game-dir.txt not found!
    echo Please run 1-Select-Game-Folder.bat first to choose your game folder.
    pause
    exit /b 1
)

rem game-dir.txt is UTF-8 (written by 1-Select-Game-Folder.bat): read it with code page 65001, then restore.
set "MIXED_OLD_CP="
for /f "tokens=2 delims=:." %%c in ('chcp') do set /a "MIXED_OLD_CP=%%c"
chcp 65001 >nul
set /p "MIXED_GAME_DIR="<"%MIXED_ROOT%\game-dir.txt"
if defined MIXED_OLD_CP chcp %MIXED_OLD_CP% >nul
set "MIXED_GAME_DIR=%MIXED_GAME_DIR:"=%"
if "%MIXED_GAME_DIR:~-1%"=="\" set "MIXED_GAME_DIR=%MIXED_GAME_DIR:~0,-1%"
set "MIXED_GAME_EXE=%MIXED_GAME_DIR%\game_scarlett_master.exe"

if not exist "%MIXED_GAME_EXE%" (
    echo ERROR: game_scarlett_master.exe not found at:
    echo   %MIXED_GAME_EXE%
    echo Please re-run 1-Select-Game-Folder.bat and pick the correct folder.
    pause
    exit /b 1
)

if not exist "%MIXED_ROOT%\cache" mkdir "%MIXED_ROOT%\cache"
if not exist "%MIXED_ROOT%\data" mkdir "%MIXED_ROOT%\data"
if not exist "%MIXED_ROOT%\logs" mkdir "%MIXED_ROOT%\logs"
if not exist "%MIXED_ROOT%\mods" mkdir "%MIXED_ROOT%\mods"

set "MIXED_CACHE_DIR=%MIXED_ROOT%\cache"
set "MIXED_DATA_DIR=%MIXED_ROOT%\data"
set "MIXED_DLSS_PATH=%MIXED_ROOT%\bin\dlss"
set "MIXED_FSR_PATH=%MIXED_ROOT%\bin\fsr"
set "MIXED_SHADER_REPLACE=%MIXED_ROOT%\bin\shader-replace"
set "MIXED_CONTROLS=mnk"
set "MIXED_CONTROLS_INI=%MIXED_ROOT%\controls.ini"
set "MIXED_PROMPTS=keys"
set "MIXED_MOUSE_CAMERA=direct"
set "MIXED_KEYBOARD_DRIVING=1"
set "MIXED_VEHICLE_AUTO_CENTER=0"
set "MIXED_DISPLAY_MODE=borderless"
set "MIXED_PRELOAD_THREADS=high"

echo Starting Clancy (Series X, Keyboard + Mouse)...
echo Game:     %MIXED_GAME_DIR%
echo Mode:     Keyboard + Mouse (PC key prompts, direct 1:1 mouse, keyboard driving)
echo Data:     %MIXED_DATA_DIR%
echo Cache:    %MIXED_CACHE_DIR%
echo In-game:  F10 = Settings, F9 = Overlay, F7 = 1st-Person, Alt+Enter = Fullscreen
echo.

pushd "%MIXED_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$log = Join-Path (Join-Path $env:MIXED_ROOT 'logs') ('clancy-seriesx-kbm-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date)); Write-Host ('Log: ' + $log); & (Join-Path $env:MIXED_ROOT 'bin\clancy.exe') run $env:MIXED_GAME_EXE --console series-x --execute 2>&1 | Tee-Object -LiteralPath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" (
    echo.
    echo Clancy ended with code %RC%. Bundling the logs for a bug report:
    "%MIXED_ROOT%\bin\clancy.exe" zip-logs
    echo Attach the zip named above to your report. Review it for personal information first.
    pause
)
exit /b %RC%