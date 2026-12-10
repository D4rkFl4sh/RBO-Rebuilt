param([Parameter(Mandatory=$true)][string]$PlanPath,[switch]$Apply)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$planFile=(Resolve-Path -LiteralPath $PlanPath).Path
if (-not $planFile.StartsWith($root+'\out\maintenance\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Plan must be local maintenance evidence.'}
$plan=Get-Content -LiteralPath $planFile -Raw -Encoding utf8 | ConvertFrom-Json
if ([IO.Path]::GetFullPath($plan.root) -ne $root) {throw 'Wrong project root.'}
if (Get-Process -Name cargo,rustc,rbo-bounded-init -ErrorAction SilentlyContinue) {throw 'Close builders/probes before cache maintenance.'}
function Confirm-LocalPath([string]$relative) {
    if ([IO.Path]::IsPathRooted($relative) -or ($relative -split '[/\\]') -contains '..') {throw 'Expected a project-relative path.'}
    $absolute=[IO.Path]::GetFullPath((Join-Path $root $relative))
    if (-not $absolute.StartsWith($root+'\out\',[StringComparison]::OrdinalIgnoreCase) -and -not $absolute.StartsWith($root+'\target\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Only output/cache paths are eligible.'}
    $item=Get-Item -LiteralPath $absolute -Force
    if ($item.PSIsContainer) {throw 'This cleaner only removes individual files.'}
    $cursor=$item
    while ($cursor.FullName -ne $root) {
        if ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Linked paths require separate review.'}
        $cursor=if ($cursor -is [IO.DirectoryInfo]) {$cursor.Parent} else {$cursor.Directory}
        if (-not $cursor) {throw 'Path escaped root.'}
    }
    return $item
}
$canonicalHashes=@{}
$checked=[Collections.Generic.List[object]]::new()
$deletedPaths=@{}
foreach($entry in $plan.items) {
    if ($entry.category -ne 'C') {throw 'Only classified identical copies are allowed.'}
    $relative=$entry.path.Replace('\','/')
    $library=$relative -match '^out/.+/target/(debug|release)/(build|deps)/.+\.(rlib|rmeta)$'
    $ranking=$relative -match '^out/(f3-init|f4-startup)/[^/]+/configuration-[1-9][0-9]*/TARanking\.sav$'
    if (-not $library -and -not $ranking) {throw "Unreviewed file type: $relative"}
    if ($ranking -and (-not $entry.success_evidence -or $entry.nlink -ne 1)) {throw 'Ranking requires successful experiment evidence and independent storage.'}
    $file=Confirm-LocalPath $entry.path
    $canonical=Confirm-LocalPath $entry.canonical
    if ($file.FullName -eq $canonical.FullName) {throw 'Canonical cannot be deleted.'}
    if ($deletedPaths.ContainsKey($file.FullName)) {throw 'Duplicate deletion entry.'}
    $deletedPaths[$file.FullName]=$true
    if (-not $canonicalHashes.ContainsKey($canonical.FullName)) {
        $canonicalHashes[$canonical.FullName]=@{hash=(Get-FileHash -LiteralPath $canonical.FullName -Algorithm SHA256).Hash.ToLowerInvariant();bytes=$canonical.Length;ticks=$canonical.LastWriteTimeUtc.Ticks}
    }
    $retained=$canonicalHashes[$canonical.FullName]
    if ($file.Length -ne $entry.bytes -or $retained.bytes -ne $entry.bytes -or $retained.hash -ne $entry.sha256 -or (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256) {throw 'Content changed after classification.'}
    $checked.Add(@{path=$file.FullName;relative=$relative;canonical=$canonical.FullName;bytes=$file.Length;sha256=$entry.sha256;ticks=$file.LastWriteTimeUtc.Ticks;canonical_ticks=$canonical.LastWriteTimeUtc.Ticks})
}
foreach($entry in $checked) {if ($deletedPaths.ContainsKey($entry.canonical)) {throw 'Retained canonical occurs in deletion set.'}}
# All absolute file paths, hashes and retained copies are checked before mutation.
$journal=$planFile+'.deletions.jsonl'
$writer=$null
try {
    if ($Apply) {
        if (Test-Path -LiteralPath $journal) {throw 'Journal exists; do not repeat an applied plan.'}
        $writer=[IO.StreamWriter]::new([IO.File]::Open($journal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read))
        $writer.AutoFlush=$true
        foreach($entry in $checked) {
            $file=Get-Item -LiteralPath $entry.path
            $canonical=Get-Item -LiteralPath $entry.canonical
            if ($file.Length -ne $entry.bytes -or $file.LastWriteTimeUtc.Ticks -ne $entry.ticks -or $canonical.Length -ne $entry.bytes -or $canonical.LastWriteTimeUtc.Ticks -ne $entry.canonical_ticks) {throw 'File changed during maintenance; stopping.'}
            Remove-Item -LiteralPath $entry.path -Force
            if (Test-Path -LiteralPath $entry.path) {throw 'Removal incomplete.'}
            $writer.WriteLine((@{path=$entry.relative;canonical=[IO.Path]::GetRelativePath($root,$entry.canonical).Replace('\','/');category='C';bytes=$entry.bytes;sha256=$entry.sha256} | ConvertTo-Json -Compress))
        }
    }
} finally {if ($null -ne $writer) {$writer.Dispose()}}
@{applied=[bool]$Apply;files=$checked.Count;bytes=($checked|Measure-Object -Property bytes -Sum).Sum} | ConvertTo-Json -Compress
