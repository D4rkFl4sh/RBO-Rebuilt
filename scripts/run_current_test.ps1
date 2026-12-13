# Stable launcher runner; current-build.json selects the runtime, no new launcher EXE needed.
param([Parameter(Mandatory=$true)][string]$SettingsFile)
$ErrorActionPreference='Stop'
$enableLogs=$true
. (Join-Path $PSScriptRoot 'session_process.ps1')
$root=Split-Path -Parent $PSScriptRoot
trap {
 $folder=Join-Path $root 'out/launcher'
 New-Item -ItemType Directory -Path $folder -Force | Out-Null
 if($enableLogs){($_|Out-String)|Set-Content -LiteralPath (Join-Path $folder 'launcher-error.txt') -Encoding UTF8
 [IO.File]::WriteAllText((Join-Path $folder 'last-result.path'),$folder,[Text.UTF8Encoding]::new($false))}
 exit 1
}
$selection=Get-Content -LiteralPath (Join-Path $root 'out/launcher/current-build.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$coreVersion=if($selection.product_version){[string]$selection.product_version}else{& (Join-Path $PSScriptRoot 'project_version.ps1')}
if ($selection.test_goal -eq 'start_scene') {
    $testScope='Manual Start Game initial scene; character selection/gameplay pending user verification'
} else {
    $testScope='Manual live base title/menu candidate; no gameplay or expansion acceptance'
}
$build=Join-Path $root $selection.build
$settings=Get-Content -LiteralPath $SettingsFile -Raw -Encoding UTF8 | ConvertFrom-Json
if($null -ne $settings.enable_logs){if($settings.enable_logs -isnot [bool]){throw 'Logs debe ser verdadero o falso.'};$enableLogs=$settings.enable_logs}
$api='vulkan';if($settings.graphics_api){$api=[string]$settings.graphics_api};if($api -notin @('vulkan','d3d9','d3d11')){throw 'API no compatible.'};$env:RBO_RENDER_API=$api

$nativeWide=$false
if($null -ne $settings.native_widescreen){if($settings.native_widescreen -isnot [bool]){throw '16:9 debe ser verdadero o falso.'};$nativeWide=$settings.native_widescreen}
$windowMode='windowed';if($settings.window_mode){$windowMode=[string]$settings.window_mode};if($windowMode -notin @('windowed','fullscreen','borderless')){throw 'Modo de ventana invalido.'}
if($nativeWide){$parts=$settings.resolution.Split('x');if($parts.Length -ne 2 -or [int]$parts[0]*9 -ne [int]$parts[1]*16){throw '16:9 requiere una resolucion panoramica.'}}
$volumePercent=100
$showFps=$false
$pauseFocus=$false
if($null -ne $settings.pause_on_focus_loss){if($settings.pause_on_focus_loss -isnot [bool]){throw 'Pausar al perder el foco debe ser verdadero o falso.'};$pauseFocus=$settings.pause_on_focus_loss}
if($null -ne $settings.show_fps){
 if($settings.show_fps -isnot [bool]){throw 'Mostrar FPS debe ser verdadero o falso.'}
 $showFps=$settings.show_fps
}
if($null -ne $settings.volume_percent){
 [int]$parsedVolume=0
 if(-not [int]::TryParse([string]$settings.volume_percent,[ref]$parsedVolume) -or $parsedVolume -lt 0 -or $parsedVolume -gt 100){throw 'El volumen debe estar entre 0 y 100.'}
 $volumePercent=$parsedVolume
}
$data='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG'
$assetInfo=Get-Content -LiteralPath (Join-Path $root 'out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$prepared=$assetInfo.asset
if((Get-FileHash -LiteralPath $prepared -Algorithm SHA256).Hash.ToLowerInvariant() -ne $assetInfo.asset_sha256){throw 'La copia preparada no coincide con el manifiesto.'}
if((Get-FileHash -LiteralPath (Join-Path $data 'DATA/Movie/opening.mpg') -Algorithm SHA256).Hash.ToLowerInvariant() -ne $assetInfo.source_sha256){throw 'El opening original cambio; regenerar la copia preparada.'}
$full=[IO.Path]::GetFullPath($build)
if(-not $full.StartsWith(([IO.Path]::GetFullPath((Join-Path $root 'out'))+[IO.Path]::DirectorySeparatorChar),[StringComparison]::OrdinalIgnoreCase)){throw 'Build fuera del directorio permitido.'}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if($api -eq 'd3d9' -and ($manifest.graphics_api_version -lt 1 -or $nativeWide -or $windowMode -ne 'windowed')){throw 'D3D9 requiere una build compatible,Windowed y16:9 nativo desactivado.'}
if($api -eq 'd3d11' -and $manifest.graphics_api_version -lt 2){throw 'Esta build todavia no incluye Direct3D 11.'}
if($pauseFocus -and $manifest.window_focus_version -ne 1){throw 'La build seleccionada todavia no incluye pausa al perder el foco.'}
if(($nativeWide -or $windowMode -ne 'windowed') -and $manifest.native_presentation_version -ne 1){throw 'La build seleccionada todavia no incluye los nuevos modos de pantalla.'}
$exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
$hash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($manifest.profile -ne 'title-frame' -or $hash -ne $manifest.compilation_storage.executable_sha256) {throw 'El ejecutable no coincide con su manifiesto.'}
if ((Get-FileHash -LiteralPath (Join-Path $data 'rbo.exe') -Algorithm SHA256).Hash.ToLowerInvariant() -ne $manifest.source_sha256) {throw 'La copia base no coincide con el build.'}
if (Get-Process -Name rbo-bounded-init -ErrorAction SilentlyContinue) {throw 'Cierra la otra prueba antes de iniciar esta.'}
$outRoot=Join-Path $root 'out';$testRoot=Join-Path $outRoot 'manual-tests'
foreach($p in @($outRoot,$testRoot,$build)) {if ((Get-Item -LiteralPath $p).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'No se admiten carpetas enlazadas.'}}
$lease=[IO.File]::Open((Join-Path $testRoot '.visual-test.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try {
    $workspaceDrive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($root))
    if (-not $workspaceDrive.IsReady -or $workspaceDrive.AvailableFreeSpace -lt 1GB) {throw 'No hay espacio libre suficiente para la prueba.'}
    $run=Join-Path $testRoot (New-RboSessionName 'menu' $coreVersion)
    $config=Join-Path $run 'configuration';New-Item -ItemType Directory -Path $config | Out-Null
    [IO.File]::WriteAllText((Join-Path $config 'opening-asset.path'),$prepared,[Text.UTF8Encoding]::new($false))
    # Bezel disabled for manual tests. No artwork preparation or asset reference.
    $bezelInfo=$null
        if($manifest.source_data_policy -in @('base_stage01_packed','base_stage01_and_stage_select_packed','base_stage01_stage02_and_stage_select_packed')) {
        [IO.File]::WriteAllText((Join-Path $config 'prefer-packed-stage01.txt'),'1',[Text.UTF8Encoding]::new($false))
    }
    if($manifest.source_data_policy -in @('base_stage01_and_stage_select_packed','base_stage01_stage02_and_stage_select_packed','base_stage_scripts_and_stage_select_packed')){
        [IO.File]::WriteAllText((Join-Path $config 'prefer-packed-stage-select.txt'),'1',[Text.UTF8Encoding]::new($false))
    }
if($manifest.source_data_policy -eq 'base_stage01_stage02_and_stage_select_packed'){
        [IO.File]::WriteAllText((Join-Path $config 'prefer-packed-stage02.txt'),'1',[Text.UTF8Encoding]::new($false))
    }
if($manifest.source_data_policy -eq 'base_stage_scripts_and_stage_select_packed'){
        [IO.File]::WriteAllText((Join-Path $config 'prefer-packed-base-stage-scripts.txt'),'1',[Text.UTF8Encoding]::new($false))
    }
$runSettings=Join-Path $config 'launcher-settings.json'
    [IO.File]::WriteAllText($runSettings,($settings|ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'prepare_manual_controls.py') --config-root $config --bindings $runSettings
    if($LASTEXITCODE -ne 0){throw 'No se pudo preparar el perfil de controles.'}
    [IO.File]::WriteAllText((Join-Path $config 'display-size.txt'),$settings.resolution,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'native-widescreen.txt'),$(if($nativeWide){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'window-mode.txt'),$windowMode,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'audio-volume-percent.txt'),[string]$volumePercent,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'show-fps.txt'),$(if($showFps){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'pause-on-focus-loss.txt'),$(if($pauseFocus){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    . (Join-Path $PSScriptRoot 'ranking_profile.ps1')
    $rankingProfile=Join-Path $root 'out/launcher/TARanking.sav'
    $seeds=@()
    foreach($name in @('SystemConfig.cnf','TARanking.sav')) {
        $source=Join-Path (Join-Path $build 'local-config') $name;$dest=Join-Path $config $name
        if($name -eq 'TARanking.sav'){$source=Get-RboRankingSeed $rankingProfile $testRoot $source}
        [IO.File]::Copy($source,$dest,$false)
        $sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sha) {throw 'La copia de configuracion no coincide.'}
        $seeds+=@{name=$name;source=$source;sha256=$sha;copy='independent regular copy'}
    }
    @{core_version=$coreVersion;display_resolution=$settings.resolution;settings_sha256=(Get-FileHash -LiteralPath $runSettings -Algorithm SHA256).Hash.ToLowerInvariant();build=$build;executable_sha256=$hash;seeds=$seeds;prepared_asset=$assetInfo;bezel=$bezelInfo;controls=(Get-Content -LiteralPath (Join-Path $config 'manual-controls.json') -Raw | ConvertFrom-Json);scope=$testScope;source_render_size=@(640,480);native_widescreen=$nativeWide;window_mode=$windowMode;pause_on_focus_loss=$pauseFocus;source_data_policy=$manifest.source_data_policy;visual_acceptance='user only'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
    Write-Host ('RBO-Native: '+$settings.resolution+'; modo='+$windowMode+'; 16:9 nativo='+$nativeWide)
    if ($selection.test_goal -eq 'start_scene') {
        Write-Host 'Selecciona Start Game o View Ranking y confirma con Weak Attack (Numpad4 por defecto).'
    } else {
        Write-Host 'Tras el opening, comprueba titulo/menu y mueve el cursor con W/S. No inicies una partida todavia.'
    }
    Write-Host 'Sesion manual sin limite de tiempo. Cierra con la X cuando termines.'
    Write-Host ('Resultados: '+$run)
    $movie=Join-Path $data 'DATA/Movie/opening.mpg'
    @{path=$movie;sha256=(Get-FileHash -LiteralPath $movie -Algorithm SHA256).Hash.ToLowerInvariant();length=(Get-Item -LiteralPath $movie).Length} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'movie-input.json') -Encoding UTF8
    $characterProfile=Join-Path $root 'out/launcher/characters'
    New-Item -ItemType Directory -Path $characterProfile -Force | Out-Null
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'character_profile.py') prepare --config $config --profile $characterProfile --history $testRoot --report (Join-Path $run 'character-import.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudieron recuperar los personajes guardados.'}
    $galleryProfile=Join-Path $root 'out/launcher/gallery';New-Item -ItemType Directory -Path $galleryProfile -Force | Out-Null
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'gallery_profile.py') prepare --config $config --profile $galleryProfile --history $testRoot --report (Join-Path $run 'gallery-import.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudo preparar la galeria local.'}
    $replayProfile=Join-Path $root 'out/launcher/replays';New-Item -ItemType Directory -Path $replayProfile -Force | Out-Null
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'replay_profile.py') prepare --config $config --profile $replayProfile --history $testRoot --report (Join-Path $run 'replay-import.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudieron preparar los replays locales.'}
    $arguments=@('--live-menu','--backend','native','--data-root',('"'+$data+'"'),'--config-root',('"'+$config+'"'),'--dirty')
    if($enableLogs){(Get-RboDiagnosticContext $settings $hash $api $false $coreVersion)|ConvertTo-Json -Depth 6|Set-Content -LiteralPath (Join-Path $run 'hardware-and-settings.json') -Encoding UTF8}
    $env:RBO_FRAME_DIAGNOSTICS = if ($enableLogs) { '1' } else { '0' }
    $process=Invoke-RboSession -Executable $exe -Arguments $arguments -WorkingDirectory $root -Logging $enableLogs -StandardOutput (Join-Path $run 'native.json') -StandardError (Join-Path $run 'native-errors.log')
    if($process.ExitCode -eq 0){
        Save-RboRankingProfile $rankingProfile (Join-Path $config 'TARanking.sav')
    }
    # Own measurements only; retain the game's actual exit code even if a
    # diagnostic summary cannot be written. No change to settings or game state.
    if($enableLogs){& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'summarize_performance.py') (Join-Path $run 'native-errors.log') --output (Join-Path $run 'performance-summary.json')}
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'character_profile.py') commit --config $config --profile $characterProfile --report (Join-Path $run 'character-export.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudo actualizar el perfil persistente; los guardados siguen conservados en la carpeta de esta prueba.'}
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'gallery_profile.py') commit --config $config --profile $galleryProfile --report (Join-Path $run 'gallery-export.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudo actualizar la galeria local; los archivos permanecen en esta prueba.'}
    # The diagnostic streams are discarded when logs are disabled.
    $replayOptions=@()
    if($process.ExitCode -ne 0){$replayOptions+='--interrupted'}
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'replay_profile.py') commit --config $config --profile $replayProfile --report (Join-Path $run 'replay-export.json') @replayOptions
    if($LASTEXITCODE -ne 0){throw 'No se pudieron conservar los replays; permanecen en la carpeta de esta prueba.'}
    [IO.File]::WriteAllText((Join-Path $root 'out/launcher/last-result.path'),$run,[Text.UTF8Encoding]::new($false))
    @{native_exit_code=$process.ExitCode;termination=$(if($process.ExitCode -eq 0){'normal'}else{'unexpected'});visual_result='pending user feedback';title_reached='not verified'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
    if ($process.ExitCode -ne 0) {Write-Host 'La prueba encontro un fallo. Conserva native-errors.log y tu observacion.'}
    else {Write-Host 'La ejecucion termino. El resultado visual debe confirmarlo el usuario.'}
    exit $process.ExitCode
} finally {$lease.Dispose()}
