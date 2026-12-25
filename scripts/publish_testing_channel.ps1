# Local verification by default. Only -Publish pushes an approved signed candidate.
[CmdletBinding(SupportsShouldProcess,ConfirmImpact='High')]
param(
 [Parameter(Mandatory)][string]$Candidate,
 [Parameter(Mandatory)][string]$Base,
 [switch]$Publish,
 [string]$ExpectedHash
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$remote='https://github.com/D4rkFl4sh/RBO-Native-Updates.git'
$baseId=(Get-FileHash -LiteralPath $Base -Algorithm SHA256).Hash.ToLowerInvariant()
$dir=(Resolve-Path -LiteralPath $Candidate).Path
if([IO.Path]::GetFileName($dir) -cne $baseId){throw 'Candidate directory must match the installed base hash.'}
$tool=Join-Path $root 'out/update-tools/release/rbo-update.exe'
$key=Join-Path $root '.updates/testing/update-public.blob'
$launcherVersion=& (Join-Path $PSScriptRoot 'project_version.ps1')
$meta=& $tool inspect $dir $Base $key 0 $launcherVersion
if($LASTEXITCODE){throw 'Invalid signed candidate.'}
$meta=$meta|ConvertFrom-Json
if($meta.size -ge 104857600){throw 'GitHub file limit exceeded.'}
$ref="refs/heads/testing-$baseId"
$temp=Join-Path $root ('.updates/check-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $temp
function Run-ChannelGit {
    $gitArguments=@($args)
    $networkOperation=($gitArguments[0] -in @('ls-remote','fetch')) -or ($gitArguments -contains 'push')
    $attemptLimit=if($networkOperation){4}else{1}
    $stderrPath=Join-Path $temp 'git-stderr.log'
    for($attempt=1;$attempt -le $attemptLimit;$attempt++){
        $ErrorActionPreference='Continue'
        try{
            $result=& git.exe -C $temp @gitArguments 2> $stderrPath
            $exitCode=$LASTEXITCODE
            $diagnostic=[IO.File]::ReadAllText($stderrPath)
        }finally{[IO.File]::Delete($stderrPath)}
        if($exitCode -eq 0){
            if($diagnostic){[Console]::Error.WriteLine($diagnostic.Trim())}
            return $result
        }
        $transient=$diagnostic -match '(?i)(returned error: (429|500|502|503|504)\b|connection (reset|timed out)|could not resolve host|operation timed out|remote end hung up unexpectedly)'
        if(!$transient -or $attempt -eq $attemptLimit){
            throw "Git operation failed (exit $exitCode). $($diagnostic.Trim())"
        }
        $delay=5*$attempt
        Write-Host "GitHub temporalmente no disponible. Reintento $($attempt+1)/$attemptLimit en $delay segundos."
        Start-Sleep -Seconds $delay
    }
}
try{
    $files='core.patch','manifest.json','manifest.sig'
    foreach($name in $files){[IO.File]::Copy((Join-Path $dir $name),(Join-Path $temp $name))}
    if(Test-Path -LiteralPath (Join-Path $dir 'launcher-manifest.json')){
        $launcherSource=Join-Path $temp 'launcher-source'
        $launcherStore=Join-Path $temp 'launcher-store'
        [void][IO.Directory]::CreateDirectory($launcherSource)
        [void][IO.Directory]::CreateDirectory($launcherStore)
        foreach($ext in 'json','sig'){
            [IO.File]::Copy((Join-Path $dir "launcher-manifest.$ext"),(Join-Path $launcherSource "manifest.$ext"))
        }
        [IO.File]::Copy((Join-Path $dir 'rbo_launcher.ps1'),(Join-Path $launcherSource 'rbo_launcher.ps1'))
        & $tool stage $launcherSource $launcherStore  $key 0 $launcherVersion
        if($LASTEXITCODE){throw 'Invalid signed launcher update.'}
        $files+=@('launcher-manifest.json','launcher-manifest.sig','rbo_launcher.ps1')
        foreach($name in $files[3..5]){[IO.File]::Copy((Join-Path $dir $name),(Join-Path $temp $name))}
    }
    $rebuilt=Join-Path $temp 'verification.bin'
    $hash=& $tool rebuild $temp $Base $key ([long]$meta.sequence-1) $launcherVersion $rebuilt
    if($LASTEXITCODE -or (Get-FileHash -LiteralPath $rebuilt).Hash -ne $hash){throw 'Rebuild failed.'}
    if($ExpectedHash -and $hash -ne $ExpectedHash){throw 'Reconstructed core differs from selected Portable.'}
    [IO.File]::Delete($rebuilt)
    Write-Output "Verified Testing $($meta.sequence) for $baseId -> $hash"
    if(-not $Publish){return}
    if(-not $PSCmdlet.ShouldProcess("$remote $ref","Publish reviewed Testing patch $($meta.sequence)")){return}
    Run-ChannelGit init -q
    $previous=Run-ChannelGit ls-remote --refs $remote $ref
    if($previous){
        $old=($previous -split '\s+')[0]
        Run-ChannelGit fetch -q --depth=1 --no-tags $remote $ref
        if((Run-ChannelGit rev-parse FETCH_HEAD) -ne $old){throw 'Channel changed. Retry.'}
        $prior=(Run-ChannelGit show 'FETCH_HEAD:manifest.json' | Out-String)|ConvertFrom-Json
        if([long]$prior.sequence -ge [long]$meta.sequence){throw 'Sequence must increase.'}
        Run-ChannelGit update-ref HEAD $old
    }
    Run-ChannelGit -c core.autocrlf=false add -f -- @files
    if((Run-ChannelGit ls-files) -join ',' -cne (($files | Sort-Object) -join ',')){throw 'Unexpected staged files.'}
    foreach($name in $files){
        if((Run-ChannelGit rev-parse ":$name") -ne (Run-ChannelGit hash-object --no-filters $name)){throw 'Git changed signed bytes.'}
    }
    Run-ChannelGit -c user.name=RBO-Testing -c user.email=testing@localhost commit -q -m "Testing $($meta.sequence)"
    Run-ChannelGit -c push.followTags=false push --no-follow-tags $remote "HEAD:$ref"
}finally{
    $expected=Join-Path $root '.updates'
    if([IO.Path]::GetDirectoryName($temp) -eq $expected -and [IO.Path]::GetFileName($temp) -match '^check-[a-f0-9]{32}$' -and
       (Get-Item -LiteralPath $expected -Force).FullName -eq $expected -and
       -not ((Get-Item -LiteralPath $expected -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and
       -not ((Get-Item -LiteralPath $temp -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
}
