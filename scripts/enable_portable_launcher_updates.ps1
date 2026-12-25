# One-time migration for an installed Portable that only receives core patches.
param([Parameter(Mandatory)][string]$PortableRoot)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $PortableRoot).Path
$packagePath=Join-Path $root 'portable-package.json'
$package=Get-Content -LiteralPath $packagePath -Raw -Encoding UTF8 | ConvertFrom-Json
$target=Join-Path $root 'scripts/github_testing.ps1'
$source=Join-Path $PSScriptRoot 'github_testing.ps1'
$policy=Get-Content -LiteralPath (Join-Path $root 'Updater/update-policy.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if($policy.endpoint -cne 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){
    throw 'Este Portable no esta inscrito en el canal GitHub Testing de RBO-Rebuilt.'
}
$entry=@($package.files | Where-Object {$_.path -ceq 'scripts/github_testing.ps1'})
if($entry.Count -ne 1){throw 'Inventario de Portable incompatible con esta migracion.'}
$lock=[IO.File]::Open((Join-Path $root 'UserData/.session.lock'),'OpenOrCreate','ReadWrite','None')
$work=Join-Path $root ('UserData/launcher-migration-'+[Guid]::NewGuid().ToString('N'))
try {
    if((Get-FileHash -LiteralPath $target).Hash -ine $entry[0].sha256){throw 'El script instalado no coincide con el inventario.'}
    [void][IO.Directory]::CreateDirectory($work)
    $helper=Join-Path $work 'next.ps1'
    $backup=Join-Path $work 'previous.ps1'
    $next=Join-Path $work 'package.json'
    [IO.File]::Copy($source,$helper)
    $entry[0].sha256=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant()
    $entry[0].bytes=(Get-Item -LiteralPath $helper).Length
    [IO.File]::WriteAllText($next,($package | ConvertTo-Json -Depth 20),[Text.UTF8Encoding]::new($false))
    [IO.File]::Replace($helper,$target,$backup)
    try { [IO.File]::Replace($next,$packagePath,(Join-Path $work 'previous.json')) }
    catch { [IO.File]::Replace($backup,$target,(Join-Path $work 'rejected.ps1')); throw }
    Write-Output 'Actualizaciones del launcher habilitadas. Abre RBO-Rebuilt y usa Actualizar.'
} finally {
    if(Test-Path -LiteralPath $work) {
        foreach($name in 'next.ps1','previous.ps1','package.json','previous.json','rejected.ps1'){
            [IO.File]::Delete((Join-Path $work $name))
        }
        [IO.Directory]::Delete($work)
    }
    $lock.Dispose()
}
