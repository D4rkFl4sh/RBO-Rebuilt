# Select a materialized, verified own runtime. Existing launchers keep working.
param([Parameter(Mandatory=$true)][string]$BuildDirectory,
      [ValidateSet('title_menu','start_scene')][string]$TestGoal='title_menu',[switch]$Retain,[switch]$Rollback,[string]$GameExecutable)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$out=(Resolve-Path -LiteralPath (Join-Path $root 'out')).Path
$build=(Resolve-Path -LiteralPath (Join-Path $root $BuildDirectory)).Path
if(-not $build.StartsWith(($out+[IO.Path]::DirectorySeparatorChar),[StringComparison]::OrdinalIgnoreCase)){throw 'El build debe estar bajoout.'}
foreach($leaf in @($build,(Join-Path $build 'build-manifest.json'),(Join-Path $build 'target/debug/rbo-bounded-init.exe'),(Join-Path $build 'local-config/SystemConfig.cnf'),(Join-Path $build 'local-config/TARanking.sav'))){
 $item=Get-Item -LiteralPath $leaf
 $cursor=$item
 while($cursor -and $cursor.FullName -ne $root){
  if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'La build contiene rutas enlazadas.'}
  $cursor=if($cursor -is [IO.DirectoryInfo]){$cursor.Parent}else{$cursor.Directory}
 }
 if(-not $cursor){throw 'Build fuera del proyecto.'}
}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8|ConvertFrom-Json
$exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
$hash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if($manifest.activation_ready -eq $false -or $manifest.profile -ne 'title-frame' -or $hash -ne $manifest.compilation_storage.executable_sha256){throw 'Build no verificado.'}
if($GameExecutable -and (Get-FileHash -LiteralPath $GameExecutable -Algorithm SHA256).Hash -ine $manifest.source_sha256){
 throw 'La build requiere otra copia original.'
}
$folder=Join-Path $out 'launcher';New-Item -ItemType Directory -Path $folder -Force|Out-Null
$relative=$build.Substring($root.Length+1).Replace('\','/')
$productVersion = if ($manifest.product_version) {
 & (Join-Path $PSScriptRoot 'project_version.ps1') -VersionToValidate $manifest.product_version
} else { & (Join-Path $PSScriptRoot 'project_version.ps1') }
$selection=Join-Path $folder 'current-build.json'
$temporary=Join-Path $folder ('current-'+[Guid]::NewGuid().ToString('N')+'.tmp')
$runtimeLease=$null
try {
 $sessionRoot=Join-Path $out 'manual-tests'
 if(Test-Path -LiteralPath $sessionRoot -PathType Container){
  $runtimeLease=[IO.File]::Open((Join-Path $sessionRoot '.visual-test.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
 }
 if(Get-Process -Name rbo-bounded-init -ErrorAction SilentlyContinue){throw 'Cierra el juego antes de seleccionar una build.'}
 if($Rollback){
  $python='C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe'
  $eligible=& $python -B (Join-Path $PSScriptRoot 'prepare_build_retention.py') --list
  if($LASTEXITCODE -or (($eligible|ConvertFrom-Json).build -notcontains $relative)){throw 'Build fuera del historial activo o dañada.'}
  $old=Get-Content -LiteralPath $selection -Raw | ConvertFrom-Json
  $oldManifest=Get-Content -LiteralPath (Join-Path $root ($old.build+'/build-manifest.json')) -Raw | ConvertFrom-Json
  if($manifest.source_sha256 -ne $oldManifest.source_sha256 -or $manifest.source_data_policy -ne $oldManifest.source_data_policy){
   throw 'La build no comparte el perfil de datos actual.'
  }
 }
 $originalSource=if($GameExecutable){(Resolve-Path -LiteralPath $GameExecutable).Path}
 if(!$originalSource -and (Test-Path -LiteralPath $selection)){ $originalSource=(Get-Content -LiteralPath $selection -Raw|ConvertFrom-Json).original_executable }
 $text=@{original_executable=$originalSource;build=$relative;build_id=$build.Split([IO.Path]::DirectorySeparatorChar)[-1];product_version=$productVersion;executable_sha256=$hash;test_goal=$TestGoal;visual_acceptance='pending user';selected_on=(Get-Date -Format o)}|ConvertTo-Json
 [IO.File]::WriteAllText($temporary,$text,[Text.UTF8Encoding]::new($false))
 if([IO.File]::Exists($selection)){
  [IO.File]::Replace($temporary,$selection,(Join-Path $folder 'previous-selection.json'))
 }else{[IO.File]::Move($temporary,$selection)}
 Write-Output ('Build seleccionado: '+$relative)
 if($Retain -and -not $Rollback){
  try { & (Join-Path $PSScriptRoot 'retain_builds.ps1') -Apply } catch { Write-Warning ('Build retention deferred: '+$_.Exception.Message) }
 }
}finally{
 if($runtimeLease){$runtimeLease.Dispose()}
 if([IO.File]::Exists($temporary)){[IO.File]::Delete($temporary)}
}
