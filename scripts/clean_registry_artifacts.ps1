param([Parameter(Mandatory=$true)][string]$PlanPath,[switch]$Apply)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$planFile=(Resolve-Path -LiteralPath $PlanPath).Path
if (-not $planFile.StartsWith($root+'\out\maintenance\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Use a local maintenance plan.'}
$plan=Get-Content -LiteralPath $planFile -Raw -Encoding utf8 | ConvertFrom-Json
if ([IO.Path]::GetFullPath($plan.root) -ne $root) {throw 'Wrong project root.'}
if (Get-Process -Name cargo,rustc,rbo-bounded-init -ErrorAction SilentlyContinue) {throw 'Builders/probes remain active.'}
$compiler='C:\Decompiler\Projects\tools\rbo-native\rust\rustup\toolchains\1.100.0-x86_64-pc-windows-msvc\bin\rustc.exe'
if (-not (Test-Path -LiteralPath $compiler -PathType Leaf) -or (& $compiler --version) -notlike 'rustc 1.100.0 *') {throw 'Required pinned compiler unavailable.'}
$inputHashes=@{}
$checked=[Collections.Generic.List[object]]::new()
foreach($entry in $plan.items) {
    if ($entry.category -ne 'B' -or -not $entry.package.source.StartsWith('registry+') -or $entry.package.name -like 'rbo*' -or -not $entry.compiler.StartsWith('rustc 1.100.0 ') -or @($entry.regeneration_inputs).Count -lt 4) {throw 'Missing registry regeneration evidence.'}
    $relative=$entry.path.Replace('\','/')
    if ($relative -notmatch '^out/.+/target/(debug|release)/(build|deps)/.+\.(rlib|rmeta)$' -or ($relative -split '/') -contains '..') {throw 'Only historical compiled registry libraries are eligible.'}
    $absolute=[IO.Path]::GetFullPath((Join-Path $root $relative))
    if (-not $absolute.StartsWith($root+'\out\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Output escaped checkout.'}
    $item=Get-Item -LiteralPath $absolute -Force
    if ($item.PSIsContainer) {throw 'Expected individual file.'}
    $cursor=$item
    while ($cursor.FullName -ne $root) {
        if ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Linked artifacts require review.'}
        $cursor=if($cursor -is [IO.DirectoryInfo]){$cursor.Parent}else{$cursor.Directory}
        if (-not $cursor) {throw 'Path outside checkout.'}
    }
    foreach($input in $entry.regeneration_inputs) {
        if (-not $inputHashes.ContainsKey($input.path)) {$inputHashes[$input.path]=(Get-FileHash -LiteralPath $input.path -Algorithm SHA256).Hash.ToLowerInvariant()}
        if ($inputHashes[$input.path] -ne $input.sha256) {throw 'Regeneration input changed or unavailable.'}
    }
    if ($item.Length -ne $entry.bytes -or (Get-FileHash -LiteralPath $absolute -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256) {throw 'Artifact changed after classification.'}
    $checked.Add(@{path=$absolute;relative=$relative;bytes=$item.Length;ticks=$item.LastWriteTimeUtc.Ticks;sha256=$entry.sha256;category='B'})
}
# Every absolute target and regeneration input is validated before first removal.
$journal=$planFile+'.deletions.jsonl';$writer=$null
try {
    if ($Apply) {
        if (Test-Path -LiteralPath $journal) {throw 'Plan already applied; preserve its journal.'}
        $writer=[IO.StreamWriter]::new([IO.File]::Open($journal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read));$writer.AutoFlush=$true
        foreach($entry in $checked) {
            $file=Get-Item -LiteralPath $entry.path
            if ($file.Length -ne $entry.bytes -or $file.LastWriteTimeUtc.Ticks -ne $entry.ticks) {throw 'Artifact changed during cleanup.'}
            Remove-Item -LiteralPath $entry.path -Force
            if (Test-Path -LiteralPath $entry.path) {throw 'Removal incomplete.'}
            $writer.WriteLine((@{path=$entry.relative;bytes=$entry.bytes;sha256=$entry.sha256;category='B'}|ConvertTo-Json -Compress))
        }
    }
} finally {if($null -ne $writer){$writer.Dispose()}}
@{applied=[bool]$Apply;files=$checked.Count;bytes=($checked|Measure-Object -Property bytes -Sum).Sum}|ConvertTo-Json -Compress
