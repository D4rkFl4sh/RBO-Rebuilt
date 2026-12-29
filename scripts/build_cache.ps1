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

function Get-RboBuildKey([string[]]$Values,[string[]]$Paths){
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

function Get-RboGeneratedProject([string]$Cache,[string]$Key,[scriptblock]$Generate){
 $project=Join-Path $Cache 'generated'
 $receipt=Join-Path $project '.generation-key'
 if((Test-Path -LiteralPath $receipt -PathType Leaf) -and
    [IO.File]::ReadAllText($receipt) -ceq $Key -and
    (Test-Path -LiteralPath (Join-Path $project 'image/image-manifest.json') -PathType Leaf) -and
    (Test-Path -LiteralPath (Join-Path $project 'Cargo.toml') -PathType Leaf)){return $project}
 Remove-RboCacheTree $Cache 'generated.pending'
 $next=Join-Path $Cache 'generated.pending'
 & $Generate $next | Out-Host
 [IO.File]::WriteAllText((Join-Path $next '.generation-key'),$Key)
 Remove-RboCacheTree $Cache 'generated'
 [IO.Directory]::Move($next,$project)
 $project
}
