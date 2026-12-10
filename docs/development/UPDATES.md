# Windows tester updates

## Current scope

The source repository is planned as private under `D4rkFl4sh/RBO-Native`.
Windows x86-64 and the proposed **Testing** channel are the current scope.
Development and Stable are reserved channel names pending approval.
No update server, production key, published binary, or GitHub Release is
configured. The existing game build and its settings remain standalone.

## Access and hosting

Keep tester authorization independent from source access. A tester with read
access to a private source repository can also read its source. A private
distribution-only repository, or an authenticated service delivering
developer-signed payloads, can restrict them to reviewed artifacts. Give each
tester individual access. The launcher must never ship a shared token or use
an access token as the update-signature trust anchor.

GitHub Actions artifacts are useful for short-lived testing, with repository
permissions and configurable retention. GitHub Releases can provide a
persistent version catalogue later, after approval. Keep executable payloads
out of Git history. Until distribution is authorized, use local fixtures only.

- [GitHub Actions artifact access](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts)
- [GitHub Actions artifacts API](https://docs.github.com/en/rest/actions/artifacts)
- [GitHub release assets API](https://docs.github.com/en/rest/releases/assets)

## Implemented local staging

The Rust updater uses Windows CNG to verify an ECDSA P-256/SHA-256 signature
over the exact manifest bytes. The public key is provided separately by the
operator. The key file is a 72-byte CNG `ECCPUBLICBLOB`. The signature is
64 bytes in IEEE P1363 form. The manifest carries a versioned schema, channel,
target, strictly increasing sequence, component versions, minimum launcher
version, commit identifier, rebuild marker, notes, and each payload's local
name, length, and SHA-256. Signature verification precedes parsing. The
updater refuses unsafe Windows names, case-insensitive duplicates, oversized
payloads, incompatible updates, and already staged sequences.

For each selected local fixture, it copies and hashes files in a temporary
sibling directory. It renames that directory only after all files verify.
Failures do not replace previous candidates. The input format uses flat
payload names. There is no archive expansion or code execution at this stage.

```powershell
cargo build --locked -p rbo-update
pwsh -NoProfile -File tests/test_update_staging.ps1 -Updater target/debug/rbo-update.exe
```

The test generates an ephemeral signing key. For an operator-controlled local
test in the development launcher, put the verified tool and trusted public
key at `out/launcher/rbo-update.exe` and `out/launcher/update-public.blob`.
Add `out/launcher/update-policy.json` with `source` set to the local fixture
directory, `installed_sequence` set to the last accepted sequence, and
`launcher_version` set to the installed version. The launcher exposes
**Verificar update** only when those local files exist. The staged result
appears under `out/launcher/staged-updates`. This feature stages a candidate
and leaves activation under the operator's control.

## Production transaction to validate

1. Resolve an approved, immutable index for the selected channel and Windows
   target. Obtain the signature independently of the manifest content and
   verify it against the pinned public key. Reject replayed sequences.
2. Compare the installed inventory with the signed lengths and hashes.
   Download changed files only. Resolve download URLs against a trusted
   distribution origin. Use temporary files and enforce signed file sizes.
3. Check the selected user installation's supported fingerprint and required
   files. Pass its read-only path to a versioned local Builder. Build in a
   new directory and verify the manifest and expected executable digest.
4. Validate startup, input, audio, and the selected backend in a test
   environment. Retain the previous build identity. Replace the selected
   pointer atomically only after validation. Keep persistent settings,
   saves, and logs outside the component directory.
5. For launcher self-update, use a separate Rust helper. The helper waits
   for the launcher to exit, verifies the candidate again, records the
   transaction, swaps the executable, and restarts it. Roll back on failed
   activation. An interrupted transaction can be recovered on the next
   launch. Offline startup continues to use the last validated selection.

The current Builder uses pinned Rust/Cargo 1.100.0, an MSVC-compatible linker,
and Windows build tools. Some development scripts also require Python and
local media preparation tools, with workstation paths that must be supplied
through installation configuration before a clean tester bootstrap.
Make dependency detection and installation a separate approval and
validation step. Select an enrolled compiler/toolchain or vendor-distributed
installer using its exact version, digest, and redistribution terms.
Use Windows-provided Direct3D 9 and 11, audio, and windowing libraries.
Vulkan uses the installed Vulkan loader and an available device. Actual
backend initialization must determine compatibility. Device names alone
are inventory information. Driver installation remains with the user.

## Publication gate

Before enabling remote requests, approve the distribution owner, access
model, Testing channel, key custody and rotation, payload inventory, and
support contact. Stage signed fixtures against a simulated endpoint.
Verify clean setup, cancellation, corrupted payloads, interrupted
activation, offline startup, and persistence of settings and saves. Complete
the local rebuild/activation integration and test it with a supported copy.

When authorized, build the redistributable tools from a reviewed source
revision, run the Windows checks, produce hashes and notes, sign the
immutable manifest offline, and publish the matched payloads. Keep generated
game runtimes and original game files in their owners' local installations.
