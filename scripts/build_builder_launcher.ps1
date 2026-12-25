$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
& 'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin\gcc.exe' (Join-Path $PSScriptRoot 'builder_launcher.c') -Wall -Wextra -Werror -O2 -municode -mwindows -o (Join-Path $root 'RBO-Rebuilt-Builder.exe')
if($LASTEXITCODE -ne 0){throw 'No se pudo compilar RBO-Rebuilt Builder.'}
Write-Output 'RBO-Rebuilt-Builder.exe creado; no se abrio la interfaz.'
