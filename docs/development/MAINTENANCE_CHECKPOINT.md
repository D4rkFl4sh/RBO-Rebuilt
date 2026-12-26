# Storage maintenance and development rollback

The Builder keeps one active development build and up to four verified, materialized alternatives. The selection uses a stable build directory ID, so two builds with the same product version can coexist. The Builder verifies the executable hash and expected local configuration inputs. New builds also record the source revision, source hashes, working-tree status, compiler, build options and compatible original executable hash.

## Using build history

1. Close the game and any compilation jobs.
2. Open **Build History / Rollback** in the Builder. The list shows the build ID, version, date and active selection.
3. Select a build and choose **Activate**. The Builder checks the original executable and data policy, then atomically replaces the development selection. To roll forward, choose the newer retained build the same way.

The old selection is written to `out/launcher/previous-selection.json`. The launcher reads `out/launcher/current-build.json`. A build failing before artifact validation cannot join history. No rollback occurs automatically in response to a gameplay crash.

Rollback keeps the current user profiles and session history. Restoring an executable does not migrate save formats. Keep a separate backup before running a build whose persistent format is uncertain. This action selects the development executable. Tester Portables and a future public release channel require their own verified rollback integration.

## Auditing and rotating storage

Run `pwsh -File scripts/retain_builds.ps1` to see the proposed retention actions. Add `-Apply` to archive and retire eligible executables and symbols. A successful new dev build calls this same guarded path. If cleanup is blocked by a process, invalid metadata or a changed artifact, it can be retried separately. Pressing Activate in the Builder does not rotate history.

The runtime and symbol bytes of retired builds are archived locally with a journal and checksums. The archive is historical evidence and is outside the five runnable builds. To verify recovery from an archive, run `python scripts/restore_retained_build.py --plan <local-plan> --build <build-directory> --verify-only`. Omitting `--verify-only` materializes the archived artifacts when the destination is empty or identical. The existing source configuration and build manifests must remain available.

| Classification | Policy |
| --- | --- |
| Essential | Preserve source, Git, manifests, save data, configurations and the selected build. |
| Regenerable | Remove only proven build outputs after checking the generator inputs, tools and dependencies. Use the maintenance scripts in dry-run mode first. |
| Historical | Preserve crash captures, performance baselines, source investigation and archived build evidence. Exclude historical archives from the runnable history list. |
| Redundant | Compare hashes, check references and count hardlink identities before estimating space reclaimed. Identical bytes alone do not make a file safe to remove. |
| Unknown | Preserve until its role and recovery method are known. |

Compilation already reuses the shared Cargo target and external dependencies. The Builder now checks an estimated free-space floor before recompiling. Failed and incomplete artifacts stay out of the valid list. Diagnose them before removing their directories. Logs remain local. Keep ZIPs containing outstanding errors and tester evidence. Automatic deletion of old logs or historical archives has not been enabled.

## Publication checks

- Keep original assets, generated code, personal configuration, logs, tester data and the private testing keys outside the source distribution.
- Personal Portables may contain original resources. Only use a release packaging flow that requires a local copy and has an approved redistribution policy.
- Review the rights for existing cover art and screenshots before making the repository public. MIT applies to the project's own code.
- Review private-archive links and machine-specific build paths before publishing. See [third-party notices](../../THIRD_PARTY_NOTICES.md).

[Historical maintenance record](https://github.com/D4rkFl4sh/RBO-Native/blob/820509c73d3522c7b4dfa772b8b2d831d3031a99/docs/development/MAINTENANCE_CHECKPOINT.md)
