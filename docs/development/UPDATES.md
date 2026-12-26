# Windows launcher and tester updates

## What is available

Use **RBO-Rebuilt.exe** on Windows x86-64. The development launcher reads
the local scripts on startup. Restart it after changing the scripts.
**Builds** opens the existing build controls inside the same launcher.

| Command | Result |
| --- | --- |
| Recompile dev build | Always compile and select a new development build |
| Update dev build | Recompile only if the selected input or tracked build sources changed |
| Create Portable build | Make a new personal Portable from the selected development build |
| Update Portable build | Refresh the local package and preserve user files |
| Update Github Repo | Publish signed patches from the selected development build to the private Testing channel |

Run **Update dev build** first when the runtime code changed. Updating Portable
alone packages the selected runtime. It also builds the signed-update verifier
from local Rust sources. The workstation uses pinned Rust 1.100.0, offline
Cargo dependencies, Windows build tools, Python and PowerShell 7. A tester
does not need the build toolchain or access to the private source repository.

The Portable launcher offers **Actualizar** instead of **Builds**. Updates
are opt-in and Windows-only. The supported transaction updates the game core
against a matching local base and image. The launcher, data, image, drivers
and dependencies stay unchanged. An older Portable needs a one-time refresh
to acquire this client. An unenrolled Portable continues to work offline.

## Private GitHub Testing channel

