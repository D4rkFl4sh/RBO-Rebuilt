param([string]$Version,[long]$Size,[string]$Digest)
$ErrorActionPreference='Stop'
if($Version -cnotmatch '^\d+\.\d+\.\d+$' -or $Size -le 0 -or $Size -ge 2GB -or
   $Digest -cnotmatch '^sha256:[a-f0-9]{64}$'){
 throw 'The update does not have valid download metadata.'
}
$cache=Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/Updates'
[void][IO.Directory]::CreateDirectory($cache)
$installer=Join-Path $cache "RBO-Rebuilt-v$Version.exe"
$temporary=Join-Path $cache ([guid]::NewGuid().ToString('N')+'.download')
try{
 $url="https://github.com/D4rkFl4sh/RBO-Rebuilt/releases/download/v$Version/RBO-Rebuilt-v$Version.exe"
 Invoke-WebRequest -Uri $url -OutFile $temporary -UseBasicParsing -UserAgent 'RBO-Rebuilt' -TimeoutSec 1800
 if((Get-Item -LiteralPath $temporary).Length -ne $Size -or
    (Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash -ine $Digest.Substring(7)){
  throw 'The downloaded installer did not match the release checksum.'
 }
 if([IO.File]::Exists($installer)){[IO.File]::Replace($temporary,$installer,[NullString]::Value)}
 else{[IO.File]::Move($temporary,$installer)}
 foreach($older in Get-ChildItem -LiteralPath $cache -File){
  if($older.FullName -ne $installer -and $older.Name -cmatch '^RBO-Rebuilt-v\d+\.\d+\.\d+\.exe$'){
   Remove-Item -LiteralPath $older.FullName -ErrorAction SilentlyContinue
  }
 }
 return $installer
}finally{
 if([IO.File]::Exists($temporary)){[IO.File]::Delete($temporary)}
}
