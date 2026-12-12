# Local preparation only. The caller supplies an offline CNG signer, never its private bytes.
param(
 [Parameter(Mandatory)][string]$Updater,
 [Parameter(Mandatory)][string]$Base,
 [Parameter(Mandatory)][string]$Target,
 [Parameter(Mandatory)][string]$Destination,
 [Parameter(Mandatory)][Security.Cryptography.ECDsaCng]$Signer,
 [Parameter(Mandatory)][ValidateRange(1,9007199254740991)][long]$Sequence,
 [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{40}$')][string]$Commit,
 [ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version=(& (Join-Path $PSScriptRoot 'project_version.ps1')),
 [string]$LauncherScript
)
$ErrorActionPreference='Stop'
if($Signer.KeySize -ne 256){throw 'Expected a P-256 signing key.'}
$baseId=(Get-FileHash -LiteralPath $Base -Algorithm SHA256).Hash.ToLowerInvariant()
$dir=Join-Path $Destination "testing/$baseId"
if(Test-Path -LiteralPath $dir){throw 'Use a fresh output directory.'}
$null=New-Item -ItemType Directory -Path $dir -Force
$patch=Join-Path $dir 'core.patch'
& $Updater make-delta $Base $Target $patch
if($LASTEXITCODE -ne 0){throw 'Delta creation failed.'}
$manifest=[ordered]@{
 schema_version=1;channel='testing';target='windows-x86_64';sequence=$Sequence
 version=$Version;source_commit=$Commit;launcher_version=(& (Join-Path $PSScriptRoot 'project_version.ps1'));core_version=$Version
 tools_version=$Version;dependencies_version='1.0.0';minimum_launcher='0.1.25'
 rebuild_required=$true;notes='Local core reconstruction'
 files=@(@{name='core.patch';component='core';size=(Get-Item -LiteralPath $patch).Length;sha256=(Get-FileHash -LiteralPath $patch -Algorithm SHA256).Hash.ToLowerInvariant()})
}
$bytes=[Text.Encoding]::UTF8.GetBytes(($manifest|ConvertTo-Json -Depth 5 -Compress))
$Signer.HashAlgorithm=[Security.Cryptography.CngAlgorithm]::Sha256
[IO.File]::WriteAllBytes((Join-Path $dir 'manifest.json'),$bytes)
[IO.File]::WriteAllBytes((Join-Path $dir 'manifest.sig'),$Signer.SignData($bytes))
if ($LauncherScript) {
 $ui=Join-Path $dir 'rbo_launcher.ps1'
 [IO.File]::Copy($LauncherScript,$ui)
 $manifest.rebuild_required=$false
 $manifest.notes='Portable player launcher'
 $manifest.files=@(@{name='rbo_launcher.ps1';component='launcher';size=(Get-Item -LiteralPath $ui).Length;sha256=(Get-FileHash -LiteralPath $ui -Algorithm SHA256).Hash.ToLowerInvariant()})
 $bytes=[Text.Encoding]::UTF8.GetBytes(($manifest|ConvertTo-Json -Depth 5 -Compress))
 [IO.File]::WriteAllBytes((Join-Path $dir 'launcher-manifest.json'),$bytes)
 [IO.File]::WriteAllBytes((Join-Path $dir 'launcher-manifest.sig'),$Signer.SignData($bytes))
}
return $dir
