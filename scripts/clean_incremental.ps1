param([Parameter(Mandatory=$true)][string]$PlanPath, [switch]$Apply)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$planFile=(Resolve-Path -LiteralPath $PlanPath).Path
if (-not $planFile.StartsWith($root+'\out\maintenance\',[StringComparison]::OrdinalIgnoreCase)) { throw 'Plan must be under project/out/maintenance.' }
$plan=Get-Content -LiteralPath $planFile -Raw | ConvertFrom-Json
if ([IO.Path]::GetFullPath($plan.root) -ne $root) {throw 'Plan root differs from this checkout.'}
$checked=@()
foreach ($entry in $plan.items) {
    if ($entry.category -ne 'B') {throw 'Only classified incremental caches are supported.'}
    $path=[IO.Path]::GetFullPath((Join-Path $root $entry.path))
    if (-not $path.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase) -or
        $entry.path -notmatch '(^|/)target/(debug|release)/incremental$') {throw "Unsafe cache target: $path"}
    $ancestor=Get-Item -LiteralPath $path -Force
    while ($ancestor.FullName -ne $root) {
        if ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Directory links are not cleanup targets.'}
        $ancestor=$ancestor.Parent
        if (-not $ancestor) {throw 'Target escaped project root.'}
    }
    $target=Split-Path -Parent (Split-Path -Parent $path)
    $crate=Split-Path -Parent $target
    foreach ($name in @('Cargo.toml','Cargo.lock')) {
        if (-not (Test-Path -LiteralPath (Join-Path $crate $name) -PathType Leaf)) {throw 'Missing regeneration manifest.'}
    }
    $children=@(Get-ChildItem -LiteralPath $path -Force -Recurse)
    if (@($children | Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count) {throw 'Linked cache contents require review.'}
    $files=@($children | Where-Object {-not $_.PSIsContainer})
    $bytes=($files | Measure-Object -Property Length -Sum).Sum
    if ($files.Count -ne $entry.files -or $bytes -ne $entry.bytes) {throw "Cache changed after classification: $path"}
    $checked+=@{path=$path;files=$files.Count;bytes=$bytes}
}
# All resolved absolute paths are verified before the first recursive deletion.
$journal=Join-Path (Split-Path -Parent $planFile) 'incremental-deletions.jsonl'
foreach ($entry in $checked) {
    if ($Apply) {
        Remove-Item -LiteralPath $entry.path -Recurse -Force
        if (Test-Path -LiteralPath $entry.path) {throw 'Cache removal incomplete.'}
        ($entry | ConvertTo-Json -Compress) | Add-Content -LiteralPath $journal
    }
}
@{applied=[bool]$Apply;directories=$checked.Count;files=($checked|Measure-Object -Property files -Sum).Sum;bytes=($checked|Measure-Object -Property bytes -Sum).Sum}|ConvertTo-Json -Compress
