# Recompile from a Portable using a trusted source kit and the standard Rust toolchain.
param(
 [Parameter(Mandatory=$true)][string]$GameExecutable,
 [Parameter(Mandatory=$true)][string]$BuildParent,
 [string]$CompilerSource,
 [Parameter(Mandatory=$true)][string]$JobDirectory,
 [switch]$PrepareOnly,
 [switch]$UpdateExisting
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'build_cache.ps1')
function Read-JsonFile($path){Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json}
function Sha256($path){(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()}
function Report($percent,$phase){
 if($script:buildClock){
  Write-Output ('RBO_BUILD_TIMING|{0}|{1:F1} ms' -f $script:buildPhase,$script:buildClock.Elapsed.TotalMilliseconds)
  $script:buildClock.Restart()
 }else{$script:buildClock=[Diagnostics.Stopwatch]::StartNew()}
 $script:buildPhase=$phase
 Write-Output "RBO_BUILD_PROGRESS|$percent|$phase"
}
function Get-PlainFolder($path){
 $item=Get-Item -LiteralPath $path
 if($item -isnot [IO.DirectoryInfo]){throw 'Choose an existing folder.'}
 for($cursor=$item;$cursor;$cursor=$cursor.Parent){
  if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked folders are unsupported.'}
 }
 return $item.FullName
}
function Is-WithIn($path,$parent){
 $path -ieq $parent -or $path.StartsWith($parent.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)
}
function Install-VerifiedFiles($staging,$destination,[bool]$updateExisting,$backup){
 $prefix=$staging.TrimEnd('\')+'\'
 $directories=@(Get-ChildItem -LiteralPath $staging -Directory -Recurse -Force |
  Sort-Object {$_.FullName.Length})
 $files=@(Get-ChildItem -LiteralPath $staging -File -Recurse -Force |
  Sort-Object @{Expression={$_.Name -eq 'portable-package.json'}})
 foreach($directory in $directories){
  $relative=$directory.FullName.Substring($prefix.Length)
  $existing=Get-Item -LiteralPath (Join-Path $destination $relative) -Force -ErrorAction SilentlyContinue
  if($existing -and ($existing -isnot [IO.DirectoryInfo] -or
     ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint))){
   throw "Installation path conflicts with an existing item: $relative"
  }
 }
 $toInstall=@(foreach($file in $files){
  $relative=$file.FullName.Substring($prefix.Length)
  $target=Join-Path $destination $relative
  $existing=Get-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue
  if($existing){
   if($relative.StartsWith('UserData\',[StringComparison]::OrdinalIgnoreCase) -and
      $existing -is [IO.FileInfo] -and !($existing.Attributes -band [IO.FileAttributes]::ReparsePoint)){continue}
   if(!$updateExisting -or $existing -isnot [IO.FileInfo] -or
      ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw "Installation would overwrite an existing file: $relative"
   }
   $currentHash=Sha256 $target
   if($currentHash -ieq (Sha256 $file.FullName)){continue}
  }
  [pscustomobject]@{source=$file.FullName;target=$target;hash=$(if($existing){$currentHash});relative=$relative}
 })
 $created=[Collections.Generic.List[string]]::new()
 $moved=[Collections.Generic.List[object]]::new()
 try{
  foreach($directory in $directories){
   $target=Join-Path $destination $directory.FullName.Substring($prefix.Length)
   if(!(Test-Path -LiteralPath $target)){
    New-Item -ItemType Directory -Path $target -ErrorAction Stop | Out-Null
    $created.Add($target)
   }
   $null=Get-PlainFolder $target
  }
  foreach($file in $toInstall){
   $null=Get-PlainFolder (Split-Path -Parent $file.target)
   $saved=$null
   if($file.hash){
    if((Sha256 $file.target) -cne $file.hash){throw "File changed during installation: $($file.relative)"}
    $saved=Join-Path $backup $file.relative
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $saved))
    [IO.File]::Replace($file.source,$file.target,$saved)
   }else{
    [IO.File]::Move($file.source,$file.target)
   }
   $moved.Add(@{target=$file.target;backup=$saved})
  }
 }catch{
  for($i=$moved.Count-1;$i -ge 0;$i--){
   if($moved[$i].backup){
    [IO.File]::Replace($moved[$i].backup,$moved[$i].target,[NullString]::Value)
   }else{
    [IO.File]::Delete($moved[$i].target)
   }
  }
  for($i=$created.Count-1;$i -ge 0;$i--){
   if(!@(Get-ChildItem -LiteralPath $created[$i] -Force).Count){
    [IO.Directory]::Delete($created[$i],$false)
   }
  }
  throw
 }
}
$code=1
$work=$null
$createdWork=$false
$lease=$null
$cacheLease=$null
$previous=$null
$setupZip=$null
$buildPhase='Checking original game and destination'
try {
 $package=Read-JsonFile (Join-Path $root 'portable-package.json')
 if($package.recompile_only -and $env:RBO_STANDALONE_SETUP -eq '1' -and
    $env:RBO_SETUP_PAYLOAD_ZIP -and
    (Join-Path (Split-Path -Parent $root) 'payload.zip') -ieq $env:RBO_SETUP_PAYLOAD_ZIP){
  Report 1 'Preparing bundled compiler tools'
  $setupZip=$env:RBO_SETUP_PAYLOAD_ZIP
  Expand-RboCompilerPayload $setupZip $root
 }
 if(!$CompilerSource){$CompilerSource=Join-Path $root 'Compiler'}
 $compiler=Get-PlainFolder $CompilerSource
 $kit=Read-JsonFile (Join-Path $compiler 'compiler-kit.json')
 if($kit.schema_version -ne 1 -or $kit.product_version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    !(Test-Path -LiteralPath (Join-Path $compiler 'Cargo.lock') -PathType Leaf) -or
    !(Test-Path -LiteralPath (Join-Path $compiler 'crates/rbo-recomp/Cargo.toml') -PathType Leaf)){
  throw 'The compiler kit is incompatible.'
 }
 $game=Get-Item -LiteralPath $GameExecutable
 if($game -isnot [IO.FileInfo] -or $game.Name -ine 'rbo.exe' -or
    ($game.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    (Sha256 $game.FullName) -cne $package.source_sha256){
  throw 'Choose a supported original rbo.exe.'
 }
 $original=Get-PlainFolder $game.Directory.FullName
 $openingSource=$null
 if($package.opening_from_original){
  $openingEntry=@($package.files|Where-Object {$_.path -ieq 'GameData/DATA/Movie/opening.mpg'})
  $openingSource=Join-Path $original 'DATA/Movie/opening.mpg'
  if($openingEntry.Count -ne 1 -or (Sha256 $openingSource) -cne $openingEntry[0].sha256){
   throw 'The opening file does not match the supported original game files.'
  }
 }
 $selectedDestination=Get-PlainFolder $BuildParent
 if((Is-WithIn $selectedDestination $original) -or (Is-WithIn $selectedDestination $root) -or (Is-WithIn $selectedDestination $compiler)){
  throw 'Choose a destination outside the original game, Portable, and compiler kit folders.'
 }
 $directDestination=$package.recompile_only -eq $true
 if($UpdateExisting -and !$directDestination){throw 'Open the standalone installer to update this Portable.'}
 if($directDestination){
  $output=$selectedDestination
  $parent=$output
  $installedManifest=Join-Path $output 'portable-package.json'
  if($UpdateExisting){
   . (Join-Path $PSScriptRoot 'product_version_order.ps1')
   $manifestFile=Get-Item -LiteralPath $installedManifest -Force
   if($manifestFile -isnot [IO.FileInfo] -or ($manifestFile.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'The update destination must be an existing RBO-Rebuilt Portable.'
   }
   $installedHash=Sha256 $installedManifest
   $previous=Read-JsonFile $installedManifest
   if($previous.schema_version -ne 1 -or $previous.recompile_only -or !$previous.runtime_sha256 -or
      $previous.source_sha256 -cne $package.source_sha256 -or
      (Get-RboVersionOrderKey $kit.product_version) -le (Get-RboVersionOrderKey $previous.product_version)){
    throw 'The update must be newer and support the same original copy as the installed Portable.'
   }
  }elseif(Test-Path -LiteralPath $installedManifest){
   throw 'This folder already contains an RBO-Rebuilt installation. Use the installed launcher to check for updates.'
  }
 }else{
  $parent=$selectedDestination
  $name='RBO-Rebuilt-'+$kit.product_version+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
  $output=Join-Path $parent $name
  if(Test-Path -LiteralPath $output){throw 'The destination already exists.'}
 }
 if($PrepareOnly){
  [pscustomobject]@{output=$output;compiled=$false;game_executed=$false}|ConvertTo-Json
  return
 }
 $ffmpeg=Join-Path $root 'Tools/ffmpeg.exe'
 if($openingSource -and !(Test-Path -LiteralPath $ffmpeg -PathType Leaf)){
  throw 'Setup is missing the opening converter.'
 }
 $bundled=$env:RBO_STANDALONE_SETUP -eq '1'
 $toolchain=@('+1.100.0')
 $offline=@()
 if($bundled){
  $cargoPath=Join-Path $root 'Tools/Rust/bin/cargo.exe'
  $env:RUSTC=Join-Path $root 'Tools/Rust/bin/rustc.exe'
  Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER,Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
  $env:RUSTFLAGS='-C link-self-contained=yes'
  # rustc launches dlltool by filename for raw DLL imports on Windows GNU.
  $rustBin=Join-Path $root 'Tools/Rust/bin'
  $gnuBin=Join-Path $root 'Tools/Binutils'
  foreach($tool in 'dlltool.exe','as.exe'){
   if(!(Test-Path -LiteralPath (Join-Path $gnuBin $tool) -PathType Leaf)){
    throw "Missing bundled tool $tool."
   }
  }
  $env:Path=$gnuBin+';'+$rustBin+';'+$env:Path
  $env:CARGO_HOME=Join-Path $root 'CargoHome'
  [IO.Directory]::CreateDirectory($env:CARGO_HOME)|Out-Null
  $toolchain=@()
  $offline=@('--offline')
 }else{
  $cargo=Get-Command cargo.exe -ErrorAction SilentlyContinue
  if(!$cargo){$cargoPath=Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe'}else{$cargoPath=$cargo.Source}
 }
 if(!(Test-Path -LiteralPath $cargoPath -PathType Leaf)){
  throw 'Install Rust through rustup and Visual Studio Build Tools with Desktop development with C++.'
 }
 $store=Join-Path $root 'UserData'
 [IO.Directory]::CreateDirectory($store)|Out-Null
 $leaseStore=if($UpdateExisting){Get-PlainFolder (Join-Path $output 'UserData')}else{$store}
 $lease=[IO.File]::Open((Join-Path $leaseStore '.session.lock'),'OpenOrCreate','ReadWrite','None')
 if($UpdateExisting -and (Sha256 $installedManifest) -cne $installedHash){throw 'The installed version changed before updating.'}
 $package=Read-JsonFile (Join-Path $root 'portable-package.json')
 if((Sha256 $game.FullName) -cne $package.source_sha256){throw 'The original copy no longer matches the Portable manifest.'}
 $work=Join-Path $parent ('.rbo-recompile-'+[guid]::NewGuid().ToString('N'))
 $null=New-Item -ItemType Directory -Path $work
 $createdWork=$true
 $cache=Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/BuildCache'
 $cacheLease=Open-RboBuildCache $cache
 $target=Join-Path $cache 'cargo-target'
 if($bundled){
  # Setup's extraction path changes every time. Keep Cargo's local path
  # dependencies and their timestamps stable across installer versions.
  $stableCompiler=Join-Path $cache 'Compiler'
  $compilerPrefix=$compiler.TrimEnd('\')+'\'
  $kitPaths=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
  foreach($file in Get-ChildItem -LiteralPath $compiler -Recurse -File){
   $relative=$file.FullName.Substring($compilerPrefix.Length)
   [void]$kitPaths.Add($relative)
   Copy-RboChangedFile $file.FullName (Join-Path $stableCompiler $relative)
  }
  $stablePrefix=$stableCompiler.TrimEnd('\')+'\'
  foreach($file in Get-ChildItem -LiteralPath $stableCompiler -Recurse -File){
   if(!$kitPaths.Contains($file.FullName.Substring($stablePrefix.Length))){[IO.File]::Delete($file.FullName)}
  }
  $compiler=$stableCompiler
  $stableVendor=Join-Path $cache 'Vendor'
  $vendorReceipt=Join-Path $stableVendor '.rbo-lock'
  $vendorKey=Sha256 (Join-Path $compiler 'Cargo.lock')
  if(!(Test-Path -LiteralPath $vendorReceipt -PathType Leaf) -or [IO.File]::ReadAllText($vendorReceipt) -cne $vendorKey){
   Remove-RboCacheTree $cache 'Vendor.pending'
   $pendingVendor=Join-Path $cache 'Vendor.pending'
   Copy-Item -LiteralPath (Join-Path $root 'Vendor') -Destination $pendingVendor -Recurse
   [IO.File]::WriteAllText((Join-Path $pendingVendor '.rbo-lock'),$vendorKey)
   Remove-RboCacheTree $cache 'Vendor'
   [IO.Directory]::Move($pendingVendor,$stableVendor)
  }
  $vendorPath=$stableVendor.Replace([char]92,'/')|ConvertTo-Json -Compress
  $cargoConfig=@('[source.crates-io]','replace-with = "vendored"','[source.vendored]',"directory = $vendorPath")
  [IO.File]::WriteAllLines((Join-Path $env:CARGO_HOME 'config.toml'),$cargoConfig,[Text.UTF8Encoding]::new($false))
 }
 $install=Join-Path $work 'portable'
 Report 3 'Preparing and verifying installation files'
 function Install-File($source,$relative,$category,$sha){
  if($relative -notmatch '^[^/\\:]+(?:/[^/\\:]+)*$' -or @($relative.Split('/') | Where-Object {$_ -in '.','..'}).Count){
   throw 'Invalid package path.'
  }
  if($UpdateExisting -and $category -eq 'game_data' -and $sha){
   $existing=Get-Item -LiteralPath (Join-Path $output $relative) -Force -ErrorAction SilentlyContinue
   if($existing -is [IO.FileInfo] -and !($existing.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    $null=Get-PlainFolder $existing.Directory.FullName
    if((Sha256 $existing.FullName) -ceq $sha){
     return [pscustomobject]@{path=$relative;bytes=$existing.Length;sha256=$sha;category=$category}
    }
   }
  }
  $dest=Join-Path $install $relative
  [IO.Directory]::CreateDirectory((Split-Path -Parent $dest))|Out-Null
  if(Test-Path -LiteralPath $source -PathType Leaf){
   $sourceItem=Get-Item -LiteralPath $source -Force
   if($sourceItem.Attributes -band [IO.FileAttributes]::ReparsePoint){
    throw "Invalid source file: $relative"
   }
   try{[IO.File]::Copy($sourceItem.FullName,$dest,$false)}catch{
    throw "Could not stage $relative ($category). $($_.Exception.Message)"
   }
  }elseif($setupZip -and $category -ne 'game_data' -and $sha -match '^[0-9a-f]{64}$' -and
          $source -ceq (Join-Path $root $relative) -and !(Test-Path -LiteralPath $source)){
   Restore-RboSetupFile $setupZip $relative $dest
  }else{
   throw "Missing build input ($category): $relative. Source: $source"
  }
  $digest=Sha256 $dest
  if($sha -and $digest -cne $sha){throw "File does not match the package manifest: $relative"}
  [pscustomobject]@{path=$relative;bytes=(Get-Item -LiteralPath $dest).Length;sha256=$digest;category=$category}
 }
 $files=@(foreach($entry in $package.files){
  if($openingSource -and $entry.category -eq 'prepared_movie'){continue}
  # Older setup manifests may include mutable saves from the reference copy.
  if($entry.category -eq 'game_data' -and
     $entry.path.StartsWith('GameData/DATA/SaveData/',[StringComparison]::OrdinalIgnoreCase)){continue}
  if($entry.category -notin @('launcher','launcher_script','launcher_artwork','default_configuration','vc_runtime','game_data','prepared_movie','runtime_metadata','verification_script','notices')){continue}
  if($entry.category -eq 'game_data'){
   if(!$entry.path.StartsWith('GameData/',[StringComparison]::Ordinal)){throw 'Incompatible game data path.'}
   $source=Join-Path $original ($entry.path.Substring(9))
  }else{$source=Join-Path $root $entry.path}
  Install-File $source $entry.path $entry.category $entry.sha256
 })
 if($bundled -and !$UpdateExisting){
  $profileDir=Join-Path $install 'UserData'
  [void][IO.Directory]::CreateDirectory($profileDir)
  foreach($name in 'settings.json','launcher-cover.jpg'){
   $from=Join-Path $store $name
   if(Test-Path -LiteralPath $from -PathType Leaf){[IO.File]::Copy($from,(Join-Path $profileDir $name))}
  }
 }
 if($openingSource){
  # The installer can ship the converter. The only input movie is the user's copy.
  Report 4 'Preparing the opening from your copy'
  $movie=Join-Path $install 'Media/opening.avi'
  [IO.Directory]::CreateDirectory((Split-Path -Parent $movie))|Out-Null
  $oldMovie=@($previous.files | Where-Object {$_.path -ceq 'Media/opening.avi' -and $_.category -eq 'prepared_movie'})
  $oldOpening=@($previous.files | Where-Object {$_.path -ieq 'GameData/DATA/Movie/opening.mpg'})
  $installedMovie=Join-Path $output 'Media/opening.avi'
  if($oldMovie.Count -eq 1 -and $oldOpening.Count -eq 1 -and
     (!$previous.opening_format -or $previous.opening_format -ceq 'avi-bgr24-pcm-ntsc-v1') -and
     $oldOpening[0].sha256 -ceq $openingEntry[0].sha256 -and
     (Test-Path -LiteralPath $installedMovie -PathType Leaf) -and
     (Sha256 $installedMovie) -ceq $oldMovie[0].sha256){
   $null=Get-PlainFolder (Split-Path -Parent $installedMovie)
   $movieEntry=[pscustomobject]@{path='Media/opening.avi';bytes=(Get-Item -LiteralPath $installedMovie).Length;sha256=$oldMovie[0].sha256;category='prepared_movie'}
  }else{
   & $ffmpeg -hide_banner -loglevel error -nostdin -n -i $openingSource -map '0:v:0' -map '0:a:0' -c:v rawvideo -pix_fmt bgr24 -r '30000/1001' -fps_mode cfr -c:a pcm_s16le -ar 44100 -f avi $movie
   if($LASTEXITCODE){throw 'Could not prepare the opening from your original copy.'}
   $movieEntry=[pscustomobject]@{path='Media/opening.avi';bytes=(Get-Item -LiteralPath $movie).Length;sha256=(Sha256 $movie);category='prepared_movie'}
  }
  $files+=$movieEntry
  $package|Add-Member -NotePropertyName opening_bytes -NotePropertyValue $movieEntry.bytes -Force
  $package|Add-Member -NotePropertyName opening_sha256 -NotePropertyValue $movieEntry.sha256 -Force
  $package|Add-Member -NotePropertyName opening_format -NotePropertyValue 'avi-bgr24-pcm-ntsc-v1' -Force
  $package.PSObject.Properties.Remove('opening_from_original')
 }
 $sourceManifest=Join-Path $compiler 'Cargo.toml'
 Report 5 'Generating code from rbo.exe'
 $key=Get-RboBuildKey @('prepare-title-frame',$package.source_sha256,$compiler) @(
  (Join-Path $compiler 'crates/rbo-recomp'),(Join-Path $compiler 'Cargo.lock'),(Join-Path $PSScriptRoot 'build_cache.ps1'))
 $generated=Get-RboGeneratedProject $cache $key {
  param($path)
  Push-Location $compiler
  try {
   & $cargoPath @toolchain run @offline --target-dir $target --release --locked --manifest-path $sourceManifest -p rbo-recomp -- prepare-title-frame $game.FullName $path
   if($LASTEXITCODE){throw 'Could not translate the original executable.'}
  }finally{Pop-Location}
 }
 $manifest=Join-Path $generated 'Cargo.toml'
 Report 20 'Preparing dependencies'
 & $cargoPath @toolchain tree --offline --manifest-path $manifest | Out-Null
 if($LASTEXITCODE){throw 'Could not prepare the Rust dependencies offline.'}
 Report 30 'Compiling the native executable'
 $env:CARGO_PROFILE_DEV_OPT_LEVEL='3'
 $env:CARGO_PROFILE_DEV_DEBUG='0'
 $env:CARGO_INCREMENTAL='0'
 & $cargoPath @toolchain build @offline --locked --manifest-path $manifest --target-dir $target
 if($LASTEXITCODE){throw 'Native compilation failed.'}
 Report 90 'Verifying the recompiled executable'
 $runtime=Join-Path $install 'Runtime/rbo-bounded-init.exe'
 $newCore=Install-File (Join-Path $target 'debug/rbo-bounded-init.exe') 'Runtime/rbo-bounded-init.exe' 'runtime' $null
 $files+= $newCore
 $files+= @(Get-ChildItem -LiteralPath (Join-Path $generated 'image') -File | ForEach-Object {
  Install-File $_.FullName ('Runtime/image/'+$_.Name) 'runtime_image' $null
 })
 $check=& $runtime --check-artifact
 if($LASTEXITCODE -or !($check|ConvertFrom-Json).artifact_verified){throw 'Verification of the recompiled executable failed.'}
 $package.files=$files
 $package.runtime_sha256=$newCore.sha256
 $package.product_version=$kit.product_version
 $package.initial_user_files=@()
 $package.PSObject.Properties.Remove('recompile_only')
 $package | Add-Member -NotePropertyName locally_recompiled -NotePropertyValue $true -Force
 $package | Add-Member -NotePropertyName update_channel -NotePropertyValue 'github_releases' -Force
 $package | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath (Join-Path $install 'portable-package.json') -Encoding UTF8
 Report 97 'Installing the verified build'
 if($directDestination){
  if((Get-PlainFolder $output) -ne $selectedDestination){throw 'Installation folder changed.'}
  if($UpdateExisting -and (Sha256 $installedManifest) -cne $installedHash){throw 'The installed version changed during the update.'}
  Install-VerifiedFiles $install $output ([bool]$UpdateExisting) (Join-Path $work 'update-backup')
 }else{[IO.Directory]::Move($install,$output)}
 @{success=$true;output=$output;game_executed=$false}|ConvertTo-Json | Set-Content -LiteralPath (Join-Path $JobDirectory 'result.json') -Encoding UTF8
 $code=0
}catch{
 if($PrepareOnly){throw}
 $failure=$_
 $details=if($failure.ScriptStackTrace){$failure.ScriptStackTrace}else{$failure.FullyQualifiedErrorId}
 [Console]::Error.WriteLine("$buildPhase`n$($failure.Exception.Message)`n$details")
 @{success=$false;phase=$buildPhase;message=$failure.Exception.Message}|ConvertTo-Json | Set-Content -LiteralPath (Join-Path $JobDirectory 'result.json') -Encoding UTF8
}finally{
 if($cacheLease){$cacheLease.Dispose()}
 if($lease){$lease.Dispose()}
 if($createdWork -and (Test-Path -LiteralPath $work -PathType Container)){
  $resolved=Get-PlainFolder $work
  $recoveryFiles=if($code -ne 0 -and $UpdateExisting){
   Get-ChildItem -LiteralPath (Join-Path $resolved 'update-backup') -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
  }
  if($recoveryFiles){
   Write-Warning "Update recovery files were kept in $resolved."
  }elseif((Split-Path -Parent $resolved) -ieq $parent -and (Split-Path -Leaf $resolved) -match '^\.rbo-recompile-[0-9a-f]{32}$'){
   Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction Continue
  }
 }
}
exit $code

