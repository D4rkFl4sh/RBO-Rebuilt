# Experimental build-time compatibility asset. Never runs a game or player.
param([Parameter(Mandatory=$true)][string]$SourceMovie,
      [Parameter(Mandatory=$true)][string]$OutputDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$source=(Resolve-Path -LiteralPath $SourceMovie).Path
$dest=[IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
$allowed=[IO.Path]::GetFullPath((Join-Path $root 'out'))+[IO.Path]::DirectorySeparatorChar
if(-not $dest.StartsWith($allowed,[StringComparison]::OrdinalIgnoreCase) -or (Test-Path -LiteralPath $dest)){throw 'Use a new directory under project/out.'}
$workspaceDrive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($root))
if(-not $workspaceDrive.IsReady -or $workspaceDrive.AvailableFreeSpace -lt 3GB){throw 'Insufficient free disk space for the prepared movie.'}
$ffmpeg='C:\Decompiler\Projects\tools\ffmpeg\ffmpeg-master-latest-win64-gpl-shared\bin\ffmpeg.exe'
$before=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
New-Item -ItemType Directory -Path $dest | Out-Null
$asset=Join-Path $dest 'opening.avi'
$arguments=@('-hide_banner','-nostdin','-n','-i',$source,'-map','0:v:0','-map','0:a:0','-c:v','rawvideo','-pix_fmt','bgr24','-r','30000/1001','-fps_mode','cfr','-c:a','pcm_s16le','-ar','44100','-f','avi',$asset)
& $ffmpeg @arguments > (Join-Path $dest 'prepare.log') 2>&1
if($LASTEXITCODE -ne 0){throw 'Preparation failed; preserve log and partial output.'}
if((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant() -ne $before){throw 'Original movie changed during preparation.'}
@{source=$source;source_sha256=$before;asset=$asset;asset_sha256=(Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant();ffmpeg=$ffmpeg;ffmpeg_sha256=(Get-FileHash -LiteralPath $ffmpeg -Algorithm SHA256).Hash.ToLowerInvariant();arguments=$arguments;scope='Decoded RGB24/PCM build asset; no lossy recompression; source untouched; manual validation pending'} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $dest 'asset-manifest.json') -Encoding UTF8
