param($Root,$Updater,$Port)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../scripts/tester_update.ps1')
$make=Join-Path $PSScriptRoot '../scripts/new_testing_patch.ps1'
foreach($dir in 'Runtime','UserData','Updater'){$null=New-Item -ItemType Directory -Path (Join-Path $Root $dir)}
$base=Join-Path $Root 'Runtime/rbo-bounded-init.exe'
$target=Join-Path $Root 'synthetic.exe'
[IO.File]::WriteAllText($base,'synthetic base')
Add-Type -OutputAssembly $target -OutputType ConsoleApplication -TypeDefinition @'
public class Synthetic {
 public static int Main(string[] args) {
  if(args.Length!=1 || args[0]!="--check-artifact") return 1;
  System.Console.WriteLine("{\"artifact_verified\":true,\"game_executed\":false,\"source_sha256\":\"fixture\"}");
  return 0;
 }
}
'@
$pkg=@{product_version=(& (Join-Path $PSScriptRoot '../scripts/project_version.ps1'));runtime_sha256=(Get-FileHash -LiteralPath $base).Hash;source_sha256='fixture'}
$pkg | ConvertTo-Json | Set-Content -LiteralPath "$Root/portable-package.json" -Encoding UTF8
Copy-Item -LiteralPath $Updater -Destination "$Root/Updater/rbo-update.exe"
$signer=[Security.Cryptography.ECDsaCng]::new(256)
try{
 [IO.File]::WriteAllBytes("$Root/Updater/update-public.blob",$signer.Key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob))
 $n=0
 foreach($version in 'one','two'){
  $n++
  $null=& $make -Updater $Updater -Base $base -Target $target -Destination "$Root/$version" -Signer $signer -Sequence $n -Version "1.0.$n" -Commit ('a'*40)
 }
}finally{$signer.Dispose()}
$origin="http://127.0.0.1:$Port"
@{endpoint=$origin}|ConvertTo-Json|Set-Content -LiteralPath "$Root/Updater/update-policy.json" -Encoding UTF8
$secret=ConvertTo-SecureString $env:RBO_FIXTURE_SECRET -AsPlainText -Force
$env:RBO_FIXTURE_SECRET=$null
$bad=ConvertTo-SecureString ('z'*24) -AsPlainText -Force
function Request-Fixture($mode,$pass,$expect){
 [IO.File]::WriteAllText("$Root/mode",$mode)
 try{$result=Install-RboUpdate $Root $pass $origin @{answer=$true}}
 catch{
  if($expect){throw}
  Write-Output "Rejected $mode ($($_.Exception.Message))"
  return
 }
 if(-not $expect){throw "Accepted $mode"}
 Write-Output $result
}
[IO.File]::WriteAllText("$Root/UserData/keep.sav",'intact')
Request-Fixture one $bad $false
Request-Fixture redirect $secret $false
[IO.File]::WriteAllText("$Root/mode",'one')
$worker=[PowerShell]::Create()
try{
 $lib=(Resolve-Path (Join-Path $PSScriptRoot '../scripts/tester_update.ps1')).Path
 [void]$worker.AddScript('param($lib,$root,$secret,$origin) . $lib; Install-RboUpdate $root $secret $origin @{answer=$true}').AddArgument($lib).AddArgument($Root).AddArgument($secret).AddArgument($origin)
 $pending=$worker.BeginInvoke()
 $worker.EndInvoke($pending)
 if($worker.HadErrors){throw ($worker.Streams.Error|Out-String)}
}finally{$worker.Dispose()}
Request-Fixture one $secret $true
Request-Fixture tampered $secret $false
Request-Fixture broken $secret $false
if((Get-RboActiveCore $Root $pkg).sequence -ne 1){throw 'Active build lost'}
$lock=[IO.File]::Open("$Root/UserData/.session.lock",'OpenOrCreate','ReadWrite','None')
try{Request-Fixture two $secret $false}finally{$lock.Dispose()}
$pkg.source_sha256='incorrect'
$pkg | ConvertTo-Json | Set-Content -LiteralPath "$Root/portable-package.json" -Encoding UTF8
Request-Fixture two $secret $false
$pkg.source_sha256='fixture'
$pkg | ConvertTo-Json | Set-Content -LiteralPath "$Root/portable-package.json" -Encoding UTF8
Request-Fixture two $secret $true
Request-Fixture one $secret $false
$current=Get-RboActiveCore $Root $pkg
if($current.version -ne '1.0.2' -or $current.sequence -ne 2 -or (Get-FileHash -LiteralPath $current.path).Hash -ne (Get-FileHash -LiteralPath $target).Hash){throw 'Wrong active build'}
if([IO.File]::ReadAllText("$Root/UserData/keep.sav") -ne 'intact' -or (Get-ChildItem "$Root/UserData/update-*")){throw 'Storage regression'}
'Offline selection, authenticated reconstruction, replay protection and save preservation OK.'
& (Join-Path $PSScriptRoot 'test_github_channel.ps1')
