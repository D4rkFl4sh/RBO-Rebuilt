# Developer build UI. Construction is a separate process; never starts the game.
param([switch]$ValidateOnly,[switch]$HistoryOnly,$HistoryOwner,[string]$HistoryGameExecutable)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'builder_actions.ps1')
if($ValidateOnly){
 foreach($file in @('builder_job.ps1','publish_public_repo.ps1','publish_release.py','export_testing_launcher.py','build_standalone_installer.py','create_compiler_kit.py','create_updater_patch.py','install_updater_patch.ps1','create_personal_build.ps1','build_initialization.ps1','build_portable.py','set_current_build.ps1')){
  if(-not(Test-Path -LiteralPath (Join-Path $PSScriptRoot $file))){throw "Falta $file"}
 }
 foreach($file in @('C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe','C:\Decompiler\Projects\tools\rbo-native\rust\cargo\bin\cargo.exe')){if(-not(Test-Path -LiteralPath $file)){throw "Falta herramienta: $file"}}
 Write-Output 'Builder dependencies validated; no build or UI started.';return
}
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$versionScript = Join-Path $PSScriptRoot 'project_version.ps1'
$form=New-Object Windows.Forms.Form;$form.Text='RBO-Rebuilt Builder';$form.ClientSize=New-Object Drawing.Size(690,614);$form.FormBorderStyle='FixedDialog';$form.MaximizeBox=$false;$form.StartPosition='CenterScreen'
function Label($text,$x,$y){$c=New-Object Windows.Forms.Label;$c.Text=$text;$c.AutoSize=$true;$c.Location=New-Object Drawing.Point($x,$y);$form.Controls.Add($c)}
$installedVersions = New-Object Windows.Forms.Label
$installedVersions.SetBounds(18,17,654,25)
$form.Controls.Add($installedVersions)
function Refresh-BuilderVersions {
 $devVersion = & $versionScript -SelectedBuild
 $packagePath = Join-Path $root 'Portable/portable-package.json'
 $portableVersion = if (Test-Path -LiteralPath $packagePath -PathType Leaf) {
  $package = Get-Content -LiteralPath $packagePath -Raw -Encoding UTF8 | ConvertFrom-Json
  if ($package.product_version) { "v$($package.product_version)" } else { 'sin version' }
 } else { 'sin instalar' }
 $installedVersions.Text = "Desarrollo v$devVersion   |   Portable $portableVersion"
 $form.Text = "RBO-Rebuilt Builder | Desarrollo v$devVersion"
}
Refresh-BuilderVersions
Label 'Ejecutable original del juego base (solo lectura):' 18 50
$game=New-Object Windows.Forms.TextBox;$game.SetBounds(18,73,558,25);$game.Text='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG\rbo.exe';$form.Controls.Add($game)
try{
 if(Test-Path -LiteralPath $game.Text -PathType Leaf){$form.Icon=[Drawing.Icon]::ExtractAssociatedIcon($game.Text)}
}catch{Write-Verbose $_.Exception.Message}
$browse=New-Object Windows.Forms.Button;$browse.Text='Buscar...';$browse.SetBounds(582,72,90,27);$form.Controls.Add($browse)
$browse.Add_Click({$d=New-Object Windows.Forms.OpenFileDialog;$d.Filter='Juego base (rbo.exe)|rbo.exe';try{if($d.ShowDialog($form) -eq 'OK'){$game.Text=$d.FileName}}finally{$d.Dispose()}})
$mode=New-Object Windows.Forms.ComboBox;$mode.DropDownStyle='DropDownList';$mode.SetBounds(18,119,654,26)
@('Recompile dev build','Update dev build','Create Portable build','Update Portable build','Create Updater Patch','Create Release Build','Update Github Repo','Publish Release','Publish Dependencies')|ForEach-Object{[void]$mode.Items.Add($_)};$mode.SelectedIndex=1;$form.Controls.Add($mode)
Label 'Version de la build o paquete' 18 161
$versionInput = New-Object Windows.Forms.TextBox
$versionInput.SetBounds(225,157,162,25)
$versionInput.Text = & $versionScript -SelectedBuild
$form.Controls.Add($versionInput)
$creditCodex=New-Object Windows.Forms.CheckBox
$creditCodex.Text='Credit Codex as co-author'
$creditCodex.SetBounds(402,157,255,25)
$form.Controls.Add($creditCodex)
Label 'Builds en out/f4-startup | Paquete en Portable' 18 205
$description=New-Object Windows.Forms.Label;$description.SetBounds(18,224,654,32);$form.Controls.Add($description)
$describe={
 $patch=$mode.SelectedIndex -eq 4
 $release=$mode.SelectedIndex -eq 5
 $github=$mode.SelectedIndex -eq 6
 $creditCodex.Visible=$github
 $publish=$mode.SelectedIndex -in @(7,8)
 $game.Enabled=$browse.Enabled=!($patch -or $release -or $github -or $publish)
 $versionInput.Enabled=!($patch -or $github -or $publish)
 if($github){$versionInput.Text=& $versionScript -SelectedBuild}
 $open.Text=if($release -or $publish){'Abrir Release'}elseif($patch){'Abrir parches'}else{'Abrir Portable'}
$description.Text=@('Recompila siempre y selecciona una nueva build de desarrollo.','Recompila si hay cambios pendientes; conserva la build actual si ya esta al dia.','Crea Portable desde la build seleccionada. Requiere una carpeta Portable nueva o vacia.','Actualiza el Portable local desde la build seleccionada y conserva UserData.','Crea un ZIP privado en out/updater-patches. No compila ni publica. Contiene la clave de testers.','Crea el EXE local y publica solo sus dependencias en GitHub. El EXE no se publica.','Pushes source changes to D4rkFl4sh/RBO-Rebuilt. Builds and releases stay local.','Select an existing installer from Release and publish it to D4rkFl4sh/RBO-Rebuilt.','Publica solo las dependencias del instalador seleccionado. El EXE sigue local.')[$mode.SelectedIndex] }

