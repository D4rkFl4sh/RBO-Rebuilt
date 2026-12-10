# Developer build UI. Construction is a separate process; never starts the game.
param([switch]$ValidateOnly)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'builder_actions.ps1')
if($ValidateOnly){
 foreach($file in @('builder_job.ps1','create_personal_build.ps1','build_initialization.ps1','build_portable.py','set_current_build.ps1')){
  if(-not(Test-Path -LiteralPath (Join-Path $PSScriptRoot $file))){throw "Falta $file"}
 }
 foreach($file in @('C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe','C:\Decompiler\Projects\tools\rbo-native\rust\cargo\bin\cargo.exe')){if(-not(Test-Path -LiteralPath $file)){throw "Falta herramienta: $file"}}
 Write-Output 'Builder dependencies validated; no build or UI started.';return
}
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$form=New-Object Windows.Forms.Form;$form.Text='RBO-Native Builder';$form.ClientSize=New-Object Drawing.Size(690,570);$form.FormBorderStyle='FixedDialog';$form.MaximizeBox=$false;$form.StartPosition='CenterScreen'
function Label($text,$x,$y){$c=New-Object Windows.Forms.Label;$c.Text=$text;$c.AutoSize=$true;$c.Location=New-Object Drawing.Point($x,$y);$form.Controls.Add($c)}
Label 'Crear builds y paquetes personales de RBO-Native' 18 17
Label 'Ejecutable original del juego base (solo lectura):' 18 50
$game=New-Object Windows.Forms.TextBox;$game.SetBounds(18,73,558,25);$game.Text='C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG\rbo.exe';$form.Controls.Add($game)
$browse=New-Object Windows.Forms.Button;$browse.Text='Buscar...';$browse.SetBounds(582,72,90,27);$form.Controls.Add($browse)
$browse.Add_Click({$d=New-Object Windows.Forms.OpenFileDialog;$d.Filter='Juego base (rbo.exe)|rbo.exe';try{if($d.ShowDialog($form) -eq 'OK'){$game.Text=$d.FileName}}finally{$d.Dispose()}})
$mode=New-Object Windows.Forms.ComboBox;$mode.DropDownStyle='DropDownList';$mode.SetBounds(18,119,654,26)
@('Recompile dev build','update dev build','Create Portable build','Update Portable build')|ForEach-Object{[void]$mode.Items.Add($_)};$mode.SelectedIndex=1;$form.Controls.Add($mode)
Label 'Builds: out/f4-startup | Portable: carpeta Portable del proyecto' 18 161
$description=New-Object Windows.Forms.Label;$description.SetBounds(18,180,654,32);$form.Controls.Add($description)
$describe={ $description.Text=@('Recompila siempre y selecciona una nueva build de desarrollo.','Recompila si hay cambios pendientes; conserva la build actual si ya esta al dia.','Crea Portable desde la build seleccionada. Requiere una carpeta Portable nueva o vacia.','Actualiza Portable desde la build seleccionada, conservando sus preferencias y partidas.')[$mode.SelectedIndex] }
$mode.Add_SelectedIndexChanged($describe);& $describe
$run=New-Object Windows.Forms.Button;$run.Text='Ejecutar';$run.SetBounds(18,213,120,31);$form.Controls.Add($run)
$open=New-Object Windows.Forms.Button;$open.Text='Abrir Portable';$open.SetBounds(150,213,140,31);$form.Controls.Add($open)
$open.Add_Click({$p=Join-Path $root 'Portable';if(Test-Path -LiteralPath $p){Start-Process explorer.exe -ArgumentList ('"'+$p+'"')}})
$progress=New-Object Windows.Forms.ProgressBar;$progress.SetBounds(18,256,654,16);$form.Controls.Add($progress)
$status=New-Object Windows.Forms.Label;$status.SetBounds(18,281,654,40);$status.Text='Listo. Recompilar puede tardar varios minutos.';$form.Controls.Add($status)
$log=New-Object Windows.Forms.TextBox;$log.Multiline=$true;$log.ReadOnly=$true;$log.ScrollBars='Both';$log.WordWrap=$false;$log.SetBounds(18,326,654,220);$form.Controls.Add($log)
$script:worker=$null;$script:job=$null
$run.Add_Click({try{
 if($script:worker){return}
 if(-not(Test-Path -LiteralPath $game.Text -PathType Leaf)){throw 'Selecciona el rbo.exe original del juego base.'}
 $script:job=Join-Path $root ('out/builder-jobs/'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[Guid]::NewGuid().ToString('N').Substring(0,8));[IO.Directory]::CreateDirectory($script:job)|Out-Null
 $operation=@('build','update-dev','create-portable','portable')[$mode.SelectedIndex]
 $args=@('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+(Join-Path $PSScriptRoot 'builder_job.ps1')+'"'),'-Mode',$operation,'-GameExecutable',('"'+$game.Text+'"'),'-JobDirectory',('"'+$script:job+'"'))
 $script:worker=Start-Process -FilePath (Resolve-BuilderShell) -ArgumentList $args -WorkingDirectory $root -WindowStyle Hidden -RedirectStandardOutput (Join-Path $script:job 'output.log') -RedirectStandardError (Join-Path $script:job 'errors.log') -PassThru
 foreach($c in @($run,$mode,$game,$browse)){$c.Enabled=$false}
 $progress.Style='Marquee';$status.Text='Trabajando. El resultado y los registros quedaran en out/builder-jobs.';$log.Clear()
}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native Builder')|Out-Null}})
$timer=New-Object Windows.Forms.Timer;$timer.Interval=750
$timer.Add_Tick({if($script:worker){
 try{
  $lines=@();foreach($name in @('output.log','errors.log')){$p=Join-Path $script:job $name;if(Test-Path -LiteralPath $p){$lines+=Get-Content -LiteralPath $p -Tail 25 -ErrorAction SilentlyContinue}}
  $text=$lines -join "`r`n";if($log.Text -ne $text){$log.Text=$text;$log.SelectionStart=$log.TextLength;$log.ScrollToCaret()}
  if($script:worker.HasExited){
   $script:worker.Dispose();$script:worker=$null;$progress.Style='Blocks';$progress.Value=0
   foreach($c in @($run,$mode,$game,$browse)){$c.Enabled=$true}
   $result=Join-Path $script:job 'result.json'
   if((Test-Path -LiteralPath $result) -and (Get-Content -LiteralPath $result -Raw|ConvertFrom-Json).success){$status.Text='Terminado correctamente. El juego no se ha iniciado.'}
   else{$status.Text='No se completo. Revisa el registro mostrado y out/builder-jobs.'}
  }
 }catch{$status.Text='No se pudo leer el registro: '+$_.Exception.Message}
}})
$form.Add_FormClosing({param($sender,$eventArgs)if($script:worker -and -not $script:worker.HasExited){$eventArgs.Cancel=$true;$status.Text='Espera a que termine la construccion antes de cerrar.'}})
$timer.Start();try{[void]$form.ShowDialog()}finally{$timer.Stop();$timer.Dispose();$form.Dispose()}
