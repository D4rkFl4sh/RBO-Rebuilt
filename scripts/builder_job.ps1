param([Parameter(Mandatory=$true)][ValidateSet('build','portable','both','update-dev','create-portable')][string]$Mode,
 [Parameter(Mandatory=$true)][string]$GameExecutable,[Parameter(Mandatory=$true)][string]$JobDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'builder_actions.ps1')
$job=(Resolve-Path -LiteralPath $JobDirectory).Path
$jobs=[IO.Path]::GetFullPath((Join-Path $root 'out/builder-jobs'))
if(-not $job.StartsWith($jobs+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Carpeta de trabajo no valida.'}
$lease=$null;$code=1
try {
 $lease=[IO.File]::Open((Join-Path $jobs '.builder.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
 if(Get-Process -Name rbo-bounded-init,cargo,rustc -ErrorAction SilentlyContinue){throw 'Cierra el juego o espera a que termine la otra compilacion antes de construir.'}
 if(-not(Test-Path -LiteralPath $GameExecutable -PathType Leaf)){throw 'Selecciona rbo.exe del juego base.'}
 if([IO.Path]::GetFileName($GameExecutable) -ine 'rbo.exe'){throw 'El ejecutable debe ser rbo.exe del juego base.'}
 if($Mode -eq 'portable' -and -not(Test-Path -LiteralPath (Join-Path $root 'Portable/portable-package.json') -PathType Leaf)){throw 'No existe un Portable para actualizar. Usa Create Portable build.'}
 $params=@{GameExecutable=$GameExecutable}
 $alreadyCurrent=$Mode -eq 'update-dev' -and (Test-DevBuildCurrent $root $GameExecutable)
 if($Mode -in @('build','both','update-dev')){$params.Recompile=$true}
 if($Mode -in @('build','update-dev')){$params.SkipPortable=$true}
 if($Mode -eq 'create-portable'){$params.PortableOperation='create'}
 if($alreadyCurrent){Write-Output 'La build de desarrollo ya contiene el codigo actual.'}else{& (Join-Path $PSScriptRoot 'create_personal_build.ps1') @params}
 $code=0
 @{success=$true;mode=$Mode;already_current=$alreadyCurrent;selection=(Get-Content -LiteralPath (Join-Path $root 'out/launcher/current-build.json') -Raw|ConvertFrom-Json);portable=$(if($Mode -notin @('build','update-dev')){Join-Path $root 'Portable'}else{$null});game_executed=$false}|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
}catch{
 Write-Error $_ -ErrorAction Continue
 @{success=$false;mode=$Mode;message=$_.Exception.Message;game_executed=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
}finally{if($lease){$lease.Dispose()}}
exit $code
