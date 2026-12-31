param(
    [Parameter(Mandatory=$true)][string]$GameExecutable,
    [string]$OutputDirectory='out/base-initialization',
    [ValidateSet('application','pac','wndproc','window','timers','lifecycle','seed','pre-engine','engine-prefix','system-data','engine-system','engine-config','visual-prefix','image-decode','texture-upload','uv-vertices','uv-draw','uv-calibration','uv-readback','game-tables','font-tables','audio-bootstrap','area-records','scene-tables','system-messages','pre-scene','intro-init','intro-frame','title-frame','device-arrays','conditions','input-callback','resource-lookup','resource-read','audio-thread')][string]$Profile='application',
    [switch]$WindowedProbe,
    [switch]$IsolatedTarget,
    [switch]$OptimizeProbe,
    [ValidateSet(1,2,3)][int]$OptimizationLevel=1,
    [ValidateSet('default','base_stage01_packed','base_stage01_and_stage_select_packed','base_stage01_stage02_and_stage_select_packed','base_stage_scripts_and_stage_select_packed')][string]$SourceDataPolicy='default',
    [string]$ProductVersion,
    [switch]$BuildOnly,
    [scriptblock]$ReportProgress,
    [switch]$GuestThinLto,
    [ValidateRange(0,256)][int]$GuestCodegenUnits=0,
    [ValidatePattern('^[a-zA-Z0-9_-]{1,48}$')][string]$GuestTrainingSession='default',
    [switch]$GuestSymbols,
    [switch]$GuestDisableDebugAssertions,
    [ValidateSet('off','train','use')][string]$GuestPgo='off'
)
$ErrorActionPreference='Stop'
$projectRoot=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'build_cache.ps1')
$versionScript = Join-Path $PSScriptRoot 'project_version.ps1'
$version = if ($PSBoundParameters.ContainsKey('ProductVersion')) {
    & $versionScript -VersionToValidate $ProductVersion
} else { & $versionScript }
$toolsRoot='C:\Decompiler\Projects\tools\rbo-native\rust'
$env:CARGO_HOME=Join-Path $toolsRoot 'cargo'
$env:RUSTUP_HOME=Join-Path $toolsRoot 'rustup'
$cargo=Join-Path $env:CARGO_HOME 'bin/cargo.exe'
$rustc=Join-Path $env:CARGO_HOME 'bin/rustc.exe'
if (-not (Test-Path -LiteralPath $cargo)) {throw 'Install the pinned Rust tools in the configured external tools directory.'}
$source=(Resolve-Path -LiteralPath $GameExecutable).Path
$destination=[IO.Path]::GetFullPath($OutputDirectory,$projectRoot)
$outRoot=Join-Path $projectRoot 'out'
if (-not $destination.StartsWith($outRoot+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {throw 'Initialization output must be a new directory under project/out.'}
if (Test-Path -LiteralPath $destination) {throw 'Output already exists. Select a new build directory.'}
if (-not (Test-Path -LiteralPath $outRoot)) {New-Item -ItemType Directory -Path $outRoot | Out-Null}
if (-not (Test-Path -LiteralPath (Split-Path -Parent $destination))) {throw 'Output parent must already exist. No directories are created outside project/out.'}
# User removed the fixed project-size ceiling. Check actual free space instead.
$workspaceDrive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($projectRoot))
if (-not $workspaceDrive.IsReady -or $workspaceDrive.AvailableFreeSpace -lt 1GB) {throw 'Insufficient free disk space for this bounded build.'}
$previousDebugInfo=$env:CARGO_PROFILE_DEV_DEBUG
$previousIncremental=$env:CARGO_INCREMENTAL
$previousOptLevel=$env:CARGO_PROFILE_DEV_OPT_LEVEL
$previousOverflowChecks=$env:CARGO_PROFILE_DEV_OVERFLOW_CHECKS
$previousDebugAssertions=$env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true'
$env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true'
$sharedLease=$null
$cacheLease=$null
Push-Location $projectRoot
try {
    $prepare=switch($Profile){'pac'{'prepare-pac'} 'wndproc'{'prepare-wndproc'} 'window'{'prepare-window'} 'timers'{'prepare-timers'} 'lifecycle'{'prepare-lifecycle'} 'seed'{'prepare-seed'} 'pre-engine'{'prepare-pre-engine'} 'engine-prefix'{'prepare-engine-prefix'} 'system-data'{'prepare-system-data'} 'engine-system'{'prepare-engine-system'} 'engine-config'{'prepare-engine-config'} 'visual-prefix'{'prepare-visual-prefix'} 'image-decode'{'prepare-image-decode'} 'texture-upload'{'prepare-texture-upload'} 'uv-vertices'{'prepare-uv-vertices'} 'uv-draw'{'prepare-uv-draw'} 'uv-calibration'{'prepare-uv-calibration'} 'uv-readback'{'prepare-uv-readback'} 'game-tables'{'prepare-game-tables'} 'font-tables'{'prepare-font-tables'} 'audio-bootstrap'{'prepare-audio-bootstrap'} 'area-records'{'prepare-area-records'} 'scene-tables'{'prepare-scene-tables'} 'system-messages'{'prepare-system-messages'} 'pre-scene'{'prepare-pre-scene'} 'intro-init'{'prepare-intro-init'} 'intro-frame'{'prepare-intro-frame'} 'title-frame'{'prepare-title-frame'} 'device-arrays'{'prepare-device-arrays'} 'conditions'{'prepare-condition-fragments'} 'input-callback'{'prepare-input-callback'} 'resource-lookup'{'prepare-resource-lookup'} 'resource-read'{'prepare-resource-read'} 'audio-thread'{'prepare-audio-thread'} default{'prepare-init'}}
    $phaseClock=[Diagnostics.Stopwatch]::StartNew()
    if($ReportProgress){& $ReportProgress 5 'Generating code from rbo.exe'}
    $cached=$BuildOnly -and !$IsolatedTarget -and $Profile -eq 'title-frame'
    if($cached){
        $env:CARGO_INCREMENTAL='1'
        $env:CARGO_PROFILE_DEV_DEBUG='0'
        $cache=Join-Path $projectRoot 'target/rbo-generated'
        $cacheLease=Open-RboBuildCache $cache
        $key=Get-RboBuildKey @('dev-six-parts-v1',$prepare,(Get-FileHash -LiteralPath $source).Hash) @(
            (Join-Path $projectRoot 'crates/rbo-recomp'),(Join-Path $projectRoot 'crates/rbo-runtime'),(Join-Path $projectRoot 'Cargo.lock'),
            (Join-Path $projectRoot 'rust-toolchain.toml'))
        $buffers=@{}
        $generated=Get-RboGeneratedProject $cache $key {
            param($path)
            & $cargo +1.100.0 run --locked -p rbo-recomp -- $prepare $source $path
            if($LASTEXITCODE){throw 'Source identification, destination validation or generation failed.'}
        } -Buffers $buffers -SplitModules
        $depReceipt=Join-Path $cache 'offline-tree.key'
        if(![IO.File]::Exists($depReceipt) -or [IO.File]::ReadAllText($depReceipt) -cne (Get-RboDependencyKey $generated $projectRoot)){
            & $cargo +1.100.0 tree --offline --manifest-path (Join-Path $generated 'Cargo.toml') | Out-Null
            if($LASTEXITCODE){throw 'Dependencies are not available in the external Cargo cache.'}
            [IO.File]::WriteAllText($depReceipt,(Get-RboDependencyKey $generated $projectRoot))
            Write-Host 'RBO_CACHE dependencies=refresh'
        }else{Write-Host 'RBO_CACHE dependencies=hit'}
        $copyClock=[Diagnostics.Stopwatch]::StartNew()
        $snapshotHashes=Copy-RboSnapshot $generated $destination $buffers
        $buffers.Clear()
        Write-Host ("RBO_BUILD_TIMING snapshot_ms={0}" -f $copyClock.ElapsedMilliseconds)
        foreach($entry in 'Cargo.toml','Cargo.lock','build-manifest.json'){
            [IO.File]::Copy((Join-Path $generated $entry),(Join-Path $destination $entry))
        }
    }else{
        & $cargo +1.100.0 run --locked -p rbo-recomp -- $prepare $source $destination
        if($LASTEXITCODE){throw 'Source identification, destination validation or generation failed.'}
        $generated=$destination
    }
    if($ReportProgress){& $ReportProgress 20 'Preparing dependencies'}
    $manifest=Join-Path $generated 'Cargo.toml'
    # Preserve versions from the copied workspace lock; generating from scratch
    # could choose newer transitive versions present in a different local cache.
    if(!$cached){
        & $cargo +1.100.0 tree --offline --manifest-path $manifest | Out-Null
        if($LASTEXITCODE){throw 'Dependencies are not available in the external Cargo cache.'}
        & $cargo +1.100.0 fmt --manifest-path $manifest
        if($LASTEXITCODE){throw 'Generated Rust formatting failed.'}
    }
    $buildManifestPath=Join-Path $destination 'build-manifest.json'
    $build=Get-Content -LiteralPath $buildManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
    if($Profile -eq 'title-frame'){$build | Add-Member -NotePropertyName native_presentation_version -NotePropertyValue 1 -Force;$build | Add-Member -NotePropertyName movie_presentation_version -NotePropertyValue 2 -Force;$build | Add-Member -NotePropertyName window_focus_version -NotePropertyValue 1 -Force;$build | Add-Member -NotePropertyName graphics_api_version -NotePropertyValue 3 -Force;$build | Add-Member -NotePropertyName portable_artifact_version -NotePropertyValue 1 -Force}
    if ($SourceDataPolicy -ne 'default') {
        if ($Profile -ne 'title-frame') {throw 'Packed Stage01 policy requires the identified base title-frame build.'}
        $build | Add-Member -NotePropertyName source_data_policy -NotePropertyValue $SourceDataPolicy -Force
    }
    $generatedFiles=[IO.Directory]::GetFiles((Join-Path $destination 'src'),'*.rs',[IO.SearchOption]::AllDirectories)
    [Array]::Sort($generatedFiles,[StringComparer]::Ordinal)
    $files=@(foreach($file in $generatedFiles){
        if($cached){
            $digest=$snapshotHashes[$file]
            if(!$digest){throw "Missing snapshot digest: $file"}
        }else{
            $digest=(Get-FileHash -LiteralPath $file).Hash.ToLowerInvariant()
        }
        @{path=[IO.Path]::GetRelativePath($destination,$file).Replace([IO.Path]::DirectorySeparatorChar,[char]'/');sha256=$digest}
    })
    $build | Add-Member -NotePropertyName product_version -NotePropertyValue $version -Force
    $sourceCommit = $null
    $sourceDirty = $null
    if(Get-Command git -ErrorAction SilentlyContinue){
        $sourceCommit = & git -C $projectRoot rev-parse HEAD 2>$null
        if($LASTEXITCODE){$sourceCommit=$null}
        else{$sourceDirty=[bool](& git -C $projectRoot status --porcelain --untracked-files=normal)}
    }
    $build | Add-Member -NotePropertyName build_identity -NotePropertyValue @{
        id=[IO.Path]::GetFileName($destination);created_utc=[DateTime]::UtcNow.ToString('o')
        source_commit=$sourceCommit;source_dirty=$sourceDirty;builder_schema=1
        platform='windows-x86_64';data_compatibility='base game source hash and data policy'
    } -Force
    if($BuildOnly -and $Profile -eq 'title-frame' -and [IO.Path]::GetFileName($destination) -like 'personal-*'){
        $build | Add-Member -NotePropertyName activation_ready -NotePropertyValue $false -Force
    }
    $build | Add-Member -NotePropertyName generated_sources -NotePropertyValue $files -Force
    $projectInputs=@(Get-ChildItem -LiteralPath (Join-Path $projectRoot 'crates') -Recurse -File | Where-Object { $_.Extension -in @('.rs','.txt','.toml','.wgsl','.hlsl') })
    $projectInputs+=@(Get-Item -LiteralPath (Join-Path $projectRoot 'Cargo.toml'),(Join-Path $projectRoot 'Cargo.lock'),(Join-Path $projectRoot 'rust-toolchain.toml'),(Join-Path $PSScriptRoot 'build_cache.ps1'),$PSCommandPath)
    $projectSources=@($projectInputs | Sort-Object FullName -Unique | ForEach-Object {
        @{path=[IO.Path]::GetRelativePath($projectRoot,$_.FullName).Replace([IO.Path]::DirectorySeparatorChar,[char]'/');sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
    })
    $build | Add-Member -NotePropertyName project_sources -NotePropertyValue $projectSources -Force
    $build | Add-Member -NotePropertyName generated_lock_sha256 -NotePropertyValue (Get-FileHash -LiteralPath (Join-Path $destination 'Cargo.lock') -Algorithm SHA256).Hash.ToLowerInvariant() -Force
    $build | Add-Member -NotePropertyName rustc -NotePropertyValue (& $rustc +1.100.0 --version) -Force
    $build | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $buildManifestPath -Encoding utf8
    # Cargo checks package/features/compiler compatibility inside this shared
    # target. Each experiment still owns a separate immutable executable copy.
    $targetName=if($OptimizeProbe){"target/aot-shared-rust-1.100.0-opt$OptimizationLevel"}else{'target/aot-shared-rust-1.100.0'}
    # Opt-in experiments only. Never contaminate the normal incremental cache.
    $tuningArgs = @()
    $profileFlags = $null
    if($GuestCodegenUnits -or $GuestThinLto -or $GuestPgo -ne 'off' -or $GuestSymbols -or $GuestDisableDebugAssertions){
        $targetName += "-symbols-$GuestSymbols-noassert-$GuestDisableDebugAssertions"
        if(!$BuildOnly -or !$OptimizeProbe){throw 'Guest tuning requires an optimized BuildOnly job.'}
        $targetName += "-pgo-$GuestPgo-lto-$GuestThinLto-cgu-$GuestCodegenUnits"
        $tuningArgs += @('--target','x86_64-pc-windows-msvc')
        if($GuestPgo -ne 'off'){
            $profileDir = Join-Path $projectRoot 'target/guest-pgo'
            if($GuestTrainingSession -ne 'default'){
                $profileDir = Join-Path $profileDir $GuestTrainingSession
                $targetName += "-session-$GuestTrainingSession"
            }
            $data = Join-Path $profileDir 'gameplay.profdata'
            if($GuestPgo -eq 'train'){
                $raw = Join-Path $profileDir 'raw'
                [void][IO.Directory]::CreateDirectory($raw)
                $profileFlags = "-Cprofile-generate=$raw"
            }else{
                if(![IO.File]::Exists($data)){throw 'Missing target/guest-pgo/gameplay.profdata'}
                $targetName += '-' + (Get-FileHash -LiteralPath $data -Algorithm SHA256).Hash.Substring(0,16)
                $profileFlags = "-Cprofile-use=$data"
            }
        }
    }
    $compileTarget=if($IsolatedTarget){Join-Path $destination 'target'}else{Join-Path $projectRoot $targetName}
    if($OptimizeProbe){$env:CARGO_PROFILE_DEV_OPT_LEVEL=[string]$OptimizationLevel}
    if (-not $IsolatedTarget) {
        New-Item -ItemType Directory -Path $compileTarget -Force | Out-Null
        # Hold beyond Cargo's own lock, through copying and probing. Another
        # builder must not replace the shared executable before we copy it.
        $sharedLease=[IO.File]::Open((Join-Path $compileTarget '.rbo-build.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    }
    Write-Host ("RBO_BUILD_TIMING prepare_ms={0}" -f $phaseClock.ElapsedMilliseconds)
    $phaseClock.Restart()
    if($ReportProgress){& $ReportProgress 30 'Compiling the native executable'}
    # Cargo 1.100 keeps fingerprints, native dependencies and incremental
    # objects together. Never inject hand-picked rlibs into another graph.
    $oldBuildDir=$env:CARGO_BUILD_BUILD_DIR
    $timingArgs=@()
    try{
        if($cached){
            $objects=Join-Path $projectRoot ("target/native-objects/"+[IO.Path]::GetFileName($compileTarget))
            $env:CARGO_BUILD_BUILD_DIR=$objects
            $timingStart=[DateTime]::UtcNow.AddSeconds(-1)
            $timingArgs=@('--timings')
            Write-Host "RBO_CACHE native_objects=$objects"
        }
        $oldEncoded = $env:CARGO_ENCODED_RUSTFLAGS
        $oldDebug = $env:CARGO_PROFILE_DEV_DEBUG
        $oldAssertions = $env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS
        $oldUnits = $env:CARGO_PROFILE_DEV_CODEGEN_UNITS
        $oldLto = $env:CARGO_PROFILE_DEV_LTO
        $oldInc = $env:CARGO_INCREMENTAL
        try {
            if($profileFlags){
                $flags = if($oldEncoded){@($oldEncoded)}elseif($env:RUSTFLAGS){@($env:RUSTFLAGS -split '\s+')}else{@()}
                $env:CARGO_ENCODED_RUSTFLAGS = (@($flags)+@($profileFlags)) -join [char]31
            }
            if($GuestSymbols){$env:CARGO_PROFILE_DEV_DEBUG='1'}
            if($GuestDisableDebugAssertions){$env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='false'}
            if($GuestCodegenUnits){$env:CARGO_PROFILE_DEV_CODEGEN_UNITS=[string]$GuestCodegenUnits}
            if($GuestThinLto){$env:CARGO_PROFILE_DEV_LTO='thin'}
            if($tuningArgs.Count){$env:CARGO_INCREMENTAL='0'}
            & $cargo +1.100.0 build --locked --offline --manifest-path $manifest --target-dir $compileTarget @timingArgs @tuningArgs
        } finally {
            $env:CARGO_ENCODED_RUSTFLAGS=$oldEncoded
            $env:CARGO_PROFILE_DEV_DEBUG=$oldDebug
            $env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=$oldAssertions
            $env:CARGO_PROFILE_DEV_CODEGEN_UNITS=$oldUnits
            $env:CARGO_PROFILE_DEV_LTO=$oldLto
            $env:CARGO_INCREMENTAL=$oldInc
        }
    }finally{$env:CARGO_BUILD_BUILD_DIR=$oldBuildDir}
    if ($LASTEXITCODE -ne 0) {throw 'Native compilation of generated initialization failed.'}
    Write-Host ("RBO_BUILD_TIMING compile_ms={0}" -f $phaseClock.ElapsedMilliseconds)
    if($cached){
        $report=@("$compileTarget/cargo-timings/cargo-timing.html","$objects/cargo-timings/cargo-timing.html") |
            Where-Object {[IO.File]::Exists($_) -and [IO.File]::GetLastWriteTimeUtc($_) -ge $timingStart} |
            Sort-Object {[IO.File]::GetLastWriteTimeUtc($_)} -Descending | Select-Object -First 1
        if($report){
            [IO.File]::Copy($report,"$destination/cargo-timing.html")
            Write-Host "RBO_LIBRARY_TIMINGS $destination/cargo-timing.html"
        }
    }
    $artifactRoot = if($tuningArgs.Count){Join-Path $compileTarget 'x86_64-pc-windows-msvc'}else{$compileTarget}
    $executable=Join-Path $destination 'target/debug/rbo-bounded-init.exe'
    if (!$IsolatedTarget -or $tuningArgs.Count) {
        New-Item -ItemType Directory -Path (Split-Path -Parent $executable) -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $artifactRoot 'debug/rbo-bounded-init.exe') -Destination $executable
        $symbols=Join-Path $artifactRoot 'debug/rbo_bounded_init.pdb'
        if ((!$cached -or $GuestSymbols) -and (Test-Path -LiteralPath $symbols)) {Copy-Item -LiteralPath $symbols -Destination (Join-Path (Split-Path -Parent $executable) 'rbo_bounded_init.pdb')}
        $exeDigest=(Get-FileHash -LiteralPath $executable).Hash.ToLowerInvariant()
        if ($exeDigest -ne (Get-FileHash -LiteralPath (Join-Path $artifactRoot 'debug/rbo-bounded-init.exe')).Hash) {throw 'Materialized executable differs from Cargo output.'}
    }
    if($IsolatedTarget){$exeDigest=(Get-FileHash -LiteralPath $executable).Hash.ToLowerInvariant()}
    $build | Add-Member -NotePropertyName compilation_storage -NotePropertyValue @{target_dir=$compileTarget;incremental=($cached -and !$tuningArgs.Count);pgo=$GuestPgo;training_session=$GuestTrainingSession;requested_codegen_units=$GuestCodegenUnits;thin_lto=[bool]$GuestThinLto;isolated=[bool]$IsolatedTarget;optimized_probe=[bool]$OptimizeProbe;optimization_level=$(if($OptimizeProbe){$OptimizationLevel}else{0});overflow_checks=$true;debug_assertions=(!$GuestDisableDebugAssertions);guest_symbols=[bool]$GuestSymbols;artifact_copy='independent regular copy; no hard link';executable_sha256=$exeDigest} -Force
    $build | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $buildManifestPath -Encoding utf8
    if ($BuildOnly) { Write-Output "Compiled only; no game executed: $executable"; return }
    $verification=if($Profile -eq 'pac'){& $executable --backend native --data-root (Split-Path -Parent $source)}elseif($Profile -eq 'wndproc'){
        '[{"args":[65540,32769,0,0],"patches":[]}]' | & $executable
    }elseif($Profile -in @('engine-config','visual-prefix','image-decode','texture-upload','uv-vertices','uv-draw','uv-calibration','uv-readback','game-tables','font-tables','audio-bootstrap','area-records','scene-tables','system-messages','pre-scene','intro-init','intro-frame','title-frame')){
        $localConfig=Join-Path $destination 'local-config'
        New-Item -ItemType Directory -Path $localConfig | Out-Null
        if ($WindowedProbe) {
            # Own explicit local configuration fixture: source defaults, first
            # word selects DDSCL_NORMAL through the unmodified source branches.
            # Does not patch guest memory or touch the source installation.
            [uint32[]]$probeWords=@(2,0,1,0,0,16,16,16,16,16,16,2,2,1,0,60,0,0,0)
            [byte[]]$probeBytes=@($probeWords | ForEach-Object {[BitConverter]::GetBytes($_)})
            [IO.File]::WriteAllBytes((Join-Path $localConfig 'SystemConfig.cnf'),$probeBytes)
        }
        & $executable --backend native --data-root (Split-Path -Parent $source) --config-root $localConfig --dirty
    }elseif($Profile -eq 'engine-system'){
        & $executable --backend native --data-root (Split-Path -Parent $source) --dirty
    }elseif($Profile -eq 'resource-lookup','resource-read','audio-thread'){
        '[{"name":"Title.IMG","entries":[{"name":"TITLE.IMG","offset":100,"size":20}]}]' | & $executable
    }elseif($Profile -eq 'input-callback'){
        '[{"selector":256,"index":0,"create_result":0,"property_result":0,"property_value":0}]' | & $executable
    }elseif($Profile -eq 'conditions'){
        '[{"op":"ge","flags":514,"ecx":305419896}]' | & $executable
    }elseif($Profile -eq 'device-arrays'){
        '[{"counts":[3,1]}]' | & $executable
    }elseif($Profile -eq 'system-data'){
        $case=@(@{root=(Split-Path -Parent $source);dirty=$true})
        ConvertTo-Json -InputObject $case -Compress | & $executable
    }elseif($Profile -eq 'seed'){
        '[{"native":true,"repeats":1}]' | & $executable
    }elseif($Profile -eq 'timers'){
        '[{"units":1,"rate":120,"frequency":10000000,"control":639,"queries":0,"qpc":[123456789],"ms":[]}]' | & $executable
    }elseif($Profile -in @('window','lifecycle','pre-engine','engine-prefix')){& $executable --backend native --dirty}else{& $executable --dirty}
    if ($LASTEXITCODE -ne 0) {throw 'Compiled bounded initialization failed its probe run.'}
    $verification | Set-Content -LiteralPath (Join-Path $destination 'verification.json') -Encoding utf8
    Write-Output "Built bounded initialization: $executable"
    Write-Output 'Bounded profile verified. Game/title startup has not been reached.'
} finally {if($sharedLease){$sharedLease.Dispose()}; if($cacheLease){$cacheLease.Dispose()}; Pop-Location; $env:CARGO_INCREMENTAL=$previousIncremental; $env:CARGO_PROFILE_DEV_DEBUG=$previousDebugInfo; $env:CARGO_PROFILE_DEV_OPT_LEVEL=$previousOptLevel; $env:CARGO_PROFILE_DEV_OVERFLOW_CHECKS=$previousOverflowChecks; $env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=$previousDebugAssertions}