$run=New-Object Windows.Forms.Button;$run.Text='Ejecutar';$run.SetBounds(18,257,120,31);$form.Controls.Add($run)
$open=New-Object Windows.Forms.Button;$open.Text='Abrir Portable';$open.SetBounds(150,257,140,31);$form.Controls.Add($open)
$mode.Add_SelectedIndexChanged($describe);& $describe
$open.Add_Click({$p=if($mode.SelectedIndex -in @(5,7,8)){Join-Path $root 'Release'}elseif($mode.SelectedIndex -eq 4){Join-Path $root 'out/updater-patches'}else{Join-Path $root 'Portable'};if(Test-Path -LiteralPath $p){Start-Process explorer.exe -ArgumentList ('"'+$p+'"')}})
$history=New-Object Windows.Forms.Button;$history.Text='Build History / Rollback';$history.SetBounds(302,257,185,31);$form.Controls.Add($history)
$stopUpload=New-Object Windows.Forms.Button
$stopUpload.Text='Detener'
$stopUpload.SetBounds(499,257,110,31)
$stopUpload.Enabled=$false
$form.Controls.Add($stopUpload)
$stopUpload.Add_Click({
 if($script:worker -and $script:jobMode -in @('release','publish-dependencies') -and !$script:worker.HasExited){
  [IO.File]::WriteAllText((Join-Path $script:job 'stop.request'),'stop')
  $stopUpload.Enabled=$false
  $status.Text='Deteniendo la subida...'
 }
})
$showBuildHistory={try {
 if($script:worker){return}
 $python='C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe'
 $rows=& $python -B (Join-Path $PSScriptRoot 'prepare_build_retention.py') --list
 if($LASTEXITCODE){throw 'No se pudo validar el historial local.'}
 $rows=@($rows | ConvertFrom-Json)
 if(-not $rows.Count){throw 'No hay builds recuperables en el almacenamiento activo.'}
 $dialog=New-Object Windows.Forms.Form
 $dialog.Text='Build History / Rollback';$dialog.ClientSize=New-Object Drawing.Size(660,240)
 $dialog.StartPosition='CenterParent'
 $list=New-Object Windows.Forms.ListBox;$list.SetBounds(14,14,632,168);$dialog.Controls.Add($list)
 for($i=0;$i -lt $rows.Count;$i++){
  $active=if($rows[$i].active){'  [Active]'}else{''}
  [void]$list.Items.Add(("v{0}  ·  {1}  ·  {2}{3}" -f $rows[$i].version,$rows[$i].created,$rows[$i].id,$active))
 }
 $list.SelectedIndex=0
 $activate=New-Object Windows.Forms.Button;$activate.Text='Activate';$activate.SetBounds(14,192,115,29)
 $activate.DialogResult=[Windows.Forms.DialogResult]::OK;$dialog.Controls.Add($activate)
 try {
  $owner=if($HistoryOnly -and $HistoryOwner){$HistoryOwner}else{$form}
  if($dialog.ShowDialog($owner) -ne [Windows.Forms.DialogResult]::OK -or $list.SelectedIndex -lt 0){return}
  $row=$rows[$list.SelectedIndex]
  if($row.active){return}
  $original=if($HistoryOnly -and $HistoryGameExecutable){$HistoryGameExecutable}else{$game.Text}
  if(-not(Test-Path -LiteralPath $original -PathType Leaf)){throw 'Selecciona el rbo.exe original del juego base.'}
  $jobRoot=Join-Path $root 'out/builder-jobs';[IO.Directory]::CreateDirectory($jobRoot)|Out-Null
  $activationLease=[IO.File]::Open((Join-Path $jobRoot '.builder.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
  try{& (Join-Path $PSScriptRoot 'set_current_build.ps1') -BuildDirectory $row.build -GameExecutable $original -TestGoal start_scene -Rollback | Out-Null}
  finally{$activationLease.Dispose()}
  if(!$HistoryOnly){
   Refresh-BuilderVersions
   $versionInput.Text=$row.version
   $status.Text='Build de desarrollo activada. El Portable y UserData siguen independientes.'
  }
 }finally{$dialog.Dispose()}
}catch{
 $owner=if($HistoryOnly -and $HistoryOwner){$HistoryOwner}else{$form}
 [void][Windows.Forms.MessageBox]::Show($owner,$_.Exception.Message,'Build History / Rollback')
}}
$history.Add_Click($showBuildHistory)
if($HistoryOnly){
 try{& $showBuildHistory}finally{$form.Dispose()}
 return
}
function Get-BuilderDuration($directory,$operation) {
 $samples=@()
 foreach($folder in (Get-ChildItem -LiteralPath $directory -Directory -Filter '20*' -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 150)){
  if($folder.Name -notmatch '^([0-9]{8}-[0-9]{6})-'){continue}
  try {
   $start=[datetime]::ParseExact($Matches[1],'yyyyMMdd-HHmmss',[cultureinfo]::InvariantCulture)
   $file=Join-Path $folder.FullName 'result.json'
   if(![IO.File]::Exists($file)){continue}
   $record=[IO.File]::ReadAllText($file) | ConvertFrom-Json
   if(!$record.success -or $record.mode -ne $operation -or $record.already_current){continue}
   $seconds=([IO.File]::GetLastWriteTime($file)-$start).TotalSeconds
   if($seconds -gt 0){$samples+=$seconds}
   if($samples.Count -ge 7){break}
  } catch {continue}
 }
 if(!$samples.Count){return 0}
 $sorted=@($samples | Sort-Object)
 return $sorted[[int][math]::Floor($sorted.Count/2)]
}

function Update-BuilderProgress {
 if($script:jobMode -eq 'publish-dependencies' -or ($script:jobMode -eq 'release' -and [IO.File]::Exists((Join-Path $script:job 'upload.log')))){
  if([IO.File]::Exists((Join-Path $script:job 'stop.request'))){return}
  $file=Join-Path $script:job 'upload.log'
  if([IO.File]::Exists($file)){
   $entry=Get-Content -LiteralPath $file -Tail 1 -Encoding UTF8 -ErrorAction SilentlyContinue
   if($entry -match '^(\d+)\|([^|]+)\|(.+)$'){
    $uploaded=[int]$Matches[1]
    $stopUpload.Enabled=$uploaded -lt 99
    $progress.Value=if($script:jobMode -eq 'release'){60+[int][math]::Floor(0.4*$uploaded)}else{$uploaded}
    $progressInfo.Text='{0} %   ETA {1}' -f $progress.Value,$Matches[2]
    $status.Text=$Matches[3]
    if($progress.Value -ge 99){$stopUpload.Enabled=$false}
   }
  }
  return
 }
 $elapsed=$script:jobClock.Elapsed.TotalSeconds
 $file=Join-Path $script:job 'progress.log'
 if([IO.File]::Exists($file)){
  $entry=Get-Content -LiteralPath $file -Tail 1 -Encoding UTF8 -ErrorAction SilentlyContinue
  if($entry -match '^(\d+)\|(.+)$'){
   $nextPhase=[int]$Matches[1]
   if($nextPhase -gt $script:phasePercent -and $script:expectedSeconds -le $elapsed){
    $script:expectedSeconds=$elapsed*100/$nextPhase
   }
   $script:phasePercent=$nextPhase
   $status.Text=$Matches[2]
  }
 }
 $total=$script:expectedSeconds
 if($total -le 0 -and $script:phasePercent -gt 0){
  $script:expectedSeconds=$elapsed*100/$script:phasePercent
  $total=$script:expectedSeconds
 }
 $percent=$script:phasePercent
 $eta='Calculando...'
 if($total -gt 0){
  $limit=99
  if($script:jobMode -in @('update-dev','build')){
   $limit=if($percent -lt 5){4}elseif($percent -lt 20){19}elseif($percent -lt 30){29}elseif($percent -lt 90){89}elseif($percent -lt 97){96}else{99}
  }
  $percent=[math]::Max($percent,[int][math]::Min([double]$limit,[math]::Floor(100*$elapsed/$total)))
  $remaining=[math]::Ceiling([math]::Min($total-$elapsed,$total*(100-$percent)/100))
  if($remaining -gt 0){
   $eta='{0:00}:{1:00}' -f [math]::Floor($remaining/60),($remaining%60)
  }else{$eta='Recalculando...'}
 }
 if($script:jobMode -eq 'release'){$percent=[math]::Min(59,[int]($percent*0.6))}
 $progress.Value=[math]::Max($progress.Value,[math]::Min(99,$percent))
 $progressInfo.Text='{0} %   ETA {1}' -f $progress.Value,$eta
}

$progress=New-Object Windows.Forms.ProgressBar
$progress.SetBounds(18,300,464,18)
$form.Controls.Add($progress)
$progressInfo=New-Object Windows.Forms.Label
$progressInfo.SetBounds(488,298,184,22)
$progressInfo.TextAlign='MiddleRight'
$progressInfo.Text='0 %   ETA --:--'
$form.Controls.Add($progressInfo)
$status=New-Object Windows.Forms.Label;$status.SetBounds(18,325,654,40);$status.Text='Listo. Recompilar puede tardar varios minutos.';$form.Controls.Add($status)
$log=New-Object Windows.Forms.TextBox;$log.Multiline=$true;$log.ReadOnly=$true;$log.ScrollBars='Both';$log.WordWrap=$false;$log.SetBounds(18,370,654,220);$form.Controls.Add($log)
$script:worker=$null;$script:job=$null
$run.Add_Click({try{
 if($script:worker){return}
 $operation=@('build','update-dev','create-portable','portable','updater-patch','release','update-github','publish-release','publish-dependencies')[$mode.SelectedIndex]
 $includeGit=$false
 if($operation -in @('publish-release','publish-dependencies')){
    $picker=New-Object Windows.Forms.OpenFileDialog
    $picker.Title='Select a release installer'
    $picker.InitialDirectory=Join-Path $root 'Release'
    $picker.Filter='RBO-Rebuilt installer (RBO-Rebuilt-v*.exe)|RBO-Rebuilt-v*.exe'
    try{
     if($picker.ShowDialog($form) -ne 'OK'){return}
     $releaseInstaller=$picker.FileName
    }finally{$picker.Dispose()}
    $name=[IO.Path]::GetFileName($releaseInstaller)
    $releaseNotes=$null
    if($operation -eq 'publish-dependencies'){
     if([Windows.Forms.MessageBox]::Show($form,"Publicar solo las dependencias de $name en GitHub? El EXE permanece local.",'Publish Dependencies','YesNo','Question','Button2') -ne 'Yes'){return}
    }else{
    $notesDialog=New-Object Windows.Forms.Form
    $notesDialog.Text='Publish Release'
    $notesDialog.ClientSize=[Drawing.Size]::new(600,360)
    $notesDialog.StartPosition='CenterParent'
    $notesDialog.FormBorderStyle='FixedDialog'
    $notesDialog.MaximizeBox=$notesDialog.MinimizeBox=$false
    $heading=New-Object Windows.Forms.Label
    $heading.Text="Publish $name to D4rkFl4sh/RBO-Rebuilt"
    $heading.SetBounds(16,16,568,24)
    $hint=New-Object Windows.Forms.Label
    $hint.Text='Release notes (Markdown). Leave blank to use the development changelog.'
    $hint.SetBounds(16,48,568,22)
    $editor=New-Object Windows.Forms.TextBox
    $editor.Multiline=$true
    $editor.AcceptsReturn=$true
    $editor.ScrollBars='Vertical'
    $editor.SetBounds(16,76,568,228)
    $publish=New-Object Windows.Forms.Button
    $publish.Text='Publish Release'
    $publish.DialogResult='OK'
    $publish.SetBounds(352,320,130,27)
    $cancel=New-Object Windows.Forms.Button
    $cancel.Text='Cancel'
    $cancel.DialogResult='Cancel'
    $cancel.SetBounds(492,320,92,27)
    $notesDialog.CancelButton=$cancel
    $notesDialog.Controls.AddRange(@($heading,$hint,$editor,$publish,$cancel))
    $notesDialog.ActiveControl=$editor
    try{
     if($notesDialog.ShowDialog($form) -ne 'OK'){return}
     $releaseNotes=$editor.Text
    }finally{$notesDialog.Dispose()}
    }
 }elseif($operation -eq 'updater-patch'){

    $choice=[Windows.Forms.MessageBox]::Show($form,'Incluir Git para Portables antiguos? Elige No solo si todos tienen Updater/Git. Comparte el ZIP solo con testers.','Create Updater Patch','YesNoCancel','Question')
    if($choice -eq [Windows.Forms.DialogResult]::Cancel){return}
    $includeGit=$choice -eq [Windows.Forms.DialogResult]::Yes
 }else{
    if($operation -notin @('release','update-github') -and -not(Test-Path -LiteralPath $game.Text -PathType Leaf)){throw 'Selecciona el rbo.exe original del juego base.'}
    $productVersion = if($operation -eq 'update-github'){ & $versionScript -SelectedBuild } else { & $versionScript -VersionToValidate $versionInput.Text }
    $versionInput.Text = $productVersion
 }
 if ($operation -eq 'create-portable' -and
     (Test-Path -LiteralPath (Join-Path $root 'Portable/portable-package.json') -PathType Leaf)) {
    $mode.SelectedIndex = 3
    $status.Text = 'Ya existe un Portable. Revisa la version y pulsa Ejecutar para actualizarlo localmente.'
    return
 }
 $skipCharacters = $false
 if ($operation -eq 'create-portable') {
    $choice = [Windows.Forms.MessageBox]::Show($form,
        'Quieres copiar tus personajes de desarrollo al nuevo Portable?',
        'Exportar personajes', 'YesNoCancel', 'Question', 'Button2')
    if ($choice -eq [Windows.Forms.DialogResult]::Cancel) { return }
    $skipCharacters = $choice -eq [Windows.Forms.DialogResult]::No
 }
 $script:job=Join-Path $root ('out/builder-jobs/'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8));[IO.Directory]::CreateDirectory($script:job)|Out-Null
 $args=@('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+(Join-Path $PSScriptRoot 'builder_job.ps1')+'"'),'-Mode',$operation,'-JobDirectory',('"'+$script:job+'"'))
 if($operation -notin @('updater-patch','update-github','publish-release','publish-dependencies')){$args+=@('-ProductVersion',$productVersion)}
 if($operation -notin @('release','updater-patch','update-github','publish-release','publish-dependencies')){$args+=@('-GameExecutable',('"'+$game.Text+'"'))}
 if($operation -in @('publish-release','publish-dependencies')){
  $args+=@('-ReleaseInstaller',('"'+$releaseInstaller+'"'))
  if(![string]::IsNullOrWhiteSpace($releaseNotes)){
   [IO.File]::WriteAllText((Join-Path $script:job 'release-notes.md'),$releaseNotes,[Text.UTF8Encoding]::new($false))
  }
 }
 if($operation -eq 'update-github' -and $creditCodex.Checked){$args+='-CreditCodex'}
 if($includeGit){$args+='-IncludeGit'}
 if ($skipCharacters) { $args += '-SkipCharacterExport' }
 $script:jobMode=$operation
 $script:expectedSeconds=Get-BuilderDuration (Split-Path -Parent $script:job) $operation
 if(!$script:expectedSeconds -and $operation -in @('build','update-dev')){
  $alternate=if($operation -eq 'build'){'update-dev'}else{'build'}
  $script:expectedSeconds=Get-BuilderDuration (Split-Path -Parent $script:job) $alternate
 }
 $script:phasePercent=0
 $script:jobClock=[Diagnostics.Stopwatch]::StartNew()
 $script:worker=Start-Process -FilePath (Resolve-BuilderShell) -ArgumentList $args -WorkingDirectory $root -WindowStyle Hidden -RedirectStandardOutput (Join-Path $script:job 'output.log') -RedirectStandardError (Join-Path $script:job 'errors.log') -PassThru
 foreach($c in @($run,$mode,$game,$browse,$versionInput,$creditCodex)){$c.Enabled=$false}
 $stopUpload.Enabled=$operation -eq 'publish-dependencies'
 $progressInfo.Text='0 %   ETA --:--'
 $progress.Value=0;Update-BuilderProgress;$status.Text='Trabajando. El resultado y los registros quedaran en out/builder-jobs.';$log.Clear()
}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt Builder')|Out-Null}})
$timer=New-Object Windows.Forms.Timer;$timer.Interval=750
$timer.Add_Tick({if($script:worker){
 try{
  Update-BuilderProgress
  $lines=@();foreach($name in @('output.log','errors.log')){$p=Join-Path $script:job $name;if(Test-Path -LiteralPath $p){$lines+=Get-Content -LiteralPath $p -Tail 25 -ErrorAction SilentlyContinue}}
  $text=$lines -join "`r`n";if($log.Text -ne $text){$log.Text=$text;$log.SelectionStart=$log.TextLength;$log.ScrollToCaret()}
  if($script:worker.HasExited){
   $stopUpload.Enabled=$false
   $script:worker.Dispose();$script:worker=$null;$script:jobClock.Stop();$progressInfo.Text=('{0} %   ETA --:--' -f $progress.Value)
   foreach($c in @($run,$mode,$game,$browse,$versionInput,$creditCodex)){$c.Enabled=$true}; & $describe
   Refresh-BuilderVersions
   $result=Join-Path $script:job 'result.json'
   if((Test-Path -LiteralPath $result) -and (Get-Content -LiteralPath $result -Raw|ConvertFrom-Json).success){$progress.Value=100;$progressInfo.Text='100 %   ETA 00:00';$status.Text=if($mode.SelectedIndex -eq 5){'EXE local creado. Dependencias disponibles en GitHub. El EXE sigue local.'}elseif($mode.SelectedIndex -eq 4){'Parche privado creado en out/updater-patches. Usa Abrir parches.'}elseif($mode.SelectedIndex -eq 3){'Portable actualizado localmente.'}elseif($mode.SelectedIndex -eq 6){'Public GitHub repository updated.'}elseif($mode.SelectedIndex -eq 8){'Dependencias disponibles en GitHub. El EXE sigue local.'}elseif($mode.SelectedIndex -eq 7){'Release published to GitHub.'}else{'Terminado correctamente. El juego no se ha iniciado.'}}
   elseif([IO.File]::Exists((Join-Path $script:job 'cancelled'))){$status.Text='Subida detenida. Vuelve a ejecutar Publish Dependencies para continuar.'}
   elseif($script:jobMode -eq 'release' -and [IO.File]::Exists((Join-Path $script:job 'upload.log'))){$status.Text='EXE local creado. Reintenta la subida con Publish Dependencies.'}
   else{$status.Text='No se completo. Revisa el registro mostrado y out/builder-jobs.'}
  }
 }catch{$status.Text='No se pudo leer el registro: '+$_.Exception.Message}
}})
$form.Add_FormClosing({param($sender,$eventArgs)if($script:worker -and -not $script:worker.HasExited){$eventArgs.Cancel=$true;$status.Text='Espera a que termine la construccion antes de cerrar.'}})
$timer.Start();try{[void]$form.ShowDialog()}finally{$timer.Stop();$timer.Dispose();$form.Dispose()}
