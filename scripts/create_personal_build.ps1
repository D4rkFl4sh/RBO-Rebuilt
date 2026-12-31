# Local build assistant. Original installation is input only and is never run.
param([switch]$Recompile,[switch]$SkipPortable,[switch]$ValidateOnly,[switch]$SkipCharacterExport,[switch]$PublicUpdates,[string]$ProductVersion,[ValidateSet('create','update')][string]$PortableOperation='update',[string]$GameExecutable='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG\rbo.exe',[string]$BuildParent,[scriptblock]$ReportProgress)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$python='C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe'
if(-not(Test-Path -LiteralPath $python)){throw 'Falta la herramienta de construccion de este proyecto.'}
$selection=Get-Content -LiteralPath (Join-Path $root 'out/launcher/current-build.json') -Raw -Encoding UTF8|ConvertFrom-Json
$build=Join-Path $root $selection.build
$versionScript = Join-Path $PSScriptRoot 'project_version.ps1'
$version = if ($PSBoundParameters.ContainsKey('ProductVersion')) {
    & $versionScript -VersionToValidate $ProductVersion
} else { & $versionScript -SelectedBuild }
if($SkipPortable -and -not $Recompile){throw 'Crear solo una build requiere recompilar.'}
if($BuildParent -and !$Recompile){throw 'El destino personalizado requiere recompilar.'}
if($Recompile){
 . (Join-Path $PSScriptRoot 'builder_actions.ps1')
 if(!$BuildParent){$BuildParent=Join-Path $root 'out/f4-startup'}
 $parent=Get-RboBuildParent $root $BuildParent $GameExecutable
}
if($ValidateOnly){@{project=$root;destination=$(if($SkipPortable){$parent}else{Join-Path $root 'Portable'});selected_build=$build;recompile=[bool]$Recompile;portable=(-not $SkipPortable);game_executed=$false}|ConvertTo-Json;return}
Push-Location $root
try{
 if($Recompile){
  $drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($root))
  $currentSize=(Get-Item -LiteralPath (Join-Path $build 'target/debug/rbo-bounded-init.exe')).Length
  $required=[Math]::Max(2GB, $currentSize * 3)
  if($drive.AvailableFreeSpace -lt $required){throw "Espacio inferior al estimado ($required bytes). La build actual se conserva."}
  $previous=$build
  $name='personal-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8)
  $relative=[IO.Path]::GetRelativePath($root,(Join-Path $parent $name))
  Write-Host 'Compilando el codigo actual. Esto puede tardar varios minutos.'
  # Development only. A normal build never silently switches to training.
  $guestTuning=@{}
  if($SkipPortable -and $env:RBO_GUEST_PGO -in @('train','use')){
    $session=if($env:RBO_GUEST_PGO_SESSION){$env:RBO_GUEST_PGO_SESSION}else{'gameplay'}
    if($session -notmatch '^[a-zA-Z0-9_-]{1,48}$'){throw 'Invalid PGO session name.'}
    $guestTuning=@{GuestPgo=$env:RBO_GUEST_PGO;GuestTrainingSession=$session}
    Write-Host "RBO_PGO mode=$env:RBO_GUEST_PGO session=$session"
  }
  & (Join-Path $PSScriptRoot 'build_initialization.ps1') @guestTuning -GameExecutable $GameExecutable -OutputDirectory $relative -Profile title-frame -OptimizeProbe -OptimizationLevel 3 -ProductVersion $version -SourceDataPolicy base_stage_scripts_and_stage_select_packed -BuildOnly -ReportProgress $ReportProgress
  if($ReportProgress){& $ReportProgress 90 'Verifying the build'}
  $build=Join-Path $root $relative
  $config=Join-Path $build 'local-config';[IO.Directory]::CreateDirectory($config)|Out-Null
  foreach($name in @('SystemConfig.cnf','TARanking.sav')){[IO.File]::Copy((Join-Path $previous ('local-config/'+$name)),(Join-Path $config $name),$true)}
  $check=& (Join-Path $build 'target/debug/rbo-bounded-init.exe') --check-artifact
  if($LASTEXITCODE -ne 0 -or -not($check|ConvertFrom-Json).artifact_verified){throw 'La comprobacion del ejecutable construido fallo.'}
  $artifactManifest=Join-Path $build 'build-manifest.json'
  $artifact=Get-Content -LiteralPath $artifactManifest -Raw -Encoding utf8|ConvertFrom-Json
  $artifact|Add-Member -NotePropertyName activation_ready -NotePropertyValue $true -Force
  $manifestDraft=Join-Path $build ('verified-'+[Guid]::NewGuid().ToString('N')+'.tmp')
  try{
   [IO.File]::WriteAllText($manifestDraft,($artifact|ConvertTo-Json -Depth 40),[Text.UTF8Encoding]::new($false))
   [IO.File]::Replace($manifestDraft,$artifactManifest,[NullString]::Value)
  }finally{if([IO.File]::Exists($manifestDraft)){[IO.File]::Delete($manifestDraft)}}
  if($ReportProgress){& $ReportProgress 97 'Activating the verified build'}
  & (Join-Path $PSScriptRoot 'set_current_build.ps1') -BuildDirectory $relative -TestGoal start_scene -GameExecutable $GameExecutable -Retain
 }
 if($SkipPortable){Write-Host ('Build creada y seleccionada: '+$build);return}
 Write-Host 'Preparando Portable y verificando los archivos. UserData se conserva al actualizar.'
 if(!$PublicUpdates){
  $env:CARGO_HOME='C:\Decompiler\Projects\tools\rbo-native\rust\cargo'
  $env:RUSTUP_HOME='C:\Decompiler\Projects\tools\rbo-native\rust\rustup'
  & (Join-Path $env:CARGO_HOME 'bin/cargo.exe') +1.100.0 build --release --locked --offline -p rbo-update --target-dir out/update-tools
  if($LASTEXITCODE -ne 0){throw 'No se pudo construir el actualizador.'}
 }
 $portableArgs=@((Join-Path $PSScriptRoot 'build_portable.py'),'--build',$build,'--product-version',$version,'--destination',(Join-Path $root 'Portable'),'--game-root',(Split-Path -Parent $GameExecutable))
 $channelPolicy=Join-Path $root '.updates/testing/update-policy.json'
 if($PublicUpdates){$portableArgs+='--public-updates'}
 elseif(-not $env:RBO_PORTABLE_GIT_ROOT -and (Test-Path -LiteralPath $channelPolicy)){
  $policy=Get-Content -LiteralPath $channelPolicy -Raw -Encoding UTF8 | ConvertFrom-Json
  if($policy.endpoint -ceq 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){
   # The desktop Builder may have neither Git in PATH nor permission to
   # enumerate WindowsApps. Resolve installed packages through the Windows API.
   . (Join-Path $PSScriptRoot 'github_testing.ps1')
   $git=Find-RboChannelGit
   $portableArgs+=@('--git-root',(Split-Path -Parent (Split-Path -Parent $git)))
  }
 }
 if($PortableOperation -eq 'update'){$portableArgs+='--update'}
 if($SkipCharacterExport){$portableArgs+='--skip-character-export'}
 & $python @portableArgs
 if($LASTEXITCODE -ne 0){throw 'No se pudo terminar el paquete portable; revisa el mensaje anterior.'}
 Write-Host ('Portable preparado: '+(Join-Path $root 'Portable'))
 Write-Host 'Abre RBO-Rebuilt.exe dentro de esa carpeta. La prueba visual sigue siendo manual.'
}finally{Pop-Location}
