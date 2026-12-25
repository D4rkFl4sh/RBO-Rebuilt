# Stream handling is independent of saves and game execution.
# Reserve a distinct persistent profile for each simultaneous local test player.
function Open-RboSecondaryProfileLease {
 param([Parameter(Mandatory=$true)][string]$Directory)
 foreach($slot in 2,3){
  try {
   $stream=[IO.File]::Open((Join-Path $Directory ('.player-'+$slot+'-profile.lock')),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
   return @{slot=$slot;stream=$stream}
  } catch [IO.IOException] {
   if(($_.Exception.HResult -band 0xffff) -notin 32,33){throw}
  }
 }
 throw 'Both additional local player profiles are in use.'
}
function Invoke-RboSession {
 param([string]$Executable,[string[]]$Arguments,[string]$WorkingDirectory,[bool]$Logging,[string]$StandardOutput,[string]$StandardError,[object[]]$ContextArgs,[string]$SessionScript,[string]$RunDirectory)
 if($Logging){
  # Collect CIM data concurrently. Join before disposing the session so even
  # short runs retain their diagnostics and redirected streams fully drain.
  $worker=$null
  try {
   if($ContextArgs){
    $worker=[PowerShell]::Create()
    [void]$worker.AddScript({
     param($scriptPath,$directory,$values)
     . $scriptPath
     $private=($values.Count -gt 5 -and [bool]$values[5])
     $filename=if($private){'session-settings.json'}else{'hardware-and-settings.json'}
     Get-RboDiagnosticContext @values | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $directory $filename) -Encoding UTF8 -ErrorAction Stop
    }.ToString()).AddArgument($SessionScript).AddArgument($RunDirectory).AddArgument($ContextArgs)
    $pending=$worker.BeginInvoke()
   }
   return Start-Process -FilePath $Executable -ArgumentList $Arguments -WorkingDirectory $WorkingDirectory -WindowStyle Hidden -RedirectStandardOutput $StandardOutput -RedirectStandardError $StandardError -Wait -PassThru
  } finally {
   if($worker){
    try {
     if($pending){[void]$worker.EndInvoke($pending)}
     if($worker.HadErrors){Write-Warning $worker.Streams.Error[0].ToString()}
    } catch {Write-Warning $_.Exception.Message} finally {$worker.Dispose()}
   }
  }
 }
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
 param($Settings,[string]$RuntimeHash,[string]$Api,[bool]$Portable,[string]$CoreVersion,[bool]$PrivateRelease=$false)
 if($PrivateRelease){
  return @{core_version=$CoreVersion;runtime_sha256=$RuntimeHash;api=$Api;portable=$Portable;settings=$Settings;scope='Game diagnostics only'}
 }
 $cpu=[string]$env:PROCESSOR_IDENTIFIER;$ram=$null;$gpus=@()
 try{$cpu=[string](Get-CimInstance Win32_Processor -ErrorAction Stop|Select-Object -First 1 -ExpandProperty Name);$ram=(Get-CimInstance Win32_ComputerSystem -ErrorAction Stop).TotalPhysicalMemory}catch{}
 try{$gpus=@(Get-CimInstance Win32_VideoController -ErrorAction Stop|ForEach-Object{@{name=$_.Name;driver_version=$_.DriverVersion}})}catch{}
 return @{core_version=$CoreVersion;graphics_adapters=$gpus;runtime_sha256=$RuntimeHash;api=$Api;portable=$Portable;os_version=[Environment]::OSVersion.VersionString;process_64_bit=[Environment]::Is64BitProcess;cpu=$cpu;physical_memory_bytes=$ram;settings=$Settings;scope='Diagnostics only; no video/audio recording'}
}