The developer Portable is enrolled against
[D4rkFl4sh/RBO-Native-Updates](https://github.com/D4rkFl4sh/RBO-Native-Updates).
Its private source counterpart remains separate. Never add testers to either
repository as collaborators. A read-only deploy key grants access only to
the distribution repository. Anyone with that key can read its entire history.
Only approved distribution files belong there.

1. Install Git for Windows and Windows OpenSSH Client on the tester PC.
   The GitHub client connects to ssh.github.com on port 443 with GitHub's
   [published Ed25519 host key](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints).
   Open **Actualizar** and choose **Copiar clave publica**. Each Windows
   profile generates its own Ed25519 identity in
   `%LOCALAPPDATA%/RBO-Native/Testing`. Never share the private key.
2. Register the public line under **Settings → Deploy keys → Add deploy key**
   on **RBO-Native-Updates**. Leave write access unchecked. Remove the key
   there to revoke future downloads. The tester needs no GitHub password or
   access token. Reopen **Actualizar** and press **Buscar y actualizar**.
3. The launcher checks only the branch `testing-<original-base-sha256>`.
   A missing branch or already installed revision requires no patch download.
   The temporary bare fetch uses the latest commit without a checkout.
   Only manifest.json, manifest.sig and core.patch are extracted. The same
   signature, base, artifact and sequence checks apply as for the HTTPS feed.
   Each patch must be smaller than 100 MiB. Keep previous base executables
   locally to support their users. Changing the base requires a new branch.
4. The local enrollment policy uses the exact repository HTTPS URL as
   the GitHub selector. The public signing blob is copied to each Portable.
   The non-exportable CNG signing key stays in the developer Windows profile.
   Losing this key requires trusted manual re-enrollment with a new public key.

Example for the signing operator after reviewing an eligible target

```powershell
$key = [Security.Cryptography.CngKey]::Open('RBO-Native-Testing-2026')
$signer = [Security.Cryptography.ECDsaCng]::new($key)
try {
    $candidate = & ./scripts/new_testing_patch.ps1 -Updater ./out/update-tools/release/rbo-update.exe `
        -Base $installedBase -Target $verifiedTarget -Destination $newDirectory `
        -Signer $signer -Sequence $nextSequence -Commit $reviewedCommit -Version '0.1.25'
    & ./scripts/publish_testing_channel.ps1 -Base $installedBase -Candidate $candidate
} finally {
    $signer.Dispose()
    $key.Dispose()
}
```

The standalone command verifies locally by default. In the launcher,
**Update Github Repo** publishes the selected, already compiled development build.
**Update Portable build** saves the previous immutable base under
`.updates/bases/<image-digest>` and refreshes the local package independently.
The publishing job verifies the selected executable and image manifest, signs
and reconstructs each compatible patch, then pushes the patch, signed manifests
and tester launcher script. No tag or GitHub Release is created.
Keep these local bases and publication receipts to support older installations.
If a push fails, repeat **Update Github Repo**. Successful targets are
skipped. Identical builds generate no new patches. Each retained base costs
one executable on disk. An incompatible image requires a new Portable.
The commit field records the checkout HEAD at sync time. The executable
digest identifies the actual build, including uncommitted changes.

## Alternative HTTPS Testing service

The private source repository is D4rkFl4sh/RBO-Native (renaming to RBO-Rebuilt). Do not invite testers
to it or give them GitHub source credentials. Use a separate HTTPS artifact
service with a revocable random credential per tester. The included WSGI
application is a read-only origin implementation. No service was deployed.
This optional service does not require Git on client devices.

1. Provision an offline P-256 CNG signing key. Keep the private key under
   operator control. Export only the 72-byte CNG ECCPUBLICBLOB to
   `.updates/testing/update-public.blob`. Place a JSON object containing
   only `{"endpoint":"https://updates.example.invalid"}` in
   `.updates/testing/update-policy.json`, substituting the approved origin.
   The example is deliberately unreachable. The packager copies only these
   two enrollment files to `Updater`. Never put secrets in endpoint paths.
2. Prepare a fresh reviewed output directory per sequence with
   `scripts/new_testing_patch.ps1`. Pass an ECDsaCng signer in memory,
   the exact installed base executable, a compatible locally verified target,
   and its actual 40-character source commit. The tool creates local files
   only. Increment the sequence for each new target. Keep each enrolled base
   available because all updates start from that immutable base.
3. Use an isolated distribution directory containing only the reviewed
   `testing/<base-sha256>/manifest.json`, `manifest.sig` and `core.patch`
   files. A binary delta can contain derived content. It is not encryption
   or a redistribution license. Do not publish original assets, generated
   game code, or derivatives without authorization. Keep all game-derived
   material local until distribution is approved.
4. After deployment approval, mount `scripts.testing_feed:application` on a
   production WSGI host behind HTTPS. The service needs only the standalone
   Python module, no source checkout. Set `RBO_FEED_ROOT` to the distribution
   directory and `RBO_FEED_USERS` to a separate ASCII file outside it.
   Generate a different random token per tester, e.g. with
   `secrets.token_urlsafe(32)`. Store only its lowercase SHA-256 hex digest
   on one line in the allowlist. Deliver the token privately. Remove the line
   to revoke it. Do not log authorization headers. Disable directory indexes,
   caching and redirects, rate-limit requests and forward Authorization.
5. Give each tester an enrolled client. The tester closes the game, opens
   **Actualizar**, checks the displayed origin, enters the personal token and
   chooses **Buscar y actualizar**. The credential is held in memory for the
   request. The client rejects redirects and cleartext remote URLs. Only
   loopback test fixtures can use HTTP.

Example for an offline operator with an existing signing object and reviewed
local paths in memory, without any network operation

```powershell
& ./scripts/new_testing_patch.ps1 -Updater ./out/update-tools/release/rbo-update.exe `
  -Base $installedBase -Target $verifiedTarget -Destination $newDirectory `
  -Signer $signer -Sequence $nextSequence -Commit $reviewedCommit -Version '0.1.25'
```

## Verification and recovery

The Windows Rust helper verifies the exact manifest bytes using ECDSA P-256
and SHA-256 with a 64-byte P1363 signature. It checks the channel, target,
versions, sequence, fixed file name, signed length and SHA-256. The delta
copies unchanged blocks and uses XOR differences for changed blocks. It can
approach the target size. Both base and output digests are checked. The
client runs only the verified candidate with `--check-artifact` to confirm
local image compatibility. This check does not prove gameplay compatibility.

Updates and play share the session lock. Activation writes a new local
executable under Runtime and switches `UserData/active-core.json` only after
verification. The previous pointer is kept as `previous-core.json` on
replacement. Offline launch checks the selected executable hash. With the
game closed, move the active pointer aside to recover the original base, or
restore the previous pointer together with its matching executable. A manual
reset also resets the local sequence floor. Keep the base and user data
intact. Old verified cores are retained for manual recovery. Session manifests
record the active hash, sequence, version and source commit when logs are on.

## Local tests

```powershell
cargo test --locked -p rbo-update
cargo build --locked --release -p rbo-update --target-dir out/update-tools
pwsh -NoProfile -File tests/test_update_staging.ps1 -Updater out/update-tools/release/rbo-update.exe
python -B tests/test_testing_feed.py out/update-tools/release/rbo-update.exe
python -B tests/test_portable_launcher.py
```

Tests use synthetic data, a disposable signing key, a loopback server and a
dummy executable which accepts only the artifact check. They exercise the
background worker, access rejection, redirects, invalid signatures, corrupted
data, incompatible images, lock contention, repeat checks, two activations,
stale sequences, offline selection and save preservation. Portable tests
create and refresh an isolated package and check the launcher without showing
forms. The separate local `stage` command and optional developer verification
button remain available for operator-controlled fixtures.

Before live distribution, validate real patch transfer, operator key custody
and rotation, eligible payloads, rollback and gameplay on tester devices.
Launcher self-update and dependency bootstrap are separate future work.
