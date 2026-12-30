$ErrorActionPreference='Stop'
. "$PSScriptRoot/build_cache.ps1"
foreach($name in 'build_cache','build_initialization','portable_recompile','builder_job','rbo_builder'){
 $errors=$null
 $null=[Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/$name.ps1",[ref]$null,[ref]$errors)
 if($errors){throw ($errors -join ' ')}
}
$temp=[IO.Path]::GetTempPath()
$id='rbo-test-'+[guid]::NewGuid().ToString('N')
$folder=Join-Path $temp $id
$fixture={
 param($dir)
 foreach($child in 'src/groups','image'){[void][IO.Directory]::CreateDirectory("$dir/$child")}
 [IO.File]::WriteAllText("$dir/Cargo.toml",("[workspace]"+[char]10+"[dependencies]"+[char]10+'rbo-runtime={path="C:/runtime"}'))
 [IO.File]::WriteAllText("$dir/src/main.rs","mod generated; // $version")
 foreach($child in 'Cargo.lock','src/groups/a.rs','src/generated.rs','image/image-manifest.json','build-manifest.json'){
  [IO.File]::WriteAllText("$dir/$child",'sample')
 }
}
try{
 $version=1
 $a=Get-RboGeneratedProject $folder first $fixture
 if([IO.File]::ReadAllText("$a/src/main.rs") -notmatch 'extern crate generated;'){throw 'Runner dependency missing'}
 $file="$a/src/groups/a.rs"
 [IO.File]::SetLastWriteTimeUtc($file,[datetime]'2020-01-01Z')
 $stamp=[IO.File]::GetLastWriteTimeUtc($file)
 $null=Get-RboGeneratedProject $folder first {throw 'Cache hit expected'}
 $version=2
 $null=Get-RboGeneratedProject $folder second $fixture
 if([IO.File]::GetLastWriteTimeUtc($file) -ne $stamp){throw 'Unchanged source touched'}
 [IO.File]::WriteAllText($file,'bad')
 $null=Get-RboGeneratedProject $folder second $fixture
 if([IO.File]::ReadAllText($file) -ne 'sample'){throw 'Corruption not repaired'}
 [IO.File]::Delete("$a/src/generated.rs")
 $null=Get-RboGeneratedProject $folder second $fixture
 try{$null=Get-RboGeneratedProject $folder third {throw 'fixture failure'}}catch{if($_.Exception.Message -ne 'fixture failure'){throw}}
 $null=Get-RboGeneratedProject $folder second {throw 'Lost last good project'}
  $splitFixture={
   param($dir)
   & $fixture $dir
   $lines=foreach($index in 0..11){
    [IO.File]::WriteAllText("$dir/src/groups/$index.rs",('x'*($index+1)))
    '#[path="groups/'+$index+'.rs"] mod group_'+$index+';'
   }
   [IO.File]::WriteAllLines("$dir/src/generated.rs",[string[]]$lines)
  }
  $splitRoot=Join-Path $folder 'split'
  [void][IO.Directory]::CreateDirectory($splitRoot)
  $project=Get-RboGeneratedProject $splitRoot six $splitFixture -SplitModules
  $null=Get-RboGeneratedProject $splitRoot six {throw 'Lost split cache'} -SplitModules
  $parts=[IO.Directory]::GetDirectories("$project/src/parts")
  if($parts.Length -ne 6){throw 'Missing module partitions'}
  $dispatch=[IO.File]::ReadAllText("$project/src/generated.rs")
  foreach($part in $parts){
   $id=[IO.Path]::GetFileName($part)
   $lines=[IO.File]::ReadAllLines("$part/lib.rs")
   if($lines.Length -ne 2){throw 'Unbalanced partitions'}
   foreach($line in $lines){
    if($line -notmatch 'pub mod (group_\d+);' -or !$dispatch.Contains("use $($id)::$($Matches[1]);")){throw 'Incorrect dispatch import'}
   }
  }
  $outputDir=Join-Path $folder 'mock libraries'
  [void][IO.Directory]::CreateDirectory($outputDir)
  $plan=@(Get-RboPartPlan $project $outputDir 'mock' @{})
  if($plan.Count -ne 6 -or ($plan | Where-Object Hit)){throw 'Bad initial plan'}
  # Exercise argument quoting and concurrency without invoking any Rust tool.
  $oldRust=$env:RUSTC
  try{
   function Report($percent,$phase){}
   $env:RUSTC=(Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
   $stub=Join-Path $folder 'mock worker.py'
   [IO.File]::WriteAllText($stub,'import sys,pathlib; assert sys.argv[-2]=="-o"; pathlib.Path(sys.argv[-1]).write_bytes(b"fixture")')
   foreach($part in $plan){$part.Source=$stub}
   Invoke-RboPartWorkers $plan $outputDir 'mock runtime' @('-C','opt-level=3')
  }finally{$env:RUSTC=$oldRust}
  $warm=@(Get-RboPartPlan $project $outputDir 'mock' @{})
  if(($warm | Where-Object Hit).Count -ne 6){throw 'Did not reuse all six'}
  [IO.File]::AppendAllText("$project/src/groups/0.rs",'change')
  $miss=@(Get-RboPartPlan $project $outputDir 'mock' @{} | Where-Object {!$_.Hit})
  if($miss.Count -ne 1){throw 'Must invalidate only the changed library'}
  if(Get-RboPartPlan $project $outputDir 'other tool' @{} | Where-Object Hit){throw 'Toolchain change ignored'}
 if($PSVersionTable.PSVersion.Major -ge 7){
  $copyRoot=Join-Path $folder 'independent copy'
  $buffers=@{}
  $null=Get-RboGeneratedProject $folder second {throw 'Unexpected miss'} -Buffers $buffers
  if($buffers.Count -ne 2){throw 'Missing validated buffers'}
  $hashes=Copy-RboSnapshot $a $copyRoot $buffers
  if($hashes.Count -ne 3){throw 'Missing hashes'}
  foreach($path in $hashes.Keys){
   if($hashes[$path] -ine (Get-FileHash -LiteralPath $path).Hash){throw 'Wrong hash'}
  }
  [IO.File]::WriteAllText("$copyRoot/src/main.rs",'changed')
  if([IO.File]::ReadAllText("$a/src/main.rs") -eq 'changed'){throw 'Snapshot not independent'}
  [void][IO.Directory]::CreateDirectory("$a/crates/example")
  $before=Get-RboDependencyKey $a $a
  [IO.File]::WriteAllText("$a/crates/example/Cargo.toml",'change')
  $after=Get-RboDependencyKey $a $a
  if($before -eq $after -or $after -ne (Get-RboDependencyKey $a $a)){throw 'Dependency invalidation failed'}
  [IO.File]::AppendAllText("$a/Cargo.lock",'new')
  if($after -eq (Get-RboDependencyKey $a $a)){throw 'Lock invalidation failed'}
 }
 Write-Host 'Cache tests passed'
}finally{Remove-RboCacheTree ([IO.DirectoryInfo]::new($temp).FullName.TrimEnd('\')) $id}
