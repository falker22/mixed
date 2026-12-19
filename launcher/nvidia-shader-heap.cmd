@echo off
rem NVIDIA cards only. Sets the driver's shader heap to 2048 MB for mixed.exe
rem (a driver profile named "Clancy (shader heap)"), against the "Device Lost"
rem (0x887A0005) crashes the driver's 512 MB can give after a while.
rem Right-click this file > Run as administrator. Once is enough.
rem
rem Placas NVIDIA. Ajusta o espaco de shaders do driver para 2048 MB, so para o
rem mixed.exe, contra os crashes "Device Lost" (0x887A0005). Clique com o botao
rem direito neste arquivo > Executar como administrador. Uma vez basta.
net session >nul 2>&1
if errorlevel 1 (
    echo Run this file as administrator: right-click it ^> Run as administrator.
    echo Rode este arquivo como administrador: botao direito ^> Executar como administrador.
    echo.
    pause
    exit /b 1
)
"%~dp0bin\mixed.exe" nv-profile --mb 2048
echo.
pause
