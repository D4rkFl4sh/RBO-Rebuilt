# Windows PowerShell 5.1. No GitHub credentials or source checkout on the client.
function Get-RboUpdateOrigin([string]$Root) {
    $policy=Get-Content -LiteralPath (Join-Path $Root 'Updater/update-policy.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $url=[uri]$policy.endpoint
    if(-not $url.IsAbsoluteUri -or $url.UserInfo -or $url.Query -or $url.Fragment -or
       ($url.Scheme -ne 'https' -and -not ($url.Scheme -eq 'http' -and $url.Host -eq '127.0.0.1'))){
        throw 'El canal de pruebas requiere HTTPS.'
    }
    return $url.AbsoluteUri.TrimEnd('/')
}

function Receive-RboFile($Client,[string]$Url,[string]$Path,[long]$Limit) {
    $cancel=[Threading.CancellationTokenSource]::new([TimeSpan]::FromMinutes(3))
    $response=$null;$file=$null;$stream=$null
    try {
        $response=$Client.GetAsync($Url,[Net.Http.HttpCompletionOption]::ResponseHeadersRead,$cancel.Token).GetAwaiter().GetResult()
        if([int]$response.StatusCode -ne 200){throw "Canal de pruebas: HTTP $([int]$response.StatusCode)"}
        if($response.Content.Headers.ContentLength -gt $Limit){throw 'Descarga demasiado grande.'}
        $stream=$response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $file=[IO.File]::Open($Path,'CreateNew','Write','None')
        $buffer=New-Object byte[] 65536
        while(($n=$stream.ReadAsync($buffer,0,$buffer.Length,$cancel.Token).GetAwaiter().GetResult()) -gt 0){
            if($file.Length+$n -gt $Limit){throw 'Descarga fuera del limite firmado.'}
            $file.Write($buffer,0,$n)
        }
    } finally {
        if($file){$file.Dispose()}
        if($stream){$stream.Dispose()}
        if($response){$response.Dispose()}
        $cancel.Dispose()
    }
}

function Get-RboActiveCore($Root,$Package) {
    $pointer=Join-Path $Root 'UserData/active-core.json'
    if($Package.update_channel -cne 'github_releases' -and (Test-Path -LiteralPath $pointer)){
        $active=Get-Content -LiteralPath $pointer -Raw -Encoding UTF8 | ConvertFrom-Json
        if($active.base -eq $Package.runtime_sha256){
            if($active.hash -notmatch '^[0-9a-f]{64}$' -or [long]$active.sequence -lt 1){throw 'Estado de actualizacion invalido.'}
            $active | Add-Member -NotePropertyName path -NotePropertyValue (Join-Path $Root ('Runtime/testing-'+$active.hash+'.exe'))
            return $active
        }
    }
    return [pscustomobject]@{path=(Join-Path $Root 'Runtime/rbo-bounded-init.exe');hash=$Package.runtime_sha256;sequence=0;version=$Package.product_version;commit=$null}
}

function Confirm-RboVersion($Current,$Available,$Decision){
    foreach($v in $Current,$Available){
        if($v -cnotmatch '^[0-9]+[.][0-9]+[.][0-9]+$'){throw 'Invalid version'}
    }
    $localParts=$Current.Split('.')
    $remoteParts=$Available.Split('.')
    foreach($i in 0..2){
        if([uint64]$remoteParts[$i] -lt [uint64]$localParts[$i]){return $false}
        if([uint64]$remoteParts[$i] -gt [uint64]$localParts[$i]){
            if(!$Decision){throw 'Missing confirmation'}
            $Decision.ask=$true
            while($null -eq $Decision.answer){Start-Sleep -Milliseconds 100}
            return $Decision.answer
        }
    }
    return $false
}

function Install-RboUpdate([string]$Root,[Security.SecureString]$Credential,[string]$Origin,$Decision,[switch]$CheckOnly) {
    $ErrorActionPreference='Stop'
    Add-Type -AssemblyName System.Net.Http
    if((Get-RboUpdateOrigin $Root) -cne $Origin){throw 'El origen cambio. Reabre el actualizador.'}
    $store=Join-Path $Root 'UserData'
    $tool=Join-Path $Root 'Updater/rbo-update.exe'
    $key=Join-Path $Root 'Updater/update-public.blob'
    if($CheckOnly -and $Origin -cne 'https://github.com/D4rkFl4sh/RBO-Native-Updates'){
        throw 'Automatic checks require the configured GitHub channel.'
    }
    $lease=$null
    if(!$CheckOnly){$lease=[IO.File]::Open((Join-Path $store '.session.lock'),'OpenOrCreate','ReadWrite','None')}
    $tmp=Join-Path $store ('update-'+[guid]::NewGuid().ToString('N'))
    $client=$null;$candidate=$null
    try {
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=5;phase='Reading installed version'}}
        $pkg=Get-Content -LiteralPath (Join-Path $Root 'portable-package.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        $base=Join-Path $Root 'Runtime/rbo-bounded-init.exe'
        $id=(Get-FileHash -LiteralPath $base -Algorithm SHA256).Hash.ToLowerInvariant()
        if($id -ne $pkg.runtime_sha256){throw 'La base instalada no coincide.'}
        $launcherVersion=if($pkg.launcher_version){$pkg.launcher_version}else{$pkg.product_version}
        $active=Get-RboActiveCore $Root $pkg
        $null=New-Item -ItemType Directory -Path $tmp
        $github=$Origin -ceq 'https://github.com/D4rkFl4sh/RBO-Native-Updates'
        $revision=$null
        if($github){
            . (Join-Path $PSScriptRoot 'github_testing.ps1')
            $review={
                param([bool]$HasLauncher)
                $metadata=& $tool inspect $tmp $base $key 0 $launcherVersion
                if($LASTEXITCODE -ne 0){throw 'Invalid signature'}
                $remoteInfo=$metadata | ConvertFrom-Json
                $localVersion=[version]$active.version
                $channelVersion=[version]$remoteInfo.version
                if([long]$remoteInfo.sequence -ge [long]$active.sequence -and $channelVersion -gt $localVersion){
                    if($CheckOnly){
                        $Decision.available=[string]$remoteInfo.version
                        return
                    }
                    if(Confirm-RboVersion $active.version $remoteInfo.version $Decision){return 'core'}
                }elseif($HasLauncher -and !$CheckOnly){
                    if(!$Decision){throw 'Missing confirmation'}
                    $Decision.ask=$true
                    while($null -eq $Decision.answer){Start-Sleep -Milliseconds 100}
                    if($Decision.answer){return 'launcher'}
                }
            }
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=10;phase='Checking signed update metadata'}}
            $revision=Get-RboGitHubPatch $tmp $id $active $review
            if($CheckOnly){return $Decision.available}
            if(-not $revision){if($Decision.ask){return 'Update canceled.'};return 'No updates available.'}
            if($revision -eq 'launcher-only'){return 'Launcher updated. Restart RBO-Rebuilt.'}
        }else{
            $handler=[Net.Http.HttpClientHandler]::new()
            $handler.AllowAutoRedirect=$false
            $handler.UseCookies=$false
            $client=[Net.Http.HttpClient]::new($handler)
            $token=[Net.NetworkCredential]::new('', $Credential).Password
            if($token -cnotmatch '^[A-Za-z0-9._~-]{16,512}$'){throw 'Credencial de tester invalida.'}
            $client.DefaultRequestHeaders.Authorization=[Net.Http.Headers.AuthenticationHeaderValue]::new('Bearer',$token)
            $token=$null
            $url="$Origin/testing/$id"
            Receive-RboFile $client "$url/manifest.json" (Join-Path $tmp 'manifest.json') 65536
            Receive-RboFile $client "$url/manifest.sig" (Join-Path $tmp 'manifest.sig') 64
        }
        $manifestHash=(Get-FileHash -LiteralPath (Join-Path $tmp 'manifest.json') -Algorithm SHA256).Hash
        $info=& $tool inspect $tmp $base $key 0 $launcherVersion
        if($LASTEXITCODE -ne 0){throw 'Manifiesto o firma incompatible.'}
        $info=$info | ConvertFrom-Json
        if([long]$info.sequence -lt [long]$active.sequence){throw 'Version anterior rechazada.'}
        if([long]$info.sequence -eq [long]$active.sequence -and (Test-Path -LiteralPath $active.path) -and
           (Get-FileHash -LiteralPath $active.path -Algorithm SHA256).Hash -eq $active.hash){return 'No updates available.'}
        if(-not $github -and -not (Confirm-RboVersion $active.version $info.version $Decision)){
            if($Decision.ask){return 'Update canceled.'}
            return 'No updates available.'
        }
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=45;phase='Preparing the core patch'}}
        if(-not $github){Receive-RboFile $client "$url/core.patch" (Join-Path $tmp 'core.patch') $info.size}
        $candidate=Join-Path $Root ('Runtime/check-'+[guid]::NewGuid().ToString('N')+'.exe')
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=60;phase='Rebuilding the game executable'}}
        $hash=& $tool rebuild $tmp $base $key ([long]$info.sequence-1) $launcherVersion $candidate
        if($LASTEXITCODE -ne 0 -or $hash -notmatch '^[0-9a-f]{64}$'){throw 'Error verificando el parche o la base.'}
        if((Get-FileHash -LiteralPath (Join-Path $tmp 'manifest.json') -Algorithm SHA256).Hash -ne $manifestHash){throw 'El manifiesto cambio durante la descarga.'}
        if((Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash -ne $hash){throw 'Error verificando el ejecutable.'}
        if([long]$info.sequence -eq [long]$active.sequence -and $hash -ne $active.hash){throw 'Secuencia reutilizada para otra build.'}
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=82;phase='Checking game compatibility'}}
        $check=& $candidate --check-artifact
        if($LASTEXITCODE -ne 0){throw 'El nuevo ejecutable no supero la verificacion.'}
        $check=$check | ConvertFrom-Json
        if($check.artifact_verified -isnot [bool] -or -not $check.artifact_verified -or $check.game_executed -isnot [bool] -or $check.game_executed -or -not $pkg.source_sha256 -or $check.source_sha256 -ne $pkg.source_sha256){throw 'Datos locales incompatibles.'}
        $dest=Join-Path $Root "Runtime/testing-$hash.exe"
        if(Test-Path -LiteralPath $dest){
            if((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $hash){throw 'Copia previa alterada.'}
        }else{[IO.File]::Move($candidate,$dest)}
        if($Decision -and !$CheckOnly){$Decision.progress=@{percent=95;phase='Activating verified version'}}
        $next=Join-Path $tmp 'next.json'
        $pointer=Join-Path $store 'active-core.json'
        $record=@{base=$id;hash=$hash;sequence=$info.sequence;version=$info.version;commit=$info.commit;revision=$revision}
        [IO.File]::WriteAllText($next,($record|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
        if(Test-Path -LiteralPath $pointer){[IO.File]::Replace($next,$pointer,(Join-Path $store 'previous-core.json'))}
        else{[IO.File]::Move($next,$pointer)}
        return "Updated to $($info.version) (Testing $($info.sequence))."
    } finally {
        if($client){$client.Dispose()}
        if($lease){$lease.Dispose()}
        if($candidate -and (Test-Path -LiteralPath $candidate)){[IO.File]::Delete($candidate)}
        if(Test-Path -LiteralPath $tmp){
            foreach($name in 'manifest.json','manifest.sig','core.patch','next.json'){[IO.File]::Delete((Join-Path $tmp $name))}
            [IO.Directory]::Delete($tmp)
        }
    }
}
