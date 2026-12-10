# Read-only builder decisions, also used by the small preflight tests.
function Resolve-BuilderShell {
 $command=Get-Command pwsh.exe -ErrorAction SilentlyContinue
 if($command -and (Test-Path -LiteralPath $command.Source -PathType Leaf)){return $command.Source}
 $installed=Join-Path $env:ProgramFiles 'PowerShell/7/pwsh.exe'
 if(Test-Path -LiteralPath $installed -PathType Leaf){return $installed}
 if(Get-Command Get-AppxPackage -ErrorAction SilentlyContinue){
  foreach($package in @(Get-AppxPackage -Name 'OpenAI.CodexPrimaryRuntime*' | Sort-Object Version -Descending)){
   $candidate=Join-Path $package.InstallLocation 'dependencies/native/powershell/pwsh.exe'
   if(Test-Path -LiteralPath $candidate -PathType Leaf){return $candidate}
  }
 }
 throw 'La construccion necesita PowerShell 7. No se encontro una instalacion disponible.'
}
function Test-DevBuildCurrent([string]$Root,[string]$GameExecutable) {
 try {
  $selected=Get-Content -LiteralPath (Join-Path $Root 'out/launcher/current-build.json') -Raw|ConvertFrom-Json
  $build=[IO.Path]::GetFullPath((Join-Path $Root $selected.build))
  $out=[IO.Path]::GetFullPath((Join-Path $Root 'out'))
  if(-not $build.StartsWith($out+'\',[StringComparison]::OrdinalIgnoreCase)){return $false}
  $manifest=Get-Content -LiteralPath (Join-Path $build 'build-manifest.json') -Raw|ConvertFrom-Json
  if(-not $manifest.project_sources -or (Get-FileHash -LiteralPath $GameExecutable -Algorithm SHA256).Hash -ine $manifest.source_sha256){return $false}
  foreach($source in $manifest.project_sources){
   $path=Join-Path $Root $source.path
   if(-not(Test-Path -LiteralPath $path -PathType Leaf) -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ine $source.sha256){return $false}
  }
  $exe=Join-Path $build 'target/debug/rbo-bounded-init.exe'
  return (Test-Path -LiteralPath $exe -PathType Leaf) -and (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ieq $manifest.compilation_storage.executable_sha256
 }catch{return $false}
}
