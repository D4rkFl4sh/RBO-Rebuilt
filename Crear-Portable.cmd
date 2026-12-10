@echo off
echo RBO-Native - Crear o actualizar Portable
echo.
echo 1. Preparar Portable con la build actual
echo 2. Recompilar el codigo actual y preparar Portable
echo 0. Salir
choice /C 120 /N /M "Selecciona 1, 2 o 0: "
if errorlevel 3 exit /b 0
if errorlevel 2 goto compile
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\create_personal_build.ps1"
goto finished
:compile
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\create_personal_build.ps1" -Recompile
:finished
pause
