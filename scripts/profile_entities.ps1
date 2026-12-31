# Launch the development UI in an isolated process for one A/B variant.
[CmdletBinding()]
param(
    [ValidateSet('Baseline','Record','Child','Actor','Clear','Draw','All','Recovery','RecoveryDraw','RecoveryThread','RecoveryQuads','Previous')]
    [string]$Variant='Recovery',
    [ValidateSet('STAGE_WARM','PAC_BULK','ATLAS_EARLY','MATRIX_SETS','RECORD_BATCH','ENTITY_QUADS','LAYER_BATCH','UPLOAD_BATCH','LOCAL_LANE')]
    [string[]]$DisableMacro=@(),
    [switch]$CaptureCpu
)
$ErrorActionPreference='Stop'
$launcher=Join-Path $PSScriptRoot 'rbo_launcher.ps1'
$info=[Diagnostics.ProcessStartInfo]::new()
$info.FileName=Join-Path $env:WINDIR 'System32\WindowsPowerShell\v1.0\powershell.exe'
$info.UseShellExecute=$false
$info.Arguments='-NoProfile -ExecutionPolicy Bypass -File "'+$launcher+'"'
$features=@{
    Record='RBO_NATIVE_RECORD_CALL_FRAME'
    Child='RBO_NATIVE_SCENE_CHILD_ARGS'
    Actor='RBO_NATIVE_ACTOR_COORDINATES'
    Clear='RBO_REUSE_CLEAR'
    Draw='RBO_STRUCTURED_DRAW'
}
foreach($key in $features.Keys){
    $enabled = $Variant -in @('All','Previous',$key) -or
        ($Variant -like 'Recovery*' -and ($key -ne 'Draw' -or $Variant -eq 'RecoveryDraw'))
    $info.EnvironmentVariables[$features[$key]]=if($enabled){'1'}else{'0'}
}
$info.EnvironmentVariables['RBO_RENDER_THREAD']=if($Variant -in @('RecoveryThread','Previous')){'1'}else{'0'}
$info.EnvironmentVariables['RBO_GPU_QUADS']=if($Variant -in @('RecoveryQuads','Previous')){'1'}else{'0'}
foreach($macro in $DisableMacro){ $info.EnvironmentVariables["RBO_$macro"]='0' }
$info.EnvironmentVariables['RBO_FPU_F64']='0'
$info.EnvironmentVariables['RBO_FPU_HYBRID']='0'
$info.EnvironmentVariables['RBO_HYBRID_REPLAY']='0'
$info.EnvironmentVariables['RBO_PROFILE_FUNCTIONS']='1'
$started=$false
try {
    $existing = @(Get-Process -Name 'rbo-bounded-init' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
    $process=[Diagnostics.Process]::Start($info)
    if($CaptureCpu){
        Write-Output 'Waiting for the development game to start...'
        do {
            $game = Get-Process -Name 'rbo-bounded-init' -ErrorAction SilentlyContinue |
                Where-Object { $_.Id -notin $existing -and $_.Path -like "$(Split-Path $PSScriptRoot)\out\f4-startup\*" } |
                Select-Object -First 1
            if ($game) { break }
            if ($process.WaitForExit(250)) { throw 'Launcher closed before capture.' }
        } while ($true)
        $output=Join-Path (Split-Path $PSScriptRoot) 'out\cpu-profiles'
        [void][IO.Directory]::CreateDirectory($output)
        $trace=Join-Path $output ("entities-$Variant-"+[guid]::NewGuid().ToString('N')+'.etl')
        & wpr.exe -start CPU -filemode
        if($LASTEXITCODE -ne 0){throw 'CPU tracing could not start. Check permissions and existing recordings.'}
        $started=$true
        Write-Output "CPU recording started for game PID $($game.Id). Close the game to save the trace."
        $game.WaitForExit()
    } else {
        $process.WaitForExit()
        if($process.ExitCode -ne 0){throw "Launcher failed ($($process.ExitCode))"}
    }
} finally {
    if($started){
        & wpr.exe -stop $trace
        if($LASTEXITCODE -ne 0){throw 'CPU trace could not be saved.'}
        Write-Output $trace
    }
}