# Release diagnostics may contain absolute paths emitted by the native runtime.
# Replace known personal and installation roots while retaining relative game paths.
function Protect-RboReleaseLog([string]$Path,[string[]]$PrivateRoots){
 if(!(Test-Path -LiteralPath $Path -PathType Leaf)){return}
 $roots=@($PrivateRoots | Where-Object {$_ -and $_.Length -gt 3} | Sort-Object Length -Descending -Unique)
 $patterns=@(foreach($privateRoot in $roots){
  [regex]::Escape($privateRoot.Replace('\','\\'))
  [regex]::Escape($privateRoot)
  [regex]::Escape($privateRoot.Replace('\','/'))
 })
 if(!$patterns.Count){return}
 $matcher=[regex]::new(($patterns -join '|'),[Text.RegularExpressions.RegexOptions]::IgnoreCase)
 $pending=$Path+'.private-'+[guid]::NewGuid().ToString('N')
 try{
  $reader=[IO.StreamReader]::new($Path)
  try{
   $writer=[IO.StreamWriter]::new($pending,$false,[Text.UTF8Encoding]::new($false))
   try{
    while($null -ne ($line=$reader.ReadLine())){
     $writer.WriteLine($matcher.Replace($line,'<local-path>'))
    }
   }finally{$writer.Dispose()}
  }finally{$reader.Dispose()}
  [IO.File]::Replace($pending,$Path,[NullString]::Value)
 }finally{[IO.File]::Delete($pending)}
}

function New-RboSessionName {
 param([ValidateSet('menu','run')][string]$Prefix,[string]$Version)
 $label = $Version -replace '[^A-Za-z0-9._-]', '_'
 if ([string]::IsNullOrWhiteSpace($label)) { $label = 'unknown' }
 $timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
 $sessionId = [Guid]::NewGuid().ToString('N').Substring(0,8)
 return "$Prefix-v$label-$timestamp-$sessionId"
}

# Keep staging files until the complete archive has been closed and published.
function Complete-RboSessionArchive {
 param([Parameter(Mandatory=$true)][string]$RunDirectory,[string]$ArchivePath,[switch]$KeepSessionMetadata)
 $sessionName=Split-Path -Leaf $RunDirectory
 $archive=if($ArchivePath){$ArchivePath}else{Join-Path (Split-Path -Parent $RunDirectory) 'logs.zip'}
 $pending=$archive+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
 $lease=$null
 $names=@('native.json','native-errors.log','hardware-and-settings.json','session-settings.json','run-manifest.json',
          'completion.json','movie-input.json','startup-timing.json','prepare-error.log',
          'performance-summary.json','character-export.json','gallery-export.json','replay-export.json')
 try {
  if (([IO.File]::GetAttributes($RunDirectory) -band [IO.FileAttributes]::ReparsePoint) -or
      -not [IO.File]::Exists((Join-Path $RunDirectory 'completion.json'))) {
   throw 'La carpeta de diagnostico no esta finalizada.'
  }
  $files=@(Get-ChildItem -LiteralPath $RunDirectory -File -Force -ErrorAction Stop |
   Where-Object {$_.Name -in $names})
  foreach($file in $files) {
   if($file.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'No se admiten logs enlazados.'}
  }
  Add-Type -AssemblyName System.IO.Compression -ErrorAction Stop
  Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction Stop
  $lease=[IO.FileStream]::new($archive+'.lock',[IO.FileMode]::OpenOrCreate,
   [IO.FileAccess]::ReadWrite,[IO.FileShare]::None,4096,[IO.FileOptions]::DeleteOnClose)
  $existing=[IO.File]::Exists($archive)
  if($existing){
   if([IO.File]::GetAttributes($archive) -band [IO.FileAttributes]::ReparsePoint){
    throw 'No se admiten archivos ZIP enlazados.'
   }
   [IO.File]::Copy($archive,$pending,$false)
  }
  $mode=if($existing){[IO.Compression.ZipArchiveMode]::Update}else{[IO.Compression.ZipArchiveMode]::Create}
  $zip=[IO.Compression.ZipFile]::Open($pending,$mode)
  try {
   if($existing){
    $prefix=$sessionName+'/'
    foreach($entry in $zip.Entries){
     if($entry.FullName.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){
      throw 'La sesion ya figura en logs.zip.'
     }
    }
   }
   foreach($file in $files) {
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
     $zip,$file.FullName,($sessionName+'/'+$file.Name),[IO.Compression.CompressionLevel]::Optimal)
   }
  } finally {$zip.Dispose()}
  if($existing){[IO.File]::Replace($pending,$archive,[NullString]::Value)}
  else{[IO.File]::Move($pending,$archive)}
 } catch {
  Write-Warning ('No se pudo guardar el ZIP. Se conservaron los archivos de la sesion. '+$_.Exception.Message)
  return $RunDirectory
 } finally {
  try {[IO.File]::Delete($pending)} catch {Write-Warning $_.Exception.Message}
  if($lease){$lease.Dispose()}
 }

 # Delete only the files committed to the ZIP. The development session
 # retains its completion marker for ranking and portable save recovery.
 foreach($file in $files) {
  if($KeepSessionMetadata -and $file.Name -eq 'completion.json'){continue}
  try {[IO.File]::Delete($file.FullName)} catch {Write-Warning $_.Exception.Message}
 }
 if(-not $KeepSessionMetadata){
  try {
   if(-not (Get-ChildItem -LiteralPath $RunDirectory -Force -ErrorAction Stop | Select-Object -First 1)){
    [IO.Directory]::Delete($RunDirectory)
   }
  } catch {Write-Warning $_.Exception.Message}
 }
 return $archive
}
