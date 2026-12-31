# Stable launcher runner; current-build.json selects the runtime, no new launcher EXE needed.
param([Parameter(Mandatory=$true)][string]$SettingsFile,[switch]$SecondarySession,[switch]$EnablePoringDebug)
$ErrorActionPreference='Stop'
$startupClock=[Diagnostics.Stopwatch]::StartNew()
$enableLogs=$true
. (Join-Path $PSScriptRoot 'session_process.ps1')
$root=Split-Path -Parent $PSScriptRoot
# The local runner is distinct from the runner shipped with portable packages.
# Detect the development checkout here so an already-open launcher also works.
$localDevelopment = (Test-Path -LiteralPath (Join-Path $root 'Cargo.toml') -PathType Leaf) -and
    (Test-Path -LiteralPath (Join-Path $root 'crates/rbo-runtime/src/machine.rs') -PathType Leaf) -and
    !(Test-Path -LiteralPath (Join-Path $root 'portable-package.json') -PathType Leaf)
$poringDebugEnabled = $localDevelopment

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
$env:RBO_GAME_LANGUAGE=if($settings.game_language -ceq 'english-wip'){'english-wip'}else{'original'}
if($null -ne $settings.enable_logs){if($settings.enable_logs -isnot [bool]){throw 'Logs debe ser verdadero o falso.'};$enableLogs=$settings.enable_logs}
$runnerFpuEnabled=$env:RBO_FPU_F64 -ceq '1'
if($runnerFpuEnabled -or $env:RBO_FPU_HYBRID -in @('1','verify') -or $env:RBO_HYBRID_REPLAY -eq '1'){$enableLogs=$true}
$api='vulkan';if($settings.graphics_api){$api=[string]$settings.graphics_api};if($api -notin @('vulkan','d3d9','d3d11','opengl')){throw 'API no compatible.'};$env:RBO_RENDER_API=$api
$env:RBO_GPU_PREFERENCE=if($settings.gpu_preference -cin @('integrated','dedicated') -or
 $settings.gpu_preference -match '^[0-9a-f]{4}:[0-9a-f]{4}$'){$settings.gpu_preference}else{'automatic'}

