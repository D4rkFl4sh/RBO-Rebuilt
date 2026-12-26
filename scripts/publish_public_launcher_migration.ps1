# Deliver the public-channel launcher using the legacy signed testing feed.
param([switch]$Publish)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'github_testing.ps1')
$git=Find-RboChannelGit -Developer
$remote='https://github.com/D4rkFl4sh/RBO-Native-Updates.git'
$workingRoot=Join-Path $root '.updates'
$work=Join-Path $workingRoot ('migration-'+[guid]::NewGuid().ToString('N'))
$repo=Join-Path $work 'channel.git'
$python=Join-Path $root '../tools/rbo-native/python/Scripts/python.exe'
$verifier=Join-Path $root 'out/update-tools/release/rbo-update.exe'
$publicKey=Join-Path $workingRoot 'testing/update-public.blob'
$author='D4rkFl4sh'
$email='d4rkfl4sh@gmail.com'

function Run-MigrationGit {
 & $git -C $repo @args
 if($LASTEXITCODE){throw "Git $($args[0]) failed during launcher migration."}
}
function Write-SignedManifest($Manifest,[string]$Path,[Security.Cryptography.ECDsaCng]$Signer){
 $bytes=[Text.Encoding]::UTF8.GetBytes(($Manifest | ConvertTo-Json -Depth 10 -Compress))
 [IO.File]::WriteAllBytes($Path+'.json',$bytes)
 [IO.File]::WriteAllBytes($Path+'.sig',$Signer.SignData($bytes))
}
function Write-MigrationTree([string[]]$Entries){
 $info=[Diagnostics.ProcessStartInfo]::new($git,'mktree --missing')
 $info.WorkingDirectory=$repo
 $info.UseShellExecute=$false
 $info.RedirectStandardInput=$true
 $info.RedirectStandardOutput=$true
 $process=[Diagnostics.Process]::Start($info)
 try{
  $bytes=[Text.Encoding]::UTF8.GetBytes(($Entries -join "`n")+"`n")
  $process.StandardInput.BaseStream.Write($bytes,0,$bytes.Length)
  $process.StandardInput.Close()
  $tree=$process.StandardOutput.ReadToEnd().Trim()
  $process.WaitForExit()
  if($process.ExitCode -ne 0 -or $tree -cnotmatch '^[a-f0-9]{40}$'){throw 'Could not prepare the migration tree.'}
  return $tree
 }finally{$process.Dispose()}
}

