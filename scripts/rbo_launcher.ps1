# GUI only runs on user's action. Development checks parse this without opening UI.
param([switch]$ValidateOnly,[switch]$ValidateLayout)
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
public sealed class RboDashboardForm : Form {
 public void UseMonitorWorkArea() { MaximizedBounds=Screen.FromControl(this).WorkingArea; }
 protected override CreateParams CreateParams {
  get { var parameters = base.CreateParams; parameters.Style |= 0x00040000; return parameters; }
 }
}
public static class RboWindowChrome {
 [DllImport("shell32.dll", CharSet=CharSet.Unicode)]
 public static extern int SetCurrentProcessExplicitAppUserModelID(string appId);
 [DllImport("user32.dll")] static extern bool ReleaseCapture();
 [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd,uint msg,IntPtr wParam,IntPtr lParam);
 public static void BeginDrag(Form form){
  ReleaseCapture();
  SendMessageW(form.Handle,0x00A1,new IntPtr(2),IntPtr.Zero);
 }
}
// The Windows common item dialog also supports folder selection, using the
// same Explorer-style interface as the original executable picker.
public static class RboFolderPicker {
 [ComImport, Guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7")]
 class FileOpenDialog {}
 [ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
 interface IFileDialog {
  [PreserveSig] int Show(IntPtr owner);
  void SetFileTypes(uint count, IntPtr types);
  void SetFileTypeIndex(uint index);
  void GetFileTypeIndex(out uint index);
  void Advise(IntPtr events, out uint cookie);
  void Unadvise(uint cookie);
  void SetOptions(uint options);
  void GetOptions(out uint options);
  void SetDefaultFolder(IShellItem folder);
  void SetFolder(IShellItem folder);
  void GetFolder(out IShellItem folder);
  void GetCurrentSelection(out IShellItem item);
  void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string name);
  void GetFileName(out IntPtr name);
  void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
  void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
  void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
  void GetResult(out IShellItem item);
 }
 [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
 interface IShellItem {
  void BindToHandler(IntPtr ctx, ref Guid handler, ref Guid iid, out IntPtr result);
  void GetParent(out IShellItem parent);
  void GetDisplayName(uint type, out IntPtr name);
 }
 [DllImport("shell32.dll", CharSet=CharSet.Unicode, PreserveSig=true)]
 static extern int SHCreateItemFromParsingName(string path, IntPtr ctx, ref Guid iid,
  [MarshalAs(UnmanagedType.Interface)] out IShellItem item);
 public static string Select(IntPtr owner, string initial, string title) {
  IFileDialog dialog=(IFileDialog)new FileOpenDialog();
  IShellItem folder=null, result=null;
  try {
   uint options; dialog.GetOptions(out options);
   dialog.SetOptions(options | 0x20u | 0x40u | 0x800u);
   dialog.SetTitle(title);
   if(!String.IsNullOrEmpty(initial)) {
    Guid iid=typeof(IShellItem).GUID;
    if(SHCreateItemFromParsingName(initial,IntPtr.Zero,ref iid,out folder)==0)
     dialog.SetFolder(folder);
   }
   int hr=dialog.Show(owner);
   if(hr==unchecked((int)0x800704C7)) return null;
   Marshal.ThrowExceptionForHR(hr);
   dialog.GetResult(out result);
   IntPtr name; result.GetDisplayName(0x80058000u,out name);
   try { return Marshal.PtrToStringUni(name); }
   finally { Marshal.FreeCoTaskMem(name); }
  } finally {
   if(result!=null) Marshal.ReleaseComObject(result);
   if(folder!=null) Marshal.ReleaseComObject(folder);
   Marshal.ReleaseComObject(dialog);
  }
 }
}
public sealed class RboCapturedKey {
 public string Key; public int Scan;
 public string Pad;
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
 // Windows joystick slots 0..15, XInput slots 16..19.
 [DllImport("winmm.dll")] static extern uint joyGetPosEx(uint id,[In,Out] uint[] state);
 [DllImport("xinput1_4.dll")] static extern uint XInputGetState(uint id,[Out] byte[] state);
 static bool xinput=true;
 readonly ulong[] previous=new ulong[20];
 static ulong Poll(int slot){
  ulong bits=0;
  if(slot>=16){
   if(!xinput)return 0;
   byte[] x=new byte[16];
   try{if(XInputGetState((uint)(slot-16),x)!=0)return 0;}
   catch(DllNotFoundException){xinput=false;return 0;}
   bits=BitConverter.ToUInt16(x,4);
   if(x[6]>100)bits|=1UL<<16;
   if(x[7]>100)bits|=1UL<<17;
   for(int i=0;i<4;i++){
    int v=BitConverter.ToInt16(x,8+i*2);
    if(Math.Abs(v)>18000)bits|=1UL<<(32+i*2+(v>0?1:0));
   }
  }else{
   uint[] j=new uint[13];j[0]=52;j[1]=255;
   if(joyGetPosEx((uint)slot,j)!=0)return 0;
   bits=j[8];
   for(int i=0;i<6;i++){
    uint v=j[2+i];
    if(v<14768||v>50768)bits|=1UL<<(32+i*2+(v>32768?1:0));
   }
   if(j[10]<36000){
    int d=(int)((j[10]+2250)/4500)%8;
    bits|=1UL<<(44+d/2);
    if(d%2!=0)bits|=1UL<<(44+(d/2+1)%4);
   }
  }
  return bits;
 }
 bool ReadPad(bool prime){
  for(int i=0;i<20;i++){
   int slot=(16+i)%20;
   ulong now=Poll(slot),pressed=now & ~previous[slot];previous[slot]=now;
   if(prime||pressed==0)continue;
   int bit=0;while((pressed & (1UL<<bit))==0)bit++;
   string name=bit<32?"B"+(bit+1):bit<44?"A"+((bit-32)/2+1)+(bit%2==0?"-":"+"):new string[]{"Up","Right","Down","Left"}[bit-44];
   Binding=new RboCapturedKey((slot>=16?"X"+(slot-15):"J"+(slot+1))+" "+name,0);
   Binding.Pad=slot+":"+bit;
   return true;
  }
  return false;
 }
 public RboKeyCapture(string action){
  Text="Assign: "+action;ClientSize=new Size(360,115);
  FormBorderStyle=FormBorderStyle.FixedDialog;MaximizeBox=false;MinimizeBox=false;
  StartPosition=FormStartPosition.CenterParent;ShowInTaskbar=false;
  prompt.SetBounds(16,14,330,48);prompt.Text="Press a key or controller button (5 seconds).";Controls.Add(prompt);
  Button cancel=new Button();cancel.Text="Cancel";cancel.SetBounds(125,75,110,27);
  cancel.DialogResult=DialogResult.Cancel;Controls.Add(cancel);
  timer.Interval=50;
  timer.Tick+=delegate{
   int left=RemainingMilliseconds(clock.ElapsedMilliseconds);
   if(left==0){TimedOut=true;DialogResult=DialogResult.Cancel;Close();}
   else if(Form.ActiveForm==this && ReadPad(false)){DialogResult=DialogResult.OK;Close();}
   else prompt.Text="Press a key or controller button ("+Math.Ceiling(left/1000.0)+" s).\nThe current binding stays if you do not press a key.";
  };
 }
 protected override void OnShown(EventArgs e){
  base.OnShown(e);
  // A key held while opening the dialog cannot become an accidental binding.
  for(int i=1;i<256;i++)held[i]=(GetAsyncKeyState(i)&0x8000)!=0;
  ReadPad(true);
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
 if($Value -notin @('vulkan','d3d9','d3d11','opengl')){throw 'Graphics API no compatible.'}
 return [string]$Value
}
function Get-LogEnabled($Value) {
 if($null -eq $Value){return $true}
 if($Value -isnot [bool]){throw 'Save logs debe ser verdadero o falso.'}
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
 if((Get-PauseOnFocusLoss $null) -or (Get-PauseOnFocusLoss $false) -or -not (Get-PauseOnFocusLoss $true)){throw 'Settings de pausa inesperada.'}
 foreach($value in @(0,1,'true','false')){$rejected=$false;try{$null=Get-PauseOnFocusLoss $value}catch{$rejected=$true};if(-not $rejected){throw 'Settings de pausa invalida aceptada.'}}
 if((Get-GraphicsApi $null) -ne 'vulkan' -or (Get-GraphicsApi 'd3d9') -ne 'd3d9' -or (Get-GraphicsApi 'd3d11') -ne 'd3d11'){throw 'API inesperada.'}
 if(-not(Get-LogEnabled $null) -or (Get-LogEnabled $false) -or -not(Get-LogEnabled $true)){throw 'Logs inesperados.'}
 foreach($value in @('dx11',0)){$rejected=$false;try{$null=Get-GraphicsApi $value}catch{$rejected=$true};if(-not $rejected){throw 'API invalida aceptada.'}}
 foreach($value in @('true','false',0,1)){$rejected=$false;try{$null=Get-LogEnabled $value}catch{$rejected=$true};if(-not $rejected){throw 'Logs invalidos aceptados.'}}
 Write-Output 'Key mapping and volume validated; boolean preferences validated without forms, player or game.';return
}
$root=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'product_version_order.ps1')
$store=Join-Path $root 'out/launcher'
$installedGame=@{root=$null;version=$null}
$setupUpdateTarget=if($env:RBO_STANDALONE_SETUP -eq '1'){$env:RBO_UPDATE_TARGET}
$findSetupInstallation={
 param([string]$path,[string]$sourceHash)
 if(!$path){return}
 $manifestPath=Join-Path $path 'portable-package.json'
 if(!(Test-Path -LiteralPath $manifestPath -PathType Leaf) -or
    !(Test-Path -LiteralPath (Join-Path $path 'scripts/run_current_test.ps1') -PathType Leaf) -or
    !(Test-Path -LiteralPath (Join-Path $path 'Runtime/rbo-bounded-init.exe') -PathType Leaf)){return}
 $candidate=Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
 if($candidate.schema_version -eq 1 -and !$candidate.recompile_only -and $candidate.runtime_sha256 -and
    ($candidate.locally_recompiled -eq $true -or $candidate.personal_copy -eq $true) -and
    $candidate.source_sha256 -ceq $sourceHash){return $candidate}
}
function Get-PlayRoot {
 if($installedGame.root){return $installedGame.root}
 return $root
}
function Get-PlayStore {
 if($installedGame.root){return (Join-Path $installedGame.root 'UserData')}
 return $store
}
New-Item -ItemType Directory -Path $store -Force | Out-Null
if(!$ValidateLayout){[void][RboWindowChrome]::SetCurrentProcessExplicitAppUserModelID('RBO.Rebuilt.Launcher')}
function Get-RebuiltGameIcon([string]$imageFolder){
 # The existing generated image contains the original icon as authenticated
 # inert data. Reconstruct an ICO locally without loading an original EXE.
 $manifestPath=Join-Path $imageFolder 'image-manifest.json'
 if(!(Test-Path -LiteralPath $manifestPath -PathType Leaf)){return}
 $manifest=Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
 $entry=$manifest.icons | Where-Object {$_.id -eq 101 -and $_.group_size -eq 20} | Select-Object -First 1
 if(!$entry){return}
 function Read-IconChunk([long]$address,[int]$length,[string]$hash){
  if($length -lt 1 -or $length -gt 1048576){throw 'Invalid icon resource length.'}
  $segment=$manifest.segments | Where-Object {$address -ge $_.base -and ($address+$length) -le ($_.base+$_.size)} | Select-Object -First 1
  if(!$segment -or $segment.file -notmatch '^section-[0-9]+\.bin$'){throw 'Invalid icon resource segment.'}
  $stream=[IO.File]::OpenRead((Join-Path $imageFolder $segment.file))
  try{
   $stream.Position=$address-$segment.base
   $reader=[IO.BinaryReader]::new($stream)
   $bytes=$reader.ReadBytes($length)
   $sha=[Security.Cryptography.SHA256]::Create()
   try{$actual=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','').ToLowerInvariant()}finally{$sha.Dispose()}
   if($bytes.Length -ne $length -or $actual -ne $hash){throw 'Icon resource integrity check failed.'}
   return ,$bytes
  }finally{$stream.Dispose()}
 }
 $group=Read-IconChunk $entry.group_address $entry.group_size $entry.group_sha256
 $image=Read-IconChunk $entry.image_address $entry.image_size $entry.image_sha256
 if([BitConverter]::ToUInt16($group,4) -ne 1 -or [BitConverter]::ToUInt32($group,14) -ne $image.Length){throw 'Unexpected icon resource format.'}
 $buffer=[IO.MemoryStream]::new()
 try{
  $buffer.Write($group,0,18)
  $offset=[BitConverter]::GetBytes([uint32]22)
  $buffer.Write($offset,0,4)
  $buffer.Write($image,0,$image.Length)
  $buffer.Position=0
  $icon=[Drawing.Icon]::new($buffer)
  try{return $icon.Clone()}finally{$icon.Dispose()}
 }finally{$buffer.Dispose()}
}
function Set-RebuiltWindowIcon([string]$originalExecutable){
 try{
  $icon=$null
  if($originalExecutable -and (Test-Path -LiteralPath $originalExecutable -PathType Leaf)){
   $icon=[Drawing.Icon]::ExtractAssociatedIcon($originalExecutable)
  }else{
   $imageFolder=Join-Path $root 'Runtime/image'
   if(!(Test-Path -LiteralPath $imageFolder -PathType Container)){
    $selectionPath=Join-Path $root 'out/launcher/current-build.json'
    if(Test-Path -LiteralPath $selectionPath -PathType Leaf){
     $selection=Get-Content -LiteralPath $selectionPath -Raw | ConvertFrom-Json
     $imageFolder=Join-Path (Join-Path $root $selection.build) 'image'
    }
   }
   $icon=Get-RebuiltGameIcon $imageFolder
  }
  if(!$icon){$form.Icon=[Drawing.SystemIcons]::Application;return}
  $form.Icon=$icon
  if($settingsForm){$settingsForm.Icon=$icon}
 }catch{Write-Verbose $_.Exception.Message;$form.Icon=[Drawing.SystemIcons]::Application}
}
$settingsFile=Join-Path $store 'settings.json'
$launcherPackagePath=Join-Path $root 'portable-package.json'
$adjacentPortable=$null
$preferencesSource=$settingsFile
if($env:RBO_STANDALONE_SETUP -eq '1' -and (Test-Path -LiteralPath $launcherPackagePath -PathType Leaf)){
 try{
  $setupPackage=Get-Content -LiteralPath $launcherPackagePath -Raw -Encoding UTF8 | ConvertFrom-Json
  $savedSetupPath=Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/Setup/build-folders.json'
  # Setup runs in a temporary session. Only preselect a verified sibling
  # installation, never trigger the automatic update handoff for a manual launch.
  if($setupPackage.recompile_only -and !$setupUpdateTarget -and $env:RBO_INSTALLER_FILE){
   try{
    $nearby=[IO.Path]::GetDirectoryName($env:RBO_INSTALLER_FILE)
    $nearbyPackage=& $findSetupInstallation $nearby $setupPackage.source_sha256
    if($nearbyPackage){
     [void](Get-RboVersionOrderKey $nearbyPackage.product_version)
     $adjacentPortable=$nearby
    }
   }catch{Write-Verbose $_.Exception.Message}
  }
  if($adjacentPortable){
   $preferencesSource=Join-Path $adjacentPortable 'UserData/settings.json'
  }elseif($setupPackage.recompile_only -and (Test-Path -LiteralPath $savedSetupPath -PathType Leaf)){
   $savedSetup=Get-Content -LiteralPath $savedSetupPath -Raw -Encoding UTF8 | ConvertFrom-Json
   if(& $findSetupInstallation $savedSetup.destination $setupPackage.source_sha256){
    $preferencesSource=Join-Path $savedSetup.destination 'UserData/settings.json'
   }
  }
 }catch{Write-Verbose $_.Exception.Message}
}
$prefs=$null
$preferencesRecovered=$false
if(Test-Path -LiteralPath $preferencesSource){
 try{
  $prefs=Get-Content -LiteralPath $preferencesSource -Raw -Encoding UTF8|ConvertFrom-Json -ErrorAction Stop
  if($prefs -isnot [pscustomobject]){throw 'Settings invalida.'}
 }catch{
  Copy-Item -LiteralPath $preferencesSource -Destination ($preferencesSource+'.invalid-'+[Guid]::NewGuid().ToString('N')) -ErrorAction Stop
  $prefs=$null
  $preferencesRecovered=$true
 }
}
function Register-RboLegacyLauncher([string]$portableRoot){
 $manifest=Join-Path $portableRoot 'portable-package.json'
 if(!(Test-Path -LiteralPath $manifest -PathType Leaf)){return}
 $manifestHash=(Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash
 $package=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
 if($package.schema_version -ne 1 -or $package.recompile_only -or
    @($package.files | Where-Object {$_.path -ieq 'RBO-Rebuilt.exe'}).Count){return}
 $legacy=@($package.files | Where-Object {$_.path -ieq 'RBO-Native.exe' -and $_.category -ceq 'launcher'})
 if($legacy.Count -ne 1 -or $legacy[0].sha256 -notmatch '^[a-f0-9]{64}$'){return}
 $original=Get-Item -LiteralPath (Join-Path $portableRoot 'RBO-Native.exe') -Force -ErrorAction SilentlyContinue
 if($original -isnot [IO.FileInfo] -or ($original.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    $original.Length -ne $legacy[0].bytes -or
    (Get-FileHash -LiteralPath $original.FullName -Algorithm SHA256).Hash -ine $legacy[0].sha256){return}
 $alias=Join-Path $portableRoot 'RBO-Rebuilt.exe'
 if(!(Test-Path -LiteralPath $alias)){[IO.File]::Copy($original.FullName,$alias,$false)}
 $item=Get-Item -LiteralPath $alias -Force
 if($item -isnot [IO.FileInfo] -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    $item.Length -ne $original.Length -or
    (Get-FileHash -LiteralPath $alias -Algorithm SHA256).Hash -ine $legacy[0].sha256){return}

 # The published v0.2.91 installer recognizes files registered in this inventory.
 $package.files=@($package.files)+@([pscustomobject]@{
  path='RBO-Rebuilt.exe';category='launcher';bytes=$item.Length;sha256=$legacy[0].sha256
 })
 $pending=$manifest+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
 try{
  [IO.File]::WriteAllText($pending,($package | ConvertTo-Json -Depth 20),[Text.UTF8Encoding]::new($false))
  if((Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash -cne $manifestHash){
   throw 'The Portable inventory changed while preparing the launcher update.'
  }
  [IO.File]::Replace($pending,$manifest,[NullString]::Value)
 }finally{[IO.File]::Delete($pending)}
}
if(!$ValidateLayout){
 try{Register-RboLegacyLauncher $root}catch{Write-Verbose $_.Exception.Message}
}
# A fresh standalone release starts with the requested settings.
if(!$prefs -and (Test-Path -LiteralPath $launcherPackagePath -PathType Leaf)){
 $launcherPackage=Get-Content -LiteralPath $launcherPackagePath -Raw -Encoding UTF8 | ConvertFrom-Json
 if($launcherPackage.recompile_only -or $launcherPackage.locally_recompiled){
  $prefs=[pscustomobject]@{
   resolution='1024x768';window_mode='windowed';graphics_api='vulkan'
   native_widescreen=$false;keep_aspect_ratio=$true
   volume_percent=40;sfx_volume=100;music_volume=100
   pause_on_focus_loss=$false;enable_logs=$true
  }
 }
}
[Windows.Forms.Application]::EnableVisualStyles()
$form=New-Object Windows.Forms.Form
function Get-LauncherBuildVersion {
    if($installedGame.version){return $installedGame.version}
    & (Join-Path $PSScriptRoot 'project_version.ps1') -SelectedBuild
}
function Refresh-LauncherVersion {
    $version = Get-LauncherBuildVersion
    $form.Text = "RBO-Rebuilt v$version"
    $buildLabel.Text = "RBO-Rebuilt v$version"
}
$form.ClientSize=New-Object Drawing.Size(440,720)
$form.FormBorderStyle='FixedDialog';$form.MaximizeBox=$false;$form.StartPosition='CenterScreen'
function LabelAt($text,$x,$y){$a=New-Object Windows.Forms.Label;$a.Text=$text;$a.Location=New-Object Drawing.Point($x,$y);$a.AutoSize=$true;$form.Controls.Add($a)}
$buildLabel = New-Object Windows.Forms.Label
$buildLabel.SetBounds(20,18,265,24)
$form.Controls.Add($buildLabel)
Refresh-LauncherVersion
$form.Add_Activated({
    try {
        if($settingsForm){$buildLabel.Text="RBO-Rebuilt v$(Get-LauncherBuildVersion)"}
        else{Refresh-LauncherVersion}
    } catch {$buildLabel.Text='Version unavailable'}
})
LabelAt 'Resolution' 20 56
$resolution=New-Object Windows.Forms.ComboBox
$resolution.Location=New-Object Drawing.Point(230,52);$resolution.Width=180;$resolution.DropDownStyle='DropDownList'
@('640x480','800x600','1024x768','1280x720','1280x960','1440x1080','1600x900','1920x1080','2560x1440','3840x2160')|ForEach-Object{[void]$resolution.Items.Add($_)}
$resolution.SelectedItem=if($prefs -and $prefs.resolution){$prefs.resolution}else{'1024x768'}
if($resolution.SelectedIndex -lt 0){$resolution.SelectedItem='1024x768'}
$form.Controls.Add($resolution)
$nativeWide=New-Object Windows.Forms.CheckBox;$nativeWide.Text='16:9 nativo (experimental)';$nativeWide.Location=New-Object Drawing.Point(20,86);$nativeWide.AutoSize=$true;$nativeWide.Checked=if($prefs -and $null -ne $prefs.native_widescreen){Get-BooleanPreference $prefs.native_widescreen}else{$true};$form.Controls.Add($nativeWide)
LabelAt 'Window mode' 20 122
$windowMode=New-Object Windows.Forms.ComboBox;$windowMode.Location=New-Object Drawing.Point(230,118);$windowMode.Width=180;$windowMode.DropDownStyle='DropDownList';@('Windowed','Fullscreen','Borderless Windowed')|ForEach-Object{[void]$windowMode.Items.Add($_)}
$modeNames=@('windowed','fullscreen','borderless');$windowMode.SelectedIndex=0;if($prefs -and $prefs.window_mode){$index=[Array]::IndexOf($modeNames,[string]$prefs.window_mode);if($index -ge 0){$windowMode.SelectedIndex=$index}};$form.Controls.Add($windowMode)
$refreshResolutions={
 $old=[string]$resolution.SelectedItem;$resolution.Items.Clear()
 foreach($value in @('640x480','800x600','1024x768','1280x720','1280x960','1440x1080','1600x900','1920x1080','2560x1440','3840x2160')){$parts=$value.Split('x');if(-not $nativeWide.Checked -or [int]$parts[0]*9 -eq [int]$parts[1]*16){[void]$resolution.Items.Add($value)}}
 $resolution.SelectedItem=$old;if($resolution.SelectedIndex -lt 0){$resolution.SelectedIndex=0}
}
$nativeWide.Add_CheckedChanged($refreshResolutions);& $refreshResolutions
LabelAt '16:9 extends the view using the original assets.' 20 157
$playerChoice=@{index=0}
$playerButtons=@()
for($i=0;$i -lt 3;$i++){
 $playerButton=New-Object Windows.Forms.Button
 $playerButton.Text="Player "+($i+1)
 $playerButton.Tag=$i
 $playerButton.SetBounds((20+65*$i),203,61,25)
 $playerButtons+=$playerButton
 $form.Controls.Add($playerButton)
}
$actions=@('up','down','left','right','weak','strong','guard','special')
$captions=@('Up','Down','Left','Right','Weak Attack','Strong Attack','Guard','Focus')
$defaults=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'default_player1_controls.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$boxes=@{}
$bindingFields=@('controls','controls_p2','controls_p3')
$playerBindings=@(@{},@{},@{})
for($player=0;$player -lt 3;$player++){
 foreach($action in $actions){
  $prior=if($prefs.($bindingFields[$player])){$prefs.($bindingFields[$player]).$action}
  if($prior.key -is [string] -and ($prior.scan -is [int] -or $prior.scan -is [long]) -and $prior.scan -ge 1 -and $prior.scan -le 255){
   $playerBindings[$player][$action]=$prior
  }elseif($player -eq 0){$playerBindings[0][$action]=$defaults.$action}
 }
}
for($i=0;$i -lt 8;$i++){
 LabelAt $captions[$i] 20 (232+$i*29)
 $b=New-Object Windows.Forms.Button;$b.Location=New-Object Drawing.Point(230,(228+$i*29));$b.Size=New-Object Drawing.Size(180,27)
 $b.Tag=$actions[$i];$b.AccessibleName=$captions[$i]
 $b.Add_Click({param($sender,$eventArgs)
  $dialog=New-Object RboKeyCapture($sender.AccessibleName)
  try{
   if($dialog.ShowDialog($sender.FindForm()) -eq [Windows.Forms.DialogResult]::OK){
    $binding=[pscustomobject]@{key=$dialog.Binding.Key;scan=$dialog.Binding.Scan}
    if($dialog.Binding.Pad){
     $binding.scan=232+8*$playerChoice.index+[array]::IndexOf($actions,$sender.Tag)
     $binding | Add-Member -NotePropertyName pad -NotePropertyValue $dialog.Binding.Pad
    }
    $playerBindings[$playerChoice.index][$sender.Tag]=$binding
    $sender.Text=$dialog.Binding.Key;$status.Text='Input captured. Select Save or Play.'}
   elseif($dialog.TimedOut){$status.Text='5-second timeout. Current binding kept.'}
   else{$status.Text='Capture canceled. Current binding kept.'}
  }finally{$dialog.Dispose()}
 })
 $boxes[$actions[$i]]=$b;$form.Controls.Add($b)
}
$resetControls=New-Object Windows.Forms.Button
$resetControls.SetBounds(230,203,180,24)
$form.Controls.Add($resetControls)
$refreshPlayer={
 $index=$playerChoice.index
 if($index -lt 0){return}
 $resetControls.Text=if($index -eq 0){'Restore defaults'}else{'Clear bindings'}
 foreach($playerButton in $playerButtons){
  $selected=[int]$playerButton.Tag -eq $index
  $playerButton.BackColor=if($selected){[Drawing.Color]::FromArgb(30,91,153)}else{[Drawing.Color]::FromArgb(241,247,252)}
  $playerButton.ForeColor=if($selected){[Drawing.Color]::White}else{[Drawing.Color]::FromArgb(32,55,91)}
  $playerButton.AccessibleDescription=if($selected){'Selected player'}else{''}
  $playerButton.Invalidate()
 }
 foreach($action in $actions){
  $binding=$playerBindings[$index][$action]
  $boxes[$action].Text=if($binding){$binding.key}else{'Unassigned'}
 }
}
foreach($playerButton in $playerButtons){
 $playerButton.Add_Click({param($sender,$eventArgs)
  $playerChoice.index=[int]$sender.Tag
  & $refreshPlayer
 })
}
$resetControls.Add_Click({
 $index=$playerChoice.index
 $playerBindings[$index].Clear()
 if($index -eq 0){foreach($action in $actions){$playerBindings[0][$action]=$defaults.$action}}
 & $refreshPlayer
})
& $refreshPlayer
$audioValues=@{}
$audioSliders=@{}
$audioPrefs=@{Master='volume_percent';SFX='sfx_volume';Music='music_volume'}
$audioNames=@('Master','SFX','Music')
for($i=0;$i -lt $audioNames.Count;$i++){
 $channel=$audioNames[$i]
 $number=New-Object Windows.Forms.Label
 $number.TextAlign='MiddleRight'
 $slider=New-Object Windows.Forms.TrackBar
 $slider.AccessibleName=$channel
 $slider.Minimum=1
 $slider.Maximum=100
 $slider.TickStyle='None'
 $slider.AutoSize=$false
 $slider.SmallChange=1
 $slider.LargeChange=10
 $slider.Value=[Math]::Max(1,(Get-VolumePercent $prefs.($audioPrefs[$channel])))
 $slider.Tag=$number
 $number.Text=[string]$slider.Value
 $slider.Add_ValueChanged({param($sender,$eventArgs) $sender.Tag.Text=[string]$sender.Value})
 $audioSliders[$channel]=$slider
 $audioValues[$channel]=$number
 $form.Controls.Add($slider)
 $form.Controls.Add($number)
}
$keepAspect=New-Object Windows.Forms.CheckBox;$keepAspect.Text='Keep Aspect Ratio';$keepAspect.Location=New-Object Drawing.Point(20,502);$keepAspect.AutoSize=$true
$keepAspect.Checked=if($prefs -and $null -ne $prefs.keep_aspect_ratio){Get-BooleanPreference $prefs.keep_aspect_ratio}else{$true}
$form.Controls.Add($keepAspect)
$pauseFocus=New-Object Windows.Forms.CheckBox;$pauseFocus.Text='Pause on focus loss';$pauseFocus.Location=New-Object Drawing.Point(20,528);$pauseFocus.AutoSize=$true;$pauseFocus.Checked=Get-PauseOnFocusLoss $(if($prefs){$prefs.pause_on_focus_loss}else{$null});$form.Controls.Add($pauseFocus)
LabelAt 'Graphics API' 20 564
$graphicsApi=New-Object Windows.Forms.ComboBox;$graphicsApi.Location=New-Object Drawing.Point(230,560);$graphicsApi.Width=180;$graphicsApi.DropDownStyle='DropDownList';@('Vulkan','Direct3D 9 (experimental)','Direct3D 11','OpenGL (experimental)')|ForEach-Object{[void]$graphicsApi.Items.Add($_)}
$apiNames=@('vulkan','d3d9','d3d11','opengl');$graphicsApi.SelectedIndex=[Array]::IndexOf($apiNames,(Get-GraphicsApi $(if($prefs){$prefs.graphics_api}else{$null})));$form.Controls.Add($graphicsApi)
LabelAt 'Graphics adapter' 20 594
$gpuAdapter=New-Object Windows.Forms.ComboBox
$gpuAdapter.SetBounds(230,590,180,25)
$gpuAdapter.DropDownStyle='DropDownList'
$detectedGpus=@(
 try{
  Get-CimInstance -ClassName Win32_VideoController -OperationTimeoutSec 3 -ErrorAction Stop | ForEach-Object {
   if($_.Name -and $_.ConfigManagerErrorCode -eq 0 -and
      $_.PNPDeviceID -match '^PCI\\VEN_([0-9A-F]{4})&DEV_([0-9A-F]{4})'){
    [pscustomobject]@{name=$_.Name;id=("$($Matches[1]):$($Matches[2])").ToLowerInvariant()}
   }
  } | Sort-Object id -Unique
 }catch{Write-Verbose 'Could not enumerate graphics adapters.'}
)
if(!$detectedGpus.Count){$detectedGpus=@([pscustomobject]@{name='Automatic';id='automatic'})}
$gpuNames=@($detectedGpus | ForEach-Object {
 [void]$gpuAdapter.Items.Add($_.name)
 $_.id
})
$gpuAdapter.DropDownWidth=280
$gpuAdapter.SelectedIndex=[Math]::Max(0,[Array]::IndexOf($gpuNames,[string]$prefs.gpu_preference))
$form.Controls.Add($gpuAdapter)
$languageLabel=New-Object Windows.Forms.Label
$languageLabel.Text='Game language'
$gameLanguage=New-Object Windows.Forms.ComboBox
$gameLanguage.DropDownStyle='DropDownList'
[void]$gameLanguage.Items.AddRange(@('Original','English (WIP)'))
$gameLanguage.SelectedIndex=if($prefs.game_language -ceq 'english-wip'){1}else{0}
$languageLabel.SetBounds(20,676,150,22)
$gameLanguage.SetBounds(180,674,230,25)
$form.Controls.Add($languageLabel)
$form.Controls.Add($gameLanguage)


$logs=New-Object Windows.Forms.CheckBox;$logs.Text='Save diagnostic logs';$logs.Location=New-Object Drawing.Point(20,620);$logs.AutoSize=$true;$logs.Checked=Get-LogEnabled $(if($prefs){$prefs.enable_logs}else{$null});$form.Controls.Add($logs)
$refreshApi={
 $modernApi=$graphicsApi.SelectedIndex -ne 1
 if(!$modernApi){$nativeWide.Checked=$false;$windowMode.SelectedIndex=0}
 $nativeWide.Enabled=$windowMode.Enabled=$gpuAdapter.Enabled=$modernApi
}
$graphicsApi.Add_SelectedIndexChanged($refreshApi);& $refreshApi
function SavePreferences {
 param([switch]$SetupOnly)
 $settingsFile=if($installedGame.root -and !$SetupOnly){Join-Path (Get-PlayStore) 'settings.json'}else{$settingsFile}
 $value=@{resolution=[string]$resolution.SelectedItem;controls=$playerBindings[0];controls_p2=$playerBindings[1];controls_p3=$playerBindings[2];volume_percent=[int]$audioSliders.Master.Value;sfx_volume=[int]$audioSliders.SFX.Value;music_volume=[int]$audioSliders.Music.Value;keep_aspect_ratio=[bool]$keepAspect.Checked;native_widescreen=[bool]$nativeWide.Checked;window_mode=$modeNames[$windowMode.SelectedIndex];pause_on_focus_loss=[bool]$pauseFocus.Checked;graphics_api=$apiNames[$graphicsApi.SelectedIndex];enable_logs=[bool]$logs.Checked}
 $value.game_language=if($gameLanguage.SelectedIndex -eq 1){'english-wip'}else{'original'}
 $value.gpu_preference=$gpuNames[$gpuAdapter.SelectedIndex]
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
$status=New-Object Windows.Forms.TextBox
$status.SetBounds(20,646,400,26)
$status.Multiline=$status.ReadOnly=$true
$status.ScrollBars='Vertical'
$status.BorderStyle='None'
$status.AccessibleName='Status and errors'
$status.Text='D3D9 supports windowed 4:3. Diagnostic logs are enabled.'
if($preferencesRecovered){$status.Text='A copy of the invalid settings was saved.'}
$form.Controls.Add($status)
$save=New-Object Windows.Forms.Button;$save.Text='Save';$save.Location=New-Object Drawing.Point(20,674);$form.Controls.Add($save)
$save.Add_Click({try{SavePreferences;$status.Text='Settings saved.'}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt')|Out-Null}})
$start=New-Object Windows.Forms.Button;$start.Text='Play';$start.Location=New-Object Drawing.Point(118,674);$form.Controls.Add($start)
$results=New-Object Windows.Forms.Button;$results.Text='Logs';$results.Location=New-Object Drawing.Point(216,674);$results.Width=100;$form.Controls.Add($results)
$results.Add_Click({param($sender,$eventArgs)
 if($sender.Tag -and (Test-Path -LiteralPath $sender.Tag -PathType Container)){
  Start-Process explorer.exe -ArgumentList ('"'+$sender.Tag+'"')
  return
 }
 if(-not $logs.Checked){$status.Text='Logging is off.';return}
 $p=Join-Path $store 'last-result.path'
 if(Test-Path -LiteralPath $p){Start-Process explorer.exe -ArgumentList ('"'+[IO.File]::ReadAllText($p)+'"')}
 else{$status.Text='No completed session yet.'}
})
$updatePolicy=Join-Path $store 'update-policy.json'
$updateTool=Join-Path $store 'rbo-update.exe'
$updateKey=Join-Path $store 'update-public.blob'
$verifyLocalUpdate=$null
if((Test-Path -LiteralPath $updatePolicy -PathType Leaf) -and (Test-Path -LiteralPath $updateTool -PathType Leaf) -and (Test-Path -LiteralPath $updateKey -PathType Leaf)){
 $update=New-Object Windows.Forms.Button
 $update.Text='Check update';$update.SetBounds(300,12,124,26);$form.Controls.Add($update)
 $verifyLocalUpdate={
  try {
   $policy=Get-Content -LiteralPath $updatePolicy -Raw -Encoding UTF8 | ConvertFrom-Json
   if($policy.source -isnot [string] -or -not (Test-Path -LiteralPath $policy.source -PathType Container)){throw 'Falta la carpeta local de actualizacion.'}
   $stage=Join-Path $store 'staged-updates'
   $null=New-Item -ItemType Directory -Path $stage -Force
   $result=& $updateTool stage $policy.source $stage $updateKey ([string]$policy.installed_sequence) ([string]$policy.launcher_version) 2>&1
   if($LASTEXITCODE -ne 0){throw ($result -join [Environment]::NewLine)}
   $status.Text='Local update verified. Your current build is still available.'
  }catch{[void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt')}
 }
 $update.Add_Click($verifyLocalUpdate)
}
$manage=New-Object Windows.Forms.Button
$manage.SetBounds(326,674,104,26)
$manage.Text='Builds'
$manageScript=Join-Path $PSScriptRoot 'rbo_builder.ps1'
$form.Controls.Add($manage)
$openUpdateOrBuilder={
 try{
  if($script:process){throw 'Wait for the game to exit.'}
  if($portable){
   if($previewedUpdate.available){
    if($portableManifest.recompile_only -and !$installedGame.root){
     $status.Text='Select your existing installation folder under Game folders, then select Update.'
     return
    }
    if(!$previewedUpdate.asset -or !$previewedUpdate.asset.inPlace){
     Set-PrimaryAction $null
     $status.Text='GitHub did not provide a verifiable installer for this update. Try Check for Updates again later.'
     return
    }
    Start-PublicUpdateDownload
   }else{[void](Start-AutomaticUpdateCheck -Manual)}
   return
  }
  & $manageScript
  Refresh-LauncherVersion
  if($previewedUpdate.available -and (Get-RboVersionOrderKey (Get-LauncherBuildVersion)) -ge (Get-RboVersionOrderKey $previewedUpdate.available)){
   Set-PrimaryAction $null
  }
 }catch{[void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt')}
}
$manage.Add_Click({
 if($portable -and $manage.Text -eq 'Check for Updates'){
  if($script:process){$status.Text='Close the game before checking for updates.';return}
  if(Start-AutomaticUpdateCheck -Manual){return}
 }
 & $openUpdateOrBuilder
})
$script:process=$null
$script:gameProcesses=[Collections.Generic.List[System.Diagnostics.Process]]::new()
$start.Add_Click({try{
 if($previewedUpdate.available -and $start.Text -eq 'Update' -and !$script:process){
  & $openUpdateOrBuilder
  return
 }
 # The Play click may precede the next 500 ms process-cleanup tick.
 foreach($finishedGame in @($script:gameProcesses.ToArray())){
  if($finishedGame.HasExited){
   [void]$script:gameProcesses.Remove($finishedGame)
   $finishedGame.Dispose()
  }
 }
 $script:process=if($script:gameProcesses.Count){$script:gameProcesses[0]}else{$null}
 $secondary=$script:gameProcesses.Count -gt 0
 $api = $apiNames[$graphicsApi.SelectedIndex]
 $systemFolder = if ([Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    Join-Path $env:WINDIR 'Sysnative'
 } else { Join-Path $env:WINDIR 'System32' }
 $required = switch ($api) {
    'vulkan' { 'vulkan-1.dll' }
    'd3d9' { 'd3d9.dll' }
    'd3d11' { 'd3d11.dll'; 'dxgi.dll' }
    'opengl' { 'opengl32.dll' }
 }
 $missing = @($required | Where-Object {
    -not (Test-Path -LiteralPath (Join-Path $systemFolder $_) -PathType Leaf)
 })
 if ($missing.Count) {
    $status.Text = 'Faltan dependencias para la API seleccionada.'
    $advice = if ($api -eq 'vulkan') {
        'Install or update your GPU driver with Vulkan support.'
    } else {
        'Use Windows Update to update Direct3D components.'
    }
    $warning = New-Object Windows.Forms.Form
    try {
        $warning.Text = 'Graphics requirements'
        $warning.ClientSize = New-Object Drawing.Size(435,145)
        $warning.FormBorderStyle = 'FixedDialog'
        $warning.MaximizeBox = $false
        $warning.MinimizeBox = $false
        $warning.StartPosition = 'CenterParent'
        $message = New-Object Windows.Forms.Label
        $message.SetBounds(14,14,405,78)
        $message.Text = "Missing $($missing -join ', ')." + [Environment]::NewLine + $advice
        $download = New-Object Windows.Forms.Button
        $download.Text = 'Download'
        $download.SetBounds(14,101,150,30)
        $download.Add_Click({
            try {
                Start-Process 'https://support.microsoft.com/en-au/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers'
            } catch { [void][Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt') }
        })
        $close = New-Object Windows.Forms.Button
        $close.Text = 'Close'
        $close.SetBounds(310,101,109,30)
        $close.DialogResult = [Windows.Forms.DialogResult]::Cancel
        $warning.CancelButton = $close
        $warning.Controls.AddRange(@($message,$download,$close))
        [void]$warning.ShowDialog($form)
    } finally { $warning.Dispose() }
    return
 }
 SavePreferences
 # The signed UI also launches older Portable runners that predate Online version checks.
 $env:RBO_PRODUCT_VERSION=[string](Get-LauncherBuildVersion)
 $env:RBO_INPUT_DIAGNOSTICS=if($logs.Checked){'1'}else{'0'}
 $env:RBO_PAD_MAP=@(foreach($map in $playerBindings){
  foreach($entry in $map.Values){
   if($entry.pad -match '^(?:[0-9]|1[0-9]):(?:[0-9]|[1-3][0-9]|4[0-7])$' -and $entry.scan -ge 232){
    "$($entry.scan):$($entry.pad)"
   }
  }
 }) -join ','
 $runner=Join-Path $PSScriptRoot 'run_current_test.ps1'
 if($installedGame.root){$runner=Join-Path $installedGame.root 'scripts/run_current_test.ps1'}
 $gameSettings=Join-Path (Get-PlayStore) 'settings.json'
 $runnerArgs=@('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$runner+'"'),'-SettingsFile',('"'+$gameSettings+'"'))
 if($secondary){$runnerArgs+='-SecondarySession'}
 if(!$portable -and !$installedGame.root){$runnerArgs+='-EnablePoringDebug'}
 $runnerStart=[Diagnostics.ProcessStartInfo]::new()
 $runnerStart.FileName=Join-Path $env:WINDIR 'System32\WindowsPowerShell\v1.0\powershell.exe'
 $runnerStart.Arguments=$runnerArgs -join ' '
 $runnerStart.UseShellExecute=$false
 $runnerStart.CreateNoWindow=$true
 $script:process=[Diagnostics.Process]::Start($runnerStart)
 $script:gameProcesses.Add($script:process)
 $start.Text='Play';$start.Enabled=$true;$save.Enabled=$false;$manage.Enabled=$false
 $status.Text="$($script:gameProcesses.Count) game instance(s) running. Additional instances use isolated test saves."
}catch{[Windows.Forms.MessageBox]::Show($_.Exception.Message,'RBO-Rebuilt')|Out-Null}})
$previewedUpdate=@{available=$null;asset=$null;worker=$null;pending=$null;manual=$false}
$publicDownload=@{worker=$null;pending=$null;target=$null;original=$null}
$downloadPoll=New-Object Windows.Forms.Timer
$downloadPoll.Interval=400
function Start-PublicUpdateDownload {
 if($publicDownload.pending){return}
 $publicDownload.target=Get-PlayRoot
 Register-RboLegacyLauncher $publicDownload.target
 $publicDownload.original=$originalGameField.Text
 if(!$publicDownload.original){
  $savedPath=Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/Setup/build-folders.json'
  if(Test-Path -LiteralPath $savedPath -PathType Leaf){
   try{
    $savedSetup=Get-Content -LiteralPath $savedPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if($savedSetup.destination -ieq $publicDownload.target){$publicDownload.original=$savedSetup.original}
   }catch{Write-Verbose $_.Exception.Message}
  }
 }
 $asset=$previewedUpdate.asset
 $publicDownload.worker=[PowerShell]::Create()
 try{
  [void]$publicDownload.worker.AddCommand((Join-Path $PSScriptRoot 'public_update.ps1')).
   AddParameter('Version',$asset.version).AddParameter('Size',$asset.size).AddParameter('Digest',$asset.digest)
  $publicDownload.pending=$publicDownload.worker.BeginInvoke()
  $start.Enabled=$checkUpdates.Enabled=$recompile.Enabled=$false
  $status.Text="Downloading version $($asset.version)..."
  & $reportBuildProgress 0 'Downloading the verified update' 'Calculating...'
  $downloadPoll.Start()
 }catch{
  $publicDownload.worker.Dispose()
  $publicDownload.worker=$null
  $publicDownload.pending=$null
  throw
 }
}
$downloadPoll.Add_Tick({param($sender,$eventArgs)
 if(!$publicDownload.pending -or !$publicDownload.pending.IsCompleted){return}
 $sender.Stop()
 $launched=$false
 try{
  $paths=@($publicDownload.worker.EndInvoke($publicDownload.pending))
  if($publicDownload.worker.HadErrors -or $paths.Count -ne 1){throw 'Could not download and verify the update.'}
  $priorTarget=$env:RBO_UPDATE_TARGET
  $priorOriginal=$env:RBO_UPDATE_ORIGINAL
  try{
   $env:RBO_UPDATE_TARGET=$publicDownload.target
   $env:RBO_UPDATE_ORIGINAL=$publicDownload.original
   Start-Process -FilePath ([string]$paths[0])
   $launched=$true
  }finally{
   $env:RBO_UPDATE_TARGET=$priorTarget
   $env:RBO_UPDATE_ORIGINAL=$priorOriginal
  }
 }catch{
  $status.Text=$_.Exception.Message
  & $reportBuildProgress 0 'Update stopped' ''
 }finally{
  $publicDownload.worker.Dispose()
  $publicDownload.worker=$null
  $publicDownload.pending=$null
  $start.Enabled=$checkUpdates.Enabled=$recompile.Enabled=$true
 }
 if($launched){$form.Close()}
})
$updatePoll=New-Object Windows.Forms.Timer
$updatePoll.Interval=400
function Set-PrimaryAction([string]$AvailableVersion){
 $hadUpdate=[bool]$previewedUpdate.available
 $previewedUpdate.available=$AvailableVersion
 if(!$AvailableVersion){$previewedUpdate.asset=$null}
 $start.Text=if($AvailableVersion -and !$script:process){'Update'}else{'Play'}
 if($AvailableVersion){$status.Text="Version $AvailableVersion is available."}
 elseif($hadUpdate){$status.Text="Ready to play."}
}
$updatePoll.Add_Tick({
 if(!$previewedUpdate.pending -or !$previewedUpdate.pending.IsCompleted){return}
 $updatePoll.Stop()
 try {
  $remote=@($previewedUpdate.worker.EndInvoke($previewedUpdate.pending))
  if($previewedUpdate.worker.HadErrors){throw 'Could not verify the update metadata.'}
  $asset=if($remote.Count){$remote[-1]}
  $available=$asset.version
  $current=if($portableManifest.recompile_only){$portableManifest.product_version}else{Get-LauncherBuildVersion}
  if($available -and (Get-RboVersionOrderKey $available) -gt (Get-RboVersionOrderKey $current)){
   $previewedUpdate.asset=$asset
   Set-PrimaryAction $available
  }elseif($previewedUpdate.manual){
   Set-PrimaryAction $null
   $status.Text='No updates available.'
  }
 }catch{
  if($previewedUpdate.manual){$status.Text='Could not check for updates.'}
  Write-Verbose $_.Exception.Message
 }
 finally{
  $previewedUpdate.worker.Dispose()
  $previewedUpdate.worker=$null
  $previewedUpdate.pending=$null
  $previewedUpdate.manual=$false
 }
})
function Start-AutomaticUpdateCheck([switch]$Manual) {
 if(!$portable){return $false}
 if($previewedUpdate.pending){
  if($Manual){$previewedUpdate.manual=$true;$status.Text='Checking for updates...'}
  return $true
 }
 try {
  $previewedUpdate.manual=[bool]$Manual
  if($Manual){$status.Text='Checking for updates...'}
  $previewedUpdate.worker=[PowerShell]::Create()
  [void]$previewedUpdate.worker.AddScript({
   $ErrorActionPreference='Stop'
   try {
    $release=Invoke-RestMethod -Uri 'https://api.github.com/repos/D4rkFl4sh/RBO-Rebuilt/releases/latest' -Headers @{Accept='application/vnd.github+json'} -UserAgent 'RBO-Rebuilt' -TimeoutSec 15
   } catch {
    if($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404){return}
    throw
   }
   if($release.draft -or $release.prerelease -or $release.tag_name -cnotmatch '^v([0-9]+[.][0-9]+[.][0-9]+)$'){return}
   $version=$Matches[1]
   $assets=@($release.assets | Where-Object {$_.name -ceq "RBO-Rebuilt-v$version.exe" -and $_.state -eq 'uploaded'})
   if($assets.Count -eq 1){
    [pscustomobject]@{
     version=$version;size=$assets[0].size;digest=$assets[0].digest
     # Publish Release verifies that versioned installers support in-place
     # updates. GitHub's display label is not part of the update contract.
     inPlace=$assets[0].digest -cmatch '^sha256:[a-f0-9]{64}$'
    }
   }
  }.ToString())
  $previewedUpdate.pending=$previewedUpdate.worker.BeginInvoke()
  $updatePoll.Start()
  return $true
 }catch{
  if($previewedUpdate.worker){$previewedUpdate.worker.Dispose();$previewedUpdate.worker=$null}
  if($Manual){$status.Text='Could not check for updates.'}
  Write-Verbose $_.Exception.Message
  return [bool]$Manual
 }
}
$timer=New-Object Windows.Forms.Timer;$timer.Interval=500
$timer.Add_Tick({
 $lastCode=$null
 foreach($gameProcess in @($script:gameProcesses.ToArray())){
  if($gameProcess.HasExited){
   $lastCode=$gameProcess.ExitCode
   [void]$script:gameProcesses.Remove($gameProcess)
   $gameProcess.Dispose()
  }
 }
 if($null -ne $lastCode){
  if($script:gameProcesses.Count){
   $script:process=$script:gameProcesses[0]
   $status.Text="$($script:gameProcesses.Count) game instance(s) running."
  }else{
   $script:process=$null;$start.Enabled=$true;$save.Enabled=$true;$manage.Enabled=$true
   $start.Text=if($previewedUpdate.available){'Update'}else{'Play'}
   $status.Text=if($lastCode -eq 0){'Game closed normally.'}else{"The game closed unexpectedly (code $lastCode). Check the logs."}
  }
 }
})
$settingsForm=$null
$cover=$null
$portable=Test-Path -LiteralPath (Join-Path $root 'portable-package.json') -PathType Leaf
$recompileScript=Join-Path $PSScriptRoot 'recompile_dialog.ps1'
$localBuilder=!$portable -and (Test-Path -LiteralPath $recompileScript -PathType Leaf)
if($portable -or $localBuilder){
 $settingsForm=$form
 $settingsForm.ClientSize=[Drawing.Size]::new(440,720)
 $settingsForm.ShowInTaskbar=$false
 $settingsForm.StartPosition='CenterParent'

 $form=New-Object RboDashboardForm
 Set-RebuiltWindowIcon ''
 $desk=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
 $form.FormBorderStyle='None'
 $form.MinimumSize=[Drawing.Size]::new([Math]::Min(770,$desk.Width),[Math]::Min(540,$desk.Height))
 $form.Padding=[Windows.Forms.Padding]::new(1)
 $form.ClientSize=[Drawing.Size]::new([Math]::Min(962,$desk.Width-24),[Math]::Min(756,$desk.Height-22))
 $form.KeyPreview=$true
 $form.StartPosition='CenterScreen'
 $form.AutoScaleMode='Dpi'
 $form.BackColor=[Drawing.Color]::FromArgb(241,247,252)
 $form.ForeColor=[Drawing.Color]::FromArgb(32,55,91)
 $form.Font=[Drawing.Font]::new('Segoe UI',10)
 function New-LauncherRoundedPath([int]$w,[int]$h,[int]$radius){
  $d=2*$radius
  $shape=New-Object Drawing.Drawing2D.GraphicsPath
  $shape.AddArc(0,0,$d,$d,180,90)
  $shape.AddArc(($w-$d-1),0,$d,$d,270,90)
  $shape.AddArc(($w-$d-1),($h-$d-1),$d,$d,0,90)
  $shape.AddArc(0,($h-$d-1),$d,$d,90,90)
  $shape.CloseFigure()
  return $shape
 }
 function Set-LauncherCorners($control,[int]$radius){
  $d=2*$radius
  $w=$control.Width
  $h=$control.Height
  if($w -lt $d -or $h -lt $d){return}
  $shape=New-LauncherRoundedPath $w $h $radius
  try{
   $prior=$control.Region
   $control.Region=[Drawing.Region]::new($shape)
   if($prior){$prior.Dispose()}
  }finally{$shape.Dispose()}
 }
 function Set-LauncherButtonStyle($button,[Drawing.Color]$background,[Drawing.Color]$foreground){
  $button.FlatStyle='Flat'
  $button.UseVisualStyleBackColor=$false
  $button.BackColor=$background
  $button.ForeColor=$foreground
  $button.FlatAppearance.BorderSize=0
  $button.Add_Paint({param($sender,$paint)
   $paint.Graphics.Clear($sender.Parent.BackColor)
   $paint.Graphics.SmoothingMode='AntiAlias'
   $path=New-LauncherRoundedPath $sender.Width $sender.Height 9
   $fill=if($sender.Enabled){$sender.BackColor}else{[Drawing.Color]::FromArgb(231,237,243)}
   $text=if($sender.Enabled){$sender.ForeColor}else{[Drawing.Color]::DimGray}
   $brush=[Drawing.SolidBrush]::new($fill)
   $pen=[Drawing.Pen]::new([Drawing.Color]::FromArgb(112,183,234))
   try{
    $paint.Graphics.FillPath($brush,$path)
    $paint.Graphics.DrawPath($pen,$path)
    $flags=[Windows.Forms.TextFormatFlags]'HorizontalCenter,VerticalCenter,EndEllipsis'
    [Windows.Forms.TextRenderer]::DrawText($paint.Graphics,$sender.Text,$sender.Font,$sender.ClientRectangle,$text,$flags)
    if($sender.Focused){
     [Windows.Forms.ControlPaint]::DrawFocusRectangle($paint.Graphics,[Drawing.Rectangle]::Inflate($sender.ClientRectangle,-5,-5))
    }
   }finally{$path.Dispose();$brush.Dispose();$pen.Dispose()}
  })
 }
 $settingsForm.Text='RBO-Rebuilt | Settings'
 $settingsStatus=New-Object Windows.Forms.Label
 $settingsStatus.SetBounds(20,626,400,34)
 $settingsStatus.Text=$status.Text
 $settingsForm.Controls.Add($settingsStatus)
 $status.Add_TextChanged({if($settingsForm.Visible){$settingsStatus.Text=$status.Text}})
 $done=New-Object Windows.Forms.Button
 $done.Text='Back'
 $done.SetBounds(326,674,104,26)
 $done.DialogResult=[Windows.Forms.DialogResult]::Cancel
 $settingsForm.CancelButton=$done
 $settingsForm.Controls.Add($done)
 $settingsForm.BackColor=$form.BackColor
 $settingsForm.ForeColor=$form.ForeColor
 $settingsForm.Font=[Drawing.Font]::new('Segoe UI',10)
 $settingsForm.AutoScroll=$true
 $settingsForm.AutoScrollMinSize=[Drawing.Size]::new(760,593)
 $settingsForm.ClientSize=[Drawing.Size]::new([Math]::Min(760,$desk.Width-40),[Math]::Min(593,$desk.Height-65))
 $settingsForm.AutoScaleMode='Dpi'
 $settingLabels=@{}
 foreach($control in $settingsForm.Controls){
  if($control -is [Windows.Forms.Label]){$settingLabels[$control.Text]=$control}
 }
 function Add-SettingsHeading($parent,$title,$x,$y,$width,$size){
  $label=New-Object Windows.Forms.Label
  $label.Text=$title
  $label.Font=[Drawing.Font]::new('Segoe UI',$size,[Drawing.FontStyle]::Bold)
  $label.SetBounds($x,$y,$width,$(if($size -gt 20){45}else{36}))
  $parent.Controls.Add($label)
 }
 function New-SettingsCard($title,$x,$y,$width,$height){
  $card=New-Object Windows.Forms.Panel
  $card.SetBounds($x,$y,$width,$height)
  $card.BackColor=[Drawing.Color]::White
  $card.Add_Paint({param($sender,$paint)
   $paint.Graphics.Clear($sender.Parent.BackColor)
   $paint.Graphics.SmoothingMode='AntiAlias'
   $path=New-LauncherRoundedPath $sender.Width $sender.Height 12
   $pen=[Drawing.Pen]::new([Drawing.Color]::FromArgb(211,228,242))
   try{
    $paint.Graphics.FillPath([Drawing.Brushes]::White,$path)
    $paint.Graphics.DrawPath($pen,$path)
    $accent=[Drawing.Pen]::new([Drawing.Color]::FromArgb(156,210,247))
    try{
     $paint.Graphics.DrawLine($accent,18,40,($sender.Width-18),40)
     $paint.Graphics.DrawLines($accent,[Drawing.Point[]]@([Drawing.Point]::new(7,19),[Drawing.Point]::new(7,12),[Drawing.Point]::new(13,6),[Drawing.Point]::new(21,6)))
     $paint.Graphics.DrawLines($accent,[Drawing.Point[]]@([Drawing.Point]::new(($sender.Width-21),6),[Drawing.Point]::new(($sender.Width-13),6),[Drawing.Point]::new(($sender.Width-7),12),[Drawing.Point]::new(($sender.Width-7),19)))
    }finally{$accent.Dispose()}
   }finally{$path.Dispose();$pen.Dispose()}
  })
  $settingsForm.Controls.Add($card)
  Add-SettingsHeading $card $title 18 11 ($width-36) 13
  return $card
 }
 function Move-Setting($card,$control,$x,$y,$width,$height){
  if(!$control){return}
  $card.Controls.Add($control)
  $control.SetBounds($x,$y,$width,$height)
  $control.BringToFront()
 }
 Add-SettingsHeading $settingsForm 'Settings' 24 15 450 24
 $buildLabel.SetBounds(26,62,380,24)
 $displayCard=New-SettingsCard 'Display' 24 89 346 255
 Move-Setting $displayCard $settingLabels['Resolution'] 18 51 112 23
 Move-Setting $displayCard $resolution 144 48 183 25
 Move-Setting $displayCard $settingLabels['Window mode'] 18 88 123 23
 Move-Setting $displayCard $windowMode 144 85 183 25
 Move-Setting $displayCard $settingLabels['Graphics API'] 18 125 112 23
 Move-Setting $displayCard $graphicsApi 144 122 183 25
 $nativeWide.Text='Native 16:9 (experimental)'
 Move-Setting $displayCard $settingLabels['Graphics adapter'] 18 162 123 23
 Move-Setting $displayCard $gpuAdapter 144 159 183 25
 Move-Setting $displayCard $nativeWide 18 195 290 22
 Move-Setting $displayCard $keepAspect 18 223 290 22
 $hint=$settingLabels['16:9 extends the view using the original assets.']
 if($hint){$settingsForm.Controls.Remove($hint);$hint.Dispose()}

 $optionsCard=New-SettingsCard 'Audio and preferences' 24 356 346 185
 for($i=0;$i -lt $audioNames.Count;$i++){
  $channel=$audioNames[$i]
  $label=New-Object Windows.Forms.Label
  $label.Text=$channel
  Move-Setting $optionsCard $label 18 (50+25*$i) 70 21
  Move-Setting $optionsCard $audioSliders[$channel] 90 (46+25*$i) 194 25
  Move-Setting $optionsCard $audioValues[$channel] 287 (46+25*$i) 40 24
 }
 Move-Setting $optionsCard $pauseFocus 18 126 290 21
 Move-Setting $optionsCard $logs 18 148 155 21



 $controlsCard=New-SettingsCard 'Controls' 384 89 352 302
 $ice=[Drawing.Color]::FromArgb(241,247,252)
 for($i=0;$i -lt $playerButtons.Count;$i++){
  $button=$playerButtons[$i]
  Move-Setting $controlsCard $button (18+106*$i) 49 100 30
  Set-LauncherButtonStyle $button $ice $settingsForm.ForeColor
 }
 & $refreshPlayer
 Move-Setting $controlsCard $resetControls 179 86 154 27
 for($i=0;$i -lt $actions.Count;$i++){
  $x=18+161*[Math]::Floor($i/4)
  $y=123+41*($i%4)
  $caption=$settingLabels[$captions[$i]]
  $caption.Font=[Drawing.Font]::new('Segoe UI',9)
  Move-Setting $controlsCard $caption $x ($y+4) 78 21
  Move-Setting $controlsCard $boxes[$actions[$i]] ($x+79) $y 79 28
 }
 $blue=[Drawing.Color]::FromArgb(30,91,153)
 foreach($keyButton in $boxes.Values){Set-LauncherButtonStyle $keyButton $ice $settingsForm.ForeColor}
 Set-LauncherButtonStyle $resetControls $ice $settingsForm.ForeColor
 Move-Setting $settingsForm $languageLabel 402 409 150 22
 Move-Setting $settingsForm $gameLanguage 402 433 260 27
 $settingsStatus.Text='Changes apply the next time you launch the game.'
 $settingsStatus.SetBounds(25,554,430,31)
 $done.SetBounds(493,546,111,37)
 $save.SetBounds(618,546,118,37)
 Set-LauncherButtonStyle $done ([Drawing.Color]::White) $settingsForm.ForeColor
 Set-LauncherButtonStyle $save $blue ([Drawing.Color]::White)
 $settingsForm.AcceptButton=$save

 $cover=New-Object Windows.Forms.PictureBox
 $cover.SetBounds(20,20,640,412)
 $cover.SizeMode='Zoom'
 $cover.BackColor=[Drawing.Color]::White
 $cover.AccessibleName='Game artwork'
 $form.Controls.Add($cover)
 $galleryFolder=if($portable){Join-Path $store 'Gallery'}else{Join-Path $root ('Galer'+[char]0x00ed+'a')}
 if($portable -and !(Test-Path -LiteralPath $galleryFolder -PathType Container)){
  $galleryFolder=Join-Path $root 'Artwork'
 }
 function Read-LauncherArtwork([string]$path){
  $source=[Drawing.Image]::FromFile($path)
  try{return [Drawing.Bitmap]::new($source)}finally{$source.Dispose()}
 }
 $galleryImages=@()
 if(Test-Path -LiteralPath $galleryFolder -PathType Container){
  $galleryImages=@(Get-ChildItem -LiteralPath $galleryFolder -File |
   Where-Object {$_.Extension -in '.png','.jpg','.jpeg' -and $_.BaseName -notmatch 'mockup'} |
   Sort-Object Name |
   Group-Object BaseName | ForEach-Object {
    $_.Group | Sort-Object @{Expression={if($_.Extension -eq '.png'){0}else{1}}} | Select-Object -First 1
   })
 }
 $galleryPanel=$null
 $galleryLogo=$null
 $mainArt=$null
 if($galleryImages.Count){
  $logoArt=$galleryImages | Where-Object {$_.BaseName -match '^logo$|09_04_36 PM$'} | Select-Object -First 1
  $covers=@($galleryImages | Where-Object {$_.FullName -ne $logoArt.FullName})
  $mainArt=$covers | Where-Object {$_.BaseName -match '^cover$|09_03_36 PM$'} | Select-Object -First 1
  if(!$mainArt -and $covers.Count){$mainArt=$covers[0]}
  if($mainArt){
   try{$cover.Image=Read-LauncherArtwork $mainArt.FullName}catch{Write-Verbose $_.Exception.Message}
  }
  $headerHeight=0
  if($logoArt){
   $galleryLogo=New-Object Windows.Forms.PictureBox
   $galleryLogo.SetBounds(20,20,640,86)
   $galleryLogo.SizeMode='Zoom'
   $galleryLogo.BackColor=[Drawing.Color]::White
   Set-LauncherCorners $galleryLogo 10
   try{$galleryLogo.Image=Read-LauncherArtwork $logoArt.FullName}catch{Write-Verbose $_.Exception.Message}
   $form.Controls.Add($galleryLogo)
   $headerHeight=94
  }
  $cover.SetBounds(20,(20+$headerHeight),222,(412-$headerHeight))
  Set-LauncherCorners $cover 10
  $galleryPanel=New-Object Windows.Forms.Panel
  $galleryPanel.SetBounds(250,(20+$headerHeight),410,(412-$headerHeight))
  $galleryPanel.BackColor=[Drawing.Color]::White
  Set-LauncherCorners $galleryPanel 10
  $form.Controls.Add($galleryPanel)
  $galleryHeading=New-Object Windows.Forms.Label
  $galleryHeading.Text='Artwork'
  $galleryHeading.SetBounds(10,10,380,23)
  $galleryPanel.Controls.Add($galleryHeading)
  $tiles=@($covers | Where-Object {$_.FullName -ne $mainArt.FullName} | Select-Object -First 8)
  $tileHeight=[int][Math]::Floor(($galleryPanel.Height-48)/2)
  for($i=0;$i -lt $tiles.Count;$i++){
   $tile=New-Object Windows.Forms.PictureBox
   $row=[int][Math]::Floor($i/4)
   $columns=if($row -eq 0){4}else{[Math]::Max(3,$tiles.Count-4)}
   $width=[int][Math]::Floor(400/$columns)
   $tile.SetBounds((8+$width*($i%4)),(36+($tileHeight+5)*$row),($width-7),$tileHeight)
   $tile.SizeMode='Zoom'
   Set-LauncherCorners $tile 6
   try{$tile.Image=Read-LauncherArtwork $tiles[$i].FullName}catch{Write-Verbose $_.Exception.Message}
   $galleryPanel.Controls.Add($tile)
  }
 }

 $coverPath=Join-Path $store 'launcher-cover.jpg'
 function Refresh-PortableCover {
  if(($mainArt -and $cover.Image) -or !(Test-Path -LiteralPath $coverPath -PathType Leaf)){return}
  $stream=[IO.File]::OpenRead($coverPath)
  try {
   $image=[Drawing.Image]::FromStream($stream)
   try {$copy=[Drawing.Bitmap]::new($image)} finally {$image.Dispose()}
  } finally {$stream.Dispose()}
  $old=$cover.Image
  $cover.Image=$copy
  if($old){$old.Dispose()}
 }
 try{Refresh-PortableCover}catch{Write-Verbose $_.Exception.Message}
 function Set-OriginalGameArtwork([string]$executable){
  if($mainArt -and $cover.Image){return}
  $originalCover=Join-Path (Split-Path -Parent $executable) 'manual/image/title.jpg'
  if(!(Test-Path -LiteralPath $originalCover -PathType Leaf)){return}
  # Personal artwork stays in the user's local profile.
  $image=[Drawing.Image]::FromFile($originalCover)
  $pending=$coverPath+'.'+[guid]::NewGuid().ToString('N')
  try {
   [IO.File]::Copy($originalCover,$pending)
   if([IO.File]::Exists($coverPath)){[IO.File]::Replace($pending,$coverPath,[NullString]::Value)}
   else{[IO.File]::Move($pending,$coverPath)}
  }finally{$image.Dispose();[IO.File]::Delete($pending)}
  Refresh-PortableCover
 }

 $heading=New-Object Windows.Forms.Label
 $heading.Text='RBO-Rebuilt'
 $heading.Font=[Drawing.Font]::new('Segoe UI',26,[Drawing.FontStyle]::Bold)
 $heading.SetBounds(684,22,254,58)
 $form.Controls.Add($heading)
 $versionLabel=New-Object Windows.Forms.Label
 $versionLabel.SetBounds(686,88,177,27)
 $versionLabel.AutoEllipsis=$true
 $form.Controls.Add($versionLabel)
 $gameEdition=New-Object Windows.Forms.ComboBox
 $gameEdition.AccessibleName='Game edition'
 $gameEdition.DropDownStyle='DropDownList'
 $gameEdition.Items.AddRange([object[]]@('Base','EX3'))
 $gameEdition.SelectedIndex=0
 $gameEdition.SetBounds(869,83,69,25)
 $form.Controls.Add($gameEdition)
 $refreshPortableVersion={
  try{
   $form.Text="RBO-Rebuilt v$(Get-LauncherBuildVersion)"
   $versionLabel.Text=$form.Text
  }catch{
   $form.Text='RBO-Rebuilt'
   $versionLabel.Text='Version unavailable'
  }
 }
 $form.Add_Activated($refreshPortableVersion)
 $form.Add_Shown({[void](Start-AutomaticUpdateCheck)})
 & $refreshPortableVersion

 $settings=New-Object Windows.Forms.Button
 $settings.Text='Settings'
 $settings.Add_Click({[void]$settingsForm.ShowDialog($form)})
 $start.Text='Play'
 if($portable){
  $manage.Text='Check for Updates'
  $portableManifest=Get-Content -LiteralPath (Join-Path $root 'portable-package.json') -Raw | ConvertFrom-Json
  if($portableManifest.locally_recompiled -or $portableManifest.recompile_only){$settingsForm.Controls.Remove($manage)}
  if($portableManifest.recompile_only){$settingsForm.Controls.Remove($start)}
 }
 $recompile=New-Object Windows.Forms.Button
 $recompile.Text='Build'
 $setupSelection=@{canUpgrade=$false}
 $setupVersionKey=if($portableManifest.recompile_only){Get-RboVersionOrderKey $portableManifest.product_version}
 $versionOrder=${function:Get-RboVersionOrderKey}
 $setSetupPlayTarget={
  param([string]$path)
  $installedGame.root=$null
  $installedGame.version=$null
  $start.Enabled=$results.Enabled=$false
  $setupSelection.canUpgrade=$false
  $recompile.Text='Build'
  $recompile.Enabled=$true
  $candidate=& $findSetupInstallation $path $portableManifest.source_sha256
  if($candidate){
   $setupSelection.canUpgrade=(& $versionOrder $candidate.product_version) -lt $setupVersionKey
   $installedGame.root=$path
   $installedGame.version=$candidate.product_version
   $recompile.Enabled=$setupSelection.canUpgrade
   if($setupSelection.canUpgrade){$recompile.Text='Update'}
  }
  $start.Enabled=$results.Enabled=[bool]$installedGame.root
 }.GetNewClosure()
 $onBuildComplete={
  param($result)
  if(!$result.success){
   $status.Text=($result.message -replace '^Recompilation failed\.\s*',"Recompilation failed.`r`n`r`n")
   if($result.job){
    $status.AppendText("`r`n`r`nBuild logs:`r`n$($result.job)")
    $results.Tag=$result.job
    $results.Enabled=$true
   }
   $status.Select(0,0)
   $status.ScrollToCaret()
   return
  }
  $results.Tag=$null
  try{
   & $setSetupPlayTarget $result.output
   if($setupUpdateTarget -and $installedGame.root){$recompile.Enabled=$false}
   $status.Text=if($installedGame.root){'Build complete. Select Play to start the game.'}
                else{'Build complete. The installation could not be opened from this launcher.'}
  }catch{
   $status.Text='Build complete. Could not enable Play. '+$_.Exception.Message
  }
 }.GetNewClosure()
 $recompile.Add_Click({
  if($script:process){$status.Text='Close the game before recompiling.';return}
  try{
   if(!(Test-Path -LiteralPath $recompileScript -PathType Leaf)){
    $status.Text='Update this Portable to enable recompilation.'
    return
   }
   $source=Resolve-StoredGameExecutable $originalGameField.Text
   if(!$source){$status.Text='Select the original rbo.exe under Game folders.';return}
   if(!(Get-ExistingPickerFolder $destinationFolderField.Text)){
    $status.Text='Select an existing install location under Game folders.';return
   }
   if($portableManifest.recompile_only){SavePreferences -SetupOnly}
   if($portableManifest.recompile_only -and $env:RBO_STANDALONE_SETUP -eq '1'){
    $upgrade=[bool]$setupUpdateTarget -or $setupSelection.canUpgrade
    $status.Text=if($upgrade){'Updating your existing installation...'}else{'Recompiling your game...'}
    & $recompileScript -OriginalExecutable $source -DestinationFolder $destinationFolderField.Text -OnProgress $reportBuildProgress -OnComplete $onBuildComplete -Inline -UpdateExisting:$upgrade
    return
   }else{
    & $recompileScript -OriginalExecutable $source -DestinationFolder $destinationFolderField.Text -OnProgress $reportBuildProgress -StartWhenReady
   }
   & $refreshPortableVersion
  }catch{$status.Text=$_.Exception.Message}
 })
 $checkUpdates=$manage
 $publicReleaseMode=$portable -and ($portableManifest.recompile_only -or $portableManifest.locally_recompiled)
 if($publicReleaseMode){
  $checkUpdates=New-Object Windows.Forms.Button
  $checkUpdates.Add_Click({
   if($script:process){$status.Text='Close the game before checking for updates.';return}
   [void](Start-AutomaticUpdateCheck -Manual)
  })
 }
 if(!$portable){
  $manage.Text='Builder'
  $manage.SetBounds(254,455,250,36)
  $form.Controls.Add($manage)
  $checkUpdates=New-Object Windows.Forms.Button
  $checkUpdates.Add_Click({
   if($script:process){$status.Text='Close the game before checking for updates.';return}
   if($verifyLocalUpdate){& $verifyLocalUpdate}
   else{$status.Text='No update channel is configured for this development copy.'}
  })
 }
 $checkUpdates.Text='Check for Updates'
 $checkUpdates.Enabled=$true
 $buildHistory=New-Object Windows.Forms.Button
 $buildHistory.Text='Build History / Rollback'
 $buildHistory.Enabled=$localBuilder
 $buildHistory.Add_Click({
  if($script:process){$status.Text='Close the game before switching builds.';return}
  $historyOriginal=Resolve-StoredGameExecutable $originalGameField.Text
  try{
   & $manageScript -HistoryOnly -HistoryOwner $form -HistoryGameExecutable $historyOriginal
   & $refreshPortableVersion
  }catch{$status.Text=$_.Exception.Message}
 })
 $results.Text='View Logs'
 $primary=[Drawing.Color]::FromArgb(30,91,153)
 $secondary=[Drawing.Color]::White
 $buttons=if($portableManifest.recompile_only){@($start,$checkUpdates,$settings,$results)}
          elseif($portableManifest.locally_recompiled){@($start,$checkUpdates,$settings,$results)}
          elseif($portable){@($start,$checkUpdates,$settings,$results)}
          else{@($start,$checkUpdates,$buildHistory,$settings,$results)}
 for($i=0;$i -lt $buttons.Count;$i++){
  $button=$buttons[$i]
  $button.SetBounds(686,(120+51*$i),252,44)
  Set-LauncherButtonStyle $button $(if($i -eq 0){$primary}else{$secondary}) $(if($i -eq 0){[Drawing.Color]::White}else{$form.ForeColor})
  $form.Controls.Add($button)
 }
 function Add-HomeLabel($parent,$message,$x,$y,$width,$height){
  $label=New-Object Windows.Forms.Label
  $label.UseMnemonic=$false
  $label.Text=$message
  $label.SetBounds($x,$y,$width,$height)
  $parent.Controls.Add($label)
  return $label
 }
 function New-HomePanel($x,$y,$width,$height){
  $panel=New-Object Windows.Forms.Panel
  $panel.SetBounds($x,$y,$width,$height)
  $panel.BackColor=[Drawing.Color]::White
  Set-LauncherCorners $panel 10
  $form.Controls.Add($panel)
  return $panel
 }
 $news=New-HomePanel 20 505 446 140
 $newsTitle=Add-HomeLabel $news 'News & updates' 12 8 417 25
 $newsTitle.Font=[Drawing.Font]::new('Segoe UI',11,[Drawing.FontStyle]::Bold)
 $notesPath=if($portable){Join-Path $root 'CHANGELOG.md'}else{Join-Path $root 'docs/development/CHANGELOG.md'}
 $noNews=if($publicReleaseMode){'No release notes available.'}else{'No changelog available.'}
 $newsText=Add-HomeLabel $news $noNews 12 39 417 54
 $newsState=@{text='';worker=$null;pending=$null}
 $releaseNotesMinimum=Get-RboVersionOrderKey '0.2.9'
 function Get-VersionedReleaseNotes([string]$markdown,[string]$minimum){
  $headings=[regex]::Matches($markdown,'(?m)^##[ \t]+([^\r\n]+)')
  for($i=0;$i -lt $headings.Count;$i++){
   $heading=$headings[$i]
   if($heading.Groups[1].Value -notmatch '^\[?v?(\d+\.\d+\.\d+)\]?(?=\s|$)'){continue}
   try{$key=Get-RboVersionOrderKey $Matches[1]}catch{continue}
   if($key -lt $minimum){continue}
   $end=if($i+1 -lt $headings.Count){$headings[$i+1].Index}else{$markdown.Length}
   [pscustomobject]@{version=$key;markdown=$markdown.Substring($heading.Index,$end-$heading.Index).Trim()}
  }
 }
 function Set-NewsContent([string]$title,[string]$notes){
  if($publicReleaseMode -and !$title){
   $sections=@(Get-VersionedReleaseNotes $notes $releaseNotesMinimum | Sort-Object version)
   if(!$sections.Count){return}
   $notes=$sections.markdown -join "`n`n"
  }
  $newsState.text=$notes
  if(!$title){
   $entries=[regex]::Matches($notes,'(?m)^## (?<title>[^\r\n]+)')
   if(!$entries.Count){return}
   $entry=$entries[$entries.Count-1]
   $title=$entry.Groups['title'].Value
   $notes=$notes.Substring($entry.Index+$entry.Length)
  }
  $summary=($notes -split '\r?\n' | Where-Object {$_ -match '^\s*(?:[-*]\s+)?[^#\s]'} | Select-Object -First 1)
  $newsText.Text=$title
  if($summary){$newsText.Text+=[Environment]::NewLine+($summary -replace '^\s*[-*]\s+','').Trim()}
 }
 if(Test-Path -LiteralPath $notesPath -PathType Leaf){
  Set-NewsContent '' (Get-Content -LiteralPath $notesPath -Raw -Encoding UTF8)
 }
 $viewNotes=New-Object Windows.Forms.Button
 $viewNotes.Text='View changelog'
 $viewNotes.Enabled=[bool]$newsState.text
 $viewNotes.SetBounds(12,99,152,29)
 $news.Controls.Add($viewNotes)
 $viewNotes.Add_Click({
  $viewer=New-Object Windows.Forms.Form
  $viewer.Text='RBO-Rebuilt | Changelog'
  $viewer.StartPosition='CenterParent'
  $viewer.ClientSize=[Drawing.Size]::new(720,490)
  $notesBox=New-Object Windows.Forms.TextBox
  $notesBox.Multiline=$true;$notesBox.ReadOnly=$true;$notesBox.ScrollBars='Vertical';$notesBox.Dock='Fill'
  $notesBox.Text=$newsState.text -replace '\r?\n',[Environment]::NewLine
  $viewer.Controls.Add($notesBox)
  try{[void]$viewer.ShowDialog($form)}finally{$viewer.Dispose()}
 })
 $newsPoll=New-Object Windows.Forms.Timer
 $newsPoll.Interval=250
 $newsPoll.Add_Tick({param($sender,$eventArgs)
  if(!$newsState.pending -or !$newsState.pending.IsCompleted){return}
  $sender.Stop()
  try{
   $result=$newsState.worker.EndInvoke($newsState.pending) | Select-Object -First 1
   if($result -and $result.text){
    Set-NewsContent $result.title $result.text
    $viewNotes.Enabled=[bool]$newsState.text
   }
  }catch{Write-Verbose $_.Exception.Message}
  finally{
   if($newsState.worker){$newsState.worker.Dispose()}
   $newsState.worker=$null
   $newsState.pending=$null
  }
 })
 $form.Add_Shown({
  $newsState.worker=[PowerShell]::Create()
  [void]$newsState.worker.AddScript({
   param([string]$minimum,[string]$versionOrderSource)
   $versionOrder=[scriptblock]::Create($versionOrderSource)
   try{
    $release=Invoke-RestMethod -Uri 'https://api.github.com/repos/D4rkFl4sh/RBO-Rebuilt/releases/latest' -UserAgent 'RBO-Rebuilt' -TimeoutSec 8 -ErrorAction Stop
    if(!$release.draft -and !$release.prerelease -and $release.body){
     if(!$minimum -or ($release.tag_name -cmatch '^v(\d+\.\d+\.\d+)$' -and
        (& $versionOrder $Matches[1]) -ge $minimum)){
      $title=if($release.name){$release.name}else{$release.tag_name}
      return @{title=$title;text=$release.body}
     }
    }
   }catch{}
   if($minimum){return}
   try{
    $markdown=Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/D4rkFl4sh/RBO-Rebuilt/main/docs/development/CHANGELOG.md' -UseBasicParsing -TimeoutSec 8 -ErrorAction Stop
    $body=[Text.Encoding]::UTF8.GetString($markdown.RawContentStream.ToArray())
    return @{title='';text=$body}
   }catch{}
  }.ToString()).AddArgument($(if($publicReleaseMode){$releaseNotesMinimum})).
   AddArgument(${function:Get-RboVersionOrderKey}.ToString())
  $newsState.pending=$newsState.worker.BeginInvoke()
  $newsPoll.Start()
 })
 $folders=New-HomePanel 482 505 456 140
 $foldersTitle=Add-HomeLabel $folders 'Game folders' 12 8 340 25
 $foldersTitle.Font=[Drawing.Font]::new('Segoe UI',11,[Drawing.FontStyle]::Bold)
 $folderStore=if($portableManifest.recompile_only -and $env:RBO_STANDALONE_SETUP -eq '1'){
  Join-Path $env:LOCALAPPDATA 'RBO-Rebuilt/Setup'
 }else{$store}
 [void][IO.Directory]::CreateDirectory($folderStore)
 $folderFile=Join-Path $folderStore 'build-folders.json'
 $savedFolders=$null
 try{if(Test-Path -LiteralPath $folderFile -PathType Leaf){$savedFolders=Get-Content -LiteralPath $folderFile -Raw | ConvertFrom-Json}}catch{Write-Verbose $_.Exception.Message}
 function Get-ExistingPickerFolder([string]$path){
  if([string]::IsNullOrWhiteSpace($path)){return}
  if(Test-Path -LiteralPath $path -PathType Container -ErrorAction SilentlyContinue){return $path}
 }
 function Resolve-StoredGameExecutable([string]$path){
  if([string]::IsNullOrWhiteSpace($path)){return}
  if(Get-ExistingPickerFolder $path){$path=Join-Path $path 'rbo.exe'}
  if([IO.Path]::GetFileName($path) -ieq 'rbo.exe' -and (Test-Path -LiteralPath $path -PathType Leaf -ErrorAction SilentlyContinue)){return $path}
 }
 function Add-FolderPicker($caption,$y,$initial,[switch]$Executable){
  $null=Add-HomeLabel $folders $caption 12 $y 360 20
  $field=New-Object Windows.Forms.TextBox
  $field.SetBounds(12,($y+21),372,25)
  $field.Text=$initial
  $field.ReadOnly=$true
  $folders.Controls.Add($field)
  $pickerButton=New-Object Windows.Forms.Button
  $pickerButton.SetBounds(394,($y+19),46,28)
  $pickerButton.Text='...'
  $pickerButton.AccessibleName=$caption
  $pickerButton.Tag=@{field=$field;executable=[bool]$Executable}
  $folders.Controls.Add($pickerButton)
  $pickerButton.Add_Click({param($sender,$eventArgs)
   $field=$sender.Tag.field
   $selectExecutable=$sender.Tag.executable
   if($selectExecutable){
    $picker=New-Object Windows.Forms.OpenFileDialog
    $picker.Title='Select the original rbo.exe'
    $picker.Filter='Ragnarok Battle Offline (rbo.exe)|rbo.exe'
    $picker.CheckFileExists=$true
   }else{$picker=$null}
   try{
    if($selectExecutable){
     $initialFile=Resolve-StoredGameExecutable $field.Text
     if($initialFile){$picker.InitialDirectory=Split-Path -Parent $initialFile;$picker.FileName='rbo.exe'}
     if($picker.ShowDialog($form) -ne 'OK'){return}
     $selected=Resolve-StoredGameExecutable $picker.FileName
     if(!$selected){$status.Text='Choose the original rbo.exe.';return}
    }else{
     $initialFolder=Get-ExistingPickerFolder $field.Text
     $selected=[RboFolderPicker]::Select($form.Handle,$initialFolder,'Select install location')
     if(!$selected){return}
    }
    $field.Text=$selected
    @{original=$originalGameField.Text;destination=$destinationFolderField.Text} |
     ConvertTo-Json | Set-Content -LiteralPath $folderFile -Encoding UTF8
    if($selectExecutable){
     Set-RebuiltWindowIcon $selected
     try{Set-OriginalGameArtwork $selected}catch{Write-Verbose $_.Exception.Message}
     $status.Text='Original executable selected.'
    }elseif($portableManifest.recompile_only){
     & $setSetupPlayTarget $selected
     if($setupSelection.canUpgrade){$status.Text="Select Update to upgrade v$($installedGame.version) in this folder."}
     elseif($installedGame.root){$status.Text='Select Play to start the installed game.'}
     else{$status.Text='Select Build to recompile into this folder.'}
    }
   }catch{$status.Text='Could not save the selection. '+$_.Exception.Message}
   finally{if($picker){$picker.Dispose()}}
  })
  return $field
 }
 $folderDefault=if($portableManifest.recompile_only){''}elseif($portable){[Environment]::GetFolderPath('MyDocuments')}else{Join-Path $root 'out/f4-startup'}
 $originalPath=if($setupUpdateTarget -and $env:RBO_UPDATE_ORIGINAL){$env:RBO_UPDATE_ORIGINAL}else{$savedFolders.original}
 $originalGameField=Add-FolderPicker 'Original game (rbo.exe)' 33 (Resolve-StoredGameExecutable $originalPath) -Executable
 $recompile.SetBounds(365,5,75,25)
 Set-LauncherButtonStyle $recompile ([Drawing.Color]::FromArgb(30,91,153)) ([Drawing.Color]::White)
 $folders.Controls.Add($recompile)
 $destinationFolderField=Add-FolderPicker 'Install location' 82 $(if($setupUpdateTarget){$setupUpdateTarget}elseif($adjacentPortable){$adjacentPortable}elseif($savedFolders.destination){$savedFolders.destination}else{$folderDefault})
 if($setupUpdateTarget){
  $recompile.Text='Update'
  foreach($control in $folders.Controls){if($control.Tag -and $control.Tag.field -eq $destinationFolderField){$control.Enabled=$false}}
  $form.Add_Shown({if($originalGameField.Text){$recompile.PerformClick()}})
 }
 if($portableManifest.recompile_only -and !$setupUpdateTarget){
  try{& $setSetupPlayTarget $destinationFolderField.Text}catch{Write-Verbose $_.Exception.Message}
 }
 $buildPanel=New-HomePanel 20 657 918 45
 $initialPhase=if($installedGame.root){'Ready to play'}else{'Ready to recompile'}
 $buildPhase=Add-HomeLabel $buildPanel $initialPhase 10 11 296 24
 $buildBar=New-Object Windows.Forms.Panel
 $buildBar.SetBounds(315,11,340,21)
 $buildBar.AccessibleName='Progreso de recompilacion'
 $buildBar.BackColor=$buildPanel.BackColor
 $buildBar.Tag=0
 $buildBar.Add_Paint({param($sender,$paint)
  if(!$sender.Parent){return}
  $paint.Graphics.Clear($sender.Parent.BackColor)
  $paint.Graphics.SmoothingMode='AntiAlias'
  $w=$sender.ClientSize.Width
  $h=$sender.ClientSize.Height
  $track=New-LauncherRoundedPath $w $h 8
  $trackBrush=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(222,238,250))
  $fillBrush=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(50,119,171))
  try{
   $paint.Graphics.FillPath($trackBrush,$track)
   $width=[int][Math]::Round(($w-1)*[int]$sender.Tag/100)
   if($width -gt 0){
    $paint.Graphics.SetClip($track)
    if($width -gt 4){
     $fill=New-LauncherRoundedPath ($width+1) $h ([int][Math]::Min(8,[Math]::Floor(($width-1)/2)))
     try{$paint.Graphics.FillPath($fillBrush,$fill)}finally{$fill.Dispose()}
    }else{$paint.Graphics.FillRectangle($fillBrush,0,0,$width,$h)}
    $paint.Graphics.ResetClip()
   }
  }finally{$track.Dispose();$trackBrush.Dispose();$fillBrush.Dispose()}
 })
 $buildPanel.Controls.Add($buildBar)
 $buildPercent=Add-HomeLabel $buildPanel '0 %' 663 11 51 24
 $buildEta=Add-HomeLabel $buildPanel 'ETA --' 717 11 194 24
 $reportBuildProgress={
  param([int]$percent,[string]$phase,[string]$eta)
  $buildBar.Tag=[Math]::Min(100,[Math]::Max(0,$percent))
  $buildBar.AccessibleDescription="$percent %"
  $buildBar.Invalidate()
  $buildPhase.Text=if($phase -match '^Recompilation failed\b'){'Build stopped. See Status.'}else{$phase}
  $buildPercent.Text="$percent %"
  $buildEta.Text=if($eta){$eta -replace '^(Approx\. remaining: |Restan aprox\. )','ETA '}else{'ETA --'}
 }.GetNewClosure()
 $statusTop=120+51*$buttons.Count+8
 $statusTitle=Add-HomeLabel $form 'Status' 686 $statusTop 252 25
 $statusTitle.Font=[Drawing.Font]::new('Segoe UI',10,[Drawing.FontStyle]::Bold)
 $status.SetBounds(686,($statusTop+27),252,(483-$statusTop-27))
 $status.Text=if($setupUpdateTarget){'Select your original game to update this Portable.'}
              elseif($setupSelection.canUpgrade){"Select Update to upgrade v$($installedGame.version) in this folder."}
              elseif($installedGame.root){'Select Play to start the installed game.'}
              elseif($portableManifest.recompile_only){'Select your original game and a destination, then select Build.'}
              elseif($preferencesRecovered){'A copy of the invalid settings was saved.'}
              elseif($portable){'Select Play to launch the game.'}
              else{'Ready to play.'}
 $form.Controls.Add($status)
 $form.AcceptButton=if($portableManifest.recompile_only -and !$installedGame.root){$recompile}else{$start}

 function Draw-HomeFrame($graphics,[int]$left,[int]$top,[int]$w,[int]$h){
  $state=$graphics.Save()
  $graphics.TranslateTransform($left,$top)
  $graphics.SmoothingMode='AntiAlias'
  $path=New-LauncherRoundedPath $w $h 10
  $edge=[Drawing.Pen]::new([Drawing.Color]::FromArgb(114,186,236))
  $detail=[Drawing.Pen]::new([Drawing.Color]::FromArgb(156,210,247))
  try{
   $graphics.FillPath([Drawing.Brushes]::White,$path)
   $graphics.DrawPath($edge,$path)
   foreach($corner in @(@(1,1),@(-1,1),@(-1,-1),@(1,-1))){
    $sx,$sy=$corner
    $x=if($sx -eq 1){5}else{$w-6}
    $y=if($sy -eq 1){5}else{$h-6}
    $graphics.DrawLines($detail,[Drawing.Point[]]@(
     [Drawing.Point]::new($x,($y+11*$sy)),
     [Drawing.Point]::new($x,($y+5*$sy)),
     [Drawing.Point]::new(($x+5*$sx),$y),
     [Drawing.Point]::new(($x+11*$sx),$y)))
   }
  }finally{$path.Dispose();$edge.Dispose();$detail.Dispose();$graphics.Restore($state)}
 }
 foreach($panel in @($news,$folders,$buildPanel)){
  $panel.Add_Paint({param($sender,$paint)
   if(!$sender.Parent){return}
   $paint.Graphics.Clear($sender.Parent.BackColor)
   Draw-HomeFrame $paint.Graphics 0 0 $sender.ClientSize.Width $sender.ClientSize.Height
  })
 }
 $heading.BackColor=$versionLabel.BackColor=$status.BackColor=[Drawing.Color]::White

 $homeContent=New-Object Windows.Forms.Panel
 $homeContent.SetBounds(1,38,($form.ClientSize.Width-2),($form.ClientSize.Height-39))
 $homeContent.Anchor='Top,Bottom,Left,Right'
 $homeContent.AutoScroll=$true
 $homeContent.BackColor=$form.BackColor
 $homeLayout=@{x=0;sx=1.;sy=1.}
 $homeContent.Add_Paint({param($sender,$paint)
  $offset=$sender.AutoScrollPosition
  Draw-HomeFrame $paint.Graphics ($offset.X+$homeLayout.x+12*$homeLayout.sx) ($offset.Y+12*$homeLayout.sy) (656*$homeLayout.sx) (428*$homeLayout.sy)
  Draw-HomeFrame $paint.Graphics ($offset.X+$homeLayout.x+674*$homeLayout.sx) ($offset.Y+12*$homeLayout.sy) (276*$homeLayout.sx) (483*$homeLayout.sy)
 })
 $existing=@($form.Controls)
 foreach($control in $existing){$homeContent.Controls.Add($control)}
 $form.Controls.Add($homeContent)
 function Get-HomeLayoutItems($parent){
  foreach($control in $parent.Controls){
   [pscustomobject]@{control=$control;bounds=$control.Bounds;rounded=($null -ne $control.Region);topLevel=($parent -eq $homeContent)}
   Get-HomeLayoutItems $control
  }
 }
 $homeItems=@(Get-HomeLayoutItems $homeContent)
 $headingSize=$heading.Font.Size
 function Update-HomeLayout {
  if($homeContent.ClientSize.Width -lt 80 -or $homeContent.ClientSize.Height -lt 60){return}
  $scrollWidth=if($homeContent.ClientSize.Height -lt 717){[Windows.Forms.SystemInformation]::VerticalScrollBarWidth}else{0}
  $width=[Math]::Min(1440,$homeContent.ClientSize.Width-$scrollWidth)
  $height=[Math]::Max(717,[Math]::Min(1000,$homeContent.ClientSize.Height))
  $homeLayout.x=[int][Math]::Max(0,[Math]::Floor(($homeContent.ClientSize.Width-$scrollWidth-$width)/2))
  $homeLayout.sx=$width/960.
  $homeLayout.sy=$height/717.
  $scroll=$homeContent.AutoScrollPosition
  $homeContent.SuspendLayout()
  try{
   $homeContent.AutoScrollMinSize=[Drawing.Size]::new(0,$height)
   $scroll=$homeContent.AutoScrollPosition
   foreach($item in $homeItems){
    $b=$item.bounds
    $x=$b.X*$homeLayout.sx
    $y=$b.Y*$homeLayout.sy
    if($item.topLevel){$x+=$homeLayout.x+$scroll.X;$y+=$scroll.Y}
    $item.control.SetBounds($x,$y,($b.Width*$homeLayout.sx),($b.Height*$homeLayout.sy))
    if($item.rounded){Set-LauncherCorners $item.control 8}
    $item.control.Invalidate()
   }
   $fontSize=$headingSize*[Math]::Min(1.,$homeLayout.sx)
   if([Math]::Abs($heading.Font.Size-$fontSize) -gt 0.1){
    if($dashboardHeadingFont){$dashboardHeadingFont.Dispose()}
    $script:dashboardHeadingFont=[Drawing.Font]::new('Segoe UI',[single]$fontSize,[Drawing.FontStyle]::Bold)
    $heading.Font=$dashboardHeadingFont
   }
  }finally{$homeContent.ResumeLayout($true)}
  $homeContent.Invalidate()
 }
 $homeContent.Add_SizeChanged({Update-HomeLayout})
 Update-HomeLayout

 $caption=New-Object Windows.Forms.Panel
 $caption.Dock='Top'
 $caption.Height=37
 $caption.BackColor=[Drawing.Color]::FromArgb(50,119,171)
 $form.BackColor=[Drawing.Color]::FromArgb(114,186,236)
 $form.Controls.Add($caption)
 $caption.BringToFront()
 $captionText=New-Object Windows.Forms.Label
 $captionText.Text='RBO-Rebuilt  '+[char]0x2022+'  Launcher'
 $captionText.ForeColor=[Drawing.Color]::White
 $captionText.Font=[Drawing.Font]::new('Segoe UI',12,[Drawing.FontStyle]::Bold)
 $captionText.SetBounds(14,7,305,25)
 $caption.Controls.Add($captionText)
 $switchWindowSize={
  if($form.WindowState -eq 'Maximized'){$form.WindowState='Normal'}
  else{$form.UseMonitorWorkArea();$form.WindowState='Maximized'}
 }
 $dragCaption={param($sender,$mouse)
  if($mouse.Button -eq 'Left'){
   if($mouse.Clicks -eq 2){& $switchWindowSize}
   elseif($form.WindowState -ne 'Maximized'){[RboWindowChrome]::BeginDrag($form)}
  }
 }
 $caption.Add_MouseDown($dragCaption)
 $captionText.Add_MouseDown($dragCaption)
 $captionActions=@(
  @{symbol=[string][char]0x2212;name='Minimize';action={$form.WindowState='Minimized'}},
  @{symbol=[string][char]0x25a1;name='Maximize or restore';action={& $switchWindowSize}},
  @{symbol=[string][char]0x00d7;name='Close';action={$form.Close()}}
 )
 foreach($action in $captionActions){
  $captionButton=New-Object Windows.Forms.Button
  $captionButton.Text=$action.symbol
  $captionButton.AccessibleName=$action.name
  $captionButton.Dock='Right'
  $captionButton.Width=42
  $captionButton.Font=[Drawing.Font]::new('Segoe UI',12)
  $captionButton.ForeColor=[Drawing.Color]::White
  $captionButton.BackColor=$caption.BackColor
  $captionButton.FlatStyle='Flat'
  $captionButton.FlatAppearance.BorderSize=0
  $captionButton.FlatAppearance.MouseOverBackColor=if($action.name -eq 'Close'){[Drawing.Color]::FromArgb(170,45,55)}else{[Drawing.Color]::FromArgb(68,142,193)}
  $captionButton.Add_Click($action.action)
  $caption.Controls.Add($captionButton)
 }
}

try{
 if($ValidateLayout){
  $expectedPrimary=$start
  if($portableManifest.recompile_only -and $start.Enabled -ne [bool]$installedGame.root){
   throw 'Play must reflect whether a verified installation is selected.'
  }
  $expectsUpdate=$portable -and !$portableManifest.recompile_only -and !$portableManifest.locally_recompiled
  if($portable -and ($expectedPrimary.FindForm() -ne $form -or $resolution.FindForm() -ne $settingsForm -or
      ($expectsUpdate -and $manage.FindForm() -ne $form))){
   throw 'La ventana portable no conserva los controles esperados.'
  }
  if($portable -and (Test-Path -LiteralPath $coverPath -PathType Leaf) -and !$cover.Image){
   throw 'No se pudo cargar la imagen local del launcher.'
  }
  if($reportBuildProgress -and ($recompile.FindForm() -ne $form -or
      ((($expectsUpdate -or $publicReleaseMode) -and $checkUpdates.FindForm() -ne $form) -or ($localBuilder -and $buildHistory.FindForm() -ne $form) -or ($portable -and $buildHistory.FindForm() -eq $form)))){
   throw 'La pantalla principal no contiene las acciones separadas.'
  }
  if($reportBuildProgress){
   $originalApiIndex=$graphicsApi.SelectedIndex
   $graphicsApi.SelectedIndex=1
   if($gpuAdapter.FindForm() -ne $settingsForm -or $gpuAdapter.Enabled){throw 'The GPU selector must be disabled for Direct3D 9.'}
   $graphicsApi.SelectedIndex=2
   if(!$gpuAdapter.Enabled -or $gpuAdapter.Items.Count -ne $detectedGpus.Count -or $gpuAdapter.SelectedIndex -lt 0){
    throw 'The GPU selector does not match the detected adapters.'
   }
   $graphicsApi.SelectedIndex=$originalApiIndex
   $initialSize=$form.ClientSize
   foreach($size in @([Drawing.Size]::new(820,640),[Drawing.Size]::new(1600,940))){
    $form.ClientSize=$size
    Update-HomeLayout
    if($folders.Right -gt $homeContent.ClientSize.Width -or
       $news.Bounds.IntersectsWith($folders.Bounds) -or
       $status.Top -le $results.Bottom -or !$status.Multiline -or !$status.ReadOnly){
     throw "Launcher controls overlap or do not fit at $size."
    }
   }
   $form.ClientSize=$initialSize
   Update-HomeLayout
   $originalBrowser=@($folders.Controls | Where-Object {$_.AccessibleName -eq 'Original game (rbo.exe)'})
   if($foldersTitle.Bounds.IntersectsWith($recompile.Bounds)){throw 'Game folders overlaps Build.'}
   if($originalBrowser.Count -ne 1 -or !$originalBrowser[0].Tag.executable -or $recompile.Parent -ne $folders){
    throw 'Game folders must contain an executable picker and the Build action.'
   }
   if((Get-ExistingPickerFolder '') -or (Get-ExistingPickerFolder ' ') -or
       (Get-ExistingPickerFolder (Join-Path $root ([guid]::NewGuid().ToString('N')))) -or
       (Get-ExistingPickerFolder $root) -ne $root){
    throw 'Folder picker rejected an empty or valid starting folder.'
   }
   & $reportBuildProgress 68 'Compiling' 'Restan aprox. 00:00:42'
   Set-PrimaryAction '9.0.0'
   if($start.Text -ne 'Update' -or $checkUpdates.Text -ne 'Check for Updates'){throw 'Automatic update action is invalid.'}
   Set-PrimaryAction $null
   if($start.Text -ne 'Play' -or $checkUpdates.Text -ne 'Check for Updates'){throw 'Actions did not reset after the update cleared.'}
   if($buildBar.Tag -ne 68 -or $buildPercent.Text -ne '68 %' -or $buildEta.Text -ne 'ETA 00:00:42'){
    throw 'La pantalla principal no refleja el progreso recibido.'
   }
   & $reportBuildProgress 90 'Recompilation failed. A required installer file is missing.' ''
   if($buildPhase.Text -ne 'Build stopped. See Status.'){throw 'The progress bar displayed full error details.'}
  }
  Write-Output 'Launcher layout initialized without showing a window.'
 }else{
  $timer.Start()
  [void]$form.ShowDialog()
 }
}finally{
 $timer.Stop()
 $timer.Dispose()
 $updatePoll.Stop()
 $updatePoll.Dispose()
 $downloadPoll.Stop()
 $downloadPoll.Dispose()
 if($publicDownload.worker){$publicDownload.worker.Dispose()}
 if($newsPoll){$newsPoll.Stop();$newsPoll.Dispose()}
 if($newsState -and $newsState.worker){$newsState.worker.Dispose()}
 if($previewedUpdate.worker){$previewedUpdate.worker.Dispose()}
 if($cover -and $cover.Image){$cover.Image.Dispose()}
 if($galleryLogo -and $galleryLogo.Image){$galleryLogo.Image.Dispose()}
 if($galleryPanel){foreach($tile in $galleryPanel.Controls){if($tile -is [Windows.Forms.PictureBox] -and $tile.Image){$tile.Image.Dispose()}}}
 if($settingsForm){$settingsForm.Dispose()}
 $form.Dispose()
 if($dashboardHeadingFont){$dashboardHeadingFont.Dispose()}
}
