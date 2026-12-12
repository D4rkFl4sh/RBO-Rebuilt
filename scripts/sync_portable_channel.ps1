# Only the explicit developer "Update Portable build" action calls these functions.
function Save-TestingBase([string]$Project) {
    $portable=Join-Path $Project 'Portable'
    $package=Get-Content -LiteralPath "$portable/portable-package.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $exe="$portable/Runtime/rbo-bounded-init.exe"
    $id=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    if($id -ne $package.runtime_sha256){throw 'La base Portable no coincide con el inventario.'}
    $image=(Get-FileHash -LiteralPath "$portable/Runtime/image/image-manifest.json" -Algorithm SHA256).Hash.ToLowerInvariant()
    $dir=Join-Path $Project ".updates/bases/$image"
    [void][IO.Directory]::CreateDirectory($dir)
    $base=Join-Path $dir "$id.exe"
    if(-not (Test-Path -LiteralPath $base)){
        $tmp=$base+'.'+[guid]::NewGuid().ToString('N')
        try{
            [IO.File]::Copy($exe,$tmp)
            if((Get-FileHash -LiteralPath $tmp).Hash -ne $id){throw 'Error preservando la base.'}
            [IO.File]::Move($tmp,$base)
        }finally{[IO.File]::Delete($tmp)}
    }
    if((Get-FileHash -LiteralPath $base).Hash -ne $id){throw 'Base de actualizacion alterada.'}
    return $base
}

function Sync-TestingBases([string]$Project,[string]$Target,[Security.Cryptography.ECDsaCng]$Signer,[string]$Commit,[string]$Version){
    $dir=Split-Path -Parent $Target
    $tool=Join-Path $Project 'out/update-tools/release/rbo-update.exe'
    $pending=Join-Path $Project '.updates'
    $launcher=Join-Path $Project 'Portable/scripts/rbo_launcher.ps1'
    $launcherHash=(Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash
    $count=0
    foreach($base in Get-ChildItem -LiteralPath $dir -File -Filter '*.exe'){
        if($base.BaseName -cnotmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $base.FullName).Hash -ne $base.BaseName){throw 'Base archivada invalida.'}
        $receipt=Join-Path $dir ($base.BaseName+'.published')
        $targetId=[IO.Path]::GetFileNameWithoutExtension($Target)
        # A version-only update can share the exact same executable hash.
        $publication = "$targetId $Version $launcherHash"
        if((Test-Path -LiteralPath $receipt) -and [IO.File]::ReadAllText($receipt) -ceq $publication){continue}
        $work=Join-Path $pending ('sync-'+[guid]::NewGuid().ToString('N'))
        try{
            $sequence=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $candidate=& "$PSScriptRoot/new_testing_patch.ps1" -Updater $tool -Base $base.FullName -Target $Target -Destination $work -Signer $Signer -Sequence $sequence -Commit $Commit -Version $Version -LauncherScript $launcher
            & "$PSScriptRoot/publish_testing_channel.ps1" -Base $base.FullName -Candidate $candidate -Publish -Confirm:$false -ExpectedHash $targetId
            [IO.File]::WriteAllText($receipt,$publication)
            $count++
        }finally{
            if(Test-Path -LiteralPath $work){
                $leaf=Join-Path $work ('testing/'+$base.BaseName)
                foreach($name in 'core.patch','manifest.sig','manifest.json','launcher-manifest.json','launcher-manifest.sig','rbo_launcher.ps1'){
                    $file=Join-Path $leaf $name
                    if(Test-Path -LiteralPath $file){[IO.File]::Delete($file)}
                }
                foreach($folder in $leaf,(Join-Path $work 'testing'),$work){
                    if(Test-Path -LiteralPath $folder){[IO.Directory]::Delete($folder)}
                }
            }
        }
    }
    Write-Host "GitHub Testing: $count parches nuevos. Sin GitHub Releases."
}

function Publish-PortableUpdate([string]$Project,[string]$target) {
    $policy=Get-Content -LiteralPath "$Project/Portable/Updater/update-policy.json" -Raw | ConvertFrom-Json
    if($policy.endpoint -cne 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){throw 'Canal privado de GitHub no configurado.'}
    $package = Get-Content -LiteralPath "$Project/Portable/portable-package.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $version = & (Join-Path $PSScriptRoot 'project_version.ps1') -VersionToValidate $package.product_version
    # Use the same Git runtime that was verified in the portable package.
    # The developer's authenticated Git configuration still controls publishing.
    . (Join-Path $Project 'Portable/scripts/github_testing.ps1')
    $git=Find-RboChannelGit
    $previous=@{Path=$env:Path;GIT_TERMINAL_PROMPT=$env:GIT_TERMINAL_PROMPT;GCM_INTERACTIVE=$env:GCM_INTERACTIVE}
    try{
        $env:Path=(Split-Path -Parent $git)+';'+$env:Path
        $env:GIT_TERMINAL_PROMPT='0'
        $env:GCM_INTERACTIVE='never'
        $commit=& $git -C $Project rev-parse HEAD
        if($LASTEXITCODE){throw 'No se pudo identificar la revision local.'}
        $key=[Security.Cryptography.CngKey]::Open('RBO-Native-Testing-2026')
        try{
            $signer=[Security.Cryptography.ECDsaCng]::new($key)
            try{Sync-TestingBases $Project $target $signer $commit $version}finally{$signer.Dispose()}
        }finally{$key.Dispose()}
    }finally{
        $env:Path=$previous.Path
        $env:GIT_TERMINAL_PROMPT=$previous.GIT_TERMINAL_PROMPT
        $env:GCM_INTERACTIVE=$previous.GCM_INTERACTIVE
    }
}
