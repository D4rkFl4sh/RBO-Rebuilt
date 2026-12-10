param(
    [Parameter(Mandatory=$true)][string]$BuildDirectory,
    [Parameter(Mandatory=$true)][string]$DataRoot,
    [ValidateRange(0,300000)][int]$PreviewMilliseconds=300000,
    [ValidateSet('640x480','1024x768')][string]$PreviewSize='1024x768'
)
$ErrorActionPreference='Stop'
$projectRoot=Split-Path -Parent $PSScriptRoot
$outRoot=(Resolve-Path -LiteralPath (Join-Path $projectRoot 'out')).Path
$build=(Resolve-Path -LiteralPath $BuildDirectory).Path
$data=(Resolve-Path -LiteralPath $DataRoot).Path
if (-not $build.StartsWith($outRoot+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Build must be inside project/out.'}
if ($data.StartsWith($outRoot+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Select the original data directory.'}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if ($manifest.profile -ne 'intro-frame' -or $manifest.stop_before -ne 0x43971b) {throw 'This test requires the bounded intro-frame profile.'}
$legacyPreview=($null -eq $manifest.diagnostic_preview)
$supportedSizes=if ($legacyPreview) {@('640x480')} else {@($manifest.diagnostic_preview.client_sizes | ForEach-Object { "$($_[0])x$($_[1])" })}
if (($legacyPreview -and $PreviewSize -ne '640x480') -or (-not $legacyPreview -and $supportedSizes -notcontains $PreviewSize)) {throw 'This build does not declare the requested preview size. Select the updated build or640x480 for a historical build.'}
$previewSizeArguments=if ($legacyPreview) {@()} else {@('--manual-preview-size',$PreviewSize)}
$exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
$exeHash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($exeHash -ne $manifest.compilation_storage.executable_sha256) {throw 'Build executable does not match its manifest.'}
if (Get-Process -Name rbo-bounded-init -ErrorAction SilentlyContinue) {throw 'Close the other native test before starting this one.'}

# Each run gets real independent copies; no mutable saves are hard-linked.
$testRoot=Join-Path $outRoot 'manual-tests'
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
foreach($path in @($outRoot,$testRoot)) {
    if ((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Linked output directories are not supported.'}
}
$lease=[IO.File]::Open((Join-Path $testRoot '.visual-test.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try {
    $workspaceDrive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($projectRoot))
    if (-not $workspaceDrive.IsReady -or $workspaceDrive.AvailableFreeSpace -lt 1GB) {throw 'Insufficient free disk space for this test.'}
    $run=Join-Path $testRoot ((Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8))
    $config=Join-Path $run 'configuration'
    New-Item -ItemType Directory -Path $config | Out-Null
    $seeds=@()
    foreach($name in @('SystemConfig.cnf','TARanking.sav')) {
        $seed=Join-Path (Join-Path $build 'local-config') $name
        $destination=Join-Path $config $name
        [IO.File]::Copy($seed,$destination,$false)
        $hash=(Get-FileHash -LiteralPath $seed -Algorithm SHA256).Hash.ToLowerInvariant()
        if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) {throw 'Seed copy verification failed.'}
        $seeds+=@{name=$name;source=$seed;sha256=$hash;copy='independent regular file'}
    }
    @{scope='Frozen visual startup diagnostic; no title/menu/gameplay';build=$build;data_root=$data;executable_sha256=$exeHash;seeds=$seeds;preview_ms=$PreviewMilliseconds;display_size=$PreviewSize;source_render_size=@(640,480);logical_bytes_before=$logicalBytes} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'run-manifest.json') -Encoding UTF8
    Write-Host 'RBO Native - Primera prueba visual de F4'
    Write-Host ('Visor: '+$PreviewSize+' (proporcion 4:3)')
    Write-Host 'Espera a que aparezca la advertencia completa. Luego Esc o X cierra el visor.'
    Write-Host 'La imagen permanece fija; esta prueba todavia no llega al menu ni permite jugar.'
    $started=Get-Date
    $result=-1
    $failureText=$null
    Push-Location $projectRoot
    try {
        & $exe --backend native --data-root $data --config-root $config --manual-preview-ms $PreviewMilliseconds @previewSizeArguments 2> (Join-Path $run 'native-errors.log') | Out-File -LiteralPath (Join-Path $run 'native.json') -Encoding UTF8
        $result=$LASTEXITCODE
    } catch {
        $failureText=$_.Exception.Message
        if ($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) {$result=$LASTEXITCODE}
    } finally {Pop-Location}
    @{exit_code=$result;failure=$failureText;elapsed_seconds=((Get-Date)-$started).TotalSeconds;capture=(Join-Path $config 'intro-frame.bmp')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'completion.json') -Encoding UTF8
    Write-Host ('Resultados: '+$run)
    if ($result -ne 0) {throw 'La prueba fallo. Conserva la carpeta de resultados para revisarla.'}
} finally {$lease.Dispose()}
