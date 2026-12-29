$ErrorActionPreference='Stop'
$stageRoot=Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/Setup/Sessions'
$stage=Join-Path $stageRoot ('RBO-Setup-'+[guid]::NewGuid().ToString('N'))
$createdStage=$false
$zip=Join-Path $stage 'payload.zip'
$payload=Join-Path $stage 'app'
$exitCode=0
try{
 Add-Type -AssemblyName System.Windows.Forms
 Add-Type -AssemblyName System.Drawing
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 # Keep setup inputs out of the shared Temp directory for the entire build.
 $rootItem=[IO.Directory]::CreateDirectory($stageRoot)
 for($cursor=$rootItem;$cursor;$cursor=$cursor.Parent){
  if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Setup storage cannot use linked folders.'}
 }
 $null=New-Item -ItemType Directory -Path $stage
 $createdStage=$true
 $self=[IO.File]::OpenRead($env:RBO_INSTALLER_FILE)
 try{
  [void]$self.Seek(-16,[IO.SeekOrigin]::End)
  $footer=New-Object byte[] 16
  if($self.Read($footer,0,16) -ne 16 -or [Text.Encoding]::ASCII.GetString($footer,8,8) -cne 'RBOSET01'){throw 'Invalid setup package.'}
  $size=[BitConverter]::ToInt64($footer,0)
  if($size -le 0 -or $size -ge ($self.Length-16)){throw 'Invalid setup payload size.'}
  [void]$self.Seek(-16-$size,[IO.SeekOrigin]::End)
  $out=[IO.File]::Create($zip)
  try{
   $buffer=New-Object byte[] (1024*1024)
   while($size -gt 0){
    $read=$self.Read($buffer,0,[int][Math]::Min($buffer.Length,$size))
    if($read -le 0){throw 'The setup package is incomplete.'}
    $out.Write($buffer,0,$read)
    $size-=$read
   }
  }finally{$out.Dispose()}
 }finally{$self.Dispose()}
 if($env:RBO_INSTALLER_VALIDATE -eq '1'){
  [IO.Compression.ZipFile]::ExtractToDirectory($zip,$payload)
 }else{
  $archive=[IO.Compression.ZipFile]::OpenRead($zip)
  try{
   $prefix=[IO.Path]::GetFullPath($payload).TrimEnd('\')+'\'
   foreach($entry in $archive.Entries){
    if(!$entry.Name -or $entry.FullName -match '^(Compiler|Tools|Vendor)/'){continue}
    $outputPath=[IO.Path]::GetFullPath((Join-Path $payload $entry.FullName))
    if(!$outputPath.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){throw 'Invalid setup entry.'}
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $outputPath))
    [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$outputPath,$false)
   }
  }finally{$archive.Dispose()}
  $env:RBO_SETUP_PAYLOAD_ZIP=$zip
 }
 $launcher=Join-Path $payload 'RBO-Rebuilt.exe'
 if(!(Test-Path -LiteralPath $launcher -PathType Leaf)){
  throw "Setup could not find its extracted RBO-Rebuilt.exe at $launcher."
 }
 $env:RBO_STANDALONE_SETUP='1'
 $env:RBO_INSTALLER_RELEASE='1'
 if($env:RBO_INSTALLER_VALIDATE -eq '1'){
  $manifest=Get-Content -LiteralPath (Join-Path $payload 'portable-package.json') -Raw | ConvertFrom-Json
  if($manifest.compiler_download){
   foreach($kit in @($manifest.compiler_download)){
   if($kit.name -cnotmatch '^RBO-Rebuilt-(metadata|generator|engine|libraries|rust|media)-[0-9a-f]{64}\.zip$' -and $kit.name -cnotmatch '^RBO-Rebuilt-kit-v\d+\.\d+\.\d+-[0-9a-f]{16}\.zip$'){throw 'Invalid compiler kit filename.'}
   $localKit=Join-Path (Split-Path -Parent $env:RBO_INSTALLER_FILE) $kit.name
   if(!(Test-Path -LiteralPath $localKit -PathType Leaf)){
    $localKit=Join-Path (Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/BuildCache/Downloads') $kit.name
   }
   if((Get-Item -LiteralPath $localKit).Length -ne $kit.size -or
      (Get-FileHash -LiteralPath $localKit -Algorithm SHA256).Hash -ine $kit.sha256){
    throw 'Local release compiler kit verification failed.'
   }
   [IO.Compression.ZipFile]::ExtractToDirectory($localKit,$payload)
   }
  }
  $cargo=Join-Path $payload 'Tools/Rust/bin/cargo.exe'
  $rust=Join-Path $payload 'Tools/Rust/bin/rustc.exe'
  $gcc=Join-Path $payload 'Tools/Rust/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained/x86_64-w64-mingw32-gcc.exe'
  $ffmpeg=Join-Path $payload 'Tools/ffmpeg.exe'
  $binutils=Join-Path $payload 'Tools/Binutils'
  $env:Path=$binutils+';'+(Split-Path -Parent $rust)+';'+$env:SystemRoot+'\System32'
  $compilerTool=if($manifest.engine_externs){$rust}else{$cargo}
  foreach($tool in @($compilerTool,$gcc,(Join-Path $binutils 'dlltool.exe'),(Join-Path $binutils 'as.exe'))){
   & $tool --version | Out-Null
   if($LASTEXITCODE){throw 'Could not start a bundled tool.'}
  }
  $smoke=Join-Path $stage 'verify-import.exe'
  $source=@(
   '#[link(name = "kernel32", kind = "raw-dylib")]',
   'unsafe extern "system" { fn GetCurrentProcessId() -> u32; }',
   'fn main() { assert_ne!(unsafe { GetCurrentProcessId() }, 0); }'
  ) -join [Environment]::NewLine
  $source | & $rust --edition 2024 -C link-self-contained=yes -o $smoke -
  if($LASTEXITCODE){throw 'The bundled compiler failed its DLL linkage test.'}
  & $smoke
  if($LASTEXITCODE){throw 'The bundled compiler test executable failed.'}
  & $ffmpeg -version | Out-Null
  if($LASTEXITCODE){throw 'Could not start the bundled converter.'}
 }
 if($env:RBO_INSTALLER_VALIDATE -eq '1' -and $env:RBO_TEST_ORIGINAL -and $env:RBO_TEST_DESTINATION){
  & (Join-Path $payload 'scripts/portable_recompile.ps1') -PrepareOnly -GameExecutable $env:RBO_TEST_ORIGINAL -BuildParent $env:RBO_TEST_DESTINATION -JobDirectory $stage
 }
 if($env:RBO_INSTALLER_VALIDATE -eq '1'){
  & (Join-Path $payload 'scripts/recompile_dialog.ps1')
 }else{
  & (Join-Path $payload 'scripts/rbo_launcher.ps1')
 }
}catch{
 $exitCode=1
 if($env:RBO_INSTALLER_VALIDATE -eq '1'){
  if($env:RBO_INSTALLER_VALIDATION_LOG){
   ($_|Out-String)|Set-Content -LiteralPath $env:RBO_INSTALLER_VALIDATION_LOG -Encoding UTF8
  }
  [Console]::Error.WriteLine($_.ToString())
 }
 else{[void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt')}
}finally{
 if($createdStage){
  $stageItem=Get-Item -LiteralPath $stage -Force -ErrorAction SilentlyContinue
  if($stageItem -is [IO.DirectoryInfo] -and $stageItem.Name -cmatch '^RBO-Setup-[0-9a-f]{32}$' -and
     $stageItem.Parent.FullName -ieq $rootItem.FullName){
   $safe=$true
   for($cursor=$stageItem;$cursor;$cursor=$cursor.Parent){
    if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){$safe=$false;break}
   }
   if($safe){Remove-Item -LiteralPath $stageItem.FullName -Force -Recurse -ErrorAction SilentlyContinue}
  }
 }
}
exit $exitCode

