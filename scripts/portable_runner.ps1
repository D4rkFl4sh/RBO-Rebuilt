# Generated personal packages copy this as scripts/run_current_test.ps1.
# Uses Windows PowerShell and local files only; never starts the original EXE.
param([Parameter(Mandatory=$true)][string]$SettingsFile,[switch]$PrepareOnly)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$store=Join-Path $root 'UserData'
$config=Join-Path $store 'Configuration'
$logRoot=Join-Path $store 'Logs'
$utf8=[Text.UTF8Encoding]::new($false)
$process=$null
$logging=$true
. (Join-Path $PSScriptRoot 'session_process.ps1')
trap {
 [IO.Directory]::CreateDirectory($store)|Out-Null
 if($logging){($_|Out-String)|Set-Content -LiteralPath (Join-Path $store 'launcher-error.txt') -Encoding UTF8
 [IO.File]::WriteAllText((Join-Path $store 'last-result.path'),'UserData',$utf8)}
 exit 1
}
function WriteSetting($name,$value){[IO.File]::WriteAllText((Join-Path $config $name),[string]$value,$utf8)}
$package=Get-Content -LiteralPath (Join-Path $root 'portable-package.json') -Raw -Encoding UTF8|ConvertFrom-Json
if($package.schema_version -ne 1 -or $package.source_data_policy -ne 'base_stage_scripts_and_stage_select_packed'){throw 'Paquete portable incompatible.'}
. (Join-Path $PSScriptRoot 'tester_update.ps1')
$movie=Join-Path $root 'Media/opening.avi'
if((Get-Item -LiteralPath $movie).Length -ne $package.opening_bytes){throw 'Falta el opening completo del paquete.'}
$data=Join-Path $root 'GameData'
foreach($file in $package.files){
 if($file.category -eq 'game_data'){
  $path=Join-Path $root $file.path
  if(-not(Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -ne $file.bytes){throw ('Recurso incompleto: '+$file.path)}
 }
}
$settings=Get-Content -LiteralPath $SettingsFile -Raw -Encoding UTF8|ConvertFrom-Json
if($null -ne $settings.enable_logs){if($settings.enable_logs -isnot [bool]){throw 'Configuracion de logs invalida.'};$logging=$settings.enable_logs}
$api='vulkan';if($settings.graphics_api){$api=[string]$settings.graphics_api};if($api -notin @('vulkan','d3d9','d3d11')){throw 'API no compatible.'}
if($api -eq 'd3d11' -and $package.graphics_api_version -lt 2){throw 'Este paquete todavia no incluye Direct3D 11.'}
if($api -eq 'd3d9' -and $package.graphics_api_version -lt 1){throw 'Este paquete todavia no incluye el selector de API.'}
$env:RBO_RENDER_API=$api

if($settings.resolution -notin @('640x480','800x600','1024x768','1280x720','1280x960','1440x1080','1600x900','1920x1080','2560x1440','3840x2160')){throw 'Resolucion no compatible.'}
$wide=$false;$pause=$false;$keepAspect=$true
foreach($item in @(@('native_widescreen','wide'),@('pause_on_focus_loss','pause'),@('keep_aspect_ratio','keepAspect'))){
 $value=$settings.($item[0]);if($null -ne $value){if($value -isnot [bool]){throw 'Configuracion booleana invalida.'};Set-Variable -Name $item[1] -Value $value}
}
$parts=$settings.resolution.Split('x');if($wide -and [int]$parts[0]*9 -ne [int]$parts[1]*16){throw '16:9 nativo requiere una resolucion16:9.'}
$mode='windowed';if($settings.window_mode){$mode=[string]$settings.window_mode};if($mode -notin @('windowed','fullscreen','borderless')){throw 'Modo de ventana invalido.'}
if($api -eq 'd3d9' -and ($wide -or $mode -ne 'windowed')){throw 'Direct3D9 experimental requiere Windowed y16:9 nativo desactivado.'}
$volume=100;if($null -ne $settings.volume_percent){[int]$volume=0;if(-not[int]::TryParse([string]$settings.volume_percent,[ref]$volume) -or $volume -lt 0 -or $volume -gt 100){throw 'Volumen invalido.'}}
[IO.Directory]::CreateDirectory($config)|Out-Null
if($logging){[IO.Directory]::CreateDirectory($logRoot)|Out-Null}
$lease=[IO.File]::Open((Join-Path $store '.session.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try {
 $core=Get-RboActiveCore $root $package
 $runtime=$core.path
 if((Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash -ne $core.hash){throw 'El ejecutable portable no coincide con el paquete.'}
 # Independent, content-addressed backups retain distinct save versions without
 # repeating identical copies. Live saves are never hard-linked to a backup.
 $backups=Join-Path $store 'SaveBackups';[IO.Directory]::CreateDirectory($backups)|Out-Null
 foreach($file in Get-ChildItem -LiteralPath $config -File){
  if($file.Extension -in @('.sav','.cnf','.cg') -or $file.Name -eq 'TARankingTop.sim'){
   $hash=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
   $backup=Join-Path $backups ($file.BaseName+'-'+$hash+$file.Extension)
   if(-not(Test-Path -LiteralPath $backup)){[IO.File]::Copy($file.FullName,$backup,$false)}
  }
 }
 foreach($name in @('SystemConfig.cnf','TARanking.sav')){
  $dest=Join-Path $config $name;if(-not(Test-Path -LiteralPath $dest)){[IO.File]::Copy((Join-Path $root ('Runtime/Defaults/'+$name)),$dest,$false)}
 }
 $values=New-Object 'System.Collections.Generic.List[uint32]'
 $values.Add(0);1..9|ForEach-Object{$values.Add(1)};1..9|ForEach-Object{$values.Add(0)}
 foreach($action in @('up','down','left','right','weak','strong','guard','special')){
  $scan=$settings.controls.($action).scan
  if(($scan -isnot [int] -and $scan -isnot [long]) -or $scan -lt 1 -or $scan -gt 255){throw ('Control invalido: '+$action)}
  $values.Add([uint32]$scan)
 }
 $values.Add(16);1..54|ForEach-Object{$values.Add(0)}
 $stream=New-Object IO.MemoryStream;$writer=New-Object IO.BinaryWriter($stream)
 try{foreach($value in $values){$writer.Write([uint32]$value)};$writer.Flush();[IO.File]::WriteAllBytes((Join-Path $config 'KeyConfig.cdt'),$stream.ToArray())}finally{$writer.Dispose();$stream.Dispose()}
 WriteSetting 'opening-asset.path' $movie
 WriteSetting 'prefer-packed-stage-select.txt' '1'
 WriteSetting 'prefer-packed-base-stage-scripts.txt' '1'
 WriteSetting 'display-size.txt' $settings.resolution
 WriteSetting 'native-widescreen.txt' $(if($wide){'1'}else{'0'})
 WriteSetting 'pause-on-focus-loss.txt' $(if($pause){'1'}else{'0'})
 WriteSetting 'keep-aspect-ratio.txt' $(if($keepAspect){'1'}else{'0'})
 WriteSetting 'window-mode.txt' $mode
 WriteSetting 'audio-volume-percent.txt' $volume
 if($PrepareOnly){@{prepared=$true;root=$root;data_root=$data;config_root=$config;opening=$movie;graphics_api=$api;logging_enabled=$logging;game_executed=$false}|ConvertTo-Json;return}
 if($logging){
 $run=Join-Path $logRoot (New-RboSessionName 'run' $core.version);[IO.Directory]::CreateDirectory($run)|Out-Null
 @{runtime_sha256=$core.hash;testing_sequence=$core.sequence;core_version=$core.version;source_commit=$core.commit;settings=$settings;data_root=$data;config_root=$config;scope='Personal portable base build; manual validation'}|ConvertTo-Json -Depth 6|Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
 }
 $arguments=@('--live-menu','--backend','native','--data-root',('"'+$data+'"'),'--config-root',('"'+$config+'"'),'--dirty')
 $process=Invoke-RboSession -Executable $runtime -Arguments $arguments -WorkingDirectory $root -Logging $logging -StandardOutput $(if($logging){Join-Path $run 'native.json'}else{''}) -StandardError $(if($logging){Join-Path $run 'native-errors.log'}else{''}) -ContextArgs @($settings,$core.hash,$api,$true,$core.version) -SessionScript (Join-Path $PSScriptRoot 'session_process.ps1') -RunDirectory $(if($logging){$run}else{''})
 if($logging){@{native_exit_code=$process.ExitCode;termination=$(if($process.ExitCode -eq 0){'normal'}else{'unexpected'});visual_validation='pending user'}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
 $archive=Join-Path $store 'logs.zip'
 $resultPath=Complete-RboSessionArchive -RunDirectory $run -ArchivePath $archive
 $relative=if($resultPath -eq $archive){'UserData/logs.zip'}else{'UserData/Logs/'+(Split-Path -Leaf $resultPath)}
 [IO.File]::WriteAllText((Join-Path $store 'last-result.path'),$relative,$utf8)}
 exit $process.ExitCode
}finally{if($process){$process.Dispose()};$lease.Dispose()}
