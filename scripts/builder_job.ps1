param([Parameter(Mandatory=$true)][ValidateSet('build','portable','both','update-dev','create-portable','updater-patch','release','update-github')][string]$Mode,
 [switch]$IncludeGit,[string]$GameExecutable,[Parameter(Mandatory=$true)][string]$JobDirectory,[string]$ProductVersion,[switch]$SkipCharacterExport,[string]$BuildParent)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'builder_actions.ps1')
$job=(Resolve-Path -LiteralPath $JobDirectory).Path
$jobs=[IO.Path]::GetFullPath((Join-Path $root 'out/builder-jobs'))
if(-not $job.StartsWith($jobs+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Carpeta de trabajo no valida.'}
$lease=$null;$code=1
try {
 $lease=[IO.File]::Open((Join-Path $jobs '.builder.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
 if($Mode -eq 'update-github'){
  . (Join-Path $PSScriptRoot 'sync_portable_channel.ps1')
  Publish-SelectedGithubUpdate $root
  @{success=$true;mode=$Mode;game_executed=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
  $code=0
  exit 0
 }
 if($Mode -eq 'release'){
  $version=& (Join-Path $PSScriptRoot 'project_version.ps1') -VersionToValidate $ProductVersion
  $folder=Join-Path $root 'Release'
  [void][IO.Directory]::CreateDirectory($folder)
  $base="RBO-Rebuilt-v$version"
  $destination=Join-Path $folder "$base.exe"
  $revision=1
  while([IO.File]::Exists($destination) -or [IO.File]::Exists([IO.Path]::ChangeExtension($destination,'pending'))){
   $revision++
   $destination=Join-Path $folder "$base-r$revision.exe"
  }
  $python=Join-Path $root '../tools/rbo-native/python/Scripts/python.exe'
  & $python -B (Join-Path $PSScriptRoot 'build_standalone_installer.py') --local-version $version --destination $destination
  if($LASTEXITCODE -or !(Test-Path -LiteralPath $destination -PathType Leaf)){throw 'No se pudo crear el release local.'}
  @{success=$true;mode=$Mode;release=$destination;version=$version;game_executed=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
  exit 0
 }
 if($Mode -eq 'updater-patch'){
  $options=@()
  if($IncludeGit){$options+='--include-git'}
  & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' -B (Join-Path $PSScriptRoot 'create_updater_patch.py') @options
  if($LASTEXITCODE){throw 'No se pudo crear el parche de migracion.'}
  @{success=$true;mode=$Mode;game_executed=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
  exit 0
 }
 if(Get-Process -Name rbo-bounded-init,cargo,rustc -ErrorAction SilentlyContinue){throw 'Cierra el juego o espera a que termine la otra compilacion antes de construir.'}
 if(-not(Test-Path -LiteralPath $GameExecutable -PathType Leaf)){throw 'Selecciona rbo.exe del juego base.'}
 if([IO.Path]::GetFileName($GameExecutable) -ine 'rbo.exe'){throw 'El ejecutable debe ser rbo.exe del juego base.'}
 if($Mode -eq 'create-portable' -and (Test-Path -LiteralPath (Join-Path $root 'Portable/portable-package.json') -PathType Leaf)){
  throw 'Ya existe un Portable. Usa Update Portable build para conservar UserData.'
 }
 if($Mode -eq 'portable' -and -not(Test-Path -LiteralPath (Join-Path $root 'Portable/portable-package.json') -PathType Leaf)){throw 'No existe un Portable para actualizar. Usa Create Portable build.'}
 if($Mode -in @('portable','create-portable','both')){
  $policyPath=Join-Path $root '.updates/testing/update-policy.json'
  if(-not (Test-Path -LiteralPath $policyPath -PathType Leaf) -or (Get-Content -LiteralPath $policyPath -Raw | ConvertFrom-Json).endpoint -cne 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){
   throw 'Configura el canal GitHub de testers antes de preparar el Portable.'
  }
  if(-not (Test-Path -LiteralPath (Join-Path $root '.updates/testing/shared_ed25519') -PathType Leaf)){
   throw 'Falta la clave privada compartida de testers en .updates/testing/shared_ed25519. Configurala una sola vez en el equipo de desarrollo.'
  }
 }
 $versionScript = Join-Path $PSScriptRoot 'project_version.ps1'
 $selectedVersion = & $versionScript -SelectedBuild
 $version = if ($PSBoundParameters.ContainsKey('ProductVersion')) {
  & $versionScript -VersionToValidate $ProductVersion
 } else { $selectedVersion }
 $params=@{GameExecutable=$GameExecutable;ProductVersion=$version}
 if($BuildParent){
  if($Mode -ne 'build'){throw 'El destino personalizado solo se usa al recompilar.'}
  $params.BuildParent=Get-RboBuildParent $root $BuildParent $GameExecutable
  $params.ReportProgress={
   param($percent,$phase)
   Write-Output "RBO_BUILD_PROGRESS|$percent|$phase"
  }
 }
 $alreadyCurrent=$Mode -eq 'update-dev' -and $version -ceq $selectedVersion -and (Test-DevBuildCurrent $root $GameExecutable)
 if($Mode -in @('build','both','update-dev')){$params.Recompile=$true}
 if($Mode -in @('build','update-dev')){$params.SkipPortable=$true}
 if($Mode -eq 'create-portable'){$params.PortableOperation='create'}
 if($SkipCharacterExport){$params.SkipCharacterExport=$true}
 if($Mode -eq 'portable'){
  . (Join-Path $PSScriptRoot 'sync_portable_channel.ps1')
  $null=Save-TestingBase $root
 }
 if($alreadyCurrent){Write-Output 'La build de desarrollo ya contiene el codigo actual.'}else{& (Join-Path $PSScriptRoot 'create_personal_build.ps1') @params}
 if($Mode -in @('portable','create-portable','both')){
  & (Join-Path $root 'Portable/Verify-Portable.ps1')
  . (Join-Path $PSScriptRoot 'sync_portable_channel.ps1')
  $null=Save-TestingBase $root
 }
 $code=0
 @{success=$true;mode=$Mode;already_current=$alreadyCurrent;selection=(Get-Content -LiteralPath (Join-Path $root 'out/launcher/current-build.json') -Raw|ConvertFrom-Json);portable=$(if($Mode -notin @('build','update-dev')){Join-Path $root 'Portable'}else{$null});game_executed=$false}|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
}catch{
 Write-Error $_ -ErrorAction Continue
 @{success=$false;mode=$Mode;message=$_.Exception.Message;game_executed=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $job 'result.json') -Encoding UTF8
}finally{if($lease){$lease.Dispose()}}
exit $code
