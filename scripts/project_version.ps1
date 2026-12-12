# Workspace version is the default for builds predating per-build metadata.
param([switch]$SelectedBuild, [string]$VersionToValidate)

if ($PSBoundParameters.ContainsKey('VersionToValidate')) {
    $candidate = $VersionToValidate.Trim()
    if ($candidate -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
        throw 'Usa una version con tres numeros, por ejemplo 0.1.26, sin ceros iniciales.'
    }
    foreach ($part in $candidate.Split('.')) {
        $number = [uint64]0
        if (-not [uint64]::TryParse($part, [ref]$number)) { throw 'Numero de version fuera de rango.' }
    }
    return $candidate
}

if ($SelectedBuild) {
    $root = Split-Path -Parent $PSScriptRoot
    $path = Join-Path $root 'out/launcher/current-build.json'
    if (Test-Path -LiteralPath $path -PathType Leaf) {
        $selection = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($selection.product_version) { return [string]$selection.product_version }
    }
}
$manifest=Get-Content -LiteralPath (Join-Path $PSScriptRoot '../Cargo.toml') -Raw -Encoding UTF8
if($manifest -notmatch '(?ms)^\[workspace\.package\]\s*(?:(?!^\[).)*?^version\s*=\s*"(\d+\.\d+\.\d+)"'){
    throw 'Missing workspace version.'
}
return $Matches[1]
