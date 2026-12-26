# GitHub preparation audit

Audit date: December 10, 2026. Proposed owner: `D4rkFl4sh`. Proposed private
repository: `RBO-Rebuilt`. Source preparation is local. No commits, tags, pushes,
remote changes, releases, or deletions were made.

## Storage baseline

The Windows workspace inventory measured 70,926,506,842 bytes (70.93 GB).
These are logical file lengths, excluding traversals through directory
junctions. They describe local files, rather than physical disk use or the
size of a source clone.

| Area | Logical bytes at audit start |
| --- | ---: |
| Local experiment and build output, `out` | 48,363,577,590 |
| Workspace compilation cache, `target` | 14,880,385,828 |
| Existing local Portable | 5,873,188,046 |
| Existing Portable archive | 1,784,471,452 |
| Rust crates | 2,119,532 |
| Documentation | 2,274,412 |
| Development scripts | 803,221 |
| Other project tools | 7,523 |
| Private tester evidence | 5,547,980 |
| Local Git metadata and objects | 1,866,026 |

Git had zero tracked files and no commits on reachable refs. The 652 loose
objects reported by Git were local and did not represent reachable history.
The workspace contained 284 files at or above 50 MiB, of which 202 were at
or above 100 MiB. All were outside the reviewed source candidates. The
prepared opening movie appeared twice locally with identical declared
lengths. That local output and its containing packages remain excluded.

## Source review

Original project code, tests using synthetic data, engineering documentation,
build configuration, notices, and Windows CI are candidates for version
control. Compilation caches, generated runtime and game data, previous
builds and archives, local update payloads, user settings, saves, private
tester trees, and credentials are ignored. Exclusion leaves local evidence
available to the maintainer.

The original code is intended for MIT distribution. The copyright line in
`LICENSE` identifies D4rkFl4sh as the 2026 copyright holder. Review technical
metadata and generator provenance before staging the first commit. The
third-party inventory and notices apply separately. See
[Third-Party Notices](../../THIRD_PARTY_NOTICES.md) and the
[content policy](../legal/CONTENT_POLICY.md).

## Work completed and release gates

- English README, contribution and reporting guidance, root changelog, and
  source-only Windows CI. Historical specifications, checkpoints, and
  development evidence were preserved.
- Local Rust signed-update staging, with an opt-in launcher entry.
- Separate proposal for tester access, tool/dependency onboarding, package
  verification, automatic local builds, self-update, recovery, and
  long-term publication. See [Windows tester updates](UPDATES.md).
- Production download/authentication, file replacement, automatic rebuild,
  and startup qualification remain integration work. The local test signs
  synthetic data with an ephemeral key and does not select a new runtime.
- The historical Portable and its archive are local development artifacts.
  They do not estimate a future approved updater download. Measure the
  launcher, dependencies, full and incremental payloads, and installed
  build independently once there is a reviewed bundle.

Remote work requires explicit authorization. Confirm
approved contents, intended rights and dependencies, hosting model, and
tester access before committing or pushing. Initial setup should create a
private source repository with no automatically published artifacts.

## Source size and verification

The final dry-run candidate set is approximately 5.5 MB uncompressed (about
444 files), and approximately 1.3 MB when each file is compressed as a
standalone blob. The latter is a rough initial Git object-size estimate,
before pack metadata or delta compression. There is no measured remote
clone because no source commit or remote exists. The candidate list had no
files of at least 50 MiB. Exact-hash grouping found repeated small contents,
including empty and license files. The audit did not delete or consolidate
them. A pattern check found none of the common GitHub token, AWS access-key,
or private-key markers scanned. This does not establish that all sensitive
information is absent. Review the staged diff before the first commit.

The current local launcher is 90,595 bytes. The unoptimized local Rust update
tool is 669,696 bytes. These measured binaries are useful size references,
rather than estimates for installed dependencies or approved downloadable
packages. The Windows-filtered Cargo metadata reports 96 external packages
for the workspace, including build and test dependencies. This is not the
number of shipped libraries. Preserve applicable notices before any binary
distribution.

Local results: 345 Rust tests passed with two existing skips, 35 Python tests
passed with one skip, and the signed staging fixture passed. Rust formatting
for the update tool and PowerShell launcher syntax were checked. No original
game executable or visual test was started for this work.
