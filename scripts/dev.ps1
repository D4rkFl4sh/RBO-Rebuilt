param(
    [ValidateSet('build', 'test', 'inspect', 'probe', 'bridge', 'init')]
    [string]$Action = 'test',
    [string]$GameExecutable,
    [string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$toolchainRoot = 'C:\Decompiler\Projects\tools\rbo-native\rust'
$localCargo = Join-Path $toolchainRoot 'cargo/bin/cargo.exe'
if (-not (Test-Path -LiteralPath $localCargo)) {
    $toolchainRoot = Join-Path $projectRoot 'out/toolchain'
    $localCargo = Join-Path $toolchainRoot 'cargo/bin/cargo.exe'
}
if (Test-Path -LiteralPath $localCargo) {
    $env:CARGO_HOME = Join-Path $toolchainRoot 'cargo'
    $env:RUSTUP_HOME = Join-Path $toolchainRoot 'rustup'
    $env:PATH = (Split-Path -Parent $localCargo) + ';' + $env:PATH
    $cargoCommand = $localCargo
    $rustCommand = Join-Path (Split-Path -Parent $localCargo) 'rustc.exe'
} else {
    $cargoCommand = (Get-Command cargo -ErrorAction Stop).Source
    $rustCommand = (Get-Command rustc -ErrorAction Stop).Source
}
$previousIncremental=$env:CARGO_INCREMENTAL
$env:CARGO_INCREMENTAL='0'
Push-Location $projectRoot
try {
    if ($Action -in @('inspect', 'probe', 'init') -and -not $GameExecutable) {
        throw 'Supply -GameExecutable with a path to the original executable (read-only).'
    }
    switch ($Action) {
        'build' { & $cargoCommand build --workspace --locked; if ($LASTEXITCODE -ne 0) { throw 'Build failed.' } }
        'test' { & $cargoCommand test --workspace --locked; if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' } }
        'bridge' {
            & $cargoCommand run --locked -p rbo-bridge-experiment --example native_bridge
            if ($LASTEXITCODE -ne 0) { throw 'Native bridge proof failed.' }
        }
        'init' {
            $parameters = @{GameExecutable=$GameExecutable}
            if ($OutputDirectory) { $parameters.OutputDirectory=$OutputDirectory }
            & (Join-Path $PSScriptRoot 'build_initialization.ps1') @parameters
        }
        'inspect' {
            & $cargoCommand run --locked -p rbo-recomp -- inspect $GameExecutable
            if ($LASTEXITCODE -ne 0) { throw 'Inspection failed.' }
        }
        'probe' {
            if (-not $OutputDirectory) { $OutputDirectory = Join-Path $projectRoot 'out/base-scalar' }
            & $cargoCommand run --locked -p rbo-recomp -- prepare-probe $GameExecutable $OutputDirectory
            if ($LASTEXITCODE -ne 0) { throw 'Probe preparation failed.' }
            $generatedSource = Join-Path $OutputDirectory 'probe.rs'
            $probeExecutable = Join-Path $OutputDirectory 'probe.exe'
            & $rustCommand --edition=2021 -C opt-level=2 -C overflow-checks=yes $generatedSource -o $probeExecutable
            if ($LASTEXITCODE -ne 0) { throw 'Generated probe compilation failed.' }
            & $probeExecutable
            if ($LASTEXITCODE -ne 0) { throw 'Generated scalar result check failed.' }
            $compilerVersion = & $rustCommand --version
            $compilerVersion | Set-Content -LiteralPath (Join-Path $OutputDirectory 'compiler.txt') -Encoding utf8
        }
    }
} finally { Pop-Location; $env:CARGO_INCREMENTAL=$previousIncremental }
