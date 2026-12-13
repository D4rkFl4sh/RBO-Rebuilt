# GUI only runs on user's action. Development checks parse this without opening UI.
param([switch]$ValidateOnly)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies 'System.dll','System.Windows.Forms.dll','System.Drawing.dll' @'
using System;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public static class RboKeyMap {
 [DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint code,uint mode);
}
// Local modal keyboard capture only; no global hooks or game input injection.
public sealed class RboCapturedKey {
 public string Key; public int Scan;
 public RboCapturedKey(string key,int scan){Key=key;Scan=scan;}
}
public sealed class RboKeyCapture : Form, IMessageFilter {
 public RboCapturedKey Binding;
 public bool TimedOut;
 readonly Stopwatch clock=new Stopwatch();
 readonly Timer timer=new Timer();
 readonly Label prompt=new Label();
 readonly bool[] held=new bool[256];
 bool filtering;
 [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
 public static int RemainingMilliseconds(long elapsed){return (int)Math.Max(0,5000-elapsed);}
 // WM_KEYDOWN scan + E0 bit identify physical arrows separately from numpad.
 public static RboCapturedKey Decode(int vk,int scan,bool extended){
  int code=scan|(extended?128:0);
  if(vk==0x90)code=0x45; // NumLock has an extended Windows message, not DIK E0.
  if(vk==0x13)code=0xc5; // Pause uses the E1 sequence.
  if(vk==0x2c)code=0xb7; // PrintScreen/SysRq.
  if(scan==0||code<1||code>255)return null;
  string key=((Keys)vk).ToString();
  if(vk==0x10)key=scan==0x36?"RShiftKey":"LShiftKey";
  if(vk==0x11)key=extended?"RControlKey":"LControlKey";
  if(vk==0x12)key=extended?"RMenu":"LMenu";
  if(vk==0x0d&&extended)key="NumPadEnter";
  return new RboCapturedKey(key,code);
 }
 public RboKeyCapture(string action){
  Text="Asignar: "+action;ClientSize=new Size(360,115);
  FormBorderStyle=FormBorderStyle.FixedDialog;MaximizeBox=false;MinimizeBox=false;
  StartPosition=FormStartPosition.CenterParent;ShowInTaskbar=false;
  prompt.SetBounds(16,14,330,48);prompt.Text="Presiona una tecla (5 s).";Controls.Add(prompt);
  Button cancel=new Button();cancel.Text="Cancelar";cancel.SetBounds(125,75,110,27);
  cancel.DialogResult=DialogResult.Cancel;Controls.Add(cancel);
  timer.Interval=50;
  timer.Tick+=delegate{
   int left=RemainingMilliseconds(clock.ElapsedMilliseconds);
   if(left==0){TimedOut=true;DialogResult=DialogResult.Cancel;Close();}
   else prompt.Text="Presiona una tecla ("+Math.Ceiling(left/1000.0)+" s).\nSin pulsar: conserva la asignacion anterior.";
  };
 }
 protected override void OnShown(EventArgs e){
  base.OnShown(e);
  // A key held while opening the dialog cannot become an accidental binding.
  for(int i=1;i<256;i++)held[i]=(GetAsyncKeyState(i)&0x8000)!=0;
  Application.AddMessageFilter(this);filtering=true;clock.Start();timer.Start();
 }
 public bool PreFilterMessage(ref Message message){
  if(Form.ActiveForm!=this||!ContainsFocus)return false;
  bool down=message.Msg==0x100||message.Msg==0x104;
  bool up=message.Msg==0x101||message.Msg==0x105;
  if(!down&&!up)return false;
  int vk=(int)(message.WParam.ToInt64()&255);
  if(up){held[vk]=false;return true;}
  if(RemainingMilliseconds(clock.ElapsedMilliseconds)==0){TimedOut=true;DialogResult=DialogResult.Cancel;Close();return true;}
  if(held[vk])return true;
  long bits=message.LParam.ToInt64();
  RboCapturedKey key=Decode(vk,(int)((bits>>16)&255),(bits&(1L<<24))!=0);
  if(key!=null){Binding=key;DialogResult=DialogResult.OK;Close();}
  return true; // Capture Tab/Enter/Escape instead of navigating/starting the launcher.
 }
 protected override void Dispose(bool disposing){
  if(disposing){timer.Stop();timer.Dispose();if(filtering){Application.RemoveMessageFilter(this);filtering=false;}}
  base.Dispose(disposing);
 }
}
'@
function Get-VolumePercent($Value) {
 if($null -eq $Value){return 100}
 [int]$number=0
 if(-not [int]::TryParse([string]$Value,[ref]$number) -or $number -lt 0 -or $number -gt 100){throw 'El volumen debe ser un entero entre 0 y 100.'}
 return $number
}
function Get-BooleanPreference($Value) {
 if($null -eq $Value){return $false}
 if($Value -isnot [bool]){throw 'La preferencia debe ser verdadero o falso.'}
 return $Value
}
function Get-PauseOnFocusLoss($Value) {
 if($null -eq $Value){return $false}
 if($Value -isnot [bool]){throw 'Pausar al perder el foco debe ser verdadero o falso.'}
 return $Value
}
function Get-GraphicsApi($Value) {
 if($null -eq $Value){return 'vulkan'}
 if($Value -notin @('vulkan','d3d9','d3d11')){throw 'API grafica no compatible.'}
 return [string]$Value
}
function Get-LogEnabled($Value) {
 if($null -eq $Value){return $true}
 if($Value -isnot [bool]){throw 'Guardar logs debe ser verdadero o falso.'}
 return $Value
}
if($ValidateOnly){
 # A damaged file prefix can parse successfully but hide the parameter block.
 $runnerPath=Join-Path $PSScriptRoot 'run_current_test.ps1'
 $runnerAst=[scriptblock]::Create([IO.File]::ReadAllText($runnerPath)).Ast
 if(!$runnerAst.ParamBlock -or $runnerAst.ParamBlock.Parameters.Name.VariablePath.UserPath -notcontains 'SettingsFile'){
  throw 'El script de inicio no reconoce SettingsFile. Revisa la codificacion del archivo.'
 }
 foreach($case in @(@(0x25,0x4b,$true,203),@(0x64,0x4b,$false,75),@(0x26,0x48,$true,200),@(0x68,0x48,$false,72),@(0x27,0x4d,$true,205),@(0x28,0x50,$true,208),@(0x0d,0x1c,$true,156),@(0x0d,0x1c,$false,28),@(0x90,0x45,$true,69),@(0x13,0x45,$false,197),@(0x10,0x36,$false,54))){
  if([RboKeyCapture]::Decode($case[0],$case[1],$case[2]).Scan -ne $case[3]){throw 'Captura de scan incorrecta.'}
 }
 foreach($case in @(@(0,5000),@(4999,1),@(5000,0),@(5001,0))){if([RboKeyCapture]::RemainingMilliseconds($case[0]) -ne $case[1]){throw 'Limite de captura incorrecto.'}}
 foreach($pair in @(@('W',17),@('S',31),@('A',30),@('D',32),@('NumPad4',75),@('NumPad5',76),@('NumPad6',77),@('NumPad1',79))){
  $vk=[uint32][Enum]::Parse([Windows.Forms.Keys],$pair[0]);$scan=[RboKeyMap]::MapVirtualKeyW($vk,4)
  if($scan -ne $pair[1]){throw ('Mapeo inesperado: '+$pair[0])}
 }
 foreach($value in @(0,1,50,100)){if((Get-VolumePercent $value) -ne $value){throw 'Volumen inesperado.'}}
 if((Get-VolumePercent $null) -ne 100){throw 'Volumen inicial inesperado.'}
 foreach($value in @(-1,101,'abc','1.5')){$rejected=$false;try{$null=Get-VolumePercent $value}catch{$rejected=$true};if(-not $rejected){throw 'Volumen invalido aceptado.'}}
 if((Get-BooleanPreference $null) -or (Get-BooleanPreference $false) -or -not (Get-BooleanPreference $true)){throw 'Preferencia booleana inesperada.'}
 foreach($value in @(0,1,'true','false')){$rejected=$false;try{$null=Get-BooleanPreference $value}catch{$rejected=$true};if(-not $rejected){throw 'Preferencia booleana invalida aceptada.'}}
 if((Get-PauseOnFocusLoss $null) -or (Get-PauseOnFocusLoss $false) -or -not (Get-PauseOnFocusLoss $true)){throw 'Configuracion de pausa inesperada.'}
 foreach($value in @(0,1,'true','false')){$rejected=$false;try{$null=Get-PauseOnFocusLoss $value}catch{$rejected=$true};if(-not $rejected){throw 'Configuracion de pausa invalida aceptada.'}}
 if((Get-GraphicsApi $null) -ne 'vulkan' -or (Get-GraphicsApi 'd3d9') -ne 'd3d9' -or (Get-GraphicsApi 'd3d11') -ne 'd3d11'){throw 'API inesperada.'}
 if(-not(Get-LogEnabled $null) -or (Get-LogEnabled $false) -or -not(Get-LogEnabled $true)){throw 'Logs inesperados.'}
 foreach($value in @('opengl','dx11',0)){$rejected=$false;try{$null=Get-GraphicsApi $value}catch{$rejected=$true};if(-not $rejected){throw 'API invalida aceptada.'}}
 foreach($value in @('true','false',0,1)){$rejected=$false;try{$null=Get-LogEnabled $value}catch{$rejected=$true};if(-not $rejected){throw 'Logs invalidos aceptados.'}}
 Write-Output 'Key mapping and volume validated; boolean preferences validated without forms, player or game.';return
}
$root=Split-Path -Parent $PSScriptRoot
$store=Join-Path $root 'out/launcher'
New-Item -ItemType Directory -Path $store -Force | Out-Null
$settingsFile=Join-Path $store 'settings.json'
$prefs=$null
$preferencesRecovered=$false
if(Test-Path -LiteralPath $settingsFile){
 try{
  $prefs=Get-Content -LiteralPath $settingsFile -Raw -Encoding UTF8|ConvertFrom-Json -ErrorAction Stop
  if($prefs -isnot [pscustomobject]){throw 'Configuracion invalida.'}
 }catch{
  Copy-Item -LiteralPath $settingsFile -Destination ($settingsFile+'.invalid-'+[Guid]::NewGuid().ToString('N')) -ErrorAction Stop
  $prefs=$null
  $preferencesRecovered=$true
 }
}
[Windows.Forms.Application]::EnableVisualStyles()
$form=New-Object Windows.Forms.Form
function Get-LauncherBuildVersion {
    & (Join-Path $PSScriptRoot 'project_version.ps1') -SelectedBuild
}
function Refresh-LauncherVersion {
    $version = Get-LauncherBuildVersion
    $form.Text = "RBO-Native v$version"
    $buildLabel.Text = "RBO-Native v$version"
}
$form.ClientSize=New-Object Drawing.Size(440,720)
$form.FormBorderStyle='FixedDialog';$form.MaximizeBox=$false;$form.StartPosition='CenterScreen'
function LabelAt($text,$x,$y){$a=New-Object Windows.Forms.Label;$a.Text=$text;$a.Location=New-Object Drawing.Point($x,$y);$a.AutoSize=$true;$form.Controls.Add($a)}
$buildLabel = New-Object Windows.Forms.Label
$buildLabel.SetBounds(20,18,265,24)
$form.Controls.Add($buildLabel)
Refresh-LauncherVersion
$form.Add_Activated({
    try { Refresh-LauncherVersion } catch { $buildLabel.Text='Version no disponible' }
})
LabelAt 'Resolucion' 20 56
$resolution=New-Object Windows.Forms.ComboBox
$resolution.Location=New-Object Drawing.Point(230,52);$resolution.Width=180;$resolution.DropDownStyle='DropDownList'
@('640x480','800x600','1024x768','1280x720','1280x960','1440x1080','1600x900','1920x1080','2560x1440','3840x2160')|ForEach-Object{[void]$resolution.Items.Add($_)}
$resolution.SelectedItem=if($prefs -and $prefs.resolution){$prefs.resolution}else{'1024x768'}
if($resolution.SelectedIndex -lt 0){$resolution.SelectedItem='1024x768'}
$form.Controls.Add($resolution)
$nativeWide=New-Object Windows.Forms.CheckBox;$nativeWide.Text='16:9 nativo (experimental)';$nativeWide.Location=New-Object Drawing.Point(20,86);$nativeWide.AutoSize=$true;$nativeWide.Checked=if($prefs -and $null -ne $prefs.native_widescreen){Get-BooleanPreference $prefs.native_widescreen}else{$true};$form.Controls.Add($nativeWide)
LabelAt 'Modo de ventana' 20 122
$windowMode=New-Object Windows.Forms.ComboBox;$windowMode.Location=New-Object Drawing.Point(230,118);$windowMode.Width=180;$windowMode.DropDownStyle='DropDownList';@('Windowed','Fullscreen','Borderless Windowed')|ForEach-Object{[void]$windowMode.Items.Add($_)}
$modeNames=@('windowed','fullscreen','borderless');$windowMode.SelectedIndex=0;if($prefs -and $prefs.window_mode){$index=[Array]::IndexOf($modeNames,[string]$prefs.window_mode);if($index -ge 0){$windowMode.SelectedIndex=$index}};$form.Controls.Add($windowMode)
$refreshResolutions={
 $old=[string]$resolution.SelectedItem;$resolution.Items.Clear()
 foreach($value in @('640x480','800x600','1024x768','1280x720','1280x960','1440x1080','1600x900','1920x1080','2560x1440','3840x2160')){$parts=$value.Split('x');if(-not $nativeWide.Checked -or [int]$parts[0]*9 -eq [int]$parts[1]*16){[void]$resolution.Items.Add($value)}}
 $resolution.SelectedItem=$old;if($resolution.SelectedIndex -lt 0){$resolution.SelectedIndex=0}
}
$nativeWide.Add_CheckedChanged($refreshResolutions);& $refreshResolutions
LabelAt '16:9 amplia el encuadre; conserva los recursos originales.' 20 157
LabelAt 'Controles del jugador1' 20 198
$actions=@('up','down','left','right','weak','strong','guard','special')
$captions=@('Arriba','Abajo','Izquierda','Derecha','Weak Attack','Strong Attack','Guard','Focus')
$defaults=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'default_player1_controls.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$boxes=@{}
for($i=0;$i -lt 8;$i++){
 LabelAt $captions[$i] 20 (232+$i*29)
 $b=New-Object Windows.Forms.Button;$b.Location=New-Object Drawing.Point(230,(228+$i*29));$b.Size=New-Object Drawing.Size(180,27)
 $binding=$defaults.($actions[$i]);$key=$binding.key;$scan=[int]$binding.scan
 if($prefs -and $prefs.controls -and $prefs.controls.($actions[$i])){
  $prior=$prefs.controls.($actions[$i])
  if($prior.key -is [string] -and ($prior.scan -is [int] -or $prior.scan -is [long]) -and $prior.scan -ge 1 -and $prior.scan -le 255){$key=$prior.key;$scan=[int]$prior.scan}
  else{if(-not $preferencesRecovered){Copy-Item -LiteralPath $settingsFile -Destination ($settingsFile+'.invalid-'+[Guid]::NewGuid().ToString('N'));$preferencesRecovered=$true}}
 }
 $b.Text=$key;$b.Tag=[pscustomobject]@{key=$key;scan=$scan};$b.AccessibleName=$captions[$i]
 $b.Add_Click({param($sender,$eventArgs)
  $dialog=New-Object RboKeyCapture($sender.AccessibleName)
  try{
   if($dialog.ShowDialog($form) -eq [Windows.Forms.DialogResult]::OK){$sender.Tag=[pscustomobject]@{key=$dialog.Binding.Key;scan=$dialog.Binding.Scan};$sender.Text=$dialog.Binding.Key;$status.Text='Tecla capturada. Pulsa Guardar o Iniciar.'}
   elseif($dialog.TimedOut){$status.Text='Tiempo agotado (5 s). Se conserva la tecla anterior.'}
   else{$status.Text='Captura cancelada. Se conserva la tecla anterior.'}
  }finally{$dialog.Dispose()}
 })
 $boxes[$actions[$i]]=$b;$form.Controls.Add($b)
}
$resetControls=New-Object Windows.Forms.Button;$resetControls.Text='Restore Defaults (P1)';$resetControls.SetBounds(230,203,180,24)
$resetControls.Add_Click({
 foreach($action in $actions){
  $binding=$defaults.$action
  $boxes[$action].Tag=[pscustomobject]@{key=$binding.key;scan=[int]$binding.scan}
  $boxes[$action].Text=$binding.key
 }
 $status.Text='Controles de Player 1 restaurados. Pulsa Guardar o Iniciar.'
})
$form.Controls.Add($resetControls)
LabelAt 'Volumen general (%)'  20 472
$volume=New-Object Windows.Forms.NumericUpDown;$volume.Location=New-Object Drawing.Point(230,468);$volume.Width=180;$volume.Minimum=0;$volume.Maximum=100;$volume.Value=Get-VolumePercent $(if($prefs){$prefs.volume_percent}else{$null});$form.Controls.Add($volume)
$keepAspect=New-Object Windows.Forms.CheckBox;$keepAspect.Text='Keep Aspect Ratio';$keepAspect.Location=New-Object Drawing.Point(20,502);$keepAspect.AutoSize=$true
$keepAspect.Checked=if($prefs -and $null -ne $prefs.keep_aspect_ratio){Get-BooleanPreference $prefs.keep_aspect_ratio}else{$true}
$form.Controls.Add($keepAspect)
$pauseFocus=New-Object Windows.Forms.CheckBox;$pauseFocus.Text='Pausar al perder el foco (Pause on focus loss)';$pauseFocus.Location=New-Object Drawing.Point(20,528);$pauseFocus.AutoSize=$true;$pauseFocus.Checked=Get-PauseOnFocusLoss $(if($prefs){$prefs.pause_on_focus_loss}else{$null});$form.Controls.Add($pauseFocus)
LabelAt 'API grafica' 20 564
$graphicsApi=New-Object Windows.Forms.ComboBox;$graphicsApi.Location=New-Object Drawing.Point(230,560);$graphicsApi.Width=180;$graphicsApi.DropDownStyle='DropDownList';@('Vulkan','Direct3D 9 (experimental)','Direct3D 11')|ForEach-Object{[void]$graphicsApi.Items.Add($_)}
$apiNames=@('vulkan','d3d9','d3d11');$graphicsApi.SelectedIndex=[Array]::IndexOf($apiNames,(Get-GraphicsApi $(if($prefs){$prefs.graphics_api}else{$null})));$form.Controls.Add($graphicsApi)
$logs=New-Object Windows.Forms.CheckBox;$logs.Text='Guardar logs de diagnostico';$logs.Location=New-Object Drawing.Point(20,594);$logs.AutoSize=$true;$logs.Checked=Get-LogEnabled $(if($prefs){$prefs.enable_logs}else{$null});$form.Controls.Add($logs)
$refreshApi={if($graphicsApi.SelectedIndex -eq 1){$nativeWide.Checked=$false;$windowMode.SelectedIndex=0;$nativeWide.Enabled=$false;$windowMode.Enabled=$false}else{$nativeWide.Enabled=$true;$windowMode.Enabled=$true}}
$graphicsApi.Add_SelectedIndexChanged($refreshApi);& $refreshApi
function SavePreferences {
 $controls=@{}
 foreach($action in $actions){
  $key=[string]$boxes[$action].Tag.key
  $scan=[int]$boxes[$action].Tag.scan
  if($scan -lt 1 -or $scan -gt 255){throw ('Tecla no compatible: '+$key)}
  $controls[$action]=@{key=$key;scan=$scan}
 }
 $value=@{resolution=[string]$resolution.SelectedItem;controls=$controls;volume_percent=[int]$volume.Value;keep_aspect_ratio=[bool]$keepAspect.Checked;native_widescreen=[bool]$nativeWide.Checked;window_mode=$modeNames[$windowMode.SelectedIndex];pause_on_focus_loss=[bool]$pauseFocus.Checked;graphics_api=$apiNames[$graphicsApi.SelectedIndex];enable_logs=[bool]$logs.Checked}
 # Preserve independent fields that this version of the launcher does not edit.
 if($prefs){
  foreach($property in $prefs.PSObject.Properties){
   if($property.Name -ne 'show_fps' -and -not $value.ContainsKey($property.Name)){
    $value[$property.Name]=$property.Value
   }
  }
 }
 $temporary=$settingsFile+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
 try{
  [IO.File]::WriteAllText($temporary,($value|ConvertTo-Json -Depth 12),[Text.UTF8Encoding]::new($false))
  if([IO.File]::Exists($settingsFile)){[IO.File]::Replace($temporary,$settingsFile,[NullString]::Value)}
  else{[IO.File]::Move($temporary,$settingsFile)}
 }finally{if([IO.File]::Exists($temporary)){[IO.File]::Delete($temporary)}}
}
$status=New-Object Windows.Forms.Label;$status.Location=New-Object Drawing.Point(20,626);$status.Size=New-Object Drawing.Size(400,34);$status.Text='D3D9: modo anterior Windowed/4:3. Logs activados para pruebas.';if($preferencesRecovered){$status.Text='Se guardo una copia de la configuracion invalida.'};$form.Controls.Add($status)
$save=New-Object Windows.Forms.Button;$save.Text='Guardar';$save.Location=New-Object Drawing.Point(20,674);$form.Controls.Add($save)
$save.Add_Click({try{SavePreferences;$status.Text='Preferencias guardadas.'}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native')|Out-Null}})
$start=New-Object Windows.Forms.Button;$start.Text='Iniciar';$start.Location=New-Object Drawing.Point(118,674);$form.Controls.Add($start)
$results=New-Object Windows.Forms.Button;$results.Text='Resultados';$results.Location=New-Object Drawing.Point(216,674);$results.Width=100;$form.Controls.Add($results)
$results.Add_Click({if(-not $logs.Checked){$status.Text='Los logs estan desactivados.';return};$p=Join-Path $store 'last-result.path';if(Test-Path -LiteralPath $p){Start-Process explorer.exe -ArgumentList ('"'+[IO.File]::ReadAllText($p)+'"')}else{$status.Text='Todavia no hay una prueba terminada.'}})
$updatePolicy=Join-Path $store 'update-policy.json'
$updateTool=Join-Path $store 'rbo-update.exe'
$updateKey=Join-Path $store 'update-public.blob'
if((Test-Path -LiteralPath $updatePolicy -PathType Leaf) -and (Test-Path -LiteralPath $updateTool -PathType Leaf) -and (Test-Path -LiteralPath $updateKey -PathType Leaf)){
 $update=New-Object Windows.Forms.Button
 $update.Text='Verificar update';$update.SetBounds(300,12,124,26);$form.Controls.Add($update)
 $update.Add_Click({
  try {
   $policy=Get-Content -LiteralPath $updatePolicy -Raw -Encoding UTF8 | ConvertFrom-Json
   if($policy.source -isnot [string] -or -not (Test-Path -LiteralPath $policy.source -PathType Container)){throw 'Falta la carpeta local de actualizacion.'}
   $stage=Join-Path $store 'staged-updates'
   $null=New-Item -ItemType Directory -Path $stage -Force
   $result=& $updateTool stage $policy.source $stage $updateKey ([string]$policy.installed_sequence) ([string]$policy.launcher_version) 2>&1
   if($LASTEXITCODE -ne 0){throw ($result -join [Environment]::NewLine)}
   $status.Text='Actualizacion local verificada. La build activa sigue disponible.'
  }catch{[void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native')}
 })
}
$manage=New-Object Windows.Forms.Button
$manage.SetBounds(326,674,104,26)
$manage.Text='Builds'
$manageScript=Join-Path $PSScriptRoot 'rbo_builder.ps1'
$form.Controls.Add($manage)
$manage.Add_Click({
 try{
  if($script:process){throw 'Espera a que termine el juego.'}
  & $manageScript
  Refresh-LauncherVersion
 }catch{[void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native')}
})
$script:process=$null
$start.Add_Click({try{
 if($script:process -and -not $script:process.HasExited){$status.Text='La prueba sigue abierta.';return}
 $api = $apiNames[$graphicsApi.SelectedIndex]
 $systemFolder = if ([Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    Join-Path $env:WINDIR 'Sysnative'
 } else { Join-Path $env:WINDIR 'System32' }
 $required = switch ($api) {
    'vulkan' { 'vulkan-1.dll' }
    'd3d9' { 'd3d9.dll' }
    'd3d11' { 'd3d11.dll'; 'dxgi.dll' }
 }
 $missing = @($required | Where-Object {
    -not (Test-Path -LiteralPath (Join-Path $systemFolder $_) -PathType Leaf)
 })
 if ($missing.Count) {
    $status.Text = 'Faltan dependencias para la API seleccionada.'
    $advice = if ($api -eq 'vulkan') {
        'Instala o actualiza el controlador oficial de tu GPU compatible con Vulkan.'
    } else {
        'Usa Windows Update para actualizar los componentes de Direct3D del sistema.'
    }
    $warning = New-Object Windows.Forms.Form
    try {
        $warning.Text = 'Dependencias graficas'
        $warning.ClientSize = New-Object Drawing.Size(435,145)
        $warning.FormBorderStyle = 'FixedDialog'
        $warning.MaximizeBox = $false
        $warning.MinimizeBox = $false
        $warning.StartPosition = 'CenterParent'
        $message = New-Object Windows.Forms.Label
        $message.SetBounds(14,14,405,78)
        $message.Text = "Faltan $($missing -join ', ')." + [Environment]::NewLine + $advice
        $download = New-Object Windows.Forms.Button
        $download.Text = ('Descargar aqu' + [char]0x00ed)
        $download.SetBounds(14,101,150,30)
        $download.Add_Click({
            try {
                Start-Process 'https://support.microsoft.com/en-au/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers'
            } catch { [void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native') }
        })
        $close = New-Object Windows.Forms.Button
        $close.Text = 'Cerrar'
        $close.SetBounds(310,101,109,30)
        $close.DialogResult = [Windows.Forms.DialogResult]::Cancel
        $warning.CancelButton = $close
        $warning.Controls.AddRange(@($message,$download,$close))
        [void]$warning.ShowDialog($form)
    } finally { $warning.Dispose() }
    return
 }
 SavePreferences
 $runner=Join-Path $PSScriptRoot 'run_current_test.ps1'
 $script:process=Start-Process -FilePath "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$runner+'"'),'-SettingsFile',('"'+$settingsFile+'"')) -WindowStyle Hidden -PassThru
 $start.Enabled=$false;$save.Enabled=$false;$manage.Enabled=$false;$status.Text='Prueba abierta. Espera al juego; al terminar podras ver los resultados.'
}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Native')|Out-Null}})
$timer=New-Object Windows.Forms.Timer;$timer.Interval=500
$timer.Add_Tick({if($script:process -and $script:process.HasExited){$code=$script:process.ExitCode;$script:process.Dispose();$script:process=$null;$start.Enabled=$true;$save.Enabled=$true;$manage.Enabled=$true;$status.Text=if($code -eq 0){'Juego cerrado normalmente.'}else{"Cierre inesperado o error de ejecucion (codigo $code). Revisa Resultados." }}})
$timer.Start()
try{[void]$form.ShowDialog()}finally{$timer.Stop();$timer.Dispose();$form.Dispose()}
