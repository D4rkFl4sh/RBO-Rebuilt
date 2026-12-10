param([Parameter(Mandatory=$true)][string]$PlanPath, [switch]$Apply)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$planFile=(Resolve-Path -LiteralPath $PlanPath).Path
if (-not $planFile.StartsWith($root+'\out\maintenance\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Plan outside maintenance directory.'}
$plan=Get-Content -LiteralPath $planFile -Raw | ConvertFrom-Json
if ([IO.Path]::GetFullPath($plan.root) -ne $root) {throw 'Wrong checkout.'}
$canonicalHashes=@{}
$checked=@()
function Confirm-ArtifactPath([string]$relative) {
    if (($relative -split '[/\\]') -contains '..') {throw 'Parent traversal is not an artifact path.'}
    if ($relative -notmatch '(^|/)target/' -or $relative -notmatch '/lib[^/]+\.(rlib|rmeta)$') {throw 'Only static Rust dependency artifacts are eligible.'}
    $absolute=[IO.Path]::GetFullPath((Join-Path $root $relative))
    if (-not $absolute.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Artifact escaped checkout.'}
    $item=Get-Item -LiteralPath $absolute -Force
    while ($item.FullName -ne $root) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Linked artifacts require review.'}
        $item=if($item -is [IO.DirectoryInfo]){$item.Parent}else{$item.Directory}
        if (-not $item) {throw 'Artifact ancestor outside checkout.'}
    }
    return $absolute
}
foreach ($entry in $plan.items) {
    if ($entry.category -ne 'C' -or -not $entry.packages) {throw 'Missing duplicate classification or registry provenance.'}
    $path=Confirm-ArtifactPath $entry.path
    $canonical=Confirm-ArtifactPath $entry.canonical
    if ($canonical -eq $path) {throw 'Cannot delete retained canonical copy.'}
    if (-not $canonicalHashes.ContainsKey($canonical)) {$canonicalHashes[$canonical]=(Get-FileHash -LiteralPath $canonical -Algorithm SHA256).Hash.ToLowerInvariant()}
    if ($canonicalHashes[$canonical] -ne $entry.sha256 -or
        (Get-Item -LiteralPath $path).Length -ne $entry.bytes -or
        (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256) {throw 'Duplicate changed after classification.'}
    $checked+=@{path=$path;canonical=$canonical;sha256=$entry.sha256;bytes=$entry.bytes;category='C'}
}
# No canonical file may itself be scheduled for removal.
$removedPaths=@{}
foreach($entry in $checked){$removedPaths[$entry.path]=$true}
foreach($entry in $checked){if($removedPaths.ContainsKey($entry.canonical)){throw 'Canonical copy occurs in deletion set.'}}
$journal=Join-Path (Split-Path -Parent $planFile) 'dependency-deletions.jsonl'
foreach ($entry in $checked) {
    if ($Apply) {
        Remove-Item -LiteralPath $entry.path -Force
        ($entry|ConvertTo-Json -Compress)|Add-Content -LiteralPath $journal
    }
}
@{applied=[bool]$Apply;files=$checked.Count;bytes=($checked|Measure-Object -Property bytes -Sum).Sum}|ConvertTo-Json -Compress
