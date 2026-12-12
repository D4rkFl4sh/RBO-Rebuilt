param([Parameter(Mandatory = $true)][string]$Updater)
$ErrorActionPreference = 'Stop'
$Updater = (Resolve-Path -LiteralPath $Updater).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('rbo-update-' + [guid]::NewGuid().ToString('N'))
$source = Join-Path $root 'source'
$store = Join-Path $root 'store'
$null = New-Item -ItemType Directory -Path $source, $store
try {
    $signer = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'))
    $public = $signer.ExportParameters($false)
    $key = Join-Path $root 'public.blob'
    [IO.File]::WriteAllBytes($key, [byte[]]([BitConverter]::GetBytes([uint32]827540293) + [BitConverter]::GetBytes([uint32]32) + $public.Q.X + $public.Q.Y))
    $manifestPath = Join-Path $source 'manifest.json'
    $signaturePath = Join-Path $source 'manifest.sig'
    $payload = Join-Path $source 'fixture.txt'
    [IO.File]::WriteAllText($payload, 'Synthetic update data')
    $manifest = [ordered]@{
        schema_version = 1
        channel = 'testing'
        target = 'windows-x86_64'
        sequence = 2
        version = '0.1.25'
        source_commit = ('a' * 40)
        launcher_version = '0.1.25'
        core_version = '0.1.25'
        tools_version = '0.1.25'
        dependencies_version = '1.0.0'
        minimum_launcher = '0.1.25'
        rebuild_required = $true
        notes = 'Synthetic, local only'
        files = @(@{
            name='fixture.txt'; component='tools'; size=(Get-Item -LiteralPath $payload).Length
            sha256=(Get-FileHash -LiteralPath $payload).Hash.ToLowerInvariant()
        })
    }
    function Write-SignedManifest {
        $body = [Text.Encoding]::UTF8.GetBytes(($manifest | ConvertTo-Json -Depth 4))
        [IO.File]::WriteAllBytes($manifestPath, $body)
        [IO.File]::WriteAllBytes($signaturePath, $signer.SignData($body,
            [Security.Cryptography.HashAlgorithmName]::SHA256,
            [Security.Cryptography.DSASignatureFormat]::IeeeP1363FixedFieldConcatenation))
    }
    function Assert-Rejected([int]$Installed, [string]$Launcher) {
        & $Updater stage $source $store $key $Installed $Launcher 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0) { throw 'Invalid update was accepted' }
        if (Get-ChildItem -LiteralPath $store -Force -Filter '*.partial') { throw 'Failed staging left a partial directory' }
    }
    Write-SignedManifest
    & $Updater stage $source $store $key 1 '0.1.25'
    if ($LASTEXITCODE -ne 0) { throw 'Valid update was rejected' }
    $valid = Join-Path $store 'testing-2/fixture.txt'
    $validHash = (Get-FileHash -LiteralPath $valid).Hash
    Assert-Rejected 2 '0.1.25'
    Assert-Rejected 1 '0.1.0'

    $manifest.sequence = 3
    Write-SignedManifest
    [IO.File]::AppendAllText($manifestPath, ' ')
    Assert-Rejected 2 '0.1.25'

    Write-SignedManifest
    [IO.File]::WriteAllText($payload, 'Corrupted update data')
    Assert-Rejected 2 '0.1.25'

    $manifest.files[0].name = '../fixture.txt'
    Write-SignedManifest
    Assert-Rejected 2 '0.1.25'
    $manifest.files[0].name = 'CON.txt'
    Write-SignedManifest
    Assert-Rejected 2 '0.1.25'

    $manifest.files[0].name = 'fixture.txt'
    $manifest.target = 'windows-arm64'
    Write-SignedManifest
    Assert-Rejected 2 '0.1.25'
    if ((Get-FileHash -LiteralPath $valid).Hash -ne $validHash) { throw 'Previous package was modified' }
    if (@(Get-ChildItem -LiteralPath $store -Force).Count -ne 1) { throw 'Unexpected staged package' }
    'Verified valid staging, stale sequence, minimum launcher, signature, corruption, unsafe names, target, and preservation.'
} finally {
    if ($signer) { $signer.Dispose() }
    $absoluteRoot = (Resolve-Path -LiteralPath $root).Path
    $temporary = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if ($absoluteRoot.StartsWith($temporary, [StringComparison]::OrdinalIgnoreCase) -and
         (Split-Path -Leaf $absoluteRoot) -match '^rbo-update-[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $absoluteRoot -Recurse -Force
    }
}



exit 0
