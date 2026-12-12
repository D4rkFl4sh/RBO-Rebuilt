# Executed in launcher scope as a modal dialog. Never pass credentials on a command line.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$library=Join-Path $PSScriptRoot 'tester_update.ps1'
. $library
try{$origin=Get-RboUpdateOrigin $root}
catch{[void][Windows.Forms.MessageBox]::Show($form,'Hay un error','RBO-Native');return}
$dialog=New-Object Windows.Forms.Form
$dialog.Text='RBO-Native | Testing'
$dialog.ClientSize=New-Object Drawing.Size(490,194)
$dialog.FormBorderStyle='FixedDialog';$dialog.MaximizeBox=$false;$dialog.StartPosition='CenterParent'
$label=New-Object Windows.Forms.Label
$label.SetBounds(14,12,460,46);$label.Text="Credencial personal de tester para $origin"
$inputBox=New-Object Windows.Forms.TextBox
$inputBox.SetBounds(14,61,460,24);$inputBox.UseSystemPasswordChar=$true
$install=New-Object Windows.Forms.Button
$install.SetBounds(14,93,190,29);$install.Text='Buscar y actualizar'
$note=New-Object Windows.Forms.Label
$note.SetBounds(14,133,460,56);$note.Text='La credencial no se guarda. No uses tu contrasena ni un token de GitHub.'
$dialog.Controls.AddRange(@($label,$inputBox,$install,$note));$dialog.AcceptButton=$install
$github=$origin -ceq 'https://github.com/D4rkFl4sh/RBO-Native-Updates'
if($github){
    $inputBox.Visible=$false
    $label.Text='Buscando actualizaciones de RBO-Native en GitHub...'
    $label.SetBounds(14,12,460,26)
    $note.SetBounds(14,48,460,85)
    $install.SetBounds(14,145,190,29)
    $install.Text='Volver a comprobar'
    $dialog.Add_Shown({$install.PerformClick()})
}
$work=@{}
$poll=New-Object Windows.Forms.Timer;$poll.Interval=250
$install.Add_Click({
    if($work.pending){return}
    if($github){$label.Text='Buscando actualizaciones de RBO-Native en GitHub...'}elseif(-not $inputBox.Text){return}
    if(-not $github){
        $work.secret=ConvertTo-SecureString $inputBox.Text -AsPlainText -Force
        $inputBox.Clear()
    }
    $inputBox.Enabled=$false;$install.Enabled=$false
    $note.Text='Consultando la version disponible...'
    $work.decision=[hashtable]::Synchronized(@{})
    $work.ps=[PowerShell]::Create()
    [void]$work.ps.AddScript('param($lib,$root,$secret,$origin,$decision) . $lib; Install-RboUpdate $root $secret $origin $decision').AddArgument($library).AddArgument($root).AddArgument($work.secret).AddArgument($origin).AddArgument($work.decision)
    $work.pending=$work.ps.BeginInvoke()
    $poll.Start()
})
$poll.Add_Tick({
    if($work.decision.ask -and $null -eq $work.decision.answer){
        $poll.Stop()
        $yes=$false
        try{
            $yes=[Windows.Forms.MessageBox]::Show($dialog,'Versión Nueva disponible, ¿Actualizar?','RBO-Native','YesNo','Question') -eq [Windows.Forms.DialogResult]::Yes
            if($yes){$note.Text='Descargando y verificando...'}
        }finally{$work.decision.answer=$yes;$poll.Start()}
    }
    if(-not $work.pending.IsCompleted){return}
    $poll.Stop()
    try {
        $result=$work.ps.EndInvoke($work.pending)
        if($work.ps.HadErrors -or -not $result.Count){throw 'Sin respuesta del actualizador.'}
        $note.Text=[string]$result[-1]
    }catch{$note.Text='Hay un error'}
    finally{if($github){$label.Text='Actualizaciones de RBO-Native'};$work.ps.Dispose();if($work.secret){$work.secret.Dispose()};$work.Clear();$inputBox.Enabled=$true;$install.Enabled=$true}
})
$dialog.Add_FormClosing({param($sender,$e)if($work.pending){$e.Cancel=$true}})
try{[void]$dialog.ShowDialog($form)}finally{$poll.Dispose();$dialog.Dispose()}