$nativeWide=$false
if($null -ne $settings.native_widescreen){if($settings.native_widescreen -isnot [bool]){throw '16:9 debe ser verdadero o falso.'};$nativeWide=$settings.native_widescreen}
$windowMode='windowed';if($settings.window_mode){$windowMode=[string]$settings.window_mode};if($windowMode -notin @('windowed','fullscreen','borderless')){throw 'Modo de ventana invalido.'}
if($nativeWide){$parts=$settings.resolution.Split('x');if($parts.Length -ne 2 -or [int]$parts[0]*9 -ne [int]$parts[1]*16){throw '16:9 requiere una resolucion panoramica.'}}
$volumePercent=100
$keepAspect=$true
$pauseFocus=$false
if($null -ne $settings.pause_on_focus_loss){if($settings.pause_on_focus_loss -isnot [bool]){throw 'Pausar al perder el foco debe ser verdadero o falso.'};$pauseFocus=$settings.pause_on_focus_loss}
if($null -ne $settings.keep_aspect_ratio){
 if($settings.keep_aspect_ratio -isnot [bool]){throw 'Keep Aspect Ratio debe ser verdadero o falso.'}
 $keepAspect=$settings.keep_aspect_ratio
}
if($null -ne $settings.volume_percent){
 [int]$parsedVolume=0
 if(-not [int]::TryParse([string]$settings.volume_percent,[ref]$parsedVolume) -or $parsedVolume -lt 0 -or $parsedVolume -gt 100){throw 'El volumen debe estar entre 0 y 100.'}
 $volumePercent=$parsedVolume
}
$data=if($selection.original_executable){Split-Path -Parent $selection.original_executable}else{'C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG'}
$assetInfo=Get-Content -LiteralPath (Join-Path $root 'out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$prepared=$assetInfo.asset
$openingCheck = & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' -B (Join-Path $PSScriptRoot 'verify_opening.py') $prepared $assetInfo.asset_sha256 (Join-Path $root 'out/launcher/opening-check.json')
if($LASTEXITCODE -ne 0 -or $openingCheck -notin @('verified','unchanged')){throw 'La copia preparada no coincide con el manifiesto.'}
$movie=Join-Path $data 'DATA/Movie/opening.mpg'
$movieHash=(Get-FileHash -LiteralPath $movie -Algorithm SHA256).Hash.ToLowerInvariant()
if($movieHash -ne $assetInfo.source_sha256){throw 'El opening original cambio; regenerar la copia preparada.'}
$full=[IO.Path]::GetFullPath($build)
if(-not $full.StartsWith(([IO.Path]::GetFullPath((Join-Path $root 'out'))+[IO.Path]::DirectorySeparatorChar),[StringComparison]::OrdinalIgnoreCase)){throw 'Build fuera del directorio permitido.'}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if($api -eq 'd3d9' -and ($manifest.graphics_api_version -lt 1 -or $nativeWide -or $windowMode -ne 'windowed')){throw 'D3D9 requiere una build compatible,Windowed y16:9 nativo desactivado.'}
if($api -eq 'opengl' -and $manifest.graphics_api_version -lt 3){throw 'OpenGL requiere una build compatible.'}
if($api -eq 'd3d11' -and $manifest.graphics_api_version -lt 2){throw 'Esta build todavia no incluye Direct3D 11.'}
if($pauseFocus -and $manifest.window_focus_version -ne 1){throw 'La build seleccionada todavia no incluye pausa al perder el foco.'}
if(($nativeWide -or $windowMode -ne 'windowed') -and $manifest.native_presentation_version -ne 1){throw 'La build seleccionada todavia no incluye los nuevos modos de pantalla.'}
$exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
$hash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($manifest.profile -ne 'title-frame' -or $hash -ne $manifest.compilation_storage.executable_sha256) {throw 'El ejecutable no coincide con su manifiesto.'}
if ((Get-FileHash -LiteralPath (Join-Path $data 'rbo.exe') -Algorithm SHA256).Hash.ToLowerInvariant() -ne $manifest.source_sha256) {throw 'La copia base no coincide con el build.'}

$outRoot=Join-Path $root 'out';$testRoot=Join-Path $outRoot 'manual-tests'
foreach($p in @($outRoot,$testRoot,$build)) {if ((Get-Item -LiteralPath $p).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'No se admiten carpetas enlazadas.'}}
$prep=$null
$lease=[IO.File]::Open((Join-Path $testRoot '.visual-test.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::ReadWrite)
$profileLease=$null
$profileSlot=1
try {
    if(!$SecondarySession){$profileLease=[IO.File]::Open((Join-Path $testRoot '.primary-profile.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}
    else{$reservation=Open-RboSecondaryProfileLease $testRoot;$profileSlot=$reservation.slot;$profileLease=$reservation.stream}
    $workspaceDrive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($root))
    if (-not $workspaceDrive.IsReady -or $workspaceDrive.AvailableFreeSpace -lt 1GB) {throw 'No hay espacio libre suficiente para la prueba.'}
    $run=Join-Path $testRoot (New-RboSessionName 'menu' $coreVersion)
    $config=Join-Path $run 'configuration';New-Item -ItemType Directory -Path $config | Out-Null
    if($SecondarySession){[IO.File]::WriteAllText((Join-Path $run 'secondary-session.flag'),[string]$profileSlot)}
    [IO.File]::WriteAllText((Join-Path $config 'resource-language.txt'),'original')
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
    # Only disjoint configuration files may be written while ranking is copied.
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.FileName='C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe'
    $info.Arguments='-B "' + (Join-Path $PSScriptRoot 'prepare_session.py') + '" "' + $run + '"'
    $beforePrep=$startupClock.ElapsedMilliseconds
    $prep=[Diagnostics.Process]::Start($info)
    [IO.File]::WriteAllText((Join-Path $config 'display-size.txt'),$settings.resolution,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'native-widescreen.txt'),$(if($nativeWide){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'window-mode.txt'),$windowMode,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'audio-volume-percent.txt'),[string]$volumePercent,[Text.UTF8Encoding]::new($false))
    foreach($channel in 'sfx','music'){
        $value=$settings.($channel+'_volume')
        if($null -eq $value){$value=100}
        [int]$amount=0
        if(-not[int]::TryParse([string]$value,[ref]$amount) -or $amount -lt 1 -or $amount -gt 100){throw 'Invalid audio channel volume.'}
        [IO.File]::WriteAllText((Join-Path $config "audio-$channel-percent.txt"),[string]$amount,[Text.UTF8Encoding]::new($false))
    }
    [IO.File]::WriteAllText((Join-Path $config 'keep-aspect-ratio.txt'),$(if($keepAspect){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $config 'pause-on-focus-loss.txt'),$(if($pauseFocus){'1'}else{'0'}),[Text.UTF8Encoding]::new($false))
    . (Join-Path $PSScriptRoot 'ranking_profile.ps1')
    $rankingProfile=Join-Path $root 'out/launcher/TARanking.sav'
    $bestTimesProfile=Join-Path $root 'out/launcher/AreaRecordTime.sav'
    $bestTimesSession=Join-Path $config 'AreaRecordTime.sav'
    if(Test-RboBestTimesFile $bestTimesProfile){
        [IO.File]::Copy($bestTimesProfile,$bestTimesSession,$false)
    }
    $seeds=@()
    foreach($name in @('SystemConfig.cnf','TARanking.sav')) {
        $source=Join-Path (Join-Path $build 'local-config') $name;$dest=Join-Path $config $name
        if($name -eq 'TARanking.sav'){$source=Get-RboRankingSeed $rankingProfile $testRoot $source}
        [IO.File]::Copy($source,$dest,$false)
        $sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sha) {throw 'La copia de configuracion no coincide.'}
        $seeds+=@{name=$name;source=$source;sha256=$sha;copy='independent regular copy'}
    }
    $afterRanking=$startupClock.ElapsedMilliseconds
    $prep.WaitForExit()
    $afterPrep=$startupClock.ElapsedMilliseconds
    if($prep.ExitCode -ne 0){throw 'Error preparando controles y partidas. Revisa prepare-error.log.'}
    @{core_version=$coreVersion;display_resolution=$settings.resolution;settings_sha256=(Get-FileHash -LiteralPath $runSettings -Algorithm SHA256).Hash.ToLowerInvariant();build=$build;executable_sha256=$hash;seeds=$seeds;prepared_asset=$assetInfo;bezel=$bezelInfo;controls=(Get-Content -LiteralPath (Join-Path $config 'manual-controls.json') -Raw | ConvertFrom-Json);scope=$testScope;source_render_size=@(640,480);native_widescreen=$nativeWide;keep_aspect_ratio=$keepAspect;window_mode=$windowMode;pause_on_focus_loss=$pauseFocus;source_data_policy=$manifest.source_data_policy;visual_acceptance='user only'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
    Write-Host ('RBO-Rebuilt: '+$settings.resolution+'; modo='+$windowMode+'; 16:9 nativo='+$nativeWide)
    if ($selection.test_goal -eq 'start_scene') {
        Write-Host 'Selecciona Start Game o View Ranking y confirma con Weak Attack (Numpad4 por defecto).'
    } else {
        Write-Host 'Tras el opening, comprueba titulo/menu y mueve el cursor con W/S. No inicies una partida todavia.'
    }
    Write-Host 'Sesion manual sin limite de tiempo. Cierra con la X cuando termines.'
    Write-Host ('Resultados: '+$run)
    @{path=$movie;sha256=$movieHash;length=(Get-Item -LiteralPath $movie).Length} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'movie-input.json') -Encoding UTF8
    $characterProfile=Join-Path $root $(if($SecondarySession){'out/launcher/characters-player'+$profileSlot}else{'out/launcher/characters'})
    $galleryProfile=Join-Path $root 'out/launcher/gallery'
    $replayProfile=Join-Path $root 'out/launcher/replays'
    $arguments=@('--live-menu','--backend','native','--data-root',('"'+$data+'"'),'--config-root',('"'+$config+'"'),'--dirty')
    # Enable timing on logged development Vulkan runs unless explicitly disabled.
    if ($enableLogs -and $api -eq 'vulkan' -and !$env:RBO_PROFILE_GPU) {
        $env:RBO_PROFILE_GPU = '1'
    }
    $env:RBO_DEV_PORING_DEBUG = if ($poringDebugEnabled) { '1' } else { '0' }
    $env:RBO_FRAME_DIAGNOSTICS = if ($enableLogs) { '1' } else { '0' }
    $env:RBO_INPUT_DIAGNOSTICS = if ($enableLogs) { '1' } else { '0' }
    $env:RBO_PRIVATE_DIAGNOSTICS = '0'
    $env:RBO_PRODUCT_VERSION = $coreVersion
    if($enableLogs){
        @{runner_fpu_f64=$runnerFpuEnabled;runner_before_profiles_ms=$beforePrep;ranking_and_display_ms=($afterRanking-$beforePrep);remaining_profile_wait_ms=($afterPrep-$afterRanking);runner_to_launch_ms=$startupClock.ElapsedMilliseconds;opening_check=$openingCheck} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'startup-timing.json') -Encoding UTF8
    }
    $process=Invoke-RboSession -Executable $exe -Arguments $arguments -WorkingDirectory $root -Logging $enableLogs -StandardOutput (Join-Path $run 'native.json') -StandardError (Join-Path $run 'native-errors.log') -ContextArgs @($settings,$hash,$api,$false,$coreVersion) -SessionScript (Join-Path $PSScriptRoot 'session_process.ps1') -RunDirectory $run
    if(!$SecondarySession){
        Save-RboBestTimesProfile $bestTimesProfile $bestTimesSession
        if($process.ExitCode -eq 0){
            Save-RboRankingProfile $rankingProfile (Join-Path $config 'TARanking.sav')
        }
    }
    if($enableLogs){
        $nativeLog=Join-Path $run 'native-errors.log'
        $gameFpu='unknown'
        $cooperative=Select-String -LiteralPath $nativeLog -Pattern 'RBO_X87_COOPERATIVE .*fpu_f64=(true|false)' -ErrorAction SilentlyContinue | Select-Object -First 1
        if($cooperative){$gameFpu=$cooperative.Matches[0].Groups[1].Value}
        $trace="RBO_FPU_HANDOFF runner=$($runnerFpuEnabled.ToString().ToLowerInvariant()) game=$gameFpu"
        Add-Content -LiteralPath $nativeLog -Value $trace -Encoding UTF8 -ErrorAction Continue
    }
    # Own measurements only; retain the game's actual exit code even if a
    # diagnostic summary cannot be written. No change to settings or game state.
    if($enableLogs){& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'summarize_performance.py') (Join-Path $run 'native-errors.log') --output (Join-Path $run 'performance-summary.json')}
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'character_profile.py') commit --config $config --profile $characterProfile --report (Join-Path $run 'character-export.json')
    if($LASTEXITCODE -ne 0){throw 'No se pudo actualizar el perfil persistente; los guardados siguen conservados en la carpeta de esta prueba.'}
    if(!$SecondarySession){
        & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'gallery_profile.py') commit --config $config --profile $galleryProfile --report (Join-Path $run 'gallery-export.json')
        if($LASTEXITCODE -ne 0){throw 'No se pudo actualizar la galeria local; los archivos permanecen en esta prueba.'}
        # The diagnostic streams are discarded when logs are disabled.
        $replayOptions=@()
        if($process.ExitCode -ne 0){$replayOptions+='--interrupted'}
        & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'replay_profile.py') commit --config $config --profile $replayProfile --report (Join-Path $run 'replay-export.json') @replayOptions
        if($LASTEXITCODE -ne 0){throw 'No se pudieron conservar los replays; permanecen en la carpeta de esta prueba.'}
    }
    @{native_exit_code=$process.ExitCode;termination=$(if($process.ExitCode -eq 0){'normal'}else{'unexpected'});visual_result='pending user feedback';title_reached='not verified'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
    $resultPath=$run
    if($enableLogs){$resultPath=Complete-RboSessionArchive -RunDirectory $run -KeepSessionMetadata}
    [IO.File]::WriteAllText((Join-Path $root 'out/launcher/last-result.path'),$resultPath,[Text.UTF8Encoding]::new($false))
    if ($process.ExitCode -ne 0) {Write-Host ('La prueba encontro un fallo. Conserva el resultado en '+$resultPath)}
    else {Write-Host 'La ejecucion termino. El resultado visual debe confirmarlo el usuario.'}
    exit $process.ExitCode
} finally {
    try {if($null -ne $prep){$prep.WaitForExit();$prep.Dispose()}}
    finally {if($profileLease){$profileLease.Dispose()};$lease.Dispose()}
}
