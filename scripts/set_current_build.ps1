# Select a materialized, verified own runtime. Existing launchers keep working.
param([Parameter(Mandatory=$true)][string]$BuildDirectory,
      [ValidateSet('title_menu','start_scene')][string]$TestGoal='title_menu')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$out=(Resolve-Path -LiteralPath (Join-Path $root 'out')).Path
$build=(Resolve-Path -LiteralPath (Join-Path $root $BuildDirectory)).Path
if(-not $build.StartsWith(($out+[IO.Path]::DirectorySeparatorChar),[StringComparison]::OrdinalIgnoreCase)){throw 'El build debe estar bajoout.'}
$manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8|ConvertFrom-Json
$exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
$hash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if($manifest.profile -ne 'title-frame' -or $hash -ne $manifest.compilation_storage.executable_sha256){throw 'Build no verificado.'}
$folder=Join-Path $out 'launcher';New-Item -ItemType Directory -Path $folder -Force|Out-Null
$relative=$build.Substring($root.Length+1).Replace('\','/')
$productVersion = if ($manifest.product_version) {
    & (Join-Path $PSScriptRoot 'project_version.ps1') -VersionToValidate $manifest.product_version
} else { & (Join-Path $PSScriptRoot 'project_version.ps1') }
$text=@{build=$relative;product_version=$productVersion;executable_sha256=$hash;test_goal=$TestGoal;visual_acceptance='pending user';selected_on=(Get-Date -Format o)}|ConvertTo-Json
$temporary=Join-Path $folder ('current-'+[Guid]::NewGuid().ToString('N')+'.tmp')
[IO.File]::WriteAllText($temporary,$text,[Text.UTF8Encoding]::new($false))
Move-Item -LiteralPath $temporary -Destination (Join-Path $folder 'current-build.json') -Force
Write-Output ('Build seleccionado: '+$relative)
# Retire only binaries with a verified lossless local archive. Selection succeeds
# independently if an active game/build prevents maintenance; no user data rotates.
try { & (Join-Path $PSScriptRoot 'retain_builds.ps1') } catch { Write-Warning ('Build retention deferred: '+$_.Exception.Message) }
