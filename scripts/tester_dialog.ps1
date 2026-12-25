# Executed in launcher scope as a modal dialog. Never pass credentials on a command line.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$library=Join-Path $PSScriptRoot 'tester_update.ps1'
. $library
try{$origin=Get-RboUpdateOrigin $root}
catch{[void][Windows.Forms.MessageBox]::Show($form,'Could not check for updates.','RBO-Rebuilt');return}
$dialog=New-Object Windows.Forms.Form
$dialog.Text='RBO-Rebuilt | Testing'
$dialog.ClientSize=New-Object Drawing.Size(490,194)
$dialog.FormBorderStyle='FixedDialog';$dialog.MaximizeBox=$false;$dialog.StartPosition='CenterParent'
$label=New-Object Windows.Forms.Label
$label.SetBounds(14,12,460,46);$label.Text="Tester credential for $origin"
$inputBox=New-Object Windows.Forms.TextBox
$inputBox.SetBounds(14,61,460,24);$inputBox.UseSystemPasswordChar=$true
$install=New-Object Windows.Forms.Button
$install.SetBounds(14,93,190,29);$install.Text='Check and Update'
$note=New-Object Windows.Forms.Label
$note.SetBounds(14,133,460,56);$note.Text='Your credential is not saved. Do not use your password or a GitHub token.'
$dialog.Controls.AddRange(@($label,$inputBox,$install,$note));$dialog.AcceptButton=$install
$github=$origin -ceq 'https://github.com/D4rkFl4sh/RBO-Native-Updates'
if($github){
    $inputBox.Visible=$false
    $label.Text='Checking GitHub for RBO-Rebuilt updates...'
    $label.SetBounds(14,12,460,26)
    $note.SetBounds(14,48,460,85)
    $install.SetBounds(14,145,190,29)
    $install.Text='Check Again'
    $dialog.Add_Shown({$install.PerformClick()})
}
$work=@{}
$poll=New-Object Windows.Forms.Timer;$poll.Interval=250
$install.Add_Click({
    if($work.pending){return}
    if($github){$label.Text='Checking GitHub for RBO-Rebuilt updates...'}elseif(-not $inputBox.Text){return}
    if(-not $github){
        $work.secret=ConvertTo-SecureString $inputBox.Text -AsPlainText -Force
        $inputBox.Clear()
    }
    $inputBox.Enabled=$false;$install.Enabled=$false
    $note.Text='Checking available versions...'
    $work.decision=[hashtable]::Synchronized(@{})
    $work.ps=[PowerShell]::Create()
    [void]$work.ps.AddScript('param($lib,$root,$secret,$origin,$decision) . $lib; Install-RboUpdate $root $secret $origin $decision').AddArgument($library).AddArgument($root).AddArgument($work.secret).AddArgument($origin).AddArgument($work.decision)
    $work.clock=[Diagnostics.Stopwatch]::StartNew()
    if($reportBuildProgress){& $reportBuildProgress 0 'Checking for updates' ''}
    $work.pending=$work.ps.BeginInvoke()
    $poll.Start()
})
$poll.Add_Tick({
    if($work.decision.ask -and $null -eq $work.decision.answer){
        $poll.Stop()
        $work.clock.Stop()
        $yes=$false
        try{
            $yes=[Windows.Forms.MessageBox]::Show($dialog,'A new version is available. Update now?','RBO-Rebuilt','YesNo','Question') -eq [Windows.Forms.DialogResult]::Yes
            if($yes){$note.Text='Downloading and verifying...'}
        }finally{$work.clock.Restart();$work.decision.answer=$yes;$poll.Start()}
    }
    if($reportBuildProgress -and $work.decision.progress){
        $step=$work.decision.progress
        $eta=''
        if($work.decision.answer -and $step.percent -gt 15){
            $seconds=[math]::Ceiling($work.clock.Elapsed.TotalSeconds*(100-$step.percent)/($step.percent-15))
            $eta='ETA ~'+[TimeSpan]::FromSeconds([math]::Max(1,$seconds)).ToString('hh\:mm\:ss')
        }
        & $reportBuildProgress $step.percent $step.phase $eta
    }
    if(-not $work.pending.IsCompleted){return}
    $poll.Stop()
    try {
        $result=$work.ps.EndInvoke($work.pending)
        if($work.ps.HadErrors -or -not $result.Count){throw 'No response from the updater.'}
        $note.Text=[string]$result[-1]
        if($reportBuildProgress){
            $done=if($note.Text -eq 'Update canceled.'){0}else{100}
            & $reportBuildProgress $done ($note.Text -replace ' \(Testing .*','') ''
        }
    }catch{
        $note.Text='Update failed. Check your connection and try again.'
        if($reportBuildProgress){& $reportBuildProgress 0 'Update failed' ''}
    }
    finally{if($github){$label.Text='RBO-Rebuilt Updates'};$work.ps.Dispose();if($work.secret){$work.secret.Dispose()};$work.Clear();$inputBox.Enabled=$true;$install.Enabled=$true}
})
$dialog.Add_FormClosing({param($sender,$e)if($work.pending){$e.Cancel=$true}})
try{[void]$dialog.ShowDialog($form)}finally{$poll.Dispose();$dialog.Dispose()}
