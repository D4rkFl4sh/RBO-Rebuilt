# Local build inputs only. Retained builds always receive independent copies.
function Expand-RboCompilerPayload([string]$Zip,[string]$Root,[string]$Part=""){
 $receipt=Join-Path $Root ('.compiler-extracted'+$Part)
 if(Test-Path -LiteralPath $receipt -PathType Leaf){return}
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $archive=[IO.Compression.ZipFile]::OpenRead($Zip)
 try{
  $prefix=[IO.Path]::GetFullPath($Root).TrimEnd('\')+'\'
  foreach($entry in $archive.Entries){
   if(!$entry.Name -or $entry.FullName -notmatch '^(Compiler|Tools|Vendor)/'){continue}
   $outputPath=[IO.Path]::GetFullPath((Join-Path $Root $entry.FullName))
   if(!$outputPath.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){throw 'Invalid compiler package entry.'}
   [void][IO.Directory]::CreateDirectory((Split-Path -Parent $outputPath))
   [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$outputPath,$true)
  }
  [IO.File]::WriteAllText($receipt,'ready')
 }finally{$archive.Dispose()}
}
function Restore-RboSetupFile([string]$Zip,[string]$Relative,[string]$Destination){
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $archive=[IO.Compression.ZipFile]::OpenRead($Zip)
 try{
  $entry=$archive.GetEntry($Relative)
  if(!$entry -or !$entry.Name){throw "Missing build input in setup package: $Relative"}
  [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$Destination,$false)
 }finally{$archive.Dispose()}
}

function Get-RboBuildKey([string[]]$Values,[string[]]$Paths,[hashtable]$Buffers){
 $records=[Collections.Generic.List[string]]::new()
 $records.AddRange($Values)
 $sha=[Security.Cryptography.SHA256]::Create()
 try{
  foreach($path in $Paths){
   $path=(Get-Item -LiteralPath $path).FullName
   $isDir=[IO.Directory]::Exists($path)
   if($isDir){
    $files=[IO.Directory]::GetFiles($path,'*',[IO.SearchOption]::AllDirectories)
    [Array]::Sort($files,[StringComparer]::Ordinal)
   }else{$files=@($path)}
   foreach($file in $files){
    if($isDir){$records.Add($file.Substring($path.Length))}
    if($null -ne $Buffers -and $file.EndsWith('.rs')){
     $bytes=[IO.File]::ReadAllBytes($file)
     $hex=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','')
     $records.Add($hex)
     $Buffers[$file]=@{bytes=$bytes;digest=$hex.ToLowerInvariant()}
     continue
    }
    $stream=[IO.File]::OpenRead($file)
    try{$records.Add([BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-',''))}
    finally{$stream.Dispose()}
   }
  }
  [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes(($records -join [char]10)))).Replace('-','').ToLowerInvariant()
 }finally{$sha.Dispose()}
}
function Copy-RboChangedFile([string]$Source,[string]$Destination){
 if([IO.File]::Exists($Destination) -and
    (Get-FileHash -LiteralPath $Source).Hash -ceq (Get-FileHash -LiteralPath $Destination).Hash){return}
 [void][IO.Directory]::CreateDirectory((Split-Path -Parent $Destination))
 [IO.File]::Copy($Source,$Destination,$true)
}

function Open-RboBuildCache([string]$Path){
 $item=[IO.Directory]::CreateDirectory($Path)
 for($cursor=$item;$cursor;$cursor=$cursor.Parent){
  if($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Build cache cannot use linked folders.'}
 }
 [IO.File]::Open((Join-Path $item.FullName '.lock'),'OpenOrCreate','ReadWrite','None')
}

function Remove-RboCacheTree([string]$Root,[string]$Leaf){
 $item=Get-Item -LiteralPath (Join-Path $Root $Leaf) -Force -ErrorAction SilentlyContinue
 if(!$item){return}
 if($item -isnot [IO.DirectoryInfo] -or $item.Parent.FullName -ine $Root -or
    ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Invalid build cache directory.'}
 Remove-Item -LiteralPath $item.FullName -Force -Recurse
}

# Both title-frame builds use the same crate boundary. The thousands of
# translated modules depend on the guest runtime, not the window/renderer.
function Initialize-RboGuestCrate([string]$Project){
 $manifest=Join-Path $Project 'Cargo.toml'
 $main=Join-Path $Project 'src/main.rs'
 $cargo=[IO.File]::ReadAllText($manifest)
 $runner=[IO.File]::ReadAllText($main)
 $runtime=[regex]::Match($cargo,'(?m)^rbo-runtime=\{path="[^"\r\n]+"\}')
 if(!$runtime.Success -or !$runner.Contains('mod generated;') -or
    ![IO.File]::Exists((Join-Path $Project 'src/generated.rs'))){
  throw 'Unexpected generated title-frame project layout.'
 }
 $lib=@('[package]','name="generated"','version="0.0.0"','edition="2021"',
        '[lib]','path="generated.rs"','[dependencies]',$runtime.Value)
 [IO.File]::WriteAllLines((Join-Path $Project 'src/Cargo.toml'),[string[]]$lib,[Text.UTF8Encoding]::new($false))
 [IO.File]::WriteAllText($manifest,$cargo.TrimEnd()+[Environment]::NewLine+'generated={path="src"}'+[Environment]::NewLine)
 [IO.File]::WriteAllText($main,$runner.Replace('mod generated;','extern crate generated;'))
}

# Cargo development only. Keep dispatch and all group bodies unchanged.
function Split-RboGuestModules([string]$Project){
 $src=Join-Path $Project 'src'
 $file=Join-Path $src 'generated.rs'
 $text=[IO.File]::ReadAllText($file)
 $pattern=[regex]'(?m)^#\[path="(groups/[a-zA-Z0-9_/.-]+\.rs)"\] mod (group_\d+);'
 $entries=$pattern.Matches($text)
 if($entries.Count -lt 6){return}
 $parts=@(0..5 | ForEach-Object {
  @{name="rbo_group_$_";size=0L;lines=[Collections.Generic.List[string]]::new()}
 })
 $sizes=@{}
 foreach($entry in $entries){
  $relative=$entry.Groups[1].Value
  if($relative.Contains('..')){throw 'Unexpected group path.'}
  $sizes[$entry.Value]=[IO.FileInfo]::new((Join-Path $src $relative)).Length
 }
 # Largest first, deterministic ties. Cargo's jobserver handles CPU limits.
 $imports=@{}
 foreach($entry in ($entries | Sort-Object -Property @{Expression={$sizes[$_.Value]};Descending=$true},Index)){
  $part=$parts[0]
  foreach($candidate in $parts){if($candidate.size -lt $part.size){$part=$candidate}}
  $name=$entry.Groups[2].Value
  $part.lines.Add('#[path="../../'+$entry.Groups[1].Value+'"] pub mod '+$name+';')
  $part.size+=$sizes[$entry.Value]
  $imports[$entry.Value]="use $($part.name)::$name;"
 }
 $cargo=Join-Path $src 'Cargo.toml'
 $base=[IO.File]::ReadAllText($cargo)
 foreach($part in $parts){
  $id=$part.name
  $dir=Join-Path $src "parts/$id"
  [void][IO.Directory]::CreateDirectory($dir)
  [IO.File]::WriteAllLines("$dir/lib.rs",[string[]]$part.lines)
  [IO.File]::WriteAllText("$dir/Cargo.toml",$base.Replace('name="generated"',('name="'+$id+'"')).Replace('path="generated.rs"','path="lib.rs"'))
  [IO.File]::AppendAllText($cargo,($id+'={path="parts/'+$id+'"}'+[Environment]::NewLine))
  Write-Host "RBO_PART name=$id modules=$($part.lines.Count) bytes=$($part.size)"
 }
 $updated=$pattern.Replace($text,[Text.RegularExpressions.MatchEvaluator]{param($m) $imports[$m.Value]})
 [IO.File]::WriteAllText($file,$updated)
}

function Get-RboGuestKey([string]$Project,[hashtable]$Buffers){
 $paths=@((Join-Path $Project 'src/generated.rs'),(Join-Path $Project 'src/groups'))
 if([IO.Directory]::Exists("$Project/src/parts")){$paths+="$Project/src/parts"}
 Get-RboBuildKey @('guest-crate-v1') $paths $Buffers
}

function Get-RboProjectKey([string]$Project,[string]$Guest){
 Get-RboBuildKey @($Guest) @((Join-Path $Project 'Cargo.toml'),(Join-Path $Project 'src/Cargo.toml'),
   (Join-Path $Project 'src/main.rs'),(Join-Path $Project 'build-manifest.json'),(Join-Path $Project 'image'))
}

function Get-RboGeneratedProject([string]$Cache,[string]$Key,[scriptblock]$Generate,[hashtable]$Buffers,[switch]$SplitModules){
 $project=Join-Path $Cache 'generated'
 $receipt=Join-Path $project '.generation-key'
 $next=Join-Path $Cache 'generated.pending'
 $backup=Join-Path $Cache 'generated.previous'
 if(![IO.Directory]::Exists($project) -and [IO.Directory]::Exists($backup)){
  [IO.Directory]::Move($backup,$project)
 }
 $oldGuest=$null
 if([IO.File]::Exists($receipt)){
  $record=[IO.File]::ReadAllLines($receipt)
  if($record.Length -eq 3){
   try{
    $candidate=Get-RboGuestKey $project $Buffers
    if($candidate -ceq $record[1]){
     $oldGuest=$candidate
     if($record[0] -ceq $Key -and [IO.File]::Exists((Join-Path $project 'Cargo.lock')) -and
        (Get-RboProjectKey $project $candidate) -ceq $record[2]){
      Write-Host 'RBO_CACHE generated=hit'
      return $project
     }
    }
   }catch [System.IO.IOException]{ $oldGuest=$null }
   catch [System.Management.Automation.ItemNotFoundException]{ $oldGuest=$null }
  }
 }
 if($null -ne $Buffers){$Buffers.Clear()}
 Remove-RboCacheTree $Cache 'generated.pending'
 & $Generate $next | Out-Host
 Initialize-RboGuestCrate $next
 if($SplitModules){Split-RboGuestModules $next}
 $guest=Get-RboGuestKey $next
 if($oldGuest -ceq $guest){
  # Cargo compares input mtimes against its previous dep-info. Reuse timestamps
  # only after matching all paths and file contents, including the dispatch table.
  foreach($file in [IO.Directory]::GetFiles((Join-Path $next 'src'),'*.rs',[IO.SearchOption]::AllDirectories)){
   if($file -eq (Join-Path $next 'src/main.rs')){continue}
   $prior=$project+$file.Substring($next.Length)
   [IO.File]::SetLastWriteTimeUtc($file,[IO.File]::GetLastWriteTimeUtc($prior))
  }
  Write-Host 'RBO_CACHE generated=refresh guest=unchanged'
 }else{Write-Host 'RBO_CACHE generated=refresh guest=changed'}
 $digest=Get-RboProjectKey $next $guest
 [IO.File]::WriteAllLines((Join-Path $next '.generation-key'),[string[]]@($Key,$guest,$digest))
 Remove-RboCacheTree $Cache 'generated.previous'
 if([IO.Directory]::Exists($project)){[IO.Directory]::Move($project,$backup)}
 try{[IO.Directory]::Move($next,$project)}catch{
  if([IO.Directory]::Exists($backup)){[IO.Directory]::Move($backup,$project)}
  throw
 }
 Remove-RboCacheTree $Cache 'generated.previous'
 $project
}

# Cargo still enforces --locked and --offline on the actual build.
function Get-RboDependencyKey([string]$Project,[string]$Root){
 $inputs=@("$Project/Cargo.toml","$Project/src/Cargo.toml","$Project/Cargo.lock",
           "$Root/Cargo.toml","$Root/Cargo.lock")
 if([IO.Directory]::Exists("$Project/src/parts")){
  $inputs+=[IO.Directory]::GetFiles("$Project/src/parts",'Cargo.toml',[IO.SearchOption]::AllDirectories)
 }
 $inputs+=[IO.Directory]::GetFiles("$Root/crates",'Cargo.toml',[IO.SearchOption]::AllDirectories)
 foreach($dir in @("$Root/.cargo","$Project/.cargo",$env:CARGO_HOME)){
  foreach($name in 'config','config.toml'){
   if($dir -and [IO.File]::Exists("$dir/$name")){$inputs+="$dir/$name"}
  }
 }
 [Array]::Sort($inputs,[StringComparer]::Ordinal)
 Get-RboBuildKey (@('offline-tree-v1',$Root)+$inputs) $inputs
}

# Development only (pwsh 7). Batch work per worker instead of per module.
function Copy-RboSnapshot([string]$Project,[string]$Destination,[hashtable]$Buffers=@{}){
 $paths=@(foreach($entry in 'src','image'){
  [IO.Directory]::GetFiles((Join-Path $Project $entry),'*',[IO.SearchOption]::AllDirectories)
 })
 $workers=[Math]::Min(4,[Environment]::ProcessorCount)
 $hashes=[Collections.Concurrent.ConcurrentDictionary[string,string]]::new()
 $failures=[Collections.Concurrent.ConcurrentQueue[string]]::new()
 0..($workers-1) | ForEach-Object -ThrottleLimit $workers -Parallel {
  $ErrorActionPreference='Stop'
  $list=$using:paths
  $results=$using:hashes
  $verified=$using:Buffers
  $errorsFound=$using:failures
  $sourceRoot=$using:Project
  $destRoot=$using:Destination
  $dirs=[Collections.Generic.HashSet[string]]::new()
  try{
   for($i=$_;$i -lt $list.Length;$i+=$using:workers){
    $src=$list[$i]
    $dest=$destRoot+$src.Substring($sourceRoot.Length)
    $dir=[IO.Path]::GetDirectoryName($dest)
    if($dirs.Add($dir)){[void][IO.Directory]::CreateDirectory($dir)}
    if([IO.Path]::GetExtension($src) -ne '.rs'){
     [IO.File]::Copy($src,$dest)
     continue
    }
    $buffer=$verified[$src]
    if($buffer){
     $bytes=$buffer.bytes
     $digest=$buffer.digest
    }else{
     $bytes=[IO.File]::ReadAllBytes($src)
     $digest=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    }
    $outFile=[IO.File]::Open($dest,'CreateNew','Write','None')
    try{$outFile.Write($bytes,0,$bytes.Length)}finally{$outFile.Dispose()}
    $results[$dest]=$digest
   }
  }catch{$errorsFound.Enqueue($_.Exception.Message)}
 }
 if(!$failures.IsEmpty){throw ($failures.ToArray() -join ' ')}
 if($hashes.Count -ne [IO.Directory]::GetFiles("$Project/src",'*.rs',[IO.SearchOption]::AllDirectories).Length){
  throw 'Incomplete generated source snapshot.'
 }
 return $hashes
}

# Windows PowerShell 5.1 launcher. Only the precompiled-engine path uses
# direct rustc workers. Cargo builds use the same partition declarations.
function Get-RboPartPlan($Project,$Output,$ToolKey,$Buffers){
 $sha=[Security.Cryptography.SHA256]::Create()
 try{
  foreach($index in 0..5){
   $id="rbo_group_$index"
   $source=Join-Path $Project "src/parts/$id/lib.rs"
   $lines=[IO.File]::ReadAllLines($source)
   if(!$lines.Length){throw "Empty module partition: $id"}
   $keys=[Collections.Generic.List[string]]::new()
   $keys.Add($ToolKey)
   $keys.Add($id)
   foreach($line in $lines){
    if($line -cnotmatch '^#\[path="\.\./\.\./(groups/[a-zA-Z0-9_/.-]+\.rs)"\] pub mod group_\d+;$' -or $Matches[1].Contains('..')){
     throw "Unexpected module declaration: $id"
    }
    $path=[IO.Path]::GetFullPath((Join-Path $Project ('src/'+$Matches[1])))
    if($Buffers.ContainsKey($path)){$keys.Add($Buffers[$path].digest)}
    else{
     $stream=[IO.File]::OpenRead($path)
     try{$keys.Add([BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant())}
     finally{$stream.Dispose()}
    }
   }
   $key=Get-RboBuildKey ($keys.ToArray()) @($source)
   $artifact=Join-Path $Output "lib$id.rlib"
   $receipt=Join-Path $Output "$id.sha256"
   $hit=[IO.File]::Exists($artifact) -and [IO.File]::Exists($receipt) -and
    [IO.File]::ReadAllText($receipt) -ceq ($key+':'+(Get-FileHash -LiteralPath $artifact).Hash)
   [pscustomobject]@{Name=$id;Source=$source;Artifact=$artifact;Receipt=$receipt;Key=$key;Hit=$hit}
  }
 }finally{$sha.Dispose()}
}

function Get-RboWorkerLimit {
 $count=[Math]::Max(1,[Math]::Min(6,[Math]::Floor([Environment]::ProcessorCount/2)))
 try{
  $free=(Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory -ErrorAction Stop).FreePhysicalMemory
  $count=[Math]::Max(1,[Math]::Min([double]$count,[Math]::Floor(($free-1048576)/1572864)))
 }catch{$count=[Math]::Min(2,[int]$count)}
 [int]$count
}

function Invoke-RboPartWorkers($Plan,$Output,$RuntimeFile,$CompilerFlags){
 $todo=[Collections.Queue]::new()
 foreach($part in $Plan){
  if($part.Hit){Write-Output "RBO_LIBRARY name=$($part.Name) cache=hit"}
  else{$todo.Enqueue($part)}
 }
 if(!$todo.Count){return}
 $limit=Get-RboWorkerLimit
 $active=[Collections.ArrayList]::new()
 Write-Output "RBO_LIBRARY workers=$limit pending=$($todo.Count)"
 $units=[Math]::Max(2,[Math]::Min(32,[Math]::Ceiling([Environment]::ProcessorCount/$limit)*4))
 try{
  while($todo.Count -or $active.Count){
   while($todo.Count -and $active.Count -lt $limit){
    $part=$todo.Dequeue()
    $inc=Join-Path $Output ($part.Name+'-objects')
    $arguments=@($part.Source,'--crate-name',$part.Name,'--crate-type','rlib','--edition=2021',
     '--extern',"rbo_runtime=$RuntimeFile")+$CompilerFlags+@('-C',"incremental=$inc",'-C',"codegen-units=$units",'-o',$part.Artifact)
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.FileName=$env:RUSTC
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardError=$true
    # All paths end in filenames or directory names, never a trailing slash.
    $info.Arguments=($arguments | ForEach-Object {
     if($_ -match '["\r\n]' -or $_.EndsWith('\')){throw 'Invalid compiler argument'}
     '"'+$_+'"'
    }) -join ' '
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $proc=[Diagnostics.Process]::Start($info)
    [void]$active.Add(@{Process=$proc;Part=$part;Clock=$clock;Errors=$proc.StandardError.ReadToEndAsync()})
   }
   foreach($work in @($active)){
    if(!$work.Process.HasExited){continue}
    $part=$work.Part
    $errors=$work.Errors.GetAwaiter().GetResult()
    if($work.Process.ExitCode -ne 0 -or ![IO.File]::Exists($part.Artifact)){
     throw "Native compilation failed for $($part.Name). $errors"
    }
    $elapsed=$work.Clock.ElapsedMilliseconds
    [IO.File]::WriteAllText($part.Receipt,($part.Key+':'+(Get-FileHash -LiteralPath $part.Artifact).Hash))
    $work.Process.Dispose()
    $active.Remove($work)
    Write-Output "RBO_LIBRARY name=$($part.Name) cache=miss compile_ms=$elapsed"
    $done=$Plan.Count-$todo.Count-$active.Count
    Report (30+[int](40*$done/$Plan.Count)) "Native libraries ready ($done/$($Plan.Count))"
   }
   if($active.Count){Start-Sleep -Milliseconds 100}
  }
 }finally{
  foreach($work in $active){
   try{if(!$work.Process.HasExited){$work.Process.Kill()};$work.Process.WaitForExit()}finally{$work.Process.Dispose()}
  }
 }
}
