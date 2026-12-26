param([string]$Repository = 'https://github.com/D4rkFl4sh/RBO-Rebuilt.git', [switch]$CheckOnly, [switch]$CreditCodex)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'github_testing.ps1')
$gitExecutable = Find-RboChannelGit -Developer
$previousIndex = $env:GIT_INDEX_FILE
$index = Join-Path ([IO.Path]::GetTempPath()) ('rbo-public-' + [guid]::NewGuid())

function Invoke-PublicGit {
 param([Parameter(ValueFromRemainingArguments=$true)][string[]]$Arguments)
 & $gitExecutable -C $root @Arguments
 if ($LASTEXITCODE -ne 0) { throw "Git $($Arguments[0]) failed (exit $LASTEXITCODE)." }
}

try {
 if ($Repository -cne 'https://github.com/D4rkFl4sh/RBO-Rebuilt.git' -and !$CheckOnly) {
  throw 'The Builder only publishes to D4rkFl4sh/RBO-Rebuilt.'
 }
 Invoke-PublicGit fetch $Repository refs/heads/main
 $base = Invoke-PublicGit rev-parse FETCH_HEAD
 $env:GIT_INDEX_FILE = $index
 Invoke-PublicGit read-tree $base
 $scope = @('crates','scripts','tests','third_party/licenses','README.md','Cargo.toml','Cargo.lock',
            'LICENSE','THIRD_PARTY_NOTICES.md','.gitignore','docs/development','.github/ISSUE_TEMPLATE')
 $files = @(Invoke-PublicGit ls-files --cached --others --exclude-standard -- @scope |
  Where-Object {
   $_ -ne 'scripts/restore_historical_output.py' -and
   ($_ -match '(^|/)(LICENSE[^/.]*|NOTICE[^/.]*)$|\.(rs|toml|lock|py|ps1|c|cc|h|cpp|hlsl|wgsl|json|md|txt|gitignore)$' -or
    $_ -match '^\.github/ISSUE_TEMPLATE/[^/]+\.ya?ml$')
  } | Sort-Object -Unique)
 $files = @($files | Where-Object { Test-Path -LiteralPath (Join-Path $root $_) -PathType Leaf })
 if (!$files.Count) { throw 'No source files were found.' }
 $files | & $gitExecutable -C $root --literal-pathspecs -c core.safecrlf=false add --pathspec-from-file=-
 if ($LASTEXITCODE -ne 0) { throw 'Could not stage public source files.' }
 $changed = @(Invoke-PublicGit diff --cached --name-only $base)
 if (!$changed.Count) { Write-Output 'The public repository is already up to date.'; return }
 & $gitExecutable -C $root grep --cached -Iq -E -e '^-----BEGIN (OPENSSH |RSA |EC |DSA )?PRIVATE KEY-----' -e 'github_pat_[A-Za-z0-9_]{40,}' -e 'gh[pousr]_[A-Za-z0-9]{36,}' -- @changed
 if ($LASTEXITCODE -ne 1) { throw 'Public source verification found credentials or failed.' }
 Invoke-PublicGit diff --cached --shortstat $base
 $message = @('-m', 'Update RBO-Rebuilt source from Builder')
 if ($CreditCodex) {
  $message += @('-m', 'Co-authored-by: Codex <codex@openai.com>')
 }
 if ($CheckOnly) {
  $changed
  if ($CreditCodex) { Write-Output $message[-1] }
  return
 }
 $tree = Invoke-PublicGit write-tree
 $identity = 'd4rkfl4sh@gmail.com'
 $commit = & $gitExecutable -C $root -c 'author.name=D4rkFl4sh' -c "author.email=$identity" -c 'committer.name=D4rkFl4sh' -c "committer.email=$identity" commit-tree $tree -p $base @message
 if ($LASTEXITCODE -ne 0) { throw 'Could not create the public source commit.' }
 Invoke-PublicGit push $Repository "${commit}:refs/heads/main"
} finally {
 $env:GIT_INDEX_FILE = $previousIndex
 if (Test-Path -LiteralPath $index -PathType Leaf) { Remove-Item -LiteralPath $index }
}
