# Prepare user-supplied local artwork, never alter or distribute the PNG.
param([Parameter(Mandatory=$true)][string]$SourceImage,[Parameter(Mandatory=$true)][string]$OutputDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$out=[IO.Path]::GetFullPath($OutputDirectory,$root)
$allowed=[IO.Path]::GetFullPath((Join-Path $root 'out'))+[IO.Path]::DirectorySeparatorChar
if(-not $out.StartsWith($allowed,[StringComparison]::OrdinalIgnoreCase)){throw 'El bezel preparado debe estar dentro de out.'}
$source=(Resolve-Path -LiteralPath $SourceImage).Path
if((Get-Item -LiteralPath $source).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'No se admiten imagenes enlazadas.'}
$sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()
New-Item -ItemType Directory -Force -Path $out | Out-Null
if((Get-Item -LiteralPath $out).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'No se admiten carpetas enlazadas.'}
$asset=Join-Path $out ('bezel-'+$sha.Substring(0,16)+'.rbo')
$manifest=$asset+'.json'
if((Test-Path -LiteralPath $asset) -and (Test-Path -LiteralPath $manifest)){
 $m=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8|ConvertFrom-Json
 if($m.prepare_version -eq 2 -and $m.source_sha256 -eq $sha -and (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant() -eq $m.asset_sha256){return $m}
}
Add-Type -AssemblyName System.Drawing
$image=$null;$bitmap=$null;$graphics=$null;$locked=$null
try{
 $image=[Drawing.Image]::FromFile($source)
 $w=$image.Width;$h=$image.Height
 if($w -lt 1 -or $h -lt 1 -or $w -gt 4096 -or $h -gt 4096){throw 'Dimensiones de bezel fuera de limites.'}
 $bitmap=[Drawing.Bitmap]::new($w,$h,[Drawing.Imaging.PixelFormat]::Format32bppArgb)
 $graphics=[Drawing.Graphics]::FromImage($bitmap)
 # Presentation shader treats the finished frame as opaque. Composite the
 # supplied transparency over black once, avoiding colored transparent fringes.
 $graphics.Clear([Drawing.Color]::Black)
 $graphics.CompositingMode=[Drawing.Drawing2D.CompositingMode]::SourceOver
 $graphics.DrawImageUnscaled($image,0,0)
 $rect=[Drawing.Rectangle]::new(0,0,$w,$h)
 $locked=$bitmap.LockBits($rect,[Drawing.Imaging.ImageLockMode]::ReadOnly,[Drawing.Imaging.PixelFormat]::Format32bppArgb)
 if($locked.Stride -ne $w*4){throw 'Disposicion BGRA inesperada.'}
 $bytes=[byte[]]::new(12+$w*$h*4)
 [Array]::Copy([Text.Encoding]::ASCII.GetBytes('RBOB'),0,$bytes,0,4)
 [Array]::Copy([BitConverter]::GetBytes([uint32]$w),0,$bytes,4,4)
 [Array]::Copy([BitConverter]::GetBytes([uint32]$h),0,$bytes,8,4)
 [Runtime.InteropServices.Marshal]::Copy($locked.Scan0,$bytes,12,$w*$h*4)
 [IO.File]::WriteAllBytes($asset,$bytes)
 $m=[pscustomobject]@{source=$source;source_sha256=$sha;asset=$asset;asset_sha256=(Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant();width=$w;height=$h;format='RBOB BGRA8 over black';prepare_version=2;layout='uniform scale; centered4:3 content covers inner edges; no image squeeze'}
 [IO.File]::WriteAllText($manifest,($m|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
 return $m
}finally{
 if($locked){$bitmap.UnlockBits($locked)}
 if($graphics){$graphics.Dispose()}
 if($bitmap){$bitmap.Dispose()}
 if($image){$image.Dispose()}
}
