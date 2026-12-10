# Own packaging for the existing018 native startup probe. No source-game execution.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$build=Join-Path $root 'out/f4-startup/title-frame-20261124-018'
$data='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG'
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
    $run=Join-Path $testRoot ('logos-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8))
    $config=Join-Path $run 'configuration';New-Item -ItemType Directory -Path $config | Out-Null
    $seeds=@()
    foreach($name in @('SystemConfig.cnf','TARanking.sav')) {
        $source=Join-Path (Join-Path $build 'local-config') $name;$dest=Join-Path $config $name
        [IO.File]::Copy($source,$dest,$false)
        $sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sha) {throw 'La copia de configuracion no coincide.'}
        $seeds+=@{name=$name;source=$source;sha256=$sha;copy='independent regular copy'}
    }
    @{build=$build;executable_sha256=$hash;seeds=$seeds;scope='Live source caution and logos; movie438560 untranslated; no title/gameplay';source_render_size=@(640,480);visual_acceptance='user only'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
    Write-Host 'Espera sin pulsar teclas: advertencia y tres logos. Ventana640x480.'
    Write-Host 'El limite conocido es el inicio de opening.mpg; aun no hay pelicula ni titulo.'
    Write-Host ('Resultados: '+$run)
    $arguments=@('--backend','native','--data-root',('"'+$data+'"'),'--config-root',('"'+$config+'"'),'--dirty')
    $process=Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $root -WindowStyle Hidden -RedirectStandardOutput (Join-Path $run 'native.json') -RedirectStandardError (Join-Path $run 'native-errors.log') -Wait -PassThru
    $errorText=Get-Content -LiteralPath (Join-Path $run 'native-errors.log') -Raw
    $known=$process.ExitCode -ne 0 -and $errorText -match 'Untranslated target 00438560' -and $errorText -match 'caller=004393d5'
    @{native_exit_code=$process.ExitCode;known_movie_frontier=$known;visual_result='pending user feedback';title_reached=$false} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
    if ($known) {Write-Host 'Termino en el limite conocido de la pelicula. Revisa tu grabacion y conserva los resultados.'}
    elseif ($process.ExitCode -ne 0) {Write-Host 'Fallo distinto del limite conocido. Conserva native-errors.log.'}
    else {Write-Host 'La ejecucion termino. El resultado visual debe confirmarlo el usuario.'}
    exit $process.ExitCode
} finally {$lease.Dispose()}
