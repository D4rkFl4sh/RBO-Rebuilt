# Extract separately. Select an existing Portable if the patch is outside it.
param([string]$Destination)
$ErrorActionPreference='Stop'
if(!$Destination){
    $Destination=$PSScriptRoot
    if(!(Test-Path -LiteralPath "$Destination/portable-package.json")){
        Add-Type -AssemblyName System.Windows.Forms
        $picker=New-Object Windows.Forms.FolderBrowserDialog
        $picker.Description='Selecciona la carpeta Portable que contiene RBO-Rebuilt.exe'
        $picker.ShowNewFolderButton=$false
        try{
            if($picker.ShowDialog() -ne 'OK'){return}
            $Destination=$picker.SelectedPath
        }finally{$picker.Dispose()}
    }
}
$root=(Resolve-Path -LiteralPath $Destination).Path
$manifest=Join-Path $root 'portable-package.json'
$lease=[IO.File]::Open("$root/UserData/.session.lock",'OpenOrCreate','ReadWrite','None')
$changed=New-Object Collections.Stack
$nonce=[guid]::NewGuid().ToString('N')
$next="$manifest.$nonce"
try{
    $package=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
    if($package.schema_version -ne 1 -or !$package.files -or
       (Get-FileHash -LiteralPath "$root/Runtime/rbo-bounded-init.exe").Hash -ne $package.runtime_sha256){throw 'Portable incompatible.'}
    $entries=Get-Content -LiteralPath "$PSScriptRoot/inventory.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $seen=@{}
    foreach($entry in $entries){
        $name=$entry.path
        if($name -cnotmatch '^(scripts/(rbo_launcher|tester_dialog|tester_update|github_testing)\.ps1|Updater/(rbo-update\.exe|shared_ed25519(\.pub)?|update-policy\.json|update-public\.blob|Git/[a-zA-Z0-9_./+ @()-]+))$' -or
           $name.Contains('..') -or $seen.ContainsKey($name)){throw 'Ruta de parche no valida.'}
        $seen[$name]=$true
        $file=Join-Path $PSScriptRoot "payload/$name"
        if((Get-FileHash -LiteralPath $file).Hash -ne $entry.sha256){throw "Parche incompleto: $name"}
        $target=Join-Path $root $name
        for($dir=$target;$dir -ne $root;$dir=Split-Path -Parent $dir){
            if((Test-Path -LiteralPath $dir) -and ((Get-Item -LiteralPath $dir -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Ruta vinculada.'}
        }
        if($name -eq 'Updater/update-public.blob' -and (Test-Path -LiteralPath $target) -and
           (Get-FileHash -LiteralPath $target).Hash -ne $entry.sha256){throw 'Firma de canal distinta.'}
    }
    if(!$seen['Updater/Git/cmd/git.exe'] -and !(Test-Path -LiteralPath "$root/Updater/Git/cmd/git.exe" -PathType Leaf)){throw 'Este Portable necesita el parche con Git incluido.'}
    $package.files=@($package.files | Where-Object {!$seen.ContainsKey($_.path)})+@($entries)
    [IO.File]::WriteAllText($next,($package|ConvertTo-Json -Depth 30),[Text.UTF8Encoding]::new($false))
    foreach($entry in $entries){
        $target=Join-Path $root $entry.path
        $exists=Test-Path -LiteralPath $target
        if($exists -and (Get-FileHash -LiteralPath $target).Hash -eq $entry.sha256){continue}
        [void][IO.Directory]::CreateDirectory((Split-Path -Parent $target))
        $stage="$target.$nonce.new"
        try{
            [IO.File]::Copy((Join-Path $PSScriptRoot ('payload/'+$entry.path)),$stage)
            if($exists){[IO.File]::Replace($stage,$target,"$target.$nonce.bak")}
            else{[IO.File]::Move($stage,$target)}
            $changed.Push(@{path=$target;prior=$exists})
        }finally{[IO.File]::Delete($stage)}
    }
    [IO.File]::Replace($next,$manifest,"$manifest.$nonce.bak")
}catch{
    while($changed.Count){
        $item=$changed.Pop()
        if($item.prior){[IO.File]::Replace(($item.path+".$nonce.bak"),$item.path,"$($item.path).$nonce.failed");[IO.File]::Delete("$($item.path).$nonce.failed")}
        else{[IO.File]::Delete($item.path)}
    }
    throw
}finally{$lease.Dispose();[IO.File]::Delete($next)}
foreach($item in $changed){if($item.prior){[IO.File]::Delete("$($item.path).$nonce.bak")}}
[IO.File]::Delete("$manifest.$nonce.bak")
Write-Host 'Launcher actualizado. Abre RBO-Native y pulsa Actualizar.'
