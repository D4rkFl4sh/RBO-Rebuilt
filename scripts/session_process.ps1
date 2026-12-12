# Stream handling is independent of saves and game execution.
function Invoke-RboSession {
 param([string]$Executable,[string[]]$Arguments,[string]$WorkingDirectory,[bool]$Logging,[string]$StandardOutput,[string]$StandardError)
 if($Logging){return Start-Process -FilePath $Executable -ArgumentList $Arguments -WorkingDirectory $WorkingDirectory -WindowStyle Hidden -RedirectStandardOutput $StandardOutput -RedirectStandardError $StandardError -Wait -PassThru}
 $info=New-Object Diagnostics.ProcessStartInfo
 $info.FileName=$Executable;$info.Arguments=$Arguments -join ' ';$info.WorkingDirectory=$WorkingDirectory
 $info.UseShellExecute=$false;$info.CreateNoWindow=$true;$info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
 $child=New-Object Diagnostics.Process;$child.StartInfo=$info
 # Drain both streams concurrently without retaining their text or creating
 # temporary log files. This prevents a full stderr pipe from blocking a game.
 if(-not $child.Start()){throw 'No se pudo iniciar el proceso.'}
 $child.BeginOutputReadLine();$child.BeginErrorReadLine();$child.WaitForExit()
 return $child
}
function Get-RboDiagnosticContext {
 param($Settings,[string]$RuntimeHash,[string]$Api,[bool]$Portable,[string]$CoreVersion)
 $cpu=[string]$env:PROCESSOR_IDENTIFIER;$ram=$null;$gpus=@()
 try{$cpu=[string](Get-CimInstance Win32_Processor -ErrorAction Stop|Select-Object -First 1 -ExpandProperty Name);$ram=(Get-CimInstance Win32_ComputerSystem -ErrorAction Stop).TotalPhysicalMemory}catch{}
 try{$gpus=@(Get-CimInstance Win32_VideoController -ErrorAction Stop|ForEach-Object{@{name=$_.Name;driver_version=$_.DriverVersion}})}catch{}
 return @{core_version=$CoreVersion;graphics_adapters=$gpus;runtime_sha256=$RuntimeHash;api=$Api;portable=$Portable;os_version=[Environment]::OSVersion.VersionString;process_64_bit=[Environment]::Is64BitProcess;cpu=$cpu;physical_memory_bytes=$ram;settings=$Settings;scope='Diagnostics only; no video/audio recording'}
}

function New-RboSessionName {
 param([ValidateSet('menu','run')][string]$Prefix,[string]$Version)
 $label = $Version -replace '[^A-Za-z0-9._-]', '_'
 if ([string]::IsNullOrWhiteSpace($label)) { $label = 'unknown' }
 $timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
 $sessionId = [Guid]::NewGuid().ToString('N').Substring(0,8)
 return "$Prefix-v$label-$timestamp-$sessionId"
}
