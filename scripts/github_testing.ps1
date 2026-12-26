# GitHub Testing only. No source remote, checkout, credential helper or user SSH agent.
function Get-RboTestingIdentity {
    $dir=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'RBO-Native/Testing'
    [void][IO.Directory]::CreateDirectory($dir)
    $key=Join-Path $dir 'device_ed25519'
    $source=Join-Path (Split-Path -Parent $PSScriptRoot) 'Updater/shared_ed25519'
    $shared=Test-Path -LiteralPath $source -PathType Leaf
    if($shared){
        # A removable drive may have no NTFS ACLs. OpenSSH reads a restricted local copy.
        $key=Join-Path $dir 'shared_ed25519'
        $public=[IO.File]::ReadAllText("$source.pub").Trim()
        if($public -cne 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAILvzJV7tsDTV9QATgGXhzDnhUCT+vwcrWNIfqZYVEbRH RBO-Testing'){throw 'Identidad de testers incorrecta.'}
        if(-not (Test-Path -LiteralPath $key) -or (Get-FileHash -LiteralPath $key).Hash -ne (Get-FileHash -LiteralPath $source).Hash){
            $tmp=Join-Path $dir ([IO.Path]::GetRandomFileName())
            try{
                [IO.File]::Create($tmp).Dispose()
                $acl=New-Object Security.AccessControl.FileSecurity
                $acl.SetAccessRuleProtection($true,$false)
                $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
                $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','Allow'))
                Set-Acl -LiteralPath $tmp -AclObject $acl -ErrorAction Stop
                [IO.File]::WriteAllBytes($tmp,[IO.File]::ReadAllBytes($source))
                Move-Item -LiteralPath $tmp -Destination $key -Force -ErrorAction Stop
            }finally{if(Test-Path -LiteralPath $tmp){Remove-Item -LiteralPath $tmp -Force}}
        }
    }elseif(Test-Path -LiteralPath "$source.pub"){throw 'Falta la clave compartida de testers.'}
    elseif(-not (Test-Path -LiteralPath $key -PathType Leaf) -or -not (Test-Path -LiteralPath "$key.pub" -PathType Leaf)){
        throw 'Este Portable no tiene acceso a las actualizaciones. Solicita al administrador el paquete con acceso de testers.'
    }
    if(-not $shared){$public=[IO.File]::ReadAllText("$key.pub").Trim()}
    if($public -cnotmatch '^ssh-ed25519 [A-Za-z0-9+/=]+ RBO-Testing$'){throw 'Clave publica no valida.'}
    $hosts=Join-Path $dir 'github_known_hosts'
    [IO.File]::WriteAllText($hosts,"[ssh.github.com]:443 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl"+[Environment]::NewLine,[Text.Encoding]::ASCII)
    return @{shared=$shared;public=$public;key=$key;hosts=$hosts;dir=$dir}
}

function Find-RboChannelGit {
    param([switch]$Developer)
    $root=Split-Path -Parent $PSScriptRoot
    $bundled=Join-Path $root 'Updater/Git/cmd/git.exe'
    if(!$Developer -and (Test-Path -LiteralPath $bundled -PathType Leaf)){return $bundled}

    $git=Get-Command git.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if($git){return $git.Source}
    $locations=@(
        foreach($key in @('HKCU:/Software/GitForWindows','HKLM:/Software/GitForWindows','HKLM:/Software/WOW6432Node/GitForWindows')){
            (Get-ItemProperty -LiteralPath $key -Name InstallPath -ErrorAction SilentlyContinue).InstallPath
        }
        foreach($folder in @($env:ProgramW6432,$env:ProgramFiles,${env:ProgramFiles(x86)})){
            if($folder){Join-Path $folder 'Git'}
        }
        if($env:LOCALAPPDATA){Join-Path $env:LOCALAPPDATA 'Programs/Git'}
    )
    foreach($location in $locations){
        if(-not $location){continue}
        $candidate=Join-Path $location 'cmd/git.exe'
        if(Test-Path -LiteralPath $candidate -PathType Leaf){return $candidate}
    }
    if(Get-Command Get-AppxPackage -ErrorAction SilentlyContinue){
        foreach($package in @(Get-AppxPackage -Name 'OpenAI.CodexPrimaryRuntime*' | Sort-Object Version -Descending)){
            $candidate=Join-Path $package.InstallLocation 'dependencies/native/git/cmd/git.exe'
            if(Test-Path -LiteralPath $candidate -PathType Leaf){return $candidate}
        }
    }
    throw 'Este Portable no incluye Git. Solicita al administrador un Portable actualizado con el cliente incluido.'
}

function Invoke-RboChannelGit($Identity,$Working,[string]$Arguments,[string]$OutputFile='',[long]$Limit=0){
    $git=Find-RboChannelGit
    $info=New-Object Diagnostics.ProcessStartInfo
    $info.FileName=$git
    $info.Arguments=$Arguments
    $info.WorkingDirectory=$Working
    $info.UseShellExecute=$false;$info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($name in @($info.EnvironmentVariables.Keys)){if($name -like 'GIT_*'){$info.EnvironmentVariables.Remove($name)}}
    $info.EnvironmentVariables['GIT_CONFIG_NOSYSTEM']='1'
    $info.EnvironmentVariables['GIT_CONFIG_GLOBAL']='NUL'
    $info.EnvironmentVariables['GIT_TERMINAL_PROMPT']='0'
    $info.EnvironmentVariables['GIT_ALLOW_PROTOCOL']='ssh'
    $info.EnvironmentVariables['GIT_SSH_VARIANT']='ssh'
    function ShellPath([string]$p){return "'"+$p.Replace('\','/').Replace("'",("'"+'"'+"'"+'"'+"'"))+"'"}
    $ssh=ShellPath (Join-Path $env:WINDIR 'System32/OpenSSH/ssh.exe')
    $key=ShellPath $Identity.key
    $hosts=ShellPath ('UserKnownHostsFile="'+$Identity.hosts+'"')
    $info.EnvironmentVariables['GIT_SSH_COMMAND']="$ssh -F none -o BatchMode=yes -o IdentitiesOnly=yes -o IdentityAgent=none -o StrictHostKeyChecking=yes -o GlobalKnownHostsFile=none -o HostKeyAlgorithms=ssh-ed25519 -o ConnectTimeout=15 -o $hosts -i $key"
    $process=[Diagnostics.Process]::Start($info)
    try{
        $err=$process.StandardError.ReadToEndAsync()
        if($OutputFile){
            $stream=[IO.File]::Open($OutputFile,'CreateNew','Write','None')
            try{
                $buffer=New-Object byte[] 65536
                while(($n=$process.StandardOutput.BaseStream.Read($buffer,0,$buffer.Length)) -gt 0){
                    if($stream.Length+$n -gt $Limit){throw 'Archivo de GitHub demasiado grande.'}
                    $stream.Write($buffer,0,$n)
                }
            }finally{$stream.Dispose()}
        }else{$out=$process.StandardOutput.ReadToEndAsync()}
        if(-not $process.WaitForExit(180000)){throw 'Tiempo de espera agotado al consultar GitHub.'}
        if($process.ExitCode -ne 0){
            if($err.Result -match 'Permission denied|Repository not found'){if($Identity.shared){throw 'GitHub rechazo la clave compartida. Contacta al administrador.'};throw 'Este equipo no tiene acceso. Solicita al administrador el Portable con acceso de testers.'}
            throw ('GitHub: '+$err.Result.Trim())
        }
        if(-not $OutputFile){return $out.Result.Trim()}
    }finally{if(-not $process.HasExited){$process.Kill()};$process.Dispose()}
}

function Install-RboSignedLauncher($Root,$Source,$Revision) {
    $packagePath=Join-Path $Root 'portable-package.json'
    $package=Get-Content -LiteralPath $packagePath -Raw -Encoding UTF8 | ConvertFrom-Json
    $version=if($package.launcher_version){$package.launcher_version}else{$package.product_version}
    $installed=[long]$package.launcher_sequence
    $store=Join-Path $Source 'verified'
    [void][IO.Directory]::CreateDirectory($store)
    $tool=Join-Path $Root 'Updater/rbo-update.exe'
    $key=Join-Path $Root 'Updater/update-public.blob'
    try {
        $null=& $tool stage $Source $store $key $installed $version
        if($LASTEXITCODE){throw 'El launcher no paso la verificacion de firma, archivos o secuencia.'}
        $staged=@(Get-ChildItem -LiteralPath $store -Directory)
        if($staged.Count -ne 1){throw 'Resultado de verificacion de launcher invalido.'}
        $manifest=Get-Content -LiteralPath (Join-Path $staged[0].FullName 'manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        if($manifest.rebuild_required -or $manifest.files.Count -ne 1 -or
           $manifest.files[0].name -cne 'rbo_launcher.ps1' -or $manifest.files[0].component -cne 'launcher'){
            throw 'Contenido inesperado en el parche del launcher.'
        }
        $entry=@($package.files | Where-Object {$_.path -ceq 'scripts/rbo_launcher.ps1'})
        if($entry.Count -ne 1){throw 'Inventario de launcher invalido.'}
        $entry[0].sha256=$manifest.files[0].sha256
        $entry[0].bytes=$manifest.files[0].size
        $package | Add-Member -NotePropertyName launcher_sequence -NotePropertyValue $manifest.sequence -Force
        $package | Add-Member -NotePropertyName launcher_revision -NotePropertyValue $Revision -Force
        $target=Join-Path $Root 'scripts/rbo_launcher.ps1'
        $next=Join-Path $Source 'next-package.json'
        $backup=Join-Path $Source 'previous-launcher.ps1'
        $ui=Join-Path $staged[0].FullName 'rbo_launcher.ps1'
        [IO.File]::WriteAllText($next,($package | ConvertTo-Json -Depth 20),[Text.UTF8Encoding]::new($false))
        [IO.File]::Replace($ui,$target,$backup)
        try { [IO.File]::Replace($next,$packagePath,(Join-Path $Source 'previous-package.json')) }
        catch { [IO.File]::Replace($backup,$target,(Join-Path $Source 'rejected-launcher.ps1')); throw }
        Write-Information 'Launcher actualizado. Cierra y vuelve a abrir RBO-Rebuilt.' -InformationAction Continue
    } finally {
        foreach($folder in @(Get-ChildItem -LiteralPath $store -Directory -ErrorAction SilentlyContinue)){
            foreach($name in 'rbo_launcher.ps1','manifest.json','manifest.sig'){
                [IO.File]::Delete((Join-Path $folder.FullName $name))
            }
            [IO.Directory]::Delete($folder.FullName)
        }
        [IO.Directory]::Delete($store)
        foreach($name in 'next-package.json','previous-package.json','previous-launcher.ps1','rejected-launcher.ps1'){[IO.File]::Delete((Join-Path $Source $name))}
    }
}

function Get-RboGitHubPatch($Directory,$BaseId,$Active,$Review) {
    if($BaseId -cnotmatch '^[a-f0-9]{64}$'){throw 'Identificador de base invalido.'}
    $identity=Get-RboTestingIdentity
    $remote='ssh://git@ssh.github.com:443/D4rkFl4sh/RBO-Native-Updates.git'
    $ref="refs/heads/testing-$BaseId"
    $repo=Join-Path $Directory 'channel.git'
    $null=New-Item -ItemType Directory -Path $repo
    try{
        $line=Invoke-RboChannelGit $identity $repo "ls-remote --refs $remote $ref"
        if(-not $line){throw 'Canal de esta base no encontrado.'}
        if($line -cnotmatch "^([0-9a-f]{40})\s+$ref$"){throw 'Referencia de GitHub invalida.'}
        $revision=$Matches[1]
        $root=Split-Path -Parent (Split-Path -Parent $Directory)
        $package=Get-Content -LiteralPath (Join-Path $root 'portable-package.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        $coreCurrent=$revision -eq $Active.revision -and (Test-Path -LiteralPath $Active.path) -and
           (Get-FileHash -LiteralPath $Active.path -Algorithm SHA256).Hash -eq $Active.hash
        if($coreCurrent -and $revision -eq $package.launcher_revision){return $null}
        $null=Invoke-RboChannelGit $identity $repo 'init -q --bare'
        $null=Invoke-RboChannelGit $identity $repo "remote add origin $remote"
        $null=Invoke-RboChannelGit $identity $repo "fetch -q --filter=blob:none --no-tags --no-recurse-submodules --depth=1 origin $ref"
        if((Invoke-RboChannelGit $identity $repo 'rev-parse FETCH_HEAD') -cne $revision){throw 'Version cambiada durante la descarga. Intenta nuevamente.'}
        foreach($name in 'manifest.json','manifest.sig'){
            $limit=if($name -eq 'manifest.sig'){64}else{65536}
            Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:$name" (Join-Path $Directory $name) $limit
        }
        $hasLauncher=$false
        if($revision -ne $package.launcher_revision -and
            (Invoke-RboChannelGit $identity $repo "ls-tree --name-only $revision launcher-manifest.json")){
            $manifestPath=Join-Path $Directory 'launcher-review.json'
            try {
                Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:launcher-manifest.json" $manifestPath 65536
                $launcherInfo=Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
                # This is a candidate check. Install-RboSignedLauncher verifies
                # the signature, sequence and file hash before replacing anything.
                $hasLauncher=[long]$launcherInfo.sequence -gt [long]$package.launcher_sequence
            } finally {[IO.File]::Delete($manifestPath)}
        }
        $mode=& $Review $hasLauncher
        if($mode -and $Decision){$Decision.progress=@{percent=20;phase='Preparing update files'}}
        if(-not $mode){return $null}
        if($hasLauncher){
            $launcher=Join-Path $Directory 'launcher'
            [void][IO.Directory]::CreateDirectory($launcher)
            try {
                Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:launcher-manifest.json" (Join-Path $launcher 'manifest.json') 65536
                Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:launcher-manifest.sig" (Join-Path $launcher 'manifest.sig') 64
                Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:rbo_launcher.ps1" (Join-Path $launcher 'rbo_launcher.ps1') 1048576
        if($mode -and $Decision){$Decision.progress=@{percent=35;phase='Verifying and installing launcher'}}
                Install-RboSignedLauncher $root $launcher $revision
            } finally {
                foreach($name in 'manifest.json','manifest.sig','rbo_launcher.ps1'){[IO.File]::Delete((Join-Path $launcher $name))}
                [IO.Directory]::Delete($launcher)
            }
        }
        if($mode -eq 'launcher'){return 'launcher-only'}
        if($mode -and $Decision){$Decision.progress=@{percent=40;phase='Extracting signed core patch'}}
        Invoke-RboChannelGit $identity $repo "cat-file blob ${revision}:core.patch" (Join-Path $Directory 'core.patch') 104857600
        return $revision
    }finally{
        $full=[IO.Path]::GetFullPath($repo)
        if([IO.Path]::GetFileName($Directory) -cmatch '^update-[a-f0-9]{32}$' -and
           $full -eq (Join-Path ([IO.Path]::GetFullPath($Directory)) 'channel.git') -and
           ((Get-Item -LiteralPath $full -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0){
            Remove-Item -LiteralPath $full -Recurse -Force
        }
    }
}
