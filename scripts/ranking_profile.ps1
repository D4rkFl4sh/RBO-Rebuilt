# Base-game Time Attack table. Never import an interrupted session or a linked save.
function Test-RboRankingFile([string]$Path) {
    if(!(Test-Path -LiteralPath $Path -PathType Leaf)){return $false}
    $file=Get-Item -LiteralPath $Path
    if(($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $file.Length -ne 146696852){return $false}
    $stream=[IO.File]::OpenRead($Path)
    try{
        $header=New-Object byte[] 8
        return ($stream.Read($header,0,8) -eq 8 -and [BitConverter]::ToUInt32($header,0) -eq 1 -and [BitConverter]::ToUInt32($header,4) -eq 2)
    }finally{$stream.Dispose()}
}

function Get-RboRankingSeed($Profile,$History,$Default){
    if(Test-Path -LiteralPath $Profile){
        if(!(Test-RboRankingFile $Profile)){throw 'Ranking local incompatible. Se conserva sin sobrescribir.'}
        return $Profile
    }
    foreach($run in (Get-ChildItem -LiteralPath $History -Directory -Filter 'menu-*' | Sort-Object CreationTimeUtc -Descending)){
        if(($run.Attributes -band [IO.FileAttributes]::ReparsePoint) -or (Test-Path -LiteralPath (Join-Path $run.FullName 'secondary-session.flag'))){continue}
        $report=Join-Path $run.FullName 'completion.json'
        $config=Join-Path $run.FullName 'configuration'
        if(!(Test-Path -LiteralPath $report -PathType Leaf) -or !(Test-Path -LiteralPath $config -PathType Container)){continue}
        if((Get-Item -LiteralPath $config).Attributes -band [IO.FileAttributes]::ReparsePoint){continue}
        try{$state=Get-Content -LiteralPath $report -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop}catch{continue}
        if($state.termination -ne 'normal' -or $state.native_exit_code -ne 0){continue}
        $save=Join-Path $config 'TARanking.sav'
        if(Test-RboRankingFile $save){return $save}
    }
    return $Default
}

function Save-RboRankingProfile($Profile,$Save){
    if(!(Test-RboRankingFile $Save)){Write-Warning 'Ranking incompleto. Se conserva el perfil anterior.';return}
    $hash=(Get-FileHash -LiteralPath $Save).Hash
    $exists=Test-Path -LiteralPath $Profile
    if($exists -and (Get-FileHash -LiteralPath $Profile).Hash -eq $hash){return}
    $pending=$Profile+'.'+[guid]::NewGuid().ToString('N')
    try{
        [IO.File]::Copy($Save,$pending)
        if((Get-FileHash -LiteralPath $pending).Hash -ne $hash){throw 'Error al verificar el ranking.'}
        if($exists){[IO.File]::Replace($pending,$Profile,$Profile+'.previous')}
        else{[IO.File]::Move($pending,$Profile)}
    }finally{[IO.File]::Delete($pending)}
}

function Test-RboBestTimesFile([string]$Path) {
    if(!(Test-Path -LiteralPath $Path -PathType Leaf)){return $false}
    $file=Get-Item -LiteralPath $Path
    if(($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $file.Length -ne 3484){return $false}
    $stream=[IO.File]::OpenRead($Path)
    try {
        $header=New-Object byte[] 4
        return ($stream.Read($header,0,4) -eq 4 -and [BitConverter]::ToUInt32($header,0) -eq 1)
    } finally {$stream.Dispose()}
}

function Save-RboBestTimesProfile([string]$Profile,[string]$Save) {
    if(!(Test-RboBestTimesFile $Save)){return}
    $exists=Test-Path -LiteralPath $Profile -PathType Leaf
    if($exists -and (Get-FileHash -LiteralPath $Profile).Hash -eq (Get-FileHash -LiteralPath $Save).Hash){return}
    $pending=$Profile+'.'+[guid]::NewGuid().ToString('N')
    try {
        [IO.File]::Copy($Save,$pending)
        if($exists){[IO.File]::Replace($pending,$Profile,$Profile+'.previous')}
        else{[IO.File]::Move($pending,$Profile)}
    } finally {[IO.File]::Delete($pending)}
}
