# Rebuild the same user-facing executable; never start it automatically.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$gcc='C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin\gcc.exe'
& $gcc (Join-Path $PSScriptRoot 'rbo_launcher.c') -Wall -Wextra -O2 -municode -mwindows -o (Join-Path $root 'RBO-Rebuilt.exe')
if($LASTEXITCODE -ne 0){throw 'No se pudo compilar RBO-Rebuilt.exe.'}
Write-Output 'Launcher compilado; no se inicio ninguna ventana.'
