# Local developer recompilation dialog. Called from the launcher.
param([string]$OriginalFolder,[string]$OriginalExecutable,[string]$DestinationFolder,[scriptblock]$OnProgress,[scriptblock]$OnComplete,[switch]$StartWhenReady,[switch]$Inline,[switch]$UpdateExisting)
$root=Split-Path -Parent $PSScriptRoot
$portableBuild=Test-Path -LiteralPath (Join-Path $root 'portable-package.json') -PathType Leaf
$standaloneSetup=$env:RBO_STANDALONE_SETUP -eq '1' -and $portableBuild
$showKit=$portableBuild -and !$standaloneSetup
$buildDialog=New-Object Windows.Forms.Form
$buildDialog.Text='RBO-Rebuilt | Recompile'
$buildDialog.ClientSize=[Drawing.Size]::new(650,$(if($showKit){505}else{376}))
$buildDialog.FormBorderStyle='FixedDialog'
$buildDialog.MaximizeBox=$false
$buildDialog.StartPosition='CenterParent'
$buildDialog.AutoScaleMode='Dpi'
function Add-BuildLabel($text,$x,$y,$width,$height){
 $label=New-Object Windows.Forms.Label
 $label.Text=$text
 $label.SetBounds($x,$y,$width,$height)
 $buildDialog.Controls.Add($label)
 return $label
}
function Add-BuildButton($text,$x,$y,$width){
 $button=New-Object Windows.Forms.Button
 $button.Text=$text
 $button.SetBounds($x,$y,$width,29)
 $buildDialog.Controls.Add($button)
 return $button
}
function Add-BuildPath($y){
 $field=New-Object Windows.Forms.TextBox
 $field.ReadOnly=$true
 $field.SetBounds(18,$y,498,25)
 $buildDialog.Controls.Add($field)
 return $field
}
$null=Add-BuildLabel 'Original Ragnarok Battle Offline copy' 18 15 600 22
$sourceField=Add-BuildPath 40
$sourceButton=Add-BuildButton $(if($standaloneSetup){'Browse'}else{'Browse for rbo.exe'}) 528 37 104
$null=Add-BuildLabel $(if($portableBuild){'New Portable destination'}else{'Destination under out'}) 18 79 600 22
$destinationField=Add-BuildPath 104
$destinationField.Text=if($standaloneSetup){[Environment]::GetFolderPath('MyDocuments')}elseif($portableBuild){Split-Path -Parent $root}else{Join-Path $root 'out/f4-startup'}
if($OriginalExecutable){$sourceField.Text=if($standaloneSetup){Split-Path -Parent $OriginalExecutable}else{$OriginalExecutable}}
elseif($OriginalFolder){$sourceField.Text=if($standaloneSetup){$OriginalFolder}else{Join-Path $OriginalFolder 'rbo.exe'}}
if($DestinationFolder){$destinationField.Text=$DestinationFolder}
$destinationButton=Add-BuildButton 'Browse' 528 101 104
$sourceButton.Add_Click({
 if($standaloneSetup){
  $picker=New-Object Windows.Forms.FolderBrowserDialog
  $picker.Description='Select the original game folder containing rbo.exe.'
  try{if($picker.ShowDialog($buildDialog) -eq 'OK'){$sourceField.Text=$picker.SelectedPath}}
  finally{$picker.Dispose()}
  return
 }
 $picker=New-Object Windows.Forms.OpenFileDialog
 $picker.Filter='Ragnarok Battle Offline (rbo.exe)|rbo.exe'
 try{if($picker.ShowDialog($buildDialog) -eq 'OK'){$sourceField.Text=$picker.FileName}}
 finally{$picker.Dispose()}
})
$destinationButton.Add_Click({
 $picker=New-Object Windows.Forms.FolderBrowserDialog
 $picker.SelectedPath=$destinationField.Text
 $picker.Description=if($portableBuild){'Select the parent folder for the new Portable.'}else{'Select a folder under the project out directory.'}
 try{if($picker.ShowDialog($buildDialog) -eq 'OK'){$destinationField.Text=$picker.SelectedPath}}
 finally{$picker.Dispose()}
})
$offset=0
if($showKit){
 $offset=129
 $null=Add-BuildLabel 'Local compiler kit' 18 150 600 22
 $kitField=Add-BuildPath 175
 $bundledKit=Join-Path $root 'Compiler'
 if(Test-Path -LiteralPath (Join-Path $bundledKit 'compiler-kit.json') -PathType Leaf){$kitField.Text=$bundledKit}
 $kitButton=Add-BuildButton 'Browse' 528 172 104
 $null=Add-BuildLabel 'Choose Play on the main screen to run the game. Recompiling here requires the compiler kit and Windows build tools.' 18 206 614 42
 $checkTools=Add-BuildButton 'Check tools' 181 272 218
 $checkTools.Add_Click({
  $cargo=Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue
  $cargoPath=Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe'
  $hasRust=[bool]$cargo -or (Test-Path -LiteralPath $cargoPath -PathType Leaf)
  $vswhere=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio/Installer/vswhere.exe'
  $hasCompiler=$false
  if(Test-Path -LiteralPath $vswhere -PathType Leaf){
   $hasCompiler=[bool](& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
  }
  $lines=@(
   $(if($hasRust){'Rust found.'}else{'Install Rust for Windows using rustup.'}),
   $(if($hasCompiler){'Windows compiler found.'}else{'Install Visual Studio Build Tools with Desktop development with C++.'}),
   'Select the RBO-Rebuilt kit in this dialog. Only recompilation needs it.'
  )
  [void][Windows.Forms.MessageBox]::Show($buildDialog,($lines -join [Environment]::NewLine),'Recompilation tools')
 })
 $kitButton.Add_Click({
  $picker=New-Object Windows.Forms.FolderBrowserDialog
  $picker.Description='Selecciona un kit de recompilacion de RBO-Rebuilt de confianza.'
  try{if($picker.ShowDialog($buildDialog) -eq 'OK'){$kitField.Text=$picker.SelectedPath}}
  finally{$picker.Dispose()}
 })
}
$beginBuild=Add-BuildButton 'Recompile' 18 (146+$offset) 124
$progress=New-Object Windows.Forms.ProgressBar
$progress.SetBounds(18,(192+$offset),614,18)
$buildDialog.Controls.Add($progress)
$progressText=Add-BuildLabel '0 %' 18 (221+$offset) 614 24
$buildStatus=Add-BuildLabel '' 18 (253+$offset) 614 61
$openResult=Add-BuildButton 'Open folder' 18 (326+$offset) 124
$openResult.Enabled=$false
$state=@{}
$finishInline=$null
$clock=[Diagnostics.Stopwatch]::new()
$timerBuild=New-Object Windows.Forms.Timer
$timerBuild.Interval=500
$openResult.Add_Click({
 $folder=if($state.output){$state.output}else{$state.job}
 if($folder){Start-Process explorer.exe -ArgumentList ('"'+$folder+'"')}
})
$startBuild={
 try{
  if(!$sourceField.Text){throw 'Select your original game copy.'}
  $gameExecutable=if($standaloneSetup){Join-Path $sourceField.Text 'rbo.exe'}else{$sourceField.Text}
  if($portableBuild){
   if($showKit -and !$kitField.Text){throw 'Select a trusted compiler kit.'}
   $parent=$destinationField.Text
   $shell=Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
   $jobRoot=if($standaloneSetup){Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/BuildJobs'}else{Join-Path $root 'UserData/BuildJobs'}
  }else{
   . (Join-Path $PSScriptRoot 'builder_actions.ps1')
   $parent=Get-RboBuildParent $root $destinationField.Text $sourceField.Text
   $shell=Resolve-BuilderShell
   $jobRoot=Join-Path $root 'out/builder-jobs'
  }
  $state.job=Join-Path $jobRoot ([guid]::NewGuid().ToString('N'))
  [IO.Directory]::CreateDirectory($state.job)|Out-Null
  $state.output=$null
  $state.log=Join-Path $state.job 'stdout.log'
  $state.percent=0
  $state.deadline=$null
  $state.phase='Checking original game and destination'
  $worker=Join-Path $PSScriptRoot $(if($portableBuild){'portable_recompile.ps1'}else{'builder_job.ps1'})
  $arguments=@('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$worker+'"'),
   '-JobDirectory',('"'+$state.job+'"'),'-GameExecutable',('"'+$gameExecutable+'"'),
   '-BuildParent',('"'+$parent+'"'))
  if($showKit){$arguments+=@('-CompilerSource',('"'+$kitField.Text+'"'))}
  elseif(!$portableBuild){$arguments+=@('-Mode','build')}
  if($UpdateExisting){$arguments+='-UpdateExisting'}
  $state.process=Start-Process -FilePath $shell -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput $state.log -RedirectStandardError (Join-Path $state.job 'stderr.log')
  # Retain the process handle so ExitCode is available after it exits.
  $null=$state.process.Handle
  $progress.Value=0
  $progressText.Text='0 % | Estimating time remaining'
  $buildStatus.Text=$state.phase
  $beginBuild.Enabled=$sourceButton.Enabled=$destinationButton.Enabled=$openResult.Enabled=$false
  if($showKit){$kitButton.Enabled=$checkTools.Enabled=$false}
  $clock.Restart()
  $timerBuild.Start()
  if($OnProgress){& $OnProgress 0 $state.phase 'Calculating...'}
 }catch{
  $buildStatus.Text=$_.Exception.Message
  if($OnProgress){& $OnProgress $progress.Value $buildStatus.Text ''}
 }
}
$beginBuild.Add_Click($startBuild)
$pollBuild={
 if(!$state.process){return}
 if(Test-Path -LiteralPath $state.log){
  $milestone=Select-String -LiteralPath $state.log -Pattern '^RBO_BUILD_PROGRESS[|]([0-9]{1,2})[|](.+)$' | Select-Object -Last 1
  if($milestone){
   $percent=[int]$milestone.Matches[0].Groups[1].Value
   if($percent -gt $state.percent){
    $state.percent=$percent
    $state.phase=$milestone.Matches[0].Groups[2].Value
    if($percent -ge 20){$state.deadline=$clock.Elapsed.TotalSeconds*100/$percent}
   }
  }
 }
 # Cargo reports actual component starts on stderr. Reserve 90+ for verification.
 if($portableBuild -and $state.percent -ge 30 -and $state.percent -lt 90){
  $diagnostics=Join-Path $state.job 'stderr.log'
  $components=@(Select-String -LiteralPath $diagnostics -Pattern '^\s*Compiling ([a-zA-Z0-9_-]+) v' -ErrorAction SilentlyContinue)
  if($components.Count){
   $component=$components[-1].Matches[0].Groups[1].Value
   $state.phase="Compiling $component"
   $marks=@{'rbo-runtime'=55;'rbo-render-vulkan'=65;'rbo-host-win32'=75;'rbo-bounded-init'=83}
   $mark=if($marks.ContainsKey($component)){$marks[$component]}else{30}
   if($mark -gt $state.percent){
    $state.percent=$mark
    $state.deadline=$clock.Elapsed.TotalSeconds*100/$mark
   }
  }
 }
 $progress.Value=$state.percent
 $estimate='Estimating time remaining'
 if($null -ne $state.deadline){
  $seconds=[Math]::Ceiling($state.deadline-$clock.Elapsed.TotalSeconds)
  if($seconds -gt 0){
   $estimate='Approx. remaining: '+[TimeSpan]::FromSeconds($seconds).ToString('c')
  }else{$estimate='This step is taking longer than expected'}
 }
 if($state.phase -match '^Downloading [a-zA-Z ]+ \((\d+)%?, ETA (\S+)\)$'){
  $estimate='Approx. remaining: '+$Matches[2]
 }
 $progressText.Text="$($state.percent) % | $estimate"
 $buildStatus.Text=$state.phase
 if(!$state.process.HasExited){
  if($OnProgress){& $OnProgress $state.percent $state.phase $estimate}
  return
 }

 $timerBuild.Stop()
 $clock.Stop()
 $exitCode=$state.process.ExitCode
 $state.process.Dispose()
 $state.process=$null
 try{
  $result=Get-Content -LiteralPath (Join-Path $state.job 'result.json') -Raw -Encoding UTF8 | ConvertFrom-Json
  if(!$result.success){throw $result.message}
  if($exitCode -ne 0){throw "Worker exit code: $exitCode"}
  $state.output=if($portableBuild){$result.output}else{Join-Path $root $result.selection.build}
  $progress.Value=100
  $progressText.Text='100 % | Build complete'
  $buildStatus.Text='Build verified and ready to play.'
 }catch{
  $progressText.Text="$($state.percent) % | Build stopped"
  $buildStatus.Text='Recompilation failed. '+$_.Exception.Message
 }
 $beginBuild.Enabled=$sourceButton.Enabled=$destinationButton.Enabled=$openResult.Enabled=$true
 if($showKit){$kitButton.Enabled=$checkTools.Enabled=$true}
 try{
  if($OnProgress){& $OnProgress $progress.Value $buildStatus.Text ''}
 }finally{
  if($finishInline){& $finishInline}
 }
}
$buildDialog.Add_FormClosing({param($sender,$eventArgs)
 if($state.process){$eventArgs.Cancel=$true}
})
$asyncStarted=$false
try{
 if($standaloneSetup -and $env:RBO_INSTALLER_VALIDATE -eq '1'){
  if($showKit -or $sourceButton.Text -ne 'Browse'){throw 'Standalone input contract failed.'}
  return
 }
 if($Inline){
  if(!$standaloneSetup -or !$OriginalExecutable -or !$DestinationFolder -or !$form -or !$OnComplete){
   throw 'Inline recompilation requires the standalone launcher and both paths.'
  }
  $owner=$form
  $wasEnabled=$owner.Enabled
  $preventClose=[Windows.Forms.FormClosingEventHandler]{param($sender,$eventArgs) $eventArgs.Cancel=$true}
  $finishInline={
   $result=[pscustomobject]@{success=[bool]$state.output;output=$state.output;message=$buildStatus.Text;job=$state.job}
   try{
    $owner.Remove_FormClosing($preventClose)
    $owner.Enabled=$wasEnabled
    & $OnComplete $result
   }finally{
    $timerBuild.Dispose()
    $buildDialog.Dispose()
   }
  }.GetNewClosure()
  # Keep the worker state and controls in the timer's own scope once this script returns.
  $timerBuild.Add_Tick($pollBuild.GetNewClosure())
  $owner.Add_FormClosing($preventClose)
  $owner.Enabled=$false
  & $startBuild
  if($state.process){$asyncStarted=$true}else{& $finishInline}
  return
 }
 $timerBuild.Add_Tick($pollBuild)
 if($StartWhenReady -and $OriginalExecutable -and $DestinationFolder -and (!$showKit -or $kitField.Text)){
  $buildDialog.Add_Shown({$beginBuild.PerformClick()})
 }
 if($form){[void]$buildDialog.ShowDialog($form)}else{[void]$buildDialog.ShowDialog()}
}finally{if(!$asyncStarted -and !$finishInline){$timerBuild.Dispose();$buildDialog.Dispose()}}
