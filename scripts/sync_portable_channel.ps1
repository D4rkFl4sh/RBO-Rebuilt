# Local base preservation and explicit developer GitHub Testing publication.
function Save-TestingBase([string]$Project) {
    $portable=Join-Path $Project 'Portable'
    $package=Get-Content -LiteralPath "$portable/portable-package.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $exe="$portable/Runtime/rbo-bounded-init.exe"
    $id=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    if($id -ne $package.runtime_sha256){throw 'La base Portable no coincide con el inventario.'}
    $image=(Get-FileHash -LiteralPath "$portable/Runtime/image/image-manifest.json" -Algorithm SHA256).Hash.ToLowerInvariant()
    return Save-TestingExecutable $Project $exe $id $image
}

function Save-TestingExecutable([string]$Project,[string]$exe,[string]$id,[string]$image) {
    if($id -cnotmatch '^[a-f0-9]{64}$' -or $image -cnotmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $exe).Hash -ine $id){throw 'Base o imagen de actualizacion invalida.'}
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

function Sync-TestingBases([string]$Project,[string]$Target,[Security.Cryptography.ECDsaCng]$Signer,[string]$Commit,[string]$Version,[string]$LauncherScript){
    $dir=Split-Path -Parent $Target
    $tool=Join-Path $Project 'out/update-tools/release/rbo-update.exe'
    $pending=Join-Path $Project '.updates'
    $launcher=if($LauncherScript){$LauncherScript}else{Join-Path $Project 'Portable/scripts/rbo_launcher.ps1'}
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

function Get-SelectedTestingTarget([string]$Project) {
    $selection=Get-Content -LiteralPath (Join-Path $Project 'out/launcher/current-build.json') -Raw -Encoding UTF8|ConvertFrom-Json
    $build=[IO.Path]::GetFullPath((Join-Path $Project $selection.build))
    $out=[IO.Path]::GetFullPath((Join-Path $Project 'out'))
    if(!$build.StartsWith($out+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Build seleccionada fuera de out.'}
    $manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw -Encoding UTF8|ConvertFrom-Json
    $exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
    $imageFile=Join-Path $build 'image/image-manifest.json'
    $hash=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
    $image=(Get-FileHash -LiteralPath $imageFile).Hash.ToLowerInvariant()
    if(!$manifest.activation_ready -or $hash -ine $selection.executable_sha256 -or $hash -ine $manifest.compilation_storage.executable_sha256 -or $image -ine $manifest.image_manifest_sha256){throw 'La build seleccionada no coincide con su inventario.'}
    $version=& (Join-Path $PSScriptRoot 'project_version.ps1') -VersionToValidate $selection.product_version
    if($manifest.product_version -cne $version){throw 'Version de desarrollo inconsistente.'}
    return @{exe=$exe;hash=$hash;image=$image;version=$version}
}

function Publish-SelectedGithubUpdate([string]$Project) {
    $policy=Get-Content -LiteralPath (Join-Path $Project '.updates/testing/update-policy.json') -Raw | ConvertFrom-Json
    if($policy.endpoint -cne 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){throw 'Canal privado de GitHub no configurado.'}
    $selected=Get-SelectedTestingTarget $Project
    $tool=Join-Path $Project 'out/update-tools/release/rbo-update.exe'
    if(!(Test-Path -LiteralPath $tool -PathType Leaf)){throw 'Falta el verificador de parches. Prepara un Portable local una vez.'}
    if(Test-Path -LiteralPath (Join-Path $Project 'Portable/portable-package.json') -PathType Leaf){
        try{$null=Save-TestingBase $Project}
        catch{Write-Warning 'No se pudo archivar el Portable local; se comprobaran las bases conservadas.'}
    }
    $baseDir=Join-Path $Project ".updates/bases/$($selected.image)"
    if(!(Test-Path -LiteralPath $baseDir -PathType Container) -or !(Get-ChildItem -LiteralPath $baseDir -Filter '*.exe' -File | Select-Object -First 1)){throw 'No hay bases de testers compatibles con la imagen seleccionada. Prepara un Portable compatible.'}
    $target=Save-TestingExecutable $Project $selected.exe $selected.hash $selected.image
    $launcher=Join-Path $Project ('.updates/launcher-'+[guid]::NewGuid().ToString('N')+'.ps1')
    $python=Join-Path $Project '../tools/rbo-native/python/Scripts/python.exe'
    . (Join-Path $PSScriptRoot 'github_testing.ps1')
    $bundled=Join-Path $Project 'Portable/Updater/Git/cmd/git.exe'
    $git=if(Test-Path -LiteralPath $bundled -PathType Leaf){$bundled}else{Find-RboChannelGit}
    $previous=@{Path=$env:Path;GIT_TERMINAL_PROMPT=$env:GIT_TERMINAL_PROMPT;GCM_INTERACTIVE=$env:GCM_INTERACTIVE}
    try{
        & $python -B (Join-Path $PSScriptRoot 'export_testing_launcher.py') $launcher
        if($LASTEXITCODE -or !(Test-Path -LiteralPath $launcher -PathType Leaf)){throw 'No se pudo preparar el launcher de testers.'}
        $env:Path=(Split-Path -Parent $git)+';'+$env:Path
        $env:GIT_TERMINAL_PROMPT='0'
        $env:GCM_INTERACTIVE='never'
        $commit=& $git -C $Project rev-parse HEAD
        if($LASTEXITCODE){throw 'No se pudo identificar la revision local.'}
        $key=[Security.Cryptography.CngKey]::Open('RBO-Native-Testing-2026')
        try{
            $signer=[Security.Cryptography.ECDsaCng]::new($key)
            try{Sync-TestingBases $Project $target $signer $commit $selected.version $launcher}finally{$signer.Dispose()}
        }finally{$key.Dispose()}
    }finally{
        [IO.File]::Delete($launcher)
        $env:Path=$previous.Path
        $env:GIT_TERMINAL_PROMPT=$previous.GIT_TERMINAL_PROMPT
        $env:GCM_INTERACTIVE=$previous.GCM_INTERACTIVE
    }
}
