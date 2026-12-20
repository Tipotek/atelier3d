@echo off
setlocal
set "PREFIX=%~dp0"
if "%PREFIX:~-1%"=="\" set "PREFIX=%PREFIX:~0,-1%"
if not defined ATELIER_IMAGE_BACKEND set "ATELIER_IMAGE_BACKEND=horde"
if not defined ATELIER_TEXT_BACKEND set "ATELIER_TEXT_BACKEND=mock"
if not defined ATELIER_MESH_BACKEND set "ATELIER_MESH_BACKEND=triposr"
if not defined ATELIER_TRIPOSR_DIR set "ATELIER_TRIPOSR_DIR=%LOCALAPPDATA%\Atelier3D\triposr"
if not defined ATELIER_TRIPOSR_SCRIPT set "ATELIER_TRIPOSR_SCRIPT=%PREFIX%\share\tools\triposr_cpu.py"
if not defined ATELIER_TRIPOSR_RES set "ATELIER_TRIPOSR_RES=128"
if not defined ATELIER_PYTHON set "ATELIER_PYTHON=python"
if not defined ATELIER_SCULTA_BIN set "ATELIER_SCULTA_BIN=%PREFIX%\bin\sculta.exe"
if not exist "%USERPROFILE%\Atelier3D" mkdir "%USERPROFILE%\Atelier3D"
cd /d "%USERPROFILE%\Atelier3D"
echo Atelier3D : http://localhost:3003  (donnees : %USERPROFILE%\Atelier3D\projects)
echo   image=%ATELIER_IMAGE_BACKEND%  3D=%ATELIER_MESH_BACKEND%  texte=%ATELIER_TEXT_BACKEND%
start "" cmd /c "timeout /t 2 >nul & start http://localhost:3003"
"%PREFIX%\bin\atelier3d.exe" serve --port 3003
