param([switch]$Apply,[ValidatePattern('^[0-9a-f]{32}$')][string]$HistoryToken)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
if($HistoryToken){
 # The worker owns its log even after the Builder process has exited.
 $log=Join-Path $root "out/launcher/history-$HistoryToken.log"
 try{& $PSCommandPath -Apply:$Apply *> $log}
 catch{Add-Content -LiteralPath $log -Value ("RBO_HISTORY deferred "+$_.Exception.Message);exit 1}
 return
}
if (Get-Process -Name cargo,rustc,rbo-bounded-init -ErrorAction SilentlyContinue){throw 'Close the game and builders before rotating builds.'}
if(-not $Apply){
 & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' -B (Join-Path $PSScriptRoot 'prepare_build_retention.py') --dry-run
 if($LASTEXITCODE){throw 'Retention dry run failed.'}
 return
}
$clock=[Diagnostics.Stopwatch]::StartNew()
$pins=[Collections.Generic.List[IO.FileStream]]::new()
$lease=[IO.File]::Open((Join-Path $root 'out/.build-retention.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try {
 $planPath=& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' (Join-Path $PSScriptRoot 'prepare_build_retention.py') --keep 10 --deduplicate
 if($LASTEXITCODE -ne 0){throw 'Archive preparation failed; no artifacts removed.'}
 if(-not $planPath){Write-Output 'Build retention: ten or fewer available builds; no rotation needed.';return}
 $plan=Get-Content -LiteralPath $planPath -Raw|ConvertFrom-Json
 if($plan.root -ne $root -or -not $plan.verified){throw 'Unexpected archive plan.'}
 if(!$plan.deduplicated){
 $archive=Join-Path $root $plan.archive
 if((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $plan.archive_sha256){throw 'Verified archive changed.'}
 }
 $selected=(Get-Content -LiteralPath (Join-Path $root 'out/launcher/current-build.json') -Raw|ConvertFrom-Json).build
 if($plan.retained -notcontains $selected){throw 'Selection changed during archival; all loose files preserved.'}
 $checked=[Collections.Generic.List[object]]::new()
 foreach($entry in $plan.items){
  $rel=$entry.path.Replace('\','/')
  if($entry.category -ne 'C' -or $rel -notmatch '^out/.+/target/debug/(rbo-bounded-init\.exe|rbo_bounded_init\.pdb)$' -or $rel.StartsWith($selected+'/')){throw 'Unreviewed artifact path.'}
  if(($rel -split '/') -contains '..'){throw 'Path traversal.'}
  $absolute=[IO.Path]::GetFullPath((Join-Path $root $rel))
  if(-not $absolute.StartsWith($root+'\out\',[StringComparison]::OrdinalIgnoreCase)){throw 'Artifact outside output tree.'}
  $file=Get-Item -LiteralPath $absolute -Force;$cursor=$file
  while($cursor.FullName -ne $root){if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked artifact.'};$cursor=if($cursor -is [IO.DirectoryInfo]){$cursor.Parent}else{$cursor.Directory};if(-not $cursor){throw 'Outside project.'}}
  if($file.PSIsContainer -or $file.Length -ne $entry.bytes -or (Get-FileHash -LiteralPath $absolute -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256){throw 'Artifact changed after archival.'}
  if($plan.deduplicated){
   $ref=$entry.retained_copy
   if($plan.retained -notcontains $ref -or $ref -notmatch '^out/.+' -or ($ref -split '[/\\]') -contains '..' -or
      $plan.retained -contains ($rel -replace '/target/debug/.*$','') -or $rel -notmatch '/personal-[^/]+/target/debug/rbo-bounded-init\.exe$'){throw 'Invalid duplicate reference.'}
   $peer=Get-Item -LiteralPath (Join-Path $root "$ref/target/debug/rbo-bounded-init.exe")
   $cursor=$peer
   while($cursor.FullName -ne $root){
    if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked reference.'}
    $cursor=if($cursor -is [IO.DirectoryInfo]){$cursor.Parent}else{$cursor.Directory}
    if(!$cursor){throw 'Reference outside project.'}
   }
   $pin=[IO.File]::Open($peer.FullName,'Open','Read','Read')
   $pins.Add($pin)
   if($pin.Length -ne $entry.bytes -or (Get-FileHash -InputStream $pin).Hash -ine $entry.sha256){throw 'Retained copy changed.'}
  }
  $checked.Add(@{path=$absolute;relative=$rel;bytes=$file.Length;ticks=$file.LastWriteTimeUtc.Ticks;sha256=$entry.sha256})
 }
 $journal=Join-Path (Split-Path -Parent $planPath) 'retired.jsonl';$writer=[IO.StreamWriter]::new([IO.File]::Open($journal,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read));$writer.AutoFlush=$true
 try {foreach($item in $checked){$file=Get-Item -LiteralPath $item.path;if($file.Length -ne $item.bytes -or $file.LastWriteTimeUtc.Ticks -ne $item.ticks){throw 'Artifact changed during rotation.'};Remove-Item -LiteralPath $item.path -Force;if(Test-Path -LiteralPath $item.path){throw 'Artifact retirement failed.'};$writer.WriteLine((@{path=$item.relative;bytes=$item.bytes;sha256=$item.sha256;category='C';archive=$plan.archive}|ConvertTo-Json -Compress))}}finally{$writer.Dispose()}
 $result=@{kept=$plan.retained;retired_builds=$plan.retired.Count;loose_bytes_removed=($checked|Measure-Object bytes -Sum).Sum;archive_bytes=$plan.archive_bytes;plan=$planPath}
 $result|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $root 'out/launcher/build-retention.json') -Encoding utf8
 $result|ConvertTo-Json -Depth 5 -Compress
 # Keep ten verified active developer builds. The archive journal remains;
 # old personal executables and symbols no longer accumulate indefinitely.
 & 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' -B (Join-Path $PSScriptRoot 'prepare_build_retention.py') --prune-retired-personal
 if($LASTEXITCODE){throw 'Retired personal archive pruning deferred.'}
}finally{
 foreach($pin in $pins){$pin.Dispose()}
 $lease.Dispose()
 Write-Host ("RBO_BUILD_TIMING history_ms={0}" -f $clock.ElapsedMilliseconds)
}
