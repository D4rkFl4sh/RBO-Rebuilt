# Own isolated manual opening test. Native system MPEG playback; no original executable.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$build=Join-Path $root 'out/f4-startup/title-menu-20261130-005'
$data='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG'
$assetInfo=Get-Content -LiteralPath (Join-Path $root 'out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$prepared=$assetInfo.asset
if((Get-FileHash -LiteralPath $prepared -Algorithm SHA256).Hash.ToLowerInvariant() -ne $assetInfo.asset_sha256){throw 'La copia preparada no coincide con el manifiesto.'}
if((Get-FileHash -LiteralPath (Join-Path $data 'DATA/Movie/opening.mpg') -Algorithm SHA256).Hash.ToLowerInvariant() -ne $assetInfo.source_sha256){throw 'El opening original cambio; regenerar la copia preparada.'}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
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
    $run=Join-Path $testRoot ('menu-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8))
    $config=Join-Path $run 'configuration';New-Item -ItemType Directory -Path $config | Out-Null
    [IO.File]::WriteAllText((Join-Path $config 'opening-asset.path'),$prepared,[Text.UTF8Encoding]::new($false))
    & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'prepare_manual_controls.py') --config-root $config
    if($LASTEXITCODE -ne 0){throw 'No se pudo preparar el perfil de controles.'}
    $seeds=@()
    foreach($name in @('SystemConfig.cnf','TARanking.sav')) {
        $source=Join-Path (Join-Path $build 'local-config') $name;$dest=Join-Path $config $name
        [IO.File]::Copy($source,$dest,$false)
        $sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sha) {throw 'La copia de configuracion no coincide.'}
        $seeds+=@{name=$name;source=$source;sha256=$sha;copy='independent regular copy'}
    }
    @{build=$build;executable_sha256=$hash;seeds=$seeds;prepared_asset=$assetInfo;controls=(Get-Content -LiteralPath (Join-Path $config 'manual-controls.json') -Raw | ConvertFrom-Json);scope='Manual live base title/menu candidate; no gameplay or expansion acceptance';source_render_size=@(640,480);visual_acceptance='user only'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
    Write-Host 'Espera sin pulsar teclas: advertencia, tres logos y opening.mpg con audio. Ventana640x480.'
    Write-Host 'Tras el opening, comprueba titulo/menu y mueve el cursor con W/S. No inicies una partida todavia.'
    Write-Host 'Cierra con la X para terminar esta prueba. Limite de sesion:5minutos incluyendo opening.'
    Write-Host ('Resultados: '+$run)
    $movie=Join-Path $data 'DATA/Movie/opening.mpg'
    @{path=$movie;sha256=(Get-FileHash -LiteralPath $movie -Algorithm SHA256).Hash.ToLowerInvariant();length=(Get-Item -LiteralPath $movie).Length} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'movie-input.json') -Encoding UTF8
    $arguments=@('--live-menu','--backend','native','--data-root',('"'+$data+'"'),'--config-root',('"'+$config+'"'),'--dirty')
    $process=Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $root -WindowStyle Hidden -RedirectStandardOutput (Join-Path $run 'native.json') -RedirectStandardError (Join-Path $run 'native-errors.log') -Wait -PassThru
    $errorText=Get-Content -LiteralPath (Join-Path $run 'native-errors.log') -Raw
    @{native_exit_code=$process.ExitCode;visual_result='pending user feedback';title_reached='not verified'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
    if ($process.ExitCode -ne 0) {Write-Host 'La prueba encontro un fallo. Conserva native-errors.log y tu observacion.'}
    else {Write-Host 'La ejecucion termino. El resultado visual debe confirmarlo el usuario.'}
    exit $process.ExitCode
} finally {$lease.Dispose()}