try{
 [void][IO.Directory]::CreateDirectory($work)
 $ui=Join-Path $work 'rbo_launcher.ps1'
 & $python -B (Join-Path $PSScriptRoot 'export_testing_launcher.py') --public-migration $ui
 if($LASTEXITCODE){throw 'Could not generate the migration launcher.'}
 $tokens=$null;$errors=$null
 [void][Management.Automation.Language.Parser]::ParseFile($ui,[ref]$tokens,[ref]$errors)
 if($errors -or (Get-Item -LiteralPath $ui).Length -gt 1MB){throw 'The migration launcher is invalid.'}

 & $git clone --bare --filter=blob:none --depth=1 --no-single-branch --no-tags $remote $repo
 if($LASTEXITCODE){throw 'Could not read the scope of the private update feed.'}
 $branches=@(Run-MigrationGit for-each-ref '--format=%(objectname) %(refname)' refs/heads |
  Where-Object {$_ -cmatch '^[a-f0-9]{40} refs/heads/testing-[a-f0-9]{64}$'})
 if(!$branches.Count){throw 'No compatible private update branches were found.'}
 $sequence=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
 $targets=@(foreach($line in $branches){
  if($line -cnotmatch '^([a-f0-9]{40}) (refs/heads/testing-[a-f0-9]{64})$'){throw 'Unexpected private branch.'}
  $tip=$Matches[1];$ref=$Matches[2]
  $entries=@{}
  foreach($entry in (Run-MigrationGit ls-tree $tip)){
   if($entry -cnotmatch '^100644 blob ([a-f0-9]{40})	(?:"([^"]+)\\r"|([^"]+))$'){throw "Unexpected update file on $ref."}
   $name=if($Matches[2]){$Matches[2]}else{$Matches[3]}
   if($entries.ContainsKey($name)){throw "Duplicate update file on $ref."}
   $entries[$name]=$Matches[1]
  }
  if(!$entries['core.patch'] -or !$entries['manifest.json']){throw "Missing legacy manifest on $ref."}
  $core=(Run-MigrationGit cat-file blob $entries['manifest.json'] | Out-String) | ConvertFrom-Json
  if($core.schema_version -ne 1 -or $core.channel -cne 'testing' -or $core.files.Count -ne 1 -or
     $core.files[0].name -cne 'core.patch' -or !$core.rebuild_required){throw "Unexpected legacy manifest on $ref."}
  if($entries['launcher-manifest.json']){
   $prior=(Run-MigrationGit cat-file blob $entries['launcher-manifest.json'] | Out-String) | ConvertFrom-Json
   $sequence=[Math]::Max($sequence,([long]$prior.sequence+1))
  }
  [pscustomobject]@{tip=$tip;ref=$ref;tree=$entries;core=$core}
 })

 $key=[Security.Cryptography.CngKey]::Open('RBO-Native-Testing-2026')
 try{
  $signer=[Security.Cryptography.ECDsaCng]::new($key)
  try{
   $signer.HashAlgorithm=[Security.Cryptography.CngAlgorithm]::Sha256
   $stage=Join-Path $work 'stage'
   [void][IO.Directory]::CreateDirectory($stage)
   $launcherManifest=[ordered]@{
    schema_version=1;channel='testing';target='windows-x86_64';sequence=$sequence
    version='0.2.91';source_commit=(& $git -C $root rev-parse HEAD);launcher_version='0.1.25'
    core_version='0.0.0';tools_version='0.1.25';dependencies_version='1.0.0';minimum_launcher='0.1.25'
    rebuild_required=$false;notes='Migrate the launcher to public GitHub Releases.'
    files=@(@{name='rbo_launcher.ps1';component='launcher';size=(Get-Item -LiteralPath $ui).Length;
      sha256=(Get-FileHash -LiteralPath $ui -Algorithm SHA256).Hash.ToLowerInvariant()})
   }
   Write-SignedManifest $launcherManifest (Join-Path $work 'manifest') $signer
   & $verifier stage $work $stage $publicKey 0 0.1.25
   if($LASTEXITCODE){throw 'The legacy updater rejected the signed migration launcher.'}
   $common=@{
    'rbo_launcher.ps1'=(Run-MigrationGit hash-object -w --no-filters $ui)
    'launcher-manifest.json'=(Run-MigrationGit hash-object -w --no-filters (Join-Path $work 'manifest.json'))
    'launcher-manifest.sig'=(Run-MigrationGit hash-object -w --no-filters (Join-Path $work 'manifest.sig'))
   }
   $refspecs=@(foreach($target in $targets){
    # Retain the previous core blob. Its neutral advertised version makes
    # legacy clients take the signed launcher-only path.
    $target.core.version='0.0.0'
    $target.core.core_version='0.0.0'
    $target.core.notes='Launcher migration only.'
    Write-SignedManifest $target.core (Join-Path $work 'legacy') $signer
    $files=@{}
    foreach($name in $common.Keys){$files[$name]=$common[$name]}
    foreach($ext in 'json','sig'){
     $files["manifest.$ext"]=Run-MigrationGit hash-object -w --no-filters (Join-Path $work "legacy.$ext")
    }
    foreach($name in $target.tree.Keys){
     if(!$files.ContainsKey($name)){$files[$name]=$target.tree[$name]}
    }
    $tree=Write-MigrationTree @($files.Keys | ForEach-Object {"100644 blob $($files[$_])`t$_"})
    $names=@(Run-MigrationGit ls-tree --name-only $tree | Sort-Object)
    if(($names -join ',') -cne (($files.Keys | Sort-Object) -join ',')){
     throw 'The migration tree contains invalid file names.'
    }
    $tip=Run-MigrationGit -c "user.name=$author" -c "user.email=$email" commit-tree $tree -p $target.tip -m 'Migrate Portable launcher to public GitHub Releases'
    "${tip}:$($target.ref)"
   })
  }finally{$signer.Dispose()}
 }finally{$key.Dispose()}

 Run-MigrationGit push --dry-run --atomic --no-follow-tags $remote @refspecs
 if($Publish){Run-MigrationGit push --atomic --no-follow-tags $remote @refspecs}
 Write-Output "Migration launcher verified for $($refspecs.Count) private update branches."
}finally{
 if(Test-Path -LiteralPath $work -PathType Container){
  $resolved=(Resolve-Path -LiteralPath $work).Path
  if((Split-Path -Parent $resolved) -eq $workingRoot -and
     (Split-Path -Leaf $resolved) -cmatch '^migration-[a-f0-9]{32}$'){
   Remove-Item -LiteralPath $resolved -Recurse -Force
  }
 }
}
