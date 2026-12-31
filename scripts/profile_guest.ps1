[CmdletBinding(DefaultParameterSetName='Cpu')]
param(
    [Parameter(Mandatory,ParameterSetName='Cpu')][int]$GameProcessId,
    [Parameter(ParameterSetName='Pgo')][ValidatePattern('^[a-zA-Z0-9_-]{1,48}$')][string]$GuestTrainingSession='default',
    [Parameter(ParameterSetName='Cpu')][ValidateRange(1,600)][int]$Seconds=10,
    [Parameter(Mandatory,ParameterSetName='Pgo')][switch]$MergePgo,
    [Parameter(Mandatory,ParameterSetName='Frame')][string]$Capture,
    [Parameter(ParameterSetName='Pgo')][string]$ProfdataTool='llvm-profdata',
    [Parameter(ParameterSetName='Frame')][string]$RenderDocTool='qrenderdoc.exe'
)
$ErrorActionPreference='Stop'
$root = Split-Path -Parent $PSScriptRoot
switch ($PSCmdlet.ParameterSetName) {
    'Cpu' {
        $game = Get-Process -Id $GameProcessId
        if ($game.ProcessName -ne 'rbo-bounded-init') { throw 'Select the running rbo-bounded-init process.' }
        $samply = Join-Path (Split-Path -Parent $root) 'tools/rbo-native/profiling/samply-0.13.1/samply.exe'
        $folder = Join-Path $root 'out/profiling'
        [void][IO.Directory]::CreateDirectory($folder)
        $output = Join-Path $folder ("cpu-{0:yyyyMMdd-HHmmss-fff}.json.gz" -f [DateTime]::Now)
        $first = $game.Threads | Sort-Object StartTime | Select-Object -First 1
        $info = @{pid=$GameProcessId; earliest_thread_id=$first.Id; seconds=$Seconds
            executable_sha256=(Get-FileHash -LiteralPath $game.Path -Algorithm SHA256).Hash
            started_utc=[DateTime]::UtcNow.ToString('o')}
        & $samply record --pid $GameProcessId --duration $Seconds --save-only --output $output
        if ($LASTEXITCODE -or !(Test-Path -LiteralPath $output)) { throw 'Samply recording failed.' }
        $info | ConvertTo-Json | Set-Content -LiteralPath "$output.meta.json" -Encoding UTF8
        Write-Output $output
    }
    'Pgo' {
        $dir = Join-Path $root 'target/guest-pgo'
        if($GuestTrainingSession -ne 'default'){ $dir = Join-Path $dir $GuestTrainingSession }
        $raw = Join-Path $dir 'raw'
        if (!(Get-ChildItem -LiteralPath $raw -Filter '*.profraw' -File)) { throw 'No training data.' }
        $temp = Join-Path $dir ([guid]::NewGuid().ToString()+'.profdata')
        try {
            & $ProfdataTool merge -o $temp $raw
            if ($LASTEXITCODE -or !(Test-Path -LiteralPath $temp)) { throw 'Profile merge failed.' }
            Move-Item -LiteralPath $temp -Destination (Join-Path $dir 'gameplay.profdata') -Force
        } finally {
            if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
        }
    }
    'Frame' {
        $file = Get-Item -LiteralPath $Capture
        if ($file.Extension -ne '.rdc') { throw 'Select a RenderDoc capture.' }
        & $RenderDocTool $file.FullName
    }
}
