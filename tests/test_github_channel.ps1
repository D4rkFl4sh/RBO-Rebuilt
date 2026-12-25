# Called by the synthetic feed test. Restrict both publisher and client to local files.
$ErrorActionPreference='Stop'
$scripts=Join-Path $Root 'scripts'
$remote=Join-Path $Root 'channel.git'
$null=New-Item -ItemType Directory -Path $scripts,"$Root/out/update-tools/release","$Root/.updates/testing"
Copy-Item -LiteralPath $Updater -Destination "$Root/out/update-tools/release/rbo-update.exe"
Copy-Item -LiteralPath "$Root/Updater/update-public.blob" -Destination "$Root/.updates/testing/update-public.blob"
$env:GIT_ALLOW_PROTOCOL='file'
& git.exe init -q --bare $remote
if($LASTEXITCODE){throw 'Cannot initialize local feed'}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../Cargo.toml') -Destination "$Root/Cargo.toml"
foreach($name in 'project_version.ps1','github_testing.ps1','tester_update.ps1','sync_portable_channel.ps1','new_testing_patch.ps1','publish_testing_channel.ps1'){
    $source=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../scripts/$name"))
    $source=$source.Replace('ssh://git@ssh.github.com:443/D4rkFl4sh/RBO-Native-Updates.git',([uri]$remote).AbsoluteUri)
    $source=$source.Replace("['GIT_ALLOW_PROTOCOL']='ssh'","['GIT_ALLOW_PROTOCOL']='file'")
    $source=$source.Replace('$identity=Get-RboTestingIdentity','$identity=@{key="unused";hosts="unused"}')
    if($name -eq 'publish_testing_channel.ps1'){
        $source=$source.Replace('https://github.com/D4rkFl4sh/RBO-Native-Updates.git',([uri]$remote).AbsoluteUri)
        if($source.Contains('github.com')){throw 'Unexpected external repository'}
    }
    [IO.File]::WriteAllText("$scripts/$name",$source)
}
. "$scripts/tester_update.ps1"
$origin='https://github.com/D4rkFl4sh/RBO-Native-Updates'
@{endpoint=$origin}|ConvertTo-Json|Set-Content -LiteralPath "$Root/Updater/update-policy.json" -Encoding UTF8
[IO.File]::Move("$Root/UserData/active-core.json","$Root/UserData/http-test.json")
foreach($name in 'one','two'){
    $dir=Join-Path $Root "$name/testing/$($pkg.runtime_sha256.ToLowerInvariant())"
    & "$scripts/publish_testing_channel.ps1" -Base $base -Candidate $dir -Publish -Confirm:$false
    $decision=@{answer=$true}
    Install-RboUpdate $Root $null $origin $decision
    if($decision.progress.percent -ne 95){throw 'Missing activation progress'}
    $selected=Get-RboActiveCore $Root $pkg
    if(-not $selected.revision -or $selected.sequence -ne $(if($name -eq 'one'){1}else{2})){throw 'Wrong Git selection'}
}
if((Install-RboUpdate $Root $null $origin) -ne 'No updates available.'){throw 'Repeated update was not skipped'}
'Local Git channel publication, binary transfer, selection and repeat check passed.'
. "$scripts/sync_portable_channel.ps1"
$null=New-Item -ItemType Directory -Path "$Root/Portable/Runtime/image"
$null=New-Item -ItemType Directory -Path "$Root/Portable/scripts"
[IO.File]::WriteAllText("$Root/scripts/rbo_launcher.ps1",'original launcher')
[IO.File]::WriteAllText("$Root/Portable/scripts/rbo_launcher.ps1",'updated launcher')
$pkg.files=@(@{path='scripts/rbo_launcher.ps1';bytes=(Get-Item "$Root/scripts/rbo_launcher.ps1").Length;sha256=(Get-FileHash "$Root/scripts/rbo_launcher.ps1").Hash})
$pkg | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$Root/portable-package.json" -Encoding UTF8
[IO.File]::WriteAllText("$Root/Portable/Runtime/image/image-manifest.json",'synthetic')
Copy-Item -LiteralPath $base -Destination "$Root/Portable/Runtime/rbo-bounded-init.exe"
Copy-Item -LiteralPath "$Root/portable-package.json" -Destination "$Root/Portable/portable-package.json"
$oldBase=Save-TestingBase $Root
$signer=[Security.Cryptography.ECDsaCng]::new(256)
try{
 $pub=$signer.Key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
 [IO.File]::WriteAllBytes("$Root/.updates/testing/update-public.blob",$pub)
 [IO.File]::WriteAllBytes("$Root/Updater/update-public.blob",$pub)
 foreach($i in 1,2){
  $bytes=[byte[]]([IO.File]::ReadAllBytes($target)+[byte]$i)
  # Publish directly from a selected development build. The existing local
  # Portable must retain its original executable and package manifest.
  $localHash=(Get-FileHash "$Root/Portable/Runtime/rbo-bounded-init.exe").Hash
  $localPackageHash=(Get-FileHash "$Root/Portable/portable-package.json").Hash
  $relative="out/dev-$i"
  $dev=Join-Path $Root $relative
  $null=New-Item -ItemType Directory -Path "$dev/target/debug","$dev/image" -Force
  $null=New-Item -ItemType Directory -Path "$Root/out/launcher" -Force
  [IO.File]::WriteAllBytes("$dev/target/debug/rbo-bounded-init.exe",$bytes)
  Copy-Item "$Root/Portable/Runtime/image/image-manifest.json" "$dev/image/image-manifest.json"
  $expected=(Get-FileHash "$dev/target/debug/rbo-bounded-init.exe").Hash
  $image=(Get-FileHash "$dev/image/image-manifest.json").Hash
  @{activation_ready=$true;product_version="1.1.$i";image_manifest_sha256=$image;compilation_storage=@{executable_sha256=$expected}}|ConvertTo-Json -Depth 3|Set-Content "$dev/build-manifest.json"
  @{build=$relative;product_version="1.1.$i";executable_sha256=$expected}|ConvertTo-Json|Set-Content "$Root/out/launcher/current-build.json"
  $selected=Get-SelectedTestingTarget $Root
  $newBase=Save-TestingExecutable $Root $selected.exe $selected.hash $selected.image
  Sync-TestingBases $Root $newBase $signer ('a'*40) $selected.version "$Root/Portable/scripts/rbo_launcher.ps1"
  if((Get-FileHash "$Root/Portable/Runtime/rbo-bounded-init.exe").Hash -ne $localHash -or
      (Get-FileHash "$Root/Portable/portable-package.json").Hash -ne $localPackageHash){throw 'Publication modified the local Portable'}
  Install-RboUpdate $Root $null $origin @{answer=$true}
  if((Get-RboActiveCore $Root $pkg).hash -ne $expected){throw 'Wrong updated Portable'}
  $actual=Get-Content -LiteralPath "$Root/portable-package.json" -Raw | ConvertFrom-Json
  if([IO.File]::ReadAllText("$Root/scripts/rbo_launcher.ps1") -cne 'updated launcher' -or
      $actual.files[0].sha256 -ine (Get-FileHash "$Root/scripts/rbo_launcher.ps1").Hash -or
      [IO.File]::ReadAllText("$Root/UserData/keep.sav") -ne 'intact'){
      throw 'Launcher update or saved data mismatch.'
  }
 }
 $before=git -C $remote show-ref
 Sync-TestingBases $Root $newBase $signer ('a'*40) "1.1.$i"
 if(Compare-Object $before (git -C $remote show-ref)){throw 'Duplicate push'}
 if(@($before).Count -ne 3 -or ($before -match 'refs/tags/')){throw 'Unexpected refs'}
 'Two selected development revisions, unchanged local Portable, multiple bases, no tags and repeat sync passed.'
}finally{$signer.Dispose()}
